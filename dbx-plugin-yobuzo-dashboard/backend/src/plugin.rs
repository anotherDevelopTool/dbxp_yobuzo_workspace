use dbx_plugin_sdk::{PluginEmitter, PluginError, PluginHandler, RequestContext};
use serde_json::{json, Value};

use crate::aws::{self, AwsLoginManager};
use crate::config::{self, SsmTunnelPreset};
use crate::salesforce;
use crate::ssm::{TunnelManager, TunnelParams};

pub struct DashboardPlugin {
    aws: AwsLoginManager,
    tunnels: TunnelManager,
}

impl DashboardPlugin {
    pub fn new() -> Self {
        Self {
            aws: AwsLoginManager::new(),
            tunnels: TunnelManager::new(),
        }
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
                let config_path = params
                    .get("connection")
                    .and_then(|c| c.get("config"))
                    .and_then(|cfg| cfg.get("config_path"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(p) = config_path {
                    config::set_custom_config_path(p)?;
                } else {
                    config::load_config()?;
                }
                Ok(json!({
                    "success": true,
                    "message": "Yobuzo 环境配置校验通过"
                }))
            }
            "connection/connect" => {
                let config_path = params
                    .get("connection")
                    .and_then(|c| c.get("config"))
                    .and_then(|cfg| cfg.get("config_path"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(p) = config_path {
                    config::set_custom_config_path(p)?;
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
                let profiles = self.aws.list_profiles(&loaded.config.presets.aws_profiles);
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
            "dashboard/ssm/list" => {
                let loaded = config::load_config()?;
                let tunnels = self.tunnels.list(&loaded.config.presets.ssm_tunnels);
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
                let orgs = salesforce::list_orgs(
                    &loaded.config.settings.sf_cli_path,
                    skip_status,
                    &loaded.config.presets.salesforce.pinned_aliases,
                    loaded.config.presets.salesforce.hide_expired_scratch,
                )?;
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
            _ => Err(PluginError::method_not_found(method)),
        }
    }
}
