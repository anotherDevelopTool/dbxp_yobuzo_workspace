use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use serde_json::{json, Map, Value};

use crate::config;
use crate::playground;

const MAX_RESPONSE_BYTES: usize = 32 * 1024;
const MAX_STEPS: usize = 10;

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

fn is_base64_chars(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'_' | b'-'))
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

/// Recursively sanitize response JSON for Agent consumption:
/// - Replace base64 image/file blobs with size placeholders (JWTs kept intact)
/// - Truncate arrays to first element + count summary when `full_arrays == false`
fn trim_json_for_agent(val: &Value, key: &str, full_arrays: bool) -> Value {
    match val {
        Value::String(s) => {
            if is_base64_like(key, s) {
                Value::String(format_b64_placeholder(s.len()))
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
                        obj.insert("savedPayload".into(), sp.clone());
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

    let mut context_summary = Map::new();
    for scope in &scopes {
        let mut by_key: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        if let Some(arr) = ctx_list.get(scope).and_then(Value::as_array) {
            for item in arr {
                if let (Some(k), Some(v)) = (item.get("key").and_then(Value::as_str), item.get("value")) {
                    by_key.entry(k.to_string()).or_default().push(json!({
                        "value": v,
                        "source": item.get("source").cloned().unwrap_or(Value::Null),
                    }));
                }
            }
        }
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
                "keys": by_key,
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
    let mut all_ok = true;

    for (idx, step) in steps.iter().enumerate() {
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
        let scope = override_scope
            .clone()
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
        let explicit_params = step.get("params").and_then(Value::as_object);
        let explicit_headers = step.get("headers").and_then(Value::as_object);
        let explicit_body = step.get("body");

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
                    "body": body_str,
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
                "body": body_str,
                "paramSources": param_sources,
                "multiCandidates": multi_hints,
            }));
            continue;
        }

        // 6. Execute via existing playground proxy (supports HTTPS + VPN proxy)
        let proxy_params = json!({
            "method": method,
            "url": full_url,
            "headers": headers,
            "body": body_str,
        });
        let resp = playground::proxy_request(&proxy_params).map_err(|e| e.message)?;
        let status = resp.get("status").and_then(Value::as_u64).unwrap_or(0);
        let elapsed_ms = resp.get("elapsedMs").and_then(Value::as_u64).unwrap_or(0);
        let raw_body = resp.get("body").and_then(Value::as_str).unwrap_or("");

        let parsed_body: Option<Value> = serde_json::from_str(raw_body).ok();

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

        step_results.push(json!({
            "index": idx,
            "api": format!("{method} {raw_path}"),
            "scope": scope,
            "usedUser": used_user,
            "url": full_url,
            "paramSources": param_sources,
            "multiCandidates": multi_hints,
            "status": status,
            "elapsedMs": elapsed_ms,
            "error": resp.get("error").cloned().unwrap_or(Value::Null),
            "extracted": step_extracted,
            "truncated": truncated,
            "response": resp_out,
        }));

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

        if !(200..300).contains(&status) {
            all_ok = false;
            if stop_on_error {
                break;
            }
        }
    }

    Ok(json!({
        "ok": all_ok,
        "env": {
            "baseUrl": base_url,
            "isTestEnv": true,
        },
        "dryRun": dry_run,
        "steps": step_results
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
