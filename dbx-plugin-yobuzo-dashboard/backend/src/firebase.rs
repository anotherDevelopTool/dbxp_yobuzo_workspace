use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Local;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::signature::{SignatureEncoding, Signer};
use rsa::RsaPrivateKey;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Sha256;

const FCM_SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
const DEFAULT_TOKEN_URI: &str = "https://oauth2.googleapis.com/token";

fn build_https_agent_for(url: &str) -> Result<ureq::Agent, String> {
    let connector = native_tls::TlsConnector::new()
        .map_err(|e| format!("初始化 TLS 连接器失败: {e}"))?;
    let mut builder = ureq::AgentBuilder::new()
        .tls_connector(Arc::new(connector))
        .timeout(std::time::Duration::from_secs(20));
    if let Some(proxy_url) = crate::playground::detect_proxy_for_url(url) {
        if let Ok(proxy) = ureq::Proxy::new(&proxy_url) {
            builder = builder.proxy(proxy);
        }
    }
    Ok(builder.build())
}

fn build_https_agent() -> Result<ureq::Agent, String> {
    build_https_agent_for(DEFAULT_TOKEN_URI)
}

pub fn resolve_credentials(fallback: &str) -> String {
    if let Ok(loaded) = crate::config::load_config() {
        let from_yaml = loaded.config.presets.firebase.credentials_path.trim();
        if !from_yaml.is_empty() {
            return from_yaml.to_string();
        }
    }
    fallback.trim().to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirebaseLogEntry {
    pub timestamp: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirebaseEnvInfo {
    pub id: String,
    pub env_name: String,
    pub credential_path: String,
    pub project_id: String,
    pub client_email: String,
    pub token_uri: String,
    pub valid: bool,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ServiceAccountJson {
    #[serde(default)]
    project_id: String,
    #[serde(default)]
    private_key_id: String,
    #[serde(default)]
    private_key: String,
    #[serde(default)]
    client_email: String,
    #[serde(default)]
    token_uri: String,
}

fn push_log(logs: &mut Vec<FirebaseLogEntry>, level: &str, message: impl Into<String>) {
    logs.push(FirebaseLogEntry {
        timestamp: Local::now().format("%H:%M:%S%.3f").to_string(),
        level: level.to_string(),
        message: message.into(),
    });
}

/// Parses `firebase_credentials` string into `(env_name_override, path)` pairs.
/// Supports `;`, newline, or `,` separated entries, each formatted as either:
/// - `env_name=C:\path\to\key.json`
/// - `C:\path\to\key.json`
pub fn parse_credential_entries(raw: &str) -> Vec<(Option<String>, String)> {
    let mut entries = Vec::new();
    for line in raw.split(['\n', '\r', ';', ',']) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((left, right)) = trimmed.split_once('=') {
            let env = left.trim();
            let path = right.trim();
            if !path.is_empty() {
                entries.push((
                    if env.is_empty() {
                        None
                    } else {
                        Some(env.to_string())
                    },
                    path.to_string(),
                ));
            }
        } else {
            entries.push((None, trimmed.to_string()));
        }
    }
    entries
}

fn read_service_account(path: &str) -> Result<ServiceAccountJson, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("无法读取证书文件 `{path}`: {e}"))?;
    let sa: ServiceAccountJson = serde_json::from_str(&content)
        .map_err(|e| format!("证书文件 JSON 解析失败: {e}"))?;
    if sa.client_email.trim().is_empty() {
        return Err("证书文件缺少 `client_email` 字段".into());
    }
    if sa.private_key.trim().is_empty() {
        return Err("证书文件缺少 `private_key` 字段".into());
    }
    Ok(sa)
}

pub fn list_envs(raw_credentials: &str) -> Vec<FirebaseEnvInfo> {
    let entries = parse_credential_entries(raw_credentials);
    let mut out = Vec::with_capacity(entries.len());

    for (idx, (env_override, cred_path)) in entries.into_iter().enumerate() {
        let file_stem = Path::new(&cred_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("firebase")
            .to_string();

        match read_service_account(&cred_path) {
            Ok(sa) => {
                let project_id = if sa.project_id.trim().is_empty() {
                    file_stem.clone()
                } else {
                    sa.project_id.trim().to_string()
                };
                let env_name = env_override.unwrap_or_else(|| {
                    if !file_stem.is_empty() && file_stem != project_id {
                        format!("{project_id} ({file_stem})")
                    } else {
                        project_id.clone()
                    }
                });
                let token_uri = if sa.token_uri.trim().is_empty() {
                    DEFAULT_TOKEN_URI.to_string()
                } else {
                    sa.token_uri.trim().to_string()
                };
                out.push(FirebaseEnvInfo {
                    id: format!("env-{idx}"),
                    env_name,
                    credential_path: cred_path,
                    project_id,
                    client_email: sa.client_email.trim().to_string(),
                    token_uri,
                    valid: true,
                    error: None,
                });
            }
            Err(err) => {
                let env_name = env_override.unwrap_or(file_stem);
                out.push(FirebaseEnvInfo {
                    id: format!("env-{idx}"),
                    env_name,
                    credential_path: cred_path,
                    project_id: String::new(),
                    client_email: String::new(),
                    token_uri: DEFAULT_TOKEN_URI.to_string(),
                    valid: false,
                    error: Some(err),
                });
            }
        }
    }

    out
}

pub fn validate_credentials(raw_credentials: &str) -> Result<String, String> {
    let envs = list_envs(raw_credentials);
    if envs.is_empty() {
        return Err("请至少指定一个 Firebase Service Account JSON 证书文件路径".into());
    }
    let mut invalid = Vec::new();
    for env in &envs {
        if let Some(ref err) = env.error {
            invalid.push(format!("[{}] {}", env.env_name, err));
        }
    }
    if !invalid.is_empty() {
        return Err(invalid.join("; "));
    }
    Ok(format!("已校验 {} 个 Firebase 环境证书", envs.len()))
}

pub fn fetch_access_token(
    credential_path: &str,
    env_name_hint: Option<&str>,
) -> Value {
    let mut logs = Vec::new();
    let started = Instant::now();
    let label = env_name_hint.unwrap_or(credential_path);

    push_log(&mut logs, "INFO", format!("[{label}] 读取证书文件: {credential_path}"));
    let sa = match read_service_account(credential_path) {
        Ok(sa) => sa,
        Err(err) => {
            push_log(&mut logs, "ERROR", &err);
            return json!({
                "success": false,
                "credentialPath": credential_path,
                "error": err,
                "logs": logs,
            });
        }
    };

    let project_id = sa.project_id.trim().to_string();
    let client_email = sa.client_email.trim().to_string();
    let token_uri = if sa.token_uri.trim().is_empty() {
        DEFAULT_TOKEN_URI.to_string()
    } else {
        sa.token_uri.trim().to_string()
    };

    push_log(
        &mut logs,
        "INFO",
        format!("解析 Service Account 成功: project_id={project_id}, client_email={client_email}"),
    );

    let private_key = match RsaPrivateKey::from_pkcs8_pem(sa.private_key.trim()) {
        Ok(k) => k,
        Err(err) => {
            let msg = format!("解析 RSA 私钥 (PKCS#8 PEM) 失败: {err}");
            push_log(&mut logs, "ERROR", &msg);
            return json!({
                "success": false,
                "credentialPath": credential_path,
                "projectId": project_id,
                "clientEmail": client_email,
                "error": msg,
                "logs": logs,
            });
        }
    };

    let now = chrono::Utc::now().timestamp();
    let exp = now + 3600;
    let mut header = json!({
        "alg": "RS256",
        "typ": "JWT"
    });
    if !sa.private_key_id.trim().is_empty() {
        header["kid"] = Value::String(sa.private_key_id.trim().to_string());
    }
    let claims = json!({
        "iss": client_email,
        "scope": FCM_SCOPE,
        "aud": token_uri,
        "iat": now,
        "exp": exp,
    });

    let header_b64 = URL_SAFE_NO_PAD.encode(header.to_string().as_bytes());
    let claims_b64 = URL_SAFE_NO_PAD.encode(claims.to_string().as_bytes());
    let signing_input = format!("{header_b64}.{claims_b64}");

    push_log(
        &mut logs,
        "INFO",
        format!("生成 RS256 JWT Assertion (scope={FCM_SCOPE})"),
    );

    let signing_key = SigningKey::<Sha256>::new(private_key);
    let signature = signing_key.sign(signing_input.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(signature.to_bytes());
    let jwt = format!("{signing_input}.{sig_b64}");

    push_log(&mut logs, "INFO", format!("请求 OAuth2 Token: POST {token_uri}"));

    let agent = match build_https_agent() {
        Ok(a) => a,
        Err(msg) => {
            push_log(&mut logs, "ERROR", &msg);
            return json!({
                "success": false,
                "credentialPath": credential_path,
                "projectId": project_id,
                "clientEmail": client_email,
                "error": msg,
                "logs": logs,
            });
        }
    };

    let resp = agent
        .post(&token_uri)
        .send_form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
            ("assertion", &jwt),
        ]);

    let elapsed_ms = started.elapsed().as_millis() as u64;

    match resp {
        Ok(response) => {
            let status = response.status();
            let body_str = response.into_string().unwrap_or_default();
            match serde_json::from_str::<Value>(&body_str) {
                Ok(parsed) => {
                    let access_token = parsed
                        .get("access_token")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let expires_in = parsed
                        .get("expires_in")
                        .and_then(Value::as_i64)
                        .unwrap_or(3600);
                    let token_type = parsed
                        .get("token_type")
                        .and_then(Value::as_str)
                        .unwrap_or("Bearer")
                        .to_string();

                    if access_token.is_empty() {
                        let msg = format!("OAuth2 响应缺少 access_token: {body_str}");
                        push_log(&mut logs, "ERROR", &msg);
                        return json!({
                            "success": false,
                            "credentialPath": credential_path,
                            "projectId": project_id,
                            "clientEmail": client_email,
                            "error": msg,
                            "logs": logs,
                        });
                    }

                    let expires_at = chrono::Utc::now().timestamp() + expires_in;
                    push_log(
                        &mut logs,
                        "OK",
                        format!("获取 Token 成功 (HTTP {status}, expires_in={expires_in}s, 耗时 {elapsed_ms}ms)"),
                    );

                    json!({
                        "success": true,
                        "credentialPath": credential_path,
                        "projectId": project_id,
                        "clientEmail": client_email,
                        "accessToken": access_token,
                        "tokenType": token_type,
                        "expiresIn": expires_in,
                        "expiresAt": expires_at,
                        "durationMs": elapsed_ms,
                        "logs": logs,
                    })
                }
                Err(err) => {
                    let msg = format!("解析 OAuth2 响应 JSON 失败: {err}; body={body_str}");
                    push_log(&mut logs, "ERROR", &msg);
                    json!({
                        "success": false,
                        "credentialPath": credential_path,
                        "projectId": project_id,
                        "clientEmail": client_email,
                        "error": msg,
                        "logs": logs,
                    })
                }
            }
        }
        Err(ureq::Error::Status(code, response)) => {
            let body = response.into_string().unwrap_or_default();
            let msg = format!("OAuth2 请求失败 (HTTP {code}): {body}");
            push_log(&mut logs, "ERROR", &msg);
            json!({
                "success": false,
                "credentialPath": credential_path,
                "projectId": project_id,
                "clientEmail": client_email,
                "error": msg,
                "logs": logs,
            })
        }
        Err(err) => {
            let msg = format!("OAuth2 网络请求异常: {err}");
            push_log(&mut logs, "ERROR", &msg);
            json!({
                "success": false,
                "credentialPath": credential_path,
                "projectId": project_id,
                "clientEmail": client_email,
                "error": msg,
                "logs": logs,
            })
        }
    }
}

pub fn send_fcm_message(
    credential_path: Option<&str>,
    env_name_hint: Option<&str>,
    provided_token: Option<&str>,
    custom_url: Option<&str>,
    payload: Value,
) -> Value {
    send_fcm_message_with_options(
        credential_path,
        env_name_hint,
        provided_token,
        custom_url,
        payload,
        true,
    )
}

pub fn send_fcm_message_with_options(
    credential_path: Option<&str>,
    env_name_hint: Option<&str>,
    provided_token: Option<&str>,
    custom_url: Option<&str>,
    payload: Value,
    allow_auto_fetch: bool,
) -> Value {
    let mut logs = Vec::new();
    let mut active_token = provided_token
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut project_id = String::new();
    let mut expires_at: Option<i64> = None;

    if let Some(path) = credential_path {
        if let Ok(sa) = read_service_account(path) {
            project_id = sa.project_id.trim().to_string();
        }
    }

    if active_token.is_none() && !allow_auto_fetch {
        if let Some(cached) = load_valid_cached_token(credential_path, env_name_hint) {
            active_token = Some(cached.access_token);
            expires_at = Some(cached.expires_at);
            if project_id.is_empty() {
                project_id = cached.project_id;
            }
            push_log(
                &mut logs,
                "INFO",
                "已从 DBX 本地缓存读取有效 Firebase Access Token",
            );
        } else {
            let msg = "当前环境尚未在 DBX 中获取有效的 Firebase Access Token（或已过期）。请打开 DBX 桌面端 → Yobuzo Workspace → Firebase 面板，选择目标环境点击「获取 Token」后重试。".to_string();
            push_log(&mut logs, "ERROR", &msg);
            return json!({
                "success": false,
                "tokenRequired": true,
                "error": msg,
                "logs": logs,
            });
        }
    }

    if active_token.is_none() {
        let Some(path) = credential_path else {
            let msg = "未提供 Access Token 且未指定证书文件".to_string();
            push_log(&mut logs, "ERROR", &msg);
            return json!({
                "success": false,
                "error": msg,
                "logs": logs,
            });
        };
        push_log(&mut logs, "INFO", "当前无可用 Token，自动触发获取 Firebase Access Token…");
        let token_res = fetch_access_token(path, env_name_hint);
        if let Some(token_logs) = token_res.get("logs").and_then(Value::as_array) {
            for entry in token_logs {
                if let Ok(parsed) = serde_json::from_value::<FirebaseLogEntry>(Value::Object(
                    entry.as_object().cloned().unwrap_or_default(),
                )) {
                    logs.push(parsed);
                }
            }
        }
        if !token_res.get("success").and_then(Value::as_bool).unwrap_or(false) {
            return json!({
                "success": false,
                "error": token_res.get("error").and_then(Value::as_str).unwrap_or("获取 Token 失败"),
                "logs": logs,
            });
        }
        active_token = token_res
            .get("accessToken")
            .and_then(Value::as_str)
            .map(str::to_string);
        expires_at = token_res.get("expiresAt").and_then(Value::as_i64);
        if project_id.is_empty() {
            project_id = token_res
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
        }
    }

    let token = active_token.unwrap_or_default();
    let target_url = custom_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            let pid = if project_id.is_empty() {
                "yobuzo-app"
            } else {
                &project_id
            };
            format!("https://fcm.googleapis.com/v1/projects/{pid}/messages:send")
        });

    push_log(&mut logs, "INFO", format!("发送 FCM 推送: POST {target_url}"));
    let started = Instant::now();

    let agent = match build_https_agent() {
        Ok(a) => a,
        Err(msg) => {
            push_log(&mut logs, "ERROR", &msg);
            return json!({
                "success": false,
                "status": 0,
                "url": target_url,
                "accessToken": token,
                "expiresAt": expires_at,
                "durationMs": 0,
                "error": msg,
                "logs": logs,
            });
        }
    };

    let resp = agent
        .post(&target_url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", "application/json; charset=UTF-8")
        .send_json(payload);

    let elapsed_ms = started.elapsed().as_millis() as u64;

    match resp {
        Ok(response) => {
            let status = response.status();
            let body_str = response.into_string().unwrap_or_default();
            let body_json = serde_json::from_str::<Value>(&body_str).unwrap_or(Value::String(body_str.clone()));
            push_log(
                &mut logs,
                "OK",
                format!("FCM 推送成功 (HTTP {status}, 耗时 {elapsed_ms}ms): {body_str}"),
            );
            json!({
                "success": true,
                "status": status,
                "url": target_url,
                "responseBody": body_json,
                "accessToken": token,
                "expiresAt": expires_at,
                "durationMs": elapsed_ms,
                "logs": logs,
            })
        }
        Err(ureq::Error::Status(code, response)) => {
            let body_str = response.into_string().unwrap_or_default();
            let body_json = serde_json::from_str::<Value>(&body_str).unwrap_or(Value::String(body_str.clone()));
            let mut msg = format!("FCM 推送返回错误 (HTTP {code}, 耗时 {elapsed_ms}ms): {body_str}");
            let token_required = code == 401 && !allow_auto_fetch;
            if token_required {
                msg = format!(
                    "{msg}\n提示：Firebase Access Token 已失效或未授权，请打开 DBX 桌面端 → Yobuzo Workspace → Firebase 面板重新点击「获取 Token」后重试。"
                );
            }
            push_log(&mut logs, "ERROR", &msg);
            json!({
                "success": false,
                "status": code,
                "tokenRequired": token_required,
                "url": target_url,
                "responseBody": body_json,
                "accessToken": token,
                "expiresAt": expires_at,
                "durationMs": elapsed_ms,
                "error": msg,
                "logs": logs,
            })
        }
        Err(err) => {
            let msg = format!("FCM 网络请求异常 (耗时 {elapsed_ms}ms): {err}");
            push_log(&mut logs, "ERROR", &msg);
            json!({
                "success": false,
                "status": 0,
                "url": target_url,
                "accessToken": token,
                "expiresAt": expires_at,
                "durationMs": elapsed_ms,
                "error": msg,
                "logs": logs,
            })
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedFirebaseToken {
    pub env_name: String,
    pub credential_path: String,
    pub project_id: String,
    pub access_token: String,
    pub expires_at: i64,
    pub updated_at: i64,
}

fn token_cache_path() -> PathBuf {
    crate::config::data_dir().join("firebase-tokens.json")
}

fn read_token_cache() -> HashMap<String, CachedFirebaseToken> {
    let path = token_cache_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_cached_token(
    env_name: &str,
    credential_path: &str,
    project_id: &str,
    access_token: &str,
    expires_at: i64,
) {
    let key = credential_path.trim().to_string();
    if key.is_empty() || access_token.trim().is_empty() {
        return;
    }
    let mut cache = read_token_cache();
    cache.insert(
        key.clone(),
        CachedFirebaseToken {
            env_name: env_name.trim().to_string(),
            credential_path: key,
            project_id: project_id.trim().to_string(),
            access_token: access_token.trim().to_string(),
            expires_at,
            updated_at: chrono::Utc::now().timestamp(),
        },
    );
    let path = token_cache_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json_str) = serde_json::to_string_pretty(&cache) {
        let _ = fs::write(path, json_str);
    }
}

pub fn load_valid_cached_token(
    credential_path: Option<&str>,
    env_name: Option<&str>,
) -> Option<CachedFirebaseToken> {
    let cache = read_token_cache();
    let now = chrono::Utc::now().timestamp();
    let is_valid = |entry: &CachedFirebaseToken| -> bool {
        !entry.access_token.trim().is_empty() && entry.expires_at > now + 30
    };

    if let Some(path) = credential_path.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(entry) = cache.get(path).filter(|e| is_valid(e)) {
            return Some(entry.clone());
        }
        if let Some(entry) = cache
            .values()
            .find(|e| e.credential_path.eq_ignore_ascii_case(path) && is_valid(e))
        {
            return Some(entry.clone());
        }
    }

    if let Some(name) = env_name.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(entry) = cache
            .values()
            .find(|e| e.env_name.eq_ignore_ascii_case(name) && is_valid(e))
        {
            return Some(entry.clone());
        }
    }

    None
}

pub fn token_status_for_env(credential_path: &str, env_name: &str) -> (bool, Option<i64>) {
    match load_valid_cached_token(Some(credential_path), Some(env_name)) {
        Some(entry) => (true, Some(entry.expires_at)),
        None => (false, None),
    }
}

pub fn app_for_env(env_name: &str, project_id: &str) -> &'static str {
    let pid = project_id.to_lowercase();
    let name = env_name.to_lowercase();
    if pid == "yobuzo-dev"
        || pid.contains("dev")
        || name.contains("driver")
        || name.contains("plus")
        || name.contains("dev")
    {
        "yobuzo-dev"
    } else {
        "yobuzo-app"
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FcmTemplate {
    pub id: String,
    pub app: String,
    pub app_label: String,
    pub kind: String,
    pub name: String,
    pub key_hint: String,
    pub desc: String,
    pub payload: Value,
}

fn tpl(
    id: &str,
    app: &str,
    app_label: &str,
    kind: &str,
    name: &str,
    key_hint: &str,
    desc: &str,
    payload: Value,
) -> FcmTemplate {
    FcmTemplate {
        id: id.to_string(),
        app: app.to_string(),
        app_label: app_label.to_string(),
        kind: kind.to_string(),
        name: name.to_string(),
        key_hint: key_hint.to_string(),
        desc: desc.to_string(),
        payload,
    }
}

pub fn all_templates() -> Vec<FcmTemplate> {
    vec![
        // ── 预约 App (yobuzo-app) ──
        tpl(
            "user-reserve",
            "yobuzo-app",
            "预约 App",
            "popup",
            "1. 预约/订单状态通知",
            "data.reserve_id",
            "检测到 reserve_id != null 时自动更新预约 ID 并跳转至「预约详情页」。",
            json!({
                "message": {
                    "token": "$deviceToken",
                    "notification": {
                        "title": "よぶぞーからのお知らせ",
                        "body": "予約状況が更新されました"
                    },
                    "data": {
                        "reserve_id": "123456"
                    },
                    "apns": {
                        "headers": {
                            "apns-priority": "5"
                        }
                    }
                }
            }),
        ),
        tpl(
            "user-grant-stamp",
            "yobuzo-app",
            "预约 App",
            "popup",
            "2. 印花（Stamp）发放通知",
            "grantStampNotification",
            "检测到 notificationType == grantStampNotification 时跳转至「印花页」。",
            json!({
                "message": {
                    "token": "$deviceToken",
                    "notification": {
                        "title": "前月ご利用分スタンプをお届けしました",
                        "body": "楽天ポイントギフトと交換できる「よぶぞースタンプ」をお届けしました。詳細はこちら"
                    },
                    "data": {
                        "notificationType": "grantStampNotification"
                    },
                    "apns": {
                        "headers": {
                            "apns-priority": "5"
                        }
                    }
                }
            }),
        ),
        tpl(
            "user-article",
            "yobuzo-app",
            "预约 App",
            "popup",
            "3. 公告/文章通知 (article)",
            "notificationType=article",
            "附带 articleName 与 articleUrl；当前 App 版本点击后因 reserve_id == null 回到首页。",
            json!({
                "message": {
                    "token": "$deviceToken",
                    "notification": {
                        "title": "お知らせがあります",
                        "body": "【テスト】プッシュ通知動作確認"
                    },
                    "data": {
                        "notificationType": "article",
                        "articleName": "【テスト】プッシュ通知動作確認",
                        "articleUrl": "https://yobuzo.jp/news/1380/"
                    },
                    "apns": {
                        "headers": {
                            "apns-priority": "5"
                        }
                    }
                }
            }),
        ),
        tpl(
            "user-plain",
            "yobuzo-app",
            "预约 App",
            "popup",
            "4. 普通纯提醒通知",
            "无 data",
            "不传 data（或无 reserve_id / 特殊 notificationType），点击仅回首页。",
            json!({
                "message": {
                    "token": "$deviceToken",
                    "notification": {
                        "title": "お知らせ",
                        "body": "キャンペーン実施中です"
                    },
                    "apns": {
                        "headers": {
                            "apns-priority": "5"
                        }
                    }
                }
            }),
        ),
        // ── 司机端 App (yobuzo-plus / yobuzo-dev) · 带弹窗 ──
        tpl(
            "driver-auth-code",
            "yobuzo-dev",
            "司机端 Plus",
            "popup",
            "1. 登录验证码 (appSendAuthCode)",
            "driverPhone + authCode",
            "带弹窗通知，向司机端下发登录验证码。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "notification": {
                        "title": "よぶぞー",
                        "body": "認証コードを送ります。"
                    },
                    "data": {
                        "driverPhone": "09012345678",
                        "authCode": "123456"
                    }
                }
            }),
        ),
        tpl(
            "driver-push-order",
            "yobuzo-dev",
            "司机端 Plus",
            "popup",
            "2. 指定司机派单 (pushOrder)",
            "action=push-order",
            "支持自定义铃声（APNS aiff / Android channel_id）；静默模式可移除 notification/apns/android。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "notification": {
                        "title": "よぶぞー",
                        "body": "新しい予約が入りました"
                    },
                    "data": {
                        "action": "push-order",
                        "click_action": "FLUTTER_NOTIFICATION_CLICK",
                        "orderId": "10001",
                        "channelId": "order_sound_1"
                    },
                    "apns": {
                        "payload": {
                            "aps": {
                                "sound": "sound/order_sound_1.aiff"
                            }
                        }
                    },
                    "android": {
                        "notification": {
                            "channel_id": "order_sound_1"
                        }
                    }
                }
            }),
        ),
        tpl(
            "driver-share-order",
            "yobuzo-dev",
            "司机端 Plus",
            "popup",
            "3. 共享订单推送 (pushOrderToSharedDriver)",
            "action=push-share-order",
            "共享/分享订单推送，含 newShareOrderReceived 与自定义铃声。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "notification": {
                        "title": "よぶぞー",
                        "body": "共有予約が入りました"
                    },
                    "data": {
                        "action": "push-share-order",
                        "click_action": "FLUTTER_NOTIFICATION_CLICK",
                        "notificationType": "newShareOrderReceived",
                        "orderId": "10002",
                        "channelId": "order_sound_1"
                    },
                    "apns": {
                        "payload": {
                            "aps": {
                                "sound": "sound/order_sound_1.aiff"
                            }
                        }
                    },
                    "android": {
                        "notification": {
                            "channel_id": "order_sound_1"
                        }
                    }
                }
            }),
        ),
        tpl(
            "driver-cancel-by-id",
            "yobuzo-dev",
            "司机端 Plus",
            "popup",
            "4. 接单后用户取消 (cancelOrderByDriverId)",
            "action=cancel-order-by-driverId",
            "接单后用户取消订单，附带 driverId / orderId / cancelReason / driverStatus。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "notification": {
                        "title": "よぶぞー",
                        "body": "現在の注文はキャンセルされました"
                    },
                    "data": {
                        "action": "cancel-order-by-driverId",
                        "click_action": "FLUTTER_NOTIFICATION_CLICK",
                        "driverId": "2001",
                        "orderId": "10001",
                        "cancelReason": "ユーザー都合によるキャンセル",
                        "driverStatus": "1"
                    }
                }
            }),
        ),
        tpl(
            "driver-article",
            "yobuzo-dev",
            "司机端 Plus",
            "popup",
            "5. 运营/文章公告 (pushArticleToDrivers)",
            "notificationType=article",
            "向司机端推送运营后台或文章公告。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "notification": {
                        "title": "お知らせがあります",
                        "body": "【テスト】ドライバー向けお知らせ"
                    },
                    "data": {
                        "notificationType": "article",
                        "articleName": "【テスト】ドライバー向けお知らせ",
                        "articleUrl": "https://example.com/article"
                    }
                }
            }),
        ),
        tpl(
            "driver-manual-match",
            "yobuzo-dev",
            "司机端 Plus",
            "popup",
            "6. 手动配车 (adminMatchOrderDriver)",
            "action=admin_match_order_driver",
            "手动配车推送（注：FirebasePushProxy 中当前已注释停用）。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "notification": {
                        "title": "よぶぞー",
                        "body": "新しい予約があります"
                    },
                    "data": {
                        "action": "admin_match_order_driver",
                        "click_action": "FLUTTER_NOTIFICATION_CLICK",
                        "orderId": "10003"
                    }
                }
            }),
        ),
        // ── 司机端 App (yobuzo-plus / yobuzo-dev) · 静默数据消息 ──
        tpl(
            "driver-silent-cancel",
            "yobuzo-dev",
            "司机端 Plus",
            "silent",
            "7. 订单取消·静默 (cancelOrder)",
            "action=cancel-order",
            "静默数据消息（仅 data，无 notification，不弹窗）。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "data": {
                        "action": "cancel-order",
                        "orderId": "10001"
                    }
                }
            }),
        ),
        tpl(
            "driver-silent-booked",
            "yobuzo-dev",
            "司机端 Plus",
            "silent",
            "8. 已被他人预定·静默 (appBookedOrder)",
            "action=booked-order",
            "静默数据消息：通知所有司机该订单已被其他司机预定。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "data": {
                        "action": "booked-order",
                        "orderId": "10001"
                    }
                }
            }),
        ),
        tpl(
            "driver-silent-cancel-appoint",
            "yobuzo-dev",
            "司机端 Plus",
            "silent",
            "9. 司机取消预约成功·静默 (appUpdateAppointOrderDriver)",
            "action=cancel-appoint-order",
            "静默数据消息：司机取消预约订单成功通知。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "data": {
                        "action": "cancel-appoint-order",
                        "driverId": "2001",
                        "orderId": "10001",
                        "orderStatus": "CANCEL"
                    }
                }
            }),
        ),
        tpl(
            "driver-silent-web-update",
            "yobuzo-dev",
            "司机端 Plus",
            "silent",
            "10. Web 更新订单状态·静默 (webUpdateOrder)",
            "action=user-order-confirm/cancel",
            "静默数据消息：action 可为 user-order-confirm 或 user-order-cancel。",
            json!({
                "message": {
                    "token": "$driverDeviceToken",
                    "data": {
                        "action": "user-order-confirm",
                        "driverId": "2001",
                        "orderId": "10001"
                    }
                }
            }),
        ),
    ]
}

pub fn templates_for_app(app: &str) -> Vec<FcmTemplate> {
    all_templates()
        .into_iter()
        .filter(|t| t.app == app)
        .collect()
}

pub fn find_template(template_id: &str) -> Option<FcmTemplate> {
    let target = template_id.trim();
    all_templates().into_iter().find(|t| t.id == target)
}

/// Calls Firebase Identity Toolkit REST API Step 1: sendVerificationCode.
/// With Firebase "Phone numbers for testing", no real SMS is sent.
pub fn send_phone_verification_code(web_api_key: &str, phone_number: &str) -> Value {
    let mut logs = Vec::new();
    let api_key = web_api_key.trim();
    let phone = phone_number.trim();
    if api_key.is_empty() {
        return json!({
            "success": false,
            "error": "请填写 Firebase Web API Key",
            "logs": logs
        });
    }
    if phone.is_empty() {
        return json!({
            "success": false,
            "error": "请填写 E.164 格式测试手机号（如 +819012345678）",
            "logs": logs
        });
    }

    let url = format!(
        "https://identitytoolkit.googleapis.com/v1/accounts:sendVerificationCode?key={api_key}"
    );
    push_log(&mut logs, "info", format!("Step 1: POST accounts:sendVerificationCode ({phone})"));
    let agent = match build_https_agent_for(&url) {
        Ok(a) => a,
        Err(e) => {
            push_log(&mut logs, "error", &e);
            return json!({ "success": false, "error": e, "logs": logs });
        }
    };

    let body = json!({ "phoneNumber": phone });
    let start = Instant::now();
    match agent
        .post(&url)
        .set("Content-Type", "application/json")
        .send_json(body)
    {
        Ok(resp) => {
            let status = resp.status();
            let elapsed = start.elapsed().as_millis() as u64;
            let text = resp.into_string().unwrap_or_default();
            let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({}));
            let session_info = parsed
                .get("sessionInfo")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            push_log(
                &mut logs,
                "info",
                format!("Step 1 成功 ({status}, {elapsed}ms), 已获取 sessionInfo"),
            );
            json!({
                "success": !session_info.is_empty(),
                "status": status,
                "elapsedMs": elapsed,
                "sessionInfo": session_info,
                "logs": logs,
                "raw": parsed
            })
        }
        Err(ureq::Error::Status(code, resp)) => {
            let elapsed = start.elapsed().as_millis() as u64;
            let text = resp.into_string().unwrap_or_default();
            let msg = format!("sendVerificationCode 失败 (HTTP {code}, {elapsed}ms): {text}");
            push_log(&mut logs, "error", &msg);
            json!({ "success": false, "status": code, "error": msg, "logs": logs })
        }
        Err(e) => {
            let msg = format!("请求 Firebase Identity Toolkit 失败: {e}");
            push_log(&mut logs, "error", &msg);
            json!({ "success": false, "error": msg, "logs": logs })
        }
    }
}

/// Calls Firebase Identity Toolkit REST API Step 2: signInWithPhoneNumber.
pub fn sign_in_with_phone_number(web_api_key: &str, session_info: &str, code: &str) -> Value {
    let mut logs = Vec::new();
    let api_key = web_api_key.trim();
    let sess = session_info.trim();
    let sms_code = code.trim();
    if api_key.is_empty() || sess.is_empty() || sms_code.is_empty() {
        return json!({
            "success": false,
            "error": "webApiKey / sessionInfo / code 均为必填",
            "logs": logs
        });
    }

    let url = format!(
        "https://identitytoolkit.googleapis.com/v1/accounts:signInWithPhoneNumber?key={api_key}"
    );
    push_log(&mut logs, "info", "Step 2: POST accounts:signInWithPhoneNumber");
    let agent = match build_https_agent_for(&url) {
        Ok(a) => a,
        Err(e) => {
            push_log(&mut logs, "error", &e);
            return json!({ "success": false, "error": e, "logs": logs });
        }
    };

    let body = json!({
        "sessionInfo": sess,
        "code": sms_code
    });
    let start = Instant::now();
    match agent
        .post(&url)
        .set("Content-Type", "application/json")
        .send_json(body)
    {
        Ok(resp) => {
            let status = resp.status();
            let elapsed = start.elapsed().as_millis() as u64;
            let text = resp.into_string().unwrap_or_default();
            let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({}));
            let id_token = parsed
                .get("idToken")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            push_log(
                &mut logs,
                "info",
                format!("Step 2 成功 ({status}, {elapsed}ms), 已获取 idToken (len={})", id_token.len()),
            );
            json!({
                "success": !id_token.is_empty(),
                "status": status,
                "elapsedMs": elapsed,
                "idToken": id_token,
                "refreshToken": parsed.get("refreshToken").cloned().unwrap_or(Value::Null),
                "expiresIn": parsed.get("expiresIn").cloned().unwrap_or(Value::Null),
                "localId": parsed.get("localId").cloned().unwrap_or(Value::Null),
                "phoneNumber": parsed.get("phoneNumber").cloned().unwrap_or(Value::Null),
                "logs": logs
            })
        }
        Err(ureq::Error::Status(code, resp)) => {
            let elapsed = start.elapsed().as_millis() as u64;
            let text = resp.into_string().unwrap_or_default();
            let msg = format!("signInWithPhoneNumber 失败 (HTTP {code}, {elapsed}ms): {text}");
            push_log(&mut logs, "error", &msg);
            json!({ "success": false, "status": code, "error": msg, "logs": logs })
        }
        Err(e) => {
            let msg = format!("请求 Firebase Identity Toolkit 失败: {e}");
            push_log(&mut logs, "error", &msg);
            json!({ "success": false, "error": msg, "logs": logs })
        }
    }
}

/// Convenience 1-click flow: sendVerificationCode -> signInWithPhoneNumber -> idToken.
pub fn fetch_phone_id_token(web_api_key: &str, phone_number: &str, code: &str) -> Value {
    let mut all_logs: Vec<Value> = Vec::new();
    let step1 = send_phone_verification_code(web_api_key, phone_number);
    if let Some(arr) = step1.get("logs").and_then(Value::as_array) {
        all_logs.extend(arr.iter().cloned());
    }
    if !step1.get("success").and_then(Value::as_bool).unwrap_or(false) {
        return json!({
            "success": false,
            "step": 1,
            "error": step1.get("error").cloned().unwrap_or(json!("Step 1 失败")),
            "logs": all_logs
        });
    }
    let session_info = step1
        .get("sessionInfo")
        .and_then(Value::as_str)
        .unwrap_or("");
    let mut step2 = sign_in_with_phone_number(web_api_key, session_info, code);
    if let Some(arr) = step2.get("logs").and_then(Value::as_array) {
        all_logs.extend(arr.iter().cloned());
    }
    step2["sessionInfo"] = json!(session_info);
    step2["logs"] = Value::Array(all_logs);
    step2
}
