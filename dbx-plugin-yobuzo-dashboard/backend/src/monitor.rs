use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

use chrono::{Duration as ChronoDuration, Utc};
use dbx_plugin_sdk::PluginError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::aws::AwsLoginManager;
use crate::config::AwsProfilePreset;
use crate::process_util::hidden_command;

/// Strict auth guard: verifies the requested profile currently has a valid SSO session.
/// Monitor RPCs MUST only operate under the explicitly selected authenticated profile.
pub fn ensure_profile_valid(
    aws_manager: &AwsLoginManager,
    presets: &[AwsProfilePreset],
    profile: &str,
) -> Result<(), PluginError> {
    let profiles = aws_manager.list_profiles(presets);
    let found = profiles
        .iter()
        .find(|p| p.name == profile)
        .ok_or_else(|| {
            PluginError::new(
                -32001,
                format!("AUTH_EXPIRED: 未找到指定的 AWS Profile: {profile}"),
            )
        })?;
    if found.status != "valid" {
        return Err(PluginError::new(
            -32001,
            format!(
                "AUTH_EXPIRED: Profile '{}' 当前状态为 '{}'，请先在 AWS SSO 认证管理中完成认证",
                profile, found.status
            ),
        ));
    }
    Ok(())
}

/// Hardcoded allowlist of strictly read-only AWS CLI (service, action) pairs
/// permitted inside the monitor module. Any command outside this allowlist is
/// unconditionally rejected BEFORE spawning a process.
const READONLY_AWS_ALLOWLIST: &[(&str, &str)] = &[
    ("ecs", "list-clusters"),
    ("ecs", "list-services"),
    ("ecs", "describe-services"),
    ("rds", "describe-db-instances"),
    ("ec2", "describe-instances"),
    ("logs", "describe-log-groups"),
    ("logs", "filter-log-events"),
    ("logs", "start-query"),
    ("logs", "get-query-results"),
    ("cloudwatch", "get-metric-statistics"),
    ("cloudwatch", "get-metric-data"),
];

const FORBIDDEN_MUTATING_PREFIXES: &[&str] = &[
    "create-",
    "delete-",
    "update-",
    "put-",
    "modify-",
    "stop-",
    "terminate-",
    "reboot-",
    "run-",
    "register-",
    "deregister-",
    "attach-",
    "detach-",
    "tag-",
    "untag-",
    "associate-",
    "disassociate-",
    "revoke-",
    "authorize-",
    "restore-",
    "copy-",
    "apply-",
    "cancel-",
];

/// Hard read-only defense enforced before every AWS CLI invocation in monitor.rs.
pub fn validate_readonly_aws_command(args: &[&str]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("READONLY_GUARD_BLOCKED: AWS 命令参数不足，已拒绝执行".into());
    }
    let service = args[0].trim();
    let action = args[1].trim();

    if FORBIDDEN_MUTATING_PREFIXES
        .iter()
        .any(|prefix| action.starts_with(prefix))
    {
        return Err(format!(
            "READONLY_GUARD_BLOCKED: 禁止执行写/变更操作 '{service} {action}'（监控模块仅允许只读查询）"
        ));
    }

    let allowed = READONLY_AWS_ALLOWLIST
        .iter()
        .any(|(s, a)| *s == service && *a == action);
    if !allowed {
        return Err(format!(
            "READONLY_GUARD_BLOCKED: 命令 '{service} {action}' 不在只读白名单中，已拦截"
        ));
    }
    Ok(())
}

fn run_aws_json(aws_cli: &str, args: &[&str]) -> Result<Value, String> {
    validate_readonly_aws_command(args)?;
    let mut cmd = hidden_command(aws_cli);
    cmd.args(args).args(["--output", "json"]);
    let output = cmd
        .output()
        .map_err(|err| format!("执行 AWS CLI 失败 ({aws_cli}): {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(msg);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(trimmed).map_err(|err| format!("解析 AWS JSON 输出失败: {err}"))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcsServiceItem {
    pub cluster: String,
    pub service_name: String,
    pub service_arn: String,
    pub status: String,
    pub launch_type: String,
    pub desired_count: i64,
    pub running_count: i64,
    pub task_definition: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RdsInstanceItem {
    pub identifier: String,
    pub status: String,
    pub instance_class: String,
    pub engine: String,
    pub engine_version: String,
    pub multi_az: bool,
    pub allocated_storage: i64,
    pub storage_type: String,
    pub log_exports: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ec2InstanceItem {
    pub instance_id: String,
    pub name: String,
    pub state: String,
    pub instance_type: String,
    pub private_ip: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogGroupItem {
    pub name: String,
    pub stored_bytes: i64,
    pub retention_days: Option<i64>,
}

/// Auto-discover ECS services, RDS instances, EC2 instances, and CloudWatch Log Groups
/// strictly scoped to `profile` and `region`.
pub fn discover_resources(aws_cli: &str, profile: &str, region: &str) -> Value {
    let mut errors: HashMap<String, String> = HashMap::new();

    let (ecs_res, rds_res, ec2_res, logs_res) = thread::scope(|s| {
        let h_ecs = s.spawn(|| discover_ecs(aws_cli, profile, region));
        let h_rds = s.spawn(|| discover_rds(aws_cli, profile, region));
        let h_ec2 = s.spawn(|| discover_ec2(aws_cli, profile, region));
        let h_logs = s.spawn(|| discover_log_groups(aws_cli, profile, region));
        (
            h_ecs.join().unwrap_or_else(|_| Err("ECS 扫描线程异常".into())),
            h_rds.join().unwrap_or_else(|_| Err("RDS 扫描线程异常".into())),
            h_ec2.join().unwrap_or_else(|_| Err("EC2 扫描线程异常".into())),
            h_logs.join().unwrap_or_else(|_| Err("Logs 扫描线程异常".into())),
        )
    });

    let ecs = match ecs_res {
        Ok(list) => list,
        Err(err) => {
            errors.insert("ecs".into(), err);
            Vec::new()
        }
    };
    let rds = match rds_res {
        Ok(list) => list,
        Err(err) => {
            errors.insert("rds".into(), err);
            Vec::new()
        }
    };
    let ec2 = match ec2_res {
        Ok(list) => list,
        Err(err) => {
            errors.insert("ec2".into(), err);
            Vec::new()
        }
    };
    let log_groups = match logs_res {
        Ok(list) => list,
        Err(err) => {
            errors.insert("logGroups".into(), err);
            Vec::new()
        }
    };

    json!({
        "profile": profile,
        "region": region,
        "discoveredAt": Utc::now().to_rfc3339(),
        "ecs": ecs,
        "rds": rds,
        "ec2": ec2,
        "logGroups": log_groups,
        "errors": errors,
    })
}

fn discover_ecs(aws_cli: &str, profile: &str, region: &str) -> Result<Vec<EcsServiceItem>, String> {
    let clusters_val = run_aws_json(
        aws_cli,
        &["ecs", "list-clusters", "--region", region, "--profile", profile],
    )?;
    let cluster_arns: Vec<String> = clusters_val
        .get("clusterArns")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();

    let mut items = Vec::new();
    for arn in cluster_arns {
        let cluster_name = arn.rsplit('/').next().unwrap_or(&arn).to_string();
        let svc_list = run_aws_json(
            aws_cli,
            &[
                "ecs",
                "list-services",
                "--cluster",
                &cluster_name,
                "--region",
                region,
                "--profile",
                profile,
            ],
        )?;
        let svc_arns: Vec<String> = svc_list
            .get("serviceArns")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default();

        for chunk in svc_arns.chunks(10) {
            let mut args: Vec<&str> = vec!["ecs", "describe-services", "--cluster", &cluster_name, "--services"];
            for s in chunk {
                args.push(s.as_str());
            }
            args.extend_from_slice(&["--region", region, "--profile", profile]);
            let described = run_aws_json(aws_cli, &args)?;
            if let Some(services) = described.get("services").and_then(Value::as_array) {
                for svc in services {
                    let task_def = svc
                        .get("taskDefinition")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .rsplit('/')
                        .next()
                        .unwrap_or("")
                        .to_string();
                    items.push(EcsServiceItem {
                        cluster: cluster_name.clone(),
                        service_name: svc
                            .get("serviceName")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        service_arn: svc
                            .get("serviceArn")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        status: svc
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or("UNKNOWN")
                            .to_string(),
                        launch_type: svc
                            .get("launchType")
                            .and_then(Value::as_str)
                            .unwrap_or("EC2")
                            .to_string(),
                        desired_count: svc.get("desiredCount").and_then(Value::as_i64).unwrap_or(0),
                        running_count: svc.get("runningCount").and_then(Value::as_i64).unwrap_or(0),
                        task_definition: task_def,
                    });
                }
            }
        }
    }
    items.sort_by(|a, b| a.cluster.cmp(&b.cluster).then(a.service_name.cmp(&b.service_name)));
    Ok(items)
}

fn discover_rds(aws_cli: &str, profile: &str, region: &str) -> Result<Vec<RdsInstanceItem>, String> {
    let val = run_aws_json(
        aws_cli,
        &[
            "rds",
            "describe-db-instances",
            "--region",
            region,
            "--profile",
            profile,
        ],
    )?;
    let mut items = Vec::new();
    if let Some(arr) = val.get("DBInstances").and_then(Value::as_array) {
        for db in arr {
            let log_exports = db
                .get("EnabledCloudwatchLogsExports")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(ToString::to_string)
                        .collect()
                })
                .unwrap_or_default();
            items.push(RdsInstanceItem {
                identifier: db
                    .get("DBInstanceIdentifier")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                status: db
                    .get("DBInstanceStatus")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string(),
                instance_class: db
                    .get("DBInstanceClass")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                engine: db
                    .get("Engine")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                engine_version: db
                    .get("EngineVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                multi_az: db.get("MultiAZ").and_then(Value::as_bool).unwrap_or(false),
                allocated_storage: db.get("AllocatedStorage").and_then(Value::as_i64).unwrap_or(0),
                storage_type: db
                    .get("StorageType")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                log_exports,
            });
        }
    }
    items.sort_by(|a, b| a.identifier.cmp(&b.identifier));
    Ok(items)
}

fn discover_ec2(aws_cli: &str, profile: &str, region: &str) -> Result<Vec<Ec2InstanceItem>, String> {
    let val = run_aws_json(
        aws_cli,
        &[
            "ec2",
            "describe-instances",
            "--filters",
            "Name=instance-state-name,Values=running,stopped",
            "--region",
            region,
            "--profile",
            profile,
        ],
    )?;
    let mut items = Vec::new();
    if let Some(reservations) = val.get("Reservations").and_then(Value::as_array) {
        for res in reservations {
            if let Some(instances) = res.get("Instances").and_then(Value::as_array) {
                for inst in instances {
                    let instance_id = inst
                        .get("InstanceId")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let name = inst
                        .get("Tags")
                        .and_then(Value::as_array)
                        .and_then(|tags| {
                            tags.iter().find_map(|t| {
                                if t.get("Key").and_then(Value::as_str) == Some("Name") {
                                    t.get("Value").and_then(Value::as_str).map(ToString::to_string)
                                } else {
                                    None
                                }
                            })
                        })
                        .unwrap_or_else(|| instance_id.clone());
                    items.push(Ec2InstanceItem {
                        instance_id,
                        name,
                        state: inst
                            .get("State")
                            .and_then(|s| s.get("Name"))
                            .and_then(Value::as_str)
                            .unwrap_or("unknown")
                            .to_string(),
                        instance_type: inst
                            .get("InstanceType")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        private_ip: inst
                            .get("PrivateIpAddress")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                    });
                }
            }
        }
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(items)
}

fn discover_log_groups(
    aws_cli: &str,
    profile: &str,
    region: &str,
) -> Result<Vec<LogGroupItem>, String> {
    let val = run_aws_json(
        aws_cli,
        &[
            "logs",
            "describe-log-groups",
            "--max-items",
            "100",
            "--region",
            region,
            "--profile",
            profile,
        ],
    )?;
    let mut items = Vec::new();
    if let Some(groups) = val.get("logGroups").and_then(Value::as_array) {
        for g in groups {
            if let Some(name) = g.get("logGroupName").and_then(Value::as_str) {
                items.push(LogGroupItem {
                    name: name.to_string(),
                    stored_bytes: g.get("storedBytes").and_then(Value::as_i64).unwrap_or(0),
                    retention_days: g.get("retentionInDays").and_then(Value::as_i64),
                });
            }
        }
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(items)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricQuerySpec {
    pub id: String,
    pub namespace: String,
    pub metric_name: String,
    #[serde(default)]
    pub dimensions: HashMap<String, String>,
    #[serde(default = "default_scale")]
    pub scale: f64,
    #[serde(default)]
    pub unit: String,
}

fn default_scale() -> f64 {
    1.0
}

/// Resolves either an explicit absolute RFC3339 `[start_time, end_time]` window
/// or a relative `[now - fallback_minutes, now]` window.
pub fn resolve_time_window(
    start_time: Option<&str>,
    end_time: Option<&str>,
    fallback_minutes: u32,
) -> (chrono::DateTime<Utc>, chrono::DateTime<Utc>) {
    let now = Utc::now();
    if let (Some(s_raw), Some(e_raw)) = (start_time, end_time) {
        let s_trim = s_raw.trim();
        let e_trim = e_raw.trim();
        if !s_trim.is_empty() && !e_trim.is_empty() {
            if let (Ok(s_dt), Ok(e_dt)) = (
                chrono::DateTime::parse_from_rfc3339(s_trim),
                chrono::DateTime::parse_from_rfc3339(e_trim),
            ) {
                let s_utc = s_dt.with_timezone(&Utc);
                let e_utc = e_dt.with_timezone(&Utc);
                if e_utc > s_utc {
                    return (s_utc, e_utc);
                }
            }
        }
    }
    let mins = fallback_minutes.clamp(1, 20_160) as i64; // up to 14 days
    (now - ChronoDuration::minutes(mins), now)
}

pub fn fetch_cloudwatch_metrics(
    aws_cli: &str,
    profile: &str,
    region: &str,
    hours: u32,
    start_time: Option<&str>,
    end_time: Option<&str>,
    queries: Vec<MetricQuerySpec>,
) -> Value {
    let fallback_mins = hours.clamp(1, 336) * 60;
    let (start, end) = resolve_time_window(start_time, end_time, fallback_mins);
    let span_mins = (end - start).num_minutes().max(1);
    let start_iso = start.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let end_iso = end.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let period = if span_mins <= 60 {
        60
    } else if span_mins <= 1440 {
        300
    } else if span_mins <= 4320 {
        900
    } else {
        3600
    };
    let period_str = period.to_string();

    let results: Vec<(String, Value)> = thread::scope(|s| {
        let handles: Vec<_> = queries
            .into_iter()
            .map(|q| {
                let start_ref = start_iso.as_str();
                let end_ref = end_iso.as_str();
                let period_ref = period_str.as_str();
                s.spawn(move || {
                    let res = fetch_single_metric(
                        aws_cli, profile, region, start_ref, end_ref, period_ref, &q,
                    );
                    (q.id, res)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| ("unknown".into(), json!({"error": "指标拉取线程异常"}))))
            .collect()
    });

    let mut map = serde_json::Map::new();
    for (id, val) in results {
        map.insert(id, val);
    }

    json!({
        "profile": profile,
        "region": region,
        "hours": ((span_mins + 59) / 60).max(1),
        "start": start_iso,
        "end": end_iso,
        "periodSec": period,
        "results": Value::Object(map),
    })
}

fn fetch_single_metric(
    aws_cli: &str,
    profile: &str,
    region: &str,
    start_iso: &str,
    end_iso: &str,
    period_str: &str,
    q: &MetricQuerySpec,
) -> Value {
    let dim_strings: Vec<String> = q
        .dimensions
        .iter()
        .map(|(k, v)| format!("Name={k},Value={v}"))
        .collect();
    let mut args: Vec<&str> = vec![
        "cloudwatch",
        "get-metric-statistics",
        "--namespace",
        &q.namespace,
        "--metric-name",
        &q.metric_name,
    ];
    if !dim_strings.is_empty() {
        args.push("--dimensions");
        for ds in &dim_strings {
            args.push(ds.as_str());
        }
    }
    args.extend_from_slice(&[
        "--start-time",
        start_iso,
        "--end-time",
        end_iso,
        "--period",
        period_str,
        "--statistics",
        "Average",
        "Maximum",
        "Minimum",
        "--region",
        region,
        "--profile",
        profile,
    ]);

    let raw = match run_aws_json(aws_cli, &args) {
        Ok(v) => v,
        Err(err) => {
            return json!({
                "ok": false,
                "error": err,
                "points": [],
            });
        }
    };

    let mut dps: Vec<(String, f64, f64, f64)> = raw
        .get("Datapoints")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|dp| {
                    let ts = dp.get("Timestamp").and_then(Value::as_str)?.to_string();
                    let avg = dp.get("Average").and_then(Value::as_f64)? * q.scale;
                    let min = dp.get("Minimum").and_then(Value::as_f64).unwrap_or(avg) * q.scale;
                    let max = dp.get("Maximum").and_then(Value::as_f64).unwrap_or(avg) * q.scale;
                    Some((ts, avg, min, max))
                })
                .collect()
        })
        .unwrap_or_default();

    dps.sort_by(|a, b| a.0.cmp(&b.0));

    if dps.is_empty() {
        return json!({
            "ok": true,
            "unit": q.unit,
            "count": 0,
            "points": [],
            "summary": Value::Null,
        });
    }

    let avg_all = dps.iter().map(|d| d.1).sum::<f64>() / dps.len() as f64;
    let min_all = dps.iter().map(|d| d.2).fold(f64::INFINITY, f64::min);
    let max_all = dps.iter().map(|d| d.3).fold(f64::NEG_INFINITY, f64::max);
    let latest_avg = dps.last().map(|d| d.1).unwrap_or(0.0);

    // Downsample to <= 120 points while preserving exact per-bucket min/max
    let chunk_size = (dps.len() / 96).max(1);
    let points: Vec<Value> = dps
        .chunks(chunk_size)
        .map(|chunk| {
            let ts = &chunk[0].0;
            let c_avg = chunk.iter().map(|x| x.1).sum::<f64>() / chunk.len() as f64;
            let c_min = chunk.iter().map(|x| x.2).fold(f64::INFINITY, f64::min);
            let c_max = chunk.iter().map(|x| x.3).fold(f64::NEG_INFINITY, f64::max);
            json!({
                "ts": ts,
                "avg": (c_avg * 1000.0).round() / 1000.0,
                "min": (c_min * 1000.0).round() / 1000.0,
                "max": (c_max * 1000.0).round() / 1000.0,
            })
        })
        .collect();

    json!({
        "ok": true,
        "unit": q.unit,
        "count": dps.len(),
        "points": points,
        "summary": {
            "avg": (avg_all * 1000.0).round() / 1000.0,
            "min": (min_all * 1000.0).round() / 1000.0,
            "max": (max_all * 1000.0).round() / 1000.0,
            "latest": (latest_avg * 1000.0).round() / 1000.0,
        }
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogsQueryRequest {
    pub log_group: String,
    #[serde(default = "default_logs_mode")]
    pub mode: String, // "filter" | "insights"
    #[serde(default)]
    pub pattern: String,
    #[serde(default = "default_logs_minutes")]
    pub minutes: u32,
    #[serde(default)]
    pub start_time: Option<String>,
    #[serde(default)]
    pub end_time: Option<String>,
    #[serde(default = "default_logs_limit")]
    pub limit: u32,
}

fn default_logs_mode() -> String {
    "filter".into()
}
fn default_logs_minutes() -> u32 {
    60
}
fn default_logs_limit() -> u32 {
    50
}

pub fn query_cloudwatch_logs(
    aws_cli: &str,
    profile: &str,
    region: &str,
    req: &LogsQueryRequest,
) -> Result<Value, PluginError> {
    let limit = req.limit.clamp(1, 200);
    let (start, now) = resolve_time_window(
        req.start_time.as_deref(),
        req.end_time.as_deref(),
        req.minutes.clamp(5, 20_160),
    );

    if req.mode == "insights" {
        let query_str = if req.pattern.trim().is_empty() {
            format!("fields @timestamp, @message | sort @timestamp desc | limit {limit}")
        } else {
            req.pattern.trim().to_string()
        };
        let start_sec = start.timestamp().to_string();
        let end_sec = now.timestamp().to_string();
        let started = run_aws_json(
            aws_cli,
            &[
                "logs",
                "start-query",
                "--log-group-name",
                &req.log_group,
                "--start-time",
                &start_sec,
                "--end-time",
                &end_sec,
                "--query-string",
                &query_str,
                "--limit",
                &limit.to_string(),
                "--region",
                region,
                "--profile",
                profile,
            ],
        )
        .map_err(|err| PluginError::new(-32000, format!("启动 Logs Insights 查询失败: {err}")))?;

        let query_id = started
            .get("queryId")
            .and_then(Value::as_str)
            .ok_or_else(|| PluginError::new(-32000, "未返回 queryId"))?;

        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let res = run_aws_json(
                aws_cli,
                &[
                    "logs",
                    "get-query-results",
                    "--query-id",
                    query_id,
                    "--region",
                    region,
                    "--profile",
                    profile,
                ],
            )
            .map_err(|err| PluginError::new(-32000, format!("获取 Logs Insights 结果失败: {err}")))?;

            let status = res.get("status").and_then(Value::as_str).unwrap_or("Unknown");
            if matches!(status, "Complete" | "Failed" | "Cancelled" | "Timeout")
                || Instant::now() >= deadline
            {
                let events: Vec<Value> = res
                    .get("results")
                    .and_then(Value::as_array)
                    .map(|rows| {
                        rows.iter()
                            .map(|row| {
                                let mut obj = serde_json::Map::new();
                                if let Some(fields) = row.as_array() {
                                    for f in fields {
                                        if let (Some(k), Some(v)) = (
                                            f.get("field").and_then(Value::as_str),
                                            f.get("value").and_then(Value::as_str),
                                        ) {
                                            obj.insert(k.to_string(), Value::String(v.to_string()));
                                        }
                                    }
                                }
                                let ts = obj
                                    .get("@timestamp")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .to_string();
                                let msg = obj
                                    .get("@message")
                                    .and_then(Value::as_str)
                                    .map(ToString::to_string)
                                    .unwrap_or_else(|| Value::Object(obj.clone()).to_string());
                                json!({
                                    "timestamp": ts,
                                    "message": msg,
                                    "fields": Value::Object(obj),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                return Ok(json!({
                    "mode": "insights",
                    "status": status,
                    "logGroup": req.log_group,
                    "count": events.len(),
                    "events": events,
                }));
            }
            thread::sleep(Duration::from_millis(600));
        }
    }

    // Default fast mode: filter-log-events
    let start_ms = start.timestamp_millis().to_string();
    let end_ms = now.timestamp_millis().to_string();
    let limit_str = limit.to_string();
    let mut args = vec![
        "logs",
        "filter-log-events",
        "--log-group-name",
        &req.log_group,
        "--start-time",
        &start_ms,
        "--end-time",
        &end_ms,
        "--limit",
        &limit_str,
        "--region",
        region,
        "--profile",
        profile,
    ];
    let trimmed_pattern = req.pattern.trim();
    if !trimmed_pattern.is_empty() {
        args.push("--filter-pattern");
        args.push(trimmed_pattern);
    }

    let raw = run_aws_json(aws_cli, &args)
        .map_err(|err| PluginError::new(-32000, format!("查询 CloudWatch Logs 失败: {err}")))?;

    let mut events: Vec<Value> = raw
        .get("events")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|ev| {
                    let ts_ms = ev.get("timestamp").and_then(Value::as_i64).unwrap_or(0);
                    let ts_str = chrono::DateTime::from_timestamp_millis(ts_ms)
                        .map(|dt| dt.to_rfc3339())
                        .unwrap_or_default();
                    json!({
                        "timestamp": ts_str,
                        "timestampMs": ts_ms,
                        "logStreamName": ev.get("logStreamName").and_then(Value::as_str).unwrap_or(""),
                        "message": ev.get("message").and_then(Value::as_str).unwrap_or("").trim_end(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    events.reverse(); // newest first

    Ok(json!({
        "mode": "filter",
        "status": "Complete",
        "logGroup": req.log_group,
        "count": events.len(),
        "events": events,
    }))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiLogsStatsRequest {
    pub log_group: String,
    #[serde(default = "default_api_minutes")]
    pub minutes: u32,
    #[serde(default)]
    pub start_time: Option<String>,
    #[serde(default)]
    pub end_time: Option<String>,
    #[serde(default)]
    pub path_filter: String,
    #[serde(default)]
    pub exclude_health_check: bool,
}

fn default_api_minutes() -> u32 {
    10
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiCallRecord {
    method: String,
    path: String,
    ip: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pod_ip: String,
    source: String,
    start: String,
    end: String,
    start_ms: i64,
    dur_ms: i64,
}

fn extract_pod_ip(msg: &str) -> String {
    let trimmed = msg.trim_start();
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let candidate = rest[..end].trim();
            if !candidate.is_empty() && candidate.parse::<std::net::IpAddr>().is_ok() {
                return candidate.to_string();
            }
        }
    }
    String::new()
}

fn parse_app_timestamp_ms(ts_str: &str) -> Option<i64> {
    chrono::NaiveDateTime::parse_from_str(ts_str, "%Y-%m-%d %H:%M:%S%.3f")
        .ok()
        .map(|ndt| ndt.and_utc().timestamp_millis())
}

fn parse_api_line(msg: &str) -> Option<(String, String, String, String, String, String, String, String)> {
    // Supports both:
    // 1) "... INFO YYYY-MM-DD HH:MM:SS.mmm <thread> <ip> <path> <METHOD> start|end called from <src>"
    // 2) "... INFO YYYY-MM-DD HH:MM:SS.mmm <thread> <ip> <path> <METHOD> <req_or_user_id> start|end called from <src>"
    let info_pos = msg.find("INFO ")?;
    let rest = msg[info_pos + 5..].trim();
    let called_pos = rest.find(" called from ")?;
    let before_called = rest[..called_pos].trim_end();
    let source = rest[called_pos + " called from ".len()..]
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();

    let tokens: Vec<&str> = before_called.split_whitespace().collect();
    if tokens.len() < 7 {
        return None;
    }
    let kind = tokens[tokens.len() - 1];
    if kind != "start" && kind != "end" {
        return None;
    }

    // Locate HTTP method at tokens[5] (standard) or tokens[len - 2] (fallback)
    let (method_idx, method) = if matches!(
        tokens[5],
        "GET" | "POST" | "PUT" | "DELETE" | "PATCH" | "OPTIONS" | "HEAD"
    ) {
        (5usize, tokens[5])
    } else if matches!(
        tokens[tokens.len() - 2],
        "GET" | "POST" | "PUT" | "DELETE" | "PATCH" | "OPTIONS" | "HEAD"
    ) {
        (tokens.len() - 2, tokens[tokens.len() - 2])
    } else {
        return None;
    };

    if method_idx < 5 {
        return None;
    }
    let path = tokens[method_idx - 1];
    let ip = tokens[method_idx - 2];
    let thread = tokens[2];
    let ts_str = format!("{} {}", tokens[0], tokens[1]);
    let req_id = if method_idx + 1 < tokens.len() - 1 {
        tokens[method_idx + 1..tokens.len() - 1].join(" ")
    } else {
        String::new()
    };

    Some((
        ts_str,
        thread.to_string(),
        ip.to_string(),
        path.to_string(),
        method.to_string(),
        req_id,
        kind.to_string(),
        source,
    ))
}

fn compute_api_log_stats(
    events: &[(i64, String)],
    path_filter: &str,
    exclude_health_check: bool,
) -> Value {
    let mut pending: HashMap<(String, String, String, String, String, String), Vec<(i64, i64, String, String)>> =
        HashMap::new();
    let mut calls: Vec<ApiCallRecord> = Vec::new();
    let mut unmatched_end: usize = 0;

    let filter_lower = path_filter.trim().to_ascii_lowercase();

    for (ev_ts_ms, msg) in events {
        let pod_ip = extract_pod_ip(msg);
        let Some((ts_str, thread, ip, path, method, req_id, kind, src)) = parse_api_line(msg.trim())
        else {
            continue;
        };
        if exclude_health_check && path.contains("maintenance/status") {
            continue;
        }
        if !filter_lower.is_empty() && !path.to_ascii_lowercase().contains(&filter_lower) {
            continue;
        }
        let ts_ms = parse_app_timestamp_ms(&ts_str).unwrap_or(*ev_ts_ms);
        let key = (
            pod_ip.clone(),
            thread,
            ip.clone(),
            path.clone(),
            method.clone(),
            req_id,
        );
        if kind == "start" {
            pending
                .entry(key)
                .or_default()
                .push((ts_ms, *ev_ts_ms, ts_str, src));
        } else if let Some(queue) = pending.get_mut(&key) {
            if !queue.is_empty() {
                let (s_ms, s_ev_ms, s_str, s_src) = queue.remove(0);
                let dur_ms = (ts_ms - s_ms).max(0);
                calls.push(ApiCallRecord {
                    method,
                    path,
                    ip,
                    pod_ip,
                    source: s_src,
                    start: s_str,
                    end: ts_str,
                    start_ms: s_ev_ms,
                    dur_ms,
                });
            } else {
                unmatched_end += 1;
            }
        } else {
            unmatched_end += 1;
        }
    }

    let unmatched_start: usize = pending.values().map(Vec::len).sum();

    let mut by_api: HashMap<(String, String), Vec<&ApiCallRecord>> = HashMap::new();
    for c in &calls {
        by_api
            .entry((c.method.clone(), c.path.clone()))
            .or_default()
            .push(c);
    }

    let mut api_rows: Vec<Value> = by_api
        .into_iter()
        .map(|((method, path), list)| {
            let mut durs: Vec<i64> = list.iter().map(|c| c.dur_ms).collect();
            durs.sort_unstable();
            let count = durs.len();
            let avg_ms = durs.iter().sum::<i64>() as f64 / count as f64;
            let p95_idx = ((count as f64 * 0.95).ceil() as usize)
                .saturating_sub(1)
                .min(count - 1);
            let mut ips: Vec<String> = list.iter().map(|c| c.ip.clone()).collect();
            ips.sort();
            ips.dedup();
            json!({
                "method": method,
                "path": path,
                "count": count,
                "avgMs": (avg_ms * 100.0).round() / 100.0,
                "p95Ms": durs[p95_idx],
                "minMs": durs[0],
                "maxMs": durs[count - 1],
                "ips": ips,
            })
        })
        .collect();
    api_rows.sort_by(|a, b| {
        b.get("count")
            .and_then(Value::as_u64)
            .cmp(&a.get("count").and_then(Value::as_u64))
    });

    let mut all_durs: Vec<i64> = calls.iter().map(|c| c.dur_ms).collect();
    all_durs.sort_unstable();
    let total_calls = all_durs.len();
    let overall = if total_calls > 0 {
        let avg_ms = all_durs.iter().sum::<i64>() as f64 / total_calls as f64;
        let p95_idx = ((total_calls as f64 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(total_calls - 1);
        json!({
            "totalCalls": total_calls,
            "avgMs": (avg_ms * 100.0).round() / 100.0,
            "p95Ms": all_durs[p95_idx],
            "minMs": all_durs[0],
            "maxMs": all_durs[total_calls - 1],
        })
    } else {
        json!({
            "totalCalls": 0,
            "avgMs": 0.0,
            "p95Ms": 0,
            "minMs": 0,
            "maxMs": 0,
        })
    };

    // Compact catalogs & chronological call points [startMs, durMs, apiIdx, ipIdx]
    // for interactive Locust-style scatter/curve & concurrent-user calculation.
    let mut api_index_map: HashMap<(String, String), usize> = HashMap::new();
    for (idx, row) in api_rows.iter().enumerate() {
        let m = row.get("method").and_then(Value::as_str).unwrap_or("").to_string();
        let p = row.get("path").and_then(Value::as_str).unwrap_or("").to_string();
        api_index_map.insert((m, p), idx);
    }

    let mut ip_catalog: Vec<String> = Vec::new();
    let mut ip_index_map: HashMap<String, usize> = HashMap::new();
    let mut pod_catalog: Vec<String> = Vec::new();
    let mut pod_index_map: HashMap<String, usize> = HashMap::new();
    calls.sort_by_key(|c| c.start_ms);

    let max_points = 8000usize;
    let skip = calls.len().saturating_sub(max_points);
    let mut call_points: Vec<[i64; 5]> = Vec::with_capacity(calls.len().min(max_points));
    for c in calls.iter().skip(skip) {
        let api_idx = *api_index_map
            .get(&(c.method.clone(), c.path.clone()))
            .unwrap_or(&0);
        let ip_idx = if let Some(&idx) = ip_index_map.get(&c.ip) {
            idx
        } else {
            let idx = ip_catalog.len();
            ip_catalog.push(c.ip.clone());
            ip_index_map.insert(c.ip.clone(), idx);
            idx
        };
        let pod_idx: i64 = if c.pod_ip.is_empty() {
            -1
        } else if let Some(&idx) = pod_index_map.get(&c.pod_ip) {
            idx as i64
        } else {
            let idx = pod_catalog.len();
            pod_catalog.push(c.pod_ip.clone());
            pod_index_map.insert(c.pod_ip.clone(), idx);
            idx as i64
        };
        call_points.push([c.start_ms, c.dur_ms, api_idx as i64, ip_idx as i64, pod_idx]);
    }

    calls.reverse(); // newest first
    let recent: Vec<ApiCallRecord> = calls.into_iter().take(100).collect();

    json!({
        "rawEventCount": events.len(),
        "unmatchedStart": unmatched_start,
        "unmatchedEnd": unmatched_end,
        "overall": overall,
        "byApi": api_rows,
        "ipCatalog": ip_catalog,
        "podCatalog": pod_catalog,
        "callPoints": call_points,
        "recentCalls": recent,
    })
}

/// Strictly read-only CloudWatch Logs Insights query that pairs `start called from` / `end called from`
/// API log lines and computes call counts, response-time statistics, and concurrent IP points.
/// Runs server-side via `logs start-query` + `get-query-results` (up to 10,000 matched lines in ~2-5s)
/// to avoid DBX sidecar 30s RPC timeouts from multi-page CLI pagination.
pub fn analyze_api_logs(
    aws_cli: &str,
    profile: &str,
    region: &str,
    req: &ApiLogsStatsRequest,
) -> Result<Value, PluginError> {
    const INSIGHTS_LIMIT: usize = 10_000;
    const MAX_CHUNKS: usize = 2;

    let (start, now) = resolve_time_window(
        req.start_time.as_deref(),
        req.end_time.as_deref(),
        req.minutes.clamp(1, 20_160),
    );
    let minutes = (now - start).num_minutes().max(1) as u32;
    let end_sec = now.timestamp();

    let mut filters = vec!["@message like /called from/".to_string()];
    if req.exclude_health_check {
        filters.push("@message not like /maintenance\\/status/".to_string());
    }
    let pf = req.path_filter.trim();
    if !pf.is_empty() {
        let escaped = pf.replace('\\', "\\\\").replace('"', "\\\"");
        filters.push(format!("strcontains(@message, \"{escaped}\")"));
    }

    let query_str = format!(
        "fields @timestamp, @message | filter {} | sort @timestamp asc | limit {INSIGHTS_LIMIT}",
        filters.join(" and ")
    );

    let started_at = Instant::now();
    let deadline = started_at + Duration::from_secs(14);
    let mut events: Vec<(i64, String)> = Vec::new();
    let mut cursor_sec = start.timestamp();
    let mut chunks_scanned: usize = 0;
    let mut truncated = false;

    while chunks_scanned < MAX_CHUNKS && cursor_sec <= end_sec {
        if Instant::now() >= deadline {
            truncated = true;
            break;
        }
        chunks_scanned += 1;
        let start_sec_str = cursor_sec.to_string();
        let end_sec_str = end_sec.to_string();

        let started = run_aws_json(
            aws_cli,
            &[
                "logs",
                "start-query",
                "--log-group-name",
                &req.log_group,
                "--start-time",
                &start_sec_str,
                "--end-time",
                &end_sec_str,
                "--query-string",
                &query_str,
                "--limit",
                &INSIGHTS_LIMIT.to_string(),
                "--region",
                region,
                "--profile",
                profile,
            ],
        )
        .map_err(|err| PluginError::new(-32000, format!("启动 API Logs Insights 查询失败: {err}")))?;

        let query_id = started
            .get("queryId")
            .and_then(Value::as_str)
            .ok_or_else(|| PluginError::new(-32000, "Logs Insights 未返回 queryId"))?;

        let mut chunk_rows: Vec<(i64, String)> = Vec::new();
        loop {
            let res = run_aws_json(
                aws_cli,
                &[
                    "logs",
                    "get-query-results",
                    "--query-id",
                    query_id,
                    "--region",
                    region,
                    "--profile",
                    profile,
                ],
            )
            .map_err(|err| PluginError::new(-32000, format!("获取 API Logs Insights 结果失败: {err}")))?;

            let status = res.get("status").and_then(Value::as_str).unwrap_or("Unknown");
            if matches!(status, "Complete" | "Failed" | "Cancelled" | "Timeout")
                || Instant::now() >= deadline
            {
                if !matches!(status, "Complete") && Instant::now() >= deadline {
                    truncated = true;
                }
                if let Some(rows) = res.get("results").and_then(Value::as_array) {
                    chunk_rows.reserve(rows.len());
                    for row in rows {
                        let Some(fields) = row.as_array() else { continue };
                        let mut ts_str = "";
                        let mut msg = "";
                        for f in fields {
                            match f.get("field").and_then(Value::as_str) {
                                Some("@timestamp") => {
                                    ts_str = f.get("value").and_then(Value::as_str).unwrap_or("");
                                }
                                Some("@message") => {
                                    msg = f.get("value").and_then(Value::as_str).unwrap_or("");
                                }
                                _ => {}
                            }
                        }
                        let ts_ms =
                            chrono::NaiveDateTime::parse_from_str(ts_str, "%Y-%m-%d %H:%M:%S%.f")
                                .ok()
                                .map(|ndt| ndt.and_utc().timestamp_millis())
                                .unwrap_or(0);
                        chunk_rows.push((ts_ms, msg.to_string()));
                    }
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }

        let hit_limit = chunk_rows.len() >= INSIGHTS_LIMIT;
        let last_ts_sec = chunk_rows
            .last()
            .map(|(ms, _)| (*ms / 1000).max(cursor_sec + 1))
            .unwrap_or(end_sec + 1);
        events.extend(chunk_rows);

        if !hit_limit || last_ts_sec > end_sec {
            break;
        }
        // Only start a 2nd chunk if we still have >= 4s left before the 14s budget
        if chunks_scanned >= MAX_CHUNKS || started_at.elapsed().as_secs() >= 10 {
            truncated = true;
            break;
        }
        cursor_sec = last_ts_sec;
    }

    let mut stats = compute_api_log_stats(&events, &req.path_filter, req.exclude_health_check);
    if let Some(obj) = stats.as_object_mut() {
        obj.insert("logGroup".into(), json!(req.log_group));
        obj.insert("minutes".into(), json!(minutes));
        obj.insert("pagesScanned".into(), json!(chunks_scanned));
        obj.insert("truncated".into(), json!(truncated));
        obj.insert("queriedAt".into(), json!(now.to_rfc3339()));
    }
    Ok(stats)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LambdaOverviewRequest {
    #[serde(default = "default_lambda_minutes")]
    pub minutes: u32,
    #[serde(default)]
    pub start_time: Option<String>,
    #[serde(default)]
    pub end_time: Option<String>,
    #[serde(default)]
    pub name_filter: String,
    #[serde(default = "default_lambda_prefix")]
    pub log_group_prefix: String,
}

fn default_lambda_minutes() -> u32 {
    60
}

fn default_lambda_prefix() -> String {
    "/aws/lambda/".into()
}

#[derive(Debug, Clone)]
struct LambdaReportSample {
    duration_ms: f64,
    memory_size_mb: f64,
    max_memory_used_mb: f64,
    init_duration_ms: Option<f64>,
    has_error_status: bool,
}

fn extract_metric_f64(line: &str, key: &str) -> Option<f64> {
    let pos = line.find(key)?;
    let rest = line[pos + key.len()..].trim_start();
    let token = rest.split_whitespace().next()?;
    token.parse::<f64>().ok()
}

fn parse_lambda_report_line(msg: &str) -> Option<LambdaReportSample> {
    if !msg.contains("REPORT RequestId:") {
        return None;
    }
    let duration_ms = extract_metric_f64(msg, "Duration:")?;
    let memory_size_mb = extract_metric_f64(msg, "Memory Size:").unwrap_or(0.0);
    let max_memory_used_mb = extract_metric_f64(msg, "Max Memory Used:").unwrap_or(0.0);
    let init_duration_ms = extract_metric_f64(msg, "Init Duration:");
    let has_error_status = msg.contains("Status: error") || msg.contains("Status: timeout");
    Some(LambdaReportSample {
        duration_ms,
        memory_size_mb,
        max_memory_used_mb,
        init_duration_ms,
        has_error_status,
    })
}

fn fetch_lambda_cw_batch(
    aws_cli: &str,
    profile: &str,
    region: &str,
    function_names: &[String],
    start_iso: &str,
    end_iso: &str,
    period_sec: i64,
) -> HashMap<String, (i64, i64, i64)> {
    let mut result: HashMap<String, (i64, i64, i64)> = HashMap::new();
    if function_names.is_empty() {
        return result;
    }

    // Build up to 500 MetricDataQueries in a single read-only get-metric-data call
    let mut queries = Vec::with_capacity(function_names.len() * 3);
    for (idx, fn_name) in function_names.iter().enumerate() {
        for (m_idx, metric) in ["Invocations", "Errors", "Throttles"].iter().enumerate() {
            queries.push(json!({
                "Id": format!("f{idx}_m{m_idx}"),
                "MetricStat": {
                    "Metric": {
                        "Namespace": "AWS/Lambda",
                        "MetricName": metric,
                        "Dimensions": [{"Name": "FunctionName", "Value": fn_name}]
                    },
                    "Period": period_sec,
                    "Stat": "Sum"
                },
                "ReturnData": true
            }));
        }
    }

    let queries_json = Value::Array(queries).to_string();
    let Ok(raw) = run_aws_json(
        aws_cli,
        &[
            "cloudwatch",
            "get-metric-data",
            "--metric-data-queries",
            &queries_json,
            "--start-time",
            start_iso,
            "--end-time",
            end_iso,
            "--region",
            region,
            "--profile",
            profile,
        ],
    ) else {
        return result;
    };

    if let Some(arr) = raw.get("MetricDataResults").and_then(Value::as_array) {
        for item in arr {
            let Some(id) = item.get("Id").and_then(Value::as_str) else {
                continue;
            };
            let Some((f_part, m_part)) = id.split_once('_') else {
                continue;
            };
            let Ok(idx) = f_part.trim_start_matches('f').parse::<usize>() else {
                continue;
            };
            let Ok(m_idx) = m_part.trim_start_matches('m').parse::<usize>() else {
                continue;
            };
            let Some(fn_name) = function_names.get(idx) else {
                continue;
            };
            let sum_val: i64 = item
                .get("Values")
                .and_then(Value::as_array)
                .map(|vals| vals.iter().filter_map(Value::as_f64).sum::<f64>().round() as i64)
                .unwrap_or(0);
            let entry = result.entry(fn_name.clone()).or_insert((0, 0, 0));
            match m_idx {
                0 => entry.0 = sum_val,
                1 => entry.1 = sum_val,
                2 => entry.2 = sum_val,
                _ => {}
            }
        }
    }
    result
}

fn analyze_single_lambda_logs(
    aws_cli: &str,
    profile: &str,
    region: &str,
    log_group: &str,
    function_name: &str,
    start_ms: &str,
    end_ms: &str,
    cw_invocations: i64,
    cw_errors: i64,
    cw_throttles: i64,
) -> Value {
    const MAX_PAGES: usize = 3;
    const MAX_REPORTS: usize = 1000;

    let mut samples: Vec<LambdaReportSample> = Vec::new();
    let mut report_points: Vec<Value> = Vec::new();
    let mut next_token: Option<String> = None;
    let mut pages = 0usize;
    let mut truncated = false;
    let mut log_error: Option<String> = None;

    // Fast path: skip log scanning completely for idle functions (0 CloudWatch invocations & errors)
    if cw_invocations > 0 || cw_errors > 0 {
        while pages < MAX_PAGES && samples.len() < MAX_REPORTS {
            pages += 1;
            let rem = (MAX_REPORTS - samples.len()).min(500).to_string();
            let mut args: Vec<&str> = vec![
                "logs",
                "filter-log-events",
                "--log-group-name",
                log_group,
                "--filter-pattern",
                "\"REPORT RequestId:\"",
                "--start-time",
                start_ms,
                "--end-time",
                end_ms,
                "--limit",
                &rem,
                "--no-paginate",
                "--region",
                region,
                "--profile",
                profile,
            ];
            if let Some(ref tok) = next_token {
                args.push("--next-token");
                args.push(tok.as_str());
            }
            match run_aws_json(aws_cli, &args) {
                Ok(raw) => {
                    if let Some(arr) = raw.get("events").and_then(Value::as_array) {
                        for ev in arr {
                            let ts_ms = ev.get("timestamp").and_then(Value::as_i64).unwrap_or(0);
                            if let Some(msg) = ev.get("message").and_then(Value::as_str) {
                                if let Some(s) = parse_lambda_report_line(msg) {
                                    report_points.push(json!([
                                        ts_ms,
                                        (s.duration_ms * 100.0).round() / 100.0,
                                        s.max_memory_used_mb.round() as i64,
                                        s.memory_size_mb.round() as i64,
                                        if s.init_duration_ms.is_some() { 1 } else { 0 },
                                        if s.has_error_status { 1 } else { 0 },
                                    ]));
                                    samples.push(s);
                                }
                            }
                        }
                    }
                    let new_tok = raw
                        .get("nextToken")
                        .and_then(Value::as_str)
                        .map(ToString::to_string);
                    match new_tok {
                        Some(tok) if Some(&tok) != next_token.as_ref() => {
                            next_token = Some(tok);
                            if pages >= MAX_PAGES || samples.len() >= MAX_REPORTS {
                                truncated = true;
                                break;
                            }
                        }
                        _ => break,
                    }
                }
                Err(err) => {
                    log_error = Some(err);
                    break;
                }
            }
        }
    }

    let report_count = samples.len() as i64;
    let invocations = cw_invocations.max(report_count);
    let report_errors = samples.iter().filter(|s| s.has_error_status).count() as i64;
    let errors = cw_errors.max(report_errors);
    let cold_starts = samples.iter().filter(|s| s.init_duration_ms.is_some()).count() as i64;

    let mut durs: Vec<f64> = samples.iter().map(|s| s.duration_ms).collect();
    durs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let (avg_ms, p95_ms, max_ms) = if !durs.is_empty() {
        let avg = durs.iter().sum::<f64>() / durs.len() as f64;
        let p95_idx = ((durs.len() as f64 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(durs.len() - 1);
        (
            (avg * 100.0).round() / 100.0,
            (durs[p95_idx] * 100.0).round() / 100.0,
            (durs[durs.len() - 1] * 100.0).round() / 100.0,
        )
    } else {
        (0.0, 0.0, 0.0)
    };

    let init_durs: Vec<f64> = samples.iter().filter_map(|s| s.init_duration_ms).collect();
    let avg_init_ms = if !init_durs.is_empty() {
        ((init_durs.iter().sum::<f64>() / init_durs.len() as f64) * 100.0).round() / 100.0
    } else {
        0.0
    };

    let mem_size_mb = samples
        .iter()
        .map(|s| s.memory_size_mb)
        .fold(0.0_f64, f64::max)
        .round() as i64;
    let max_mem_used_mb = samples
        .iter()
        .map(|s| s.max_memory_used_mb)
        .fold(0.0_f64, f64::max)
        .round() as i64;
    let mem_pct = if mem_size_mb > 0 {
        ((max_mem_used_mb as f64 / mem_size_mb as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };

    let status = if errors > 0 || cw_throttles > 0 {
        "error"
    } else if invocations > 0 {
        "ok"
    } else {
        "idle"
    };

    if report_points.len() > 300 {
        let drop_n = report_points.len() - 300;
        report_points.drain(0..drop_n);
    }

    json!({
        "functionName": function_name,
        "logGroup": log_group,
        "invocations": invocations,
        "reportCount": report_count,
        "coldStarts": cold_starts,
        "avgInitMs": avg_init_ms,
        "errors": errors,
        "throttles": cw_throttles,
        "avgMs": avg_ms,
        "p95Ms": p95_ms,
        "maxMs": max_ms,
        "memorySizeMb": mem_size_mb,
        "maxMemoryUsedMb": max_mem_used_mb,
        "memoryPct": mem_pct,
        "status": status,
        "truncated": truncated,
        "error": log_error,
        "reportPoints": report_points,
    })
}

/// Approach B (optimized):
/// 1. Discover `/aws/lambda/*` log groups (1 call)
/// 2. Batch-fetch `Invocations`, `Errors`, `Throttles` for ALL functions in 1 `get-metric-data` call
/// 3. Concurrently scan `REPORT RequestId:` logs ONLY for active functions (`Invocations > 0`)
pub fn analyze_lambda_overview(
    aws_cli: &str,
    profile: &str,
    region: &str,
    req: &LambdaOverviewRequest,
) -> Result<Value, PluginError> {
    const MAX_FUNCTIONS: usize = 60;
    let deadline = Instant::now() + Duration::from_secs(16);
    let mut logs_partial = false;

    let prefix = if req.log_group_prefix.trim().is_empty() {
        "/aws/lambda/"
    } else {
        req.log_group_prefix.trim()
    };

    let raw_groups = run_aws_json(
        aws_cli,
        &[
            "logs",
            "describe-log-groups",
            "--log-group-name-prefix",
            prefix,
            "--max-items",
            "100",
            "--region",
            region,
            "--profile",
            profile,
        ],
    )
    .map_err(|err| PluginError::new(-32000, format!("扫描 Lambda Log Groups 失败: {err}")))?;

    let filter_lower = req.name_filter.trim().to_ascii_lowercase();
    let mut targets: Vec<(String, String)> = raw_groups
        .get("logGroups")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g.get("logGroupName").and_then(Value::as_str))
                .map(|lg| {
                    let fn_name = lg.strip_prefix(prefix).unwrap_or(lg).to_string();
                    (lg.to_string(), fn_name)
                })
                .filter(|(_, fn_name)| {
                    filter_lower.is_empty() || fn_name.to_ascii_lowercase().contains(&filter_lower)
                })
                .collect()
        })
        .unwrap_or_default();

    targets.sort_by(|a, b| a.1.cmp(&b.1));
    let total_discovered = targets.len();
    let functions_truncated = targets.len() > MAX_FUNCTIONS;
    targets.truncate(MAX_FUNCTIONS);

    let (start, now) = resolve_time_window(
        req.start_time.as_deref(),
        req.end_time.as_deref(),
        req.minutes.clamp(5, 20_160),
    );
    let minutes = (now - start).num_minutes().max(1) as u32;
    let start_ms = start.timestamp_millis().to_string();
    let end_ms = now.timestamp_millis().to_string();
    let start_iso = start.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let end_iso = now.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let period_sec = ((now - start).num_seconds().max(60)).min(86_400);

    let fn_names: Vec<String> = targets.iter().map(|(_, f)| f.clone()).collect();
    let cw_map = fetch_lambda_cw_batch(
        aws_cli,
        profile,
        region,
        &fn_names,
        &start_iso,
        &end_iso,
        period_sec,
    );

    // Split idle vs active functions; only spawn log-scan threads for active functions
    let mut rows: Vec<Value> = Vec::with_capacity(targets.len());
    let mut active_targets: Vec<(&str, &str, i64, i64, i64)> = Vec::new();
    for (lg, fn_name) in &targets {
        let (inv, err, thr) = cw_map.get(fn_name).copied().unwrap_or((0, 0, 0));
        if inv > 0 || err > 0 {
            active_targets.push((lg.as_str(), fn_name.as_str(), inv, err, thr));
        } else {
            rows.push(analyze_single_lambda_logs(
                aws_cli, profile, region, lg, fn_name, &start_ms, &end_ms, inv, err, thr,
            ));
        }
    }

    // Prioritize erroring and highest-traffic functions before scanning logs under deadline
    active_targets.sort_by(|a, b| b.3.cmp(&a.3).then(b.2.cmp(&a.2)));

    for batch in active_targets.chunks(8) {
        if Instant::now() >= deadline {
            logs_partial = true;
            for &(lg, fn_name, inv, err, thr) in batch {
                let status = if err > 0 || thr > 0 {
                    "error"
                } else if inv > 0 {
                    "ok"
                } else {
                    "idle"
                };
                rows.push(json!({
                    "functionName": fn_name,
                    "logGroup": lg,
                    "status": status,
                    "invocations": inv,
                    "reportCount": 0,
                    "coldStarts": 0,
                    "errors": err,
                    "throttles": thr,
                    "avgMs": 0.0,
                    "p95Ms": 0.0,
                    "maxMs": 0.0,
                    "memorySizeMb": 0.0,
                    "maxMemoryUsedMb": 0.0,
                    "memoryPct": 0.0,
                    "logsSkipped": true,
                }));
            }
            continue;
        }
        let batch_res: Vec<Value> = thread::scope(|s| {
            let handles: Vec<_> = batch
                .iter()
                .map(|&(lg, fn_name, inv, err, thr)| {
                    let s_ms = start_ms.as_str();
                    let e_ms = end_ms.as_str();
                    s.spawn(move || {
                        analyze_single_lambda_logs(
                            aws_cli, profile, region, lg, fn_name, s_ms, e_ms, inv, err, thr,
                        )
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .collect()
        });
        rows.extend(batch_res);
    }

    rows.sort_by(|a, b| {
        let ea = a.get("errors").and_then(Value::as_i64).unwrap_or(0);
        let eb = b.get("errors").and_then(Value::as_i64).unwrap_or(0);
        let ia = a.get("invocations").and_then(Value::as_i64).unwrap_or(0);
        let ib = b.get("invocations").and_then(Value::as_i64).unwrap_or(0);
        eb.cmp(&ea).then(ib.cmp(&ia))
    });

    let active_functions = rows
        .iter()
        .filter(|r| r.get("invocations").and_then(Value::as_i64).unwrap_or(0) > 0)
        .count();
    let total_invocations: i64 = rows
        .iter()
        .filter_map(|r| r.get("invocations").and_then(Value::as_i64))
        .sum();
    let total_cold_starts: i64 = rows
        .iter()
        .filter_map(|r| r.get("coldStarts").and_then(Value::as_i64))
        .sum();
    let total_errors: i64 = rows
        .iter()
        .filter_map(|r| r.get("errors").and_then(Value::as_i64))
        .sum();
    let total_throttles: i64 = rows
        .iter()
        .filter_map(|r| r.get("throttles").and_then(Value::as_i64))
        .sum();
    let peak_mem_pct: f64 = rows
        .iter()
        .filter_map(|r| r.get("memoryPct").and_then(Value::as_f64))
        .fold(0.0_f64, f64::max);

    Ok(json!({
        "prefix": prefix,
        "minutes": minutes,
        "queriedAt": now.to_rfc3339(),
        "totalDiscovered": total_discovered,
        "scannedFunctions": rows.len(),
        "functionsTruncated": functions_truncated,
        "logsPartial": logs_partial,
        "summary": {
            "activeFunctions": active_functions,
            "totalInvocations": total_invocations,
            "totalColdStarts": total_cold_starts,
            "totalErrors": total_errors,
            "totalThrottles": total_throttles,
            "peakMemoryPct": peak_mem_pct,
        },
        "functions": rows,
    }))
}

#[derive(Debug)]
struct PromSample {
    name: String,
    labels: HashMap<String, String>,
    value: f64,
}

fn parse_prometheus_text(body: &str) -> Vec<PromSample> {
    let mut out = Vec::new();
    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (metric_part, val_part) = match line.rfind(char::is_whitespace) {
            Some(idx) => (line[..idx].trim(), line[idx..].trim()),
            None => continue,
        };
        let value: f64 = match val_part.parse::<f64>() {
            Ok(v) if v.is_finite() => v,
            _ => continue,
        };

        let (name, labels) = if let Some(brace_start) = metric_part.find('{') {
            let name = metric_part[..brace_start].trim().to_string();
            let brace_end = metric_part.rfind('}').unwrap_or(metric_part.len());
            let inner = &metric_part[brace_start + 1..brace_end];
            let labels = parse_prom_labels(inner);
            (name, labels)
        } else {
            (metric_part.to_string(), HashMap::new())
        };

        out.push(PromSample { name, labels, value });
    }
    out
}

fn parse_prom_labels(inner: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let bytes = inner.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b',' || bytes[i].is_ascii_whitespace()) {
            i += 1;
        }
        let k_start = i;
        while i < bytes.len() && bytes[i] != b'=' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let key = inner[k_start..i].trim().to_string();
        i += 1; // skip '='
        if i >= bytes.len() || bytes[i] != b'"' {
            break;
        }
        i += 1; // skip opening '"'
        let mut val = String::new();
        while i < bytes.len() && bytes[i] != b'"' {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 1;
            }
            val.push(bytes[i] as char);
            i += 1;
        }
        if i < bytes.len() {
            i += 1; // skip closing '"'
        }
        if !key.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

/// Live-scrape a JVM Prometheus JMX Exporter endpoint (e.g. http://127.0.0.1:9010/metrics).
/// Strictly read-only HTTP GET with http/https scheme validation.
pub fn fetch_jvm_metrics(url: &str) -> Value {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return json!({
            "available": false,
            "url": url,
            "error": "READONLY_GUARD_BLOCKED: JVM 指标地址仅支持 http:// 或 https:// GET 请求",
        });
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5))
        .build();
    let resp = match agent.get(trimmed).call() {
        Ok(r) => r,
        Err(err) => {
            return json!({
                "available": false,
                "url": url,
                "error": format!("抓取失败: {err}"),
            });
        }
    };
    let body = match resp.into_string() {
        Ok(s) => s,
        Err(err) => {
            return json!({
                "available": false,
                "url": url,
                "error": format!("读取响应失败: {err}"),
            });
        }
    };

    let samples = parse_prometheus_text(&body);
    let get_val = |name: &str, filter: Option<(&str, &str)>| -> f64 {
        samples
            .iter()
            .find(|s| {
                s.name == name
                    && match filter {
                        Some((k, v)) => s.labels.get(k).map(String::as_str) == Some(v),
                        None => true,
                    }
            })
            .map(|s| s.value)
            .unwrap_or(0.0)
    };
    let get_labels = |name: &str| -> HashMap<String, String> {
        samples
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.labels.clone())
            .unwrap_or_default()
    };
    let mib = |b: f64| -> f64 { (b / (1024.0 * 1024.0) * 100.0).round() / 100.0 };

    let young_cnt = get_val("jvm_gc_collection_seconds_count", Some(("gc", "G1 Young Generation")));
    let young_sum = get_val("jvm_gc_collection_seconds_sum", Some(("gc", "G1 Young Generation")));
    let old_cnt = get_val("jvm_gc_collection_seconds_count", Some(("gc", "G1 Old Generation")));
    let old_sum = get_val("jvm_gc_collection_seconds_sum", Some(("gc", "G1 Old Generation")));

    let code_used: f64 = samples
        .iter()
        .filter(|s| {
            s.name == "jvm_memory_pool_bytes_used"
                && s.labels.get("pool").map(|p| p.starts_with("CodeHeap")).unwrap_or(false)
        })
        .map(|s| s.value)
        .sum();
    let code_max: f64 = samples
        .iter()
        .filter(|s| {
            s.name == "jvm_memory_pool_bytes_max"
                && s.value > 0.0
                && s.labels.get("pool").map(|p| p.starts_with("CodeHeap")).unwrap_or(false)
        })
        .map(|s| s.value)
        .sum();

    let mut thread_states = serde_json::Map::new();
    for st in ["RUNNABLE", "TIMED_WAITING", "WAITING", "BLOCKED", "NEW", "TERMINATED"] {
        thread_states.insert(
            st.to_string(),
            json!(get_val("jvm_threads_state", Some(("state", st))) as i64),
        );
    }

    json!({
        "available": true,
        "url": trimmed,
        "rawBytes": body.len(),
        "scrapedAt": Utc::now().to_rfc3339(),
        "info": get_labels("jvm_info"),
        "exporter": get_labels("jmx_exporter_build_info"),
        "scrapeDurationMs": (get_val("jmx_scrape_duration_seconds", None) * 1000.0 * 100.0).round() / 100.0,
        "uptimeHours": (get_val("jvm_runtime_uptime_ms", None) / 3_600_000.0 * 100.0).round() / 100.0,
        "cpu": {
            "availableProcessors": get_val("os_available_processors", None) as i64,
            "loadAvg": (get_val("os_system_load_average", None) * 1000.0).round() / 1000.0,
            "processCpuLoadPct": (get_val("os_process_cpu_load", None) * 100.0 * 1000.0).round() / 1000.0,
            "processCpuSecondsTotal": (get_val("process_cpu_seconds_total", None) * 100.0).round() / 100.0,
        },
        "fds": {
            "open": get_val("process_open_fds", None) as i64,
            "max": get_val("process_max_fds", None) as i64,
        },
        "memoryMib": {
            "rss": mib(get_val("process_resident_memory_bytes", None)),
            "osTotal": mib(get_val("os_total_physical_memory_bytes", None)),
            "osFree": mib(get_val("os_free_physical_memory_bytes", None)),
            "swapTotal": mib(get_val("os_total_swap_space_bytes", None)),
            "heapUsed": mib(get_val("jvm_memory_bytes_used", Some(("area", "heap")))),
            "heapCommitted": mib(get_val("jvm_memory_bytes_committed", Some(("area", "heap")))),
            "heapMax": mib(get_val("jvm_memory_bytes_max", Some(("area", "heap")))),
            "nonheapUsed": mib(get_val("jvm_memory_bytes_used", Some(("area", "nonheap")))),
            "oldUsed": mib(get_val("jvm_memory_pool_bytes_used", Some(("pool", "G1 Old Gen")))),
            "oldMax": mib(get_val("jvm_memory_pool_bytes_max", Some(("pool", "G1 Old Gen")))),
            "oldAfterGc": mib(get_val("jvm_memory_pool_collection_used_bytes", Some(("pool", "G1 Old Gen")))),
            "edenUsed": mib(get_val("jvm_memory_pool_bytes_used", Some(("pool", "G1 Eden Space")))),
            "edenCommitted": mib(get_val("jvm_memory_pool_bytes_committed", Some(("pool", "G1 Eden Space")))),
            "survivorUsed": mib(get_val("jvm_memory_pool_bytes_used", Some(("pool", "G1 Survivor Space")))),
            "metaspaceUsed": mib(get_val("jvm_memory_pool_bytes_used", Some(("pool", "Metaspace")))),
            "metaspaceCommitted": mib(get_val("jvm_memory_pool_bytes_committed", Some(("pool", "Metaspace")))),
            "compressedClassUsed": mib(get_val("jvm_memory_pool_bytes_used", Some(("pool", "Compressed Class Space")))),
            "compressedClassMax": mib(get_val("jvm_memory_pool_bytes_max", Some(("pool", "Compressed Class Space")))),
            "codeheapUsed": mib(code_used),
            "codeheapMax": mib(code_max),
            "directUsed": mib(get_val("jvm_buffer_pool_used_bytes", Some(("pool", "direct")))),
            "directBuffers": get_val("jvm_buffer_pool_used_buffers", Some(("pool", "direct"))) as i64,
            "mappedUsed": mib(get_val("jvm_buffer_pool_used_bytes", Some(("pool", "mapped")))),
            "mappedBuffers": get_val("jvm_buffer_pool_used_buffers", Some(("pool", "mapped"))) as i64,
        },
        "gc": {
            "youngCount": young_cnt as i64,
            "youngSumS": (young_sum * 1000.0).round() / 1000.0,
            "youngAvgMs": if young_cnt > 0.0 { ((young_sum / young_cnt) * 1000.0 * 100.0).round() / 100.0 } else { 0.0 },
            "oldCount": old_cnt as i64,
            "oldSumS": (old_sum * 1000.0).round() / 1000.0,
            "pendingFinalization": get_val("jvm_memory_objects_pending_finalization", None) as i64,
        },
        "threads": {
            "current": get_val("jvm_threads_current", None) as i64,
            "daemon": get_val("jvm_threads_daemon", None) as i64,
            "peak": get_val("jvm_threads_peak", None) as i64,
            "startedTotal": get_val("jvm_threads_started_total", None) as i64,
            "deadlocked": get_val("jvm_threads_deadlocked", None) as i64,
            "states": Value::Object(thread_states),
        },
        "classes": {
            "loadedCurrent": get_val("jvm_classes_currently_loaded", None) as i64,
            "unloadedTotal": get_val("jvm_classes_unloaded_total", None) as i64,
        }
    })
}

pub fn fetch_public_ip() -> Value {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout_read(Duration::from_secs(3))
        .build();

    let endpoints: [(&str, bool); 4] = [
        ("https://api.ipify.org?format=json", true),
        ("https://api.ipify.org", false),
        ("https://checkip.amazonaws.com", false),
        ("https://ifconfig.me/ip", false),
    ];

    let mut last_err = String::new();
    for (url, is_json) in endpoints {
        match agent.get(url).call() {
            Ok(resp) => {
                let text = match resp.into_string() {
                    Ok(s) => s,
                    Err(e) => {
                        last_err = format!("{url}: {e}");
                        continue;
                    }
                };
                let candidate = if is_json {
                    serde_json::from_str::<Value>(&text)
                        .ok()
                        .and_then(|v| v.get("ip").and_then(Value::as_str).map(|s| s.to_string()))
                        .unwrap_or_default()
                } else {
                    text
                };
                let trimmed = candidate.trim();
                if trimmed.parse::<std::net::IpAddr>().is_ok() {
                    return json!({
                        "ok": true,
                        "ip": trimmed,
                        "source": url,
                    });
                }
                last_err = format!("{url}: invalid IP response");
            }
            Err(e) => {
                last_err = format!("{url}: {e}");
            }
        }
    }

    json!({
        "ok": false,
        "error": if last_err.is_empty() {
            "Failed to fetch public IP".to_string()
        } else {
            last_err
        },
    })
}

#[cfg(test)]
mod tests {
    use super::{
        compute_api_log_stats, parse_lambda_report_line, parse_prometheus_text,
        resolve_time_window, validate_readonly_aws_command,
    };

    #[test]
    fn parses_jmx_exporter_lines() {
        let sample = r#"
# HELP jvm_memory_bytes_used Used bytes
jvm_memory_bytes_used{area="heap",} 1.91989688E8
jvm_threads_state{state="RUNNABLE",} 10.0
os_system_load_average 0.02
"#;
        let parsed = parse_prometheus_text(sample);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].name, "jvm_memory_bytes_used");
        assert_eq!(parsed[0].labels.get("area").map(String::as_str), Some("heap"));
        assert!((parsed[0].value - 191989688.0).abs() < 1.0);
        assert_eq!(parsed[1].labels.get("state").map(String::as_str), Some("RUNNABLE"));
        assert!((parsed[2].value - 0.02).abs() < 1e-6);
    }

    #[test]
    fn readonly_guard_allows_queries_and_blocks_mutations() {
        assert!(validate_readonly_aws_command(&["ecs", "describe-services"]).is_ok());
        assert!(validate_readonly_aws_command(&["cloudwatch", "get-metric-statistics"]).is_ok());
        assert!(validate_readonly_aws_command(&["logs", "start-query"]).is_ok());

        assert!(validate_readonly_aws_command(&["ec2", "terminate-instances"]).is_err());
        assert!(validate_readonly_aws_command(&["rds", "delete-db-instance"]).is_err());
        assert!(validate_readonly_aws_command(&["ecs", "update-service"]).is_err());
        assert!(validate_readonly_aws_command(&["s3api", "put-object"]).is_err());
        assert!(validate_readonly_aws_command(&["iam", "create-user"]).is_err());
    }

    #[test]
    fn computes_api_start_end_latency_stats() {
        let events = vec![
            (
                1000,
                "[] INFO 2026-12-27 17:15:40.766 vert.x-eventloop-thread-2 18.182.39.119 /api/web/welfare/order/unConfirmOrderAlertMail GET  start called from Web".to_string(),
            ),
            (
                1019,
                "[] INFO 2026-12-27 17:15:40.785 vert.x-eventloop-thread-2 18.182.39.119 /api/web/welfare/order/unConfirmOrderAlertMail GET  end called from Web".to_string(),
            ),
            (
                2000,
                "[] INFO 2026-12-27 17:16:00.000 vert.x-eventloop-thread-2 10.0.10.152 /api/v1/web/welfare/common/maintenance/status GET  start called from Web".to_string(),
            ),
            (
                2000,
                "[] INFO 2026-12-27 17:16:00.000 vert.x-eventloop-thread-2 10.0.10.152 /api/v1/web/welfare/common/maintenance/status GET  end called from Web".to_string(),
            ),
        ];
        let stats = compute_api_log_stats(&events, "", false);
        assert_eq!(stats["overall"]["totalCalls"], 2);
        assert_eq!(stats["overall"]["maxMs"], 19);

        let filtered = compute_api_log_stats(&events, "", true);
        assert_eq!(filtered["overall"]["totalCalls"], 1);
        assert_eq!(filtered["overall"]["avgMs"], 19.0);
    }

    #[test]
    fn separates_pod_ip_from_client_ip_and_pairs_per_pod() {
        let events = vec![
            (
                1000,
                "[192.168.30.136] INFO 2026-12-28 16:10:32.000 vert.x-eventloop-thread-2 106.129.37.75 /api/web/test POST start called from app".to_string(),
            ),
            (
                1010,
                "[192.168.40.191] INFO 2026-12-28 16:10:32.010 vert.x-eventloop-thread-2 106.129.37.75 /api/web/test POST start called from app".to_string(),
            ),
            (
                1050,
                "[192.168.40.191] INFO 2026-12-28 16:10:32.050 vert.x-eventloop-thread-2 106.129.37.75 /api/web/test POST end called from app".to_string(),
            ),
            (
                1100,
                "[192.168.30.136] INFO 2026-12-28 16:10:32.100 vert.x-eventloop-thread-2 106.129.37.75 /api/web/test POST end called from app".to_string(),
            ),
        ];
        let stats = compute_api_log_stats(&events, "", false);
        assert_eq!(stats["overall"]["totalCalls"], 2);
        assert_eq!(stats["ipCatalog"], serde_json::json!(["106.129.37.75"]));
        let pods = stats["podCatalog"].as_array().unwrap();
        assert_eq!(pods.len(), 2);
        assert_eq!(stats["overall"]["minMs"], 40);
        assert_eq!(stats["overall"]["maxMs"], 100);
    }

    #[test]
    fn parses_lambda_report_lines() {
        let line = "REPORT RequestId: abc-123\tDuration: 128.45 ms\tBilled Duration: 129 ms\tMemory Size: 256 MB\tMax Memory Used: 94 MB\tInit Duration: 312.50 ms\tStatus: error";
        let s = parse_lambda_report_line(line).expect("should parse REPORT line");
        assert!((s.duration_ms - 128.45).abs() < 1e-6);
        assert!((s.memory_size_mb - 256.0).abs() < 1e-6);
        assert!((s.max_memory_used_mb - 94.0).abs() < 1e-6);
        assert!((s.init_duration_ms.unwrap() - 312.50).abs() < 1e-6);
        assert!(s.has_error_status);
    }

    #[test]
    fn resolves_relative_and_absolute_time_windows() {
        let (s, e) = resolve_time_window(
            Some("2026-12-27T01:00:00Z"),
            Some("2026-12-27T03:30:00Z"),
            60,
        );
        assert_eq!((e - s).num_minutes(), 150);

        let (rs, re) = resolve_time_window(None, None, 30);
        assert_eq!((re - rs).num_minutes(), 30);
    }
}
