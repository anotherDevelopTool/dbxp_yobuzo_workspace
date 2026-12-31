use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dbx_plugin_sdk::PluginError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config;
use crate::process_util::{hidden_command, kill_process_tree};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LocustEnvInfo {
    pub python_found: bool,
    pub python_cmd: String,
    pub python_version: String,
    pub locust_found: bool,
    pub locust_cmd: String,
    pub locust_version: String,
    pub mode: String, // "venv" | "system" | "none"
    pub venv_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EndpointStat {
    pub method: String,
    pub name: String,
    pub requests: u64,
    pub failures: u64,
    pub median_ms: f64,
    pub avg_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub rps: f64,
    pub fail_rps: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePoint {
    pub ts: String,
    pub users: u64,
    pub rps: f64,
    pub fail_rps: f64,
    pub avg_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LocustRunReport {
    pub id: String,
    pub scenario_id: String,
    pub scenario_name: String,
    pub host: String,
    pub users: u32,
    pub spawn_rate: u32,
    pub run_time: String,
    pub started_at: u64,
    pub ended_at: u64,
    pub status: String,
    pub total_requests: u64,
    pub total_failures: u64,
    pub rps: f64,
    pub avg_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub endpoint_stats: Vec<EndpointStat>,
    pub timeline: Vec<TimelinePoint>,
}

#[derive(Default)]
struct InstallState {
    installing: bool,
    install_ok: Option<bool>,
    logs: Vec<String>,
    error: Option<String>,
}

#[derive(Default)]
struct RunState {
    running: bool,
    run_id: String,
    scenario_id: String,
    scenario_name: String,
    host: String,
    users: u32,
    spawn_rate: u32,
    run_time: String,
    started_at: u64,
    ended_at: u64,
    status: String, // "idle" | "running" | "completed" | "stopped" | "failed"
    exit_code: Option<i32>,
    error: Option<String>,
    pid: Option<u32>,
    csv_prefix: String,
    script_path: String,
    logs: Vec<String>,
    endpoint_stats: Vec<EndpointStat>,
    summary: Option<EndpointStat>,
    timeline: Vec<TimelinePoint>,
    stop_requested: bool,
}

static INSTALL_STATE: OnceLock<Mutex<InstallState>> = OnceLock::new();
static RUN_STATE: OnceLock<Mutex<RunState>> = OnceLock::new();

fn install_state() -> &'static Mutex<InstallState> {
    INSTALL_STATE.get_or_init(|| Mutex::new(InstallState::default()))
}

fn run_state() -> &'static Mutex<RunState> {
    RUN_STATE.get_or_init(|| Mutex::new(RunState::default()))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn locust_dir() -> PathBuf {
    config::data_dir().join("locust")
}

fn venv_dir() -> PathBuf {
    locust_dir().join("venv")
}

fn venv_python_path() -> PathBuf {
    #[cfg(windows)]
    {
        venv_dir().join("Scripts").join("python.exe")
    }
    #[cfg(not(windows))]
    {
        venv_dir().join("bin").join("python")
    }
}

fn scenarios_file() -> PathBuf {
    locust_dir().join("scenarios.json")
}

fn reports_file() -> PathBuf {
    locust_dir().join("reports.json")
}

fn run_cmd_capture(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = hidden_command(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let out = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Some(if out.is_empty() { err } else { out })
}

fn detect_system_python() -> Option<(String, String)> {
    #[cfg(windows)]
    let candidates: &[(&str, &[&str])] = &[
        ("python", &["--version"]),
        ("py", &["-3", "--version"]),
        ("python3", &["--version"]),
    ];
    #[cfg(not(windows))]
    let candidates: &[(&str, &[&str])] = &[
        ("python3", &["--version"]),
        ("python", &["--version"]),
    ];

    for (prog, args) in candidates {
        if let Some(ver) = run_cmd_capture(prog, args) {
            let cmd_label = if *prog == "py" { "py -3" } else { *prog };
            return Some((cmd_label.to_string(), ver));
        }
    }
    None
}

pub fn detect_env() -> LocustEnvInfo {
    let vp = venv_python_path();
    let mut info = LocustEnvInfo {
        venv_path: venv_dir().to_string_lossy().to_string(),
        mode: "none".to_string(),
        ..Default::default()
    };

    if let Some((py_cmd, py_ver)) = detect_system_python() {
        info.python_found = true;
        info.python_cmd = py_cmd;
        info.python_version = py_ver;
    }

    // 1. Check plugin venv first
    if vp.is_file() {
        let vp_str = vp.to_string_lossy().to_string();
        if let Some(ver) = run_cmd_capture(&vp_str, &["-m", "locust", "--version"]) {
            info.locust_found = true;
            info.locust_cmd = vp_str;
            info.locust_version = ver;
            info.mode = "venv".to_string();
            return info;
        }
    }

    // 2. Check system python `-m locust`
    if info.python_found {
        let check_ver = if info.python_cmd == "py -3" {
            run_cmd_capture("py", &["-3", "-m", "locust", "--version"])
        } else {
            run_cmd_capture(&info.python_cmd, &["-m", "locust", "--version"])
        };
        if let Some(ver) = check_ver {
            info.locust_found = true;
            info.locust_cmd = info.python_cmd.clone();
            info.locust_version = ver;
            info.mode = "system".to_string();
            return info;
        }
    }

    // 3. Fallback `locust` directly on PATH
    if let Some(ver) = run_cmd_capture("locust", &["--version"]) {
        info.locust_found = true;
        info.locust_cmd = "locust".to_string();
        info.locust_version = ver;
        info.mode = "system".to_string();
    }

    info
}

pub fn check_env() -> Result<Value, PluginError> {
    let env = detect_env();
    let st = install_state()
        .lock()
        .map_err(|_| PluginError::new(-32000, "Lock poisoned"))?;
    Ok(json!({
        "env": env,
        "installing": st.installing,
    }))
}

fn push_install_log(line: &str) {
    if let Ok(mut st) = install_state().lock() {
        if st.logs.len() >= 300 {
            st.logs.remove(0);
        }
        st.logs.push(line.to_string());
    }
}

fn stream_cmd_to_install_log(mut cmd: CommandSpec) -> Result<(), String> {
    let mut c = if cmd.program == "py -3" {
        let mut inner = hidden_command("py");
        inner.arg("-3");
        inner
    } else {
        hidden_command(&cmd.program)
    };
    c.args(&cmd.args)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PIP_DISABLE_PIP_VERSION_CHECK", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = c
        .spawn()
        .map_err(|e| format!("启动命令 {} 失败: {e}", cmd.program))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let h_out = stdout.map(|s| {
        thread::spawn(move || {
            let reader = BufReader::new(s);
            for line in reader.lines().map_while(Result::ok) {
                push_install_log(&line);
            }
        })
    });
    let h_err = stderr.map(|s| {
        thread::spawn(move || {
            let reader = BufReader::new(s);
            for line in reader.lines().map_while(Result::ok) {
                push_install_log(&line);
            }
        })
    });

    let status = child
        .wait()
        .map_err(|e| format!("等待命令退出失败: {e}"))?;
    if let Some(h) = h_out {
        let _ = h.join();
    }
    if let Some(h) = h_err {
        let _ = h.join();
    }
    if !status.success() {
        return Err(format!("命令退出码: {:?}", status.code()));
    }
    Ok(())
}

struct CommandSpec {
    program: String,
    args: Vec<String>,
}

pub fn start_install(params: &Value) -> Result<Value, PluginError> {
    let use_system = params
        .get("useSystem")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let mirror_url = params
        .get("mirrorUrl")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let env = detect_env();
    if !env.python_found {
        return Err(PluginError::new(
            -32000,
            "未检测到系统 Python (3.9+)，请先安装 Python 后重试",
        ));
    }

    {
        let mut st = install_state()
            .lock()
            .map_err(|_| PluginError::new(-32000, "Lock poisoned"))?;
        if st.installing {
            return Ok(json!({ "started": false, "installing": true }));
        }
        st.installing = true;
        st.install_ok = None;
        st.error = None;
        st.logs.clear();
        st.logs.push(format!(
            "检测到 Python: {} ({})",
            env.python_version, env.python_cmd
        ));
    }

    let py_cmd = env.python_cmd.clone();
    thread::spawn(move || {
        let res: Result<(), String> = (|| {
            let target_python = if use_system {
                push_install_log("模式: 安装到系统 Python 环境");
                py_cmd.clone()
            } else {
                let vd = venv_dir();
                let vp = venv_python_path();
                if !vp.is_file() {
                    fs::create_dir_all(locust_dir())
                        .map_err(|e| format!("创建目录失败: {e}"))?;
                    push_install_log(&format!("正在创建独立虚拟环境: {}", vd.display()));
                    stream_cmd_to_install_log(CommandSpec {
                        program: py_cmd.clone(),
                        args: vec![
                            "-m".to_string(),
                            "venv".to_string(),
                            vd.to_string_lossy().to_string(),
                        ],
                    })?;
                } else {
                    push_install_log(&format!("复用已有虚拟环境: {}", vd.display()));
                }
                vp.to_string_lossy().to_string()
            };

            let mut pip_args = vec![
                "-m".to_string(),
                "pip".to_string(),
                "install".to_string(),
                "--upgrade".to_string(),
                "locust".to_string(),
            ];
            if !mirror_url.is_empty() {
                push_install_log(&format!("使用镜像源: {mirror_url}"));
                pip_args.push("-i".to_string());
                pip_args.push(mirror_url);
            }
            push_install_log("正在执行 pip install --upgrade locust ...");
            stream_cmd_to_install_log(CommandSpec {
                program: target_python,
                args: pip_args,
            })?;
            push_install_log("Locust 安装完成!");
            Ok(())
        })();

        if let Ok(mut st) = install_state().lock() {
            st.installing = false;
            match res {
                Ok(()) => {
                    st.install_ok = Some(true);
                }
                Err(e) => {
                    st.install_ok = Some(false);
                    st.error = Some(e.clone());
                    st.logs.push(format!("安装失败: {e}"));
                }
            }
        }
    });

    Ok(json!({ "started": true, "installing": true }))
}

pub fn get_install_status() -> Result<Value, PluginError> {
    let (installing, install_ok, logs, error) = {
        let st = install_state()
            .lock()
            .map_err(|_| PluginError::new(-32000, "Lock poisoned"))?;
        (
            st.installing,
            st.install_ok,
            st.logs.clone(),
            st.error.clone(),
        )
    };
    let env = if !installing {
        Some(detect_env())
    } else {
        None
    };
    Ok(json!({
        "installing": installing,
        "installOk": install_ok,
        "logs": logs,
        "error": error,
        "env": env,
    }))
}

fn read_json_array(path: &Path) -> Vec<Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok())
        .unwrap_or_default()
}

fn write_json_array(path: &Path, list: &[Value]) -> Result<(), PluginError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| PluginError::new(-32000, format!("创建目录失败: {e}")))?;
    }
    let text = serde_json::to_string_pretty(list)
        .map_err(|e| PluginError::new(-32000, format!("序列化失败: {e}")))?;
    fs::write(path, text)
        .map_err(|e| PluginError::new(-32000, format!("写入文件失败: {e}")))
}

pub fn list_scenarios() -> Result<Value, PluginError> {
    let list = read_json_array(&scenarios_file());
    Ok(json!({ "scenarios": list }))
}

pub fn save_scenario(params: &Value) -> Result<Value, PluginError> {
    let scenario = params
        .get("scenario")
        .cloned()
        .ok_or_else(|| PluginError::new(-32602, "Missing scenario"))?;
    let id = scenario
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if id.is_empty() {
        return Err(PluginError::new(-32602, "Scenario missing id"));
    }

    let path = scenarios_file();
    let mut list = read_json_array(&path);
    if let Some(pos) = list
        .iter()
        .position(|item| item.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
    {
        list[pos] = scenario;
    } else {
        list.insert(0, scenario);
    }
    write_json_array(&path, &list)?;
    Ok(json!({ "scenarios": list }))
}

pub fn delete_scenario(params: &Value) -> Result<Value, PluginError> {
    let id = params
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| PluginError::new(-32602, "Missing id"))?;
    let path = scenarios_file();
    let mut list = read_json_array(&path);
    list.retain(|item| item.get("id").and_then(|v| v.as_str()) != Some(id));
    write_json_array(&path, &list)?;
    Ok(json!({ "scenarios": list }))
}

pub fn list_reports() -> Result<Value, PluginError> {
    let list = read_json_array(&reports_file());
    Ok(json!({ "reports": list }))
}

pub fn delete_report(params: &Value) -> Result<Value, PluginError> {
    let id = params
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| PluginError::new(-32602, "Missing id"))?;
    let path = reports_file();
    let mut list = read_json_array(&path);
    list.retain(|item| item.get("id").and_then(|v| v.as_str()) != Some(id));
    write_json_array(&path, &list)?;
    Ok(json!({ "reports": list }))
}

fn save_report(report: &LocustRunReport) {
    let path = reports_file();
    let mut list = read_json_array(&path);
    if let Ok(val) = serde_json::to_value(report) {
        list.insert(0, val);
        list.truncate(40);
        let _ = write_json_array(&path, &list);
    }
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut cols = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == ',' && !in_quotes {
            cols.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    cols.push(cur.trim().to_string());
    cols
}

fn parse_f64(s: Option<&String>) -> f64 {
    s.and_then(|v| v.parse::<f64>().ok())
        .filter(|n| n.is_finite())
        .unwrap_or(0.0)
}

fn parse_u64(s: Option<&String>) -> u64 {
    s.and_then(|v| v.parse::<u64>().ok()).unwrap_or(0)
}

fn read_stats_csv(csv_prefix: &str) -> (Vec<EndpointStat>, Option<EndpointStat>) {
    let path = format!("{csv_prefix}_stats.csv");
    let Ok(text) = fs::read_to_string(&path) else {
        return (Vec::new(), None);
    };
    let mut lines = text.lines();
    let Some(header_line) = lines.next() else {
        return (Vec::new(), None);
    };
    let headers = split_csv_line(header_line);
    let idx = |name: &str| headers.iter().position(|h| h == name);

    let i_type = idx("Type");
    let i_name = idx("Name");
    let i_req = idx("Request Count");
    let i_fail = idx("Failure Count");
    let i_med = idx("Median Response Time");
    let i_avg = idx("Average Response Time");
    let i_min = idx("Min Response Time");
    let i_max = idx("Max Response Time");
    let i_rps = idx("Requests/s");
    let i_frps = idx("Failures/s");
    let i_p50 = idx("50%");
    let i_p95 = idx("95%");
    let i_p99 = idx("99%");

    let mut endpoints = Vec::new();
    let mut summary = None;

    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let cols = split_csv_line(line);
        let get = |opt: Option<usize>| opt.and_then(|i| cols.get(i));
        let method = get(i_type).cloned().unwrap_or_default();
        let name = get(i_name).cloned().unwrap_or_default();
        let stat = EndpointStat {
            method: method.clone(),
            name: name.clone(),
            requests: parse_u64(get(i_req)),
            failures: parse_u64(get(i_fail)),
            median_ms: parse_f64(get(i_med)),
            avg_ms: parse_f64(get(i_avg)),
            min_ms: parse_f64(get(i_min)),
            max_ms: parse_f64(get(i_max)),
            rps: parse_f64(get(i_rps)),
            fail_rps: parse_f64(get(i_frps)),
            p50_ms: parse_f64(get(i_p50)),
            p95_ms: parse_f64(get(i_p95)),
            p99_ms: parse_f64(get(i_p99)),
        };
        if name == "Aggregated" {
            summary = Some(stat);
        } else {
            endpoints.push(stat);
        }
    }

    (endpoints, summary)
}

fn read_history_csv(csv_prefix: &str) -> Vec<TimelinePoint> {
    let path = format!("{csv_prefix}_stats_history.csv");
    let Ok(text) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut lines = text.lines();
    let Some(header_line) = lines.next() else {
        return Vec::new();
    };
    let headers = split_csv_line(header_line);
    let idx = |name: &str| headers.iter().position(|h| h == name);

    let i_ts = idx("Timestamp");
    let i_users = idx("User Count");
    let i_name = idx("Name");
    let i_rps = idx("Requests/s");
    let i_frps = idx("Failures/s");
    let i_avg = idx("Total Average Response Time");
    let i_p50 = idx("50%");
    let i_p95 = idx("95%");

    let mut points = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let cols = split_csv_line(line);
        let get = |opt: Option<usize>| opt.and_then(|i| cols.get(i));
        if let Some(name_idx) = i_name {
            if cols.get(name_idx).map(|s| s.as_str()) != Some("Aggregated") {
                continue;
            }
        }
        points.push(TimelinePoint {
            ts: get(i_ts).cloned().unwrap_or_default(),
            users: parse_u64(get(i_users)),
            rps: parse_f64(get(i_rps)),
            fail_rps: parse_f64(get(i_frps)),
            avg_ms: parse_f64(get(i_avg)),
            p50_ms: parse_f64(get(i_p50)),
            p95_ms: parse_f64(get(i_p95)),
        });
    }

    if points.len() > 240 {
        let step = points.len() / 240 + 1;
        points = points.into_iter().step_by(step).collect();
    }
    points
}

fn push_run_log(line: &str) {
    if let Ok(mut st) = run_state().lock() {
        if st.logs.len() >= 300 {
            st.logs.remove(0);
        }
        st.logs.push(line.to_string());
    }
}

pub fn start_run(params: &Value) -> Result<Value, PluginError> {
    let env = detect_env();
    if !env.locust_found {
        return Err(PluginError::new(
            -32000,
            "未检测到 Locust，请先点击「一键安装 Locust」",
        ));
    }

    let script = params
        .get("script")
        .and_then(|v| v.as_str())
        .ok_or_else(|| PluginError::new(-32602, "Missing script"))?;
    let host = params
        .get("host")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .trim_end_matches('/')
        .to_string();
    if host.is_empty() {
        return Err(PluginError::new(-32602, "请填写目标 Host URL"));
    }

    let users = params
        .get("users")
        .and_then(|v| v.as_u64())
        .unwrap_or(5)
        .clamp(1, 5000) as u32;
    let spawn_rate = params
        .get("spawnRate")
        .and_then(|v| v.as_u64())
        .unwrap_or(1)
        .clamp(1, 1000) as u32;
    let run_time = params
        .get("runTime")
        .and_then(|v| v.as_str())
        .unwrap_or("30s")
        .trim()
        .to_string();
    let scenario_id = params
        .get("scenarioId")
        .and_then(|v| v.as_str())
        .unwrap_or("default")
        .to_string();
    let scenario_name = params
        .get("scenarioName")
        .and_then(|v| v.as_str())
        .unwrap_or("默认压测场景")
        .to_string();

    {
        let st = run_state()
            .lock()
            .map_err(|_| PluginError::new(-32000, "Lock poisoned"))?;
        if st.running {
            return Err(PluginError::new(-32000, "已有压测任务正在运行，请先停止"));
        }
    }

    let run_id = format!("run-{}", now_ms());
    let run_dir = locust_dir().join("runs").join(&run_id);
    fs::create_dir_all(&run_dir)
        .map_err(|e| PluginError::new(-32000, format!("创建运行目录失败: {e}")))?;

    let script_path = run_dir.join("locustfile.py");
    fs::write(&script_path, script.as_bytes())
        .map_err(|e| PluginError::new(-32000, format!("写入 locustfile.py 失败: {e}")))?;

    let csv_prefix = run_dir.join("stats").to_string_lossy().to_string();
    let script_path_str = script_path.to_string_lossy().to_string();

    let mut cmd = if env.locust_cmd == "locust" {
        hidden_command("locust")
    } else if env.locust_cmd == "py -3" {
        let mut c = hidden_command("py");
        c.arg("-3").args(["-m", "locust"]);
        c
    } else {
        let mut c = hidden_command(&env.locust_cmd);
        c.args(["-m", "locust"]);
        c
    };

    cmd.args([
        "-f",
        &script_path_str,
        "--headless",
        "--host",
        &host,
        "-u",
        &users.to_string(),
        "-r",
        &spawn_rate.to_string(),
        "-t",
        &run_time,
        "--csv",
        &csv_prefix,
        "--csv-full-history",
        "--only-summary",
    ])
    .env("PYTHONUNBUFFERED", "1")
    .env("PYTHONIOENCODING", "utf-8")
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let mut child: Child = cmd
        .spawn()
        .map_err(|e| PluginError::new(-32000, format!("启动 Locust 失败: {e}")))?;
    let pid = child.id();
    let started_at = now_ms();

    {
        let mut st = run_state()
            .lock()
            .map_err(|_| PluginError::new(-32000, "Lock poisoned"))?;
        *st = RunState {
            running: true,
            run_id: run_id.clone(),
            scenario_id,
            scenario_name,
            host: host.clone(),
            users,
            spawn_rate,
            run_time: run_time.clone(),
            started_at,
            ended_at: 0,
            status: "running".to_string(),
            exit_code: None,
            error: None,
            pid: Some(pid),
            csv_prefix: csv_prefix.clone(),
            script_path: script_path_str.clone(),
            logs: vec![format!(
                "启动 Locust ({}): host={host}, -u {users}, -r {spawn_rate}, -t {run_time}",
                env.locust_version
            )],
            endpoint_stats: Vec::new(),
            summary: None,
            timeline: Vec::new(),
            stop_requested: false,
        };
    }

    if let Some(stdout) = child.stdout.take() {
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                push_run_log(&line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                push_run_log(&line);
            }
        });
    }

    thread::spawn(move || {
        loop {
            let (endpoints, summary) = read_stats_csv(&csv_prefix);
            let timeline = read_history_csv(&csv_prefix);
            if let Ok(mut st) = run_state().lock() {
                if !endpoints.is_empty() || summary.is_some() {
                    st.endpoint_stats = endpoints;
                    st.summary = summary;
                }
                if !timeline.is_empty() {
                    st.timeline = timeline;
                }
            }

            match child.try_wait() {
                Ok(Some(exit)) => {
                    let (endpoints, summary) = read_stats_csv(&csv_prefix);
                    let timeline = read_history_csv(&csv_prefix);
                    let ended = now_ms();
                    let report_opt = if let Ok(mut st) = run_state().lock() {
                        st.running = false;
                        st.pid = None;
                        st.ended_at = ended;
                        st.exit_code = exit.code();
                        if !endpoints.is_empty() || summary.is_some() {
                            st.endpoint_stats = endpoints;
                            st.summary = summary;
                        }
                        if !timeline.is_empty() {
                            st.timeline = timeline;
                        }
                        st.status = if st.stop_requested {
                            "stopped".to_string()
                        } else if exit.success() {
                            "completed".to_string()
                        } else {
                            "failed".to_string()
                        };
                        let sum = st.summary.clone().unwrap_or_default();
                        Some(LocustRunReport {
                            id: st.run_id.clone(),
                            scenario_id: st.scenario_id.clone(),
                            scenario_name: st.scenario_name.clone(),
                            host: st.host.clone(),
                            users: st.users,
                            spawn_rate: st.spawn_rate,
                            run_time: st.run_time.clone(),
                            started_at: st.started_at,
                            ended_at: ended,
                            status: st.status.clone(),
                            total_requests: sum.requests,
                            total_failures: sum.failures,
                            rps: sum.rps,
                            avg_ms: sum.avg_ms,
                            p50_ms: sum.p50_ms,
                            p95_ms: sum.p95_ms,
                            p99_ms: sum.p99_ms,
                            endpoint_stats: st.endpoint_stats.clone(),
                            timeline: st.timeline.clone(),
                        })
                    } else {
                        None
                    };
                    if let Some(rep) = report_opt {
                        if rep.total_requests > 0 || !rep.endpoint_stats.is_empty() {
                            save_report(&rep);
                        }
                    }
                    break;
                }
                Ok(None) => {
                    thread::sleep(Duration::from_millis(750));
                }
                Err(e) => {
                    if let Ok(mut st) = run_state().lock() {
                        st.running = false;
                        st.pid = None;
                        st.ended_at = now_ms();
                        st.status = "failed".to_string();
                        st.error = Some(e.to_string());
                    }
                    break;
                }
            }
        }
    });

    Ok(json!({
        "started": true,
        "runId": run_id,
        "scriptPath": script_path_str,
    }))
}

pub fn stop_run() -> Result<Value, PluginError> {
    let pid_opt = {
        let mut st = run_state()
            .lock()
            .map_err(|_| PluginError::new(-32000, "Lock poisoned"))?;
        st.stop_requested = true;
        st.logs.push("收到停止指令，正在终止 Locust 进程...".to_string());
        st.pid
    };
    if let Some(pid) = pid_opt {
        kill_process_tree(pid);
    }
    Ok(json!({ "stopping": true }))
}

pub fn get_status() -> Result<Value, PluginError> {
    let st = run_state()
        .lock()
        .map_err(|_| PluginError::new(-32000, "Lock poisoned"))?;
    Ok(json!({
        "running": st.running,
        "runId": st.run_id,
        "scenarioId": st.scenario_id,
        "scenarioName": st.scenario_name,
        "host": st.host,
        "users": st.users,
        "spawnRate": st.spawn_rate,
        "runTime": st.run_time,
        "startedAt": st.started_at,
        "endedAt": st.ended_at,
        "status": st.status,
        "exitCode": st.exit_code,
        "error": st.error,
        "scriptPath": st.script_path,
        "logs": st.logs,
        "endpointStats": st.endpoint_stats,
        "summary": st.summary,
        "timeline": st.timeline,
    }))
}

pub fn shutdown_locust() {
    if let Ok(mut st) = run_state().lock() {
        st.stop_requested = true;
        if let Some(pid) = st.pid.take() {
            kill_process_tree(pid);
        }
    }
}
