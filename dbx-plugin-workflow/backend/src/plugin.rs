use std::sync::Arc;

use dbx_plugin_sdk::{PluginEmitter, PluginError, PluginHandler, RequestContext};
use serde_json::{json, Value};

use crate::db::WorkflowStore;
use crate::discovery;
use crate::mcp;
use crate::runner::{ConfirmDecision, LocalRunner};

pub struct WorkflowPlugin {
    store: Arc<WorkflowStore>,
    runner: LocalRunner,
}

impl WorkflowPlugin {
    pub fn new() -> Result<Self, String> {
        let store = Arc::new(WorkflowStore::open()?);
        let runner = LocalRunner::new(Arc::clone(&store));
        Ok(Self { store, runner })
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
            "mcp/tools" => Ok(mcp::mcp_tools()),
            "mcp/call" => Ok(mcp::mcp_call(&self.store, &params)),
            _ => Err(PluginError::method_not_found(method)),
        }
    }
}
