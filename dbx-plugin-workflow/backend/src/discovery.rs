use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredMcpTool {
    pub name: String,
    pub category: String,
    pub source_plugin: String,
    pub access: String,
    pub description: String,
    pub input_schema: Value,
}

fn dbx_plugins_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    #[cfg(target_os = "macos")]
    let base = std::env::var("HOME")
        .map(|h| PathBuf::from(h).join("Library/Application Support"))
        .unwrap_or_else(|_| PathBuf::from("."));
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let base = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|_| PathBuf::from("."));

    base.join("com.dbx.app").join("plugins")
}

fn antigravity_dbx_cache_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let home = std::env::var("USERPROFILE").ok();
    #[cfg(not(target_os = "windows"))]
    let home = std::env::var("HOME").ok();
    home.map(|h| PathBuf::from(h).join(".gemini").join("antigravity").join("mcp").join("dbx"))
}

fn load_cached_schemas() -> HashMap<String, (String, Value)> {
    let mut map = HashMap::new();
    let Some(dir) = antigravity_dbx_cache_dir() else {
        return map;
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return map;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                if let Some(name) = v.get("name").and_then(Value::as_str) {
                    let desc = v
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let schema = v
                        .get("parameters")
                        .cloned()
                        .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
                    map.insert(name.to_string(), (desc, schema));
                }
            }
        }
    }
    map
}

fn builtin_dbx_tools(cached: &HashMap<String, (String, Value)>) -> Vec<DiscoveredMcpTool> {
    let presets = [
        ("dbx_list_connections", "read", "列出 DBX 中配置的数据库连接", json!({"type":"object","properties":{}})),
        ("dbx_list_databases", "read", "列出指定连接下的数据库列表", json!({"type":"object","properties":{"connection_name":{"type":"string"}}})),
        ("dbx_list_tables", "read", "列出指定数据库中的表与视图", json!({"type":"object","properties":{"connection_name":{"type":"string"},"database":{"type":"string"}}})),
        ("dbx_describe_table", "read", "查看指定表的字段、类型与索引", json!({"type":"object","properties":{"connection_name":{"type":"string"},"database":{"type":"string"},"table":{"type":"string"}},"required":["table"]})),
        ("dbx_query", "read", "执行单条只读 SQL 查询（SELECT / SHOW / DESCRIBE）", json!({"type":"object","properties":{"connection_name":{"type":"string"},"database":{"type":"string"},"sql":{"type":"string"}},"required":["sql"]})),
        ("dbx_execute_query", "write", "执行支持写入或事务的 SQL 语句", json!({"type":"object","properties":{"connection_name":{"type":"string"},"database":{"type":"string"},"sql":{"type":"string"}},"required":["sql"]})),
    ];

    presets
        .into_iter()
        .map(|(name, access, fallback_desc, fallback_schema)| {
            let (desc, schema) = cached
                .get(name)
                .cloned()
                .unwrap_or_else(|| (fallback_desc.to_string(), fallback_schema));
            DiscoveredMcpTool {
                name: name.to_string(),
                category: "DBX 数据库".to_string(),
                source_plugin: "dbx-core".to_string(),
                access: access.to_string(),
                description: desc,
                input_schema: schema,
            }
        })
        .collect()
}

pub fn discover_available_tools() -> Vec<DiscoveredMcpTool> {
    let cached = load_cached_schemas();
    let mut tools = builtin_dbx_tools(&cached);

    let plugins_dir = dbx_plugins_dir();
    let Ok(plugin_dirs) = fs::read_dir(&plugins_dir) else {
        return tools;
    };

    for p_entry in plugin_dirs.flatten() {
        let plugin_path = p_entry.path();
        if !plugin_path.is_dir() {
            continue;
        }
        let versions_dir = plugin_path.join("versions");
        let Ok(ver_entries) = fs::read_dir(&versions_dir) else {
            continue;
        };
        let mut latest_manifest: Option<PathBuf> = None;
        for v_entry in ver_entries.flatten() {
            let m = v_entry.path().join("manifest.json");
            if m.is_file() {
                latest_manifest = Some(m);
            }
        }
        let Some(manifest_path) = latest_manifest else {
            continue;
        };
        let Ok(raw) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };

        let plugin_id = manifest
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if plugin_id.is_empty() || plugin_id == "io.dbx.workflow" {
            continue;
        }
        let plugin_name = manifest
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&plugin_id)
            .to_string();
        let prefix = plugin_id
            .rsplit('.')
            .next()
            .unwrap_or(&plugin_id)
            .replace('-', "_");

        let Some(contributions) = manifest.get("contributions").and_then(Value::as_array) else {
            continue;
        };
        for contrib in contributions {
            if contrib.get("type").and_then(Value::as_str) != Some("mcp") {
                continue;
            }
            if !contrib
                .get("external_tools")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                continue;
            }
            let Some(tool_map) = contrib.get("tools").and_then(Value::as_object) else {
                continue;
            };
            for (tool_key, meta) in tool_map {
                let full_name = format!("dbx_{prefix}__{tool_key}");
                let access = meta
                    .get("access")
                    .and_then(Value::as_str)
                    .unwrap_or("read")
                    .to_string();
                let (desc, schema) = cached.get(&full_name).cloned().unwrap_or_else(|| {
                    (
                        format!("[{plugin_name}] {tool_key}"),
                        json!({"type": "object", "properties": {}}),
                    )
                });
                tools.push(DiscoveredMcpTool {
                    name: full_name,
                    category: plugin_name.clone(),
                    source_plugin: plugin_id.clone(),
                    access,
                    description: desc,
                    input_schema: schema,
                });
            }
        }
    }

    tools
}
