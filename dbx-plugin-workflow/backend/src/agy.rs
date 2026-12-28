use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::db::WorkflowStore;
use crate::mcp;

pub const AGY_SETTINGS_KEY: &str = "agy_settings";

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AgySettings {
    #[serde(default)]
    pub cli_path: String,
    #[serde(default)]
    pub http_proxy: String,
    #[serde(default)]
    pub https_proxy: String,
    #[serde(default)]
    pub no_proxy: String,
    #[serde(default)]
    pub workspace: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub permission_mode: String, // "" | "auto" | "accept-edits" | "skip-permissions"
    #[serde(default)]
    pub extra_env: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyMessage {
    pub id: String,
    pub role: String, // "user" | "assistant" | "system" | "tool"
    pub text: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgySessionSnapshot {
    pub session_id: String,
    pub workflow_id: String,
    pub workflow_name: String,
    pub status: String, // "running" | "waiting_input" | "completed" | "failed" | "stopped"
    pub needs_attention: bool,
    pub conversation_id: Option<String>,
    pub message_count: usize,
    pub last_message_preview: String,
    pub started_at: i64,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<AgyMessage>>,
}

struct AgySessionData {
    session_id: String,
    workflow_id: String,
    workflow_name: String,
    status: String,
    needs_attention: bool,
    conversation_id: Option<String>,
    messages: Vec<AgyMessage>,
    started_at: i64,
    updated_at: i64,
    stdin: Option<ChildStdin>,
    child: Option<Child>,
    settings: AgySettings,
}

impl AgySessionData {
    fn summary(&self, include_messages: bool) -> AgySessionSnapshot {
        let last_preview = self
            .messages
            .iter()
            .rev()
            .find(|m| m.role == "assistant" || m.role == "system")
            .map(|m| {
                let s = m.text.replace('\n', " ");
                if s.chars().count() > 90 {
                    format!("{}…", s.chars().take(90).collect::<String>())
                } else {
                    s
                }
            })
            .unwrap_or_default();
        AgySessionSnapshot {
            session_id: self.session_id.clone(),
            workflow_id: self.workflow_id.clone(),
            workflow_name: self.workflow_name.clone(),
            status: self.status.clone(),
            needs_attention: self.needs_attention,
            conversation_id: self.conversation_id.clone(),
            message_count: self.messages.len(),
            last_message_preview: last_preview,
            started_at: self.started_at,
            updated_at: self.updated_at,
            messages: if include_messages {
                Some(self.messages.clone())
            } else {
                None
            },
        }
    }
}

pub fn detect_agy_cli() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let candidate = PathBuf::from(profile)
                .join(".gemini")
                .join("bin")
                .join("agy.exe");
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
        Some("agy.exe".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let candidate = PathBuf::from(home).join(".gemini").join("bin").join("agy");
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
        Some("agy".to_string())
    }
}

pub struct AgyManager {
    store: Arc<WorkflowStore>,
    sessions: Arc<Mutex<HashMap<String, AgySessionData>>>,
}

impl AgyManager {
    pub fn new(store: Arc<WorkflowStore>) -> Self {
        Self {
            store,
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn load_settings(&self) -> Result<AgySettings, String> {
        match self.store.get_setting(AGY_SETTINGS_KEY)? {
            Some(raw) if !raw.trim().is_empty() => {
                serde_json::from_str::<AgySettings>(&raw)
                    .map_err(|e| format!("解析 Antigravity 设置失败: {e}"))
            }
            _ => Ok(AgySettings::default()),
        }
    }

    pub fn save_settings(&self, settings: AgySettings) -> Result<AgySettings, String> {
        let json_str = serde_json::to_string(&settings)
            .map_err(|e| format!("序列化 Antigravity 设置失败: {e}"))?;
        self.store.set_setting(AGY_SETTINGS_KEY, &json_str)?;
        Ok(settings)
    }

    pub fn list_sessions(&self) -> Vec<AgySessionSnapshot> {
        let mut map = self.sessions.lock().unwrap();
        reconcile_all_sessions(&mut map, &self.store);
        let mut out: Vec<AgySessionSnapshot> = map.values().map(|s| s.summary(false)).collect();
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        out
    }

    pub fn get_session(&self, session_id: &str) -> Option<AgySessionSnapshot> {
        let mut map = self.sessions.lock().unwrap();
        reconcile_all_sessions(&mut map, &self.store);
        map.get(session_id).map(|s| s.summary(true))
    }

    pub fn start_workflow_session(
        &self,
        workflow_id: &str,
        inputs: Value,
    ) -> Result<AgySessionSnapshot, String> {
        let wf = self
            .store
            .get_workflow(workflow_id)?
            .ok_or_else(|| format!("未找到工作流: {workflow_id}"))?;
        let settings = self.load_settings()?;
        let cli_path = resolve_cli_path(&settings)?;

        let (guidelines, _) = mcp::resolve_agent_guidelines(&self.store);
        let custom_prompt = wf
            .definition
            .get("agentPrompt")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let inputs_str = serde_json::to_string_pretty(&inputs).unwrap_or_else(|_| "{}".to_string());
        let mut prompt = format!(
            "请帮我执行 DBX 工作流「{}」(workflowId: {})。\n\n\
             【本次运行入参】\n```json\n{}\n```\n\n\
             请先调用 `get_workflow_definition` 获取最新定义并严格按以下步骤与规范执行。\n\n\
             【DBX 内置 Chat 交互协议（强制，优先级最高）】\n\
             当前运行在 DBX 内置 Chat 无头模式中，客户端**不支持** `ask_question` 工具（调用会返回空选择并报错）。\n\
             因此请**绝对不要调用 `ask_question`**！\n\
             每当需要：\n\
             - 收集或确认入参（如 envName、username）\n\
             - 让用户从查询结果/模板列表中选择\n\
             - 节点执行失败（如端口未通、Token 失效、报错）时询问下一步处理方式\n\
             请**不要直接结束工作流**，而是先暂停并在回复末尾输出一个 `choices` 代码块（DBX Chat 会把它渲染成和 IDE 一样的可点选卡片）：\n\
             ```choices\n\
             {{\n\
               \"questions\": [\n\
                 {{\n\
                   \"key\": \"字段或决策标识\",\n\
                   \"title\": \"清晰的问题标题\",\n\
                   \"multi\": false,\n\
                   \"allowOther\": true,\n\
                   \"options\": [\n\
                     {{ \"label\": \"选项标题\", \"detail\": \"可选说明\", \"value\": \"选择后传回的值\", \"tone\": \"primary|danger|default\" }}\n\
                   ]\n\
                 }}\n\
               ]\n\
             }}\n\
             ```\n\
             收到用户提交的选择后再继续下一步。节点失败时，默认给出「我已修复/启动隧道，请重试」「手动提供值并跳过该节点」「取消并结束本次工作流」三个选项。\n\n{}",
            wf.name, wf.id, inputs_str, guidelines
        );
        if let Some(extra) = custom_prompt {
            prompt.push_str(&format!("\n\n【本工作流附加指令】\n{extra}"));
        }

        let session_id = format!("agy-{}", &Uuid::new_v4().to_string()[..8]);
        let ts = now_ms();

        let (mut child, mut stdin, stdout, stderr) =
            spawn_agy_process(&cli_path, &settings, None)?;

        let init_msg = format_user_ndjson(&prompt);
        if let Err(e) = writeln!(stdin, "{init_msg}").and_then(|_| stdin.flush()) {
            let _ = child.kill();
            return Err(format!("向 agy 写入初始 Prompt 失败: {e}"));
        }

        let data = AgySessionData {
            session_id: session_id.clone(),
            workflow_id: wf.id.clone(),
            workflow_name: wf.name.clone(),
            status: "running".to_string(),
            needs_attention: false,
            conversation_id: None,
            messages: vec![AgyMessage {
                id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                role: "user".to_string(),
                text: prompt,
                timestamp: ts,
            }],
            started_at: ts,
            updated_at: ts,
            stdin: Some(stdin),
            child: Some(child),
            settings,
        };
        let snap = data.summary(true);

        {
            let mut map = self.sessions.lock().unwrap();
            map.insert(session_id.clone(), data);
        }

        spawn_stdout_reader(
            Arc::clone(&self.sessions),
            Arc::clone(&self.store),
            session_id.clone(),
            stdout,
        );
        spawn_stderr_reader(Arc::clone(&self.sessions), session_id, stderr);

        Ok(snap)
    }

    pub fn send_user_message(
        &self,
        session_id: &str,
        text: &str,
    ) -> Result<AgySessionSnapshot, String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err("消息内容不能为空".to_string());
        }

        let respawn_info: Option<(String, AgySettings, Option<String>)>;
        {
            let mut map = self.sessions.lock().unwrap();
            let sess = map
                .get_mut(session_id)
                .ok_or_else(|| format!("未找到 Antigravity 会话: {session_id}"))?;

            let ts = now_ms();
            sess.messages.push(AgyMessage {
                id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                role: "user".to_string(),
                text: trimmed.to_string(),
                timestamp: ts,
            });
            sess.status = "running".to_string();
            sess.needs_attention = false;
            sess.updated_at = ts;

            let line = format_user_ndjson(trimmed);
            if let Some(stdin) = sess.stdin.as_mut() {
                if writeln!(stdin, "{line}").and_then(|_| stdin.flush()).is_ok() {
                    return Ok(sess.summary(true));
                }
                // Pipe broken; fall through to respawn
                sess.stdin = None;
            }
            let cli_path = resolve_cli_path(&sess.settings)?;
            respawn_info = Some((cli_path, sess.settings.clone(), sess.conversation_id.clone()));
        }

        if let Some((cli_path, settings, conv_id)) = respawn_info {
            let (mut child, mut stdin, stdout, stderr) =
                spawn_agy_process(&cli_path, &settings, conv_id.as_deref())?;
            let line = format_user_ndjson(trimmed);
            if let Err(e) = writeln!(stdin, "{line}").and_then(|_| stdin.flush()) {
                let _ = child.kill();
                return Err(format!("重启 agy 并发送消息失败: {e}"));
            }
            {
                let mut map = self.sessions.lock().unwrap();
                if let Some(sess) = map.get_mut(session_id) {
                    sess.stdin = Some(stdin);
                    sess.child = Some(child);
                    sess.status = "running".to_string();
                    sess.needs_attention = false;
                    sess.updated_at = now_ms();
                    spawn_stdout_reader(
                        Arc::clone(&self.sessions),
                        Arc::clone(&self.store),
                        session_id.to_string(),
                        stdout,
                    );
                    spawn_stderr_reader(
                        Arc::clone(&self.sessions),
                        session_id.to_string(),
                        stderr,
                    );
                    return Ok(sess.summary(true));
                }
            }
            let _ = child.kill();
        }

        Err("发送消息失败".to_string())
    }

    pub fn stop_session(&self, session_id: &str) -> Result<AgySessionSnapshot, String> {
        let mut map = self.sessions.lock().unwrap();
        let sess = map
            .get_mut(session_id)
            .ok_or_else(|| format!("未找到 Antigravity 会话: {session_id}"))?;
        sess.stdin = None;
        if let Some(mut child) = sess.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        sess.status = "stopped".to_string();
        sess.needs_attention = false;
        sess.updated_at = now_ms();
        sess.messages.push(AgyMessage {
            id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
            role: "system".to_string(),
            text: "已手动停止该 Antigravity 会话。".to_string(),
            timestamp: sess.updated_at,
        });
        Ok(sess.summary(true))
    }

    /// Ask `agy` in a fast one-shot call to propose mouse-clickable UI options
    /// when workflow inputs or human-intervention replies cannot be parsed deterministically.
    pub fn suggest_ui(&self, mode: &str, context: &str) -> Result<Value, String> {
        let settings = self.load_settings()?;
        let cli_path = resolve_cli_path(&settings)?;

        let prompt = if mode == "inputs" {
            format!(
                "你是 UI 交互助手。请根据下面的工作流名称与入参 Schema，为每个缺少明确预设值的字段推荐 2~5 个用户最常用的点选值，避免用户手动敲键盘。\n\
                 请**仅输出一个合法的 JSON 对象**（不要输出解释文字）：\n\
                 {{\"fields\":[{{\"key\":\"参数名\",\"options\":[{{\"label\":\"展示文本\",\"value\":\"实际填入值\"}}]}}]}}\n\n\
                 上下文：\n{}",
                context.trim()
            )
        } else {
            format!(
                "你是 UI 交互助手。请根据下面的 AI 工作流最新回复，判断用户最可能需要做的选择或操作，生成 2~6 个可以直接用鼠标点击回复的选项卡，最大程度免去键盘输入。\n\
                 请**仅输出一个合法的 JSON 对象**（不要输出解释文字）：\n\
                 {{\"multi\":false,\"options\":[{{\"label\":\"简短标题\",\"detail\":\"可选补充说明\",\"value\":\"点击后发送给 AI 的完整回复文本\",\"tone\":\"primary|danger|default\"}}]}}\n\n\
                 最新回复：\n{}",
                context.trim()
            )
        };

        let (mut child, mut stdin, stdout, _stderr) =
            spawn_agy_process(&cli_path, &settings, None)?;

        let init_msg = format_user_ndjson(&prompt);
        writeln!(stdin, "{init_msg}")
            .and_then(|_| stdin.flush())
            .map_err(|e| format!("向 agy 发送 UI 推荐请求失败: {e}"))?;
        drop(stdin);

        let mut response_text = String::new();
        let mut err_text = String::new();
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            let ev = val
                .get("event")
                .or_else(|| val.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if ev == "step_update" {
                if let Some(delta) = val
                    .get("step_update")
                    .and_then(|su| su.get("text_delta"))
                    .and_then(Value::as_str)
                {
                    response_text.push_str(delta);
                }
            } else if ev == "result" {
                if let Some(res_obj) = val.get("result") {
                    if let Some(r) = res_obj.get("response").and_then(Value::as_str) {
                        if !r.trim().is_empty() {
                            response_text = r.to_string();
                        }
                    }
                    if let Some(e) = res_obj.get("error").and_then(Value::as_str) {
                        if !e.trim().is_empty() {
                            err_text = e.to_string();
                        }
                    }
                }
                break;
            }
        }
        let _ = child.kill();
        let _ = child.wait();

        if !err_text.is_empty() && response_text.trim().is_empty() {
            return Err(format!("agy 推荐 UI 失败: {err_text}"));
        }

        extract_json_object(&response_text)
            .ok_or_else(|| "agy 返回内容不包含可解析的 JSON 选项".to_string())
    }
}

fn extract_json_object(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        if v.is_object() {
            return Some(v);
        }
    }
    if let Some(start) = trimmed.find("```") {
        let after = &trimmed[start + 3..];
        let body = after
            .strip_prefix("json")
            .or_else(|| after.strip_prefix("JSON"))
            .unwrap_or(after);
        if let Some(end) = body.find("```") {
            let candidate = body[..end].trim();
            if let Ok(v) = serde_json::from_str::<Value>(candidate) {
                if v.is_object() {
                    return Some(v);
                }
            }
        }
    }
    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    if end > start {
        if let Ok(v) = serde_json::from_str::<Value>(&trimmed[start..=end]) {
            if v.is_object() {
                return Some(v);
            }
        }
    }
    None
}

fn resolve_cli_path(settings: &AgySettings) -> Result<String, String> {
    let custom = settings.cli_path.trim();
    if !custom.is_empty() {
        return Ok(custom.to_string());
    }
    detect_agy_cli().ok_or_else(|| "未找到 agy CLI，请在 Antigravity 环境设置中指定路径。".to_string())
}

fn format_user_ndjson(text: &str) -> String {
    json!({
        "event": "user",
        "message": {
            "role": "user",
            "content": [{ "type": "text", "text": text }]
        }
    })
    .to_string()
}

fn spawn_agy_process(
    cli_path: &str,
    settings: &AgySettings,
    conversation_id: Option<&str>,
) -> Result<(Child, ChildStdin, std::process::ChildStdout, std::process::ChildStderr), String> {
    let mut cmd = Command::new(cli_path);
    cmd.args([
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
    ]);
    if let Some(cid) = conversation_id.filter(|s| !s.trim().is_empty()) {
        cmd.args(["--conversation", cid]);
    }
    let ws = settings.workspace.trim();
    if !ws.is_empty() {
        cmd.args(["--add-dir", ws]);
    }
    let model = settings.model.trim();
    if !model.is_empty() {
        cmd.args(["--model", model]);
    }
    match settings.permission_mode.trim() {
        "auto" => {
            cmd.args(["--mode", "auto"]);
        }
        "accept-edits" => {
            cmd.args(["--mode", "accept-edits"]);
        }
        "skip-permissions" => {
            cmd.arg("--dangerously-skip-permissions");
        }
        _ => {}
    }

    // Apply VPN / Proxy environment variables
    let hp = settings.http_proxy.trim();
    if !hp.is_empty() {
        cmd.env("HTTP_PROXY", hp).env("http_proxy", hp);
    }
    let hsp = settings.https_proxy.trim();
    if !hsp.is_empty() {
        cmd.env("HTTPS_PROXY", hsp).env("https_proxy", hsp);
    }
    let np = settings.no_proxy.trim();
    if !np.is_empty() {
        cmd.env("NO_PROXY", np).env("no_proxy", np);
    }
    for line in settings.extra_env.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            if !key.is_empty() {
                cmd.env(key, v.trim());
            }
        }
    }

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
        .map_err(|e| format!("启动 agy ({cli_path}) 失败: {e}"))?;

    let stdin = child.stdin.take().ok_or("无法打开 agy stdin")?;
    let stdout = child.stdout.take().ok_or("无法打开 agy stdout")?;
    let stderr = child.stderr.take().ok_or("无法打开 agy stderr")?;
    Ok((child, stdin, stdout, stderr))
}

fn extract_text_from_value(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(arr) = v.as_array() {
        let mut parts = Vec::new();
        for item in arr {
            if let Some(t) = item.get("text").and_then(Value::as_str) {
                parts.push(t.to_string());
            } else if let Some(s) = item.as_str() {
                parts.push(s.to_string());
            }
        }
        return parts.join("");
    }
    if let Some(obj) = v.as_object() {
        if let Some(t) = obj.get("text").and_then(Value::as_str) {
            return t.to_string();
        }
        if let Some(c) = obj.get("content") {
            return extract_text_from_value(c);
        }
    }
    String::new()
}

fn detect_finished_workflow(
    store: &WorkflowStore,
    workflow_id: &str,
    started_at: i64,
) -> Option<(String, Option<String>)> {
    let runs = store.list_runs(20).ok()?;
    for r in runs {
        if r.workflow_id == workflow_id && r.started_at >= started_at - 2000 {
            if matches!(r.status.as_str(), "completed" | "failed" | "cancelled" | "timed_out") {
                return Some((r.status, r.summary));
            }
        }
    }
    None
}

fn append_run_summary_if_missing(sess: &mut AgySessionData, wf_status: &str, summary: Option<&str>) {
    let Some(raw) = summary.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    let already_shown = sess
        .messages
        .iter()
        .rev()
        .take(4)
        .any(|m| m.text.contains(raw));
    if already_shown {
        return;
    }
    let header = match wf_status {
        "failed" => "❌ **工作流执行失败**",
        "completed" => "✅ **工作流已完成**",
        "cancelled" => "⚠ **工作流已取消**",
        "timed_out" => "⚠ **工作流已超时**",
        _ => "ℹ **工作流已结束**",
    };
    sess.messages.push(AgyMessage {
        id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
        role: "assistant".to_string(),
        text: format!("{header}\n\n{raw}"),
        timestamp: now_ms(),
    });
}

fn has_waiting_confirm_step(store: &WorkflowStore, workflow_id: &str, started_at: i64) -> bool {
    let Ok(runs) = store.list_runs(20) else {
        return false;
    };
    for r in runs {
        if r.workflow_id == workflow_id && r.started_at >= started_at - 2000 && r.status == "running" {
            if let Ok(Some(detail)) = store.get_run_detail(&r.run_id) {
                if let Some(steps) = detail.get("steps").and_then(Value::as_array) {
                    if steps.iter().any(|s| {
                        s.get("status").and_then(Value::as_str) == Some("waiting_confirm")
                    }) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn looks_like_waiting_for_human(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let full_lower = trimmed.to_lowercase();
    // Explicit structured choice/question block ALWAYS means waiting for user input.
    if full_lower.contains("```choices") || full_lower.contains("```options") {
        return true;
    }
    let tail: String = trimmed
        .chars()
        .rev()
        .take(360)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let lower = tail.to_lowercase();
    tail.contains('？')
        || tail.contains('?')
        || tail.contains("请确认")
        || tail.contains("请选择")
        || tail.contains("请先选择")
        || tail.contains("请填写")
        || tail.contains("请提供")
        || tail.contains("请告诉")
        || tail.contains("请问下一步")
        || tail.contains("必填参数")
        || tail.contains("是否继续")
        || tail.contains("回复")
        || lower.contains("please confirm")
        || lower.contains("please choose")
        || lower.contains("please select")
        || lower.contains("would you like")
        || lower.contains("let me know")
        || lower.contains("waiting for")
}

fn close_session_process(sess: &mut AgySessionData, final_status: String) {
    sess.stdin = None;
    if let Some(mut child) = sess.child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    sess.status = final_status;
    sess.needs_attention = false;
    sess.updated_at = now_ms();
}

fn reconcile_all_sessions(
    map: &mut HashMap<String, AgySessionData>,
    store: &WorkflowStore,
) {
    for sess in map.values_mut() {
        if sess.status == "running" || sess.status == "waiting_input" {
            if let Some((wf_status, summary)) =
                detect_finished_workflow(store, &sess.workflow_id, sess.started_at)
            {
                append_run_summary_if_missing(sess, &wf_status, summary.as_deref());
                close_session_process(sess, wf_status);
            }
        }
    }
}

fn spawn_stdout_reader(
    sessions: Arc<Mutex<HashMap<String, AgySessionData>>>,
    store: Arc<WorkflowStore>,
    session_id: String,
    stdout: std::process::ChildStdout,
) {
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let parsed = serde_json::from_str::<Value>(trimmed).ok();
            let mut map = sessions.lock().unwrap();
            let Some(sess) = map.get_mut(&session_id) else {
                break;
            };
            let ts = now_ms();
            sess.updated_at = ts;

            if let Some(val) = parsed {
                if let Some(cid) = val
                    .get("conversation_id")
                    .or_else(|| val.get("conversationId"))
                    .or_else(|| val.get("session_id"))
                    .and_then(Value::as_str)
                {
                    if !cid.is_empty() {
                        sess.conversation_id = Some(cid.to_string());
                    }
                }

                let ev_type = val
                    .get("event")
                    .or_else(|| val.get("type"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                match ev_type {
                    "init" => {
                        if let Some(m) = val
                            .get("init")
                            .and_then(|i| i.get("model"))
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                        {
                            sess.messages.push(AgyMessage {
                                id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                                role: "system".to_string(),
                                text: format!("🤖 模型：{m}"),
                                timestamp: ts,
                            });
                        }
                    }
                    "step_update" => {
                        let su = val.get("step_update").unwrap_or(&val);
                        if let Some(cid) = su
                            .get("conversation_id")
                            .or_else(|| su.get("conversationId"))
                            .and_then(Value::as_str)
                        {
                            if !cid.is_empty() {
                                sess.conversation_id = Some(cid.to_string());
                            }
                        }

                        let step_type = su
                            .get("step_type")
                            .or_else(|| su.get("type"))
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let state = su
                            .get("state")
                            .and_then(Value::as_str)
                            .unwrap_or("");

                        // 1. Live text_delta streaming (agent_response etc.)
                        if let Some(delta) = su
                            .get("text_delta")
                            .or_else(|| su.get("delta"))
                            .and_then(Value::as_str)
                        {
                            if !delta.is_empty() {
                                append_or_push_assistant(sess, delta, ts, true);
                            }
                        }

                        // 2. Live thinking / reasoning delta
                        let think_opt = su
                            .get("thinking_delta")
                            .or_else(|| su.get("thought"))
                            .or_else(|| su.get("thinking"))
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty());
                        if let Some(th) = think_opt {
                            if let Some(last) = sess.messages.last_mut() {
                                if last.role == "system" && last.text.starts_with("💭 ") {
                                    if last.text.chars().count() < 260 {
                                        last.text.push_str(th);
                                    }
                                    last.timestamp = ts;
                                } else {
                                    sess.messages.push(AgyMessage {
                                        id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                                        role: "system".to_string(),
                                        text: format!("💭 {th}"),
                                        timestamp: ts,
                                    });
                                }
                            } else {
                                sess.messages.push(AgyMessage {
                                    id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                                    role: "system".to_string(),
                                    text: format!("💭 {th}"),
                                    timestamp: ts,
                                });
                            }
                        }

                        // 3. Tool / command / action step updates
                        let is_noise = matches!(step_type, "user_input" | "agent_response" | "thinking" | "thought");
                        let tool_name = su
                            .get("tool_name")
                            .or_else(|| su.get("toolName"))
                            .or_else(|| su.get("tool_call").and_then(|tc| tc.get("name")))
                            .or_else(|| su.get("name"))
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty());

                        if !is_noise && (!step_type.is_empty() || tool_name.is_some()) {
                            let label_name = tool_name.unwrap_or(step_type);
                            let is_done = state.eq_ignore_ascii_case("DONE");
                            let err_detail = su
                                .get("error")
                                .or_else(|| su.get("error_message"))
                                .or_else(|| su.get("short_error"))
                                .or_else(|| su.get("reason"))
                                .or_else(|| su.get("stderr"))
                                .or_else(|| su.get("detail"))
                                .or_else(|| su.get("message"))
                                .or_else(|| {
                                    su.get("tool_result").and_then(|tr| {
                                        tr.get("error")
                                            .or_else(|| tr.get("stderr"))
                                            .or_else(|| tr.get("message"))
                                    })
                                })
                                .or_else(|| {
                                    su.get("tool_call").and_then(|tc| {
                                        tc.get("error").or_else(|| tc.get("error_message"))
                                    })
                                })
                                .map(|v| {
                                    let s = if let Some(str_v) = v.as_str() {
                                        str_v.to_string()
                                    } else {
                                        let extracted = extract_text_from_value(v);
                                        if extracted.is_empty() {
                                            v.to_string()
                                        } else {
                                            extracted
                                        }
                                    };
                                    s.replace('\n', " ").trim().to_string()
                                })
                                .filter(|s| !s.is_empty() && s != "null" && s != "{}");

                            let is_err = state.eq_ignore_ascii_case("ERROR")
                                || state.eq_ignore_ascii_case("FAILED")
                                || su.get("is_error").and_then(Value::as_bool).unwrap_or(false)
                                || err_detail.is_some();

                            let args_preview = if is_err {
                                let raw_err = err_detail
                                    .or_else(|| {
                                        su.get("output")
                                            .or_else(|| {
                                                su.get("tool_result").and_then(|tr| {
                                                    tr.get("output").or_else(|| tr.get("content"))
                                                })
                                            })
                                            .map(|v| {
                                                if let Some(s) = v.as_str() {
                                                    s.replace('\n', " ").trim().to_string()
                                                } else {
                                                    v.to_string()
                                                }
                                            })
                                            .filter(|s| !s.is_empty() && s != "null" && s != "{}")
                                    })
                                    .unwrap_or_else(|| su.to_string());
                                if raw_err.chars().count() > 260 {
                                    format!("{}…", raw_err.chars().take(260).collect::<String>())
                                } else {
                                    raw_err
                                }
                            } else {
                                su.get("tool_call")
                                    .and_then(|tc| {
                                        tc.get("input")
                                            .or_else(|| tc.get("arguments"))
                                            .or_else(|| tc.get("args"))
                                    })
                                    .or_else(|| su.get("input"))
                                    .or_else(|| su.get("arguments"))
                                    .or_else(|| su.get("summary"))
                                    .or_else(|| su.get("command"))
                                    .map(|v| {
                                        let s = if let Some(str_v) = v.as_str() {
                                            str_v.to_string()
                                        } else {
                                            v.to_string()
                                        };
                                        if s.chars().count() > 120 {
                                            format!("{}…", s.chars().take(120).collect::<String>())
                                        } else {
                                            s
                                        }
                                    })
                                    .filter(|s| !s.is_empty() && s != "{}")
                                    .unwrap_or_default()
                            };

                            let prefix = if is_err {
                                "⚠"
                            } else if is_done {
                                "✓"
                            } else {
                                "🔧"
                            };
                            let text = if args_preview.is_empty() {
                                format!("{prefix} {label_name}")
                            } else if is_err {
                                format!("{prefix} {label_name}：{args_preview}")
                            } else {
                                format!("{prefix} {label_name} {args_preview}")
                            };
                            let dup = sess
                                .messages
                                .last()
                                .is_some_and(|m| m.role == "tool" && m.text == text);
                            if !dup {
                                sess.messages.push(AgyMessage {
                                    id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                                    role: "tool".to_string(),
                                    text,
                                    timestamp: ts,
                                });
                            }
                        }
                    }
                    "assistant" | "message" | "assistant_message" | "text" => {
                        let text = val
                            .get("message")
                            .or_else(|| val.get("content"))
                            .or_else(|| val.get("text"))
                            .map(extract_text_from_value)
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| extract_text_from_value(&val));
                        if !text.is_empty() {
                            append_or_push_assistant(sess, &text, ts, false);
                        }
                    }
                    "content_block_delta" | "delta" | "text_delta" => {
                        let delta = val
                            .get("delta")
                            .and_then(|d| d.get("text").or(Some(d)))
                            .or_else(|| val.get("text"))
                            .map(extract_text_from_value)
                            .unwrap_or_default();
                        if !delta.is_empty() {
                            append_or_push_assistant(sess, &delta, ts, true);
                        }
                    }
                    "thinking" | "thought" | "reasoning" => {
                        let th = val
                            .get("thinking")
                            .or_else(|| val.get("thought"))
                            .or_else(|| val.get("text"))
                            .map(extract_text_from_value)
                            .unwrap_or_default();
                        if !th.is_empty() {
                            let short = if th.chars().count() > 220 {
                                format!("{}…", th.chars().take(220).collect::<String>())
                            } else {
                                th
                            };
                            sess.messages.push(AgyMessage {
                                id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                                role: "system".to_string(),
                                text: format!("💭 {short}"),
                                timestamp: ts,
                            });
                        }
                    }
                    "result" => {
                        let res_obj = val.get("result");
                        if let Some(cid) = res_obj
                            .and_then(|r| r.get("conversation_id"))
                            .and_then(Value::as_str)
                        {
                            if !cid.is_empty() {
                                sess.conversation_id = Some(cid.to_string());
                            }
                        }
                        let res_text = res_obj
                            .and_then(|r| r.get("response").or(Some(r)))
                            .map(extract_text_from_value)
                            .unwrap_or_default();
                        if !res_text.is_empty() {
                            let already_shown = sess
                                .messages
                                .last()
                                .is_some_and(|m| m.role == "assistant" && m.text.trim() == res_text.trim());
                            if !already_shown {
                                append_or_push_assistant(sess, &res_text, ts, false);
                            }
                        }
                        let res_err = res_obj
                            .and_then(|r| r.get("error"))
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty());
                        let is_err = val.get("is_error").and_then(Value::as_bool).unwrap_or(false)
                            || res_obj
                                .and_then(|r| r.get("status"))
                                .and_then(Value::as_str)
                                .is_some_and(|s| s.eq_ignore_ascii_case("ERROR"))
                            || res_err.is_some();
                        if is_err {
                            if let Some(emsg) = res_err {
                                sess.messages.push(AgyMessage {
                                    id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                                    role: "system".to_string(),
                                    text: format!("错误：{emsg}"),
                                    timestamp: ts,
                                });
                            }
                            sess.status = "failed".to_string();
                            sess.needs_attention = true;
                        } else {
                            let finished = detect_finished_workflow(
                                &store,
                                &sess.workflow_id,
                                sess.started_at,
                            );
                            if let Some((wf_status, summary)) = finished {
                                append_run_summary_if_missing(sess, &wf_status, summary.as_deref());
                                close_session_process(sess, wf_status);
                            } else {
                                let waiting_step = has_waiting_confirm_step(
                                    &store,
                                    &sess.workflow_id,
                                    sess.started_at,
                                );
                                let last_text = sess
                                    .messages
                                    .iter()
                                    .rev()
                                    .find(|m| m.role == "assistant")
                                    .map(|m| m.text.as_str())
                                    .unwrap_or("");
                                if waiting_step || looks_like_waiting_for_human(last_text) {
                                    sess.status = "waiting_input".to_string();
                                    sess.needs_attention = true;
                                } else {
                                    // Turn finished cleanly without asking for human input -> auto-close agy process!
                                    close_session_process(sess, "completed".to_string());
                                }
                            }
                        }
                    }
                    "error" => {
                        let msg = val
                            .get("error")
                            .and_then(|e| e.get("message").or(Some(e)))
                            .map(extract_text_from_value)
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| trimmed.to_string());
                        sess.messages.push(AgyMessage {
                            id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                            role: "system".to_string(),
                            text: format!("错误：{msg}"),
                            timestamp: ts,
                        });
                        sess.status = "failed".to_string();
                        sess.needs_attention = true;
                    }
                    "tool_use" | "tool_call" | "tool_start" => {
                        let inner = val.get("tool_call").or_else(|| val.get("tool_use")).unwrap_or(&val);
                        let name = inner
                            .get("name")
                            .or_else(|| inner.get("tool"))
                            .or_else(|| val.get("name"))
                            .and_then(Value::as_str)
                            .unwrap_or(ev_type);
                        let args_preview = inner
                            .get("input")
                            .or_else(|| inner.get("arguments"))
                            .or_else(|| inner.get("args"))
                            .map(|v| {
                                let s = v.to_string();
                                if s.chars().count() > 140 {
                                    format!("{}…", s.chars().take(140).collect::<String>())
                                } else {
                                    s
                                }
                            })
                            .unwrap_or_default();
                        let label = if args_preview.is_empty() || args_preview == "{}" {
                            format!("🔧 {name}")
                        } else {
                            format!("🔧 {name} {args_preview}")
                        };
                        sess.messages.push(AgyMessage {
                            id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                            role: "tool".to_string(),
                            text: label,
                            timestamp: ts,
                        });
                    }
                    "tool_result" | "tool_end" | "tool_output" => {
                        let inner = val.get("tool_result").unwrap_or(&val);
                        let name = inner
                            .get("name")
                            .or_else(|| inner.get("tool"))
                            .or_else(|| val.get("name"))
                            .and_then(Value::as_str)
                            .unwrap_or(ev_type);
                        let is_err = inner
                            .get("is_error")
                            .or_else(|| inner.get("isError"))
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let prefix = if is_err { "⚠" } else { "✓" };
                        sess.messages.push(AgyMessage {
                            id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                            role: "tool".to_string(),
                            text: format!("{prefix} {name}"),
                            timestamp: ts,
                        });
                    }
                    _ => {
                        let text = extract_text_from_value(&val);
                        if !text.is_empty() {
                            append_or_push_assistant(sess, &text, ts, false);
                        }
                    }
                }
            } else {
                append_or_push_assistant(sess, trimmed, ts, false);
            }
        }

        let mut map = sessions.lock().unwrap();
        if let Some(sess) = map.get_mut(&session_id) {
            sess.stdin = None;
            if sess.status == "running" {
                let finished = detect_finished_workflow(
                    &store,
                    &sess.workflow_id,
                    sess.started_at,
                );
                if let Some((wf_status, summary)) = finished {
                    append_run_summary_if_missing(sess, &wf_status, summary.as_deref());
                    close_session_process(sess, wf_status);
                } else {
                    let last_text = sess
                        .messages
                        .iter()
                        .rev()
                        .find(|m| m.role == "assistant")
                        .map(|m| m.text.as_str())
                        .unwrap_or("");
                    if looks_like_waiting_for_human(last_text) {
                        sess.status = "waiting_input".to_string();
                        sess.needs_attention = true;
                        sess.updated_at = now_ms();
                    } else {
                        close_session_process(sess, "completed".to_string());
                    }
                }
            }
        }
    });
}

fn spawn_stderr_reader(
    sessions: Arc<Mutex<HashMap<String, AgySessionData>>>,
    session_id: String,
    stderr: std::process::ChildStderr,
) {
    thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut map = sessions.lock().unwrap();
            let Some(sess) = map.get_mut(&session_id) else {
                break;
            };
            let ts = now_ms();
            sess.updated_at = ts;
            sess.messages.push(AgyMessage {
                id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
                role: "system".to_string(),
                text: trimmed.to_string(),
                timestamp: ts,
            });
        }
    });
}

fn append_or_push_assistant(sess: &mut AgySessionData, text: &str, ts: i64, append_delta: bool) {
    if append_delta {
        if let Some(last) = sess.messages.last_mut() {
            if last.role == "assistant" {
                last.text.push_str(text);
                last.timestamp = ts;
                return;
            }
        }
    }
    sess.messages.push(AgyMessage {
        id: format!("m-{}", &Uuid::new_v4().to_string()[..8]),
        role: "assistant".to_string(),
        text: text.to_string(),
        timestamp: ts,
    });
}
