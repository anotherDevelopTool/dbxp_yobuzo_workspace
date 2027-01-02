use dbx_plugin_sdk::{PluginEmitter, PluginError, PluginHandler, RequestContext};
use serde_json::{json, Value};

use crate::aws::{self, AwsLoginManager};
use crate::config::{self, MonitorBoardConfig, SsmTunnelPreset};
use crate::firebase;
use crate::monitor::{
    self, ApiLogsStatsRequest, LambdaOverviewRequest, LogsQueryRequest, MetricQuerySpec,
};
use crate::playground;
use crate::proxy::ProxyManager;
use crate::salesforce;
use crate::scope::{ConnectionScope, ScopeStore};
use crate::ssm::{TunnelManager, TunnelParams};

pub struct DashboardPlugin {
    aws: AwsLoginManager,
    tunnels: TunnelManager,
    proxies: ProxyManager,
    scopes: ScopeStore,
}

impl DashboardPlugin {
    pub fn new() -> Self {
        Self {
            aws: AwsLoginManager::new(),
            tunnels: TunnelManager::new(),
            proxies: ProxyManager::new(),
            scopes: ScopeStore::load(),
        }
    }

    fn scope_from_params(&self, params: &Value) -> Option<ConnectionScope> {
        params
            .get("connectionId")
            .and_then(Value::as_str)
            .and_then(|id| self.scopes.get(id))
    }

    pub fn scope_by_id(&self, id: &str) -> Option<ConnectionScope> {
        self.scopes.get(id)
    }

    pub fn aws_manager(&self) -> &AwsLoginManager {
        &self.aws
    }
}

fn require_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, PluginError> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| PluginError::new(-32602, format!("Missing required parameter: {key}")))
}

impl PluginHandler for DashboardPlugin {
    fn handle(
        &self,
        _context: RequestContext,
        method: &str,
        params: Value,
        emitter: &PluginEmitter,
    ) -> Result<Value, PluginError> {
        match method {
            "connection/test" => {
                let conn = params.get("connection").unwrap_or(&Value::Null);
                let scope = ConnectionScope::from_connection_json(conn);
                if let Some(ref sc) = scope {
                    if !sc.config_path.is_empty() {
                        config::set_custom_config_path(&sc.config_path)?;
                    } else {
                        config::load_config()?;
                    }
                    if !sc.firebase_credentials.is_empty() {
                        if let Err(err) = firebase::validate_credentials(&sc.firebase_credentials) {
                            return Ok(json!({
                                "success": false,
                                "message": err,
                            }));
                        }
                    }
                    if !sc.aws_account_id.is_empty() {
                        let loaded = config::load_config()?;
                        let profiles = self.aws.list_profiles(&loaded.config.presets.aws_profiles);
                        let has_match = profiles
                            .iter()
                            .any(|p| sc.matches_aws_profile(&p.name, p.sso_account_id.as_deref()));
                        if !has_match {
                            return Ok(json!({
                                "success": false,
                                "message": format!("未在 ~/.aws/config 中找到 Account ID 为 {} 的 Profile", sc.aws_account_id)
                            }));
                        }
                    }
                } else {
                    config::load_config()?;
                }
                Ok(json!({
                    "success": true,
                    "message": "Yobuzo 环境配置校验通过"
                }))
            }
            "connection/connect" => {
                let conn = params.get("connection").unwrap_or(&Value::Null);
                if let Some(sc) = self.scopes.upsert_from_connection(conn) {
                    if !sc.config_path.is_empty() {
                        config::set_custom_config_path(&sc.config_path)?;
                    }
                }
                Ok(json!({
                    "success": true,
                    "message": "已连接 Yobuzo 环境"
                }))
            }
            "connection/disconnect" => Ok(json!({
                "success": true,
                "message": "已断开 Yobuzo 环境"
            })),
            "dashboard/connection/scope" => {
                let scope = self.scope_from_params(&params);
                Ok(json!({ "scope": scope }))
            }
            "dashboard/config/get" => {
                let loaded = config::load_config()?;
                Ok(json!({
                    "path": loaded.path.to_string_lossy(),
                    "rawYaml": loaded.raw_yaml,
                    "config": loaded.config,
                }))
            }
            "dashboard/config/save" => {
                let raw_yaml = params
                    .get("rawYaml")
                    .and_then(Value::as_str)
                    .ok_or_else(|| PluginError::new(-32602, "Missing rawYaml"))?;
                let loaded = config::save_raw_config(raw_yaml)?;
                Ok(json!({
                    "path": loaded.path.to_string_lossy(),
                    "rawYaml": loaded.raw_yaml,
                    "config": loaded.config,
                }))
            }
            "dashboard/config/set-path" => {
                let path = params
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let loaded = config::set_custom_config_path(path)?;
                Ok(json!({
                    "path": loaded.path.to_string_lossy(),
                    "rawYaml": loaded.raw_yaml,
                    "config": loaded.config,
                }))
            }
            "dashboard/aws/profiles" => {
                let loaded = config::load_config()?;
                let mut profiles = self.aws.list_profiles(&loaded.config.presets.aws_profiles);
                if let Some(scope) = self.scope_from_params(&params) {
                    profiles.retain(|p| {
                        scope.matches_aws_profile(&p.name, p.sso_account_id.as_deref())
                    });
                }
                Ok(json!({ "profiles": profiles }))
            }
            "dashboard/aws/verify" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                aws::verify_profile_identity(&loaded.config.settings.aws_cli_path, profile)
            }
            "dashboard/aws/login" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                self.aws
                    .start_login(&loaded.config.settings.aws_cli_path, profile, emitter.clone())
            }
            "dashboard/aws/logout" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                aws::logout_profile(&loaded.config.settings.aws_cli_path, profile)
            }
            "dashboard/aws/profile/add" => {
                let add_params: aws::AddAwsProfileParams = serde_json::from_value(params)
                    .map_err(|err| PluginError::new(-32602, format!("Profile 参数无效: {err}")))?;
                let res = aws::add_profile(&add_params)?;
                let label = add_params.label.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(ToString::to_string);
                let description = add_params.description.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(ToString::to_string);
                if label.is_some() || description.is_some() {
                    let preset = config::AwsProfilePreset {
                        name: add_params.name.trim().to_string(),
                        label,
                        region: add_params.region.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(ToString::to_string),
                        color: Some("amber".to_string()),
                        description,
                    };
                    config::upsert_aws_profile_preset(preset)?;
                }
                Ok(res)
            }
            "dashboard/aws/profile/update" => {
                let upd_params: aws::AddAwsProfileParams = serde_json::from_value(params)
                    .map_err(|err| PluginError::new(-32602, format!("Profile 参数无效: {err}")))?;
                let res = aws::update_profile(&upd_params)?;
                let profile_name = upd_params.name.trim();
                let label = upd_params.label.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(ToString::to_string);
                let description = upd_params.description.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(ToString::to_string);
                let region = upd_params.region.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(ToString::to_string);

                let loaded = config::load_config()?;
                let existing = loaded
                    .config
                    .presets
                    .aws_profiles
                    .iter()
                    .find(|p| p.name == profile_name)
                    .cloned();

                if label.is_none() && description.is_none() {
                    if existing.is_some() {
                        config::delete_aws_profile_preset(profile_name)?;
                    }
                } else {
                    let preset = config::AwsProfilePreset {
                        name: profile_name.to_string(),
                        label,
                        region,
                        color: existing
                            .and_then(|p| p.color)
                            .or_else(|| Some("amber".to_string())),
                        description,
                    };
                    config::upsert_aws_profile_preset(preset)?;
                }
                Ok(res)
            }
            "dashboard/aws/profile/delete" => {
                let profile = require_str(&params, "profile")?;
                let res = aws::delete_profile(profile)?;
                let _ = config::delete_aws_profile_preset(profile);
                Ok(res)
            }
            "dashboard/ssm/list" => {
                let loaded = config::load_config()?;
                let mut tunnels = self.tunnels.list(&loaded.config.presets.ssm_tunnels);
                if let Some(scope) = self.scope_from_params(&params) {
                    let allowed_profiles: std::collections::HashSet<String> = self
                        .aws
                        .list_profiles(&loaded.config.presets.aws_profiles)
                        .into_iter()
                        .filter(|p| scope.matches_aws_profile(&p.name, p.sso_account_id.as_deref()))
                        .map(|p| p.name)
                        .collect();
                    tunnels.retain(|t| allowed_profiles.contains(&t.profile));
                }
                Ok(json!({ "tunnels": tunnels }))
            }
            "dashboard/ssm/start" => {
                let loaded = config::load_config()?;
                let tunnel_params: TunnelParams = serde_json::from_value(params).map_err(|err| {
                    PluginError::new(-32602, format!("SSM 参数无效: {err}"))
                })?;
                let info = self.tunnels.start(
                    &loaded.config.settings.aws_cli_path,
                    tunnel_params,
                    emitter.clone(),
                )?;
                Ok(json!({ "tunnel": info }))
            }
            "dashboard/ssm/stop" => {
                let id = require_str(&params, "id")?;
                self.tunnels.stop(id)
            }
            "dashboard/ssm/save-preset" => {
                let preset: SsmTunnelPreset = serde_json::from_value(params).map_err(|err| {
                    PluginError::new(-32602, format!("保存预设参数无效: {err}"))
                })?;
                let loaded = config::upsert_tunnel_preset(preset)?;
                Ok(json!({
                    "path": loaded.path.to_string_lossy(),
                    "rawYaml": loaded.raw_yaml,
                    "config": loaded.config,
                }))
            }
            "dashboard/ssm/delete" => {
                let id = require_str(&params, "id")?;
                self.tunnels.delete(id)?;
                let loaded = config::delete_tunnel_preset(id)?;
                Ok(json!({
                    "deleted": true,
                    "id": id,
                    "path": loaded.path.to_string_lossy(),
                    "rawYaml": loaded.raw_yaml,
                    "config": loaded.config,
                }))
            }
            "dashboard/sf/orgs" => {
                let loaded = config::load_config()?;
                let skip_status = params
                    .get("skipConnectionStatus")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let mut orgs = salesforce::list_orgs(
                    &loaded.config.settings.sf_cli_path,
                    skip_status,
                    &loaded.config.presets.salesforce.pinned_aliases,
                    loaded.config.presets.salesforce.hide_expired_scratch,
                )?;
                if let Some(scope) = self.scope_from_params(&params) {
                    orgs.retain(|o| scope.matches_sf_category(&o.category));
                }
                Ok(json!({ "orgs": orgs }))
            }
            "dashboard/sf/open" => {
                let loaded = config::load_config()?;
                let target = require_str(&params, "target")?;
                let path = params
                    .get("path")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        let d = loaded.config.presets.salesforce.default_open_path.trim();
                        if d.is_empty() { None } else { Some(d) }
                    });
                salesforce::open_org(&loaded.config.settings.sf_cli_path, target, path)
            }
            "dashboard/sf/login" => {
                let loaded = config::load_config()?;
                let alias = params.get("alias").and_then(Value::as_str);
                let instance_url = params.get("instanceUrl").and_then(Value::as_str);
                let set_default = params
                    .get("setDefault")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let set_default_dev_hub = params
                    .get("setDefaultDevHub")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                salesforce::login_org_web(
                    &loaded.config.settings.sf_cli_path,
                    alias,
                    instance_url,
                    set_default,
                    set_default_dev_hub,
                    emitter.clone(),
                )
            }
            "dashboard/sf/display" | "dashboard/sf/refresh" => {
                let loaded = config::load_config()?;
                let target = require_str(&params, "target")?;
                let verbose = params
                    .get("verbose")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                salesforce::display_org(&loaded.config.settings.sf_cli_path, target, verbose)
            }
            "dashboard/sf/alias/set" => {
                let loaded = config::load_config()?;
                let alias = require_str(&params, "alias")?;
                let username = require_str(&params, "username")?;
                salesforce::set_alias(&loaded.config.settings.sf_cli_path, alias, username)
            }
            "dashboard/sf/set-default" => {
                let loaded = config::load_config()?;
                let target = require_str(&params, "target")?;
                salesforce::set_default_org(&loaded.config.settings.sf_cli_path, target)
            }
            "dashboard/sf/set-default-devhub" => {
                let loaded = config::load_config()?;
                let target = require_str(&params, "target")?;
                salesforce::set_default_dev_hub(&loaded.config.settings.sf_cli_path, target)
            }
            "dashboard/sf/delete-scratch" => {
                let loaded = config::load_config()?;
                let target = require_str(&params, "target")?;
                salesforce::delete_scratch_org(&loaded.config.settings.sf_cli_path, target)
            }
            "dashboard/sf/logout" => {
                let loaded = config::load_config()?;
                let target = require_str(&params, "target")?;
                salesforce::logout_org(&loaded.config.settings.sf_cli_path, target)
            }
            "dashboard/firebase/envs" => {
                let fallback = params
                    .get("credentials")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| {
                        self.scope_from_params(&params)
                            .map(|s| s.firebase_credentials)
                    })
                    .unwrap_or_default();
                let raw = firebase::resolve_credentials(&fallback);
                let envs = firebase::list_envs(&raw);
                let preset = config::load_config()
                    .map(|l| l.config.presets.firebase)
                    .unwrap_or_default();
                Ok(json!({
                    "envs": envs,
                    "source": if !preset.credentials_path.trim().is_empty() { "yaml" } else { "connection" },
                    "preset": preset,
                }))
            }
            "dashboard/firebase/phone/send-code" => {
                let loaded_preset = config::load_config()
                    .map(|l| l.config.presets.firebase)
                    .unwrap_or_default();
                let api_key = params
                    .get("webApiKey")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&loaded_preset.web_api_key);
                let phone = require_str(&params, "phoneNumber")?;
                Ok(firebase::send_phone_verification_code(api_key, phone))
            }
            "dashboard/firebase/phone/sign-in" => {
                let loaded_preset = config::load_config()
                    .map(|l| l.config.presets.firebase)
                    .unwrap_or_default();
                let api_key = params
                    .get("webApiKey")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&loaded_preset.web_api_key);
                let session_info = require_str(&params, "sessionInfo")?;
                let code = require_str(&params, "code")?;
                Ok(firebase::sign_in_with_phone_number(api_key, session_info, code))
            }
            "dashboard/firebase/phone/fetch-id-token" => {
                let loaded_preset = config::load_config()
                    .map(|l| l.config.presets.firebase)
                    .unwrap_or_default();
                let api_key = params
                    .get("webApiKey")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&loaded_preset.web_api_key);
                let phone = require_str(&params, "phoneNumber")?;
                let code = require_str(&params, "code")?;
                Ok(firebase::fetch_phone_id_token(api_key, phone, code))
            }
            "dashboard/firebase/token" => {
                let cred_path = require_str(&params, "credentialPath")?;
                let env_name = params.get("envName").and_then(Value::as_str);
                let res = firebase::fetch_access_token(cred_path, env_name);
                if res.get("success").and_then(Value::as_bool).unwrap_or(false) {
                    let token = res
                        .get("accessToken")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let project_id = res
                        .get("projectId")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let expires_at = res
                        .get("expiresAt")
                        .and_then(Value::as_i64)
                        .unwrap_or(0);
                    let resolved_env = env_name.unwrap_or(project_id);
                    firebase::save_cached_token(
                        resolved_env,
                        cred_path,
                        project_id,
                        token,
                        expires_at,
                    );
                }
                Ok(res)
            }
            "dashboard/firebase/send" => {
                let cred_path = params
                    .get("credentialPath")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let env_name = params.get("envName").and_then(Value::as_str);
                let token = params.get("accessToken").and_then(Value::as_str);
                let url = params.get("url").and_then(Value::as_str);
                let payload = params
                    .get("payload")
                    .cloned()
                    .ok_or_else(|| PluginError::new(-32602, "Missing required parameter: payload"))?;
                Ok(firebase::send_fcm_message(
                    cred_path, env_name, token, url, payload,
                ))
            }
            "dashboard/proxy/list" => {
                let proxies = self.proxies.list();
                Ok(json!({ "proxies": proxies }))
            }
            "dashboard/proxy/start" => {
                let loaded = config::load_config()?;
                let proxy_port = params
                    .get("proxyPort")
                    .and_then(Value::as_u64)
                    .and_then(|p| u16::try_from(p).ok())
                    .ok_or_else(|| PluginError::new(-32602, "Missing or invalid proxyPort"))?;
                let tunnel_val = params
                    .get("tunnel")
                    .cloned()
                    .ok_or_else(|| PluginError::new(-32602, "Missing tunnel params"))?;
                let tunnel_params: TunnelParams = serde_json::from_value(tunnel_val)
                    .map_err(|e| PluginError::new(-32602, format!("Invalid tunnel params: {e}")))?;
                let info = self.proxies.start(
                    proxy_port,
                    tunnel_params,
                    loaded.config.settings.aws_cli_path,
                    self.aws.clone(),
                    self.tunnels.clone(),
                    emitter.clone(),
                )?;
                Ok(json!({ "proxy": info }))
            }
            "dashboard/proxy/stop" => {
                let proxy_port = params
                    .get("proxyPort")
                    .and_then(Value::as_u64)
                    .and_then(|p| u16::try_from(p).ok())
                    .ok_or_else(|| PluginError::new(-32602, "Missing or invalid proxyPort"))?;
                self.proxies.stop(proxy_port, &self.tunnels)?;
                Ok(json!({ "stopped": true, "proxyPort": proxy_port }))
            }
            "dashboard/monitor/discover" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                let region = require_str(&params, "region")?;
                monitor::ensure_profile_valid(
                    &self.aws,
                    &loaded.config.presets.aws_profiles,
                    profile,
                )?;
                Ok(monitor::discover_resources(
                    &loaded.config.settings.aws_cli_path,
                    profile,
                    region,
                ))
            }
            "dashboard/monitor/metrics" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                let region = require_str(&params, "region")?;
                monitor::ensure_profile_valid(
                    &self.aws,
                    &loaded.config.presets.aws_profiles,
                    profile,
                )?;
                let hours = params
                    .get("hours")
                    .and_then(Value::as_u64)
                    .unwrap_or(24) as u32;
                let start_time = params.get("startTime").and_then(Value::as_str);
                let end_time = params.get("endTime").and_then(Value::as_str);
                let queries_val = params
                    .get("queries")
                    .cloned()
                    .unwrap_or_else(|| json!([]));
                let queries: Vec<MetricQuerySpec> = serde_json::from_value(queries_val)
                    .map_err(|e| PluginError::new(-32602, format!("Invalid metric queries: {e}")))?;
                Ok(monitor::fetch_cloudwatch_metrics(
                    &loaded.config.settings.aws_cli_path,
                    profile,
                    region,
                    hours,
                    start_time,
                    end_time,
                    queries,
                ))
            }
            "dashboard/monitor/logs" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                let region = require_str(&params, "region")?;
                monitor::ensure_profile_valid(
                    &self.aws,
                    &loaded.config.presets.aws_profiles,
                    profile,
                )?;
                let req: LogsQueryRequest = serde_json::from_value(params.clone())
                    .map_err(|e| PluginError::new(-32602, format!("Invalid logs query params: {e}")))?;
                monitor::query_cloudwatch_logs(
                    &loaded.config.settings.aws_cli_path,
                    profile,
                    region,
                    &req,
                )
            }
            "dashboard/monitor/api-logs" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                let region = require_str(&params, "region")?;
                monitor::ensure_profile_valid(
                    &self.aws,
                    &loaded.config.presets.aws_profiles,
                    profile,
                )?;
                let req: ApiLogsStatsRequest = serde_json::from_value(params.clone())
                    .map_err(|e| PluginError::new(-32602, format!("Invalid api logs params: {e}")))?;
                monitor::analyze_api_logs(
                    &loaded.config.settings.aws_cli_path,
                    profile,
                    region,
                    &req,
                )
            }
            "dashboard/monitor/lambda-overview" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                let region = require_str(&params, "region")?;
                monitor::ensure_profile_valid(
                    &self.aws,
                    &loaded.config.presets.aws_profiles,
                    profile,
                )?;
                let req: LambdaOverviewRequest = serde_json::from_value(params.clone())
                    .map_err(|e| PluginError::new(-32602, format!("Invalid lambda overview params: {e}")))?;
                monitor::analyze_lambda_overview(
                    &loaded.config.settings.aws_cli_path,
                    profile,
                    region,
                    &req,
                )
            }
            "dashboard/monitor/jvm" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                let url = require_str(&params, "url")?;
                monitor::ensure_profile_valid(
                    &self.aws,
                    &loaded.config.presets.aws_profiles,
                    profile,
                )?;
                Ok(monitor::fetch_jvm_metrics(url))
            }
            "dashboard/monitor/public-ip" => Ok(monitor::fetch_public_ip()),
            "dashboard/monitor/api-catalog" => {
                // Prefer Playground's latest dynamically regenerated catalog when present
                if let Some((source, path, routes)) = playground::load_catalog_routes_for_monitor() {
                    return Ok(json!({
                        "source": source,
                        "path": path,
                        "routes": routes,
                    }));
                }
                let loaded = config::load_config()?;
                let raw_path = loaded.config.settings.api_catalog_path.trim();
                if raw_path.is_empty() {
                    return Ok(json!({ "source": "builtin", "routes": Value::Null }));
                }
                match std::fs::read_to_string(raw_path) {
                    Ok(content) => match serde_json::from_str::<Value>(&content) {
                        Ok(val) => {
                            let routes = if val.is_array() {
                                val
                            } else {
                                val.get("routes").cloned().unwrap_or(Value::Null)
                            };
                            Ok(json!({
                                "source": "external",
                                "path": raw_path,
                                "routes": routes,
                            }))
                        }
                        Err(e) => Ok(json!({
                            "source": "builtin",
                            "path": raw_path,
                            "error": format!("Invalid JSON in apiCatalogPath: {e}"),
                            "routes": Value::Null,
                        })),
                    },
                    Err(e) => Ok(json!({
                        "source": "builtin",
                        "path": raw_path,
                        "error": format!("Failed to read apiCatalogPath: {e}"),
                        "routes": Value::Null,
                    })),
                }
            }
            "dashboard/monitor/board/get" => {
                let loaded = config::load_config()?;
                let profile = require_str(&params, "profile")?;
                let board = loaded
                    .config
                    .monitor_boards
                    .get(profile)
                    .cloned()
                    .unwrap_or_default();
                Ok(json!({ "profile": profile, "board": board }))
            }
            "dashboard/monitor/board/save" => {
                let profile = require_str(&params, "profile")?;
                let board_val = params
                    .get("board")
                    .cloned()
                    .ok_or_else(|| PluginError::new(-32602, "Missing required parameter: board"))?;
                let board: MonitorBoardConfig = serde_json::from_value(board_val)
                    .map_err(|e| PluginError::new(-32602, format!("Invalid board config: {e}")))?;
                let loaded = config::save_monitor_board(profile, board)?;
                Ok(json!({
                    "profile": profile,
                    "board": loaded.config.monitor_boards.get(profile),
                    "rawYaml": loaded.raw_yaml,
                    "config": loaded.config,
                }))
            }
            "dashboard/playground/catalog/get" => playground::get_catalog(),
            "dashboard/playground/catalog/route/save" => playground::save_catalog_route(&params),
            "dashboard/playground/paths/get" => playground::get_paths(),
            "dashboard/playground/regenerate" => playground::regenerate(&params),
            "dashboard/playground/proxy" => playground::proxy_request(&params),
            "dashboard/playground/state/get" => playground::get_state(),
            "dashboard/playground/state/save" => playground::save_state(&params),
            "dashboard/locust/env/check" => crate::locust::check_env(),
            "dashboard/locust/env/install" => crate::locust::start_install(&params),
            "dashboard/locust/env/install-status" => crate::locust::get_install_status(),
            "dashboard/locust/scenarios/list" => crate::locust::list_scenarios(),
            "dashboard/locust/scenarios/save" => crate::locust::save_scenario(&params),
            "dashboard/locust/scenarios/delete" => crate::locust::delete_scenario(&params),
            "dashboard/locust/reports/list" => crate::locust::list_reports(),
            "dashboard/locust/reports/delete" => crate::locust::delete_report(&params),
            "dashboard/locust/run/start" => crate::locust::start_run(&params),
            "dashboard/locust/run/stop" => crate::locust::stop_run(),
            "dashboard/locust/run/status" => crate::locust::get_status(),
            "mcp/tools" => Ok(crate::mcp::mcp_tools()),
            "mcp/call" => Ok(crate::mcp::mcp_call(self, &params)),
            _ => Err(PluginError::method_not_found(method)),
        }
    }
}
