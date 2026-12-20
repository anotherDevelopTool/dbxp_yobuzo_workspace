use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use dbx_plugin_sdk::{PluginEmitter, PluginError, PluginHandler, RequestContext};
use serde_json::{json, Value};

use crate::agy::{self, AgyManager, AgySettings};
use crate::db::WorkflowStore;
use crate::discovery;
use crate::mcp;
use crate::runner::{ConfirmDecision, LocalRunner};
use crate::web::{BrowserServer, SharedCore};

pub struct WorkflowPlugin {
    store: Arc<WorkflowStore>,
    runner: Arc<LocalRunner>,
    agy: Arc<AgyManager>,
    browser: BrowserServer,
}

impl WorkflowPlugin {
    pub fn new() -> Result<Self, String> {
        let store = Arc::new(WorkflowStore::open()?);
        let runner = Arc::new(LocalRunner::new(Arc::clone(&store)));
        let agy = Arc::new(AgyManager::new(Arc::clone(&store)));
        let browser = BrowserServer::new();
        Ok(Self { store, runner, agy, browser })
    }
}

fn require_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, PluginError> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| PluginError::new(-32602, format!("Missing required parameter: {key}")))
}

fn to_err(msg: String) -> PluginError {
    PluginError::new(-32000, msg)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn read_markdown_file(raw_path: &str) -> Result<Value, String> {
    let trimmed = raw_path.trim().trim_matches(|c| c == '"' || c == '\'');
    let without_scheme = if let Some(rest) = trimmed.strip_prefix("file:///") {
        let decoded = percent_decode(rest);
        #[cfg(target_os = "windows")]
        {
            decoded.replace('/', "\\")
        }
        #[cfg(not(target_os = "windows"))]
        {
            format!("/{decoded}")
        }
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        percent_decode(rest)
    } else {
        trimmed.to_string()
    };

    let path = PathBuf::from(&without_scheme);
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "md" && ext != "markdown" {
        return Err("仅支持预览 .md / .markdown 文件".to_string());
    }
    if !path.is_file() {
        return Err(format!("文件不存在或无法访问：{without_scheme}"));
    }
    let meta = fs::metadata(&path).map_err(|e| format!("读取文件信息失败: {e}"))?;
    if meta.len() > 2 * 1024 * 1024 {
        return Err("Markdown 文件超过 2MB 预览限制".to_string());
    }
    let content = fs::read_to_string(&path).map_err(|e| format!("读取 Markdown 文件失败: {e}"))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("report.md")
        .to_string();
    Ok(json!({
        "path": path.to_string_lossy().to_string(),
        "fileName": file_name,
        "content": content,
    }))
}

impl PluginHandler for WorkflowPlugin {
    fn handle(
        &self,
        _context: RequestContext,
        method: &str,
        params: Value,
        _emitter: &PluginEmitter,
    ) -> Result<Value, PluginError> {
        match method {
            "connection/test" => Ok(json!({
                "success": true,
                "message": "Workflow 工作流中心存储就绪"
            })),
            "connection/connect" => Ok(json!({
                "success": true,
                "message": "已连接 Workflow 工作流中心"
            })),
            "connection/disconnect" => Ok(json!({
                "success": true,
                "message": "已断开 Workflow 工作流中心"
            })),
            "workflow/tools/available" => {
                let tools = discovery::discover_available_tools();
                Ok(json!({ "tools": tools }))
            }
            "workflow/list" => {
                let workflows = self.store.list_workflows(false).map_err(to_err)?;
                Ok(json!({ "workflows": workflows }))
            }
            "workflow/get" => {
                let id = require_str(&params, "id")?;
                let wf = self.store.get_workflow(id).map_err(to_err)?;
                Ok(json!({ "workflow": wf }))
            }
            "workflow/save" => {
                let id = params.get("id").and_then(Value::as_str);
                let name = require_str(&params, "name")?;
                let description = params
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let published = params
                    .get("published")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let definition = params
                    .get("definition")
                    .cloned()
                    .unwrap_or_else(|| json!({ "nodes": [], "edges": [] }));
                let saved = self
                    .store
                    .save_workflow(id, name, description, published, definition)
                    .map_err(to_err)?;
                Ok(json!({ "workflow": saved }))
            }
            "workflow/delete" => {
                let id = require_str(&params, "id")?;
                self.store.delete_workflow(id).map_err(to_err)?;
                Ok(json!({ "deleted": true, "id": id }))
            }
            "workflow/runs/list" => {
                let limit = params
                    .get("limit")
                    .and_then(Value::as_i64)
                    .unwrap_or(50)
                    .clamp(1, 200);
                let runs = self.store.list_runs(limit).map_err(to_err)?;
                Ok(json!({ "runs": runs }))
            }
            "workflow/runs/get" => {
                let run_id = require_str(&params, "runId")?;
                let detail = self.store.get_run_detail(run_id).map_err(to_err)?;
                Ok(json!({ "detail": detail }))
            }
            "workflow/runs/terminate" => {
                let run_id = require_str(&params, "runId")?;
                self.store
                    .finish_run(run_id, "cancelled", Some("用户在 DBX 工作台手动终止"))
                    .map_err(to_err)?;
                Ok(json!({ "terminated": true, "runId": run_id }))
            }
            "workflow/runs/delete" => {
                let run_id = require_str(&params, "runId")?;
                self.store.delete_run(run_id).map_err(to_err)?;
                Ok(json!({ "deleted": true, "runId": run_id }))
            }
            "workflow/settings/get" => {
                let (current, is_custom) = mcp::resolve_agent_guidelines(&self.store);
                Ok(json!({
                    "agentExecutionGuidelines": current,
                    "defaultAgentExecutionGuidelines": mcp::AGENT_EXECUTION_GUIDELINES,
                    "isCustom": is_custom
                }))
            }
            "workflow/settings/save" => {
                let reset = params.get("reset").and_then(Value::as_bool).unwrap_or(false);
                let text = params
                    .get("agentExecutionGuidelines")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("");
                if reset || text.is_empty() {
                    self.store
                        .delete_setting(mcp::AGENT_GUIDELINES_SETTING_KEY)
                        .map_err(to_err)?;
                } else {
                    self.store
                        .set_setting(mcp::AGENT_GUIDELINES_SETTING_KEY, text)
                        .map_err(to_err)?;
                }
                let (current, is_custom) = mcp::resolve_agent_guidelines(&self.store);
                Ok(json!({
                    "agentExecutionGuidelines": current,
                    "defaultAgentExecutionGuidelines": mcp::AGENT_EXECUTION_GUIDELINES,
                    "isCustom": is_custom
                }))
            }
            "workflow/run/local" => {
                let wf_id = require_str(&params, "workflowId")?;
                let inputs = params.get("inputs").cloned().unwrap_or_else(|| json!({}));
                self.runner.start_local_run(wf_id, inputs).map_err(to_err)
            }
            "workflow/runs/confirm" => {
                let run_id = require_str(&params, "runId")?;
                let node_id = require_str(&params, "nodeId")?;
                let choice = require_str(&params, "choice")?.to_string();
                let note = params
                    .get("note")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                self.runner
                    .submit_confirm(run_id, node_id, ConfirmDecision { choice, note })
                    .map_err(to_err)?;
                Ok(json!({ "confirmed": true, "runId": run_id, "nodeId": node_id }))
            }
            "workflow/files/read-markdown" => {
                let path = require_str(&params, "path")?;
                read_markdown_file(path).map_err(to_err)
            }
            "workflow/files/export-json" => {
                let file_name = require_str(&params, "fileName")?;
                let content = require_str(&params, "content")?;
                let clean_name: String = file_name
                    .chars()
                    .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
                    .collect();
                let safe_name = if clean_name.is_empty() {
                    "workflow.json".to_string()
                } else {
                    clean_name
                };
                let mut base_dir = std::env::var_os("USERPROFILE")
                    .or_else(|| std::env::var_os("HOME"))
                    .map(std::path::PathBuf::from)
                    .map(|p| p.join("Downloads"))
                    .unwrap_or_else(std::env::temp_dir);
                if !base_dir.is_dir() {
                    let _ = std::fs::create_dir_all(&base_dir);
                }
                if !base_dir.is_dir() {
                    base_dir = std::env::temp_dir();
                }
                let out_path = base_dir.join(&safe_name);
                std::fs::write(&out_path, content.as_bytes())
                    .map_err(|e| to_err(format!("写入导出文件失败: {e}")))?;
                let full_path = out_path.to_string_lossy().to_string();
                Ok(json!({
                    "ok": true,
                    "fileName": safe_name,
                    "path": full_path,
                    "bytes": content.len()
                }))
            }
            "workflow/agy/settings/get" => {
                let settings = self.agy.load_settings().map_err(to_err)?;
                Ok(json!({
                    "settings": settings,
                    "detectedCliPath": agy::detect_agy_cli()
                }))
            }
            "workflow/agy/settings/save" => {
                let raw = params
                    .get("settings")
                    .cloned()
                    .unwrap_or_else(|| params.clone());
                let parsed: AgySettings = serde_json::from_value(raw)
                    .map_err(|e| PluginError::new(-32602, format!("Invalid settings: {e}")))?;
                let saved = self.agy.save_settings(parsed).map_err(to_err)?;
                Ok(json!({
                    "settings": saved,
                    "detectedCliPath": agy::detect_agy_cli()
                }))
            }
            "workflow/agy/start" => {
                let wf_id = require_str(&params, "workflowId")?;
                let inputs = params.get("inputs").cloned().unwrap_or_else(|| json!({}));
                let sess = self.agy.start_workflow_session(wf_id, inputs).map_err(to_err)?;
                Ok(json!({ "session": sess }))
            }
            "workflow/agy/list" => {
                let sessions = self.agy.list_sessions();
                Ok(json!({ "sessions": sessions }))
            }
            "workflow/agy/get" => {
                let sid = require_str(&params, "sessionId")?;
                let sess = self.agy.get_session(sid);
                Ok(json!({ "session": sess }))
            }
            "workflow/agy/send" => {
                let sid = require_str(&params, "sessionId")?;
                let text = require_str(&params, "text")?;
                let sess = self.agy.send_user_message(sid, text).map_err(to_err)?;
                Ok(json!({ "session": sess }))
            }
            "workflow/agy/stop" => {
                let sid = require_str(&params, "sessionId")?;
                let sess = self.agy.stop_session(sid).map_err(to_err)?;
                Ok(json!({ "session": sess }))
            }
            "workflow/agy/suggest-ui" => {
                let mode = params
                    .get("mode")
                    .and_then(Value::as_str)
                    .unwrap_or("chat");
                let context = params
                    .get("context")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let suggestion = self.agy.suggest_ui(mode, context).map_err(to_err)?;
                Ok(json!({ "ok": true, "mode": mode, "suggestion": suggestion }))
            }
            "workflow/ui/open-browser" => {
                let core = Arc::new(SharedCore {
                    store: Arc::clone(&self.store),
                    runner: Arc::clone(&self.runner),
                    agy: Arc::clone(&self.agy),
                });
                self.browser
                    .ensure_started_and_open(core)
                    .map_err(to_err)
            }
            "mcp/tools" => Ok(mcp::mcp_tools()),
            "mcp/call" => Ok(mcp::mcp_call(&self.store, &params)),
            _ => Err(PluginError::method_not_found(method)),
        }
    }
}
