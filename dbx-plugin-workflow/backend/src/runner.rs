use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use crate::db::WorkflowStore;

#[derive(Debug, Clone)]
pub struct ConfirmDecision {
    pub choice: String,
    pub note: Option<String>,
}

pub struct LocalRunner {
    store: Arc<WorkflowStore>,
    pending_confirms: Arc<Mutex<HashMap<String, mpsc::Sender<ConfirmDecision>>>>,
}

impl LocalRunner {
    pub fn new(store: Arc<WorkflowStore>) -> Self {
        Self {
            store,
            pending_confirms: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn submit_confirm(&self, run_id: &str, node_id: &str, decision: ConfirmDecision) -> Result<(), String> {
        let key = format!("{run_id}:{node_id}");
        let tx = {
            let mut map = self.pending_confirms.lock().unwrap();
            map.remove(&key)
        };
        let Some(tx) = tx else {
            return Err("当前没有等待确认的挂起节点（可能已超时或已处理）".to_string());
        };
        tx.send(decision)
            .map_err(|_| "确认信号发送失败，运行线程已结束".to_string())
    }

    pub fn start_local_run(&self, workflow_id: &str, inputs: Value) -> Result<Value, String> {
        let wf = self
            .store
            .get_workflow(workflow_id)?
            .ok_or_else(|| format!("未找到工作流: {workflow_id}"))?;
        let run = self.store.start_run(workflow_id, inputs.clone())?;
        let run_id = run.run_id.clone();

        let store = Arc::clone(&self.store);
        let confirms = Arc::clone(&self.pending_confirms);
        let def = wf.definition.clone();
        let rid = run_id.clone();

        thread::spawn(move || {
            execute_dag(store, confirms, rid, def, inputs);
        });

        Ok(json!({ "run": run }))
    }
}

fn execute_dag(
    store: Arc<WorkflowStore>,
    confirms: Arc<Mutex<HashMap<String, mpsc::Sender<ConfirmDecision>>>>,
    run_id: String,
    def: Value,
    inputs: Value,
) {
    let nodes = def
        .get("nodes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let edges = def
        .get("edges")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut node_map: HashMap<String, Value> = HashMap::new();
    let mut in_deg: HashMap<String, usize> = HashMap::new();
    let mut order_ids: Vec<String> = Vec::new();
    for n in &nodes {
        if let Some(id) = n.get("id").and_then(Value::as_str) {
            node_map.insert(id.to_string(), n.clone());
            in_deg.insert(id.to_string(), 0);
            order_ids.push(id.to_string());
        }
    }

    let mut out_edges: HashMap<String, Vec<Value>> = HashMap::new();
    for e in &edges {
        let src = e.get("source").and_then(Value::as_str).unwrap_or("");
        let dst = e.get("target").and_then(Value::as_str).unwrap_or("");
        if node_map.contains_key(src) && node_map.contains_key(dst) {
            out_edges.entry(src.to_string()).or_default().push(e.clone());
            *in_deg.entry(dst.to_string()).or_insert(0) += 1;
        }
    }

    // Topological sort
    let mut topo = Vec::new();
    let mut q: VecDeque<String> = order_ids
        .iter()
        .filter(|id| in_deg.get(*id).copied().unwrap_or(0) == 0)
        .cloned()
        .collect();
    while let Some(cur) = q.pop_front() {
        topo.push(cur.clone());
        if let Some(es) = out_edges.get(&cur) {
            for e in es {
                if let Some(dst) = e.get("target").and_then(Value::as_str) {
                    if let Some(d) = in_deg.get_mut(dst) {
                        *d = d.saturating_sub(1);
                        if *d == 0 {
                            q.push_back(dst.to_string());
                        }
                    }
                }
            }
        }
    }

    // Roots start active
    let mut active_nodes: HashSet<String> = order_ids
        .iter()
        .filter(|id| {
            !edges
                .iter()
                .any(|e| e.get("target").and_then(Value::as_str) == Some(id.as_str()))
        })
        .cloned()
        .collect();

    let mut context: HashMap<String, Value> = HashMap::new();
    context.insert("inputs".to_string(), inputs);

    for node_id in topo {
        let Some(node) = node_map.get(&node_id).cloned() else {
            continue;
        };

        if !active_nodes.contains(&node_id) {
            let _ = store.report_step(&run_id, &node_id, "skipped", None, None, None, None);
            continue;
        }

        if node.get("disabled").and_then(Value::as_bool).unwrap_or(false) {
            let _ = store.report_step(&run_id, &node_id, "skipped", None, None, None, None);
            activate_all_outgoing(&node_id, &out_edges, &mut active_nodes);
            continue;
        }

        let node_type = node.get("type").and_then(Value::as_str).unwrap_or("mcp_tool");
        let config = node.get("config").cloned().unwrap_or_else(|| json!({}));
        let resolved_cfg = resolve_templates(&config, &context);

        if node_type == "human_confirm" {
            let prompt = resolved_cfg
                .get("prompt")
                .and_then(Value::as_str)
                .unwrap_or("请确认是否继续执行？")
                .to_string();
            let options: Vec<String> = resolved_cfg
                .get("options")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .filter(|v: &Vec<String>| !v.is_empty())
                .unwrap_or_else(|| vec!["确认发送".to_string(), "取消".to_string()]);

            let confirm_info = json!({
                "prompt": prompt,
                "options": options,
                "contextPreview": context,
            });
            let _ = store.report_step(
                &run_id,
                &node_id,
                "waiting_confirm",
                Some(&confirm_info),
                None,
                None,
                None,
            );

            let (tx, rx) = mpsc::channel::<ConfirmDecision>();
            let key = format!("{run_id}:{node_id}");
            confirms.lock().unwrap().insert(key.clone(), tx);

            let started = Instant::now();
            match rx.recv_timeout(Duration::from_secs(60 * 30)) {
                Ok(decision) => {
                    let dur = started.elapsed().as_millis() as i64;
                    let is_cancel = decision.choice.contains("取消")
                        || decision.choice.eq_ignore_ascii_case("cancel");
                    let out_val = json!({
                        "choice": decision.choice,
                        "note": decision.note,
                    });
                    context.insert(node_id.clone(), out_val.clone());

                    if is_cancel {
                        let _ = store.report_step(
                            &run_id,
                            &node_id,
                            "cancelled",
                            None,
                            Some(&out_val),
                            None,
                            Some(dur),
                        );
                        let _ = store.finish_run(
                            &run_id,
                            "cancelled",
                            Some("用户在人工确认节点选择了取消"),
                        );
                        return;
                    }

                    let _ = store.report_step(
                        &run_id,
                        &node_id,
                        "success",
                        None,
                        Some(&out_val),
                        None,
                        Some(dur),
                    );
                    activate_matching_outgoing(&node_id, &decision.choice, &out_edges, &mut active_nodes);
                }
                Err(_) => {
                    confirms.lock().unwrap().remove(&key);
                    let _ = store.report_step(
                        &run_id,
                        &node_id,
                        "failed",
                        None,
                        None,
                        Some("等待人工确认超时（30 分钟）"),
                        None,
                    );
                    let _ = store.finish_run(&run_id, "timed_out", Some("等待人工确认超时"));
                    return;
                }
            }
            continue;
        }

        let _ = store.report_step(
            &run_id,
            &node_id,
            "running",
            Some(&resolved_cfg),
            None,
            None,
            None,
        );
        let started = Instant::now();

        let step_res = execute_single_node(node_type, &node, &resolved_cfg, &context);
        let dur = started.elapsed().as_millis() as i64;

        match step_res {
            Ok((output, branch_opt)) => {
                context.insert(node_id.clone(), output.clone());
                let _ = store.report_step(
                    &run_id,
                    &node_id,
                    "success",
                    None,
                    Some(&output),
                    None,
                    Some(dur),
                );
                if let Some(branch) = branch_opt {
                    activate_matching_outgoing(&node_id, &branch, &out_edges, &mut active_nodes);
                } else {
                    activate_all_outgoing(&node_id, &out_edges, &mut active_nodes);
                }
            }
            Err(err_msg) => {
                let on_error = node
                    .get("settings")
                    .and_then(|s| s.get("onError"))
                    .and_then(Value::as_str)
                    .unwrap_or("stopWorkflow");
                if on_error == "continue" {
                    let err_out = json!({ "error": err_msg });
                    context.insert(node_id.clone(), err_out.clone());
                    let _ = store.report_step(
                        &run_id,
                        &node_id,
                        "failed",
                        None,
                        Some(&err_out),
                        Some(&err_msg),
                        Some(dur),
                    );
                    activate_all_outgoing(&node_id, &out_edges, &mut active_nodes);
                } else {
                    let _ = store.report_step(
                        &run_id,
                        &node_id,
                        "failed",
                        None,
                        None,
                        Some(&err_msg),
                        Some(dur),
                    );
                    let _ = store.finish_run(&run_id, "failed", Some(&err_msg));
                    return;
                }
            }
        }
    }

    let _ = store.finish_run(&run_id, "completed", Some("本地执行器已完成工作流执行"));
}

fn activate_all_outgoing(
    node_id: &str,
    out_edges: &HashMap<String, Vec<Value>>,
    active_nodes: &mut HashSet<String>,
) {
    if let Some(es) = out_edges.get(node_id) {
        for e in es {
            if let Some(dst) = e.get("target").and_then(Value::as_str) {
                active_nodes.insert(dst.to_string());
            }
        }
    }
}

fn activate_matching_outgoing(
    node_id: &str,
    branch: &str,
    out_edges: &HashMap<String, Vec<Value>>,
    active_nodes: &mut HashSet<String>,
) {
    if let Some(es) = out_edges.get(node_id) {
        for e in es {
            let handle = e.get("sourceHandle").and_then(Value::as_str);
            if handle.is_none() || handle == Some(branch) {
                if let Some(dst) = e.get("target").and_then(Value::as_str) {
                    active_nodes.insert(dst.to_string());
                }
            }
        }
    }
}

fn resolve_templates(val: &Value, ctx: &HashMap<String, Value>) -> Value {
    match val {
        Value::String(s) => Value::String(replace_mustache(s, ctx)),
        Value::Array(arr) => Value::Array(arr.iter().map(|v| resolve_templates(v, ctx)).collect()),
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                out.insert(k.clone(), resolve_templates(v, ctx));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn replace_mustache(input: &str, ctx: &HashMap<String, Value>) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        if let Some(end) = after_open.find("}}") {
            let expr = after_open[..end].trim();
            if let Some(val) = lookup_path(expr, ctx) {
                match val {
                    Value::String(s) => out.push_str(&s),
                    Value::Null => {}
                    other => out.push_str(&other.to_string()),
                }
            } else {
                out.push_str("{{");
                out.push_str(expr);
                out.push_str("}}");
            }
            rest = &after_open[end + 2..];
        } else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn lookup_path(path: &str, ctx: &HashMap<String, Value>) -> Option<Value> {
    let parts: Vec<&str> = path.split('.').map(str::trim).filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    let mut cur = ctx.get(parts[0])?.clone();
    for part in &parts[1..] {
        cur = match cur {
            Value::Object(map) => map.get(*part)?.clone(),
            Value::Array(arr) => {
                let idx: usize = part.parse().ok()?;
                arr.get(idx)?.clone()
            }
            _ => return None,
        };
    }
    Some(cur)
}

fn execute_single_node(
    node_type: &str,
    node: &Value,
    cfg: &Value,
    ctx: &HashMap<String, Value>,
) -> Result<(Value, Option<String>), String> {
    match node_type {
        "trigger" => Ok((ctx.get("inputs").cloned().unwrap_or_else(|| json!({})), None)),
        "wait" => {
            let secs = cfg.get("seconds").and_then(Value::as_u64).unwrap_or(1).min(300);
            thread::sleep(Duration::from_secs(secs));
            Ok((json!({ "waitedSeconds": secs }), None))
        }
        "set" => {
            let raw = cfg.get("fieldsJson").and_then(Value::as_str).unwrap_or("{}");
            let parsed: Value = serde_json::from_str(raw)
                .map_err(|e| format!("Set 节点 JSON 解析失败: {e}"))?;
            Ok((resolve_templates(&parsed, ctx), None))
        }
        "if" | "condition" => {
            let matched = eval_if_node(cfg, ctx);
            let branch = if matched { "true" } else { "false" }.to_string();
            Ok((json!({ "result": matched, "branch": branch }), Some(branch)))
        }
        "switch" => {
            let expr = cfg.get("expression").and_then(Value::as_str).unwrap_or("").trim();
            let val_str = lookup_path(expr.trim_matches(|c| c == '{' || c == '}' || c == ' '), ctx)
                .map(|v| match v {
                    Value::String(s) => s,
                    other => other.to_string(),
                })
                .unwrap_or_else(|| replace_mustache(expr, ctx));
            let cases: Vec<String> = cfg
                .get("cases")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            let matched = cases
                .into_iter()
                .find(|c| c == &val_str)
                .unwrap_or_else(|| "fallback".to_string());
            Ok((json!({ "value": val_str, "branch": matched }), Some(matched)))
        }
        "code" => {
            let lang = cfg.get("language").and_then(Value::as_str).unwrap_or("javascript");
            let code = cfg.get("code").and_then(Value::as_str).unwrap_or("");
            let out = run_local_code(lang, code, ctx)?;
            Ok((out, None))
        }
        "http_request" => {
            let out = run_http_request(cfg)?;
            Ok((out, None))
        }
        "agent_task" => Ok((
            json!({
                "note": "本地执行器模式：已透传上下文给后续节点",
                "instruction": cfg.get("instruction").cloned().unwrap_or(Value::Null),
            }),
            None,
        )),
        "mcp_tool" => {
            let tool = node
                .get("tool")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "MCP 工具节点缺少 tool 字段".to_string())?;
            let out = call_local_dbx_mcp(tool, cfg)?;
            Ok((out, None))
        }
        other => Err(format!("不支持的节点类型: {other}")),
    }
}

fn eval_if_node(cfg: &Value, ctx: &HashMap<String, Value>) -> bool {
    let ignore_case = cfg.get("ignoreCase").and_then(Value::as_bool).unwrap_or(false);
    if let Some(conds) = cfg.get("conditions").and_then(Value::as_array) {
        if !conds.is_empty() {
            return conds.iter().all(|c| {
                let left = c.get("left").and_then(Value::as_str).unwrap_or("").trim();
                let op = c.get("op").and_then(Value::as_str).unwrap_or("exists");
                let right = c.get("right").and_then(Value::as_str).unwrap_or("").trim();
                let lval = replace_mustache(left, ctx);
                let rval = replace_mustache(right, ctx);
                let (lcmp, rcmp) = if ignore_case {
                    (lval.to_lowercase(), rval.to_lowercase())
                } else {
                    (lval.clone(), rval.clone())
                };
                match op {
                    "exists" => !lval.is_empty() && !lval.starts_with("{{"),
                    "notExists" => lval.is_empty() || lval.starts_with("{{"),
                    "isEmpty" => lval.trim().is_empty(),
                    "equals" => lcmp == rcmp,
                    "notEquals" => lcmp != rcmp,
                    "contains" => lcmp.contains(&rcmp),
                    "gt" => lval.parse::<f64>().ok().zip(rval.parse::<f64>().ok()).is_some_and(|(a, b)| a > b),
                    "lt" => lval.parse::<f64>().ok().zip(rval.parse::<f64>().ok()).is_some_and(|(a, b)| a < b),
                    _ => !lval.is_empty(),
                }
            });
        }
    }
    let expr = cfg.get("expression").and_then(Value::as_str).unwrap_or("");
    let resolved = replace_mustache(expr, ctx);
    !resolved.trim().is_empty() && resolved != "false" && resolved != "0"
}

fn run_local_code(lang: &str, code: &str, ctx: &HashMap<String, Value>) -> Result<Value, String> {
    let ctx_json = serde_json::to_string(ctx).unwrap_or_else(|_| "{}".to_string());
    let output = if lang.eq_ignore_ascii_case("python") {
        let script = format!(
            "import json, sys\n_ctx = json.loads(sys.stdin.read())\n_items = [_ctx]\nitems = _items\n{code}\n"
        );
        let mut child = Command::new("python")
            .arg("-c")
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("启动 python 失败: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(ctx_json.as_bytes());
        }
        child.wait_with_output().map_err(|e| format!("执行 python 失败: {e}"))?
    } else {
        let script = format!(
            "const fs=require('fs');const _ctx=JSON.parse(fs.readFileSync(0,'utf8'));const items=[_ctx];const _items=items;const res=(function(){{\n{code}\n}})();console.log(JSON.stringify(res===undefined?_ctx:res));"
        );
        let mut child = Command::new("node")
            .arg("-e")
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("启动 node 失败: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(ctx_json.as_bytes());
        }
        child.wait_with_output().map_err(|e| format!("执行 node 失败: {e}"))?
    };

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("脚本执行失败: {err}"));
    }
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(serde_json::from_str(&stdout).unwrap_or_else(|_| json!({ "stdout": stdout })))
}

fn run_http_request(cfg: &Value) -> Result<Value, String> {
    let method = cfg
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("GET")
        .to_uppercase();
    let url = cfg
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "HTTP Request 节点缺少 url".to_string())?;

    let connector = native_tls::TlsConnector::new()
        .map_err(|e| format!("初始化 TLS 失败: {e}"))?;
    let agent = ureq::AgentBuilder::new()
        .tls_connector(Arc::new(connector))
        .timeout(Duration::from_secs(20))
        .build();

    let mut req = agent.request(&method, url);
    if let Some(headers_raw) = cfg.get("headersJson").and_then(Value::as_str) {
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(headers_raw) {
            for (k, v) in map {
                if let Some(vs) = v.as_str() {
                    req = req.set(&k, vs);
                }
            }
        }
    }

    let resp = if method == "POST" || method == "PUT" || method == "PATCH" {
        let body = cfg.get("bodyText").and_then(Value::as_str).unwrap_or("");
        req.set("Content-Type", "application/json")
            .send_string(body)
    } else {
        req.call()
    };

    match resp {
        Ok(r) => {
            let status = r.status();
            let text = r.into_string().unwrap_or_default();
            let body = serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text));
            Ok(json!({ "status": status, "body": body }))
        }
        Err(ureq::Error::Status(code, r)) => {
            let text = r.into_string().unwrap_or_default();
            Err(format!("HTTP {code}: {text}"))
        }
        Err(e) => Err(format!("HTTP 请求异常: {e}")),
    }
}

fn find_dbx_mcp_binary() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(profile).join(".dbx").join("bin").join("dbx-mcp.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    #[cfg(not(target_os = "windows"))]
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join(".dbx").join("bin").join("dbx-mcp");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn call_local_dbx_mcp(tool_name: &str, args: &Value) -> Result<Value, String> {
    let mut cleaned_args = Map::new();
    if let Some(obj) = args.as_object() {
        for (k, v) in obj {
            if let Value::String(s) = v {
                if s.trim().is_empty() {
                    continue;
                }
            }
            cleaned_args.insert(k.clone(), v.clone());
        }
    }

    let mut cmd = if let Some(bin) = find_dbx_mcp_binary() {
        Command::new(bin)
    } else {
        let mut c = Command::new("npx");
        c.args(["-y", "@dbx-app/mcp-server"]);
        c
    };

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 dbx-mcp 失败: {e}"))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "无法打开 dbx-mcp stdin".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "无法打开 dbx-mcp stdout".to_string())?;

    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "dbx-plugin-workflow-runner", "version": "0.1.0" }
        }
    });
    let inited_notif = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    });
    let call_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": tool_name,
            "arguments": Value::Object(cleaned_args)
        }
    });

    writeln!(stdin, "{init_req}").map_err(|e| format!("写入 initialize 失败: {e}"))?;
    writeln!(stdin, "{inited_notif}").map_err(|e| format!("写入 initialized 失败: {e}"))?;
    writeln!(stdin, "{call_req}").map_err(|e| format!("写入 tools/call 失败: {e}"))?;
    let _ = stdin.flush();
    drop(stdin);

    let reader = BufReader::new(stdout);
    let mut call_resp: Option<Value> = None;
    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(msg) = serde_json::from_str::<Value>(trimmed) {
            if msg.get("id").and_then(Value::as_i64) == Some(2) {
                call_resp = Some(msg);
                break;
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();

    let resp = call_resp.ok_or_else(|| format!("dbx-mcp 未返回工具 {tool_name} 的执行结果"))?;
    if let Some(err) = resp.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("MCP 工具调用失败");
        return Err(msg.to_string());
    }

    let result = resp.get("result").cloned().unwrap_or_else(|| json!({}));
    let is_err = result.get("isError").and_then(Value::as_bool).unwrap_or(false);
    let text = result
        .get("content")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    if is_err {
        return Err(if text.is_empty() {
            format!("工具 {tool_name} 执行失败")
        } else {
            text
        });
    }

    if let Ok(parsed) = serde_json::from_str::<Value>(&text) {
        return Ok(parsed);
    }

    Ok(parse_markdown_table_or_text(&text))
}

fn parse_markdown_table_or_text(text: &str) -> Value {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| l.starts_with('|')).collect();
    if lines.len() >= 3 {
        let headers: Vec<String> = lines[0]
            .trim_matches('|')
            .split('|')
            .map(|s| s.trim().to_string())
            .collect();
        let row_vals: Vec<String> = lines[2]
            .trim_matches('|')
            .split('|')
            .map(|s| s.trim().to_string())
            .collect();
        let mut obj = Map::new();
        for (i, h) in headers.iter().enumerate() {
            if !h.is_empty() {
                obj.insert(h.clone(), Value::String(row_vals.get(i).cloned().unwrap_or_default()));
            }
        }
        obj.insert("_raw".to_string(), Value::String(text.to_string()));
        return Value::Object(obj);
    }
    json!({ "text": text })
}
