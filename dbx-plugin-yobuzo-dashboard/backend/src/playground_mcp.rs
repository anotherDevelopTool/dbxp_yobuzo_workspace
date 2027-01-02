use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use serde_json::{json, Map, Value};

use crate::config;
use crate::playground;

const MAX_RESPONSE_BYTES: usize = 32 * 1024;
const MAX_STEPS: usize = 10;
const MAX_FINALLY_STEPS: usize = 5;
const MAX_DELAY_MS: u64 = 120_000;

/// Convert Unix epoch seconds to UTC (or JST +9h with `tz_offset_secs`) calendar date-time.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

fn format_epoch_jst(secs: i64, date_only: bool, time_override: Option<&str>) -> String {
    // JST = UTC+9 (matching Yobuzo backend Japan timezone)
    let jst = secs + 9 * 3600;
    let days = jst.div_euclid(86_400);
    let rem = jst.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    if date_only {
        return format!("{y:04}-{m:02}-{d:02}");
    }
    if let Some(t) = time_override {
        return format!("{y:04}-{m:02}-{d:02} {t}");
    }
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}")
}

fn pseudo_uuid_v4() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tid = std::thread::current().id();
    let hash_input = format!("{nanos:?}-{tid:?}-{}", std::process::id());
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    for b in hash_input.bytes() {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x0100_0000_01b3);
        h2 = h2.wrapping_mul(0x0001_0000_01b3) ^ (b as u64);
    }
    let b = ((h1 ^ nanos as u64) & 0xffff_ffff_ffff_ffff).to_be_bytes();
    let c = ((h2 ^ (nanos >> 32) as u64) & 0xffff_ffff_ffff_ffff).to_be_bytes();
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-4{:01x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6] & 0x0f, b[7],
        (c[0] & 0x3f) | 0x80, c[1], c[2], c[3], c[4], c[5], c[6], c[7]
    )
}

fn parse_time_offset_secs(offset_raw: &str) -> i64 {
    let s = offset_raw.trim();
    if s.is_empty() {
        return 0;
    }
    let (sign, rest) = if let Some(r) = s.strip_prefix('+') {
        (1i64, r)
    } else if let Some(r) = s.strip_prefix('-') {
        (-1i64, r)
    } else {
        (1i64, s)
    };
    let (num_str, unit) = rest
        .find(|c: char| !c.is_ascii_digit())
        .map(|i| (&rest[..i], &rest[i..]))
        .unwrap_or((rest, "s"));
    let n: i64 = num_str.parse().unwrap_or(0);
    let mul = match unit.to_ascii_lowercase().as_str() {
        "d" => 86_400,
        "h" => 3_600,
        "m" => 60,
        _ => 1,
    };
    sign * n * mul
}

fn resolve_template_str(input: &str, vars: &BTreeMap<String, Value>) -> String {
    if !input.contains("{{") {
        return input.to_string();
    }
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("}}") {
            let expr = after[..end].trim();
            if expr.eq_ignore_ascii_case("uuid") {
                out.push_str(&pseudo_uuid_v4());
            } else if expr.eq_ignore_ascii_case("timestamp") {
                out.push_str(&now_secs.to_string());
            } else if let Some(spec) = expr.strip_prefix("now") {
                let mut parts = spec.trim().splitn(2, ' ');
                let off_or_time = parts.next().unwrap_or("");
                let maybe_time = parts.next();
                if off_or_time.starts_with('+') || off_or_time.starts_with('-') {
                    let delta = parse_time_offset_secs(off_or_time);
                    out.push_str(&format_epoch_jst(now_secs + delta, false, maybe_time));
                } else if off_or_time.is_empty() {
                    out.push_str(&format_epoch_jst(now_secs, false, maybe_time));
                } else {
                    out.push_str(&format_epoch_jst(now_secs, false, Some(off_or_time)));
                }
            } else if let Some(spec) = expr.strip_prefix("date") {
                let delta = parse_time_offset_secs(spec);
                out.push_str(&format_epoch_jst(now_secs + delta, true, None));
            } else if let Some(v) = vars.get(expr) {
                out.push_str(&value_to_param_str(v));
            } else {
                out.push_str("{{");
                out.push_str(expr);
                out.push_str("}}");
            }
            rest = &after[end + 2..];
        } else {
            out.push_str("{{");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn resolve_templates_in_value(val: &Value, vars: &BTreeMap<String, Value>) -> Value {
    match val {
        Value::String(s) => Value::String(resolve_template_str(s, vars)),
        Value::Array(arr) => {
            Value::Array(arr.iter().map(|v| resolve_templates_in_value(v, vars)).collect())
        }
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                out.insert(k.clone(), resolve_templates_in_value(v, vars));
            }
            Value::Object(out)
        }
        _ => val.clone(),
    }
}

fn values_equal_loose(actual: &Value, expected: &Value) -> bool {
    if actual == expected {
        return true;
    }
    match (actual, expected) {
        (Value::String(a), Value::Number(b)) => a.trim() == b.to_string(),
        (Value::Number(a), Value::String(b)) => a.to_string() == b.trim(),
        (Value::Bool(a), Value::String(b)) => a.to_string().eq_ignore_ascii_case(b.trim()),
        (Value::String(a), Value::Bool(b)) => a.trim().eq_ignore_ascii_case(&b.to_string()),
        _ => false,
    }
}

fn evaluate_expect(
    parsed_body: Option<&Value>,
    expect_obj: &Map<String, Value>,
    vars: &BTreeMap<String, Value>,
) -> (Vec<Value>, bool) {
    let mut results = Vec::new();
    let mut all_passed = true;
    for (path, raw_rule) in expect_obj {
        let rule = resolve_templates_in_value(raw_rule, vars);
        let actual = parsed_body.and_then(|pb| extract_by_dot_path(pb, path));
        let (ok, reason) = match (&actual, &rule) {
            (act, Value::Object(ops))
                if ops.keys().any(|k| k.starts_with('$')) =>
            {
                let mut op_ok = true;
                let mut reasons = Vec::new();
                for (op, expected) in ops {
                    match op.as_str() {
                        "$eq" => {
                            if !act.as_ref().map(|a| values_equal_loose(a, expected)).unwrap_or(false) {
                                op_ok = false;
                                reasons.push(format!("expected == {expected}"));
                            }
                        }
                        "$ne" => {
                            if act.as_ref().map(|a| values_equal_loose(a, expected)).unwrap_or(false) {
                                op_ok = false;
                                reasons.push(format!("expected != {expected}"));
                            }
                        }
                        "$exists" => {
                            let want = expected.as_bool().unwrap_or(true);
                            let has = act.is_some() && !matches!(act, Some(Value::Null));
                            if has != want {
                                op_ok = false;
                                reasons.push(format!("expected exists={want}"));
                            }
                        }
                        "$in" => {
                            let hit = expected
                                .as_array()
                                .map(|arr| {
                                    act.as_ref()
                                        .map(|a| arr.iter().any(|e| values_equal_loose(a, e)))
                                        .unwrap_or(false)
                                })
                                .unwrap_or(false);
                            if !hit {
                                op_ok = false;
                                reasons.push(format!("expected in {expected}"));
                            }
                        }
                        "$contains" => {
                            let needle = value_to_param_str(expected);
                            let hit = act
                                .as_ref()
                                .map(|a| value_to_param_str(a).contains(&needle))
                                .unwrap_or(false);
                            if !hit {
                                op_ok = false;
                                reasons.push(format!("expected contains '{needle}'"));
                            }
                        }
                        _ => {}
                    }
                }
                (op_ok, reasons.join("; "))
            }
            (Some(a), expected) => {
                let ok = values_equal_loose(a, expected);
                (ok, if ok { String::new() } else { format!("expected {expected}, got {a}") })
            }
            (None, Value::Null) => (true, String::new()),
            (None, expected) => (false, format!("path not found (expected {expected})")),
        };
        if !ok {
            all_passed = false;
        }
        results.push(json!({
            "path": path,
            "expected": rule,
            "actual": actual.unwrap_or(Value::Null),
            "ok": ok,
            "reason": reason,
        }));
    }
    (results, all_passed)
}

fn state_path() -> PathBuf {
    config::data_dir().join("playground-state.json")
}

fn load_catalog_value() -> Result<Value, String> {
    let res = playground::get_catalog().map_err(|e| e.message)?;
    if let Some(raw) = res.get("catalogJson").and_then(Value::as_str) {
        return serde_json::from_str(raw).map_err(|e| format!("解析 api-catalog.json 失败: {e}"));
    }
    res.get("catalog")
        .cloned()
        .ok_or_else(|| "无法读取 API Catalog".to_string())
}

fn load_state_value() -> Value {
    let p = state_path();
    if !p.is_file() {
        return json!({});
    }
    fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or_else(|| json!({}))
}

fn save_state_value(state: &Value) -> Result<(), String> {
    let p = state_path();
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    let text = serde_json::to_string_pretty(state).map_err(|e| format!("序列化失败: {e}"))?;
    fs::write(&p, text).map_err(|e| format!("写入 playground-state.json 失败: {e}"))
}

fn is_test_host(url_str: &str) -> bool {
    let low = url_str.trim().to_ascii_lowercase();
    let rest = low
        .strip_prefix("https://")
        .or_else(|| low.strip_prefix("http://"))
        .unwrap_or(&low);
    let authority = rest.split('/').next().unwrap_or("");
    let host = if let Some(after_at) = authority.rsplit('@').next() {
        after_at
    } else {
        authority
    };
    let host_no_port = if host.starts_with('[') {
        host.split(']').next().unwrap_or("").trim_start_matches('[')
    } else {
        host.split(':').next().unwrap_or("")
    };
    host_no_port == "127.0.0.1"
        || host_no_port == "localhost"
        || host_no_port == "::1"
        || host_no_port == "user.yobuzo-staging.jp"
        || host_no_port.ends_with(".yobuzo-staging.jp")
}

fn is_jwt(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3 && parts[0].starts_with("eyJ") && parts[1].starts_with("eyJ")
}

const MAX_FIELD_BYTES: usize = 2048;

fn is_base64_chars(s: &str) -> bool {
    let mut non_ws = 0usize;
    for b in s.bytes() {
        if matches!(b, b'\r' | b'\n' | b' ' | b'\t') {
            continue;
        }
        if !(b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'_' | b'-')) {
            return false;
        }
        non_ws += 1;
    }
    non_ws > 0
}

fn is_media_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    [
        "base64",
        "image",
        "img",
        "photo",
        "avatar",
        "thumbnail",
        "thumb",
        "icon",
        "pdf",
        "attachment",
        "filecontent",
        "binary",
        "signature",
    ]
    .iter()
    .any(|kw| k.contains(kw))
}

fn is_base64_like(key: &str, val: &str) -> bool {
    let s = val.trim();
    if s.len() < 120 {
        return false;
    }
    let low = s.to_ascii_lowercase();
    if low.starts_with("data:") && low.contains(";base64,") {
        return true;
    }
    if is_jwt(s) {
        return false;
    }
    if is_media_key(key) && is_base64_chars(s) {
        return true;
    }
    if s.len() >= 256 && is_base64_chars(s) {
        return true;
    }
    false
}

fn format_b64_placeholder(len: usize) -> String {
    let approx_kb = (len as f64 * 0.75) / 1024.0;
    format!("[base64 omitted: {:.1} KB]", approx_kb)
}

fn is_token_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    matches!(
        k.as_str(),
        "token" | "accesstoken" | "access_token" | "idtoken" | "id_token" | "refreshtoken" | "jwt" | "authorization"
    )
}

fn trim_body_str_for_agent(body_opt: &Option<String>) -> Value {
    let Some(raw) = body_opt.as_deref() else {
        return Value::Null;
    };
    if let Ok(parsed) = serde_json::from_str::<Value>(raw) {
        return trim_json_for_agent(&parsed, "body", false);
    }
    if is_base64_like("body", raw) {
        return Value::String(format_b64_placeholder(raw.len()));
    }
    if raw.len() > MAX_FIELD_BYTES {
        let mut end = MAX_FIELD_BYTES;
        while end > 0 && !raw.is_char_boundary(end) {
            end -= 1;
        }
        let kb = raw.len() as f64 / 1024.0;
        return Value::String(format!("{} ...[truncated: {:.1} KB]", &raw[..end], kb));
    }
    Value::String(raw.to_string())
}

/// Recursively sanitize response JSON for Agent consumption:
/// - Replace base64 image/file blobs with size placeholders (JWTs kept intact)
/// - Cap non-token oversized strings (>2KB) to prevent HTML/SVG/stacktrace bloat
/// - Truncate arrays to first element + count summary when `full_arrays == false`
fn trim_json_for_agent(val: &Value, key: &str, full_arrays: bool) -> Value {
    match val {
        Value::String(s) => {
            if is_base64_like(key, s) {
                Value::String(format_b64_placeholder(s.len()))
            } else if !is_token_key(key) && !is_jwt(s.trim()) && s.len() > MAX_FIELD_BYTES {
                let mut end = MAX_FIELD_BYTES;
                while end > 0 && !s.is_char_boundary(end) {
                    end -= 1;
                }
                let kb = s.len() as f64 / 1024.0;
                Value::String(format!("{} ...[truncated: {:.1} KB]", &s[..end], kb))
            } else {
                val.clone()
            }
        }
        Value::Array(arr) => {
            if full_arrays || arr.len() <= 1 {
                Value::Array(
                    arr.iter()
                        .map(|it| trim_json_for_agent(it, key, full_arrays))
                        .collect(),
                )
            } else {
                let first = trim_json_for_agent(&arr[0], key, full_arrays);
                let total = arr.len();
                let omitted = total - 1;
                json!([
                    first,
                    {
                        "__truncatedArray": true,
                        "total": total,
                        "omitted": omitted
                    }
                ])
            }
        }
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                out.insert(k.clone(), trim_json_for_agent(v, k, full_arrays));
            }
            Value::Object(out)
        }
        _ => val.clone(),
    }
}

fn extract_route_tables(route: &Value) -> Vec<String> {
    let mut set = HashSet::new();
    if let Some(arr) = route.get("tables").and_then(Value::as_array) {
        for t in arr {
            if let Some(s) = t.as_str() {
                set.insert(s.to_string());
            }
        }
    }
    if let Some(db) = route.get("dbTables").and_then(Value::as_array) {
        for t in db {
            if let Some(s) = t.as_str() {
                set.insert(s.to_string());
            }
        }
    }
    if let Some(actions) = route.get("actions").and_then(Value::as_array) {
        for a in actions {
            if let Some(sqls) = a.get("sqls").and_then(Value::as_array) {
                for sq in sqls {
                    if let Some(tbls) = sq.get("tables").and_then(Value::as_array) {
                        for t in tbls {
                            if let Some(s) = t.as_str() {
                                set.insert(s.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    let mut list: Vec<String> = set.into_iter().collect();
    list.sort();
    list
}

fn extract_route_sf_objects(route: &Value) -> Vec<String> {
    let mut set = HashSet::new();
    if let Some(calls) = route.get("salesforceCalls").and_then(Value::as_array) {
        for c in calls {
            if let Some(s) = c.get("object").and_then(Value::as_str) {
                set.insert(s.to_string());
            }
            if let Some(soqls) = c.get("soqls").and_then(Value::as_array) {
                for sq in soqls {
                    if let Some(s) = sq.get("object").and_then(Value::as_str) {
                        set.insert(s.to_string());
                    }
                }
            }
            if let Some(dmls) = c.get("dmlOps").and_then(Value::as_array) {
                for d in dmls {
                    if let Some(s) = d.get("object").and_then(Value::as_str) {
                        set.insert(s.to_string());
                    }
                }
            }
            if let Some(muts) = c.get("mutatedObjects").and_then(Value::as_array) {
                for m in muts {
                    if let Some(s) = m.as_str() {
                        set.insert(s.to_string());
                    }
                }
            }
        }
    }
    let mut list: Vec<String> = set.into_iter().collect();
    list.sort();
    list
}

fn route_apps(route: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(arr) = route.get("apps").and_then(Value::as_array) {
        for a in arr {
            if let Some(s) = a.as_str() {
                if !out.contains(&s.to_string()) {
                    out.push(s.to_string());
                }
            }
        }
    }
    if out.is_empty() {
        if let Some(arr) = route.get("appUsages").and_then(Value::as_array) {
            for u in arr {
                if let Some(s) = u.get("app").and_then(Value::as_str) {
                    if !out.contains(&s.to_string()) {
                        out.push(s.to_string());
                    }
                }
            }
        }
    }
    if out.is_empty() {
        if let Some(arr) = route.get("frontends").and_then(Value::as_array) {
            for f in arr {
                if let Some(s) = f.get("app").and_then(Value::as_str) {
                    if !out.contains(&s.to_string()) {
                        out.push(s.to_string());
                    }
                }
            }
        }
    }
    out
}

fn route_handler(route: &Value) -> Value {
    route
        .get("handler")
        .or_else(|| route.get("handlerFile"))
        .or_else(|| route.get("backend").and_then(|b| b.get("handlerFile")))
        .cloned()
        .unwrap_or(Value::Null)
}

fn is_likely_login_route(route: &Value) -> bool {
    let p = route
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    p.contains("/login") || p.contains("/signin") || p.contains("/sign-in") || p.ends_with("/auth")
}

fn route_mutates_data(route: &Value) -> bool {
    if let Some(b) = route.get("mutatesData").and_then(Value::as_bool) {
        if b {
            return true;
        }
    }
    let m = route
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("GET")
        .to_ascii_uppercase();
    if matches!(m.as_str(), "PUT" | "DELETE" | "PATCH") {
        return true;
    }
    if m == "POST" && !is_likely_login_route(route) {
        // Treat POST without explicit read-only signal as write for safety
        let p = route
            .get("path")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let looks_query = p.contains("/get")
            || p.contains("/list")
            || p.contains("/search")
            || p.contains("/find")
            || p.contains("/summary");
        return !looks_query;
    }
    false
}

fn find_route<'a>(routes: &'a [Value], spec: &str) -> Option<&'a Value> {
    let target = spec.trim();
    if target.is_empty() {
        return None;
    }
    // 1. Exact id match
    if let Some(r) = routes
        .iter()
        .find(|r| r.get("id").and_then(Value::as_str) == Some(target))
    {
        return Some(r);
    }
    // 2. "METHOD /path" match
    let mut parts = target.splitn(2, char::is_whitespace);
    let first = parts.next().unwrap_or("");
    let second = parts.next().map(str::trim);
    if let Some(path_part) = second {
        let m_upper = first.to_ascii_uppercase();
        if let Some(r) = routes.iter().find(|r| {
            r.get("method")
                .and_then(Value::as_str)
                .map(|m| m.eq_ignore_ascii_case(&m_upper))
                .unwrap_or(false)
                && r.get("path").and_then(Value::as_str) == Some(path_part)
        }) {
            return Some(r);
        }
    }
    // 3. Exact path match
    routes
        .iter()
        .find(|r| r.get("path").and_then(Value::as_str) == Some(target))
}

fn build_route_summary(r: &Value) -> Value {
    json!({
        "id": r.get("id").cloned().unwrap_or(Value::Null),
        "method": r.get("method").cloned().unwrap_or(Value::Null),
        "path": r.get("path").cloned().unwrap_or(Value::Null),
        "apps": route_apps(r),
        "summary": r.get("summary").or_else(|| r.get("operationId")).cloned().unwrap_or(Value::Null),
        "handlerFile": route_handler(r),
        "tables": extract_route_tables(r),
        "sfObjects": extract_route_sf_objects(r),
        "mutatesData": route_mutates_data(r),
        "requiresAuth": r.get("requiresAuth").and_then(Value::as_bool).unwrap_or(true),
    })
}

pub fn search_api_catalog(args: &Value) -> Result<Value, String> {
    let catalog = load_catalog_value()?;
    let routes = catalog
        .get("routes")
        .and_then(Value::as_array)
        .ok_or_else(|| "Catalog 中缺少 routes 数组".to_string())?;

    let query_tokens: Vec<String> = args
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let app_filter = args
        .get("app")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty());
    let table_filter = args
        .get("table")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let sobject_filter = args
        .get("sobject")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let mutates_filter = args.get("mutatesData").and_then(Value::as_bool);
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 80) as usize;

    let mut matches = Vec::new();
    for r in routes {
        let apps = route_apps(r);
        if let Some(ref af) = app_filter {
            if !apps.iter().any(|a| a.to_ascii_uppercase().contains(af)) {
                continue;
            }
        }
        let tables = extract_route_tables(r);
        if let Some(ref tf) = table_filter {
            if !tables.iter().any(|t| t.to_ascii_lowercase().contains(tf)) {
                continue;
            }
        }
        let sf_objs = extract_route_sf_objects(r);
        if let Some(ref sf) = sobject_filter {
            if !sf_objs.iter().any(|o| o.to_ascii_lowercase().contains(sf)) {
                continue;
            }
        }
        if let Some(mf) = mutates_filter {
            if route_mutates_data(r) != mf {
                continue;
            }
        }
        if !query_tokens.is_empty() {
            let hay = format!(
                "{} {} {} {} {} {} {}",
                r.get("method").and_then(Value::as_str).unwrap_or(""),
                r.get("path").and_then(Value::as_str).unwrap_or(""),
                r.get("summary").and_then(Value::as_str).unwrap_or(""),
                r.get("operationId").and_then(Value::as_str).unwrap_or(""),
                route_handler(r).as_str().unwrap_or(""),
                tables.join(" "),
                sf_objs.join(" "),
            )
            .to_ascii_lowercase();
            if !query_tokens.iter().all(|tk| hay.contains(tk)) {
                continue;
            }
        }
        matches.push(build_route_summary(r));
    }

    let total = matches.len();
    matches.truncate(limit);
    Ok(json!({
        "totalMatched": total,
        "returned": matches.len(),
        "items": matches
    }))
}

pub fn get_api_detail(args: &Value) -> Result<Value, String> {
    let catalog = load_catalog_value()?;
    let routes = catalog
        .get("routes")
        .and_then(Value::as_array)
        .ok_or_else(|| "Catalog 中缺少 routes 数组".to_string())?;
    let state = load_state_value();
    let saved_payloads = state.get("savedPayloads").and_then(Value::as_object);

    let mut targets: Vec<String> = Vec::new();
    if let Some(arr) = args.get("ids").and_then(Value::as_array) {
        for v in arr.iter().take(5) {
            if let Some(s) = v.as_str() {
                targets.push(s.to_string());
            }
        }
    }
    if let Some(arr) = args.get("paths").and_then(Value::as_array) {
        for v in arr.iter().take(5) {
            if let Some(s) = v.as_str() {
                targets.push(s.to_string());
            }
        }
    }
    if targets.is_empty() {
        return Err("请至少提供一个 ids 或 paths".to_string());
    }
    targets.truncate(5);

    let include_set: Option<HashSet<String>> = args
        .get("include")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.to_ascii_lowercase())
                .collect()
        });
    let wants = |k: &str| match &include_set {
        None => true,
        Some(set) => set.contains(k),
    };

    let mut details = Vec::new();
    let mut not_found = Vec::new();
    for t in &targets {
        if let Some(r) = find_route(routes, t) {
            let mut obj = Map::new();
            obj.insert("id".into(), r.get("id").cloned().unwrap_or(Value::Null));
            obj.insert("method".into(), r.get("method").cloned().unwrap_or(Value::Null));
            obj.insert("path".into(), r.get("path").cloned().unwrap_or(Value::Null));
            obj.insert("apps".into(), json!(route_apps(r)));
            obj.insert("summary".into(), r.get("summary").cloned().unwrap_or(Value::Null));
            obj.insert("operationId".into(), r.get("operationId").cloned().unwrap_or(Value::Null));
            obj.insert("mutatesData".into(), json!(route_mutates_data(r)));
            obj.insert("requiresAuth".into(), json!(r.get("requiresAuth").and_then(Value::as_bool).unwrap_or(true)));
            obj.insert("tables".into(), json!(extract_route_tables(r)));
            obj.insert("sfObjects".into(), json!(extract_route_sf_objects(r)));

            if wants("handler") {
                for k in ["handler", "handlerFile", "backend", "actions", "salesforceCalls", "lambdaCalls", "awsCalls", "awsOps", "emailCalls", "pushCalls"] {
                    if let Some(v) = r.get(k) {
                        obj.insert(k.into(), v.clone());
                    }
                }
            }
            if wants("callers") {
                if let Some(v) = r.get("appUsages") {
                    obj.insert("appUsages".into(), v.clone());
                }
                if let Some(v) = r.get("frontends") {
                    obj.insert("frontends".into(), v.clone());
                }
            }
            if wants("schema") {
                if let Some(v) = r.get("parameters") {
                    obj.insert("parameters".into(), v.clone());
                }
                if let Some(v) = r.get("requestBody") {
                    obj.insert("requestBody".into(), v.clone());
                }
                if let Some(v) = r.get("responses") {
                    obj.insert("responses".into(), v.clone());
                }
            }
            if wants("savedpayload") || wants("savedPayload") {
                if let Some(id) = r.get("id").and_then(Value::as_str) {
                    if let Some(sp) = saved_payloads.and_then(|m| m.get(id)) {
                        let mut trimmed_sp = trim_json_for_agent(sp, "savedPayload", false);
                        if let Some(bt) = sp.get("bodyText").and_then(Value::as_str) {
                            let bt_opt = Some(bt.to_string());
                            let sanitized_bt = trim_body_str_for_agent(&bt_opt);
                            trimmed_sp["bodyText"] = match sanitized_bt {
                                Value::String(s) => Value::String(s),
                                other => Value::String(serde_json::to_string(&other).unwrap_or_default()),
                            };
                        }
                        obj.insert("savedPayload".into(), trimmed_sp);
                    }
                }
            }
            details.push(Value::Object(obj));
        } else {
            not_found.push(t.clone());
        }
    }

    Ok(json!({
        "details": details,
        "notFound": not_found
    }))
}

pub fn get_playground_state() -> Result<Value, String> {
    let state = load_state_value();
    let settings = state.get("settings").cloned().unwrap_or_else(|| json!({}));
    let base_url = settings
        .get("baseUrl")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let env_id = settings
        .get("envId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let ctx_list = state
        .get("contextListByApp")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let auth_by_scope = state
        .get("authProfilesByScope")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let mut scopes: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for k in ctx_list.keys() {
        scopes.insert(k.clone());
    }
    for k in auth_by_scope.keys() {
        scopes.insert(k.clone());
    }

    const MAX_MCP_KEYS_PER_SCOPE: usize = 40;
    const MAX_MCP_VALS_PER_KEY: usize = 3;

    let mut context_summary = Map::new();
    for scope in &scopes {
        let mut by_key: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        let mut key_order: Vec<String> = Vec::new();
        if let Some(arr) = ctx_list.get(scope).and_then(Value::as_array) {
            for item in arr {
                if let (Some(k), Some(v)) = (item.get("key").and_then(Value::as_str), item.get("value")) {
                    if !by_key.contains_key(k) {
                        key_order.push(k.to_string());
                    }
                    by_key.entry(k.to_string()).or_default().push(json!({
                        "value": v,
                        "source": item.get("source").cloned().unwrap_or(Value::Null),
                    }));
                }
            }
        }
        let total_keys = by_key.len();
        let is_priority_key = |k: &str| {
            let low = k.to_ascii_lowercase();
            matches!(low.as_str(), "token" | "accesstoken" | "access_token" | "idtoken" | "jwt")
                || low.ends_with("id")
                || low.ends_with("email")
                || low.ends_with("phone")
        };
        let mut selected_keys: Vec<String> = Vec::new();
        for k in &key_order {
            if is_priority_key(k) && selected_keys.len() < MAX_MCP_KEYS_PER_SCOPE {
                selected_keys.push(k.clone());
            }
        }
        for k in &key_order {
            if !selected_keys.contains(k) && selected_keys.len() < MAX_MCP_KEYS_PER_SCOPE {
                selected_keys.push(k.clone());
            }
        }
        let mut slim_keys = Map::new();
        for k in &selected_keys {
            if let Some(vals) = by_key.get(k) {
                let kept: Vec<Value> = vals.iter().take(MAX_MCP_VALS_PER_KEY).cloned().collect();
                let omitted = vals.len().saturating_sub(kept.len());
                if omitted > 0 {
                    let mut entry = kept;
                    entry.push(json!({ "__truncatedValues": true, "omitted": omitted }));
                    slim_keys.insert(k.clone(), Value::Array(entry));
                } else {
                    slim_keys.insert(k.clone(), Value::Array(kept));
                }
            }
        }
        let truncated_keys = total_keys.saturating_sub(selected_keys.len());
        let bucket = auth_by_scope.get(scope);
        let active_profile_id = bucket
            .and_then(|b| b.get("activeProfileId"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let profiles_summary: Vec<Value> = bucket
            .and_then(|b| b.get("profiles"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|p| {
                        let pid = p.get("id").and_then(Value::as_str).unwrap_or("");
                        let exp = p.get("expiresAt").and_then(Value::as_str).unwrap_or("");
                        json!({
                            "id": pid,
                            "active": pid == active_profile_id,
                            "label": p.get("label").cloned().unwrap_or(Value::Null),
                            "accountKey": p.get("accountKey").cloned().unwrap_or(Value::Null),
                            "envId": p.get("envId").cloned().unwrap_or(Value::Null),
                            "userId": p.get("userId").cloned().unwrap_or(Value::Null),
                            "role": p.get("role").cloned().unwrap_or(Value::Null),
                            "loginApi": p.get("loginApi").cloned().unwrap_or(Value::Null),
                            "loggedInAt": p.get("loggedInAt").cloned().unwrap_or(Value::Null),
                            "expiresAt": exp,
                            "pinned": p.get("pinned").and_then(Value::as_bool).unwrap_or(false),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let has_token = !profiles_summary.is_empty()
            || by_key.keys().any(|k| {
                matches!(
                    k.to_ascii_lowercase().as_str(),
                    "token" | "accesstoken" | "access_token" | "idtoken" | "jwt"
                )
            });
        context_summary.insert(
            scope.clone(),
            json!({
                "hasToken": has_token,
                "activeProfileId": if active_profile_id.is_empty() { Value::Null } else { Value::String(active_profile_id.to_string()) },
                "authProfiles": profiles_summary,
                "totalKeys": total_keys,
                "truncatedKeys": truncated_keys,
                "keys": slim_keys,
            }),
        );
    }

    Ok(json!({
        "env": {
            "envId": env_id,
            "baseUrl": base_url,
            "isTestEnv": !base_url.is_empty() && is_test_host(&base_url),
            "configured": !base_url.is_empty(),
        },
        "availableEnvs": [
            { "id": "local", "label": "Local", "baseUrl": "http://127.0.0.1:40000" },
            { "id": "staging", "label": "Staging", "baseUrl": "https://user.yobuzo-staging.jp" }
        ],
        "contextByScope": context_summary,
        "favoriteIds": state.get("favoriteIds").cloned().unwrap_or_else(|| json!([])),
        "recentRouteIds": state.get("recentRouteIds").cloned().unwrap_or_else(|| json!([])),
    }))
}

fn find_first_ctx_value<'a>(entries: &'a [Value], key: &str) -> (Option<&'a Value>, Vec<Value>) {
    let norm = |s: &str| {
        s.to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
    };
    let target = norm(key);
    let mut matches = Vec::new();
    let mut first_val = None;
    for item in entries {
        if let Some(k) = item.get("key").and_then(Value::as_str) {
            if k.eq_ignore_ascii_case(key) || norm(k) == target {
                if first_val.is_none() {
                    first_val = item.get("value");
                }
                matches.push(item.clone());
            }
        }
    }
    (first_val, matches)
}

fn extract_by_dot_path(val: &Value, path: &str) -> Option<Value> {
    let mut cur = val;
    for seg in path.split('.') {
        if seg.is_empty() {
            continue;
        }
        if let Some(bracket) = seg.find('[') {
            let name = &seg[..bracket];
            let idx_str = seg[bracket + 1..].trim_end_matches(']');
            if !name.is_empty() {
                cur = cur.get(name)?;
            }
            let idx: usize = idx_str.parse().ok()?;
            cur = cur.as_array()?.get(idx)?;
        } else {
            cur = cur.get(seg)?;
        }
    }
    Some(cur.clone())
}

fn value_to_param_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => serde_json::to_string(v).unwrap_or_default(),
    }
}

fn auto_extract_tokens(val: &Value, out: &mut BTreeMap<String, Value>) {
    if let Value::Object(map) = val {
        for (k, v) in map {
            let low = k.to_ascii_lowercase();
            if matches!(
                low.as_str(),
                "token" | "accesstoken" | "access_token" | "idtoken" | "jwt"
            ) {
                if let Some(s) = v.as_str() {
                    if !s.trim().is_empty() {
                        out.insert("token".to_string(), Value::String(s.trim().to_string()));
                    }
                }
            } else if v.is_object() {
                auto_extract_tokens(v, out);
            }
        }
    }
}

fn suggest_login_api(scope: &str) -> &'static str {
    match scope {
        "YOBUZO_ADMIN" | "YOBUZO_DESK" => "POST /api/web/sys/commonLogin",
        "YOBUZO_PLUS" => "POST /api/v1/web/welfare/common/login",
        _ => "POST /api/v1/web/welfare/common/login",
    }
}

fn find_auth_profile<'a>(bucket: Option<&'a Value>, selector: &str) -> Option<&'a Value> {
    let profiles = bucket?.get("profiles")?.as_array()?;
    let target = selector.trim();
    if target.is_empty() {
        return None;
    }
    profiles
        .iter()
        .find(|p| p.get("id").and_then(Value::as_str).map(|s| s.eq_ignore_ascii_case(target)).unwrap_or(false))
        .or_else(|| {
            profiles.iter().find(|p| {
                p.get("label").and_then(Value::as_str).map(|s| s.eq_ignore_ascii_case(target)).unwrap_or(false)
            })
        })
        .or_else(|| {
            profiles.iter().find(|p| {
                p.get("accountKey").and_then(Value::as_str).map(|s| s.eq_ignore_ascii_case(target)).unwrap_or(false)
            })
        })
        .or_else(|| {
            let low = target.to_ascii_lowercase();
            profiles.iter().find(|p| {
                p.get("label")
                    .and_then(Value::as_str)
                    .map(|s| s.to_ascii_lowercase().contains(&low))
                    .unwrap_or(false)
                    || p.get("accountKey")
                        .and_then(Value::as_str)
                        .map(|s| s.to_ascii_lowercase().contains(&low))
                        .unwrap_or(false)
            })
        })
}

fn get_active_auth_profile(bucket: Option<&Value>) -> Option<&Value> {
    let b = bucket?;
    let profiles = b.get("profiles")?.as_array()?;
    let active_id = b.get("activeProfileId").and_then(Value::as_str).unwrap_or("");
    if !active_id.is_empty() {
        if let Some(hit) = profiles.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(active_id)) {
            return Some(hit);
        }
    }
    profiles.first()
}

fn summarize_profiles(bucket: Option<&Value>) -> Vec<Value> {
    bucket
        .and_then(|b| b.get("profiles"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|p| {
                    json!({
                        "id": p.get("id").cloned().unwrap_or(Value::Null),
                        "label": p.get("label").cloned().unwrap_or(Value::Null),
                        "accountKey": p.get("accountKey").cloned().unwrap_or(Value::Null),
                        "envId": p.get("envId").cloned().unwrap_or(Value::Null),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn upsert_mcp_auth_profile(
    state: &mut Value,
    scope: &str,
    env_id: &str,
    account_key: &str,
    label_override: Option<&str>,
    token: &str,
    login_api: &str,
) {
    const MAX_PROFILES: usize = 10;
    let mut all = state
        .get("authProfilesByScope")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let bucket = all
        .get(scope)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut list = bucket
        .get("profiles")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let clean_tok = token.trim().strip_prefix("Bearer ").unwrap_or(token.trim()).to_string();
    let acct = if account_key.trim().is_empty() {
        label_override.unwrap_or("mcp-user").trim().to_string()
    } else {
        account_key.trim().to_string()
    };
    let final_label = label_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&acct)
        .to_string();
    let custom_label = label_override.map(|s| !s.trim().is_empty()).unwrap_or(false);
    let now_id = format!(
        "prof-mcp-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    );

    let existing_idx = list.iter().position(|p| {
        p.get("envId").and_then(Value::as_str).unwrap_or("").eq_ignore_ascii_case(env_id)
            && p.get("accountKey").and_then(Value::as_str).unwrap_or("").eq_ignore_ascii_case(&acct)
    });

    let saved = if let Some(idx) = existing_idx {
        let mut old = list.remove(idx);
        old["token"] = Value::String(clean_tok);
        old["loginApi"] = Value::String(login_api.to_string());
        if custom_label {
            old["label"] = Value::String(final_label);
            old["customLabel"] = Value::Bool(true);
        }
        old
    } else {
        json!({
            "id": now_id,
            "label": final_label,
            "customLabel": custom_label,
            "pinned": false,
            "accountKey": acct,
            "envId": env_id,
            "token": clean_tok,
            "userId": "",
            "role": "",
            "loginApi": login_api,
            "loggedInAt": chrono_like_now(),
            "expiresAt": "",
            "extra": {}
        })
    };

    let active_id = saved.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    list.insert(0, saved);
    while list.len() > MAX_PROFILES {
        let evict_idx = (1..list.len())
            .rev()
            .find(|&i| {
                !list[i].get("pinned").and_then(Value::as_bool).unwrap_or(false)
                    && !list[i].get("customLabel").and_then(Value::as_bool).unwrap_or(false)
            })
            .or_else(|| {
                (1..list.len())
                    .rev()
                    .find(|&i| !list[i].get("pinned").and_then(Value::as_bool).unwrap_or(false))
            })
            .unwrap_or(list.len() - 1);
        list.remove(evict_idx);
    }

    all.insert(
        scope.to_string(),
        json!({
            "activeProfileId": active_id,
            "profiles": list,
        }),
    );
    state["authProfilesByScope"] = Value::Object(all);
}

fn chrono_like_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

pub fn run_playground_apis(args: &Value) -> Result<Value, String> {
    let catalog = load_catalog_value()?;
    let routes = catalog
        .get("routes")
        .and_then(Value::as_array)
        .ok_or_else(|| "Catalog 中缺少 routes 数组".to_string())?;
    let mut state = load_state_value();

    let saved_base_url = state
        .get("settings")
        .and_then(|s| s.get("baseUrl"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let base_url = args
        .get("baseUrl")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&saved_base_url)
        .trim_end_matches('/')
        .to_string();

    if base_url.is_empty() {
        return Ok(json!({
            "ok": false,
            "code": "ENV_REQUIRED",
            "message": "当前 Playground 未配置目标环境（baseUrl），请让用户选择环境后再调用。",
            "availableEnvs": [
                { "id": "local", "label": "Local", "baseUrl": "http://127.0.0.1:40000" },
                { "id": "staging", "label": "Staging", "baseUrl": "https://user.yobuzo-staging.jp" }
            ]
        }));
    }

    if !is_test_host(&base_url) {
        return Ok(json!({
            "ok": false,
            "code": "FORBIDDEN_HOST",
            "baseUrl": base_url,
            "message": "为防止误触生产环境或泄露生产数据，run_playground_apis 仅允许访问测试环境（127.0.0.1 / localhost / *.yobuzo-staging.jp）。"
        }));
    }

    let steps = args
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| "请提供 steps 数组（1~10 条）".to_string())?;
    if steps.is_empty() {
        return Err("steps 不能为空".to_string());
    }
    if steps.len() > MAX_STEPS {
        return Err(format!("单次最多串行执行 {MAX_STEPS} 个步骤"));
    }

    let dry_run = args.get("dryRun").and_then(Value::as_bool).unwrap_or(false);
    let allow_write = args
        .get("allowWrite")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let persist_ctx = args
        .get("persistContext")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let stop_on_error = args
        .get("stopOnError")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let full_arrays = args
        .get("fullArrays")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let saved_payloads = state
        .get("savedPayloads")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let ctx_by_app = state
        .get("contextListByApp")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let override_scope = args
        .get("scope")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let global_as_user = args
        .get("asUser")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let env_id_for_profile = state
        .get("settings")
        .and_then(|s| s.get("envId"))
        .and_then(Value::as_str)
        .unwrap_or("staging")
        .to_string();

    let mut temp_extracted: BTreeMap<String, Value> = BTreeMap::new();
    let mut step_results = Vec::new();
    let mut finally_results = Vec::new();
    let mut all_ok = true;
    let mut assertions_passed_count = 0usize;
    let mut assertions_failed_count = 0usize;

    let finally_steps_vec: Vec<Value> = args
        .get("finallySteps")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if finally_steps_vec.len() > MAX_FINALLY_STEPS {
        return Err(format!("finallySteps 最多支持 {MAX_FINALLY_STEPS} 个清理步骤"));
    }

    let phases: Vec<(bool, &[Value])> = if !dry_run && !finally_steps_vec.is_empty() {
        vec![(false, steps.as_slice()), (true, finally_steps_vec.as_slice())]
    } else {
        vec![(false, steps.as_slice())]
    };

    for (is_finally, phase_steps) in phases {
      for (idx, step) in phase_steps.iter().enumerate() {
        let delay_ms = step
            .get("delayBeforeMs")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(MAX_DELAY_MS);
        if !dry_run && delay_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        }

        // Phase 2: Parallel concurrency group (e.g. 2 drivers accepting the same order simultaneously)
        if let Some(par_arr) = step.get("parallel").and_then(Value::as_array) {
            if par_arr.is_empty() {
                return Err(format!("step[{idx}].parallel 不能为空"));
            }
            if par_arr.len() > 5 {
                return Err(format!("step[{idx}].parallel 单次最多并发 5 个子请求"));
            }
            struct PreparedReq {
                sub_idx: usize,
                api_label: String,
                scope: String,
                used_user: Value,
                method: String,
                full_url: String,
                proxy_params: Value,
                expect: Option<Map<String, Value>>,
            }
            let mut prepared: Vec<PreparedReq> = Vec::with_capacity(par_arr.len());
            for (sub_idx, sub) in par_arr.iter().enumerate() {
                let s_api = sub
                    .get("api")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("step[{idx}].parallel[{sub_idx}] 缺少 api 字段"))?;
                let Some(s_route) = find_route(routes, s_api) else {
                    return Ok(json!({
                        "ok": false,
                        "code": "API_NOT_FOUND",
                        "stepIndex": idx,
                        "parallelIndex": sub_idx,
                        "api": s_api,
                        "message": format!("在 api-catalog.json 中未找到 API: {s_api}")
                    }));
                };
                let s_method = s_route.get("method").and_then(Value::as_str).unwrap_or("GET").to_ascii_uppercase();
                let s_path_raw = s_route.get("path").and_then(Value::as_str).unwrap_or("/");
                let s_apps = route_apps(s_route);
                let s_scope = sub
                    .get("scope")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .or_else(|| step.get("scope").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
                    .or_else(|| override_scope.clone())
                    .or_else(|| s_apps.first().cloned())
                    .unwrap_or_else(|| "GLOBAL".to_string());
                let s_params_res = sub.get("params").map(|v| resolve_templates_in_value(v, &temp_extracted));
                let s_params_obj = s_params_res.as_ref().and_then(Value::as_object);
                let mut s_final_path = s_path_raw.to_string();
                let mut s_q = Vec::new();
                if let Some(ep) = s_params_obj {
                    for (k, v) in ep {
                        let vs = value_to_param_str(v);
                        let ph = format!("{{{k}}}");
                        if s_final_path.contains(&ph) {
                            s_final_path = s_final_path.replace(&ph, &vs);
                        } else {
                            s_q.push(format!("{k}={}", urlencoded_simple(&vs)));
                        }
                    }
                }
                let s_url = if s_q.is_empty() {
                    format!("{base_url}{s_final_path}")
                } else {
                    format!("{base_url}{s_final_path}?{}", s_q.join("&"))
                };
                let mut s_headers = Map::new();
                s_headers.insert("Content-Type".into(), json!("application/json"));
                let s_hdrs_res = sub.get("headers").map(|v| resolve_templates_in_value(v, &temp_extracted));
                if let Some(eh) = s_hdrs_res.as_ref().and_then(Value::as_object) {
                    for (k, v) in eh {
                        s_headers.insert(k.clone(), v.clone());
                    }
                }
                let s_as_user = sub
                    .get("asUser")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .or_else(|| global_as_user.clone());
                let mut s_used_user = Value::Null;
                let s_requires_auth = s_route.get("requiresAuth").and_then(Value::as_bool).unwrap_or(!is_likely_login_route(s_route));
                let s_has_auth = s_headers.keys().any(|k| k.eq_ignore_ascii_case("authorization"));
                if s_requires_auth && !s_has_auth {
                    let s_bucket = state.get("authProfilesByScope").and_then(|m| m.get(&s_scope));
                    let tok_found = if let Some(ref sel) = s_as_user {
                        let Some(prof) = find_auth_profile(s_bucket, sel) else {
                            return Ok(json!({
                                "ok": false,
                                "code": "USER_PROFILE_NOT_FOUND",
                                "stepIndex": idx,
                                "parallelIndex": sub_idx,
                                "scope": s_scope,
                                "asUser": sel,
                                "message": format!("{s_scope} 作用域下未找到用户会话「{sel}」"),
                                "availableProfiles": summarize_profiles(s_bucket),
                            }));
                        };
                        let lbl = prof.get("label").and_then(Value::as_str).unwrap_or(sel);
                        s_used_user = json!({
                            "id": prof.get("id").cloned().unwrap_or(Value::Null),
                            "label": lbl,
                            "accountKey": prof.get("accountKey").cloned().unwrap_or(Value::Null),
                        });
                        prof.get("token").and_then(Value::as_str).map(str::to_string)
                    } else {
                        get_active_auth_profile(s_bucket)
                            .and_then(|prof| {
                                s_used_user = json!({
                                    "id": prof.get("id").cloned().unwrap_or(Value::Null),
                                    "label": prof.get("label").cloned().unwrap_or(Value::Null),
                                    "accountKey": prof.get("accountKey").cloned().unwrap_or(Value::Null),
                                });
                                prof.get("token").and_then(Value::as_str).map(str::to_string)
                            })
                    };
                    if let Some(tok) = tok_found {
                        let bearer = if tok.starts_with("Bearer ") { tok } else { format!("Bearer {tok}") };
                        s_headers.insert("Authorization".into(), json!(bearer));
                    } else {
                        return Ok(json!({
                            "ok": false,
                            "code": "TOKEN_REQUIRED",
                            "stepIndex": idx,
                            "parallelIndex": sub_idx,
                            "scope": s_scope,
                            "api": format!("{s_method} {s_path_raw}"),
                            "message": format!("{s_scope} 作用域下没有可用 Token。"),
                            "suggestedLoginApi": suggest_login_api(&s_scope),
                        }));
                    }
                }
                let s_body_res = sub.get("body").map(|v| resolve_templates_in_value(v, &temp_extracted));
                let s_body_str: Option<String> = if matches!(s_method.as_str(), "GET" | "HEAD") {
                    None
                } else {
                    s_body_res.as_ref().map(|eb| {
                        if eb.is_string() { eb.as_str().unwrap_or("").to_string() } else { serde_json::to_string(eb).unwrap_or_default() }
                    })
                };
                if route_mutates_data(s_route) && !allow_write && !dry_run {
                    return Ok(json!({
                        "ok": false,
                        "code": "WRITE_CONFIRM_REQUIRED",
                        "stepIndex": idx,
                        "parallelIndex": sub_idx,
                        "api": format!("{s_method} {s_path_raw}"),
                        "message": "并发组中包含写操作，请确认后带 allowWrite=true 执行。",
                        "preview": {
                            "method": s_method,
                            "url": s_url,
                            "headers": s_headers,
                            "body": trim_body_str_for_agent(&s_body_str),
                        }
                    }));
                }
                prepared.push(PreparedReq {
                    sub_idx,
                    api_label: format!("{s_method} {s_path_raw}"),
                    scope: s_scope,
                    used_user: s_used_user,
                    method: s_method.clone(),
                    full_url: s_url.clone(),
                    proxy_params: json!({ "method": s_method, "url": s_url, "headers": s_headers, "body": s_body_str }),
                    expect: sub.get("expect").and_then(Value::as_object).cloned(),
                });
            }

            if dry_run {
                step_results.push(json!({
                    "index": idx,
                    "parallel": true,
                    "dryRun": true,
                    "subSteps": prepared.iter().map(|pr| json!({
                        "subIndex": pr.sub_idx,
                        "api": pr.api_label,
                        "scope": pr.scope,
                        "usedUser": pr.used_user,
                        "url": pr.full_url,
                    })).collect::<Vec<_>>()
                }));
                continue;
            }

            let raw_results: Vec<(PreparedReq, Result<Value, String>)> = std::thread::scope(|s| {
                let handles: Vec<_> = prepared
                    .into_iter()
                    .map(|pr| {
                        s.spawn(move || {
                            let r = playground::proxy_request(&pr.proxy_params).map_err(|e| e.message);
                            (pr, r)
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });

            let mut sub_out = Vec::new();
            let mut par_pass_cnt = 0usize;
            for (pr, r) in raw_results {
                match r {
                    Ok(resp) => {
                        let st = resp.get("status").and_then(Value::as_u64).unwrap_or(0);
                        let el = resp.get("elapsedMs").and_then(Value::as_u64).unwrap_or(0);
                        let rb = resp.get("body").and_then(Value::as_str).unwrap_or("");
                        let pb: Option<Value> = serde_json::from_str(rb).ok();
                        let (ass_out, ass_ok) = if let Some(ref exp) = pr.expect {
                            let (list, ok) = evaluate_expect(pb.as_ref(), exp, &temp_extracted);
                            for a in &list {
                                if a.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                                    assertions_passed_count += 1;
                                } else {
                                    assertions_failed_count += 1;
                                }
                            }
                            (Value::Array(list), ok)
                        } else {
                            (Value::Null, true)
                        };
                        let ok = (200..300).contains(&st) && ass_ok;
                        if ok { par_pass_cnt += 1; }
                        let trimmed = pb.as_ref().map(|v| trim_json_for_agent(v, "", full_arrays)).unwrap_or_else(|| Value::String(rb.to_string()));
                        sub_out.push(json!({
                            "subIndex": pr.sub_idx,
                            "api": pr.api_label,
                            "scope": pr.scope,
                            "usedUser": pr.used_user,
                            "status": st,
                            "passed": ok,
                            "elapsedMs": el,
                            "assertions": ass_out,
                            "response": trimmed,
                        }));
                    }
                    Err(e) => {
                        sub_out.push(json!({
                            "subIndex": pr.sub_idx,
                            "api": pr.api_label,
                            "scope": pr.scope,
                            "usedUser": pr.used_user,
                            "status": 0,
                            "passed": false,
                            "error": e,
                        }));
                    }
                }
            }
            let total_sub = sub_out.len();
            let par_ok = par_pass_cnt == total_sub;
            let entry = json!({
                "index": idx,
                "parallel": true,
                "passed": par_ok,
                "total": total_sub,
                "passedCount": par_pass_cnt,
                "failedCount": total_sub - par_pass_cnt,
                "subSteps": sub_out,
            });
            if is_finally {
                finally_results.push(entry);
            } else {
                step_results.push(entry);
                if !par_ok {
                    all_ok = false;
                    if stop_on_error { break; }
                }
            }
            continue;
        }

        let api_spec = step
            .get("api")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("step[{idx}] 缺少 api 字段"))?;
        let Some(route) = find_route(routes, api_spec) else {
            return Ok(json!({
                "ok": false,
                "code": "API_NOT_FOUND",
                "stepIndex": idx,
                "api": api_spec,
                "message": format!("在 api-catalog.json 中未找到 API: {api_spec}")
            }));
        };

        let route_id = route.get("id").and_then(Value::as_str).unwrap_or("");
        let method = route
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("GET")
            .to_ascii_uppercase();
        let raw_path = route.get("path").and_then(Value::as_str).unwrap_or("/");
        let apps = route_apps(route);
        let scope = step
            .get("scope")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| override_scope.clone())
            .or_else(|| apps.first().cloned())
            .unwrap_or_else(|| "GLOBAL".to_string());
        let scope_entries: Vec<Value> = ctx_by_app
            .get(&scope)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let saved_for_route = saved_payloads.get(route_id);
        let use_saved = step
            .get("useSavedPayload")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let explicit_params_resolved = step
            .get("params")
            .map(|v| resolve_templates_in_value(v, &temp_extracted));
        let explicit_params = explicit_params_resolved.as_ref().and_then(Value::as_object);
        let explicit_headers_resolved = step
            .get("headers")
            .map(|v| resolve_templates_in_value(v, &temp_extracted));
        let explicit_headers = explicit_headers_resolved.as_ref().and_then(Value::as_object);
        let explicit_body_resolved = step
            .get("body")
            .map(|v| resolve_templates_in_value(v, &temp_extracted));
        let explicit_body = explicit_body_resolved.as_ref();

        // 1. Resolve parameters (savedPayload -> Context #1 -> temp_extracted -> explicit)
        let mut resolved_params: BTreeMap<String, String> = BTreeMap::new();
        let mut param_sources: BTreeMap<String, String> = BTreeMap::new();
        let mut missing_fields: Vec<Value> = Vec::new();
        let mut multi_hints: BTreeMap<String, usize> = BTreeMap::new();

        if let Some(params_meta) = route.get("parameters").and_then(Value::as_array) {
            for p in params_meta {
                let p_name = p.get("name").and_then(Value::as_str).unwrap_or("");
                if p_name.is_empty() {
                    continue;
                }
                let p_in = p.get("in").and_then(Value::as_str).unwrap_or("query");
                let required = p_in == "path"
                    || p.get("required").and_then(Value::as_bool).unwrap_or(false);

                let mut val_opt: Option<String> = None;
                let mut src = String::new();

                if use_saved {
                    if let Some(sv) = saved_for_route
                        .and_then(|sp| sp.get("params"))
                        .and_then(|pm| pm.get(p_name))
                    {
                        let s = value_to_param_str(sv);
                        if !s.is_empty() {
                            val_opt = Some(s);
                            src = "savedPayload".to_string();
                        }
                    }
                }
                let (ctx_val, ctx_cands) = find_first_ctx_value(&scope_entries, p_name);
                if let Some(cv) = ctx_val {
                    let s = value_to_param_str(cv);
                    if !s.is_empty() {
                        val_opt = Some(s);
                        src = format!("context({scope}.{p_name}#1)");
                        if ctx_cands.len() > 1 {
                            multi_hints.insert(p_name.to_string(), ctx_cands.len());
                        }
                    }
                }
                if let Some(tv) = temp_extracted.get(p_name) {
                    let s = value_to_param_str(tv);
                    if !s.is_empty() {
                        val_opt = Some(s);
                        src = "step.extract".to_string();
                    }
                }
                if let Some(ev) = explicit_params.and_then(|m| m.get(p_name)) {
                    val_opt = Some(value_to_param_str(ev));
                    src = "explicit".to_string();
                }

                if let Some(v) = val_opt {
                    if required && v.trim().is_empty() {
                        missing_fields.push(json!({
                            "name": p_name,
                            "in": p_in,
                            "required": true,
                            "description": p.get("description").cloned().unwrap_or(Value::Null),
                        }));
                    } else if !v.trim().is_empty() {
                        resolved_params.insert(p_name.to_string(), v);
                        param_sources.insert(p_name.to_string(), src);
                    }
                } else if required {
                    missing_fields.push(json!({
                        "name": p_name,
                        "in": p_in,
                        "required": true,
                        "description": p.get("description").cloned().unwrap_or(Value::Null),
                    }));
                }
            }
        }

        // Include any extra explicit query params not listed in OpenAPI schema
        if let Some(ep) = explicit_params {
            for (k, v) in ep {
                if !resolved_params.contains_key(k) {
                    resolved_params.insert(k.clone(), value_to_param_str(v));
                    param_sources.insert(k.clone(), "explicit".to_string());
                }
            }
        }

        if !missing_fields.is_empty() {
            return Ok(json!({
                "ok": false,
                "code": "PARAMS_REQUIRED",
                "stepIndex": idx,
                "api": format!("{method} {raw_path}"),
                "message": "缺少必填参数，请让用户选择或提供后再调用。",
                "missingFields": missing_fields
            }));
        }

        // 2. Build full URL
        let mut final_path = raw_path.to_string();
        let mut query_pairs = Vec::new();
        if let Some(params_meta) = route.get("parameters").and_then(Value::as_array) {
            for p in params_meta {
                let p_name = p.get("name").and_then(Value::as_str).unwrap_or("");
                let p_in = p.get("in").and_then(Value::as_str).unwrap_or("query");
                if let Some(v) = resolved_params.get(p_name) {
                    if p_in == "path" {
                        final_path = final_path.replace(&format!("{{{p_name}}}"), v);
                    } else if p_in == "query" {
                        query_pairs.push(format!("{p_name}={}", urlencoded_simple(v)));
                    }
                }
            }
        }
        // Any extra explicit params as query
        for (k, v) in &resolved_params {
            let in_meta = route
                .get("parameters")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().any(|p| p.get("name").and_then(Value::as_str) == Some(k.as_str())))
                .unwrap_or(false);
            if !in_meta {
                query_pairs.push(format!("{k}={}", urlencoded_simple(v)));
            }
        }
        let full_url = if query_pairs.is_empty() {
            format!("{base_url}{final_path}")
        } else {
            format!("{base_url}{final_path}?{}", query_pairs.join("&"))
        };

        // 3. Headers & Token check
        let mut headers = Map::new();
        headers.insert("Content-Type".into(), json!("application/json"));
        if use_saved {
            if let Some(h_arr) = saved_for_route
                .and_then(|sp| sp.get("headers"))
                .and_then(Value::as_array)
            {
                for h in h_arr {
                    if h.get("enabled").and_then(Value::as_bool).unwrap_or(true) {
                        if let (Some(k), Some(v)) = (
                            h.get("key").and_then(Value::as_str),
                            h.get("value").and_then(Value::as_str),
                        ) {
                            if !k.trim().is_empty() {
                                headers.insert(k.trim().to_string(), json!(v));
                            }
                        }
                    }
                }
            }
        }
        if let Some(eh) = explicit_headers {
            for (k, v) in eh {
                headers.insert(k.clone(), v.clone());
                param_sources.insert(k.clone(), "explicit".to_string());
            }
        }

        let requires_auth = route
            .get("requiresAuth")
            .and_then(Value::as_bool)
            .unwrap_or(!is_likely_login_route(route));
        let has_explicit_auth = explicit_headers
            .map(|m| m.keys().any(|k| k.eq_ignore_ascii_case("authorization")))
            .unwrap_or(false);
        let step_as_user = step
            .get("asUser")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| global_as_user.clone());
        let mut used_user: Value = Value::Null;

        if requires_auth && !has_explicit_auth {
            let scope_bucket = state.get("authProfilesByScope").and_then(|m| m.get(&scope));
            let tok_opt: Option<(String, String)> = if let Some(ref sel) = step_as_user {
                if let Some(prof) = find_auth_profile(scope_bucket, sel) {
                    let lbl = prof.get("label").and_then(Value::as_str).unwrap_or(sel);
                    let tok = prof.get("token").and_then(Value::as_str).unwrap_or("").to_string();
                    used_user = json!({
                        "id": prof.get("id").cloned().unwrap_or(Value::Null),
                        "label": lbl,
                        "accountKey": prof.get("accountKey").cloned().unwrap_or(Value::Null),
                    });
                    Some((tok, format!("authProfile({scope}:{lbl})")))
                } else {
                    return Ok(json!({
                        "ok": false,
                        "code": "USER_PROFILE_NOT_FOUND",
                        "stepIndex": idx,
                        "scope": scope,
                        "asUser": sel,
                        "message": format!("{scope} 作用域下未找到用户会话「{sel}」，请让用户选择下方可用账号或先执行登录。"),
                        "availableProfiles": summarize_profiles(scope_bucket),
                    }));
                }
            } else {
                temp_extracted
                    .get("token")
                    .and_then(Value::as_str)
                    .map(|s| (s.to_string(), "step.extract".to_string()))
                    .or_else(|| {
                        get_active_auth_profile(scope_bucket).and_then(|prof| {
                            let tok = prof.get("token").and_then(Value::as_str)?;
                            if tok.trim().is_empty() {
                                return None;
                            }
                            let lbl = prof.get("label").and_then(Value::as_str).unwrap_or("active");
                            used_user = json!({
                                "id": prof.get("id").cloned().unwrap_or(Value::Null),
                                "label": lbl,
                                "accountKey": prof.get("accountKey").cloned().unwrap_or(Value::Null),
                            });
                            Some((tok.to_string(), format!("authProfile({scope}:{lbl})")))
                        })
                    })
                    .or_else(|| {
                        find_first_ctx_value(&scope_entries, "token")
                            .0
                            .and_then(Value::as_str)
                            .map(|s| (s.to_string(), format!("context({scope}.token)")))
                    })
            };
            if let Some((tok, src)) = tok_opt {
                let bearer = if tok.starts_with("Bearer ") {
                    tok
                } else {
                    format!("Bearer {tok}")
                };
                headers.insert("Authorization".into(), json!(bearer));
                param_sources.insert("Authorization".into(), src);
            } else if !headers.keys().any(|k| k.eq_ignore_ascii_case("authorization")) {
                return Ok(json!({
                    "ok": false,
                    "code": "TOKEN_REQUIRED",
                    "stepIndex": idx,
                    "scope": scope,
                    "api": format!("{method} {raw_path}"),
                    "message": format!("{scope} 作用域下没有可用 Token，请提示用户先在 API Playground 登录或显式提供 Authorization Token。"),
                    "suggestedLoginApi": suggest_login_api(&scope)
                }));
            }
        }

        // 4. Body
        let body_str: Option<String> = if matches!(method.as_str(), "GET" | "HEAD") {
            None
        } else if let Some(eb) = explicit_body {
            if eb.is_string() {
                eb.as_str().map(str::to_string)
            } else {
                Some(serde_json::to_string(eb).unwrap_or_default())
            }
        } else if use_saved {
            saved_for_route
                .and_then(|sp| sp.get("bodyText"))
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
        } else {
            None
        };

        // 5. Write-operation guardrail
        if route_mutates_data(route) && !allow_write && !dry_run {
            return Ok(json!({
                "ok": false,
                "code": "WRITE_CONFIRM_REQUIRED",
                "stepIndex": idx,
                "api": format!("{method} {raw_path}"),
                "message": "该接口会修改数据，请向用户展示下方请求预览并确认后再带 allowWrite=true 执行。",
                "preview": {
                    "method": method,
                    "url": full_url,
                    "headers": headers,
                    "body": trim_body_str_for_agent(&body_str),
                }
            }));
        }

        if dry_run {
            step_results.push(json!({
                "index": idx,
                "api": format!("{method} {raw_path}"),
                "dryRun": true,
                "method": method,
                "url": full_url,
                "headers": headers,
                "body": trim_body_str_for_agent(&body_str),
                "paramSources": param_sources,
                "multiCandidates": multi_hints,
            }));
            continue;
        }

        // 6. Execute via existing playground proxy (supports HTTPS + VPN proxy + optional pollUntil)
        let proxy_params = json!({
            "method": method,
            "url": full_url,
            "headers": headers,
            "body": body_str,
        });
        let poll_cfg = step.get("pollUntil").and_then(Value::as_object);
        let poll_start = std::time::Instant::now();
        let mut poll_attempts: u32 = 0;
        let (resp, status, elapsed_ms, raw_body, parsed_body) = if let Some(pc) = poll_cfg {
            let interval_ms = pc.get("intervalMs").and_then(Value::as_u64).unwrap_or(2000).max(500).min(30_000);
            let timeout_ms = pc.get("timeoutMs").and_then(Value::as_u64).unwrap_or(30_000).min(MAX_DELAY_MS);
            let poll_expect = pc.get("expect").and_then(Value::as_object);
            loop {
                poll_attempts += 1;
                let r = playground::proxy_request(&proxy_params).map_err(|e| e.message)?;
                let st = r.get("status").and_then(Value::as_u64).unwrap_or(0);
                let el = r.get("elapsedMs").and_then(Value::as_u64).unwrap_or(0);
                let rb = r.get("body").and_then(Value::as_str).unwrap_or("").to_string();
                let pb: Option<Value> = serde_json::from_str(&rb).ok();
                let cond_met = if let Some(pe) = poll_expect {
                    evaluate_expect(pb.as_ref(), pe, &temp_extracted).1
                } else {
                    (200..300).contains(&st)
                };
                if cond_met || poll_start.elapsed().as_millis() as u64 >= timeout_ms {
                    break (r, st, el, rb, pb);
                }
                std::thread::sleep(std::time::Duration::from_millis(interval_ms));
            }
        } else {
            let r = playground::proxy_request(&proxy_params).map_err(|e| e.message)?;
            let st = r.get("status").and_then(Value::as_u64).unwrap_or(0);
            let el = r.get("elapsedMs").and_then(Value::as_u64).unwrap_or(0);
            let rb = r.get("body").and_then(Value::as_str).unwrap_or("").to_string();
            let pb: Option<Value> = serde_json::from_str(&rb).ok();
            (r, st, el, rb, pb)
        };
        let poll_elapsed_ms = if poll_cfg.is_some() { poll_start.elapsed().as_millis() as u64 } else { 0 };
        let raw_body = raw_body.as_str();

        // 7. Extract tokens & user-requested fields on FULL ORIGINAL response BEFORE trimming
        let mut step_extracted: BTreeMap<String, Value> = BTreeMap::new();
        if let Some(ref pb) = parsed_body {
            if (200..300).contains(&status) {
                auto_extract_tokens(pb, &mut step_extracted);
                if let Some(ext_spec) = step.get("extract").and_then(Value::as_object) {
                    for (var_name, path_val) in ext_spec {
                        if let Some(dp) = path_val.as_str() {
                            if let Some(found) = extract_by_dot_path(pb, dp) {
                                step_extracted.insert(var_name.clone(), found);
                            }
                        }
                    }
                }
            }
        }
        for (k, v) in &step_extracted {
            temp_extracted.insert(k.clone(), v.clone());
        }

        if persist_ctx && !step_extracted.is_empty() {
            let mut ctx_map = state
                .get("contextListByApp")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut arr = ctx_map
                .get(&scope)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for (k, v) in &step_extracted {
                if let Some(vs) = v.as_str() {
                    if is_base64_like(k, vs) {
                        continue;
                    }
                }
                let src = format!("MCP:{method} {raw_path}");
                if let Some(existing) = arr.iter_mut().find(|it| {
                    it.get("key").and_then(Value::as_str) == Some(k.as_str())
                        && it.get("source").and_then(Value::as_str) == Some(src.as_str())
                }) {
                    existing["value"] = v.clone();
                } else {
                    arr.push(json!({
                        "id": format!("cx-mcp-{}-{k}", idx),
                        "key": k,
                        "value": v,
                        "source": src
                    }));
                }
            }
            ctx_map.insert(scope.clone(), Value::Array(arr));
            state["contextListByApp"] = Value::Object(ctx_map);
            if let Some(tok_val) = step_extracted.get("token").and_then(Value::as_str) {
                let save_label = step.get("saveAsLabel").and_then(Value::as_str);
                let acct_hint = body_str
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
                    .and_then(|b| {
                        ["userLoginID", "loginId", "email", "phone", "phoneNumber", "username"]
                            .iter()
                            .find_map(|k| b.get(*k).and_then(Value::as_str).map(str::to_string))
                    })
                    .unwrap_or_default();
                upsert_mcp_auth_profile(
                    &mut state,
                    &scope,
                    &env_id_for_profile,
                    &acct_hint,
                    save_label,
                    tok_val,
                    &format!("{method} {raw_path}"),
                );
            }
            let _ = save_state_value(&state);
        }

        // 8. Trim response for Agent (Base64 omitted + array first item only + 32KB cap)
        let (resp_out, truncated) = if let Some(ref pb) = parsed_body {
            let trimmed = trim_json_for_agent(pb, "", full_arrays);
            let serialized = serde_json::to_string(&trimmed).unwrap_or_default();
            if serialized.len() > MAX_RESPONSE_BYTES {
                let mut end = MAX_RESPONSE_BYTES;
                while end > 0 && !serialized.is_char_boundary(end) {
                    end -= 1;
                }
                (Value::String(serialized[..end].to_string()), true)
            } else {
                (trimmed, false)
            }
        } else if raw_body.len() > MAX_RESPONSE_BYTES {
            let mut end = MAX_RESPONSE_BYTES;
            while end > 0 && !raw_body.is_char_boundary(end) {
                end -= 1;
            }
            (Value::String(raw_body[..end].to_string()), true)
        } else {
            (Value::String(raw_body.to_string()), false)
        };

        // 7b. Evaluate business assertions (`expect`) against FULL ORIGINAL response
        let (assertions_out, step_assert_ok) = if let Some(exp_obj) = step.get("expect").and_then(Value::as_object) {
            let (res_list, ok) = evaluate_expect(parsed_body.as_ref(), exp_obj, &temp_extracted);
            for a in &res_list {
                if a.get("ok").and_then(Value::as_bool).unwrap_or(false) {
                    assertions_passed_count += 1;
                } else {
                    assertions_failed_count += 1;
                }
            }
            (Value::Array(res_list), ok)
        } else {
            (Value::Null, true)
        };

        let http_ok = (200..300).contains(&status);
        let step_passed = http_ok && step_assert_ok;

        let step_entry = json!({
            "index": idx,
            "api": format!("{method} {raw_path}"),
            "scope": scope,
            "usedUser": used_user,
            "delayBeforeMs": delay_ms,
            "pollAttempts": poll_attempts,
            "pollElapsedMs": poll_elapsed_ms,
            "url": full_url,
            "paramSources": param_sources,
            "multiCandidates": multi_hints,
            "status": status,
            "passed": step_passed,
            "elapsedMs": elapsed_ms,
            "error": resp.get("error").cloned().unwrap_or(Value::Null),
            "assertions": assertions_out,
            "extracted": step_extracted,
            "truncated": truncated,
            "response": resp_out,
        });

        if is_finally {
            finally_results.push(step_entry);
            continue;
        }
        step_results.push(step_entry);

        if status == 401 || status == 403 {
            all_ok = false;
            return Ok(json!({
                "ok": false,
                "code": "TOKEN_EXPIRED",
                "stepIndex": idx,
                "scope": scope,
                "usedUser": used_user,
                "message": "目标接口返回 401/403，Token 可能已失效或无权限，请提示用户在 API Playground 重新登录该用户后重试。",
                "suggestedLoginApi": suggest_login_api(&scope),
                "steps": step_results
            }));
        }

        if !step_passed {
            all_ok = false;
            if stop_on_error {
                break;
            }
        }
      }
    }

    let passed_steps = step_results.iter().filter(|s| s.get("passed").and_then(Value::as_bool).unwrap_or(false)).count();
    let failed_steps = step_results.len().saturating_sub(passed_steps);

    Ok(json!({
        "ok": all_ok,
        "env": {
            "baseUrl": base_url,
            "isTestEnv": true,
        },
        "dryRun": dry_run,
        "summary": {
            "totalSteps": step_results.len(),
            "passedSteps": passed_steps,
            "failedSteps": failed_steps,
            "assertionsPassed": assertions_passed_count,
            "assertionsFailed": assertions_failed_count,
            "finallyExecuted": finally_results.len(),
        },
        "steps": step_results,
        "finallyResults": finally_results
    }))
}

fn urlencoded_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
