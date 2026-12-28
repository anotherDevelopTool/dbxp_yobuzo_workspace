use std::collections::HashSet;
use std::process::Stdio;
use std::time::Instant;

use serde::Serialize;
use serde_json::{json, Value};

use crate::aws_api::tokenize_cli_command;
use crate::config;
use crate::process_util::hidden_command;
use crate::salesforce::{self, SfOrgInfo};
use crate::scope::ConnectionScope;

pub const MAX_BATCH_COMMANDS: usize = 20;
const MAX_OUTPUT_BYTES: usize = 200_000;

/// Exact fail-closed allowlist of read-only Salesforce (`sf`) CLI commands.
/// Ordered longest-prefix-first conceptually; matched against 2-token and 3-token normalized prefixes.
const READ_ONLY_COMMANDS: &[&str] = &[
    // Org inspection
    "sf org list",
    "sf org list metadata",
    "sf org list metadata-types",
    "sf org list sobject",
    "sf org list limits",
    "sf org list auth",
    "sf org list users",
    "sf org display",
    "sf org display user",
    // Data inspection (SOQL / SOSL / single record GET)
    "sf data query",
    "sf data get record",
    "sf data search",
    "sf data bulk results",
    // Schema / SObject inspection
    "sf sobject describe",
    "sf sobject list",
    // Apex logs & test results inspection (read-only; excludes `apex run` / `apex run test`)
    "sf apex list log",
    "sf apex get log",
    "sf apex get test",
    // Local CLI metadata (non-sensitive)
    "sf alias list",
    "sf config list",
    "sf config get",
    "sf project list ignored",
    "sf version",
    "sf plugins",
];

/// Commands that do NOT require `--target-org`.
const ORG_OPTIONAL_COMMANDS: &[&str] = &[
    "sf org list",
    "sf org list auth",
    "sf alias list",
    "sf config list",
    "sf config get",
    "sf project list ignored",
    "sf version",
    "sf plugins",
];

/// Flags rejected inside `cli_command` to enforce org scoping and prevent local file / secret access.
const FORBIDDEN_FLAGS: &[&str] = &[
    "--target-org",
    "-o",
    "--target-dev-hub",
    "-v",
    "--file",
    "-f",
    "--output-dir",
    "-d",
    "--output-file",
    "--outputfile",
    "--result-file",
    "--sfdx-url-file",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CallSfResult {
    pub cli_command: String,
    pub target_org: Option<String>,
    pub command: Option<String>,
    pub duration_ms: u64,
    pub truncated: bool,
    pub response: Option<Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ParsedSfCommand {
    pub command: String,
    pub args: Vec<String>,
    pub has_json_flag: bool,
    pub has_verbose_flag: bool,
}

fn read_only_set() -> HashSet<&'static str> {
    READ_ONLY_COMMANDS.iter().copied().collect()
}

fn org_optional_set() -> HashSet<&'static str> {
    ORG_OPTIONAL_COMMANDS.iter().copied().collect()
}

pub fn parse_sf_command(cli_command: &str) -> Result<ParsedSfCommand, String> {
    // Guard against Windows cmd.exe meta-expansion when invoking `sf.cmd` via `cmd /C`.
    if cli_command.contains('%') || cli_command.contains('^') {
        return Err("安全拦截：禁止在 sf 命令中使用 `%` 或 `^` 字符（防止 cmd.exe 变量/转义展开）".to_string());
    }

    let tokens = tokenize_cli_command(cli_command)?;
    if tokens.is_empty() || !tokens[0].eq_ignore_ascii_case("sf") {
        return Err("命令必须以 `sf` 开头".to_string());
    }
    if tokens.len() < 2 {
        return Err("命令格式不完整，至少需要 `sf <topic> <command>`".to_string());
    }

    // Match the longest known read-only command prefix (3 tokens, then 2 tokens, then 1 token).
    let allow = read_only_set();
    let max_prefix = tokens.len().min(4);
    let mut matched: Option<(String, usize)> = None;

    for len in (2..=max_prefix).rev() {
        if tokens[1..len].iter().any(|t| t.starts_with('-')) {
            continue;
        }
        let candidate = std::iter::once("sf".to_string())
            .chain(tokens[1..len].iter().map(|t| t.to_ascii_lowercase()))
            .collect::<Vec<_>>()
            .join(" ");
        if allow.contains(candidate.as_str()) {
            matched = Some((candidate, len));
            break;
        }
    }

    let (command, arg_start) = match matched {
        Some(pair) => pair,
        None => {
            let preview_end = tokens.len().min(4);
            let mut end = 1;
            for i in 1..preview_end {
                if tokens[i].starts_with('-') {
                    break;
                }
                end = i + 1;
            }
            let attempted = std::iter::once("sf".to_string())
                .chain(tokens[1..end].iter().map(|t| t.to_ascii_lowercase()))
                .collect::<Vec<_>>()
                .join(" ");
            return Err(format!(
                "只读策略拒绝：`{attempted}` 不在允许的 Salesforce 只读命令白名单中"
            ));
        }
    };

    let args = tokens[arg_start..].to_vec();
    let mut has_json_flag = false;
    let mut has_verbose_flag = false;

    for arg in &args {
        let lower = arg.to_ascii_lowercase();
        if lower == "--json" {
            has_json_flag = true;
        }
        if lower == "--verbose" {
            has_verbose_flag = true;
        }
        for forbidden in FORBIDDEN_FLAGS {
            if lower == *forbidden || lower.starts_with(&format!("{forbidden}=")) {
                return Err(format!(
                    "安全拦截：禁止在 cli_command 中使用 `{forbidden}` 参数（目标 Org 请通过工具参数 `target_org` 指定，且禁止读写本机文件）"
                ));
            }
        }
    }

    Ok(ParsedSfCommand {
        command,
        args,
        has_json_flag,
        has_verbose_flag,
    })
}

pub fn check_sf_policy(parsed: &ParsedSfCommand) -> Result<(), String> {
    if parsed.command == "sf org display" && parsed.has_verbose_flag {
        return Err(
            "安全拦截：禁止在 `sf org display` 中使用 `--verbose`，防止 SFDX Auth URL / Access Token 泄露到对话上下文"
                .to_string(),
        );
    }
    Ok(())
}

pub fn list_allowed_orgs(
    scope: Option<&ConnectionScope>,
    skip_connection_status: bool,
) -> Result<Vec<SfOrgInfo>, String> {
    let loaded = config::load_config().map_err(|e| e.message)?;
    let mut orgs = salesforce::list_orgs(
        &loaded.config.settings.sf_cli_path,
        skip_connection_status,
        &loaded.config.presets.salesforce.pinned_aliases,
        loaded.config.presets.salesforce.hide_expired_scratch,
    )
    .map_err(|e| e.message)?;

    if let Some(sc) = scope {
        orgs.retain(|o| sc.matches_sf_category(&o.category));
    }
    Ok(orgs)
}

fn resolve_target_org(
    requested: Option<&str>,
    allowed: &[SfOrgInfo],
) -> Result<String, String> {
    if allowed.is_empty() {
        return Err(
            "当前连接允许范围内没有可用的 Salesforce Org。请检查 `sf org list` 及 DBX 连接配置中的 include_production / include_sandbox / include_scratch / include_devhub。"
                .to_string(),
        );
    }

    if let Some(name) = requested.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(org) = allowed.iter().find(|o| {
            o.alias
                .as_deref()
                .is_some_and(|a| a.eq_ignore_ascii_case(name))
                || o.username.eq_ignore_ascii_case(name)
        }) {
            return Ok(org
                .alias
                .clone()
                .unwrap_or_else(|| org.username.clone()));
        }
        let labels: Vec<String> = allowed
            .iter()
            .map(|o| o.alias.clone().unwrap_or_else(|| o.username.clone()))
            .collect();
        return Err(format!(
            "安全拦截：Org `{name}` 不在当前连接允许范围内。允许的 Org：{labels:?}"
        ));
    }

    if allowed.len() == 1 {
        let org = &allowed[0];
        return Ok(org
            .alias
            .clone()
            .unwrap_or_else(|| org.username.clone()));
    }

    let labels: Vec<String> = allowed
        .iter()
        .map(|o| o.alias.clone().unwrap_or_else(|| o.username.clone()))
        .collect();
    Err(format!(
        "存在多个可用 Salesforce Org，请先调用 list_sf_orgs 并向用户确认目标 Org。可选：{labels:?}"
    ))
}

fn extract_json_slice(raw: &str) -> Option<&str> {
    let start = raw.find('{')?;
    let end = raw.rfind('}')?;
    if end < start {
        return None;
    }
    Some(&raw[start..=end])
}

pub fn execute_batch(
    scope: Option<&ConnectionScope>,
    commands: &[String],
    requested_org: Option<&str>,
) -> Result<Vec<CallSfResult>, String> {
    if commands.is_empty() {
        return Err("cli_command 不能为空".to_string());
    }
    if commands.len() > MAX_BATCH_COMMANDS {
        return Err(format!("批量命令数量超过上限（最多 {MAX_BATCH_COMMANDS} 条）"));
    }

    let loaded = config::load_config().map_err(|e| e.message)?;
    let sf_cli = loaded.config.settings.sf_cli_path;
    let org_optional = org_optional_set();

    // Parse & validate upfront so we only run `sf org list` if at least one command needs an org.
    let mut parsed_list: Vec<Result<ParsedSfCommand, String>> = Vec::with_capacity(commands.len());
    let mut needs_org = false;
    for raw in commands {
        let parsed = parse_sf_command(raw).and_then(|p| {
            check_sf_policy(&p)?;
            Ok(p)
        });
        if let Ok(ref p) = parsed {
            if !org_optional.contains(p.command.as_str()) {
                needs_org = true;
            }
        }
        parsed_list.push(parsed);
    }

    let resolved_org = if needs_org {
        let allowed = list_allowed_orgs(scope, true)?;
        Some(resolve_target_org(requested_org, &allowed)?)
    } else {
        None
    };

    let mut results = Vec::with_capacity(commands.len());

    for (raw_cmd, parsed_res) in commands.iter().zip(parsed_list) {
        let start = Instant::now();
        let parsed = match parsed_res {
            Ok(p) => p,
            Err(err) => {
                results.push(CallSfResult {
                    cli_command: raw_cmd.clone(),
                    target_org: resolved_org.clone(),
                    command: None,
                    duration_ms: start.elapsed().as_millis() as u64,
                    truncated: false,
                    response: None,
                    error: Some(err),
                });
                continue;
            }
        };

        let mut cmd = hidden_command(&sf_cli);
        for part in parsed.command.split_whitespace().skip(1) {
            cmd.arg(part);
        }
        cmd.args(&parsed.args);

        let is_org_optional = org_optional.contains(parsed.command.as_str());
        if !is_org_optional {
            if let Some(ref org) = resolved_org {
                cmd.arg("--target-org").arg(org);
            }
        }
        if !parsed.has_json_flag && parsed.command != "sf version" {
            cmd.arg("--json");
        }

        cmd.env("SF_NO_COLOR", "1")
            .env("FORCE_COLOR", "0")
            .stdin(Stdio::null());

        let output = cmd.output();
        let duration_ms = start.elapsed().as_millis() as u64;

        match output {
            Ok(out) => {
                let raw_stdout = String::from_utf8_lossy(&out.stdout);
                let raw_stderr = String::from_utf8_lossy(&out.stderr);
                let (text, truncated) = if raw_stdout.len() > MAX_OUTPUT_BYTES {
                    let mut end = MAX_OUTPUT_BYTES;
                    while !raw_stdout.is_char_boundary(end) {
                        end -= 1;
                    }
                    (raw_stdout[..end].to_string(), true)
                } else {
                    (raw_stdout.to_string(), false)
                };

                if out.status.success() {
                    let response_val = if truncated {
                        json!({
                            "raw": text,
                            "note": format!("输出超过 {MAX_OUTPUT_BYTES} 字节已截断，请通过 SOQL LIMIT 或更精确的字段缩小范围")
                        })
                    } else if let Some(slice) = extract_json_slice(&text) {
                        serde_json::from_str::<Value>(slice)
                            .unwrap_or_else(|_| Value::String(text.trim().to_string()))
                    } else {
                        Value::String(text.trim().to_string())
                    };

                    results.push(CallSfResult {
                        cli_command: raw_cmd.clone(),
                        target_org: if is_org_optional { None } else { resolved_org.clone() },
                        command: Some(parsed.command),
                        duration_ms,
                        truncated,
                        response: Some(response_val),
                        error: None,
                    });
                } else {
                    let err_msg = if let Some(slice) = extract_json_slice(&text) {
                        if let Ok(v) = serde_json::from_str::<Value>(slice) {
                            v.get("message")
                                .and_then(Value::as_str)
                                .map(ToOwned::to_owned)
                                .unwrap_or_else(|| slice.to_string())
                        } else {
                            text.trim().to_string()
                        }
                    } else if !raw_stderr.trim().is_empty() {
                        raw_stderr.trim().to_string()
                    } else if !text.trim().is_empty() {
                        text.trim().to_string()
                    } else {
                        format!("sf CLI 退出异常 ({:?})", out.status.code())
                    };

                    results.push(CallSfResult {
                        cli_command: raw_cmd.clone(),
                        target_org: if is_org_optional { None } else { resolved_org.clone() },
                        command: Some(parsed.command),
                        duration_ms,
                        truncated: false,
                        response: None,
                        error: Some(err_msg),
                    });
                }
            }
            Err(err) => {
                results.push(CallSfResult {
                    cli_command: raw_cmd.clone(),
                    target_org: if is_org_optional { None } else { resolved_org.clone() },
                    command: Some(parsed.command),
                    duration_ms,
                    truncated: false,
                    response: None,
                    error: Some(format!("启动 sf CLI ({sf_cli}) 失败: {err}")),
                });
            }
        }
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_read_only_sf_commands() {
        let q = parse_sf_command("sf data query --query \"SELECT Id, Name FROM Account LIMIT 5\"").unwrap();
        assert_eq!(q.command, "sf data query");
        assert!(check_sf_policy(&q).is_ok());

        let d = parse_sf_command("sf sobject describe --sobject Account").unwrap();
        assert_eq!(d.command, "sf sobject describe");
        assert!(check_sf_policy(&d).is_ok());

        let l = parse_sf_command("sf org list limits").unwrap();
        assert_eq!(l.command, "sf org list limits");
        assert!(check_sf_policy(&l).is_ok());

        let log = parse_sf_command("sf apex get log --number 2").unwrap();
        assert_eq!(log.command, "sf apex get log");
        assert!(check_sf_policy(&log).is_ok());
    }

    #[test]
    fn rejects_write_and_unknown_commands() {
        assert!(parse_sf_command("sf data create record --sobject Account --values Name=Test").is_err());
        assert!(parse_sf_command("sf data update record --sobject Account --record-id 001").is_err());
        assert!(parse_sf_command("sf data delete record --sobject Account --record-id 001").is_err());
        assert!(parse_sf_command("sf project deploy start").is_err());
        assert!(parse_sf_command("sf org login web").is_err());
        assert!(parse_sf_command("sf org logout").is_err());
        assert!(parse_sf_command("sf apex run").is_err());
    }

    #[test]
    fn blocks_target_org_verbose_file_and_shell_injection() {
        assert!(parse_sf_command("sf data query --query \"SELECT Id FROM Account\" --target-org prod").is_err());
        assert!(parse_sf_command("sf data query --query \"SELECT Id FROM Account\" -o prod").is_err());
        assert!(parse_sf_command("sf data query --file C:/secret.soql").is_err());
        assert!(parse_sf_command("sf data query --query \"SELECT %USERNAME% FROM Account\"").is_err());
        assert!(parse_sf_command("sf org list | grep prod").is_err());

        let display_verbose = parse_sf_command("sf org display --verbose").unwrap();
        assert!(check_sf_policy(&display_verbose).is_err());

        let display_ok = parse_sf_command("sf org display").unwrap();
        assert!(check_sf_policy(&display_ok).is_ok());
    }
}
