use std::collections::HashMap;
use std::process::Stdio;
use std::thread;

use dbx_plugin_sdk::{PluginEmitter, PluginError};
use serde::Serialize;
use serde_json::{json, Value};

use crate::process_util::hidden_command;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SfOrgInfo {
    pub username: String,
    pub alias: Option<String>,
    pub org_id: Option<String>,
    pub instance_url: Option<String>,
    pub connected_status: String,
    pub is_default_username: bool,
    pub is_default_dev_hub_username: bool,
    pub is_scratch: bool,
    pub is_sandbox: bool,
    pub is_dev_hub: bool,
    pub expiration_date: Option<String>,
    pub category: String,
    pub pinned: bool,
}

pub fn list_orgs(
    sf_cli: &str,
    skip_connection_status: bool,
    pinned_aliases: &[String],
    hide_expired_scratch: bool,
) -> Result<Vec<SfOrgInfo>, PluginError> {
    let mut args = vec!["org", "list", "--json"];
    if skip_connection_status {
        args.push("--skip-connection-status");
    }

    let output = hidden_command(sf_cli)
        .env("NODE_NO_WARNINGS", "1")
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| PluginError::new(-32000, format!("无法启动 sf CLI ({sf_cli}): {err}")))?;

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let json_slice = extract_json_object(&stdout_str).ok_or_else(|| {
        let stderr_str = String::from_utf8_lossy(&output.stderr).trim().to_string();
        PluginError::new(
            -32000,
            if stderr_str.is_empty() {
                format!("sf org list 未返回有效的 JSON: {}", stdout_str.trim())
            } else {
                format!("sf org list 执行失败: {stderr_str}")
            },
        )
    })?;

    let root: Value = serde_json::from_str(json_slice)
        .map_err(|err| PluginError::new(-32000, format!("解析 sf org list JSON 失败: {err}")))?;

    if root.get("status").and_then(Value::as_i64) != Some(0) {
        let msg = root
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("sf org list returned non-zero status");
        return Err(PluginError::new(-32000, msg));
    }

    let result = root.get("result").unwrap_or(&Value::Null);
    let mut map: HashMap<String, SfOrgInfo> = HashMap::new();

    let buckets = [
        ("devHubs", "DevHub"),
        ("sandboxes", "Sandbox"),
        ("nonScratchOrgs", "Org"),
        ("scratchOrgs", "Scratch"),
        ("other", "Other"),
    ];

    for (key, category) in buckets {
        let Some(arr) = result.get(key).and_then(Value::as_array) else {
            continue;
        };
        for item in arr {
            let Some(username) = item.get("username").and_then(Value::as_str) else {
                continue;
            };
            let alias = item
                .get("alias")
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty());
            let is_scratch = category == "Scratch"
                || item
                    .get("isScratch")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
            let is_expired = item
                .get("isExpired")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if hide_expired_scratch && is_scratch && is_expired {
                continue;
            }

            let connected_status = item
                .get("connectedStatus")
                .and_then(Value::as_str)
                .unwrap_or(if skip_connection_status {
                    "Unknown"
                } else {
                    "Disconnected"
                })
                .to_string();

            let pinned = alias
                .as_ref()
                .map(|a| pinned_aliases.iter().any(|p| p == a))
                .unwrap_or(false)
                || pinned_aliases.iter().any(|p| p == username);

            let info = SfOrgInfo {
                username: username.to_string(),
                alias,
                org_id: item
                    .get("orgId")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string()),
                instance_url: item
                    .get("instanceUrl")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string()),
                connected_status,
                is_default_username: item
                    .get("isDefaultUsername")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                is_default_dev_hub_username: item
                    .get("isDefaultDevHubUsername")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                is_scratch,
                is_sandbox: category == "Sandbox"
                    || item
                        .get("isSandbox")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                is_dev_hub: category == "DevHub"
                    || item
                        .get("isDevHub")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                expiration_date: item
                    .get("expirationDate")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string()),
                category: category.to_string(),
                pinned,
            };

            map.entry(username.to_string()).or_insert(info);
        }
    }

    let mut list: Vec<SfOrgInfo> = map.into_values().collect();
    list.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.is_default_username.cmp(&a.is_default_username))
            .then_with(|| {
                a.alias
                    .as_deref()
                    .unwrap_or(&a.username)
                    .to_lowercase()
                    .cmp(&b.alias.as_deref().unwrap_or(&b.username).to_lowercase())
            })
    });

    Ok(list)
}

pub fn open_org(sf_cli: &str, target: &str, path: Option<&str>) -> Result<Value, PluginError> {
    let target_trimmed = target.trim();
    if target_trimmed.is_empty() {
        return Err(PluginError::new(-32602, "Org alias 或 username 不能为空"));
    }

    let mut args = vec!["org", "open", "-o", target_trimmed, "--json"];
    let path_trimmed = path.unwrap_or("").trim();
    if !path_trimmed.is_empty() {
        args.push("-p");
        args.push(path_trimmed);
    }

    let output = hidden_command(sf_cli)
        .env("NODE_NO_WARNINGS", "1")
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| PluginError::new(-32000, format!("执行 sf org open 失败: {err}")))?;

    if !output.status.success() {
        let msg = extract_sf_error(&output);
        return Err(PluginError::new(
            -32000,
            if msg.is_empty() {
                "sf org open 失败".to_string()
            } else {
                msg
            },
        ));
    }

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let url = extract_json_object(&stdout_str)
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .and_then(|v| {
            v.get("result")
                .and_then(|r| r.get("url"))
                .and_then(Value::as_str)
                .map(|s| s.to_string())
        });

    Ok(json!({
        "opened": true,
        "target": target_trimmed,
        "url": url,
    }))
}

pub fn login_org_web(
    sf_cli: &str,
    alias: Option<&str>,
    instance_url: Option<&str>,
    set_default: bool,
    set_default_dev_hub: bool,
    emitter: PluginEmitter,
) -> Result<Value, PluginError> {
    let mut args: Vec<String> = vec!["org".into(), "login".into(), "web".into()];
    if let Some(a) = alias.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("-a".into());
        args.push(a.to_string());
    }
    if let Some(u) = instance_url.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("-r".into());
        args.push(u.to_string());
    }
    if set_default {
        args.push("--set-default".into());
    }
    if set_default_dev_hub {
        args.push("--set-default-dev-hub".into());
    }

    let cli = sf_cli.to_string();
    let alias_owned = alias.map(|s| s.to_string());
    thread::spawn(move || {
        let res = hidden_command(&cli)
            .args(&args)
            .stdin(Stdio::null())
            .output();
        let (ok, err_msg) = match res {
            Ok(out) if out.status.success() => (true, None),
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                (
                    false,
                    Some(if err.is_empty() {
                        "sf org login web 失败".to_string()
                    } else {
                        err
                    }),
                )
            }
            Err(err) => (false, Some(format!("无法启动 sf CLI: {err}"))),
        };

        let _ = emitter.event(
            "dashboard/sf-login",
            json!({
                "alias": alias_owned,
                "success": ok,
                "error": err_msg,
            }),
        );
    });

    Ok(json!({ "started": true }))
}

fn extract_sf_error(output: &std::process::Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    if let Some(json_slice) = extract_json_object(&stdout) {
        if let Ok(val) = serde_json::from_str::<Value>(json_slice) {
            if let Some(msg) = val.get("message").and_then(Value::as_str) {
                let trimmed = msg.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
            if let Some(name) = val.get("name").and_then(Value::as_str) {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let cleaned_stderr: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty()
                && !l.contains("DeprecationWarning")
                && !l.contains("--trace-deprecation")
                && !l.contains("NODE_TLS_REJECT_UNAUTHORIZED")
        })
        .collect();
    if !cleaned_stderr.is_empty() {
        return cleaned_stderr.join(" ");
    }
    let raw_stdout = stdout.trim();
    if !raw_stdout.is_empty() {
        return raw_stdout.to_string();
    }
    stderr.trim().to_string()
}

pub fn set_default_org(sf_cli: &str, target: &str) -> Result<Value, PluginError> {
    let target_trimmed = target.trim();
    if target_trimmed.is_empty() {
        return Err(PluginError::new(-32602, "Target org 不能为空"));
    }
    let kv = format!("target-org={target_trimmed}");
    let output = hidden_command(sf_cli)
        .env("NODE_NO_WARNINGS", "1")
        .args(["config", "set", &kv, "--global", "--json"])
        .stdin(Stdio::null())
        .output()
        .map_err(|err| PluginError::new(-32000, format!("执行 sf config set 失败: {err}")))?;

    if !output.status.success() {
        return Err(PluginError::new(-32000, extract_sf_error(&output)));
    }

    Ok(json!({ "success": true, "target": target_trimmed }))
}

pub fn set_default_dev_hub(sf_cli: &str, target: &str) -> Result<Value, PluginError> {
    let target_trimmed = target.trim();
    if target_trimmed.is_empty() {
        return Err(PluginError::new(-32602, "Target DevHub 不能为空"));
    }
    let kv = format!("target-dev-hub={target_trimmed}");
    let output = hidden_command(sf_cli)
        .env("NODE_NO_WARNINGS", "1")
        .args(["config", "set", &kv, "--global", "--json"])
        .stdin(Stdio::null())
        .output()
        .map_err(|err| PluginError::new(-32000, format!("执行 sf config set 失败: {err}")))?;

    if !output.status.success() {
        return Err(PluginError::new(-32000, extract_sf_error(&output)));
    }

    Ok(json!({ "success": true, "target": target_trimmed }))
}

pub fn display_org(sf_cli: &str, target: &str, verbose: bool) -> Result<Value, PluginError> {
    let target_trimmed = target.trim();
    if target_trimmed.is_empty() {
        return Err(PluginError::new(-32602, "Target org 不能为空"));
    }

    let mut args = vec!["org", "display", "-o", target_trimmed, "--json"];
    if verbose {
        args.push("--verbose");
    }

    let output = hidden_command(sf_cli)
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| PluginError::new(-32000, format!("执行 sf org display 失败: {err}")))?;

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let parsed_root: Option<Value> = extract_json_object(&stdout_str)
        .and_then(|s| serde_json::from_str::<Value>(s).ok());

    if !output.status.success() {
        let msg = parsed_root
            .as_ref()
            .and_then(|v| v.get("message").and_then(Value::as_str))
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                if err.is_empty() {
                    "sf org display 失败".to_string()
                } else {
                    err
                }
            });
        let lower = msg.to_lowercase();
        let needs_relogin = lower.contains("refreshtoken")
            || lower.contains("refresh token")
            || lower.contains("invalid_grant")
            || lower.contains("expired access/refresh token");
        return Ok(json!({
            "refreshed": false,
            "needsRelogin": needs_relogin,
            "target": target_trimmed,
            "error": msg,
        }));
    }

    let result = parsed_root
        .as_ref()
        .and_then(|v| v.get("result"))
        .cloned()
        .unwrap_or_else(|| json!({}));

    Ok(json!({
        "refreshed": true,
        "needsRelogin": false,
        "target": target_trimmed,
        "org": result,
    }))
}

pub fn set_alias(sf_cli: &str, alias: &str, username: &str) -> Result<Value, PluginError> {
    let alias_trimmed = alias.trim();
    let user_trimmed = username.trim();
    if alias_trimmed.is_empty() || user_trimmed.is_empty() {
        return Err(PluginError::new(-32602, "Alias 和 Username 不能为空"));
    }
    let kv = format!("{alias_trimmed}={user_trimmed}");
    let output = hidden_command(sf_cli)
        .env("NODE_NO_WARNINGS", "1")
        .args(["alias", "set", &kv, "--json"])
        .stdin(Stdio::null())
        .output()
        .map_err(|err| PluginError::new(-32000, format!("执行 sf alias set 失败: {err}")))?;

    if !output.status.success() {
        return Err(PluginError::new(-32000, extract_sf_error(&output)));
    }

    Ok(json!({ "success": true, "alias": alias_trimmed, "username": user_trimmed }))
}

pub fn delete_scratch_org(sf_cli: &str, target: &str) -> Result<Value, PluginError> {
    let target_trimmed = target.trim();
    if target_trimmed.is_empty() {
        return Err(PluginError::new(-32602, "Target org 不能为空"));
    }
    let output = hidden_command(sf_cli)
        .env("NODE_NO_WARNINGS", "1")
        .args(["org", "delete", "scratch", "-o", target_trimmed, "--no-prompt", "--json"])
        .stdin(Stdio::null())
        .output()
        .map_err(|err| PluginError::new(-32000, format!("执行 sf org delete scratch 失败: {err}")))?;

    if !output.status.success() {
        return Err(PluginError::new(-32000, extract_sf_error(&output)));
    }

    Ok(json!({ "deleted": true, "target": target_trimmed }))
}

pub fn logout_org(sf_cli: &str, target: &str) -> Result<Value, PluginError> {
    let target_trimmed = target.trim();
    if target_trimmed.is_empty() {
        return Err(PluginError::new(-32602, "Target org 不能为空"));
    }
    let output = hidden_command(sf_cli)
        .env("NODE_NO_WARNINGS", "1")
        .args(["org", "logout", "-o", target_trimmed, "--no-prompt", "--json"])
        .stdin(Stdio::null())
        .output()
        .map_err(|err| PluginError::new(-32000, format!("执行 sf org logout 失败: {err}")))?;

    if !output.status.success() {
        return Err(PluginError::new(-32000, extract_sf_error(&output)));
    }

    Ok(json!({ "success": true, "target": target_trimmed }))
}

fn extract_json_object(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end >= start {
        Some(&text[start..=end])
    } else {
        None
    }
}
