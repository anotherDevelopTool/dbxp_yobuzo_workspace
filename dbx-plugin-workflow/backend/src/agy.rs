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
             请先调用 `get_workflow_definition` 获取最新定义并严格按以下步骤与规范执行。\n\n{}",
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

fn detect_finished_workflow_status(
    store: &WorkflowStore,
    workflow_id: &str,
    started_at: i64,
) -> Option<String> {
    let runs = store.list_runs(20).ok()?;
    for r in runs {
        if r.workflow_id == workflow_id && r.started_at >= started_at - 2000 {
            if matches!(r.status.as_str(), "completed" | "failed" | "cancelled" | "timed_out") {
                return Some(r.status);
            }
        }
    }
    None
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
    let tail: String = trimmed
        .chars()
        .rev()
        .take(240)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let lower = tail.to_lowercase();
    tail.contains('？')
        || tail.contains('?')
        || tail.contains("请确认")
        || tail.contains("请选择")
        || tail.contains("请提供")
        || tail.contains("请告诉")
        || tail.contains("是否继续")
        || tail.contains("回复")
        || lower.contains("please confirm")
        || lower.contains("please choose")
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
            if let Some(wf_status) =
                detect_finished_workflow_status(store, &sess.workflow_id, sess.started_at)
            {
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
                        // conversation_id already captured above; don't emit raw tool list as chat text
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
                            let finished = detect_finished_workflow_status(
                                &store,
                                &sess.workflow_id,
                                sess.started_at,
                            );
                            if let Some(wf_status) = finished {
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
                let finished = detect_finished_workflow_status(
                    &store,
                    &sess.workflow_id,
                    sess.started_at,
                );
                if let Some(wf_status) = finished {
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
