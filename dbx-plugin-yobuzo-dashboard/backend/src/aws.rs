use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::thread;

use chrono::{DateTime, Utc};
use dbx_plugin_sdk::{PluginEmitter, PluginError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::AwsProfilePreset;
use crate::process_util::{hidden_command, home_dir};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AwsProfileStatus {
    pub name: String,
    pub label: String,
    pub region: Option<String>,
    pub color: String,
    pub description: Option<String>,
    pub is_preset: bool,
    pub sso_session: Option<String>,
    pub sso_start_url: Option<String>,
    pub sso_account_id: Option<String>,
    pub sso_role_name: Option<String>,
    /// "valid" | "expired" | "unknown"
    pub status: String,
    pub expires_at: Option<String>,
    pub remaining_minutes: Option<i64>,
    pub logging_in: bool,
    pub auth_url: Option<String>,
    pub user_code: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct ParsedAwsProfile {
    region: Option<String>,
    sso_start_url: Option<String>,
    sso_session: Option<String>,
    sso_account_id: Option<String>,
    sso_role_name: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LoginProgress {
    pub in_progress: bool,
    pub auth_url: Option<String>,
    pub user_code: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Clone, Default)]
pub struct AwsLoginManager {
    states: Arc<Mutex<HashMap<String, LoginProgress>>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SsoCacheEntry {
    #[serde(skip)]
    cache_key: String,
    start_url: Option<String>,
    expires_at: Option<String>,
    access_token: Option<String>,
}

fn sha1_hex(input: &str) -> String {
    let mut msg = input.as_bytes().to_vec();
    let bit_len = (msg.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

#[cfg(test)]
mod tests {
    use super::sha1_hex;

    #[test]
    fn sha1_matches_rfc3174_vector() {
        assert_eq!(sha1_hex("abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}

impl AwsLoginManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list_profiles(&self, presets: &[AwsProfilePreset]) -> Vec<AwsProfileStatus> {
        let parsed = parse_aws_config();
        let cache = load_sso_cache();
        let login_states = self
            .states
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();

        let mut merged: BTreeMap<String, AwsProfileStatus> = BTreeMap::new();

        for (name, info) in &parsed {
            let (status, expires_at, remaining_minutes) = evaluate_sso_status(
                info.sso_session.as_deref(),
                info.sso_start_url.as_deref(),
                &cache,
            );
            let login = login_states.get(name).cloned().unwrap_or_default();

            merged.insert(
                name.clone(),
                AwsProfileStatus {
                    name: name.clone(),
                    label: name.clone(),
                    region: info.region.clone(),
                    color: "slate".to_string(),
                    description: None,
                    is_preset: false,
                    sso_session: info.sso_session.clone(),
                    sso_start_url: info.sso_start_url.clone(),
                    sso_account_id: info.sso_account_id.clone(),
                    sso_role_name: info.sso_role_name.clone(),
                    status,
                    expires_at,
                    remaining_minutes,
                    logging_in: login.in_progress,
                    auth_url: login.auth_url,
                    user_code: login.user_code,
                    last_error: login.last_error,
                },
            );
        }

        for preset in presets {
            let login = login_states.get(&preset.name).cloned().unwrap_or_default();
            if let Some(entry) = merged.get_mut(&preset.name) {
                if let Some(label) = &preset.label {
                    entry.label = label.clone();
                }
                if preset.region.is_some() {
                    entry.region = preset.region.clone();
                }
                if let Some(color) = &preset.color {
                    entry.color = color.clone();
                }
                entry.description = preset.description.clone();
                entry.is_preset = true;
            } else {
                merged.insert(
                    preset.name.clone(),
                    AwsProfileStatus {
                        name: preset.name.clone(),
                        label: preset
                            .label
                            .clone()
                            .unwrap_or_else(|| preset.name.clone()),
                        region: preset.region.clone(),
                        color: preset
                            .color
                            .clone()
                            .unwrap_or_else(|| "amber".to_string()),
                        description: preset.description.clone(),
                        is_preset: true,
                        sso_session: None,
                        sso_start_url: None,
                        sso_account_id: None,
                        sso_role_name: None,
                        status: "unknown".to_string(),
                        expires_at: None,
                        remaining_minutes: None,
                        logging_in: login.in_progress,
                        auth_url: login.auth_url,
                        user_code: login.user_code,
                        last_error: login.last_error,
                    },
                );
            }
        }

        // Sort all profiles alphabetically by profile name (case-insensitive)
        let mut result: Vec<AwsProfileStatus> = merged.into_values().collect();
        result.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name))
        });
        result
    }

    pub fn start_login(
        &self,
        aws_cli: &str,
        profile: &str,
        emitter: PluginEmitter,
    ) -> Result<Value, PluginError> {
        let profile_name = profile.trim().to_string();
        if profile_name.is_empty() {
            return Err(PluginError::new(-32602, "Profile name cannot be empty"));
        }

        {
            let mut states = self
                .states
                .lock()
                .map_err(|_| PluginError::new(-32000, "AWS login state lock poisoned"))?;
            if let Some(existing) = states.get(&profile_name) {
                if existing.in_progress {
                    return Ok(json!({
                        "started": false,
                        "alreadyRunning": true,
                        "profile": profile_name,
                    }));
                }
            }
            states.insert(
                profile_name.clone(),
                LoginProgress {
                    in_progress: true,
                    auth_url: None,
                    user_code: None,
                    last_error: None,
                },
            );
        }

        let mut cmd = hidden_command(aws_cli);
        cmd.args(["sso", "login", "--profile", &profile_name])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|err| {
            if let Ok(mut states) = self.states.lock() {
                states.insert(
                    profile_name.clone(),
                    LoginProgress {
                        in_progress: false,
                        auth_url: None,
                        user_code: None,
                        last_error: Some(format!("无法启动 AWS CLI ({aws_cli}): {err}")),
                    },
                );
            }
            PluginError::new(-32000, format!("无法启动 AWS CLI ({aws_cli}): {err}"))
        })?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let states_arc = Arc::clone(&self.states);

        thread::spawn(move || {
            let mut error_lines: Vec<String> = Vec::new();

            if let Some(out) = stdout {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    Self::inspect_output_line(&states_arc, &profile_name, &line, &emitter);
                }
            }

            if let Some(err_stream) = stderr {
                let reader = BufReader::new(err_stream);
                for line in reader.lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        error_lines.push(line.clone());
                    }
                    Self::inspect_output_line(&states_arc, &profile_name, &line, &emitter);
                }
            }

            let status = child.wait();
            let success = status.as_ref().map(|s| s.success()).unwrap_or(false);
            let err_msg = if success {
                None
            } else {
                let detail = error_lines.join("\n").trim().to_string();
                if detail.is_empty() {
                    Some(format!(
                        "aws sso login 退出异常 ({:?})",
                        status.ok().and_then(|s| s.code())
                    ))
                } else {
                    Some(detail)
                }
            };

            if let Ok(mut states) = states_arc.lock() {
                if let Some(entry) = states.get_mut(&profile_name) {
                    entry.in_progress = false;
                    entry.last_error = err_msg.clone();
                }
            }

            let _ = emitter.event(
                "dashboard/aws-login",
                json!({
                    "profile": profile_name,
                    "status": if success { "completed" } else { "failed" },
                    "error": err_msg,
                }),
            );
        });

        Ok(json!({
            "started": true,
            "profile": profile,
        }))
    }

    fn inspect_output_line(
        states_arc: &Arc<Mutex<HashMap<String, LoginProgress>>>,
        profile: &str,
        line: &str,
        emitter: &PluginEmitter,
    ) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }

        let mut updated = false;
        let mut auth_url = None;
        let mut user_code = None;

        if let Some(idx) = trimmed.find("https://") {
            let url = trimmed[idx..]
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            if !url.is_empty() {
                auth_url = Some(url);
                updated = true;
            }
        }

        // AWS SSO prints device code like "ABCD-EFGH"
        for token in trimmed.split_whitespace() {
            let clean = token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            if clean.len() == 9
                && clean.as_bytes()[4] == b'-'
                && clean
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            {
                user_code = Some(clean.to_string());
                updated = true;
            }
        }

        if updated {
            if let Ok(mut states) = states_arc.lock() {
                if let Some(entry) = states.get_mut(profile) {
                    if let Some(ref u) = auth_url {
                        entry.auth_url = Some(u.clone());
                    }
                    if let Some(ref c) = user_code {
                        entry.user_code = Some(c.clone());
                    }
                }
            }
            let _ = emitter.event(
                "dashboard/aws-login",
                json!({
                    "profile": profile,
                    "status": "pending",
                    "authUrl": auth_url,
                    "userCode": user_code,
                }),
            );
        }
    }
}

pub fn verify_profile_identity(aws_cli: &str, profile: &str) -> Result<Value, PluginError> {
    let output = hidden_command(aws_cli)
        .args([
            "sts",
            "get-caller-identity",
            "--profile",
            profile,
            "--output",
            "json",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|err| PluginError::new(-32000, format!("执行 AWS CLI 失败: {err}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Ok(json!({
            "profile": profile,
            "valid": false,
            "error": if stderr.is_empty() { "Token expired or invalid".to_string() } else { stderr },
        }));
    }

    let parsed: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| json!({}));
    Ok(json!({
        "profile": profile,
        "valid": true,
        "identity": parsed,
    }))
}

pub fn logout_profile(aws_cli: &str, profile: &str) -> Result<Value, PluginError> {
    let profile_name = profile.trim();
    if profile_name.is_empty() {
        return Err(PluginError::new(-32602, "Profile name cannot be empty"));
    }

    let _ = hidden_command(aws_cli)
        .args(["sso", "logout", "--profile", profile_name])
        .stdin(Stdio::null())
        .output();

    // Ensure matching local SSO cache token is also removed so status immediately becomes expired.
    // When sso_session is configured, only remove that session's SHA1 cache file for strict isolation.
    let parsed = parse_aws_config();
    if let Some(prof) = parsed.get(profile_name) {
        if let Some(home) = home_dir() {
            let cache_dir = home.join(".aws").join("sso").join("cache");
            if let Some(session_name) = prof.sso_session.as_deref() {
                let target_file = cache_dir.join(format!("{}.json", sha1_hex(session_name)));
                let _ = fs::remove_file(target_file);
            } else if let Some(start_url) = prof.sso_start_url.as_deref() {
                if let Ok(read_dir) = fs::read_dir(cache_dir) {
                    for dir_entry in read_dir.flatten() {
                        let path = dir_entry.path();
                        if path.extension().and_then(|s| s.to_str()) != Some("json") {
                            continue;
                        }
                        if let Ok(content) = fs::read_to_string(&path) {
                            if let Ok(entry) = serde_json::from_str::<SsoCacheEntry>(&content) {
                                if entry.start_url.as_deref() == Some(start_url) {
                                    let _ = fs::remove_file(&path);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(json!({
        "loggedOut": true,
        "profile": profile_name,
    }))
}

fn parse_aws_config() -> HashMap<String, ParsedAwsProfile> {
    let mut profiles = HashMap::new();
    let mut sso_sessions: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();

    let Some(home) = home_dir() else {
        return profiles;
    };
    let config_path = home.join(".aws").join("config");
    let Ok(content) = fs::read_to_string(config_path) else {
        return profiles;
    };

    enum Section {
        None,
        Profile(String),
        SsoSession(String),
    }

    let mut current = Section::None;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let header = line[1..line.len() - 1].trim();
            if header == "default" {
                current = Section::Profile("default".to_string());
            } else if let Some(rest) = header.strip_prefix("profile ") {
                current = Section::Profile(rest.trim().to_string());
            } else if let Some(rest) = header.strip_prefix("sso-session ") {
                current = Section::SsoSession(rest.trim().to_string());
            } else {
                current = Section::None;
            }
            continue;
        }

        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim().to_string();

        match &current {
            Section::Profile(name) => {
                let entry = profiles
                    .entry(name.clone())
                    .or_insert_with(ParsedAwsProfile::default);
                match key {
                    "region" => entry.region = Some(val),
                    "sso_start_url" => entry.sso_start_url = Some(val),
                    "sso_session" => entry.sso_session = Some(val),
                    "sso_account_id" => entry.sso_account_id = Some(val),
                    "sso_role_name" => entry.sso_role_name = Some(val),
                    _ => {}
                }
            }
            Section::SsoSession(sess_name) => {
                let entry = sso_sessions
                    .entry(sess_name.clone())
                    .or_insert((None, None));
                match key {
                    "sso_start_url" => entry.0 = Some(val),
                    "sso_region" => entry.1 = Some(val),
                    _ => {}
                }
            }
            Section::None => {}
        }
    }

    // Resolve sso_session references
    for profile in profiles.values_mut() {
        if profile.sso_start_url.is_none() {
            if let Some(sess) = &profile.sso_session {
                if let Some((start_url, _)) = sso_sessions.get(sess) {
                    profile.sso_start_url = start_url.clone();
                }
            }
        }
    }

    profiles
}

fn load_sso_cache() -> Vec<SsoCacheEntry> {
    let mut entries = Vec::new();
    let Some(home) = home_dir() else {
        return entries;
    };
    let cache_dir = home.join(".aws").join("sso").join("cache");
    let Ok(read_dir) = fs::read_dir(cache_dir) else {
        return entries;
    };
    for dir_entry in read_dir.flatten() {
        let path = dir_entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string()) else {
            continue;
        };
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<SsoCacheEntry>(&content) {
                if parsed.access_token.is_some() && parsed.expires_at.is_some() {
                    parsed.cache_key = stem;
                    entries.push(parsed);
                }
            }
        }
    }
    entries
}

fn evaluate_sso_status(
    sso_session: Option<&str>,
    sso_start_url: Option<&str>,
    cache: &[SsoCacheEntry],
) -> (String, Option<String>, Option<i64>) {
    if sso_session.is_none() && sso_start_url.is_none() {
        return ("unknown".to_string(), None, None);
    }

    let expected_session_key = sso_session.map(sha1_hex);
    let now = Utc::now();
    let mut best: Option<(DateTime<Utc>, String)> = None;

    for item in cache {
        let matches = if let Some(ref key) = expected_session_key {
            // Strict sso-session isolation: only match this session's SHA1 cache filename
            &item.cache_key == key
        } else if let Some(start_url) = sso_start_url {
            item.start_url.as_deref() == Some(start_url)
        } else {
            false
        };
        if !matches {
            continue;
        }
        let Some(exp_str) = item.expires_at.as_deref() else {
            continue;
        };
        if let Ok(parsed_dt) = DateTime::parse_from_rfc3339(exp_str) {
            let utc_dt = parsed_dt.with_timezone(&Utc);
            if best.as_ref().map(|(b, _)| utc_dt > *b).unwrap_or(true) {
                best = Some((utc_dt, exp_str.to_string()));
            }
        }
    }

    let Some((exp_dt, exp_str)) = best else {
        return ("expired".to_string(), None, None);
    };

    let diff_mins = (exp_dt - now).num_minutes();
    if diff_mins > 0 {
        ("valid".to_string(), Some(exp_str), Some(diff_mins))
    } else {
        ("expired".to_string(), Some(exp_str), Some(diff_mins))
    }
}
