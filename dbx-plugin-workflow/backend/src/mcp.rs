use serde_json::{json, Value};

use crate::db::WorkflowStore;

pub fn mcp_tools() -> Value {
    json!({
        "tools": [
            {
                "name": "list_workflows",
                "description": "列出 DBX 中已公开给 AI 的工作流列表（workflowId、name、description、version、inputSchema）。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "keyword": {
                            "type": "string",
                            "description": "可选：按名称或描述过滤的关键字。"
                        }
                    },
                    "required": []
                }
            },
            {
                "name": "get_workflow_definition",
                "description": "获取指定工作流的完整节点定义（nodes、edges、每个节点绑定的 MCP 工具与参数模板、人工确认节点 prompt 与选项）。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "workflowId": {
                            "type": "string",
                            "description": "工作流 ID（从 list_workflows 获取）。"
                        }
                    },
                    "required": ["workflowId"]
                }
            },
            {
                "name": "start_workflow_run",
                "description": "启动一次工作流执行并创建运行实例，返回 runId。DBX 界面会实时显示该运行中的工作流。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "workflowId": {
                            "type": "string",
                            "description": "要启动的工作流 ID。"
                        },
                        "inputs": {
                            "type": "object",
                            "description": "本次运行的初始入参对象。"
                        }
                    },
                    "required": ["workflowId"]
                }
            },
            {
                "name": "report_workflow_step",
                "description": "实时向 DBX 上报工作流某个节点的当前执行状态，DBX 画布会同步渲染节点高亮、输入输出摘要与错误信息。遇到 human_confirm 节点时，先上报 waiting_confirm，并在对话中通过选项卡向用户确认后再上报最终结果。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "runId": {
                            "type": "string",
                            "description": "start_workflow_run 返回的运行实例 ID。"
                        },
                        "nodeId": {
                            "type": "string",
                            "description": "工作流定义中的节点 ID（如 n1、n2）。"
                        },
                        "status": {
                            "type": "string",
                            "enum": ["pending", "running", "waiting_confirm", "success", "failed", "skipped", "cancelled"],
                            "description": "节点当前状态。"
                        },
                        "inputSummary": {
                            "description": "可选：该步骤的入参摘要（对象或字符串，敏感字段会自动脱敏）。"
                        },
                        "outputSummary": {
                            "description": "可选：该步骤的出参摘要（对象或字符串，敏感字段会自动脱敏）。"
                        },
                        "error": {
                            "type": "string",
                            "description": "可选：失败时的错误信息。"
                        },
                        "durationMs": {
                            "type": "integer",
                            "description": "可选：该步骤耗时（毫秒）。"
                        }
                    },
                    "required": ["runId", "nodeId", "status"]
                }
            },
            {
                "name": "finish_workflow_run",
                "description": "结束工作流运行实例，标记整体最终状态并归档为历史记录。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "runId": {
                            "type": "string",
                            "description": "运行实例 ID。"
                        },
                        "status": {
                            "type": "string",
                            "enum": ["completed", "failed", "cancelled"],
                            "description": "工作流最终状态。"
                        },
                        "summary": {
                            "type": "string",
                            "description": "可选：本次运行的总结说明。"
                        }
                    },
                    "required": ["runId", "status"]
                }
            }
        ]
    })
}

fn ok(val: Value) -> Value {
    let text = serde_json::to_string(&val).unwrap_or_else(|_| "{}".to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

fn err(msg: impl Into<String>) -> Value {
    json!({
        "content": [{ "type": "text", "text": msg.into() }],
        "isError": true
    })
}

pub fn mcp_call(store: &WorkflowStore, params: &Value) -> Value {
    let tool = params
        .get("tool")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    if !args.is_object() {
        return err("arguments 必须是 JSON 对象");
    }

    match tool {
        "list_workflows" => {
            let kw = args
                .get("keyword")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_lowercase();
            match store.list_workflows(true) {
                Ok(list) => {
                    let items: Vec<Value> = list
                        .into_iter()
                        .filter(|w| {
                            kw.is_empty()
                                || w.name.to_lowercase().contains(&kw)
                                || w.description.to_lowercase().contains(&kw)
                                || w.id.to_lowercase().contains(&kw)
                        })
                        .map(|w| {
                            json!({
                                "workflowId": w.id,
                                "name": w.name,
                                "description": w.description,
                                "version": w.version,
                                "inputSchema": w.definition.get("inputSchema").cloned().unwrap_or_else(|| json!({})),
                                "updatedAt": w.updated_at,
                            })
                        })
                        .collect();
                    ok(json!({ "workflows": items }))
                }
                Err(e) => err(e),
            }
        }
        "get_workflow_definition" => {
            let Some(wf_id) = args
                .get("workflowId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return err("缺少必填参数 workflowId");
            };
            match store.get_workflow(wf_id) {
                Ok(Some(wf)) if wf.published => ok(json!({
                    "workflowId": wf.id,
                    "name": wf.name,
                    "description": wf.description,
                    "version": wf.version,
                    "definition": wf.definition,
                    "executionHint": "请先调用 start_workflow_run 获取 runId；每执行一个节点前/后调用 report_workflow_step 上报状态；遇到 human_confirm 节点先上报 waiting_confirm 并在对话向用户确认；全部完成后调用 finish_workflow_run。"
                })),
                Ok(Some(_)) => err(format!("工作流 `{wf_id}` 未公开给 MCP")),
                Ok(None) => err(format!("未找到工作流 `{wf_id}`")),
                Err(e) => err(e),
            }
        }
        "start_workflow_run" => {
            let Some(wf_id) = args
                .get("workflowId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return err("缺少必填参数 workflowId");
            };
            let inputs = args.get("inputs").cloned().unwrap_or_else(|| json!({}));
            match store.start_run(wf_id, inputs) {
                Ok(run) => ok(json!({ "run": run })),
                Err(e) => err(e),
            }
        }
        "report_workflow_step" => {
            let Some(run_id) = args
                .get("runId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return err("缺少必填参数 runId");
            };
            let Some(node_id) = args
                .get("nodeId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return err("缺少必填参数 nodeId");
            };
            let Some(status) = args
                .get("status")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return err("缺少必填参数 status");
            };
            let input_summary = args.get("inputSummary");
            let output_summary = args.get("outputSummary");
            let error_msg = args.get("error").and_then(Value::as_str);
            let duration_ms = args.get("durationMs").and_then(Value::as_i64);

            match store.report_step(
                run_id,
                node_id,
                status,
                input_summary,
                output_summary,
                error_msg,
                duration_ms,
            ) {
                Ok(step) => ok(json!({ "step": step })),
                Err(e) => err(e),
            }
        }
        "finish_workflow_run" => {
            let Some(run_id) = args
                .get("runId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return err("缺少必填参数 runId");
            };
            let Some(status) = args
                .get("status")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return err("缺少必填参数 status");
            };
            let summary = args.get("summary").and_then(Value::as_str);
            match store.finish_run(run_id, status, summary) {
                Ok(()) => ok(json!({ "runId": run_id, "status": status, "finished": true })),
                Err(e) => err(e),
            }
        }
        _ => err(format!("未知工具: {tool}")),
    }
}
