use std::fs;
use std::path::Path;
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

fn build_https_agent() -> Result<ureq::Agent, String> {
    let connector = native_tls::TlsConnector::new()
        .map_err(|e| format!("初始化 TLS 连接器失败: {e}"))?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(connector))
        .timeout(std::time::Duration::from_secs(20))
        .build())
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
            let msg = format!("FCM 推送返回错误 (HTTP {code}, 耗时 {elapsed_ms}ms): {body_str}");
            push_log(&mut logs, "ERROR", &msg);
            json!({
                "success": false,
                "status": code,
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
