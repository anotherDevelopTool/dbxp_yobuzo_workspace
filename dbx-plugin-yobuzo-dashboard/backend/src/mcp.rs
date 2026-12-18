use serde_json::{json, Map, Value};

use crate::firebase::{self, FirebaseEnvInfo};
use crate::plugin::DashboardPlugin;
use crate::scope::ConnectionScope;

pub fn mcp_tools() -> Value {
    json!({
        "tools": [
            {
                "name": "list_firebase_envs",
                "description": "列出当前连接配置的所有 Firebase 环境（envName、projectId、app、clientEmail、valid）以及 DBX 本地缓存的 Access Token 状态（hasValidToken、expiresAt）。发送通知前应先调用此工具查看可用环境并向用户确认。",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            },
            {
                "name": "list_firebase_templates",
                "description": "根据 Firebase 环境（envName）列出该环境下可发送的通知列表，以及每条通知的完整 FCM v1 Request JSON 结构（payload）、类型（kind）和关键字段说明（keyHint）。Agent 可据此自动补全最终通知请求。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "envName": {
                            "type": "string",
                            "description": "目标 Firebase 环境名称（从 list_firebase_envs 获取）。不传则返回全部模板。"
                        },
                        "templateId": {
                            "type": "string",
                            "description": "可选：指定模板 ID，仅返回该模板的详细结构。"
                        }
                    },
                    "required": []
                }
            },
            {
                "name": "send_fcm_message",
                "description": "向指定设备发送 Firebase Cloud Messaging (FCM v1) 推送通知。调用前必须已由用户确认目标环境（envName）和设备 token（deviceToken）。此工具不会自动签发 Firebase Access Token；若 DBX 中尚未获取有效 Token 或 Token 已过期，会返回提醒，需请用户打开 DBX 桌面端 → Yobuzo Workspace → Firebase 面板点击「获取 Token」后重试。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "envName": {
                            "type": "string",
                            "description": "用户确认的目标 Firebase 环境名称（如 app、dev）。"
                        },
                        "deviceToken": {
                            "type": "string",
                            "description": "目标设备的 FCM registration token，会自动写入 message.token。"
                        },
                        "templateId": {
                            "type": "string",
                            "description": "可选：模板 ID（来自 list_firebase_templates）。未传 payload 时基于该模板构建请求体。"
                        },
                        "payload": {
                            "type": "object",
                            "description": "完整的 FCM v1 Request JSON 对象（格式为 {\"message\": {...}}）。可由 list_firebase_templates 返回的 payload 模板完善后传入。"
                        },
                        "title": {
                            "type": "string",
                            "description": "可选：覆盖通知标题（message.notification.title）。"
                        },
                        "body": {
                            "type": "string",
                            "description": "可选：覆盖通知正文（message.notification.body）。"
                        },
                        "data": {
                            "type": "object",
                            "description": "可选：合并到 message.data 中的自定义键值对（所有值建议为字符串）。"
                        },
                        "accessToken": {
                            "type": "string",
                            "description": "可选：显式传入的 Firebase OAuth2 Access Token；不传时读取 DBX 缓存的 Token。"
                        }
                    },
                    "required": ["envName", "deviceToken"]
                }
            }
        ]
    })
}

fn tool_ok(result: Value) -> Value {
    let text = serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

fn tool_err(message: impl Into<String>) -> Value {
    json!({
        "content": [{ "type": "text", "text": message.into() }],
        "isError": true
    })
}

fn tool_result_from_fcm(result: Value) -> Value {
    let ok = result
        .get("success")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let text = serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": !ok
    })
}

fn resolve_scope(plugin: &DashboardPlugin, args: &Value, lifecycle: &Value) -> Option<ConnectionScope> {
    let cid = args
        .get("connectionId")
        .and_then(Value::as_str)
        .or_else(|| lifecycle.get("connectionId").and_then(Value::as_str))
        .or_else(|| {
            lifecycle
                .get("connection")
                .and_then(|c| c.get("id"))
                .and_then(Value::as_str)
        })
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(id) = cid {
        if let Some(scope) = plugin.scope_by_id(id) {
            return Some(scope);
        }
    }

    lifecycle
        .get("connection")
        .and_then(ConnectionScope::from_connection_json)
}

fn find_env<'a>(envs: &'a [FirebaseEnvInfo], env_name: &str) -> Option<&'a FirebaseEnvInfo> {
    let target = env_name.trim();
    if target.is_empty() {
        return None;
    }
    envs.iter()
        .find(|e| e.env_name.eq_ignore_ascii_case(target))
        .or_else(|| envs.iter().find(|e| e.project_id.eq_ignore_ascii_case(target)))
        .or_else(|| envs.iter().find(|e| e.id.eq_ignore_ascii_case(target)))
}

fn handle_list_envs(scope: Option<&ConnectionScope>) -> Value {
    let raw = scope
        .map(|s| s.firebase_credentials.as_str())
        .unwrap_or("");
    let envs = firebase::list_envs(raw);
    let items: Vec<Value> = envs
        .into_iter()
        .map(|e| {
            let app = firebase::app_for_env(&e.env_name, &e.project_id);
            let (has_valid_token, expires_at) =
                firebase::token_status_for_env(&e.credential_path, &e.env_name);
            json!({
                "id": e.id,
                "envName": e.env_name,
                "projectId": e.project_id,
                "app": app,
                "clientEmail": e.client_email,
                "valid": e.valid,
                "error": e.error,
                "hasValidToken": has_valid_token,
                "tokenExpiresAt": expires_at,
            })
        })
        .collect();
    tool_ok(json!({ "envs": items }))
}

fn handle_list_templates(scope: Option<&ConnectionScope>, args: &Value) -> Value {
    let template_id = args
        .get("templateId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(tid) = template_id {
        return match firebase::find_template(tid) {
            Some(tpl) => tool_ok(json!({ "templates": [tpl] })),
            None => tool_err(format!("未找到 ID 为 `{tid}` 的通知模板")),
        };
    }

    let env_name = args
        .get("envName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(name) = env_name {
        let raw = scope
            .map(|s| s.firebase_credentials.as_str())
            .unwrap_or("");
        let envs = firebase::list_envs(raw);
        let matched = find_env(&envs, name);
        let (resolved_env, project_id) = match matched {
            Some(e) => (e.env_name.as_str(), e.project_id.as_str()),
            None => (name, name),
        };
        let app = firebase::app_for_env(resolved_env, project_id);
        let templates = firebase::templates_for_app(app);
        return tool_ok(json!({
            "envName": resolved_env,
            "projectId": project_id,
            "app": app,
            "templates": templates,
        }));
    }

    tool_ok(json!({ "templates": firebase::all_templates() }))
}

fn handle_send_fcm(scope: Option<&ConnectionScope>, args: &Value) -> Value {
    let env_name = args
        .get("envName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let Some(env_name) = env_name else {
        return tool_err("缺少必填参数 envName：请先通过 list_firebase_envs 查看环境并与用户确认目标环境。");
    };

    let device_token = args
        .get("deviceToken")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let Some(device_token) = device_token else {
        return tool_err("缺少必填参数 deviceToken：请向用户确认目标设备的 FCM token。");
    };

    let raw = scope
        .map(|s| s.firebase_credentials.as_str())
        .unwrap_or("");
    let envs = firebase::list_envs(raw);
    let Some(env) = find_env(&envs, env_name) else {
        let available: Vec<&str> = envs.iter().map(|e| e.env_name.as_str()).collect();
        return tool_err(format!(
            "未找到名为 `{env_name}` 的 Firebase 环境。当前可用环境：{available:?}"
        ));
    };
    if !env.valid {
        return tool_err(format!(
            "Firebase 环境 `{}` 的证书无效：{}",
            env.env_name,
            env.error.as_deref().unwrap_or("未知错误")
        ));
    }

    let mut payload = if let Some(p) = args.get("payload").filter(|v| v.is_object()) {
        p.clone()
    } else if let Some(tid) = args
        .get("templateId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        match firebase::find_template(tid) {
            Some(tpl) => tpl.payload,
            None => return tool_err(format!("未找到模板 `{tid}`，请先调用 list_firebase_templates 查看可用模板。")),
        }
    } else {
        return tool_err("缺少 payload 或 templateId：请先调用 list_firebase_templates 获取对应环境的请求结构，再传入完整的 payload 或 templateId。");
    };

    if !payload.get("message").is_some_and(Value::is_object) {
        return tool_err("payload 格式不正确，必须包含 `message` 对象（例如 {\"message\": {...}}）。");
    }

    if let Some(msg_obj) = payload.get_mut("message").and_then(Value::as_object_mut) {
        msg_obj.insert("token".to_string(), Value::String(device_token.to_string()));

        let title = args.get("title").and_then(Value::as_str);
        let body = args.get("body").and_then(Value::as_str);
        if title.is_some() || body.is_some() {
            if !msg_obj.get("notification").is_some_and(Value::is_object) {
                msg_obj.insert("notification".to_string(), Value::Object(Map::new()));
            }
            if let Some(notif) = msg_obj.get_mut("notification").and_then(Value::as_object_mut) {
                if let Some(t) = title {
                    notif.insert("title".to_string(), Value::String(t.to_string()));
                }
                if let Some(b) = body {
                    notif.insert("body".to_string(), Value::String(b.to_string()));
                }
            }
        }

        if let Some(extra_data) = args.get("data").and_then(Value::as_object) {
            if !msg_obj.get("data").is_some_and(Value::is_object) {
                msg_obj.insert("data".to_string(), Value::Object(Map::new()));
            }
            if let Some(data_obj) = msg_obj.get_mut("data").and_then(Value::as_object_mut) {
                for (k, v) in extra_data {
                    let val = match v {
                        Value::String(s) => Value::String(s.clone()),
                        other => Value::String(other.to_string()),
                    };
                    data_obj.insert(k.clone(), val);
                }
            }
        }
    }

    let provided_token = args.get("accessToken").and_then(Value::as_str);
    let result = firebase::send_fcm_message_with_options(
        Some(&env.credential_path),
        Some(&env.env_name),
        provided_token,
        None,
        payload,
        false,
    );
    tool_result_from_fcm(result)
}

pub fn mcp_call(plugin: &DashboardPlugin, params: &Value) -> Value {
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
        return tool_err("arguments 必须是 JSON 对象");
    }
    let lifecycle = params
        .get("lifecycle")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let scope = resolve_scope(plugin, &args, &lifecycle);

    match tool {
        "list_firebase_envs" => handle_list_envs(scope.as_ref()),
        "list_firebase_templates" => handle_list_templates(scope.as_ref(), &args),
        "send_fcm_message" => handle_send_fcm(scope.as_ref(), &args),
        _ => tool_err(format!("未知工具: {tool}")),
    }
}
