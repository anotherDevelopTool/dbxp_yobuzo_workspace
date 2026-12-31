import {
  buildExampleFromSchema,
  extractFromResponse,
  fillObjectFromContext,
  flattenAllJsonLeaves,
  lookupContextEntry,
  normKey,
} from "./contextEngine.js";
import { buildAppGroups, collectAllDataSources, routeApps } from "./filters.js";

const LS_SETTINGS = "ybz_pg_settings_v1";
const LS_CONTEXT = "ybz_pg_context_v1";
const LS_CONTEXT_META = "ybz_pg_context_meta_v1";
const LS_HISTORY = "ybz_pg_history_v1";
const LS_PAYLOADS = "ybz_pg_payloads_v1";
const LS_FIELD_HISTORY = "ybz_pg_field_history_v1";

const SENSITIVE_HISTORY_RE =
  /(password|passwd|pwd|secret|token|authorization|apikey|api_key|bearer|credential)/i;

function isSensitiveField(fieldName) {
  return SENSITIVE_HISTORY_RE.test(String(fieldName || ""));
}

function readJson(key, fallback) {
  try {
    const raw = localStorage.getItem(key);
    return raw ? JSON.parse(raw) : fallback;
  } catch {
    return fallback;
  }
}

function writeJson(key, val) {
  try {
    localStorage.setItem(key, JSON.stringify(val));
  } catch {
    // ignore quota errors
  }
}

export const ENV_PRESETS = [
  { id: "local", label: "Local", url: "http://127.0.0.1:40000" },
  { id: "staging", label: "Staging", url: "https://user.yobuzo-staging.jp" },
  { id: "custom", label: "Custom", url: "" },
];

export function createPlaygroundStore(invokeFn, onCatalogUpdated) {
  const savedSettings = readJson(LS_SETTINGS, {});

  let catalog = $state(null);
  let catalogSource = $state("");
  let catalogPath = $state("");
  let loadingCatalog = $state(false);

  let envId = $state(savedSettings.envId || "local");
  let baseUrl = $state(savedSettings.baseUrl || "http://127.0.0.1:8080");
  let similarityThreshold = $state(
    Number.isFinite(savedSettings.similarityThreshold)
      ? savedSettings.similarityThreshold
      : 0.78,
  );

  // Filters
  let search = $state("");
  let selectedApps = $state(new Set()); // empty = すべて
  let quickFilters = $state(new Set());
  let selectedDataSources = $state([]);

  // Selection & editor state
  let selectedRouteId = $state("");
  let paramsMap = $state({}); // { [name]: value }
  let headersList = $state([{ key: "Content-Type", value: "application/json", enabled: true }]);
  let bodyText = $state("");
  let bodyMode = $state("json"); // "json" | "form"
  let fillHints = $state({}); // { [fieldPath]: sourceLabel }

  // Response state
  let sending = $state(false);
  let lastResponse = $state(null);
  let lastExtracted = $state({});
  let listCandidates = $state([]);

  // Per-App context & history
  let contextByApp = $state(readJson(LS_CONTEXT, {}));
  let contextMetaByApp = $state(readJson(LS_CONTEXT_META, {}));
  let history = $state(readJson(LS_HISTORY, []));
  let fieldHistory = $state(readJson(LS_FIELD_HISTORY, {}));
  let savedPayloads = readJson(LS_PAYLOADS, {});

  // Derived data
  let routes = $derived(Array.isArray(catalog?.routes) ? catalog.routes : []);
  let allApps = $derived.by(() => {
    const base = [
      "YOBUZO_ADMIN",
      "YOBUZO_APP",
      "YOBUZO_DESK",
      "YOBUZO_PLUS",
      "YOBUZO_USER",
      "YOBUZO_AWS",
      "YOBUZO_SF",
    ];
    const fromCatalog = catalog?.apps ? Object.keys(catalog.apps) : [];
    const merged = [...new Set([...base, ...fromCatalog])];
    return merged;
  });
  let dataSources = $derived(collectAllDataSources(routes));
  let groupedData = $derived(
    buildAppGroups(catalog, {
      selectedApps,
      search,
      quickFilters,
      dataSources: selectedDataSources,
    }),
  );
  let selectedRoute = $derived(routes.find((r) => r.id === selectedRouteId) || null);
  let activeScope = $derived.by(() => {
    if (selectedApps.size === 1) return [...selectedApps][0];
    if (selectedRoute) return routeApps(selectedRoute)[0] || "GLOBAL";
    return "GLOBAL";
  });
  function findTokenAcrossScopes(preferredScope) {
    const tryScope = (sc) => {
      const ctx = contextByApp[sc];
      if (!ctx) return null;
      const meta = contextMetaByApp[sc] || {};
      const hit = lookupContextEntry("token", ctx, "", "", meta);
      return hit ? { value: String(hit.value), source: hit.source, scope: sc } : null;
    };
    const primary = tryScope(preferredScope);
    if (primary) return primary;
    for (const sc of Object.keys(contextByApp || {})) {
      if (sc === preferredScope) continue;
      const hit = tryScope(sc);
      if (hit) return hit;
    }
    return null;
  }

  let activeContext = $derived(contextByApp[activeScope] || {});
  let activeContextMeta = $derived(contextMetaByApp[activeScope] || {});
  let activeToken = $derived(findTokenAcrossScopes(activeScope)?.value || "");

  let fullUrl = $derived.by(() => {
    if (!selectedRoute) return baseUrl;
    let p = selectedRoute.path || "";
    const queryParts = [];
    for (const param of selectedRoute.parameters || []) {
      const val = paramsMap[param.name];
      if (param.in === "path") {
        if (val !== undefined && String(val).trim() !== "") {
          p = p.replaceAll(`{${param.name}}`, encodeURIComponent(String(val)));
        }
      } else if (param.in === "query") {
        if (val !== undefined && String(val).trim() !== "") {
          queryParts.push(`${encodeURIComponent(param.name)}=${encodeURIComponent(String(val))}`);
        }
      }
    }
    const cleanBase = String(baseUrl || "").replace(/\/+$/, "");
    const cleanPath = p.startsWith("/") ? p : `/${p}`;
    return queryParts.length > 0 ? `${cleanBase}${cleanPath}?${queryParts.join("&")}` : `${cleanBase}${cleanPath}`;
  });

  function persistSettings() {
    writeJson(LS_SETTINGS, { envId, baseUrl, similarityThreshold });
  }

  function setSimilarityThreshold(nextVal) {
    const num = Number(nextVal);
    if (!Number.isFinite(num)) return;
    similarityThreshold = Math.min(1, Math.max(0.5, num));
    persistSettings();
  }

  function setEnv(nextEnvId, customUrl) {
    envId = nextEnvId;
    if (customUrl !== undefined) {
      baseUrl = customUrl;
    } else {
      const preset = ENV_PRESETS.find((e) => e.id === nextEnvId);
      if (preset && preset.url) baseUrl = preset.url;
    }
    persistSettings();
  }

  function setBaseUrl(nextUrl) {
    baseUrl = nextUrl;
    persistSettings();
  }

  function toggleAppFilter(app) {
    const next = new Set(selectedApps);
    if (next.has(app)) next.delete(app);
    else next.add(app);
    selectedApps = next;
  }

  function clearAppFilter() {
    selectedApps = new Set();
  }

  function toggleQuickFilter(id) {
    const next = new Set(quickFilters);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    quickFilters = next;
  }

  function toggleDataSource(dsKey) {
    if (selectedDataSources.includes(dsKey)) {
      selectedDataSources = selectedDataSources.filter((d) => d !== dsKey);
    } else {
      selectedDataSources = [...selectedDataSources, dsKey];
    }
  }

  function resetFilters() {
    search = "";
    selectedApps = new Set();
    quickFilters = new Set();
    selectedDataSources = [];
  }

  function applyCatalog(nextCatalog, source = "", path = "") {
    catalog = nextCatalog;
    catalogSource = source;
    catalogPath = path;
    if (Array.isArray(nextCatalog?.routes)) {
      onCatalogUpdated?.(nextCatalog.routes);
    }
  }

  async function loadCatalog() {
    loadingCatalog = true;
    try {
      const res = await invokeFn("dashboard/playground/catalog/get");
      const parsed =
        typeof res?.catalogJson === "string"
          ? JSON.parse(res.catalogJson)
          : res?.catalog;
      if (parsed) {
        applyCatalog(parsed, res.source || "", res.path || "");
      }
      return res;
    } finally {
      loadingCatalog = false;
    }
  }

  function selectRoute(routeOrId) {
    const route =
      typeof routeOrId === "string"
        ? routes.find((r) => r.id === routeOrId)
        : routeOrId;
    if (!route) return;
    selectedRouteId = route.id;
    lastResponse = null;
    lastExtracted = {};

    const scope = routeApps(route)[0] || "GLOBAL";
    const scopeCtx = contextByApp[scope] || {};
    const scopeMeta = contextMetaByApp[scope] || {};
    const saved = savedPayloads[route.id];
    const nextHints = {};

    // Params
    const nextParams = {};
    for (const p of route.parameters || []) {
      const hit = lookupContextEntry(p.name, scopeCtx, route.path, p.name, scopeMeta, {
        threshold: similarityThreshold,
        schema: p.schema,
      });
      if (hit) {
        nextParams[p.name] = String(hit.value);
        nextHints[`param.${p.name}`] = {
          source: hit.source,
          score: hit.score,
          matchType: hit.matchType,
          matchedKey: hit.matchedKey,
        };
      } else {
        const prev = saved?.params?.[p.name];
        nextParams[p.name] = prev ?? p.default ?? p.example ?? "";
      }
    }
    paramsMap = nextParams;

    // Headers (always carry active token unless route explicitly sets requiresAuth === false)
    const baseHeaders = saved?.headers
      ? saved.headers.map((h) => ({ ...h }))
      : [{ key: "Content-Type", value: "application/json", enabled: true }];
    const tokHit = findTokenAcrossScopes(scope);
    if (tokHit && route.requiresAuth !== false) {
      const bearer = tokHit.value.startsWith("Bearer ") ? tokHit.value : `Bearer ${tokHit.value}`;
      const authIdx = baseHeaders.findIndex((h) => h.key.toLowerCase() === "authorization");
      if (authIdx >= 0) {
        baseHeaders[authIdx] = { ...baseHeaders[authIdx], value: bearer, enabled: true };
      } else {
        baseHeaders.push({ key: "Authorization", value: bearer, enabled: true });
      }
      nextHints["header.Authorization"] = {
        source: tokHit.source,
        score: 1,
        matchType: "exact",
        matchedKey: "token",
      };
    }
    headersList = baseHeaders;

    // Body
    const schema = route.requestBody?.schema;
    if (saved?.bodyText !== undefined && saved.bodyText.trim() !== "") {
      try {
        const parsedSaved = JSON.parse(saved.bodyText);
        if (parsedSaved && typeof parsedSaved === "object") {
          const filled = fillObjectFromContext(parsedSaved, schema, scopeCtx, {
            routePath: route.path,
            hintsMap: nextHints,
            ctxMeta: scopeMeta,
            threshold: similarityThreshold,
          });
          bodyText = JSON.stringify(filled, null, 2);
        } else {
          bodyText = saved.bodyText;
        }
      } catch {
        bodyText = saved.bodyText;
      }
    } else if (schema) {
      const ex = buildExampleFromSchema(schema);
      const filled =
        ex && typeof ex === "object"
          ? fillObjectFromContext(ex, schema, scopeCtx, {
              routePath: route.path,
              hintsMap: nextHints,
              ctxMeta: scopeMeta,
              threshold: similarityThreshold,
            })
          : ex;
      bodyText = filled !== null && filled !== undefined ? JSON.stringify(filled, null, 2) : "";
    } else {
      bodyText = "";
    }
    fillHints = nextHints;
    bodyMode = schema?.properties ? "form" : "json";
  }

  function resetBodyToSchema() {
    if (!selectedRoute?.requestBody?.schema) {
      bodyText = "";
      fillHints = {};
      return;
    }
    const ex = buildExampleFromSchema(selectedRoute.requestBody.schema);
    bodyText = ex !== null && ex !== undefined ? JSON.stringify(ex, null, 2) : "";
    // Clear body hints, keep param/header hints
    const kept = {};
    for (const [k, v] of Object.entries(fillHints)) {
      if (k.startsWith("param.") || k.startsWith("header.")) kept[k] = v;
    }
    fillHints = kept;
  }

  function autoFillFromContext() {
    if (!selectedRoute) return 0;
    let filledCount = 0;
    const scope = activeScope;
    const ctx = activeContext;
    const meta = activeContextMeta;
    const nextHints = {};

    const nextParams = { ...paramsMap };
    for (const p of selectedRoute.parameters || []) {
      const hit = lookupContextEntry(p.name, ctx, selectedRoute.path, p.name, meta, {
        threshold: similarityThreshold,
        schema: p.schema,
      });
      if (hit) {
        nextParams[p.name] = String(hit.value);
        nextHints[`param.${p.name}`] = {
          source: hit.source,
          score: hit.score,
          matchType: hit.matchType,
          matchedKey: hit.matchedKey,
        };
        filledCount += 1;
      }
    }
    paramsMap = nextParams;

    const tokHit = findTokenAcrossScopes(scope);
    if (tokHit && selectedRoute.requiresAuth !== false) {
      const bearer = tokHit.value.startsWith("Bearer ") ? tokHit.value : `Bearer ${tokHit.value}`;
      const idx = headersList.findIndex((h) => h.key.toLowerCase() === "authorization");
      if (idx >= 0) {
        headersList = headersList.map((h, i) => (i === idx ? { ...h, value: bearer, enabled: true } : h));
      } else {
        headersList = [...headersList, { key: "Authorization", value: bearer, enabled: true }];
      }
      nextHints["header.Authorization"] = {
        source: tokHit.source,
        score: 1,
        matchType: "exact",
        matchedKey: "token",
      };
      filledCount += 1;
    }

    if (bodyText.trim()) {
      try {
        const parsed = JSON.parse(bodyText);
        const bodyHints = {};
        const filled = fillObjectFromContext(parsed, selectedRoute.requestBody?.schema, ctx, {
          routePath: selectedRoute.path,
          hintsMap: bodyHints,
          ctxMeta: meta,
          threshold: similarityThreshold,
        });
        bodyText = JSON.stringify(filled, null, 2);
        Object.assign(nextHints, bodyHints);
        filledCount += Object.keys(bodyHints).length;
      } catch {
        // non-JSON body, skip
      }
    }
    fillHints = nextHints;
    return filledCount;
  }

  function importJsonToContext(parsedObj, mode = "key") {
    const scope = activeScope;
    const data = mode === "all" ? flattenAllJsonLeaves(parsedObj) : extractFromResponse(parsedObj).extracted;
    const keys = Object.keys(data || {});
    if (keys.length === 0) return { count: 0, keys: [] };

    const cur = { ...(contextByApp[scope] || {}), ...data };
    contextByApp = { ...contextByApp, [scope]: cur };
    writeJson(LS_CONTEXT, contextByApp);

    const curMeta = { ...(contextMetaByApp[scope] || {}) };
    for (const k of keys) curMeta[k] = "JSON貼付";
    contextMetaByApp = { ...contextMetaByApp, [scope]: curMeta };
    writeJson(LS_CONTEXT_META, contextMetaByApp);

    return { count: keys.length, keys };
  }

  function setContextValue(key, value, source = "手動") {
    const k = String(key || "").trim();
    if (!k) return;
    const scope = activeScope;
    const cur = { ...(contextByApp[scope] || {}), [k]: value };
    contextByApp = { ...contextByApp, [scope]: cur };
    writeJson(LS_CONTEXT, contextByApp);

    const curMeta = { ...(contextMetaByApp[scope] || {}), [k]: source };
    contextMetaByApp = { ...contextMetaByApp, [scope]: curMeta };
    writeJson(LS_CONTEXT_META, contextMetaByApp);
  }

  function deleteContextKey(key) {
    const scope = activeScope;
    const cur = { ...(contextByApp[scope] || {}) };
    delete cur[key];
    contextByApp = { ...contextByApp, [scope]: cur };
    writeJson(LS_CONTEXT, contextByApp);

    const curMeta = { ...(contextMetaByApp[scope] || {}) };
    delete curMeta[key];
    contextMetaByApp = { ...contextMetaByApp, [scope]: curMeta };
    writeJson(LS_CONTEXT_META, contextMetaByApp);
  }

  function clearContextScope() {
    const scope = activeScope;
    contextByApp = { ...contextByApp, [scope]: {} };
    writeJson(LS_CONTEXT, contextByApp);
    contextMetaByApp = { ...contextMetaByApp, [scope]: {} };
    writeJson(LS_CONTEXT_META, contextMetaByApp);
  }

  function applyCandidateToContext(candidate) {
    if (!candidate || typeof candidate !== "object") return;
    const scope = activeScope;
    const cur = { ...(contextByApp[scope] || {}), ...candidate };
    contextByApp = { ...contextByApp, [scope]: cur };
    writeJson(LS_CONTEXT, contextByApp);

    const src = selectedRoute?.operationId || selectedRoute?.path || "リスト選択";
    const curMeta = { ...(contextMetaByApp[scope] || {}) };
    for (const k of Object.keys(candidate)) curMeta[k] = src;
    contextMetaByApp = { ...contextMetaByApp, [scope]: curMeta };
    writeJson(LS_CONTEXT_META, contextMetaByApp);
  }

  async function sendRequest() {
    if (!selectedRoute || sending) return null;
    sending = true;
    lastExtracted = {};

    const headersObj = {};
    for (const h of headersList) {
      if (h.enabled && h.key.trim()) {
        headersObj[h.key.trim()] = h.value;
      }
    }
    const method = selectedRoute.method || "GET";
    const sendBody = method !== "GET" && method !== "HEAD" && bodyText.trim() ? bodyText : null;

    // Save last payload for this route
    savedPayloads[selectedRoute.id] = {
      params: { ...paramsMap },
      headers: headersList.map((h) => ({ ...h })),
      bodyText,
    };
    writeJson(LS_PAYLOADS, savedPayloads);

    // Record field-level input history (excluding sensitive fields)
    for (const [pk, pv] of Object.entries(paramsMap || {})) {
      recordFieldValue(pk, pv);
    }
    for (const h of headersList || []) {
      if (h.enabled && h.key && h.value) {
        recordFieldValue(h.key, h.value);
      }
    }
    if (bodyText.trim()) {
      try {
        recordObjectFields(JSON.parse(bodyText));
      } catch {
        // ignore invalid JSON
      }
    }

    try {
      const res = await invokeFn("dashboard/playground/proxy", {
        method,
        url: fullUrl,
        headers: headersObj,
        body: sendBody,
      });
      lastResponse = res;

      // Auto-extract context variables from JSON response
      if (res?.body) {
        try {
          const parsed = JSON.parse(res.body);
          const { extracted, listCandidates: cands } = extractFromResponse(parsed);
          if (Object.keys(extracted).length > 0) {
            lastExtracted = extracted;
            const scope = activeScope;
            contextByApp = {
              ...contextByApp,
              [scope]: { ...(contextByApp[scope] || {}), ...extracted },
            };
            writeJson(LS_CONTEXT, contextByApp);

            const src = selectedRoute?.operationId || selectedRoute?.path || "レスポンス";
            const nextMeta = { ...(contextMetaByApp[scope] || {}) };
            for (const k of Object.keys(extracted)) nextMeta[k] = src;
            contextMetaByApp = { ...contextMetaByApp, [scope]: nextMeta };
            writeJson(LS_CONTEXT_META, contextMetaByApp);
          }
          if (cands.length > 0) {
            listCandidates = cands;
          }
        } catch {
          // non-JSON response
        }
      }

      // Push history
      const entry = {
        id: `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        timestamp: Date.now(),
        routeId: selectedRoute.id,
        method,
        url: fullUrl,
        status: res?.status || 0,
        elapsedMs: res?.elapsedMs || 0,
        bodyText,
        headers: headersList.map((h) => ({ ...h })),
        params: { ...paramsMap },
      };
      history = [entry, ...history].slice(0, 60);
      writeJson(LS_HISTORY, history);
      return res;
    } finally {
      sending = false;
    }
  }

  function replayHistory(entry) {
    const route = routes.find((r) => r.id === entry.routeId);
    if (route) {
      selectedRouteId = route.id;
    }
    paramsMap = { ...(entry.params || {}) };
    headersList = Array.isArray(entry.headers) ? entry.headers.map((h) => ({ ...h })) : headersList;
    bodyText = entry.bodyText || "";
  }

  function clearHistory() {
    history = [];
    writeJson(LS_HISTORY, []);
  }

  function getFieldHistory(fieldName) {
    const nk = normKey(fieldName);
    if (!nk || isSensitiveField(fieldName)) return [];
    const list = fieldHistory[nk];
    return Array.isArray(list) ? list : [];
  }

  function recordFieldValue(fieldName, rawVal) {
    const nk = normKey(fieldName);
    if (!nk || isSensitiveField(fieldName)) return;
    if (rawVal === undefined || rawVal === null || typeof rawVal === "object") return;
    const val = String(rawVal).trim();
    if (!val || val.length > 200) return;
    const prev = Array.isArray(fieldHistory[nk]) ? fieldHistory[nk] : [];
    const next = [val, ...prev.filter((item) => item !== val)].slice(0, 10);
    if (next.length === prev.length && next.every((v, i) => v === prev[i])) return;
    fieldHistory = { ...fieldHistory, [nk]: next };
    writeJson(LS_FIELD_HISTORY, fieldHistory);
  }

  function recordObjectFields(obj) {
    if (!obj || typeof obj !== "object") return;
    if (Array.isArray(obj)) {
      obj.slice(0, 5).forEach((it) => recordObjectFields(it));
      return;
    }
    for (const [k, v] of Object.entries(obj)) {
      if (v && typeof v === "object") {
        recordObjectFields(v);
      } else if (typeof v === "string" || typeof v === "number") {
        recordFieldValue(k, v);
      }
    }
  }

  function removeFieldHistoryValue(fieldName, val) {
    const nk = normKey(fieldName);
    if (!nk) return;
    const prev = Array.isArray(fieldHistory[nk]) ? fieldHistory[nk] : [];
    const next = prev.filter((item) => item !== val);
    fieldHistory = { ...fieldHistory, [nk]: next };
    writeJson(LS_FIELD_HISTORY, fieldHistory);
  }

  function clearFieldHistory(fieldName) {
    const nk = normKey(fieldName);
    if (!nk) return;
    const next = { ...fieldHistory };
    delete next[nk];
    fieldHistory = next;
    writeJson(LS_FIELD_HISTORY, fieldHistory);
  }

  return {
    get catalog() { return catalog; },
    get catalogSource() { return catalogSource; },
    get catalogPath() { return catalogPath; },
    get loadingCatalog() { return loadingCatalog; },
    get envId() { return envId; },
    get baseUrl() { return baseUrl; },
    get similarityThreshold() { return similarityThreshold; },
    get search() { return search; },
    set search(v) { search = v; },
    get selectedApps() { return selectedApps; },
    get quickFilters() { return quickFilters; },
    get selectedDataSources() { return selectedDataSources; },
    get selectedRouteId() { return selectedRouteId; },
    get selectedRoute() { return selectedRoute; },
    get paramsMap() { return paramsMap; },
    set paramsMap(v) { paramsMap = v; },
    get headersList() { return headersList; },
    set headersList(v) { headersList = v; },
    get bodyText() { return bodyText; },
    set bodyText(v) { bodyText = v; },
    get bodyMode() { return bodyMode; },
    set bodyMode(v) { bodyMode = v; },
    get fillHints() { return fillHints; },
    get sending() { return sending; },
    get lastResponse() { return lastResponse; },
    get lastExtracted() { return lastExtracted; },
    get listCandidates() { return listCandidates; },
    get routes() { return routes; },
    get allApps() { return allApps; },
    get dataSources() { return dataSources; },
    get groupedData() { return groupedData; },
    get activeScope() { return activeScope; },
    get activeContext() { return activeContext; },
    get activeContextMeta() { return activeContextMeta; },
    get activeToken() { return activeToken; },
    get fullUrl() { return fullUrl; },
    get history() { return history; },
    get fieldHistory() { return fieldHistory; },

    setEnv,
    setBaseUrl,
    setSimilarityThreshold,
    importJsonToContext,
    toggleAppFilter,
    clearAppFilter,
    toggleQuickFilter,
    toggleDataSource,
    resetFilters,
    applyCatalog,
    loadCatalog,
    selectRoute,
    resetBodyToSchema,
    autoFillFromContext,
    setContextValue,
    deleteContextKey,
    clearContextScope,
    applyCandidateToContext,
    sendRequest,
    replayHistory,
    clearHistory,
    getFieldHistory,
    recordFieldValue,
    removeFieldHistoryValue,
    clearFieldHistory,
  };
}
