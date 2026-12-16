use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::data_dir;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionScope {
    pub connection_id: String,
    pub name: String,
    pub connection_type: String,
    #[serde(default)]
    pub aws_account_id: String,
    #[serde(default)]
    pub aws_profile_filter: String,
    #[serde(default = "default_true")]
    pub include_production: bool,
    #[serde(default = "default_true")]
    pub include_sandbox: bool,
    #[serde(default = "default_true")]
    pub include_scratch: bool,
    #[serde(default = "default_true")]
    pub include_devhub: bool,
    #[serde(default)]
    pub hide_expired: bool,
    #[serde(default)]
    pub firebase_credentials: String,
    #[serde(default)]
    pub config_path: String,
}

fn default_true() -> bool {
    true
}

impl ConnectionScope {
    pub fn from_connection_json(conn: &Value) -> Option<Self> {
        let connection_id = conn
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())?
            .to_string();

        let name = conn
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();

        let connection_type = conn
            .get("plugin_connection_type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();

        // DBX dev-host sends `external_config`; desktop host may send `external_config` or `config`.
        let cfg = conn
            .get("external_config")
            .or_else(|| conn.get("config"))
            .unwrap_or(&Value::Null);

        let get_str = |k: &str| -> String {
            cfg.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let get_bool = |k: &str, default_val: bool| -> bool {
            cfg.get(k).and_then(Value::as_bool).unwrap_or(default_val)
        };

        Some(Self {
            connection_id,
            name,
            connection_type,
            aws_account_id: get_str("aws_account_id"),
            aws_profile_filter: get_str("aws_profile_filter"),
            include_production: get_bool("include_production", true),
            include_sandbox: get_bool("include_sandbox", true),
            include_scratch: get_bool("include_scratch", true),
            include_devhub: get_bool("include_devhub", true),
            hide_expired: get_bool("hide_expired", false),
            firebase_credentials: get_str("firebase_credentials"),
            config_path: get_str("config_path"),
        })
    }

    pub fn matches_aws_profile(&self, profile_name: &str, account_id: Option<&str>) -> bool {
        let acct_filter = self.aws_account_id.trim();
        if !acct_filter.is_empty() && account_id != Some(acct_filter) {
            return false;
        }
        let name_filter = self.aws_profile_filter.trim().to_lowercase();
        if !name_filter.is_empty() && !profile_name.to_lowercase().contains(&name_filter) {
            return false;
        }
        true
    }

    pub fn matches_sf_category(&self, category: &str) -> bool {
        match category {
            "Sandbox" => self.include_sandbox,
            "Scratch" => self.include_scratch,
            "DevHub" => self.include_devhub,
            _ => self.include_production,
        }
    }
}

#[derive(Clone)]
pub struct ScopeStore {
    path: PathBuf,
    scopes: Arc<Mutex<HashMap<String, ConnectionScope>>>,
}

impl ScopeStore {
    pub fn load() -> Self {
        let path = data_dir().join("connection-scopes.json");
        let map = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<HashMap<String, ConnectionScope>>(&s).ok())
            .unwrap_or_default();
        Self {
            path,
            scopes: Arc::new(Mutex::new(map)),
        }
    }

    pub fn upsert_from_connection(&self, conn: &Value) -> Option<ConnectionScope> {
        let scope = ConnectionScope::from_connection_json(conn)?;
        if let Ok(mut guard) = self.scopes.lock() {
            guard.insert(scope.connection_id.clone(), scope.clone());
            if let Some(parent) = self.path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(serialized) = serde_json::to_string_pretty(&*guard) {
                let _ = fs::write(&self.path, serialized);
            }
        }
        Some(scope)
    }

    pub fn get(&self, connection_id: &str) -> Option<ConnectionScope> {
        let trimmed = connection_id.trim();
        if trimmed.is_empty() {
            return None;
        }
        self.scopes
            .lock()
            .ok()
            .and_then(|guard| guard.get(trimmed).cloned())
    }
}
