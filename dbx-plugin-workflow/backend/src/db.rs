use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

pub fn data_dir() -> PathBuf {
    if let Ok(explicit) = std::env::var("DBX_PLUGIN_DATA_DIR") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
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

    base.join("com.dbx.app")
        .join("plugin-data")
        .join("io.dbx.workflow")
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn redact_sensitive(val: &Value) -> Value {
    match val {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                let lower = k.to_lowercase();
                if lower.contains("accesstoken")
                    || lower.contains("access_token")
                    || lower.contains("password")
                    || lower.contains("secret")
                    || lower.contains("private_key")
                    || lower.contains("apikey")
                    || lower.contains("api_key")
                {
                    out.insert(k.clone(), Value::String("***REDACTED***".to_string()));
                } else {
                    out.insert(k.clone(), redact_sensitive(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(redact_sensitive).collect()),
        other => other.clone(),
    }
}

fn summarize_value(val: Option<&Value>) -> Option<String> {
    let v = val?;
    if v.is_null() {
        return None;
    }
    let redacted = redact_sensitive(v);
    let s = match redacted {
        Value::String(s) => s,
        other => serde_json::to_string_pretty(&other).unwrap_or_default(),
    };
    if s.chars().count() > 4000 {
        let truncated: String = s.chars().take(4000).collect();
        Some(format!("{truncated}\n... (truncated)"))
    } else {
        Some(s)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRecord {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: i64,
    pub published: bool,
    pub definition: Value,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunRecord {
    pub run_id: String,
    pub workflow_id: String,
    pub workflow_name: String,
    pub workflow_version: i64,
    pub status: String,
    pub inputs: Value,
    pub summary: Option<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStepLog {
    pub run_id: String,
    pub node_id: String,
    pub status: String,
    pub input_summary: Option<String>,
    pub output_summary: Option<String>,
    pub error_message: Option<String>,
    pub duration_ms: Option<i64>,
    pub started_at: Option<i64>,
    pub updated_at: i64,
}

pub struct WorkflowStore {
    db_path: PathBuf,
    mu: Mutex<()>,
}

impl WorkflowStore {
    pub fn open() -> Result<Self, String> {
        let dir = data_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("创建插件数据目录失败: {e}"))?;
        let db_path = dir.join("workflows.db");
        let store = Self {
            db_path,
            mu: Mutex::new(()),
        };
        store.init_schema()?;
        store.seed_default_if_empty()?;
        Ok(store)
    }

    fn connect(&self) -> Result<Connection, String> {
        let conn = Connection::open(&self.db_path)
            .map_err(|e| format!("打开 SQLite 失败: {e}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| format!("设置 SQLite PRAGMA 失败: {e}"))?;
        Ok(conn)
    }

    fn init_schema(&self) -> Result<(), String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS workflows (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                version INTEGER NOT NULL DEFAULT 1,
                published INTEGER NOT NULL DEFAULT 1,
                definition_json TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS workflow_runs (
                run_id TEXT PRIMARY KEY,
                workflow_id TEXT NOT NULL,
                workflow_name TEXT NOT NULL,
                workflow_version INTEGER NOT NULL,
                definition_snapshot_json TEXT NOT NULL,
                status TEXT NOT NULL,
                inputs_json TEXT,
                summary TEXT,
                started_at INTEGER NOT NULL,
                finished_at INTEGER,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS workflow_step_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                run_id TEXT NOT NULL,
                node_id TEXT NOT NULL,
                status TEXT NOT NULL,
                input_summary TEXT,
                output_summary TEXT,
                error_message TEXT,
                duration_ms INTEGER,
                started_at INTEGER,
                updated_at INTEGER NOT NULL,
                UNIQUE(run_id, node_id)
            );
            CREATE TABLE IF NOT EXISTS plugin_settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );",
        )
        .map_err(|e| format!("初始化表结构失败: {e}"))?;
        Ok(())
    }

    fn seed_default_if_empty(&self) -> Result<(), String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM workflows", [], |r| r.get(0))
            .map_err(|e| format!("查询 workflows 数量失败: {e}"))?;
        if count > 0 {
            return Ok(());
        }

        let now = now_ms();
        let def = json!({
            "inputSchema": {
                "username": { "type": "string", "description": "目标用户邮箱，例如 xu.jingjiang@itforce.co.jp" },
                "envName": { "type": "string", "description": "Firebase 环境（yobuzo-app / yobuzo-plus）" }
            },
            "nodes": [
                {
                    "id": "n1",
                    "type": "mcp_tool",
                    "label": "查询设备 Token",
                    "tool": "dbx_query",
                    "position": { "x": 40, "y": 110 },
                    "config": {
                        "connection_name": "yobuzo_staging",
                        "database": "yobuzo_staging",
                        "sql": "SELECT FIREBASE_TOKEN FROM users WHERE username='{{inputs.username}}'"
                    }
                },
                {
                    "id": "n2",
                    "type": "mcp_tool",
                    "label": "获取通知模板",
                    "tool": "dbx_yobuzo_dashboard__list_firebase_templates",
                    "position": { "x": 300, "y": 110 },
                    "config": {
                        "envName": "{{inputs.envName}}"
                    }
                },
                {
                    "id": "n3",
                    "type": "human_confirm",
                    "label": "人工确认发送",
                    "position": { "x": 560, "y": 110 },
                    "config": {
                        "prompt": "请确认目标环境、通知模板及设备 Token（{{n1.FIREBASE_TOKEN}}）后再发送。",
                        "options": ["确认发送", "取消"]
                    }
                },
                {
                    "id": "n4",
                    "type": "mcp_tool",
                    "label": "发送 FCM 推送",
                    "tool": "dbx_yobuzo_dashboard__send_fcm_message",
                    "position": { "x": 820, "y": 110 },
                    "config": {
                        "envName": "{{inputs.envName}}",
                        "deviceToken": "{{n1.FIREBASE_TOKEN}}"
                    }
                }
            ],
            "edges": [
                { "id": "e1-2", "source": "n1", "target": "n2" },
                { "id": "e2-3", "source": "n2", "target": "n3" },
                { "id": "e3-4", "source": "n3", "sourceHandle": "确认发送", "target": "n4", "label": "确认发送" }
            ]
        });

        conn.execute(
            "INSERT INTO workflows (id, name, description, version, published, definition_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, 1, 1, ?4, ?5, ?5)",
            params![
                "yobuzo-fcm-push",
                "Yobuzo 预约推送工作流",
                "从 MySQL 查询用户 FIREBASE_TOKEN → 拉取对应环境模板 → 人工确认 → 发送 FCM v1 推送。",
                serde_json::to_string(&def).unwrap_or_else(|_| "{}".to_string()),
                now
            ],
        )
        .map_err(|e| format!("写入示例工作流失败: {e}"))?;
        Ok(())
    }

    pub fn list_workflows(&self, only_published: bool) -> Result<Vec<WorkflowRecord>, String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        let sql = if only_published {
            "SELECT id, name, description, version, published, definition_json, created_at, updated_at
             FROM workflows WHERE published = 1 ORDER BY updated_at DESC"
        } else {
            "SELECT id, name, description, version, published, definition_json, created_at, updated_at
             FROM workflows ORDER BY updated_at DESC"
        };
        let mut stmt = conn.prepare(sql).map_err(|e| format!("查询失败: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                let def_str: String = r.get(5)?;
                let def: Value = serde_json::from_str(&def_str).unwrap_or_else(|_| json!({}));
                Ok(WorkflowRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    version: r.get(3)?,
                    published: r.get::<_, i64>(4)? != 0,
                    definition: def,
                    created_at: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            })
            .map_err(|e| format!("读取工作流失败: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("解析工作流失败: {e}"))?);
        }
        Ok(out)
    }

    pub fn get_workflow(&self, id: &str) -> Result<Option<WorkflowRecord>, String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        conn.query_row(
            "SELECT id, name, description, version, published, definition_json, created_at, updated_at
             FROM workflows WHERE id = ?1",
            params![id],
            |r| {
                let def_str: String = r.get(5)?;
                let def: Value = serde_json::from_str(&def_str).unwrap_or_else(|_| json!({}));
                Ok(WorkflowRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    version: r.get(3)?,
                    published: r.get::<_, i64>(4)? != 0,
                    definition: def,
                    created_at: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("读取工作流失败: {e}"))
    }

    pub fn save_workflow(
        &self,
        id: Option<&str>,
        name: &str,
        description: &str,
        published: bool,
        definition: Value,
    ) -> Result<WorkflowRecord, String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        let now = now_ms();
        let wf_id = id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("wf-{}", &Uuid::new_v4().to_string()[..8]));
        let def_str = serde_json::to_string(&definition).unwrap_or_else(|_| "{}".to_string());

        let existing_version: Option<i64> = conn
            .query_row(
                "SELECT version FROM workflows WHERE id = ?1",
                params![&wf_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("检查工作流失败: {e}"))?;

        let version = match existing_version {
            Some(v) => {
                let next_v = v + 1;
                conn.execute(
                    "UPDATE workflows SET name = ?1, description = ?2, version = ?3, published = ?4, definition_json = ?5, updated_at = ?6 WHERE id = ?7",
                    params![name, description, next_v, i64::from(published), &def_str, now, &wf_id],
                )
                .map_err(|e| format!("更新工作流失败: {e}"))?;
                next_v
            }
            None => {
                conn.execute(
                    "INSERT INTO workflows (id, name, description, version, published, definition_json, created_at, updated_at)
                     VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6, ?6)",
                    params![&wf_id, name, description, i64::from(published), &def_str, now],
                )
                .map_err(|e| format!("创建工作流失败: {e}"))?;
                1
            }
        };

        Ok(WorkflowRecord {
            id: wf_id,
            name: name.to_string(),
            description: description.to_string(),
            version,
            published,
            definition,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn delete_workflow(&self, id: &str) -> Result<(), String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        conn.execute("DELETE FROM workflows WHERE id = ?1", params![id])
            .map_err(|e| format!("删除工作流失败: {e}"))?;
        Ok(())
    }

    pub fn start_run(&self, workflow_id: &str, inputs: Value) -> Result<WorkflowRunRecord, String> {
        let wf = self
            .get_workflow(workflow_id)?
            .ok_or_else(|| format!("未找到工作流: {workflow_id}"))?;
        if !wf.published {
            return Err(format!("工作流 `{workflow_id}` 未公开给 MCP"));
        }

        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        let now = now_ms();
        let run_id = format!("run-{}", &Uuid::new_v4().to_string()[..12]);
        let snapshot_str =
            serde_json::to_string(&wf.definition).unwrap_or_else(|_| "{}".to_string());
        let redacted_inputs = redact_sensitive(&inputs);
        let inputs_str =
            serde_json::to_string(&redacted_inputs).unwrap_or_else(|_| "{}".to_string());

        conn.execute(
            "INSERT INTO workflow_runs (run_id, workflow_id, workflow_name, workflow_version, definition_snapshot_json, status, inputs_json, started_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'running', ?6, ?7, ?7)",
            params![
                &run_id,
                &wf.id,
                &wf.name,
                wf.version,
                &snapshot_str,
                &inputs_str,
                now
            ],
        )
        .map_err(|e| format!("创建运行实例失败: {e}"))?;

        if let Some(nodes) = wf.definition.get("nodes").and_then(Value::as_array) {
            for node in nodes {
                if let Some(node_id) = node.get("id").and_then(Value::as_str) {
                    let _ = conn.execute(
                        "INSERT OR IGNORE INTO workflow_step_logs (run_id, node_id, status, updated_at)
                         VALUES (?1, ?2, 'pending', ?3)",
                        params![&run_id, node_id, now],
                    );
                }
            }
        }

        Ok(WorkflowRunRecord {
            run_id,
            workflow_id: wf.id,
            workflow_name: wf.name,
            workflow_version: wf.version,
            status: "running".to_string(),
            inputs: redacted_inputs,
            summary: None,
            started_at: now,
            finished_at: None,
            updated_at: now,
        })
    }

    pub fn report_step(
        &self,
        run_id: &str,
        node_id: &str,
        status: &str,
        input_summary: Option<&Value>,
        output_summary: Option<&Value>,
        error_message: Option<&str>,
        duration_ms: Option<i64>,
    ) -> Result<WorkflowStepLog, String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        let now = now_ms();

        let exists: Option<String> = conn
            .query_row(
                "SELECT status FROM workflow_runs WHERE run_id = ?1",
                params![run_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("查询运行实例失败: {e}"))?;
        if exists.is_none() {
            return Err(format!("未找到运行实例: {run_id}"));
        }

        let in_str = summarize_value(input_summary);
        let out_str = summarize_value(output_summary);
        let started_at = if status == "running" || status == "waiting_confirm" {
            Some(now)
        } else {
            None
        };

        conn.execute(
            "INSERT INTO workflow_step_logs (run_id, node_id, status, input_summary, output_summary, error_message, duration_ms, started_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(run_id, node_id) DO UPDATE SET
               status = excluded.status,
               input_summary = COALESCE(excluded.input_summary, workflow_step_logs.input_summary),
               output_summary = COALESCE(excluded.output_summary, workflow_step_logs.output_summary),
               error_message = excluded.error_message,
               duration_ms = COALESCE(excluded.duration_ms, workflow_step_logs.duration_ms),
               started_at = COALESCE(workflow_step_logs.started_at, excluded.started_at),
               updated_at = excluded.updated_at",
            params![
                run_id,
                node_id,
                status,
                &in_str,
                &out_str,
                error_message,
                duration_ms,
                started_at,
                now
            ],
        )
        .map_err(|e| format!("更新步骤状态失败: {e}"))?;

        conn.execute(
            "UPDATE workflow_runs SET updated_at = ?1 WHERE run_id = ?2",
            params![now, run_id],
        )
        .map_err(|e| format!("刷新运行时间戳失败: {e}"))?;

        Ok(WorkflowStepLog {
            run_id: run_id.to_string(),
            node_id: node_id.to_string(),
            status: status.to_string(),
            input_summary: in_str,
            output_summary: out_str,
            error_message: error_message.map(str::to_string),
            duration_ms,
            started_at,
            updated_at: now,
        })
    }

    pub fn finish_run(
        &self,
        run_id: &str,
        status: &str,
        summary: Option<&str>,
    ) -> Result<(), String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        let now = now_ms();
        let updated = conn
            .execute(
                "UPDATE workflow_runs SET status = ?1, summary = ?2, finished_at = ?3, updated_at = ?3 WHERE run_id = ?4",
                params![status, summary, now, run_id],
            )
            .map_err(|e| format!("结束运行实例失败: {e}"))?;
        if updated == 0 {
            return Err(format!("未找到运行实例: {run_id}"));
        }
        Ok(())
    }

    pub fn list_runs(&self, limit: i64) -> Result<Vec<WorkflowRunRecord>, String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        let stale_cutoff = now_ms() - 15 * 60 * 1000;
        let _ = conn.execute(
            "UPDATE workflow_runs SET status = 'timed_out', finished_at = updated_at
             WHERE status = 'running' AND updated_at < ?1",
            params![stale_cutoff],
        );

        let mut stmt = conn
            .prepare(
                "SELECT run_id, workflow_id, workflow_name, workflow_version, status, inputs_json, summary, started_at, finished_at, updated_at
                 FROM workflow_runs ORDER BY started_at DESC LIMIT ?1",
            )
            .map_err(|e| format!("查询运行列表失败: {e}"))?;
        let rows = stmt
            .query_map(params![limit], |r| {
                let in_str: Option<String> = r.get(5)?;
                let inputs = in_str
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_else(|| json!({}));
                Ok(WorkflowRunRecord {
                    run_id: r.get(0)?,
                    workflow_id: r.get(1)?,
                    workflow_name: r.get(2)?,
                    workflow_version: r.get(3)?,
                    status: r.get(4)?,
                    inputs,
                    summary: r.get(6)?,
                    started_at: r.get(7)?,
                    finished_at: r.get(8)?,
                    updated_at: r.get(9)?,
                })
            })
            .map_err(|e| format!("读取运行列表失败: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("解析运行记录失败: {e}"))?);
        }
        Ok(out)
    }

    pub fn get_run_detail(&self, run_id: &str) -> Result<Option<Value>, String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        let run_opt: Option<(WorkflowRunRecord, Value)> = conn
            .query_row(
                "SELECT run_id, workflow_id, workflow_name, workflow_version, definition_snapshot_json, status, inputs_json, summary, started_at, finished_at, updated_at
                 FROM workflow_runs WHERE run_id = ?1",
                params![run_id],
                |r| {
                    let snap_str: String = r.get(4)?;
                    let snap: Value = serde_json::from_str(&snap_str).unwrap_or_else(|_| json!({}));
                    let in_str: Option<String> = r.get(6)?;
                    let inputs = in_str
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_else(|| json!({}));
                    Ok((
                        WorkflowRunRecord {
                            run_id: r.get(0)?,
                            workflow_id: r.get(1)?,
                            workflow_name: r.get(2)?,
                            workflow_version: r.get(3)?,
                            status: r.get(5)?,
                            inputs,
                            summary: r.get(7)?,
                            started_at: r.get(8)?,
                            finished_at: r.get(9)?,
                            updated_at: r.get(10)?,
                        },
                        snap,
                    ))
                },
            )
            .optional()
            .map_err(|e| format!("读取运行详情失败: {e}"))?;

        let Some((run, snapshot)) = run_opt else {
            return Ok(None);
        };

        let mut stmt = conn
            .prepare(
                "SELECT run_id, node_id, status, input_summary, output_summary, error_message, duration_ms, started_at, updated_at
                 FROM workflow_step_logs WHERE run_id = ?1 ORDER BY id ASC",
            )
            .map_err(|e| format!("查询步骤日志失败: {e}"))?;
        let rows = stmt
            .query_map(params![run_id], |r| {
                Ok(WorkflowStepLog {
                    run_id: r.get(0)?,
                    node_id: r.get(1)?,
                    status: r.get(2)?,
                    input_summary: r.get(3)?,
                    output_summary: r.get(4)?,
                    error_message: r.get(5)?,
                    duration_ms: r.get(6)?,
                    started_at: r.get(7)?,
                    updated_at: r.get(8)?,
                })
            })
            .map_err(|e| format!("读取步骤日志失败: {e}"))?;
        let mut steps = Vec::new();
        for row in rows {
            steps.push(row.map_err(|e| format!("解析步骤日志失败: {e}"))?);
        }

        Ok(Some(json!({
            "run": run,
            "definitionSnapshot": snapshot,
            "steps": steps,
        })))
    }

    pub fn delete_run(&self, run_id: &str) -> Result<(), String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        conn.execute("DELETE FROM workflow_step_logs WHERE run_id = ?1", params![run_id])
            .map_err(|e| format!("删除运行步骤日志失败: {e}"))?;
        conn.execute("DELETE FROM workflow_runs WHERE run_id = ?1", params![run_id])
            .map_err(|e| format!("删除运行记录失败: {e}"))?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        conn.query_row(
            "SELECT value FROM plugin_settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("读取配置失败: {e}"))
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        let now = now_ms();
        conn.execute(
            "INSERT INTO plugin_settings (key, value, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now],
        )
        .map_err(|e| format!("保存配置失败: {e}"))?;
        Ok(())
    }

    pub fn delete_setting(&self, key: &str) -> Result<(), String> {
        let _guard = self.mu.lock().unwrap();
        let conn = self.connect()?;
        conn.execute("DELETE FROM plugin_settings WHERE key = ?1", params![key])
            .map_err(|e| format!("删除配置失败: {e}"))?;
        Ok(())
    }
}
