use serde_json::{json, Map, Value};

use crate::aws_api;
use crate::firebase::{self, FirebaseEnvInfo};
use crate::plugin::DashboardPlugin;
use crate::scope::ConnectionScope;
use crate::sf_api;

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
            },
            {
                "name": "list_aws_profiles",
                "description": "列出当前 DBX 连接允许范围内的 AWS SSO Profile 及其状态（valid/expired/unknown）、Region、Account ID 与剩余有效分钟数。调用 call_aws 前建议先调用此工具确认目标 Profile。",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            },
            {
                "name": "call_aws",
                "description": "在当前 DBX 连接允许的 AWS Profile 范围内执行只读 AWS CLI 命令（移植自 awslabs.aws_api_mcp_server，强制开启只读与敏感操作黑名单）。\n安全规则：\n1) 命令必须以 `aws <service> <operation>` 开头，严禁管道 |、重定向 >/<、命令替换 $()、变量展开、换行符或任何 Shell 操作符；\n2) 禁止在 cli_command 中传入 `--profile`（须通过 `profile` 参数指定，且受 DBX 连接的 aws_account_id / aws_profile_filter 限制）；\n3) 禁止 `file://` / `fileb://` 本机文件引用；\n4) 默认拒绝一切写操作及敏感读取（secretsmanager get-secret-value、ssm get-parameter*、kms decrypt、sts assume-role 等），并自动加载 ~/.aws/aws-api-mcp/mcp-security-policy.json 中的额外 denyList；\n5) 支持单条字符串或最多 20 条字符串数组批量执行。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "cli_command": {
                            "oneOf": [
                                { "type": "string" },
                                { "type": "array", "items": { "type": "string" } }
                            ],
                            "description": "单条或最多 20 条完整的只读 AWS CLI 命令（必须以 `aws ` 开头，不包含 `--profile`）。"
                        },
                        "profile": {
                            "type": "string",
                            "description": "可选：目标 AWS Profile 名称（从 list_aws_profiles 获取）。若允许范围内仅有 1 个 Profile 可省略。"
                        },
                        "region": {
                            "type": "string",
                            "description": "可选：覆盖默认 AWS Region（默认使用该 Profile 配置的 Region，否则 ap-northeast-1）。"
                        },
                        "max_results": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 1000,
                            "description": "可选：限制返回条数（自动附加 `--max-items`，适用于非 s3 服务）。"
                        }
                    },
                    "required": ["cli_command"]
                }
            },
            {
                "name": "list_sf_orgs",
                "description": "列出当前 DBX 连接允许范围内的 Salesforce Org（alias、username、orgId、instanceUrl、category、connectedStatus、expirationDate）。调用 call_sf 前建议先调用此工具确认目标 Org。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "skipConnectionStatus": {
                            "type": "boolean",
                            "description": "可选：是否跳过在线连接状态检查（默认 true，响应更快）。"
                        }
                    },
                    "required": []
                }
            },
            {
                "name": "call_sf",
                "description": "在当前 DBX 连接允许的 Salesforce Org 范围内执行只读 `sf` CLI 命令（Fail-Closed 白名单 + 防泄露拦截）。\n安全规则：\n1) 仅放行只读命令（如 `sf data query`、`sf data get record`、`sf data search`、`sf sobject describe`、`sf sobject list`、`sf org list*`、`sf org display`、`sf apex list log`/`get log`/`get test`、`sf alias list`、`sf config list`/`get`、`sf version`、`sf plugins`）；\n2) 禁止写操作与登录/登出/部署命令；\n3) 禁止在 cli_command 中传入 `--target-org`/`-o`/`--target-dev-hub`/`-v`（须通过 `target_org` 参数指定，且受 DBX 连接的 Org 类型过滤限制）；\n4) 禁止 `sf org display --verbose`（防泄露 SFDX Auth URL / Access Token）及任何 `--file`/`--output-dir`/`--output-file` 本机文件参数；\n5) 严禁 Shell 操作符及 cmd.exe `%`/`^` 展开；\n6) 支持单条字符串或最多 20 条字符串数组批量执行，自动附加 `--json`。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "cli_command": {
                            "oneOf": [
                                { "type": "string" },
                                { "type": "array", "items": { "type": "string" } }
                            ],
                            "description": "单条或最多 20 条完整的只读 `sf` CLI 命令（必须以 `sf ` 开头，不包含 `--target-org`）。"
                        },
                        "target_org": {
                            "type": "string",
                            "description": "可选：目标 Salesforce Org 的 alias 或 username（从 list_sf_orgs 获取）。若允许范围内仅有 1 个 Org 或命令无需 Org 可省略。"
                        }
                    },
                    "required": ["cli_command"]
                }
            },
            {
                "name": "search_api_catalog",
                "description": "在搜索 Yobuzo 代码库前优先调用此工具。从 API Playground 维护的 api-catalog.json 中按关键词、App、MySQL 表名、Salesforce SObject 或读写属性检索相关 API，返回路由概要、Handler 文件路径、读写表与 SF 对象列表。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": {
                            "type": "string",
                            "description": "空格分隔的多词检索关键字（匹配 path / summary / operationId / handlerFile / 表名 / SObject）。"
                        },
                        "app": {
                            "type": "string",
                            "description": "可选：按端过滤（如 YOBUZO_ADMIN、YOBUZO_USER、YOBUZO_PLUS、YOBUZO_DESK、YOBUZO_APP、YOBUZO_AWS、YOBUZO_SF）。"
                        },
                        "table": {
                            "type": "string",
                            "description": "可选：按 MySQL 表名反查相关 API。"
                        },
                        "sobject": {
                            "type": "string",
                            "description": "可选：按 Salesforce 对象名（如 Contact、Account）反查相关 API。"
                        },
                        "mutatesData": {
                            "type": "boolean",
                            "description": "可选：true 仅看写操作，false 仅看只读接口。"
                        },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 80,
                            "description": "返回最大条数（默认 20）。"
                        }
                    },
                    "required": []
                }
            },
            {
                "name": "get_api_detail",
                "description": "根据 1~5 个 API 的 id 或 path（或 'METHOD /path'）提取完整信息：后端 Handler/Action/SQL/SOQL/Lambda/前端调用处、OpenAPI Request/Response Schema 以及 Playground 中保存的 savedPayload（测试环境明文，不脱敏）。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "ids": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "API route id 列表（最多 5 条）。"
                        },
                        "paths": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "API path 或 'METHOD /path' 列表（最多 5 条）。"
                        },
                        "include": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "可选：按需提取的模块，如 [\"handler\", \"callers\", \"schema\", \"savedPayload\"]；不传则返回全部。"
                        }
                    },
                    "required": []
                }
            },
            {
                "name": "get_playground_state",
                "description": "只读查看 API Playground 当前配置的目标环境（envId、baseUrl）、各 App Scope 的多用户登录会话列表（activeProfileId、authProfiles，最多 10 个/Scope）、Context 变量（测试环境明文，含同名多值列表与 hasToken 状态）以及收藏/最近成功的 API。",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            },
            {
                "name": "run_playground_apis",
                "description": "按顺序自动运行 1~10 个指定 API（仅允许测试环境 127.0.0.1 / localhost / *.yobuzo-staging.jp，返回明文不脱敏）。\n内置护栏：\n1) 若未配置 baseUrl 返回 ENV_REQUIRED，提示让用户选择环境；\n2) 若缺少 Path 或必填参数返回 PARAMS_REQUIRED，提示让用户选择/补充；\n3) 支持多用户会话池：全局或单步传 asUser（匹配 id/label/accountKey），未传则默认使用该 Scope 当前激活的登录用户；无 Token 返回 TOKEN_REQUIRED，指定用户不存在返回 USER_PROFILE_NOT_FOUND，401/403 返回 TOKEN_EXPIRED；\n4) 写操作默认需 allowWrite=true，否则返回 WRITE_CONFIRM_REQUIRED 及请求预览；\n5) 响应中的 Base64 图片/文件字段自动替换为大小占位符且不入上下文；\n6) 响应数组默认仅保留第 1 条详情 + total/omitted 件数（在 extract 执行后裁剪）。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "baseUrl": {
                            "type": "string",
                            "description": "可选：覆盖 Playground 当前目标测试环境 URL。"
                        },
                        "scope": {
                            "type": "string",
                            "description": "可选：强制指定 Context Scope（默认按 API 所属 App 自动推断）。"
                        },
                        "asUser": {
                            "type": "string",
                            "description": "可选：整批步骤默认使用的登录用户（按 id、label 或 accountKey 匹配 authProfilesByScope）。"
                        },
                        "steps": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "api": { "type": "string", "description": "route id、path 或 'METHOD /path'（与 parallel 二选一）。" },
                                    "scope": { "type": "string", "description": "可选：覆盖本步骤使用的 Context/Auth Scope（如 YOBUZO_USER / YOBUZO_PLUS）。" },
                                    "asUser": { "type": "string", "description": "可选：覆盖本步骤使用的登录用户（支持单次编排跨用户调用，如乘客A下单→司机B接单）。" },
                                    "saveAsLabel": { "type": "string", "description": "可选：登录步骤配合 persistContext=true 时，将该用户会话命名并保存到多用户会话池。" },
                                    "delayBeforeMs": { "type": "integer", "description": "可选：执行本步前等待毫秒数（上限 120000ms，dryRun 时跳过）。" },
                                    "pollUntil": { "type": "object", "description": "可选：条件轮询：{ expect: {...}, intervalMs: 2000, timeoutMs: 30000 }；持续重试直到 expect 成立或超时。" },
                                    "parallel": { "type": "array", "items": { "type": "object" }, "description": "可选：并发执行组（最多 5 个子请求，如 2 个司机同时抢单测试竞态）。" },
                                    "params": { "type": "object", "description": "显式覆盖的 path/query 参数（支持 {{var}}、{{now+2d 09:00:00}}、{{date+2d}}、{{uuid}}）。" },
                                    "headers": { "type": "object", "description": "显式覆盖的请求头" },
                                    "body": { "description": "显式覆盖的请求体（对象或字符串，支持 {{var}}、{{now+2d 09:00:00}}、{{uuid}} 模板变量）。" },
                                    "extract": { "type": "object", "description": "从原始完整响应提取变量给后续步骤：{ 变量名: 'dot.path[0].field' }" },
                                    "expect": { "type": "object", "description": "业务断言：{ 'status': '1', 'data.id': { '$exists': true } }；支持 $eq/$ne/$in/$contains/$exists。" },
                                    "useSavedPayload": { "type": "boolean", "description": "是否复用 Playground 已保存的请求参数（默认 true）" }
                                }
                            },
                            "description": "有序执行的 API 步骤列表（1~10 步）。"
                        },
                        "finallySteps": {
                            "type": "array",
                            "items": { "type": "object" },
                            "description": "可选：清理步骤列表（0~5 步，格式同 steps）；无论主步骤成功或失败都会执行（如取消测试订单）。"
                        },
                        "dryRun": { "type": "boolean", "description": "仅预检并预览最终请求，不真实发送（默认 false）。" },
                        "allowWrite": { "type": "boolean", "description": "允许执行写操作（默认 false）。" },
                        "persistContext": { "type": "boolean", "description": "是否将本步提取的变量写回 Playground Context（默认 false）。" },
                        "stopOnError": { "type": "boolean", "description": "遇到非 2xx 是否立即终止（默认 true）。" },
                        "fullArrays": { "type": "boolean", "description": "是否返回完整数组而非仅第 1 条 + 件数（默认 false）。" }
                    },
                    "required": ["steps"]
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
    let fallback = scope
        .map(|s| s.firebase_credentials.as_str())
        .unwrap_or("");
    let raw = firebase::resolve_credentials(fallback);
    let envs = firebase::list_envs(&raw);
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

    let fallback = scope
        .map(|s| s.firebase_credentials.as_str())
        .unwrap_or("");
    let raw = firebase::resolve_credentials(fallback);
    let envs = firebase::list_envs(&raw);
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

fn handle_list_aws_profiles(plugin: &DashboardPlugin, scope: Option<&ConnectionScope>) -> Value {
    match aws_api::list_allowed_profiles(plugin.aws_manager(), scope) {
        Ok(profiles) => tool_ok(json!({ "profiles": profiles })),
        Err(err) => tool_err(err),
    }
}

fn handle_call_aws(
    plugin: &DashboardPlugin,
    scope: Option<&ConnectionScope>,
    args: &Value,
) -> Value {
    let commands: Vec<String> = match args.get("cli_command") {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(arr)) => {
            let mut list = Vec::with_capacity(arr.len());
            for item in arr {
                let Some(s) = item.as_str() else {
                    return tool_err("cli_command 数组中的每一项都必须是字符串");
                };
                list.push(s.to_string());
            }
            list
        }
        _ => return tool_err("缺少必填参数 cli_command（支持字符串或字符串数组）"),
    };

    let profile = args.get("profile").and_then(Value::as_str);
    let region = args.get("region").and_then(Value::as_str);
    let max_results = args.get("max_results").and_then(Value::as_u64);

    match aws_api::execute_batch(
        plugin.aws_manager(),
        scope,
        &commands,
        profile,
        region,
        max_results,
    ) {
        Ok(results) => {
            let all_failed = !results.is_empty() && results.iter().all(|r| r.error.is_some());
            let payload = json!({ "results": results });
            if all_failed {
                let text = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": true
                })
            } else {
                tool_ok(payload)
            }
        }
        Err(err) => tool_err(err),
    }
}

fn handle_list_sf_orgs(scope: Option<&ConnectionScope>, args: &Value) -> Value {
    let skip_status = args
        .get("skipConnectionStatus")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    match sf_api::list_allowed_orgs(scope, skip_status) {
        Ok(orgs) => tool_ok(json!({ "orgs": orgs })),
        Err(err) => tool_err(err),
    }
}

fn handle_call_sf(scope: Option<&ConnectionScope>, args: &Value) -> Value {
    let commands: Vec<String> = match args.get("cli_command") {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(arr)) => {
            let mut list = Vec::with_capacity(arr.len());
            for item in arr {
                let Some(s) = item.as_str() else {
                    return tool_err("cli_command 数组中的每一项都必须是字符串");
                };
                list.push(s.to_string());
            }
            list
        }
        _ => return tool_err("缺少必填参数 cli_command（支持字符串或字符串数组）"),
    };

    let target_org = args.get("target_org").and_then(Value::as_str);

    match sf_api::execute_batch(scope, &commands, target_org) {
        Ok(results) => {
            let all_failed = !results.is_empty() && results.iter().all(|r| r.error.is_some());
            let payload = json!({ "results": results });
            if all_failed {
                let text = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": true
                })
            } else {
                tool_ok(payload)
            }
        }
        Err(err) => tool_err(err),
    }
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
        "list_aws_profiles" => handle_list_aws_profiles(plugin, scope.as_ref()),
        "call_aws" => handle_call_aws(plugin, scope.as_ref(), &args),
        "list_sf_orgs" => handle_list_sf_orgs(scope.as_ref(), &args),
        "call_sf" => handle_call_sf(scope.as_ref(), &args),
        "search_api_catalog" => match crate::playground_mcp::search_api_catalog(&args) {
            Ok(v) => tool_ok(v),
            Err(e) => tool_err(e),
        },
        "get_api_detail" => match crate::playground_mcp::get_api_detail(&args) {
            Ok(v) => tool_ok(v),
            Err(e) => tool_err(e),
        },
        "get_playground_state" => match crate::playground_mcp::get_playground_state() {
            Ok(v) => tool_ok(v),
            Err(e) => tool_err(e),
        },
        "run_playground_apis" => match crate::playground_mcp::run_playground_apis(&args) {
            Ok(v) => tool_ok(v),
            Err(e) => tool_err(e),
        },
        _ => tool_err(format!("未知工具: {tool}")),
    }
}
