use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use dbx_plugin_sdk::PluginError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const EMBEDDED_DEFAULT_YAML: &str = include_str!("../../dashboard.yaml");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub settings: SettingsConfig,
    #[serde(default)]
    pub layout: LayoutConfig,
    #[serde(default)]
    pub presets: PresetsConfig,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub monitor_boards: BTreeMap<String, MonitorBoardConfig>,
    #[serde(default)]
    pub playground: PlaygroundConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlaygroundConfig {
    #[serde(default)]
    pub script_path: String,
    #[serde(default)]
    pub catalog_path: String,
    #[serde(default)]
    pub paths: PlaygroundPathsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlaygroundPathsConfig {
    #[serde(default)]
    pub server_root: String,
    #[serde(default)]
    pub plus_root: String,
    #[serde(default)]
    pub app_root: String,
    #[serde(default)]
    pub admin_root: String,
    #[serde(default)]
    pub desk_root: String,
    #[serde(default)]
    pub user_root: String,
    #[serde(default)]
    pub aws_root: String,
    #[serde(default)]
    pub sf_root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MonitorBoardConfig {
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default = "default_monitor_hours")]
    pub hours: u32,
    #[serde(default)]
    pub widgets: Vec<MonitorWidgetConfig>,
}

fn default_monitor_hours() -> u32 {
    24
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorWidgetConfig {
    pub id: String,
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default = "default_widget_col_span")]
    pub col_span: u32,
    #[serde(default)]
    pub config: Value,
}

fn default_widget_col_span() -> u32 {
    6
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsConfig {
    #[serde(default = "default_aws_cli")]
    pub aws_cli_path: String,
    #[serde(default = "default_sf_cli")]
    pub sf_cli_path: String,
    #[serde(default)]
    pub api_catalog_path: String,
    #[serde(default = "default_poll_interval")]
    pub aws_poll_interval_sec: u64,
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_aws_cli() -> String {
    "aws".to_string()
}

fn default_sf_cli() -> String {
    "sf".to_string()
}

fn default_poll_interval() -> u64 {
    60
}

fn default_theme() -> String {
    "auto".to_string()
}

impl Default for SettingsConfig {
    fn default() -> Self {
        Self {
            aws_cli_path: default_aws_cli(),
            sf_cli_path: default_sf_cli(),
            api_catalog_path: String::new(),
            aws_poll_interval_sec: default_poll_interval(),
            theme: default_theme(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutConfig {
    #[serde(default = "default_columns")]
    pub columns: u32,
    #[serde(default = "default_gap")]
    pub gap: u32,
    #[serde(default)]
    pub sections: Vec<LayoutSection>,
}

fn default_columns() -> u32 {
    12
}

fn default_gap() -> u32 {
    16
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            columns: default_columns(),
            gap: default_gap(),
            sections: vec![
                LayoutSection {
                    id: "aws-sso".into(),
                    title: "AWS SSO 认证管理".into(),
                    section_type: "aws_sso".into(),
                    col_span: 5,
                    collapsed: false,
                    visible: true,
                },
                LayoutSection {
                    id: "ssm-tunnels".into(),
                    title: "数据库端口转发 (SSM)".into(),
                    section_type: "ssm_tunnels".into(),
                    col_span: 7,
                    collapsed: false,
                    visible: true,
                },
                LayoutSection {
                    id: "sf-orgs".into(),
                    title: "Salesforce 组织管理 (sf)".into(),
                    section_type: "sf_orgs".into(),
                    col_span: 12,
                    collapsed: false,
                    visible: true,
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSection {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub section_type: String,
    #[serde(default = "default_col_span")]
    pub col_span: u32,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default = "default_true")]
    pub visible: bool,
}

fn default_col_span() -> u32 {
    12
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetsConfig {
    #[serde(default)]
    pub aws_profiles: Vec<AwsProfilePreset>,
    #[serde(default)]
    pub ssm_tunnels: Vec<SsmTunnelPreset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ssm_targets: Vec<SsmOptionPreset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ssm_remote_hosts: Vec<SsmOptionPreset>,
    #[serde(default)]
    pub salesforce: SalesforcePreset,
    #[serde(default)]
    pub firebase: FirebasePreset,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirebasePreset {
    #[serde(default)]
    pub credentials_path: String,
    #[serde(default)]
    pub web_api_key: String,
    #[serde(default)]
    pub test_phone: String,
    #[serde(default)]
    pub test_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SsmOptionPreset {
    pub value: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AwsProfilePreset {
    pub name: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SsmTunnelPreset {
    pub id: String,
    pub label: String,
    pub profile: String,
    pub region: String,
    pub target: String,
    #[serde(default)]
    pub remote_host: String,
    pub remote_port: u16,
    pub local_port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_name: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesforcePreset {
    #[serde(default)]
    pub default_open_path: String,
    #[serde(default)]
    pub hide_expired_scratch: bool,
    #[serde(default)]
    pub pinned_aliases: Vec<String>,
    #[serde(default)]
    pub custom_login_urls: Vec<SfLoginUrlPreset>,
    #[serde(default)]
    pub quick_paths: Vec<SfQuickPathPreset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SfLoginUrlPreset {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SfQuickPathPreset {
    pub label: String,
    pub path: String,
}

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("DBX_PLUGIN_DATA_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".dbx-dev")
}

fn custom_path_marker() -> PathBuf {
    data_dir().join("config-path.txt")
}

pub fn resolve_config_path() -> PathBuf {
    if let Ok(custom) = fs::read_to_string(custom_path_marker()) {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    if let Ok(env_path) = std::env::var("DBX_DASHBOARD_CONFIG") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        let project_yaml = cwd.join("dashboard.yaml");
        if project_yaml.exists() {
            return project_yaml;
        }
    }

    let data_yaml = data_dir().join("dashboard.yaml");
    if !data_yaml.exists() {
        if let Some(parent) = data_yaml.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&data_yaml, EMBEDDED_DEFAULT_YAML);
    }
    data_yaml
}

pub struct ConfigLoadResult {
    pub path: PathBuf,
    pub raw_yaml: String,
    pub config: DashboardConfig,
}

pub fn load_config() -> Result<ConfigLoadResult, PluginError> {
    let path = resolve_config_path();
    let raw_yaml = fs::read_to_string(&path).map_err(|err| {
        PluginError::new(
            -32000,
            format!("无法读取配置文件 {}: {err}", path.display()),
        )
    })?;
    let config: DashboardConfig = serde_yaml::from_str(&raw_yaml).map_err(|err| {
        PluginError::new(
            -32602,
            format!("YAML 配置解析失败 ({}): {err}", path.display()),
        )
    })?;
    Ok(ConfigLoadResult {
        path,
        raw_yaml,
        config,
    })
}

pub fn save_raw_config(raw_yaml: &str) -> Result<ConfigLoadResult, PluginError> {
    let config: DashboardConfig = serde_yaml::from_str(raw_yaml)
        .map_err(|err| PluginError::new(-32602, format!("YAML 语法校验失败: {err}")))?;
    let path = resolve_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| PluginError::new(-32000, format!("创建配置目录失败: {err}")))?;
    }
    fs::write(&path, raw_yaml)
        .map_err(|err| PluginError::new(-32000, format!("写入配置文件失败: {err}")))?;
    Ok(ConfigLoadResult {
        path,
        raw_yaml: raw_yaml.to_string(),
        config,
    })
}

pub fn set_custom_config_path(new_path: &str) -> Result<ConfigLoadResult, PluginError> {
    let trimmed = new_path.trim();
    let marker = custom_path_marker();
    if trimmed.is_empty() {
        let _ = fs::remove_file(&marker);
        return load_config();
    }

    let target = Path::new(trimmed);
    if !target.exists() {
        return Err(PluginError::new(
            -32602,
            format!("指定的配置文件不存在: {}", target.display()),
        ));
    }

    // Validate YAML before switching
    let raw = fs::read_to_string(target)
        .map_err(|err| PluginError::new(-32000, format!("读取失败: {err}")))?;
    let _: DashboardConfig = serde_yaml::from_str(&raw)
        .map_err(|err| PluginError::new(-32602, format!("YAML 格式无效: {err}")))?;

    if let Some(parent) = marker.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| PluginError::new(-32000, format!("创建数据目录失败: {err}")))?;
    }
    fs::write(&marker, trimmed)
        .map_err(|err| PluginError::new(-32000, format!("保存配置路径失败: {err}")))?;
    load_config()
}

pub fn upsert_tunnel_preset(preset: SsmTunnelPreset) -> Result<ConfigLoadResult, PluginError> {
    let mut loaded = load_config()?;
    if let Some(existing) = loaded
        .config
        .presets
        .ssm_tunnels
        .iter_mut()
        .find(|item| item.id == preset.id)
    {
        *existing = preset;
    } else {
        loaded.config.presets.ssm_tunnels.push(preset);
    }
    let serialized = serde_yaml::to_string(&loaded.config)
        .map_err(|err| PluginError::new(-32000, format!("序列化 YAML 失败: {err}")))?;
    save_raw_config(&serialized)
}

pub fn delete_tunnel_preset(id: &str) -> Result<ConfigLoadResult, PluginError> {
    let mut loaded = load_config()?;
    let before = loaded.config.presets.ssm_tunnels.len();
    loaded
        .config
        .presets
        .ssm_tunnels
        .retain(|item| item.id != id);
    if loaded.config.presets.ssm_tunnels.len() == before {
        return Ok(loaded);
    }
    let serialized = serde_yaml::to_string(&loaded.config)
        .map_err(|err| PluginError::new(-32000, format!("序列化 YAML 失败: {err}")))?;
    save_raw_config(&serialized)
}

pub fn save_monitor_board(
    profile: &str,
    board: MonitorBoardConfig,
) -> Result<ConfigLoadResult, PluginError> {
    let mut loaded = load_config()?;
    loaded
        .config
        .monitor_boards
        .insert(profile.to_string(), board);
    let serialized = serde_yaml::to_string(&loaded.config)
        .map_err(|err| PluginError::new(-32000, format!("序列化 YAML 失败: {err}")))?;
    save_raw_config(&serialized)
}

pub fn save_playground_config(
    pg: PlaygroundConfig,
) -> Result<ConfigLoadResult, PluginError> {
    let mut loaded = load_config()?;
    loaded.config.playground = pg;
    let serialized = serde_yaml::to_string(&loaded.config)
        .map_err(|err| PluginError::new(-32000, format!("序列化 YAML 失败: {err}")))?;
    save_raw_config(&serialized)
}

pub fn upsert_aws_profile_preset(preset: AwsProfilePreset) -> Result<ConfigLoadResult, PluginError> {
    let mut loaded = load_config()?;
    if let Some(existing) = loaded
        .config
        .presets
        .aws_profiles
        .iter_mut()
        .find(|item| item.name == preset.name)
    {
        *existing = preset;
    } else {
        loaded.config.presets.aws_profiles.push(preset);
    }
    let serialized = serde_yaml::to_string(&loaded.config)
        .map_err(|err| PluginError::new(-32000, format!("序列化 YAML 失败: {err}")))?;
    save_raw_config(&serialized)
}

pub fn delete_aws_profile_preset(name: &str) -> Result<ConfigLoadResult, PluginError> {
    let mut loaded = load_config()?;
    let before = loaded.config.presets.aws_profiles.len();
    loaded
        .config
        .presets
        .aws_profiles
        .retain(|item| item.name != name);
    if loaded.config.presets.aws_profiles.len() == before {
        return Ok(loaded);
    }
    let serialized = serde_yaml::to_string(&loaded.config)
        .map_err(|err| PluginError::new(-32000, format!("序列化 YAML 失败: {err}")))?;
    save_raw_config(&serialized)
}
