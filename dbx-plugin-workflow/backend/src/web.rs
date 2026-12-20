use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::{json, Value};
use uuid::Uuid;

use crate::agy::{self, AgyManager, AgySettings};
use crate::db::WorkflowStore;
use crate::discovery;
use crate::mcp;
use crate::plugin::read_markdown_file;
use crate::runner::{ConfirmDecision, LocalRunner};

pub struct SharedCore {
    pub store: Arc<WorkflowStore>,
    pub runner: Arc<LocalRunner>,
    pub agy: Arc<AgyManager>,
}

struct WebState {
    url: String,
    token: String,
}

pub struct BrowserServer {
    state: Mutex<Option<WebState>>,
}

impl BrowserServer {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(None),
        }
    }

    pub fn ensure_started_and_open(&self, core: Arc<SharedCore>) -> Result<Value, String> {
        let url = {
            let mut guard = self.state.lock().unwrap();
            if let Some(st) = guard.as_ref() {
                st.url.clone()
            } else {
                let ui_root = locate_ui_root()?;
                let listener = TcpListener::bind("127.0.0.1:0")
                    .map_err(|e| format!("启动本地浏览器服务失败: {e}"))?;
                let addr = listener
                    .local_addr()
                    .map_err(|e| format!("获取本地服务端口失败: {e}"))?;
                let token = Uuid::new_v4().to_string();
                let url = format!("http://127.0.0.1:{}/?token={}", addr.port(), token);

                let tok = token.clone();
                thread::spawn(move || {
                    for stream in listener.incoming().flatten() {
                        let core_c = Arc::clone(&core);
                        let ui_c = ui_root.clone();
                        let tok_c = tok.clone();
                        thread::spawn(move || {
                            let _ = handle_connection(stream, &ui_c, &tok_c, &core_c);
                        });
                    }
                });

                *guard = Some(WebState {
                    url: url.clone(),
                    token,
                });
                url
            }
        };

        let _ = open_system_browser(&url);
        Ok(json!({ "url": url, "opened": true }))
    }
}

fn locate_ui_root() -> Result<PathBuf, String> {
    if let Ok(exe) = std::env::current_exe() {
        // Installed layout: versions/0.1.0/bin/<platform>/dbx-plugin-workflow.exe -> ../../../ui
        if let Some(dir) = exe.parent() {
            let candidates = [
                dir.join("..").join("..").join("..").join("ui"),
                dir.join("..").join("..").join("ui"),
                dir.join("..").join("ui"),
                dir.join("ui"),
            ];
            for c in candidates {
                if c.join("index.html").is_file() {
                    return Ok(c);
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let c = cwd.join("ui");
        if c.join("index.html").is_file() {
            return Ok(c);
        }
        let c2 = cwd.join("..").join("ui");
        if c2.join("index.html").is_file() {
            return Ok(c2);
        }
    }
    Err("未找到插件 ui/index.html 目录".to_string())
}

fn open_system_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| format!("打开浏览器失败: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败: {e}"))?;
        Ok(())
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败: {e}"))?;
        Ok(())
    }
}

fn handle_connection(
    mut stream: TcpStream,
    ui_root: &Path,
    token: &str,
    core: &SharedCore,
) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(8192);
    let mut tmp = [0u8; 4096];
    let header_end;
    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_header_end(&buf) {
            header_end = pos;
            break;
        }
        if buf.len() > 64 * 1024 {
            return write_response(&mut stream, "431 Request Header Fields Too Large", "text/plain", b"headers too large", None);
        }
    }

    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.lines();
    let Some(req_line) = lines.next() else {
        return Ok(());
    };
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");

    let mut content_length: usize = 0;
    let mut cookie_hdr = String::new();
    let mut token_hdr = String::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let vt = v.trim();
            if kl == "content-length" {
                content_length = vt.parse().unwrap_or(0);
            } else if kl == "cookie" {
                cookie_hdr = vt.to_string();
            } else if kl == "x-dbx-wf-token" {
                token_hdr = vt.to_string();
            }
        }
    }

    let mut body = buf[header_end + 4..].to_vec();
    while body.len() < content_length && body.len() < 4 * 1024 * 1024 {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    if body.len() > content_length {
        body.truncate(content_length);
    }

    let (path, query) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };

    let query_token = query.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        if k == "token" { Some(v) } else { None }
    });
    let has_cookie = cookie_hdr
        .split(';')
        .any(|c| c.trim() == format!("dbx_wf_token={token}"));

    if method == "POST" && path == "/api/invoke" {
        if token_hdr != token && !has_cookie {
            return write_response(
                &mut stream,
                "403 Forbidden",
                "application/json; charset=utf-8",
                br#"{"error":{"code":-32001,"message":"Invalid browser session token"}}"#,
                None,
            );
        }
        let parsed: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
        let rpc_method = parsed.get("method").and_then(Value::as_str).unwrap_or("");
        let rpc_params = parsed.get("params").cloned().unwrap_or_else(|| json!({}));
        let resp = match dispatch_web_rpc(core, rpc_method, rpc_params) {
            Ok(result) => json!({ "ok": true, "result": result }),
            Err(msg) => json!({ "ok": false, "error": { "code": -32000, "message": msg } }),
        };
        let bytes = serde_json::to_vec(&resp).unwrap_or_else(|_| b"{}".to_vec());
        return write_response(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            &bytes,
            None,
        );
    }

    if method == "GET" && (path == "/" || path == "/index.html") {
        if query_token != Some(token) && !has_cookie {
            return write_response(
                &mut stream,
                "403 Forbidden",
                "text/plain; charset=utf-8",
                "请从 DBX Workflow Studio 内的「浏览器打开」按钮访问。".as_bytes(),
                None,
            );
        }
        let index_path = ui_root.join("index.html");
        let html = fs::read_to_string(&index_path)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::NotFound, e))?;
        let shim = format!(
            r#"<script>
window.dbxPlugin = {{
  ready: Promise.resolve(),
  locale: navigator.language || "zh-CN",
  invoke: async function(method, params) {{
    const res = await fetch("/api/invoke", {{
      method: "POST",
      headers: {{
        "Content-Type": "application/json",
        "x-dbx-wf-token": {token_json}
      }},
      body: JSON.stringify({{ method, params: params || {{}} }})
    }});
    const data = await res.json();
    if (!data.ok) throw new Error(data.error?.message || "RPC error");
    return data.result;
  }}
}};
</script>"#,
            token_json = serde_json::to_string(token).unwrap_or_else(|_| "\"\"".to_string())
        );
        let injected = if let Some(pos) = html.find("<head>") {
            format!("{}\n{}{}", &html[..pos + 6], shim, &html[pos + 6..])
        } else {
            format!("{shim}\n{html}")
        };
        let cookie = format!("dbx_wf_token={token}; HttpOnly; SameSite=Strict; Path=/");
        return write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            injected.as_bytes(),
            Some(&cookie),
        );
    }

    if method == "GET" {
        let rel = path.trim_start_matches('/');
        if rel.is_empty() {
            return write_response(&mut stream, "404 Not Found", "text/plain", b"not found", None);
        }
        let safe_rel = PathBuf::from(rel);
        if safe_rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
            return write_response(&mut stream, "403 Forbidden", "text/plain", b"forbidden", None);
        }
        let target = ui_root.join(safe_rel);
        if !target.is_file() {
            return write_response(&mut stream, "404 Not Found", "text/plain", b"not found", None);
        }
        let bytes = fs::read(&target)?;
        let mime = match target.extension().and_then(|s| s.to_str()).unwrap_or("") {
            "js" | "mjs" => "application/javascript; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "json" => "application/json; charset=utf-8",
            "html" => "text/html; charset=utf-8",
            _ => "application/octet-stream",
        };
        return write_response(&mut stream, "200 OK", mime, &bytes, None);
    }

    write_response(&mut stream, "405 Method Not Allowed", "text/plain", b"method not allowed", None)
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    set_cookie: Option<&str>,
) -> std::io::Result<()> {
    let mut header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        body.len()
    );
    if let Some(c) = set_cookie {
        header.push_str(&format!("Set-Cookie: {c}\r\n"));
    }
    header.push_str("\r\n");
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn req_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, String> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Missing required parameter: {key}"))
}

fn dispatch_web_rpc(core: &SharedCore, method: &str, params: Value) -> Result<Value, String> {
    match method {
        "workflow/tools/available" => Ok(json!({ "tools": discovery::discover_available_tools() })),
        "workflow/list" => Ok(json!({ "workflows": core.store.list_workflows(false)? })),
        "workflow/get" => Ok(json!({ "workflow": core.store.get_workflow(req_str(&params, "id")?)? })),
        "workflow/save" => {
            let id = params.get("id").and_then(Value::as_str);
            let name = req_str(&params, "name")?;
            let description = params.get("description").and_then(Value::as_str).unwrap_or("");
            let published = params.get("published").and_then(Value::as_bool).unwrap_or(true);
            let definition = params
                .get("definition")
                .cloned()
                .unwrap_or_else(|| json!({ "nodes": [], "edges": [] }));
            let saved = core.store.save_workflow(id, name, description, published, definition)?;
            Ok(json!({ "workflow": saved }))
        }
        "workflow/delete" => {
            let id = req_str(&params, "id")?;
            core.store.delete_workflow(id)?;
            Ok(json!({ "deleted": true, "id": id }))
        }
        "workflow/runs/list" => {
            let limit = params.get("limit").and_then(Value::as_i64).unwrap_or(50).clamp(1, 200);
            Ok(json!({ "runs": core.store.list_runs(limit)? }))
        }
        "workflow/runs/get" => Ok(json!({ "detail": core.store.get_run_detail(req_str(&params, "runId")?)? })),
        "workflow/runs/terminate" => {
            let run_id = req_str(&params, "runId")?;
            core.store.finish_run(run_id, "cancelled", Some("用户在浏览器工作台手动终止"))?;
            Ok(json!({ "terminated": true, "runId": run_id }))
        }
        "workflow/runs/delete" => {
            let run_id = req_str(&params, "runId")?;
            core.store.delete_run(run_id)?;
            Ok(json!({ "deleted": true, "runId": run_id }))
        }
        "workflow/settings/get" => {
            let (current, is_custom) = mcp::resolve_agent_guidelines(&core.store);
            Ok(json!({
                "agentExecutionGuidelines": current,
                "defaultAgentExecutionGuidelines": mcp::AGENT_EXECUTION_GUIDELINES,
                "isCustom": is_custom
            }))
        }
        "workflow/settings/save" => {
            let reset = params.get("reset").and_then(Value::as_bool).unwrap_or(false);
            let text = params.get("agentExecutionGuidelines").and_then(Value::as_str).map(str::trim).unwrap_or("");
            if reset || text.is_empty() {
                core.store.delete_setting(mcp::AGENT_GUIDELINES_SETTING_KEY)?;
            } else {
                core.store.set_setting(mcp::AGENT_GUIDELINES_SETTING_KEY, text)?;
            }
            let (current, is_custom) = mcp::resolve_agent_guidelines(&core.store);
            Ok(json!({
                "agentExecutionGuidelines": current,
                "defaultAgentExecutionGuidelines": mcp::AGENT_EXECUTION_GUIDELINES,
                "isCustom": is_custom
            }))
        }
        "workflow/run/local" => {
            let wf_id = req_str(&params, "workflowId")?;
            let inputs = params.get("inputs").cloned().unwrap_or_else(|| json!({}));
            core.runner.start_local_run(wf_id, inputs)
        }
        "workflow/runs/confirm" => {
            let run_id = req_str(&params, "runId")?;
            let node_id = req_str(&params, "nodeId")?;
            let choice = req_str(&params, "choice")?.to_string();
            let note = params.get("note").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            core.runner.submit_confirm(run_id, node_id, ConfirmDecision { choice, note })?;
            Ok(json!({ "confirmed": true, "runId": run_id, "nodeId": node_id }))
        }
        "workflow/files/read-markdown" => read_markdown_file(req_str(&params, "path")?),
        "workflow/agy/settings/get" => Ok(json!({
            "settings": core.agy.load_settings()?,
            "detectedCliPath": agy::detect_agy_cli()
        })),
        "workflow/agy/settings/save" => {
            let raw = params.get("settings").cloned().unwrap_or_else(|| params.clone());
            let parsed: AgySettings = serde_json::from_value(raw).map_err(|e| format!("Invalid settings: {e}"))?;
            Ok(json!({
                "settings": core.agy.save_settings(parsed)?,
                "detectedCliPath": agy::detect_agy_cli()
            }))
        }
        "workflow/agy/start" => {
            let wf_id = req_str(&params, "workflowId")?;
            let inputs = params.get("inputs").cloned().unwrap_or_else(|| json!({}));
            Ok(json!({ "session": core.agy.start_workflow_session(wf_id, inputs)? }))
        }
        "workflow/agy/list" => Ok(json!({ "sessions": core.agy.list_sessions() })),
        "workflow/agy/get" => Ok(json!({ "session": core.agy.get_session(req_str(&params, "sessionId")?) })),
        "workflow/agy/send" => {
            let sid = req_str(&params, "sessionId")?;
            let text = req_str(&params, "text")?;
            Ok(json!({ "session": core.agy.send_user_message(sid, text)? }))
        }
        "workflow/agy/stop" => Ok(json!({ "session": core.agy.stop_session(req_str(&params, "sessionId")?)? })),
        "workflow/ui/open-browser" => Ok(json!({ "opened": false, "message": "已在浏览器模式中运行" })),
        other => Err(format!("Unsupported web RPC method: {other}")),
    }
}
