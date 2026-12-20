use serde_json::{json, Value};

use crate::db::WorkflowStore;
use crate::discovery;

pub const AGENT_GUIDELINES_SETTING_KEY: &str = "agent_execution_guidelines";

pub const AGENT_EXECUTION_GUIDELINES: &str = "\
【DBX Workflow AI 执行与交互规范】\n\
1. 回写 DBX 保障（强制）：\n\
   - 执行工作流前，必须检查当前 MCP 工具集是否已公开写回工具（start_workflow_run、report_workflow_step、finish_workflow_run；保存/修改工作流时需 save_workflow）。\n\
   - 正常情况下：开始前调用 start_workflow_run 获取 runId；跳过 disabled=true 节点（上报 skipped）；每个节点执行前后调用 report_workflow_step 实时上报状态与摘要；全部结束后调用 finish_workflow_run。\n\
   - 完整报告归档：若本次输出包含详细分析、表格或长报告，请先将其写入本地 .md 文件（Artifact），并在 finish_workflow_run 的 summary 中附带 Markdown 链接（如 `[查看完整报告](file:///C:/path/to/report.md)`），DBX 界面支持点击该链接直接弹窗预览。\n\
   - 异常处理与明确告知：如果因当前 MCP 未公开写回工具（例如仅开放了只读工具）、权限受限或调用报错导致无法回写 DBX，必须在第一时间明确告知用户「无法回写 DBX 及具体原因」，征得用户同意后再决定是否仅在对话中继续执行。\n\
2. 友好交互规范（强制）：\n\
   - 收集入参、执行 human_confirm 人工确认、或让用户选择数据/模板/分支时，最大限度使用客户端提供的友好交互组件：\n\
     * 单选/多选/确认操作：优先使用选项卡/选择卡片（如 ask_question）。\n\
     * 参数填写/修改：提供清晰的结构化输入框或表单。\n\
     * 复杂场景（如多候选列表勾选、推送内容预览与字段微调）：必要时使用 generative_ui 渲染交互式 HTML 组件供用户确认。\n\
     * 降级原则：若当前客户端不支持选项卡或 generative_ui，再降级为清晰的编号选项与结构化文本。";

pub fn resolve_agent_guidelines(store: &WorkflowStore) -> (String, bool) {
    match store.get_setting(AGENT_GUIDELINES_SETTING_KEY) {
        Ok(Some(custom)) if !custom.trim().is_empty() => (custom, true),
        _ => (AGENT_EXECUTION_GUIDELINES.to_string(), false),
    }
}

pub fn mcp_tools() -> Value {
    json!({
        "tools": [
            {
                "name": "list_available_tools",
                "description": "获取当前 DBX 环境中可用的节点类型（trigger、if、switch、human_confirm、code、set、http_request、wait、agent_task）、全部 DBX/插件 MCP 工具清单与参数 Schema，以及 AI 编排/回写/交互规范。协助用户生成或执行工作流前应先调用此工具。",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            },
            {
                "name": "save_workflow",
                "description": "将生成或修改后的工作流定义写回 DBX（workflows.db）。写回前应先使用选项卡/generative_ui 等友好方式与用户预览确认；若当前 MCP 未公开此工具导致无法写回，Agent 必须明确告知用户。definition 可选包含 agentPrompt（工作流级附加 AI 指令）。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "workflowId": {
                            "type": "string",
                            "description": "可选：更新已有工作流时传入其 ID；不传则新建工作流。"
                        },
                        "name": {
                            "type": "string",
                            "description": "工作流名称。"
                        },
                        "description": {
                            "type": "string",
                            "description": "工作流说明。"
                        },
                        "published": {
                            "type": "boolean",
                            "description": "是否公开给 MCP（默认 true）。"
                        },
                        "definition": {
                            "type": "object",
                            "description": "完整工作流定义对象，包含 inputSchema、agentPrompt?、nodes（含 id/type/label/tool?/config/position?）和 edges（含 id?/source/target/sourceHandle?/label?）。"
                        }
                    },
                    "required": ["name", "definition"]
                }
            },
            {
                "name": "list_workflows",
                "description": "列出 DBX 中已公开给 AI 的工作流列表（workflowId、name、description、version、inputSchema）及回写/交互规范。启动前请检查是否具备 start_workflow_run/report_workflow_step/finish_workflow_run 写回工具，若缺失须告知用户。",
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
                "description": "获取指定工作流的完整节点定义（nodes、edges、每个节点绑定的 MCP 工具与参数模板、人工确认节点 prompt 与选项、工作流附加 agentPrompt 与执行规范）。执行前若发现缺少写回工具，必须告知用户无法回写 DBX。",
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
                            "description": "可选：本次运行的总结说明。若有详细报告，请写入本地 .md 文件并在 summary 中附带 Markdown 链接，例如 `[查看完整报告](file:///C:/path/to/report.md)`。"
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
        "list_available_tools" => {
            let tools = discovery::discover_available_tools();
            ok(json!({
                "builtInNodeTypes": [
                    { "type": "trigger", "description": "工作流入口触发器" },
                    { "type": "if", "description": "条件分支，输出端口为 true / false" },
                    { "type": "switch", "description": "多路分支，输出端口为 config.cases + fallback" },
                    { "type": "human_confirm", "description": "人工确认节点，配置 config.prompt 与 config.options 分支" },
                    { "type": "code", "description": "脚本节点，配置 config.language (javascript/python) 与 config.code" },
                    { "type": "set", "description": "字段映射节点，配置 config.fieldsJson" },
                    { "type": "http_request", "description": "HTTP 请求节点，配置 method/url/headersJson/bodyText" },
                    { "type": "wait", "description": "延时等待节点，配置 config.seconds" },
                    { "type": "agent_task", "description": "AI 推理节点，配置 config.instruction" },
                    { "type": "mcp_tool", "description": "调用 DBX 或插件 MCP 工具，需指定 tool 字段与 config 参数" }
                ],
                "mcpTools": tools,
                "agentInstructions": resolve_agent_guidelines(store).0
            }))
        }
        "save_workflow" => {
            let Some(name) = args
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return err("缺少必填参数 name");
            };
            let Some(mut def) = args.get("definition").filter(|v| v.is_object()).cloned() else {
                return err("缺少必填参数 definition（必须是包含 nodes 与 edges 的 JSON 对象）");
            };
            if let Err(e) = validate_and_layout(&mut def) {
                return err(e);
            }
            let wf_id = args.get("workflowId").and_then(Value::as_str);
            let desc = args
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let published = args
                .get("published")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            match store.save_workflow(wf_id, name, desc, published, def) {
                Ok(saved) => ok(json!({ "workflow": saved })),
                Err(e) => err(e),
            }
        }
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
                    ok(json!({
                        "workflows": items,
                        "agentInstructions": resolve_agent_guidelines(store).0
                    }))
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
                Ok(Some(wf)) if wf.published => {
                    let (guidelines, _) = resolve_agent_guidelines(store);
                    let custom_prompt = wf
                        .definition
                        .get("agentPrompt")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    let combined_hint = match custom_prompt {
                        Some(p) => format!(
                            "请按拓扑顺序执行工作流：1) 检查写回工具（start_workflow_run/report_workflow_step/finish_workflow_run）是否可用，若未公开或不可用须立即告知用户；2) 跳过 disabled=true 节点（可上报 skipped），每步前后调用 report_workflow_step；3) if/switch 按条件分支，human_confirm 先上报 waiting_confirm 并优先使用选项卡、输入框或 generative_ui 与用户确认；4) 完成后调用 finish_workflow_run。\n\n{}\n\n【本工作流附加指令】\n{}",
                            guidelines, p
                        ),
                        None => format!(
                            "请按拓扑顺序执行工作流：1) 检查写回工具（start_workflow_run/report_workflow_step/finish_workflow_run）是否可用，若未公开或不可用须立即告知用户；2) 跳过 disabled=true 节点（可上报 skipped），每步前后调用 report_workflow_step；3) if/switch 按条件分支，human_confirm 先上报 waiting_confirm 并优先使用选项卡、输入框或 generative_ui 与用户确认；4) 完成后调用 finish_workflow_run。\n\n{}",
                            guidelines
                        ),
                    };
                    ok(json!({
                        "workflowId": wf.id,
                        "name": wf.name,
                        "description": wf.description,
                        "version": wf.version,
                        "definition": wf.definition,
                        "agentPrompt": custom_prompt,
                        "agentInstructions": guidelines,
                        "executionHint": combined_hint
                    }))
                }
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

fn validate_and_layout(def: &mut Value) -> Result<(), String> {
    use std::collections::{HashMap, HashSet, VecDeque};

    let nodes = def
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or_else(|| "definition.nodes 必须是数组".to_string())?;
    if nodes.is_empty() {
        return Err("definition.nodes 不能为空".to_string());
    }

    let mut id_set = HashSet::new();
    let mut in_deg: HashMap<String, usize> = HashMap::new();
    for n in nodes {
        let id = n
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "存在缺少 id 的节点".to_string())?
            .to_string();
        if !id_set.insert(id.clone()) {
            return Err(format!("存在重复节点 ID: {id}"));
        }
        in_deg.insert(id, 0);
    }

    let edges = def
        .get("edges")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut adj: HashMap<String, Vec<String>> = HashMap::new();
    for e in &edges {
        let src = e
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let dst = e
            .get("target")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if !id_set.contains(&src) || !id_set.contains(&dst) {
            return Err(format!("连线引用了不存在的节点: {src} -> {dst}"));
        }
        adj.entry(src).or_default().push(dst.clone());
        if let Some(d) = in_deg.get_mut(&dst) {
            *d += 1;
        }
    }

    // Topological depth for auto-layout when position is absent
    let mut depth: HashMap<String, usize> = id_set.iter().map(|id| (id.clone(), 0)).collect();
    let mut q: VecDeque<String> = in_deg
        .iter()
        .filter(|(_, &d)| d == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut visited = 0usize;
    while let Some(cur) = q.pop_front() {
        visited += 1;
        let cur_d = depth[&cur];
        if let Some(nexts) = adj.get(&cur) {
            for nxt in nexts {
                let entry = depth.entry(nxt.clone()).or_insert(0);
                if cur_d + 1 > *entry {
                    *entry = cur_d + 1;
                }
                if let Some(d) = in_deg.get_mut(nxt) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        q.push_back(nxt.clone());
                    }
                }
            }
        }
    }
    if visited < id_set.len() {
        return Err("工作流存在环路，请保持为有向无环图 (DAG)".to_string());
    }

    let mut col_counts: HashMap<usize, usize> = HashMap::new();
    if let Some(nodes_mut) = def.get_mut("nodes").and_then(Value::as_array_mut) {
        for n in nodes_mut {
            let has_pos = n
                .get("position")
                .and_then(|p| p.get("x").and(p.get("y")))
                .is_some();
            if !has_pos {
                let id = n.get("id").and_then(Value::as_str).unwrap_or("");
                let col = *depth.get(id).unwrap_or(&0);
                let row = *col_counts.get(&col).unwrap_or(&0);
                col_counts.insert(col, row + 1);
                if let Some(obj) = n.as_object_mut() {
                    obj.insert(
                        "position".to_string(),
                        json!({ "x": 80 + col * 260, "y": 80 + row * 170 }),
                    );
                }
            }
        }
    }

    Ok(())
}
