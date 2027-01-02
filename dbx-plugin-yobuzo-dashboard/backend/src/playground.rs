use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use dbx_plugin_sdk::PluginError;
use serde_json::{json, Value};

use crate::config::{self, PlaygroundConfig, PlaygroundPathsConfig};

const EMBEDDED_DEFAULT_CATALOG: &str = include_str!("../../assets/data/api-catalog.json");
const EMBEDDED_DEFAULT_SCRIPT: &str = include_str!("../../assets/scripts/generate_api_catalog.py");
const EMBEDDED_SUMMARY_JA: &str = include_str!("../../assets/data/summary-ja.json");

const DEFAULT_WORKSPACE_ROOT: &str = r"C:\workspace\Yobuzou\github";

fn default_scan_paths() -> PlaygroundPathsConfig {
    let base = PathBuf::from(DEFAULT_WORKSPACE_ROOT);
    PlaygroundPathsConfig {
        server_root: base.join("YOBUZO_SERVER").to_string_lossy().to_string(),
        plus_root: base.join("YOBUZO_PLUS").to_string_lossy().to_string(),
        app_root: base.join("YOBUZO_APP").to_string_lossy().to_string(),
        admin_root: base.join("YOBUZO_ADMIN").to_string_lossy().to_string(),
        desk_root: base.join("YOBUZO_DESK").to_string_lossy().to_string(),
        user_root: base.join("YOBUZO_USER").to_string_lossy().to_string(),
        aws_root: base.join("YOBUZO_AWS").to_string_lossy().to_string(),
        sf_root: base.join("888-itforce-office").to_string_lossy().to_string(),
    }
}

pub fn dynamic_catalog_path() -> PathBuf {
    config::data_dir().join("api-catalog.json")
}

fn ensure_bundled_script() -> Result<PathBuf, PluginError> {
    // 1. Prefer packaged/workspace assets/scripts/generate_api_catalog.py if present next to cwd or exe
    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join("assets").join("scripts").join("generate_api_catalog.py");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin_dir) = exe.parent() {
            if let Some(plugin_root) = bin_dir.parent() {
                let candidate = plugin_root
                    .join("assets")
                    .join("scripts")
                    .join("generate_api_catalog.py");
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
    }

    // 2. Materialize embedded script into plugin data dir
    let dir = config::data_dir().join("scripts");
    fs::create_dir_all(&dir)
        .map_err(|e| PluginError::new(-32000, format!("创建内置脚本目录失败: {e}")))?;
    let script_path = dir.join("generate_api_catalog.py");
    fs::write(&script_path, EMBEDDED_DEFAULT_SCRIPT.as_bytes())
        .map_err(|e| PluginError::new(-32000, format!("写入内置扫描脚本失败: {e}")))?;
    Ok(script_path)
}

fn ensure_summary_ja_path() -> Option<PathBuf> {
    let dir = config::data_dir().join("scripts");
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("summary-ja.json");
    if !path.is_file() {
        let _ = fs::write(&path, EMBEDDED_SUMMARY_JA.as_bytes());
    }
    if path.is_file() {
        Some(path)
    } else {
        None
    }
}

fn merge_paths(saved: &PlaygroundPathsConfig, defaults: &PlaygroundPathsConfig) -> PlaygroundPathsConfig {
    let pick = |a: &str, b: &str| {
        if a.trim().is_empty() {
            b.to_string()
        } else {
            a.trim().to_string()
        }
    };
    PlaygroundPathsConfig {
        server_root: pick(&saved.server_root, &defaults.server_root),
        plus_root: pick(&saved.plus_root, &defaults.plus_root),
        app_root: pick(&saved.app_root, &defaults.app_root),
        admin_root: pick(&saved.admin_root, &defaults.admin_root),
        desk_root: pick(&saved.desk_root, &defaults.desk_root),
        user_root: pick(&saved.user_root, &defaults.user_root),
        aws_root: pick(&saved.aws_root, &defaults.aws_root),
        sf_root: pick(&saved.sf_root, &defaults.sf_root),
    }
}

pub fn get_paths() -> Result<Value, PluginError> {
    let loaded = config::load_config()?;
    let defaults = default_scan_paths();
    let default_script = ensure_bundled_script()?
        .to_string_lossy()
        .to_string();
    let saved_pg = &loaded.config.playground;
    let effective_script = if saved_pg.script_path.trim().is_empty() {
        default_script.clone()
    } else {
        saved_pg.script_path.trim().to_string()
    };
    let effective_paths = merge_paths(&saved_pg.paths, &defaults);

    Ok(json!({
        "ok": true,
        "scriptPath": effective_script,
        "defaultScriptPath": default_script,
        "paths": effective_paths,
        "defaultPaths": defaults,
        "catalogPath": dynamic_catalog_path().to_string_lossy(),
    }))
}

pub fn get_catalog() -> Result<Value, PluginError> {
    let loaded = config::load_config()?;

    // 1. Dynamic catalog generated inside plugin data dir
    let dyn_path = dynamic_catalog_path();
    if dyn_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&dyn_path) {
            if !raw.trim().is_empty() {
                return Ok(json!({
                    "ok": true,
                    "source": "dynamic",
                    "path": dyn_path.to_string_lossy(),
                    "catalogJson": raw,
                }));
            }
        }
    }

    // 2. Explicit custom catalog path from playground or settings.apiCatalogPath
    let custom_path = if !loaded.config.playground.catalog_path.trim().is_empty() {
        loaded.config.playground.catalog_path.trim()
    } else {
        loaded.config.settings.api_catalog_path.trim()
    };
    if !custom_path.is_empty() {
        if let Ok(raw) = fs::read_to_string(custom_path) {
            if !raw.trim().is_empty() {
                return Ok(json!({
                    "ok": true,
                    "source": "external",
                    "path": custom_path,
                    "catalogJson": raw,
                }));
            }
        }
    }

    // 3. Bundled default catalog
    Ok(json!({
        "ok": true,
        "source": "builtin",
        "path": "",
        "catalogJson": EMBEDDED_DEFAULT_CATALOG,
    }))
}

pub fn save_catalog_route(params: &Value) -> Result<Value, PluginError> {
    let target_id = params
        .get("routeId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let next_route = params
        .get("route")
        .cloned()
        .ok_or_else(|| PluginError::new(-32602, "缺少 route 对象参数"))?;
    if !next_route.is_object() {
        return Err(PluginError::new(-32602, "route 必须是 JSON 对象"));
    }

    let current = get_catalog()?;
    let raw_catalog = current
        .get("catalogJson")
        .and_then(Value::as_str)
        .ok_or_else(|| PluginError::new(-32000, "无法读取当前 api-catalog.json"))?;
    let mut catalog_val: Value = serde_json::from_str(raw_catalog)
        .map_err(|e| PluginError::new(-32000, format!("解析 api-catalog.json 失败: {e}")))?;

    let routes = catalog_val
        .get_mut("routes")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| PluginError::new(-32000, "api-catalog.json 中缺少 routes 数组"))?;

    let next_id = next_route
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let lookup_id = if !target_id.is_empty() {
        target_id.as_str()
    } else {
        next_id.as_str()
    };

    let idx = routes.iter().position(|r| {
        r.get("id").and_then(Value::as_str) == Some(lookup_id)
    });

    if let Some(i) = idx {
        routes[i] = next_route.clone();
    } else {
        return Err(PluginError::new(
            -32000,
            format!("未在 api-catalog.json 中找到 route: {lookup_id}"),
        ));
    }

    let dyn_path = dynamic_catalog_path();
    if let Some(parent) = dyn_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| PluginError::new(-32000, format!("创建目录失败: {e}")))?;
    }
    if dyn_path.is_file() {
        let bak_path = dyn_path.with_extension("json.bak");
        let _ = fs::copy(&dyn_path, &bak_path);
    }

    let out = serde_json::to_string_pretty(&catalog_val)
        .map_err(|e| PluginError::new(-32000, format!("序列化失败: {e}")))?;
    fs::write(&dyn_path, out)
        .map_err(|e| PluginError::new(-32000, format!("写入 api-catalog.json 失败: {e}")))?;

    Ok(json!({
        "ok": true,
        "path": dyn_path.to_string_lossy(),
        "route": next_route,
    }))
}

pub fn load_catalog_routes_for_monitor() -> Option<(String, String, Value)> {
    let dyn_path = dynamic_catalog_path();
    if dyn_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&dyn_path) {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                let routes = if val.is_array() {
                    val
                } else {
                    val.get("routes").cloned().unwrap_or(Value::Null)
                };
                if routes.is_array() {
                    return Some((
                        "playground".to_string(),
                        dyn_path.to_string_lossy().to_string(),
                        routes,
                    ));
                }
            }
        }
    }
    None
}

fn find_python_cmd() -> Option<(&'static str, Vec<&'static str>)> {
    let candidates: [(&str, Vec<&str>); 3] = [
        ("python", vec![]),
        ("py", vec!["-3"]),
        ("python3", vec![]),
    ];
    for (bin, extra) in candidates {
        let mut cmd = Command::new(bin);
        for arg in &extra {
            cmd.arg(arg);
        }
        cmd.arg("--version");
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                return Some((bin, extra));
            }
        }
    }
    None
}

pub fn regenerate(params: &Value) -> Result<Value, PluginError> {
    let default_script = ensure_bundled_script()?;
    let defaults = default_scan_paths();

    let raw_script = params
        .get("scriptPath")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let script_path = if raw_script.is_empty() {
        default_script.clone()
    } else {
        PathBuf::from(raw_script)
    };
    if !script_path.is_file() {
        return Err(PluginError::new(
            -32602,
            format!("指定的扫描脚本不存在: {}", script_path.display()),
        ));
    }

    let paths_val = params.get("paths").cloned().unwrap_or_else(|| json!({}));
    let parsed_paths: PlaygroundPathsConfig =
        serde_json::from_value(paths_val).unwrap_or_default();
    let effective_paths = merge_paths(&parsed_paths, &defaults);

    let (py_bin, py_prefix) = find_python_cmd()
        .ok_or_else(|| PluginError::new(-32000, "未在本机检测到可用的 Python (python / py -3 / python3)"))?;

    let out_path = dynamic_catalog_path();
    if let Some(parent) = out_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let mut cmd = Command::new(py_bin);
    for a in py_prefix {
        cmd.arg(a);
    }
    cmd.arg(&script_path);
    cmd.arg("--output").arg(&out_path);
    if let Some(sum_ja) = ensure_summary_ja_path() {
        cmd.arg("--summary-ja").arg(sum_ja);
    }
    let flags: [(&str, &str); 8] = [
        ("--server-root", &effective_paths.server_root),
        ("--plus-root", &effective_paths.plus_root),
        ("--app-root", &effective_paths.app_root),
        ("--admin-root", &effective_paths.admin_root),
        ("--desk-root", &effective_paths.desk_root),
        ("--user-root", &effective_paths.user_root),
        ("--aws-root", &effective_paths.aws_root),
        ("--sf-root", &effective_paths.sf_root),
    ];
    for (flag, val) in flags {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            cmd.arg(flag).arg(trimmed);
        }
    }
    cmd.env("PYTHONIOENCODING", "utf-8");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let started = Instant::now();
    let output = cmd
        .output()
        .map_err(|e| PluginError::new(-32000, format!("启动扫描脚本失败: {e}")))?;
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        return Err(PluginError::new(
            -32000,
            format!(
                "扫描脚本执行失败 (exit {:?}): {}",
                output.status.code(),
                if stderr.trim().is_empty() {
                    stdout.trim()
                } else {
                    stderr.trim()
                }
            ),
        ));
    }

    // Read generated catalog (prefer --output path, fallback to workspace default if custom external script ignored --output)
    let read_path = if out_path.is_file() {
        out_path.clone()
    } else {
        let fallback = Path::new(DEFAULT_WORKSPACE_ROOT)
            .join("tools")
            .join("api-playground")
            .join("data")
            .join("api-catalog.json");
        fallback
    };

    let raw_catalog = fs::read_to_string(&read_path).map_err(|e| {
        PluginError::new(
            -32000,
            format!("扫描完成但读取生成的 api-catalog.json 失败 ({}): {e}", read_path.display()),
        )
    })?;
    let catalog: Value = serde_json::from_str(&raw_catalog)
        .map_err(|e| PluginError::new(-32000, format!("解析生成的 api-catalog.json 失败: {e}")))?;

    // Persist to dynamic path if fallback was used
    if read_path != out_path {
        let _ = fs::write(&out_path, raw_catalog.as_bytes());
    }

    // Persist user-chosen scriptPath & scan paths into dashboard.yaml
    if params
        .get("saveToConfig")
        .and_then(Value::as_bool)
        .unwrap_or(true)
    {
        let _ = config::save_playground_config(PlaygroundConfig {
            script_path: script_path.to_string_lossy().to_string(),
            catalog_path: String::new(),
            paths: effective_paths.clone(),
        });
    }

    let diff = catalog
        .get("meta")
        .and_then(|m| m.get("diff"))
        .cloned()
        .unwrap_or_else(|| json!({ "added": [], "changed": [], "removed": [] }));
    let stats = catalog
        .get("meta")
        .and_then(|m| m.get("stats"))
        .cloned()
        .unwrap_or_else(|| json!({}));

    Ok(json!({
        "ok": true,
        "elapsedMs": elapsed_ms,
        "usedScript": script_path.to_string_lossy(),
        "usedPaths": effective_paths,
        "catalogPath": out_path.to_string_lossy(),
        "stdout": stdout,
        "diff": diff,
        "stats": stats,
        "catalogJson": raw_catalog,
    }))
}

fn is_loopback_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .unwrap_or(url);
    let host_port = rest.split('/').next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("").to_ascii_lowercase();
    host == "localhost" || host == "127.0.0.1" || host == "::1" || host.starts_with("[::1]")
}

pub fn detect_proxy_for_url(url: &str) -> Option<String> {
    if is_loopback_url(url) {
        return None;
    }
    let is_https = url.starts_with("https://");
    let env_keys: &[&str] = if is_https {
        &["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "HTTP_PROXY", "http_proxy"]
    } else {
        &["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]
    };
    for key in env_keys {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        // Fallback: read Windows System Proxy (WinINET) used by local VPN clients (Clash, v2rayN, etc.)
        let out = Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            ])
            .output()
            .ok()?;
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut enabled = false;
            let mut server = String::new();
            for line in text.lines() {
                let l = line.trim();
                if l.starts_with("ProxyEnable") && (l.ends_with("0x1") || l.ends_with(" 1")) {
                    enabled = true;
                } else if l.starts_with("ProxyServer") {
                    if let Some(val) = l.split_whitespace().last() {
                        server = val.trim().to_string();
                    }
                }
            }
            if enabled && !server.is_empty() {
                // Handle per-scheme format like "http=127.0.0.1:7897;https=127.0.0.1:7897"
                let picked = if server.contains('=') {
                    let target_scheme = if is_https { "https=" } else { "http=" };
                    server
                        .split(';')
                        .find_map(|part| part.trim().strip_prefix(target_scheme))
                        .or_else(|| server.split(';').find_map(|part| part.trim().strip_prefix("http=")))
                        .unwrap_or("")
                        .to_string()
                } else {
                    server
                };
                if !picked.is_empty() {
                    if picked.contains("://") {
                        return Some(picked);
                    }
                    return Some(format!("http://{picked}"));
                }
            }
        }
    }

    None
}

pub fn proxy_request(params: &Value) -> Result<Value, PluginError> {
    let method = params
        .get("method")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "GET".to_string());
    let url = params
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| PluginError::new(-32602, "Missing required parameter: url"))?;

    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(PluginError::new(-32602, "URL 必须以 http:// 或 https:// 开头"));
    }

    let timeout_ms = params
        .get("timeoutMs")
        .and_then(Value::as_u64)
        .unwrap_or(30_000)
        .clamp(1_000, 120_000);

    let tls_connector = native_tls::TlsConnector::new()
        .map_err(|e| PluginError::new(-32000, format!("初始化 TLS 连接器失败: {e}")))?;

    let mut agent_builder = ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(tls_connector))
        .timeout(Duration::from_millis(timeout_ms));

    if let Some(proxy_url) = detect_proxy_for_url(url) {
        if let Ok(proxy) = ureq::Proxy::new(&proxy_url) {
            agent_builder = agent_builder.proxy(proxy);
        }
    }

    let agent = agent_builder.build();

    let mut req = agent.request(&method, url);
    let mut has_content_type = false;

    if let Some(hdrs) = params.get("headers").and_then(Value::as_object) {
        for (k, v) in hdrs {
            let key = k.trim();
            if key.is_empty() {
                continue;
            }
            if key.eq_ignore_ascii_case("host") || key.eq_ignore_ascii_case("content-length") {
                continue;
            }
            if key.eq_ignore_ascii_case("content-type") {
                has_content_type = true;
            }
            let val = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            req = req.set(key, &val);
        }
    }

    let body_text = match params.get("body") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(other) => Some(other.to_string()),
    };

    let started = Instant::now();
    let result = if let Some(body) = body_text {
        if !has_content_type && !body.is_empty() {
            req = req.set("Content-Type", "application/json");
        }
        req.send_string(&body)
    } else {
        req.call()
    };
    let elapsed_ms = started.elapsed().as_millis() as u64;

    match result {
        Ok(resp) => build_proxy_response(resp, elapsed_ms),
        Err(ureq::Error::Status(_code, resp)) => build_proxy_response(resp, elapsed_ms),
        Err(ureq::Error::Transport(t)) => Ok(json!({
            "ok": false,
            "status": 0,
            "statusText": "Network Error",
            "elapsedMs": elapsed_ms,
            "sizeBytes": 0,
            "headers": {},
            "body": "",
            "error": t.to_string(),
        })),
    }
}

fn build_proxy_response(resp: ureq::Response, elapsed_ms: u64) -> Result<Value, PluginError> {
    let status = resp.status();
    let status_text = resp.status_text().to_string();
    let mut headers_map: BTreeMap<String, String> = BTreeMap::new();
    for name in resp.headers_names() {
        let lower = name.to_lowercase();
        if matches!(
            lower.as_str(),
            "content-encoding" | "transfer-encoding" | "connection"
        ) {
            continue;
        }
        if let Some(val) = resp.header(&name) {
            headers_map.insert(name, val.to_string());
        }
    }

    let mut bytes = Vec::new();
    let _ = resp.into_reader().take(4 * 1024 * 1024).read_to_end(&mut bytes);
    let size_bytes = bytes.len();
    let body_str = String::from_utf8_lossy(&bytes).to_string();

    Ok(json!({
        "ok": (200..300).contains(&status),
        "status": status,
        "statusText": status_text,
        "elapsedMs": elapsed_ms,
        "sizeBytes": size_bytes,
        "headers": headers_map,
        "body": body_str,
    }))
}

fn playground_state_path() -> PathBuf {
    config::data_dir().join("playground-state.json")
}

pub fn get_state() -> Result<Value, PluginError> {
    let path = playground_state_path();
    if !path.is_file() {
        return Ok(json!({ "exists": false, "state": {} }));
    }
    let text = fs::read_to_string(&path)
        .map_err(|e| PluginError::new(-32000, format!("读取 Playground 状态失败: {e}")))?;
    let state: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({}));
    Ok(json!({ "exists": true, "state": state }))
}

pub fn save_state(params: &Value) -> Result<Value, PluginError> {
    let state = params
        .get("state")
        .cloned()
        .ok_or_else(|| PluginError::new(-32602, "Missing required parameter: state"))?;
    let path = playground_state_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| PluginError::new(-32000, format!("创建目录失败: {e}")))?;
    }
    let text = serde_json::to_string_pretty(&state)
        .map_err(|e| PluginError::new(-32000, format!("序列化状态失败: {e}")))?;
    fs::write(&path, text)
        .map_err(|e| PluginError::new(-32000, format!("保存 Playground 状态失败: {e}")))?;
    Ok(json!({ "saved": true }))
}
