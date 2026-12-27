use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::thread;

use chrono::Utc;
use dbx_plugin_sdk::{PluginEmitter, PluginError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::SsmTunnelPreset;
use crate::process_util::{hidden_command, is_local_port_in_use, kill_process_tree};

const MAX_LOG_LINES: usize = 150;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelParams {
    pub id: String,
    pub label: String,
    pub profile: String,
    pub region: String,
    pub target: String,
    #[serde(default)]
    pub remote_host: String,
    pub remote_port: u16,
    pub local_port: u16,
    #[serde(default)]
    pub document_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelStatusInfo {
    pub id: String,
    pub label: String,
    pub profile: String,
    pub region: String,
    pub target: String,
    pub remote_host: String,
    pub remote_port: u16,
    pub local_port: u16,
    pub document_name: String,
    /// "stopped" | "starting" | "connected" | "error"
    pub status: String,
    pub pid: Option<u32>,
    pub started_at: Option<String>,
    pub last_error: Option<String>,
    pub logs: Vec<String>,
}

pub fn resolve_ssm_document(params: &TunnelParams) -> (&'static str, String) {
    let explicit = params
        .document_name
        .as_deref()
        .map(str::trim)
        .unwrap_or("");
    let host_trim = params.remote_host.trim();
    let use_local = explicit == "AWS-StartPortForwardingSession"
        || (explicit.is_empty()
            && (host_trim.is_empty() || host_trim == "127.0.0.1" || host_trim == "localhost"));

    if use_local {
        (
            "AWS-StartPortForwardingSession",
            format!(
                "portNumber=\"{}\",localPortNumber=\"{}\"",
                params.remote_port, params.local_port
            ),
        )
    } else {
        (
            "AWS-StartPortForwardingSessionToRemoteHost",
            format!(
                "portNumber=\"{}\",localPortNumber=\"{}\",host=\"{}\"",
                params.remote_port, params.local_port, host_trim
            ),
        )
    }
}

struct TunnelEntry {
    params: TunnelParams,
    status: String,
    pid: Option<u32>,
    started_at: Option<String>,
    last_error: Option<String>,
    logs: VecDeque<String>,
}

#[derive(Clone, Default)]
pub struct TunnelManager {
    tunnels: Arc<Mutex<HashMap<String, TunnelEntry>>>,
}

impl TunnelManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list(&self, presets: &[SsmTunnelPreset]) -> Vec<TunnelStatusInfo> {
        let guard = self.tunnels.lock().ok();
        let mut seen = HashMap::new();
        let mut result = Vec::new();

        for preset in presets {
            seen.insert(preset.id.clone(), true);
            if let Some(entry) = guard.as_ref().and_then(|map| map.get(&preset.id)) {
                let mut info = Self::to_info(entry);
                // When the tunnel is not actively running, always reflect the latest YAML preset params
                if entry.status != "starting" && entry.status != "connected" {
                    info.label = preset.label.clone();
                    info.profile = preset.profile.clone();
                    info.region = preset.region.clone();
                    info.target = preset.target.clone();
                    info.remote_host = preset.remote_host.clone();
                    info.remote_port = preset.remote_port;
                    info.local_port = preset.local_port;
                    let tmp = TunnelParams {
                        id: preset.id.clone(),
                        label: preset.label.clone(),
                        profile: preset.profile.clone(),
                        region: preset.region.clone(),
                        target: preset.target.clone(),
                        remote_host: preset.remote_host.clone(),
                        remote_port: preset.remote_port,
                        local_port: preset.local_port,
                        document_name: preset.document_name.clone(),
                    };
                    info.document_name = resolve_ssm_document(&tmp).0.to_string();
                }
                result.push(info);
            } else {
                let tmp = TunnelParams {
                    id: preset.id.clone(),
                    label: preset.label.clone(),
                    profile: preset.profile.clone(),
                    region: preset.region.clone(),
                    target: preset.target.clone(),
                    remote_host: preset.remote_host.clone(),
                    remote_port: preset.remote_port,
                    local_port: preset.local_port,
                    document_name: preset.document_name.clone(),
                };
                result.push(TunnelStatusInfo {
                    id: preset.id.clone(),
                    label: preset.label.clone(),
                    profile: preset.profile.clone(),
                    region: preset.region.clone(),
                    target: preset.target.clone(),
                    remote_host: preset.remote_host.clone(),
                    remote_port: preset.remote_port,
                    local_port: preset.local_port,
                    document_name: resolve_ssm_document(&tmp).0.to_string(),
                    status: "stopped".to_string(),
                    pid: None,
                    started_at: None,
                    last_error: None,
                    logs: Vec::new(),
                });
            }
        }

        // Also include ad-hoc tunnels started from the UI that aren't in presets yet
        if let Some(map) = guard.as_ref() {
            for (id, entry) in map.iter() {
                if !seen.contains_key(id) {
                    result.push(Self::to_info(entry));
                }
            }
        }

        result
    }

    pub fn start(
        &self,
        aws_cli: &str,
        params: TunnelParams,
        emitter: PluginEmitter,
    ) -> Result<TunnelStatusInfo, PluginError> {
        let (doc_name, param_arg) = resolve_ssm_document(&params);
        if params.id.trim().is_empty()
            || params.profile.trim().is_empty()
            || params.region.trim().is_empty()
            || params.target.trim().is_empty()
            || (doc_name == "AWS-StartPortForwardingSessionToRemoteHost"
                && params.remote_host.trim().is_empty())
        {
            return Err(PluginError::new(
                -32602,
                "Profile、Region、Target（以及远端转发时的 Remote Host）不能为空",
            ));
        }

        {
            let guard = self
                .tunnels
                .lock()
                .map_err(|_| PluginError::new(-32000, "Tunnel manager lock poisoned"))?;
            if let Some(existing) = guard.get(&params.id) {
                if existing.status == "starting" || existing.status == "connected" {
                    return Err(PluginError::new(
                        -32000,
                        format!("隧道 {} 已在运行中", params.id),
                    ));
                }
            }
        }

        if is_local_port_in_use(params.local_port) {
            return Err(PluginError::new(
                -32000,
                format!("本地端口 {} 已被占用，请更换 localPortNumber", params.local_port),
            ));
        }

        let mut cmd = hidden_command(aws_cli);
        cmd.args([
            "ssm",
            "start-session",
            "--profile",
            &params.profile,
            "--region",
            &params.region,
            "--target",
            &params.target,
            "--document-name",
            doc_name,
            "--parameters",
            &param_arg,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|err| {
            PluginError::new(-32000, format!("启动 SSM 转发失败 ({aws_cli}): {err}"))
        })?;

        let pid = child.id();
        let started_at = Utc::now().to_rfc3339();
        let tunnel_id = params.id.clone();

        let target_desc = if doc_name == "AWS-StartPortForwardingSession" {
            format!("localhost:{}", params.remote_port)
        } else {
            format!("{}:{}", params.remote_host, params.remote_port)
        };

        let initial_entry = TunnelEntry {
            params: params.clone(),
            status: "starting".to_string(),
            pid: Some(pid),
            started_at: Some(started_at.clone()),
            last_error: None,
            logs: VecDeque::from([format!(
                "[{}] 启动转发 ({}): 127.0.0.1:{} -> {} (target={}, profile={})",
                started_at,
                doc_name,
                params.local_port,
                target_desc,
                params.target,
                params.profile
            )]),
        };

        let snapshot = Self::to_info(&initial_entry);

        {
            let mut guard = self
                .tunnels
                .lock()
                .map_err(|_| PluginError::new(-32000, "Tunnel manager lock poisoned"))?;
            guard.insert(tunnel_id.clone(), initial_entry);
        }

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let tunnels_arc = Arc::clone(&self.tunnels);

        if let Some(out) = stdout {
            let t_arc = Arc::clone(&tunnels_arc);
            let tid = tunnel_id.clone();
            let em = emitter.clone();
            thread::spawn(move || {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    Self::append_log(&t_arc, &tid, &line, &em);
                }
            });
        }

        if let Some(err_stream) = stderr {
            let t_arc = Arc::clone(&tunnels_arc);
            let tid = tunnel_id.clone();
            let em = emitter.clone();
            thread::spawn(move || {
                let reader = BufReader::new(err_stream);
                for line in reader.lines().map_while(Result::ok) {
                    Self::append_log(&t_arc, &tid, &line, &em);
                }
            });
        }

        let t_arc = Arc::clone(&self.tunnels);
        let tid = tunnel_id;
        thread::spawn(move || {
            let wait_res = child.wait();
            let mut status_str = "stopped".to_string();
            let mut err_msg = None;

            match wait_res {
                Ok(exit) if exit.success() => {}
                Ok(exit) => {
                    // If user called stop(), status may already be "stopped"
                    let already_stopped = t_arc
                        .lock()
                        .ok()
                        .and_then(|m| m.get(&tid).map(|e| e.status == "stopped"))
                        .unwrap_or(false);
                    if !already_stopped {
                        status_str = "error".to_string();
                        err_msg = Some(format!("SSM 进程退出 (code: {:?})", exit.code()));
                    }
                }
                Err(err) => {
                    status_str = "error".to_string();
                    err_msg = Some(format!("等待 SSM 进程失败: {err}"));
                }
            }

            if let Ok(mut guard) = t_arc.lock() {
                if let Some(entry) = guard.get_mut(&tid) {
                    if entry.status != "stopped" {
                        entry.status = status_str.clone();
                        entry.last_error = err_msg.clone();
                    }
                    entry.pid = None;
                }
            }

            let _ = emitter.event(
                "dashboard/ssm-status",
                json!({
                    "id": tid,
                    "status": status_str,
                    "error": err_msg,
                }),
            );
        });

        Ok(snapshot)
    }

    pub fn stop(&self, id: &str) -> Result<Value, PluginError> {
        let pid = {
            let mut guard = self
                .tunnels
                .lock()
                .map_err(|_| PluginError::new(-32000, "Tunnel manager lock poisoned"))?;
            let entry = guard
                .get_mut(id)
                .ok_or_else(|| PluginError::new(-32602, format!("未找到隧道: {id}")))?;
            entry.status = "stopped".to_string();
            entry.logs.push_back("[system] 已请求停止端口转发".to_string());
            while entry.logs.len() > MAX_LOG_LINES {
                entry.logs.pop_front();
            }
            entry.pid.take()
        };

        if let Some(p) = pid {
            kill_process_tree(p);
        }

        Ok(json!({ "stopped": true, "id": id }))
    }

    pub fn delete(&self, id: &str) -> Result<Value, PluginError> {
        let pid = {
            let mut guard = self
                .tunnels
                .lock()
                .map_err(|_| PluginError::new(-32000, "Tunnel manager lock poisoned"))?;
            if let Some(mut entry) = guard.remove(id) {
                entry.pid.take()
            } else {
                None
            }
        };

        if let Some(p) = pid {
            kill_process_tree(p);
        }

        Ok(json!({ "deleted": true, "id": id }))
    }

    pub fn stop_all(&self) {
        let pids: Vec<u32> = if let Ok(mut guard) = self.tunnels.lock() {
            guard
                .values_mut()
                .filter_map(|entry| {
                    entry.status = "stopped".to_string();
                    entry.pid.take()
                })
                .collect()
        } else {
            Vec::new()
        };

        for pid in pids {
            kill_process_tree(pid);
        }
    }

    fn append_log(
        tunnels_arc: &Arc<Mutex<HashMap<String, TunnelEntry>>>,
        id: &str,
        line: &str,
        emitter: &PluginEmitter,
    ) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }

        let mut became_connected = false;
        if let Ok(mut guard) = tunnels_arc.lock() {
            if let Some(entry) = guard.get_mut(id) {
                if entry.status == "starting"
                    && (trimmed.contains("Waiting for connections")
                        || trimmed.contains("opened for sessionId"))
                {
                    entry.status = "connected".to_string();
                    became_connected = true;
                }
                entry.logs.push_back(trimmed.to_string());
                while entry.logs.len() > MAX_LOG_LINES {
                    entry.logs.pop_front();
                }
            }
        }

        if became_connected {
            let _ = emitter.event(
                "dashboard/ssm-status",
                json!({
                    "id": id,
                    "status": "connected",
                }),
            );
        }
    }

    fn to_info(entry: &TunnelEntry) -> TunnelStatusInfo {
        TunnelStatusInfo {
            id: entry.params.id.clone(),
            label: entry.params.label.clone(),
            profile: entry.params.profile.clone(),
            region: entry.params.region.clone(),
            target: entry.params.target.clone(),
            remote_host: entry.params.remote_host.clone(),
            remote_port: entry.params.remote_port,
            local_port: entry.params.local_port,
            document_name: resolve_ssm_document(&entry.params).0.to_string(),
            status: entry.status.clone(),
            pid: entry.pid,
            started_at: entry.started_at.clone(),
            last_error: entry.last_error.clone(),
            logs: entry.logs.iter().cloned().collect(),
        }
    }
}

impl Drop for TunnelManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

#[cfg(test)]
mod tests {
    use super::{resolve_ssm_document, TunnelParams};

    #[test]
    fn resolves_local_and_remote_ssm_documents() {
        let local = TunnelParams {
            id: "jvm".into(),
            label: "JVM 9010".into(),
            profile: "new-staging".into(),
            region: "ap-northeast-1".into(),
            target: "i-01ec0d93f554fe3b4".into(),
            remote_host: "".into(),
            remote_port: 9010,
            local_port: 9010,
            document_name: Some("AWS-StartPortForwardingSession".into()),
        };
        let (doc, args) = resolve_ssm_document(&local);
        assert_eq!(doc, "AWS-StartPortForwardingSession");
        assert_eq!(args, "portNumber=\"9010\",localPortNumber=\"9010\"");

        let remote = TunnelParams {
            id: "rds".into(),
            label: "RDS".into(),
            profile: "new-staging".into(),
            region: "ap-northeast-1".into(),
            target: "i-01ec0d93f554fe3b4".into(),
            remote_host: "yobuzo-staging-rds01.xxx.rds.amazonaws.com".into(),
            remote_port: 3306,
            local_port: 3305,
            document_name: None,
        };
        let (rdoc, rargs) = resolve_ssm_document(&remote);
        assert_eq!(rdoc, "AWS-StartPortForwardingSessionToRemoteHost");
        assert_eq!(
            rargs,
            "portNumber=\"3306\",localPortNumber=\"3305\",host=\"yobuzo-staging-rds01.xxx.rds.amazonaws.com\""
        );
    }
}
