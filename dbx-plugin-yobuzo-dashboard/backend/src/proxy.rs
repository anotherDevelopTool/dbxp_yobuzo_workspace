use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;
use dbx_plugin_sdk::{PluginEmitter, PluginError};
use serde::Serialize;

use crate::aws::AwsLoginManager;
use crate::ssm::{TunnelManager, TunnelParams};

const MAX_PROXY_LOGS: usize = 120;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyStatusInfo {
    pub proxy_port: u16,
    pub internal_port: u16,
    pub internal_tunnel_id: String,
    pub label: String,
    pub profile: String,
    pub region: String,
    pub target: String,
    pub remote_host: String,
    pub remote_port: u16,
    /// "listening" | "waking" | "stopped"
    pub status: String,
    pub active_connections: usize,
    pub total_connections: u64,
    pub last_error: Option<String>,
    pub logs: Vec<String>,
}

struct ProxyEntry {
    proxy_port: u16,
    internal_port: Arc<Mutex<u16>>,
    internal_tunnel_id: String,
    params: TunnelParams,
    stop_flag: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
    active_connections: Arc<AtomicUsize>,
    total_connections: Arc<AtomicU64>,
    last_error: Arc<Mutex<Option<String>>>,
    logs: Arc<Mutex<VecDeque<String>>>,
}

#[derive(Clone, Default)]
pub struct ProxyManager {
    proxies: Arc<Mutex<HashMap<u16, ProxyEntry>>>,
}

fn pick_free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("分配内部空闲端口失败: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("读取内部端口失败: {e}"))?
        .port();
    drop(listener);
    Ok(port)
}

fn push_log(logs: &Arc<Mutex<VecDeque<String>>>, msg: impl Into<String>) {
    let ts = Local::now().format("%H:%M:%S%.3f");
    let line = format!("[{ts}] {}", msg.into());
    if let Ok(mut guard) = logs.lock() {
        if guard.len() >= MAX_PROXY_LOGS {
            guard.pop_front();
        }
        guard.push_back(line);
    }
}

fn set_status(status: &Arc<Mutex<String>>, next: &str) {
    if let Ok(mut guard) = status.lock() {
        *guard = next.to_string();
    }
}

fn set_error(last_error: &Arc<Mutex<Option<String>>>, err: Option<String>) {
    if let Ok(mut guard) = last_error.lock() {
        *guard = err;
    }
}

fn try_connect_internal(port: u16) -> Option<TcpStream> {
    if port == 0 {
        return None;
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(250)).ok()
}

fn ensure_internal_upstream(
    params: &TunnelParams,
    internal_tunnel_id: &str,
    internal_port: &Arc<Mutex<u16>>,
    stop_flag: &Arc<AtomicBool>,
    wake_lock: &Arc<Mutex<()>>,
    status: &Arc<Mutex<String>>,
    last_error: &Arc<Mutex<Option<String>>>,
    logs: &Arc<Mutex<VecDeque<String>>>,
    aws_cli: &str,
    aws_mgr: &AwsLoginManager,
    tunnel_mgr: &TunnelManager,
    emitter: &PluginEmitter,
) -> Result<TcpStream, String> {
    let current_port = *internal_port.lock().map_err(|_| "Port lock poisoned".to_string())?;
    if let Some(stream) = try_connect_internal(current_port) {
        return Ok(stream);
    }

    let _guard = wake_lock
        .lock()
        .map_err(|_| "Wake lock poisoned".to_string())?;

    // Double-check after acquiring wake lock in case another connection already woke SSM.
    let recheck_port = *internal_port.lock().map_err(|_| "Port lock poisoned".to_string())?;
    if let Some(stream) = try_connect_internal(recheck_port) {
        return Ok(stream);
    }

    set_status(status, "waking");
    set_error(last_error, None);
    push_log(
        logs,
        format!(
            "收到 MySQL 连接请求，检测到内部 SSM 隧道未就绪，开始按需唤醒 (profile={})…",
            params.profile
        ),
    );

    // 1. Check SSO status and auto-trigger browser login if expired/unknown.
    let profiles = aws_mgr.list_profiles(&[]);
    let sso_valid = profiles
        .iter()
        .find(|p| p.name == params.profile)
        .map(|p| p.status == "valid")
        .unwrap_or(false);

    if !sso_valid {
        push_log(
            logs,
            format!("AWS SSO ({}) 未登录或已过期，自动拉起浏览器登录…", params.profile),
        );
        let already_logging = profiles
            .iter()
            .find(|p| p.name == params.profile)
            .map(|p| p.logging_in)
            .unwrap_or(false);
        if !already_logging {
            if let Err(err) = aws_mgr.start_login(aws_cli, &params.profile, emitter.clone()) {
                let msg = format!("拉起 AWS SSO 登录失败: {}", err.message);
                push_log(logs, &msg);
                set_error(last_error, Some(msg.clone()));
                set_status(status, "listening");
                return Err(msg);
            }
        }

        let sso_deadline = Instant::now() + Duration::from_secs(60);
        let mut logged_in = false;
        while Instant::now() < sso_deadline && !stop_flag.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(500));
            let now_profiles = aws_mgr.list_profiles(&[]);
            if let Some(p) = now_profiles.iter().find(|p| p.name == params.profile) {
                if p.status == "valid" {
                    logged_in = true;
                    break;
                }
                if !p.logging_in {
                    if let Some(ref err) = p.last_error {
                        let msg = format!("AWS SSO 登录失败: {err}");
                        push_log(logs, &msg);
                        set_error(last_error, Some(msg.clone()));
                        set_status(status, "listening");
                        return Err(msg);
                    }
                }
            }
        }
        if !logged_in {
            let msg = "等待 AWS SSO 登录超时（60s），请在浏览器完成授权后重试连接 MySQL".to_string();
            push_log(logs, &msg);
            set_error(last_error, Some(msg.clone()));
            set_status(status, "listening");
            return Err(msg);
        }
        push_log(logs, format!("AWS SSO ({}) 登录成功，继续拉起 SSM 隧道…", params.profile));
    }

    // 2. Stop stale internal tunnel if any, pick a fresh free local port, and start SSM.
    let _ = tunnel_mgr.stop(internal_tunnel_id);
    let next_port = pick_free_port()?;
    {
        let mut p_guard = internal_port
            .lock()
            .map_err(|_| "Port lock poisoned".to_string())?;
        *p_guard = next_port;
    }

    let internal_params = TunnelParams {
        id: internal_tunnel_id.to_string(),
        label: format!("{} (Proxy -> :{})", params.label, next_port),
        profile: params.profile.clone(),
        region: params.region.clone(),
        target: params.target.clone(),
        remote_host: params.remote_host.clone(),
        remote_port: params.remote_port,
        local_port: next_port,
        document_name: params.document_name.clone(),
    };

    push_log(
        logs,
        format!(
            "启动内部 SSM 转发: 127.0.0.1:{} -> {}:{}",
            next_port, params.remote_host, params.remote_port
        ),
    );

    tunnel_mgr
        .start(aws_cli, internal_params, emitter.clone())
        .map_err(|e| {
            let msg = format!("启动内部 SSM 隧道失败: {}", e.message);
            push_log(logs, &msg);
            set_error(last_error, Some(msg.clone()));
            set_status(status, "listening");
            msg
        })?;

    // 3. Wait until internal SSM port accepts TCP connections.
    let ssm_deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < ssm_deadline && !stop_flag.load(Ordering::Relaxed) {
        if let Some(stream) = try_connect_internal(next_port) {
            push_log(
                logs,
                format!("SSM 隧道就绪 (127.0.0.1:{next_port})，开始透传 MySQL 连接"),
            );
            set_status(status, "listening");
            return Ok(stream);
        }
        let tunnels = tunnel_mgr.list(&[]);
        if let Some(t) = tunnels.iter().find(|t| t.id == internal_tunnel_id) {
            if t.status == "error" || t.status == "stopped" {
                let err_detail = t
                    .last_error
                    .clone()
                    .unwrap_or_else(|| "SSM 进程提前退出".to_string());
                let msg = format!("SSM 隧道启动失败: {err_detail}");
                push_log(logs, &msg);
                set_error(last_error, Some(msg.clone()));
                set_status(status, "listening");
                return Err(msg);
            }
        }
        thread::sleep(Duration::from_millis(150));
    }

    let msg = "等待 SSM 隧道端口就绪超时（15s）".to_string();
    push_log(logs, &msg);
    set_error(last_error, Some(msg.clone()));
    set_status(status, "listening");
    Err(msg)
}

fn pipe_streams(client: TcpStream, upstream: TcpStream) {
    let _ = client.set_nodelay(true);
    let _ = upstream.set_nodelay(true);

    let (Ok(mut c_read), Ok(mut u_write)) = (client.try_clone(), upstream.try_clone()) else {
        let _ = client.shutdown(Shutdown::Both);
        let _ = upstream.shutdown(Shutdown::Both);
        return;
    };

    let c2u = thread::spawn(move || {
        let _ = io::copy(&mut c_read, &mut u_write);
        let _ = u_write.shutdown(Shutdown::Write);
    });

    let mut u_read = upstream;
    let mut c_write = client;
    let _ = io::copy(&mut u_read, &mut c_write);
    let _ = c_write.shutdown(Shutdown::Both);
    let _ = u_read.shutdown(Shutdown::Both);
    let _ = c2u.join();
}

impl ProxyManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list(&self) -> Vec<ProxyStatusInfo> {
        let guard = match self.proxies.lock() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };
        let mut items: Vec<ProxyStatusInfo> = guard
            .values()
            .map(|entry| ProxyStatusInfo {
                proxy_port: entry.proxy_port,
                internal_port: entry.internal_port.lock().map(|g| *g).unwrap_or(0),
                internal_tunnel_id: entry.internal_tunnel_id.clone(),
                label: entry.params.label.clone(),
                profile: entry.params.profile.clone(),
                region: entry.params.region.clone(),
                target: entry.params.target.clone(),
                remote_host: entry.params.remote_host.clone(),
                remote_port: entry.params.remote_port,
                status: entry
                    .status
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_else(|_| "listening".to_string()),
                active_connections: entry.active_connections.load(Ordering::Relaxed),
                total_connections: entry.total_connections.load(Ordering::Relaxed),
                last_error: entry.last_error.lock().ok().and_then(|g| g.clone()),
                logs: entry
                    .logs
                    .lock()
                    .map(|g| g.iter().cloned().collect())
                    .unwrap_or_default(),
            })
            .collect();
        items.sort_by_key(|p| p.proxy_port);
        items
    }

    pub fn start(
        &self,
        proxy_port: u16,
        params: TunnelParams,
        aws_cli: String,
        aws_mgr: AwsLoginManager,
        tunnel_mgr: TunnelManager,
        emitter: PluginEmitter,
    ) -> Result<ProxyStatusInfo, PluginError> {
        if proxy_port == 0 {
            return Err(PluginError::new(-32602, "代理端口不能为 0"));
        }
        let (doc_name, _) = crate::ssm::resolve_ssm_document(&params);
        if params.profile.trim().is_empty()
            || params.region.trim().is_empty()
            || params.target.trim().is_empty()
            || (doc_name == "AWS-StartPortForwardingSessionToRemoteHost"
                && params.remote_host.trim().is_empty())
        {
            return Err(PluginError::new(
                -32602,
                "目标隧道的 Profile、Region、Target（以及远端转发时的 Remote Host）不能为空",
            ));
        }

        {
            let guard = self
                .proxies
                .lock()
                .map_err(|_| PluginError::new(-32000, "Proxy lock poisoned"))?;
            if guard.contains_key(&proxy_port) {
                return Err(PluginError::new(
                    -32000,
                    format!("代理端口 {proxy_port} 已在监听中"),
                ));
            }
        }

        let listener = TcpListener::bind(("127.0.0.1", proxy_port)).map_err(|err| {
            PluginError::new(
                -32000,
                format!("无法监听代理端口 127.0.0.1:{proxy_port}: {err}"),
            )
        })?;
        listener
            .set_nonblocking(true)
            .map_err(|err| PluginError::new(-32000, format!("设置非阻塞监听失败: {err}")))?;

        let internal_tunnel_id = format!("__proxy_{proxy_port}");
        let internal_port = Arc::new(Mutex::new(0u16));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let wake_lock = Arc::new(Mutex::new(()));
        let status = Arc::new(Mutex::new("listening".to_string()));
        let active_connections = Arc::new(AtomicUsize::new(0));
        let total_connections = Arc::new(AtomicU64::new(0));
        let last_error = Arc::new(Mutex::new(None));
        let logs = Arc::new(Mutex::new(VecDeque::new()));

        push_log(
            &logs,
            format!(
                "按需代理已启动: 监听 127.0.0.1:{proxy_port} -> {} ({}:{}), 等待 MySQL 连接…",
                params.label, params.remote_host, params.remote_port
            ),
        );

        let entry = ProxyEntry {
            proxy_port,
            internal_port: Arc::clone(&internal_port),
            internal_tunnel_id: internal_tunnel_id.clone(),
            params: params.clone(),
            stop_flag: Arc::clone(&stop_flag),
            status: Arc::clone(&status),
            active_connections: Arc::clone(&active_connections),
            total_connections: Arc::clone(&total_connections),
            last_error: Arc::clone(&last_error),
            logs: Arc::clone(&logs),
        };

        {
            let mut guard = self
                .proxies
                .lock()
                .map_err(|_| PluginError::new(-32000, "Proxy lock poisoned"))?;
            guard.insert(proxy_port, entry);
        }

        thread::spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((client, _addr)) => {
                        let _ = client.set_nonblocking(false);
                        total_connections.fetch_add(1, Ordering::Relaxed);

                        let p_clone = params.clone();
                        let tid = internal_tunnel_id.clone();
                        let i_port = Arc::clone(&internal_port);
                        let s_flag = Arc::clone(&stop_flag);
                        let w_lock = Arc::clone(&wake_lock);
                        let st = Arc::clone(&status);
                        let active = Arc::clone(&active_connections);
                        let l_err = Arc::clone(&last_error);
                        let l_logs = Arc::clone(&logs);
                        let cli = aws_cli.clone();
                        let a_mgr = aws_mgr.clone();
                        let t_mgr = tunnel_mgr.clone();
                        let em = emitter.clone();

                        thread::spawn(move || {
                            active.fetch_add(1, Ordering::Relaxed);
                            match ensure_internal_upstream(
                                &p_clone, &tid, &i_port, &s_flag, &w_lock, &st, &l_err, &l_logs,
                                &cli, &a_mgr, &t_mgr, &em,
                            ) {
                                Ok(upstream) => {
                                    pipe_streams(client, upstream);
                                }
                                Err(_) => {
                                    let _ = client.shutdown(Shutdown::Both);
                                }
                            }
                            active.fetch_sub(1, Ordering::Relaxed);
                        });
                    }
                    Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(120));
                    }
                    Err(e) => {
                        push_log(&logs, format!("代理监听异常退出: {e}"));
                        break;
                    }
                }
            }
        });

        self.list()
            .into_iter()
            .find(|p| p.proxy_port == proxy_port)
            .ok_or_else(|| PluginError::new(-32000, "Proxy entry disappeared"))
    }

    pub fn stop(&self, proxy_port: u16, tunnel_mgr: &TunnelManager) -> Result<(), PluginError> {
        let entry = {
            let mut guard = self
                .proxies
                .lock()
                .map_err(|_| PluginError::new(-32000, "Proxy lock poisoned"))?;
            guard.remove(&proxy_port)
        };

        let Some(entry) = entry else {
            return Err(PluginError::new(
                -32000,
                format!("代理端口 {proxy_port} 未运行"),
            ));
        };

        entry.stop_flag.store(true, Ordering::Relaxed);
        let _ = tunnel_mgr.stop(&entry.internal_tunnel_id);
        Ok(())
    }
}
