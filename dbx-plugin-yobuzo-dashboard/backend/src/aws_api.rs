use std::collections::{HashMap, HashSet};
use std::fs;
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::aws::{AwsLoginManager, AwsProfileStatus};
use crate::config;
use crate::process_util::{hidden_command, home_dir};
use crate::scope::ConnectionScope;

pub const MAX_BATCH_COMMANDS: usize = 20;
const MAX_OUTPUT_BYTES: usize = 200_000;
const DEFAULT_REGION: &str = "ap-northeast-1";

/// Built-in denylist of sensitive read or privilege-escalation operations.
/// Prevents secrets/tokens from leaking into AI conversation context even in read-only mode.
const DEFAULT_DENYLIST: &[&str] = &[
    "aws secretsmanager get-secret-value",
    "aws secretsmanager batch-get-secret-value",
    "aws ssm get-parameter",
    "aws ssm get-parameters",
    "aws ssm get-parameters-by-path",
    "aws ssm get-parameter-history",
    "aws kms decrypt",
    "aws kms generate-data-key",
    "aws kms generate-data-key-without-plaintext",
    "aws sts get-session-token",
    "aws sts get-federation-token",
    "aws sts assume-role",
    "aws sts assume-role-with-saml",
    "aws sts assume-role-with-web-identity",
    "aws sts assume-root",
    "aws iam create-access-key",
    "aws iam update-access-key",
    "aws cognito-identity get-credentials-for-identity",
    "aws cognito-identity get-open-id-token",
    "aws sso get-role-credentials",
    "aws ecr get-login",
    "aws ecr get-login-password",
    "aws ecr-public get-login-password",
    "aws eks get-token",
    "aws rds generate-db-auth-token",
    "aws codeartifact login",
    "aws codecommit credential-helper",
    "aws configure",
    "aws s3 cp",
    "aws s3 mv",
    "aws s3 rm",
    "aws s3 sync",
    "aws s3 mb",
    "aws s3 rb",
];

/// Compact official AWS read-only operations table generated from
/// `awslabs.aws_api_mcp_server.core.data.api_metadata.json` (287 services, 5,467 operations).
const READ_ONLY_OPS_JSON: &str = include_str!("aws_readonly_ops.json");

fn read_only_index() -> &'static HashMap<String, HashSet<String>> {
    static INDEX: OnceLock<HashMap<String, HashSet<String>>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let raw: HashMap<String, Vec<String>> =
            serde_json::from_str(READ_ONLY_OPS_JSON).unwrap_or_default();
        raw.into_iter()
            .map(|(svc, ops)| (svc, ops.into_iter().collect()))
            .collect()
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CallAwsResult {
    pub cli_command: String,
    pub profile: Option<String>,
    pub region: Option<String>,
    pub service: Option<String>,
    pub operation: Option<String>,
    pub duration_ms: u64,
    pub truncated: bool,
    pub response: Option<Value>,
    pub error: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct PolicyFile {
    #[serde(default)]
    policy: PolicyBody,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PolicyBody {
    #[serde(default)]
    deny_list: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ParsedCliCommand {
    pub service: String,
    pub operation: String,
    pub args: Vec<String>,
    pub has_profile_flag: bool,
    pub has_region_flag: bool,
    pub has_output_flag: bool,
    pub has_max_items_flag: bool,
    pub has_local_file_ref: bool,
}

fn load_denylist() -> HashSet<String> {
    let mut set: HashSet<String> = DEFAULT_DENYLIST.iter().map(|s| (*s).to_string()).collect();

    if let Some(home) = home_dir() {
        let policy_path = home
            .join(".aws")
            .join("aws-api-mcp")
            .join("mcp-security-policy.json");
        if let Ok(content) = fs::read_to_string(policy_path) {
            if let Ok(parsed) = serde_json::from_str::<PolicyFile>(&content) {
                for entry in parsed.policy.deny_list {
                    let norm = normalize_api_call(&entry);
                    if !norm.is_empty() {
                        set.insert(norm);
                    }
                }
            }
        }
    }

    set
}

fn normalize_api_call(raw: &str) -> String {
    raw.split_whitespace()
        .map(|s| s.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Tokenizes a command line safely without invoking any shell.
/// Rejects shell control operators (`|`, `>`, `<`, `;`, `&&`, `||`, `$()`, backticks, newlines).
pub fn tokenize_cli_command(input: &str) -> Result<Vec<String>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("命令不能为空".to_string());
    }
    if trimmed.contains('\n') || trimmed.contains('\r') {
        return Err("安全拦截：不允许包含换行符的多行命令".to_string());
    }

    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut chars = trimmed.chars().peekable();

    while let Some(ch) = chars.next() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }

        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                current.push(ch);
            }
            continue;
        }

        if in_double {
            match ch {
                '\\' => {
                    if let Some(next) = chars.peek().copied() {
                        if matches!(next, '"' | '\\' | '$' | '`') {
                            escaped = true;
                        } else {
                            current.push('\\');
                        }
                    } else {
                        current.push('\\');
                    }
                }
                '"' => in_double = false,
                '$' => {
                    if chars.peek() == Some(&'(') {
                        return Err("安全拦截：禁止命令替换 $()".to_string());
                    }
                    return Err("安全拦截：禁止环境变量展开 $".to_string());
                }
                '`' => return Err("安全拦截：禁止反引号命令替换".to_string()),
                _ => current.push(ch),
            }
            continue;
        }

        match ch {
            '\'' => in_single = true,
            '"' => in_double = true,
            '\\' => escaped = true,
            ' ' | '\t' => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            '|' | ';' | '>' | '<' | '&' => {
                return Err(format!("安全拦截：禁止 Shell 操作符 `{ch}`"));
            }
            '`' => {
                return Err("安全拦截：禁止反引号命令替换".to_string());
            }
            '$' => {
                return Err("安全拦截：禁止命令替换 $() 或变量展开 $".to_string());
            }
            _ => current.push(ch),
        }
    }

    if in_single || in_double {
        return Err("命令语法错误：引号未闭合".to_string());
    }
    if escaped {
        return Err("命令语法错误：末尾存在未完成的转义符 \\".to_string());
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Ok(tokens)
}

pub fn parse_aws_command(cli_command: &str) -> Result<ParsedCliCommand, String> {
    let tokens = tokenize_cli_command(cli_command)?;
    if tokens.is_empty() || !tokens[0].eq_ignore_ascii_case("aws") {
        return Err("命令必须以 `aws` 开头".to_string());
    }
    if tokens.len() < 3 {
        return Err("命令格式不完整，至少需要 `aws <service> <operation>`".to_string());
    }

    let service = tokens[1].to_ascii_lowercase();
    let operation = tokens[2].to_ascii_lowercase();

    if service.starts_with('-') || operation.starts_with('-') {
        return Err("安全拦截：请将 --region 等参数放在 `aws <service> <operation>` 之后".to_string());
    }

    let args = tokens[3..].to_vec();
    let mut has_profile_flag = false;
    let mut has_region_flag = false;
    let mut has_output_flag = false;
    let mut has_max_items_flag = false;
    let mut has_local_file_ref = false;

    for arg in &args {
        if arg == "--profile" || arg.starts_with("--profile=") {
            has_profile_flag = true;
        } else if arg == "--region" || arg.starts_with("--region=") {
            has_region_flag = true;
        } else if arg == "--output" || arg.starts_with("--output=") {
            has_output_flag = true;
        } else if arg == "--max-items" || arg.starts_with("--max-items=") {
            has_max_items_flag = true;
        }

        let lower = arg.to_ascii_lowercase();
        if lower.contains("file://") || lower.contains("fileb://") {
            has_local_file_ref = true;
        }
    }

    Ok(ParsedCliCommand {
        service,
        operation,
        args,
        has_profile_flag,
        has_region_flag,
        has_output_flag,
        has_max_items_flag,
        has_local_file_ref,
    })
}

pub fn is_read_only_operation(service: &str, operation: &str) -> bool {
    read_only_index()
        .get(service)
        .is_some_and(|ops| ops.contains(operation))
}

pub fn check_command_policy(
    parsed: &ParsedCliCommand,
    denylist: &HashSet<String>,
) -> Result<(), String> {
    if parsed.has_profile_flag {
        return Err(
            "安全拦截：禁止在 cli_command 中传入 --profile，请通过工具参数 `profile` 指定（需符合当前连接允许范围）"
                .to_string(),
        );
    }

    if parsed.has_local_file_ref {
        return Err(
            "安全拦截：禁止通过 file:// 或 fileb:// 引用本机文件（防止读取敏感凭证文件）"
                .to_string(),
        );
    }

    let api_call = format!("aws {} {}", parsed.service, parsed.operation);
    if denylist.contains(&api_call) {
        return Err(format!(
            "安全策略拒绝：`{api_call}` 命中敏感/禁用操作黑名单"
        ));
    }

    if !is_read_only_operation(&parsed.service, &parsed.operation) {
        return Err(format!(
            "只读策略拒绝：`{api_call}` 不属于只读操作，当前插件强制开启只读模式"
        ));
    }

    Ok(())
}

pub fn list_allowed_profiles(
    aws_manager: &AwsLoginManager,
    scope: Option<&ConnectionScope>,
) -> Result<Vec<AwsProfileStatus>, String> {
    let loaded = config::load_config().map_err(|e| e.message)?;
    let mut profiles = aws_manager.list_profiles(&loaded.config.presets.aws_profiles);
    if let Some(sc) = scope {
        profiles.retain(|p| sc.matches_aws_profile(&p.name, p.sso_account_id.as_deref()));
    }
    Ok(profiles)
}

fn resolve_profile(
    requested: Option<&str>,
    allowed: &[AwsProfileStatus],
) -> Result<AwsProfileStatus, String> {
    if allowed.is_empty() {
        return Err(
            "当前连接允许范围内没有可用的 AWS Profile。请检查 ~/.aws/config 以及 DBX 连接配置中的 aws_account_id / aws_profile_filter。"
                .to_string(),
        );
    }

    if let Some(name) = requested.map(str::trim).filter(|s| !s.is_empty()) {
        return allowed
            .iter()
            .find(|p| p.name == name)
            .cloned()
            .ok_or_else(|| {
                let names: Vec<&str> = allowed.iter().map(|p| p.name.as_str()).collect();
                format!(
                    "安全拦截：Profile `{name}` 不在当前连接允许范围内。允许的 Profile：{names:?}"
                )
            });
    }

    if allowed.len() == 1 {
        return Ok(allowed[0].clone());
    }

    let names: Vec<&str> = allowed.iter().map(|p| p.name.as_str()).collect();
    Err(format!(
        "存在多个可用 AWS Profile，请先调用 list_aws_profiles 并向用户确认要使用哪一个。可选：{names:?}"
    ))
}

pub fn execute_batch(
    aws_manager: &AwsLoginManager,
    scope: Option<&ConnectionScope>,
    commands: &[String],
    requested_profile: Option<&str>,
    requested_region: Option<&str>,
    max_results: Option<u64>,
) -> Result<Vec<CallAwsResult>, String> {
    if commands.is_empty() {
        return Err("cli_command 不能为空".to_string());
    }
    if commands.len() > MAX_BATCH_COMMANDS {
        return Err(format!("批量命令数量超过上限（最多 {MAX_BATCH_COMMANDS} 条）"));
    }

    let loaded = config::load_config().map_err(|e| e.message)?;
    let aws_cli = loaded.config.settings.aws_cli_path;
    let allowed = list_allowed_profiles(aws_manager, scope)?;
    let profile = resolve_profile(requested_profile, &allowed)?;

    if profile.status == "expired" {
        return Err(format!(
            "AWS Profile `{}` 的 SSO Token 已过期，请先打开 DBX 桌面端 → Yobuzo 环境工作台 → AWS SSO 面板点击「登录」后再试。",
            profile.name
        ));
    }

    let default_region = requested_region
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| profile.region.clone())
        .unwrap_or_else(|| DEFAULT_REGION.to_string());

    let denylist = load_denylist();
    let mut results = Vec::with_capacity(commands.len());

    for raw_cmd in commands {
        let start = Instant::now();
        let parsed = match parse_aws_command(raw_cmd) {
            Ok(p) => p,
            Err(err) => {
                results.push(CallAwsResult {
                    cli_command: raw_cmd.clone(),
                    profile: Some(profile.name.clone()),
                    region: Some(default_region.clone()),
                    service: None,
                    operation: None,
                    duration_ms: start.elapsed().as_millis() as u64,
                    truncated: false,
                    response: None,
                    error: Some(err),
                });
                continue;
            }
        };

        if let Err(err) = check_command_policy(&parsed, &denylist) {
            results.push(CallAwsResult {
                cli_command: raw_cmd.clone(),
                profile: Some(profile.name.clone()),
                region: Some(default_region.clone()),
                service: Some(parsed.service),
                operation: Some(parsed.operation),
                duration_ms: start.elapsed().as_millis() as u64,
                truncated: false,
                response: None,
                error: Some(err),
            });
            continue;
        }

        let mut cmd = hidden_command(&aws_cli);
        cmd.arg(&parsed.service)
            .arg(&parsed.operation)
            .args(&parsed.args)
            .arg("--profile")
            .arg(&profile.name);

        if !parsed.has_region_flag {
            cmd.arg("--region").arg(&default_region);
        }
        if !parsed.has_output_flag && parsed.service != "s3" {
            cmd.arg("--output").arg("json");
        }
        if let Some(limit) = max_results {
            if !parsed.has_max_items_flag && parsed.service != "s3" {
                cmd.arg("--max-items").arg(limit.to_string());
            }
        }

        // Disable interactive pager
        cmd.env("AWS_PAGER", "").stdin(Stdio::null());

        let output = cmd.output();
        let duration_ms = start.elapsed().as_millis() as u64;

        match output {
            Ok(out) if out.status.success() => {
                let raw_stdout = String::from_utf8_lossy(&out.stdout);
                let (text, truncated) = if raw_stdout.len() > MAX_OUTPUT_BYTES {
                    let mut end = MAX_OUTPUT_BYTES;
                    while !raw_stdout.is_char_boundary(end) {
                        end -= 1;
                    }
                    (raw_stdout[..end].to_string(), true)
                } else {
                    (raw_stdout.to_string(), false)
                };

                let response_val = if truncated {
                    json!({
                        "raw": text,
                        "note": format!("输出超过 {MAX_OUTPUT_BYTES} 字节已截断，请使用 --query 或 --max-items 缩小范围")
                    })
                } else if text.trim().is_empty() {
                    json!({})
                } else {
                    serde_json::from_str::<Value>(&text)
                        .unwrap_or_else(|_| Value::String(text.trim().to_string()))
                };

                results.push(CallAwsResult {
                    cli_command: raw_cmd.clone(),
                    profile: Some(profile.name.clone()),
                    region: Some(default_region.clone()),
                    service: Some(parsed.service),
                    operation: Some(parsed.operation),
                    duration_ms,
                    truncated,
                    response: Some(response_val),
                    error: None,
                });
            }
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let err_msg = if !stderr.is_empty() {
                    stderr
                } else if !stdout.is_empty() {
                    stdout
                } else {
                    format!("AWS CLI 退出异常 ({:?})", out.status.code())
                };
                results.push(CallAwsResult {
                    cli_command: raw_cmd.clone(),
                    profile: Some(profile.name.clone()),
                    region: Some(default_region.clone()),
                    service: Some(parsed.service),
                    operation: Some(parsed.operation),
                    duration_ms,
                    truncated: false,
                    response: None,
                    error: Some(err_msg),
                });
            }
            Err(err) => {
                results.push(CallAwsResult {
                    cli_command: raw_cmd.clone(),
                    profile: Some(profile.name.clone()),
                    region: Some(default_region.clone()),
                    service: Some(parsed.service),
                    operation: Some(parsed.operation),
                    duration_ms,
                    truncated: false,
                    response: None,
                    error: Some(format!("启动 AWS CLI ({aws_cli}) 失败: {err}")),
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
    fn rejects_shell_operators_and_substitution() {
        assert!(tokenize_cli_command("aws ec2 describe-instances | grep foo").is_err());
        assert!(tokenize_cli_command("aws s3 ls; rm -rf /").is_err());
        assert!(tokenize_cli_command("aws ec2 describe-instances > out.txt").is_err());
        assert!(tokenize_cli_command("aws ec2 describe-instances --ids $(cat x)").is_err());
        assert!(tokenize_cli_command("aws ec2 describe-instances --ids `id`").is_err());
        assert!(tokenize_cli_command("aws ec2 describe-instances && echo hi").is_err());
        assert!(tokenize_cli_command("aws s3 ls\naws iam list-users").is_err());
    }

    #[test]
    fn parses_quoted_query_expression() {
        let parsed = parse_aws_command(
            "aws ec2 describe-instances --query 'Reservations[].Instances[].InstanceId'",
        )
        .unwrap();
        assert_eq!(parsed.service, "ec2");
        assert_eq!(parsed.operation, "describe-instances");
        assert_eq!(
            parsed.args,
            vec!["--query", "Reservations[].Instances[].InstanceId"]
        );
        assert!(!parsed.has_profile_flag);
    }

    #[test]
    fn blocks_profile_flag_and_local_file_refs() {
        let denylist = load_denylist();
        let p_profile = parse_aws_command("aws sts get-caller-identity --profile prod").unwrap();
        assert!(check_command_policy(&p_profile, &denylist).is_err());

        let p_file =
            parse_aws_command("aws ec2 describe-instances --cli-input-json file://C:/secret.json")
                .unwrap();
        assert!(check_command_policy(&p_file, &denylist).is_err());
    }

    #[test]
    fn enforces_read_only_and_denylist() {
        let denylist: HashSet<String> = DEFAULT_DENYLIST.iter().map(|s| (*s).to_string()).collect();

        let ok = parse_aws_command("aws rds describe-db-instances").unwrap();
        assert!(check_command_policy(&ok, &denylist).is_ok());

        let s3_ls = parse_aws_command("aws s3 ls s3://my-bucket").unwrap();
        assert!(check_command_policy(&s3_ls, &denylist).is_ok());

        let secret = parse_aws_command("aws secretsmanager get-secret-value --secret-id x").unwrap();
        assert!(check_command_policy(&secret, &denylist).is_err());

        let param = parse_aws_command("aws ssm get-parameter --name /prod/db").unwrap();
        assert!(check_command_policy(&param, &denylist).is_err());

        let write = parse_aws_command("aws ec2 terminate-instances --instance-ids i-123").unwrap();
        assert!(check_command_policy(&write, &denylist).is_err());

        let s3_cp = parse_aws_command("aws s3 cp s3://a/b ./b").unwrap();
        assert!(check_command_policy(&s3_cp, &denylist).is_err());

        // Exact metadata lookup (fail-closed): unknown/fake get-* or list-* ops must be denied
        let fake_get = parse_aws_command("aws ec2 get-nonexistent-operation").unwrap();
        assert!(check_command_policy(&fake_get, &denylist).is_err());

        // Credential-issuing overrides must be denied even if AWS marks them ReadOnly
        let assume_root = parse_aws_command("aws sts assume-root --target-principal x").unwrap();
        assert!(check_command_policy(&assume_root, &denylist).is_err());

        let rds_token = parse_aws_command("aws rds generate-db-auth-token --hostname x").unwrap();
        assert!(check_command_policy(&rds_token, &denylist).is_err());

        let sso_creds = parse_aws_command("aws sso get-role-credentials").unwrap();
        assert!(check_command_policy(&sso_creds, &denylist).is_err());

        // Exact known read-only ops outside naive prefixes
        let ddb_query = parse_aws_command("aws dynamodb query --table-name orders").unwrap();
        assert!(check_command_policy(&ddb_query, &denylist).is_ok());

        let logs_filter = parse_aws_command("aws logs filter-log-events --log-group-name x").unwrap();
        assert!(check_command_policy(&logs_filter, &denylist).is_ok());
    }
}
