import {
  buildExampleFromSchema,
  extractFromResponse,
  fillObjectFromContext,
  flattenAllJsonLeaves,
  lookupContextEntry,
  normKey,
} from "./contextEngine.js";
import { buildAppGroups, collectAllDataSources, routeApps } from "./filters.js";
import {
  extractLoginIdentity,
  getScopeProfiles,
  normalizeToken,
  decodeJwtPayload,
  upsertAuthProfile,
} from "./authProfiles.js";

const LS_SETTINGS = "ybz_pg_settings_v1";
const LS_CONTEXT = "ybz_pg_context_v1";
const LS_CONTEXT_META = "ybz_pg_context_meta_v1";
const LS_CONTEXT_LIST = "ybz_pg_context_list_v1";
const LS_AUTH_PROFILES = "ybz_pg_auth_profiles_v1";
const LS_HISTORY = "ybz_pg_history_v1";
const LS_PAYLOADS = "ybz_pg_payloads_v1";
const LS_FIELD_HISTORY = "ybz_pg_field_history_v1";
const LS_FAVORITES = "ybz_pg_favorites_v1";
const LS_RECENTS = "ybz_pg_recent_routes_v1";
const LS_ROUTE_TAGS = "ybz_pg_route_tags_v1";
const LS_OPEN_TABS = "ybz_pg_open_tabs_v1";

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
  let selectedRouteScope = $state("");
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

  function migrateLegacyContext(legacyByApp, legacyMetaByApp) {
    const out = {};
    for (const [sc, obj] of Object.entries(legacyByApp || {})) {
      if (!obj || typeof obj !== "object") continue;
      const meta = legacyMetaByApp?.[sc] || {};
      out[sc] = Object.entries(obj).map(([k, v], i) => ({
        id: `cx-${sc}-${i}-${Math.random().toString(36).slice(2, 6)}`,
        key: k,
        value: v,
        source: meta[k] || "移行",
      }));
    }
    return out;
  }

  function loadInitialContextList() {
    const list = readJson(LS_CONTEXT_LIST, null);
    if (list && typeof list === "object" && !Array.isArray(list)) return list;
    return migrateLegacyContext(readJson(LS_CONTEXT, {}), readJson(LS_CONTEXT_META, {}));
  }

  function buildScopeProjections(entries) {
    const map = {};
    const meta = {};
    const multi = {};
    for (const item of entries || []) {
      if (!item || !item.key) continue;
      if (!(item.key in map)) {
        map[item.key] = item.value;
        meta[item.key] = item.source || "";
      }
      if (!multi[item.key]) multi[item.key] = [];
      multi[item.key].push(item);
    }
    return { map, meta, multi };
  }

  // Per-App context & history
  let contextListByApp = $state(loadInitialContextList());
  let authProfilesByScope = $state(readJson(LS_AUTH_PROFILES, {}));
  let history = $state(readJson(LS_HISTORY, []));
  let fieldHistory = $state(readJson(LS_FIELD_HISTORY, {}));
  let savedPayloads = readJson(LS_PAYLOADS, {});
  let favoriteIds = $state(readJson(LS_FAVORITES, []));
  let recentRouteIds = $state(readJson(LS_RECENTS, []));
  let routeTags = $state(readJson(LS_ROUTE_TAGS, {}));
  let openTabIds = $state(readJson(LS_OPEN_TABS, []));
  let onlyFavorites = $state(false);
  let onlyRecent = $state(false);
  let selectedTag = $state("");

  let backendSaveTimer = null;
  let stateHydrated = false;

  function scheduleBackendSave() {
    if (!stateHydrated) return;
    clearTimeout(backendSaveTimer);
    backendSaveTimer = setTimeout(() => {
      const payload = {
        settings: { envId, baseUrl, similarityThreshold },
        contextListByApp,
        authProfilesByScope,
        favoriteIds,
        recentRouteIds,
        routeTags,
        openTabIds,
        fieldHistory,
        savedPayloads,
        history: history.slice(0, 40),
      };
      invokeFn("dashboard/playground/state/save", { state: payload }).catch(() => {});
    }, 250);
  }

  async function hydrateFromBackend() {
    try {
      const res = await invokeFn("dashboard/playground/state/get");
      if (res?.exists && res?.state && typeof res.state === "object") {
        const st = res.state;
        if (st.settings) {
          if (st.settings.envId) envId = st.settings.envId;
          if (st.settings.baseUrl) baseUrl = st.settings.baseUrl;
          if (Number.isFinite(st.settings.similarityThreshold)) {
            similarityThreshold = st.settings.similarityThreshold;
          }
          writeJson(LS_SETTINGS, { envId, baseUrl, similarityThreshold });
        }
        if (st.contextListByApp && typeof st.contextListByApp === "object") {
          contextListByApp = st.contextListByApp;
          writeJson(LS_CONTEXT_LIST, contextListByApp);
        }
        if (st.authProfilesByScope && typeof st.authProfilesByScope === "object") {
          authProfilesByScope = st.authProfilesByScope;
          writeJson(LS_AUTH_PROFILES, authProfilesByScope);
        }
        if (Array.isArray(st.favoriteIds)) {
          favoriteIds = st.favoriteIds;
          writeJson(LS_FAVORITES, favoriteIds);
        }
        if (Array.isArray(st.recentRouteIds)) {
          recentRouteIds = st.recentRouteIds;
          writeJson(LS_RECENTS, recentRouteIds);
        }
        if (st.routeTags && typeof st.routeTags === "object") {
          routeTags = st.routeTags;
          writeJson(LS_ROUTE_TAGS, routeTags);
        }
        if (Array.isArray(st.openTabIds)) {
          openTabIds = st.openTabIds;
          writeJson(LS_OPEN_TABS, openTabIds);
        }
        if (st.fieldHistory && typeof st.fieldHistory === "object") {
          fieldHistory = st.fieldHistory;
          writeJson(LS_FIELD_HISTORY, fieldHistory);
        }
        if (st.savedPayloads && typeof st.savedPayloads === "object") {
          savedPayloads = st.savedPayloads;
          writeJson(LS_PAYLOADS, savedPayloads);
        }
        if (Array.isArray(st.history)) {
          history = st.history;
          writeJson(LS_HISTORY, history);
        }
      } else {
        stateHydrated = true;
        scheduleBackendSave();
        return;
      }
    } catch {
      // keep localStorage fallback
    } finally {
      stateHydrated = true;
    }
  }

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
  let favoriteSet = $derived(new Set(favoriteIds));
  let favoriteRoutes = $derived(
    favoriteIds.map((id) => routes.find((r) => r.id === id)).filter(Boolean),
  );
  let recentRoutes = $derived(
    recentRouteIds.map((id) => routes.find((r) => r.id === id)).filter(Boolean),
  );
  let openTabRoutes = $derived(
    openTabIds.map((id) => routes.find((r) => r.id === id)).filter(Boolean),
  );
  let allRouteTags = $derived.by(() => {
    const counts = new Map();
    for (const tags of Object.values(routeTags || {})) {
      for (const tg of tags || []) {
        counts.set(tg, (counts.get(tg) || 0) + 1);
      }
    }
    return [...counts.entries()]
      .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
      .map(([name, count]) => ({ name, count }));
  });
  let activeScope = $derived.by(() => {
    if (selectedApps.size === 1) return [...selectedApps][0];
    if (selectedRouteScope && selectedRoute && routeApps(selectedRoute).includes(selectedRouteScope)) {
      return selectedRouteScope;
    }
    if (selectedRoute) return routeApps(selectedRoute)[0] || "GLOBAL";
    return "GLOBAL";
  });
  function findTokenAcrossScopes(preferredScope) {
    const tryScope = (sc) => {
      const entries = contextListByApp[sc];
      if (!entries || entries.length === 0) return null;
      const proj = buildScopeProjections(entries);
      const hit = lookupContextEntry("token", proj.map, "", "", proj.meta, { multiCtx: proj.multi });
      return hit ? { value: String(hit.value), source: hit.source, scope: sc, candidates: hit.candidates } : null;
    };
    const primary = tryScope(preferredScope);
    if (primary) return primary;
    for (const sc of Object.keys(contextListByApp || {})) {
      if (sc === preferredScope) continue;
      const hit = tryScope(sc);
      if (hit) return hit;
    }
    return null;
  }

  let activeContextEntries = $derived(contextListByApp[activeScope] || []);
  let activeProj = $derived(buildScopeProjections(activeContextEntries));
  let activeContext = $derived(activeProj.map);
  let activeContextMeta = $derived(activeProj.meta);
  let activeMultiCtx = $derived(activeProj.multi);
  let activeProfileInfo = $derived(getScopeProfiles(authProfilesByScope, activeScope, envId));
  let activeAuthProfile = $derived(activeProfileInfo.activeProfile);
  let activeAuthProfiles = $derived(activeProfileInfo.profiles);
  let activeToken = $derived(activeAuthProfile?.token || findTokenAcrossScopes(activeScope)?.value || "");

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
    scheduleBackendSave();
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
      await hydrateFromBackend();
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

  function selectRoute(routeOrId, preferredScope = "") {
    const route =
      typeof routeOrId === "string"
        ? routes.find((r) => r.id === routeOrId)
        : routeOrId;
    if (!route) return;
    selectedRouteId = route.id;
    const apps = routeApps(route);
    selectedRouteScope = preferredScope && apps.includes(preferredScope) ? preferredScope : "";
    lastResponse = null;
    lastExtracted = {};
    touchOpenTab(route.id);

    const scope = selectedRouteScope || apps[0] || "GLOBAL";
    const proj = buildScopeProjections(contextListByApp[scope] || []);
    const scopeCtx = proj.map;
    const scopeMeta = proj.meta;
    const scopeMulti = proj.multi;
    const saved = savedPayloads[route.id];
    const nextHints = {};

    // Params
    const nextParams = {};
    for (const p of route.parameters || []) {
      const hit = lookupContextEntry(p.name, scopeCtx, route.path, p.name, scopeMeta, {
        threshold: similarityThreshold,
        schema: p.schema,
        multiCtx: scopeMulti,
      });
      if (hit) {
        nextParams[p.name] = String(hit.value);
        nextHints[`param.${p.name}`] = {
          source: hit.source,
          score: hit.score,
          matchType: hit.matchType,
          matchedKey: hit.matchedKey,
          candidates: hit.candidates,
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
        candidates: tokHit.candidates,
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
            multiCtx: scopeMulti,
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
              multiCtx: scopeMulti,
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
    const multiCtx = activeMultiCtx;
    const nextHints = {};

    const nextParams = { ...paramsMap };
    for (const p of selectedRoute.parameters || []) {
      const hit = lookupContextEntry(p.name, ctx, selectedRoute.path, p.name, meta, {
        threshold: similarityThreshold,
        schema: p.schema,
        multiCtx,
      });
      if (hit) {
        nextParams[p.name] = String(hit.value);
        nextHints[`param.${p.name}`] = {
          source: hit.source,
          score: hit.score,
          matchType: hit.matchType,
          matchedKey: hit.matchedKey,
          candidates: hit.candidates,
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
        candidates: tokHit.candidates,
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
          multiCtx,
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

  function saveContextList() {
    writeJson(LS_CONTEXT_LIST, contextListByApp);
    scheduleBackendSave();
  }

  function saveAuthProfiles() {
    writeJson(LS_AUTH_PROFILES, authProfilesByScope);
    scheduleBackendSave();
  }

  function syncTokenToContextTop(scope, token, sourceLabel) {
    const cleanTok = normalizeToken(token);
    if (!cleanTok) return;
    const list = [...(contextListByApp[scope] || [])].filter(
      (it) => !(it && String(it.key || "").toLowerCase() === "token" && String(it.value || "") === cleanTok),
    );
    list.unshift({
      id: `cx-tok-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 5)}`,
      key: "token",
      value: cleanTok,
      source: sourceLabel || "登录会话",
    });
    contextListByApp = { ...contextListByApp, [scope]: list };
    writeJson(LS_CONTEXT_LIST, contextListByApp);
  }

  function applyAuthHeaderToEditor(token) {
    const cleanTok = normalizeToken(token);
    if (!cleanTok) return;
    const bearer = `Bearer ${cleanTok}`;
    const idx = headersList.findIndex((h) => h.key.toLowerCase() === "authorization");
    if (idx >= 0) {
      headersList = headersList.map((h, i) => (i === idx ? { ...h, value: bearer, enabled: true } : h));
    } else if (selectedRoute && selectedRoute.requiresAuth !== false) {
      headersList = [...headersList, { key: "Authorization", value: bearer, enabled: true }];
    }
  }

  function switchAuthProfile(profileId, scope = activeScope) {
    const bucket = authProfilesByScope?.[scope];
    if (!bucket || !Array.isArray(bucket.profiles)) return false;
    const target = bucket.profiles.find((p) => p.id === profileId);
    if (!target) return false;
    authProfilesByScope = {
      ...authProfilesByScope,
      [scope]: { ...bucket, activeProfileId: target.id },
    };
    saveAuthProfiles();
    syncTokenToContextTop(scope, target.token, `账号:${target.label || target.accountKey}`);
    applyAuthHeaderToEditor(target.token);
    scheduleBackendSave();
    return true;
  }

  function renameAuthProfile(profileId, newLabel, scope = activeScope) {
    const label = String(newLabel || "").trim();
    if (!label) return;
    const bucket = authProfilesByScope?.[scope];
    if (!bucket || !Array.isArray(bucket.profiles)) return;
    const nextProfiles = bucket.profiles.map((p) =>
      p.id === profileId ? { ...p, label, customLabel: true } : p,
    );
    authProfilesByScope = {
      ...authProfilesByScope,
      [scope]: { ...bucket, profiles: nextProfiles },
    };
    saveAuthProfiles();
  }

  function togglePinAuthProfile(profileId, scope = activeScope) {
    const bucket = authProfilesByScope?.[scope];
    if (!bucket || !Array.isArray(bucket.profiles)) return;
    const nextProfiles = bucket.profiles.map((p) =>
      p.id === profileId ? { ...p, pinned: !p.pinned } : p,
    );
    authProfilesByScope = {
      ...authProfilesByScope,
      [scope]: { ...bucket, profiles: nextProfiles },
    };
    saveAuthProfiles();
  }

  function deleteAuthProfile(profileId, scope = activeScope) {
    const bucket = authProfilesByScope?.[scope];
    if (!bucket || !Array.isArray(bucket.profiles)) return;
    const nextProfiles = bucket.profiles.filter((p) => p.id !== profileId);
    const nextActive =
      bucket.activeProfileId === profileId
        ? nextProfiles[0]?.id || ""
        : bucket.activeProfileId;
    authProfilesByScope = {
      ...authProfilesByScope,
      [scope]: { activeProfileId: nextActive, profiles: nextProfiles },
    };
    saveAuthProfiles();
    const newActive = nextProfiles.find((p) => p.id === nextActive);
    if (newActive) {
      syncTokenToContextTop(scope, newActive.token, `账号:${newActive.label || newActive.accountKey}`);
      applyAuthHeaderToEditor(newActive.token);
    }
  }

  function addManualAuthProfile({ label, token, accountKey }, scope = activeScope) {
    const cleanTok = normalizeToken(token);
    if (!cleanTok) return false;
    const claims = decodeJwtPayload(cleanTok) || {};
    const acct = String(accountKey || claims.email || claims.phone_number || claims.sub || `manual-${cleanTok.slice(0, 6)}`).trim();
    const finalLabel = String(label || acct).trim();
    const expiresAt = Number.isFinite(claims.exp) ? new Date(Number(claims.exp) * 1000).toISOString() : "";
    const incoming = {
      id: `prof-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
      label: finalLabel,
      customLabel: Boolean(label && label.trim()),
      pinned: false,
      accountKey: acct,
      envId: envId || "custom",
      token: cleanTok,
      userId: String(claims.user_id || claims.sub || ""),
      role: String(claims.role || ""),
      loginApi: "手动添加",
      loggedInAt: new Date().toISOString(),
      expiresAt,
      extra: {},
    };
    authProfilesByScope = upsertAuthProfile(authProfilesByScope, scope, incoming);
    saveAuthProfiles();
    syncTokenToContextTop(scope, cleanTok, `账号:${finalLabel}`);
    applyAuthHeaderToEditor(cleanTok);
    return true;
  }

  const MAX_CTX_PER_KEY = 5;
  const MAX_CTX_PER_SCOPE = 120;

  function isProtectedCtxEntry(it) {
    if (!it) return false;
    if (it.pinned) return true;
    const src = String(it.source || "");
    if (src === "手動" || src === "JSON貼付" || src.startsWith("账号:")) return true;
    const low = String(it.key || "").toLowerCase();
    return ["token", "accesstoken", "access_token", "idtoken", "jwt"].includes(low);
  }

  function trimContextList(list) {
    // 1. Per-key cap (keep newest + protected first)
    const perKeyCount = new Map();
    const afterKeyCap = [];
    for (const it of list) {
      if (!it || !it.key) continue;
      const c = perKeyCount.get(it.key) || 0;
      if (c < MAX_CTX_PER_KEY || isProtectedCtxEntry(it)) {
        afterKeyCap.push(it);
        perKeyCount.set(it.key, c + 1);
      }
    }
    if (afterKeyCap.length <= MAX_CTX_PER_SCOPE) return afterKeyCap;
    // 2. Per-scope cap (evict oldest unprotected entries from tail)
    const out = [...afterKeyCap];
    while (out.length > MAX_CTX_PER_SCOPE) {
      let dropIdx = -1;
      for (let i = out.length - 1; i >= 0; i -= 1) {
        if (!isProtectedCtxEntry(out[i])) {
          dropIdx = i;
          break;
        }
      }
      if (dropIdx === -1) break;
      out.splice(dropIdx, 1);
    }
    return out;
  }

  function upsertContextEntries(scope, kvObj, source, { appendDuplicate = false } = {}) {
    let list = [...(contextListByApp[scope] || [])];
    const now = Date.now();
    for (const [rawKey, val] of Object.entries(kvObj || {})) {
      const k = String(rawKey || "").trim();
      if (!k) continue;
      if (appendDuplicate) {
        const existingIdx = list.findIndex((it) => it.key === k && String(it.value) === String(val));
        if (existingIdx !== -1) {
          const [hit] = list.splice(existingIdx, 1);
          list.unshift({ ...hit, source, updatedAt: now });
        } else {
          list.unshift({
            id: `cx-${now.toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
            key: k,
            value: val,
            source,
            updatedAt: now,
          });
        }
      } else {
        // Remove identical key+value or key+source so the fresh value moves to the top
        const existing = list.find((it) => it.key === k && (it.source === source || String(it.value) === String(val)));
        const keepPinned = Boolean(existing?.pinned);
        const keepId = existing?.id || `cx-${now.toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
        list = list.filter((it) => !(it.key === k && (it.source === source || String(it.value) === String(val))));
        const nextEntry = { id: keepId, key: k, value: val, source, updatedAt: now, ...(keepPinned ? { pinned: true } : {}) };
        // Respect pinned/manual #1 entry for this key by inserting right after it
        const firstSameKeyIdx = list.findIndex((it) => it.key === k);
        if (firstSameKeyIdx !== -1 && (list[firstSameKeyIdx].pinned || list[firstSameKeyIdx].source === "手動")) {
          list.splice(firstSameKeyIdx + 1, 0, nextEntry);
        } else {
          list.unshift(nextEntry);
        }
      }
    }
    contextListByApp = { ...contextListByApp, [scope]: trimContextList(list) };
    saveContextList();
  }

  function togglePinContextEntry(entryId) {
    const scope = activeScope;
    const list = (contextListByApp[scope] || []).map((it) =>
      it.id === entryId ? { ...it, pinned: !it.pinned } : it,
    );
    contextListByApp = { ...contextListByApp, [scope]: list };
    saveContextList();
  }

  function pruneAutoContext() {
    const scope = activeScope;
    const prev = contextListByApp[scope] || [];
    const kept = prev.filter((it) => isProtectedCtxEntry(it));
    const removed = prev.length - kept.length;
    contextListByApp = { ...contextListByApp, [scope]: kept };
    saveContextList();
    return removed;
  }

  function importJsonToContext(parsedObj, mode = "key") {
    const scope = activeScope;
    const data = mode === "all" ? flattenAllJsonLeaves(parsedObj) : extractFromResponse(parsedObj).extracted;
    const keys = Object.keys(data || {});
    if (keys.length === 0) return { count: 0, keys: [] };
    upsertContextEntries(scope, data, "JSON貼付", { appendDuplicate: true });
    return { count: keys.length, keys };
  }

  function setContextValue(key, value, source = "手動", options = {}) {
    const k = String(key || "").trim();
    if (!k) return;
    upsertContextEntries(activeScope, { [k]: value }, source, {
      appendDuplicate: Boolean(options?.allowDuplicate),
    });
  }

  function updateContextEntry(entryId, newValue) {
    const scope = activeScope;
    const list = (contextListByApp[scope] || []).map((it) =>
      it.id === entryId ? { ...it, value: newValue } : it,
    );
    contextListByApp = { ...contextListByApp, [scope]: list };
    saveContextList();
  }

  function promoteContextEntry(entryId) {
    const scope = activeScope;
    const list = [...(contextListByApp[scope] || [])];
    const idx = list.findIndex((it) => it.id === entryId);
    if (idx <= 0) return;
    const [target] = list.splice(idx, 1);
    const firstSameKey = list.findIndex((it) => it.key === target.key);
    const insertAt = firstSameKey === -1 ? 0 : firstSameKey;
    list.splice(insertAt, 0, target);
    contextListByApp = { ...contextListByApp, [scope]: list };
    saveContextList();
  }

  function deleteContextEntry(entryId) {
    const scope = activeScope;
    const list = (contextListByApp[scope] || []).filter((it) => it.id !== entryId);
    contextListByApp = { ...contextListByApp, [scope]: list };
    saveContextList();
  }

  function deleteContextKey(key) {
    const scope = activeScope;
    const list = (contextListByApp[scope] || []).filter((it) => it.key !== key);
    contextListByApp = { ...contextListByApp, [scope]: list };
    saveContextList();
  }

  function clearContextScope() {
    const scope = activeScope;
    contextListByApp = { ...contextListByApp, [scope]: [] };
    saveContextList();
  }

  function applyCandidateToContext(candidate) {
    if (!candidate || typeof candidate !== "object") return;
    const src = selectedRoute?.operationId || selectedRoute?.path || "リスト選択";
    upsertContextEntries(activeScope, candidate, src, { appendDuplicate: false });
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
      if (res && res.status >= 200 && res.status < 300) {
        recordRecentRoute(selectedRoute.id);
      }

      // Auto-extract context variables & multi-user auth profile from JSON response
      if (res?.body) {
        try {
          const parsed = JSON.parse(res.body);
          const { extracted, listCandidates: cands } = extractFromResponse(parsed);
          if (Object.keys(extracted).length > 0) {
            lastExtracted = extracted;
            const src = selectedRoute?.operationId || selectedRoute?.path || "レスポンス";
            upsertContextEntries(activeScope, extracted, src, { appendDuplicate: false });
          }
          if (res.status >= 200 && res.status < 300) {
            const prof = extractLoginIdentity({
              route: selectedRoute,
              bodyText,
              responseJson: parsed,
              envId,
            });
            if (prof) {
              authProfilesByScope = upsertAuthProfile(authProfilesByScope, activeScope, prof);
              saveAuthProfiles();
              syncTokenToContextTop(activeScope, prof.token, `账号:${prof.label || prof.accountKey}`);
            }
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
      scheduleBackendSave();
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
    scheduleBackendSave();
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

  function touchOpenTab(routeId) {
    if (!routeId) return;
    if (!openTabIds.includes(routeId)) {
      const nextTabs = [...openTabIds, routeId].slice(-8);
      openTabIds = nextTabs;
      writeJson(LS_OPEN_TABS, nextTabs);
      scheduleBackendSave();
    }
  }

  function recordRecentRoute(routeId) {
    if (!routeId) return;
    const nextRecents = [routeId, ...recentRouteIds.filter((id) => id !== routeId)].slice(0, 8);
    recentRouteIds = nextRecents;
    writeJson(LS_RECENTS, nextRecents);
    scheduleBackendSave();
  }

  function closeTab(routeId) {
    const idx = openTabIds.indexOf(routeId);
    if (idx === -1) return;
    const nextTabs = openTabIds.filter((id) => id !== routeId);
    openTabIds = nextTabs;
    writeJson(LS_OPEN_TABS, nextTabs);
    scheduleBackendSave();
    if (selectedRouteId === routeId && nextTabs.length > 0) {
      const fallback = nextTabs[Math.min(idx, nextTabs.length - 1)];
      selectRoute(fallback);
    }
  }

  function toggleFavorite(routeId) {
    if (!routeId) return;
    if (favoriteIds.includes(routeId)) {
      favoriteIds = favoriteIds.filter((id) => id !== routeId);
    } else {
      favoriteIds = [routeId, ...favoriteIds];
    }
    writeJson(LS_FAVORITES, favoriteIds);
    scheduleBackendSave();
  }

  function isFavorite(routeId) {
    return favoriteSet.has(routeId);
  }

  function addRouteTag(routeId, rawTag) {
    const tag = String(rawTag || "").trim().replace(/^#/, "");
    if (!routeId || !tag) return;
    const prev = Array.isArray(routeTags[routeId]) ? routeTags[routeId] : [];
    if (prev.includes(tag)) return;
    routeTags = { ...routeTags, [routeId]: [...prev, tag] };
    writeJson(LS_ROUTE_TAGS, routeTags);
    scheduleBackendSave();
  }

  function removeRouteTag(routeId, tag) {
    const prev = Array.isArray(routeTags[routeId]) ? routeTags[routeId] : [];
    const next = prev.filter((t) => t !== tag);
    const copy = { ...routeTags };
    if (next.length > 0) copy[routeId] = next;
    else delete copy[routeId];
    routeTags = copy;
    if (selectedTag === tag && !Object.values(copy).some((arr) => arr.includes(tag))) {
      selectedTag = "";
    }
    writeJson(LS_ROUTE_TAGS, copy);
    scheduleBackendSave();
  }

  function toggleOnlyFavorites() {
    onlyFavorites = !onlyFavorites;
    if (onlyFavorites) onlyRecent = false;
  }

  function toggleOnlyRecent() {
    onlyRecent = !onlyRecent;
    if (onlyRecent) onlyFavorites = false;
  }

  function setSelectedTag(tag) {
    selectedTag = selectedTag === tag ? "" : tag;
  }

  function clearFieldHistory(fieldName) {
    const nk = normKey(fieldName);
    if (!nk) return;
    const next = { ...fieldHistory };
    delete next[nk];
    fieldHistory = next;
    writeJson(LS_FIELD_HISTORY, fieldHistory);
  }

  function getSavedStateForRoute(routeId) {
    if (!routeId) return null;
    return {
      savedPayload: savedPayloads[routeId] || null,
      favorite: favoriteSet.has(routeId),
      tags: routeTags[routeId] || [],
    };
  }

  function saveStateForRoute(routeId, nextObj) {
    if (!routeId || !nextObj || typeof nextObj !== "object") return;
    if ("savedPayload" in nextObj) {
      if (nextObj.savedPayload && typeof nextObj.savedPayload === "object") {
        savedPayloads[routeId] = nextObj.savedPayload;
        if (selectedRouteId === routeId) {
          const sp = nextObj.savedPayload;
          if (sp.params && typeof sp.params === "object") paramsMap = { ...sp.params };
          if (Array.isArray(sp.headers)) headersList = sp.headers.map((h) => ({ ...h }));
          if (typeof sp.bodyText === "string") bodyText = sp.bodyText;
        }
      } else {
        delete savedPayloads[routeId];
      }
      writeJson(LS_PAYLOADS, savedPayloads);
    }
    if ("favorite" in nextObj) {
      const wantFav = Boolean(nextObj.favorite);
      const hasFav = favoriteIds.includes(routeId);
      if (wantFav && !hasFav) favoriteIds = [routeId, ...favoriteIds];
      if (!wantFav && hasFav) favoriteIds = favoriteIds.filter((id) => id !== routeId);
      writeJson(LS_FAVORITES, favoriteIds);
    }
    if ("tags" in nextObj && Array.isArray(nextObj.tags)) {
      const cleaned = [...new Set(nextObj.tags.map((t) => String(t || "").trim().replace(/^#/, "")).filter(Boolean))];
      const copy = { ...routeTags };
      if (cleaned.length > 0) copy[routeId] = cleaned;
      else delete copy[routeId];
      routeTags = copy;
      writeJson(LS_ROUTE_TAGS, copy);
    }
    scheduleBackendSave();
  }

  async function saveCatalogRoute(routeId, nextRouteObj) {
    const res = await invokeFn("dashboard/playground/catalog/route/save", {
      routeId,
      route: nextRouteObj,
    });
    if (res?.ok && res?.route && catalog && Array.isArray(catalog.routes)) {
      const nextRoutes = catalog.routes.map((r) => (r.id === routeId ? res.route : r));
      catalog = { ...catalog, routes: nextRoutes };
      catalogSource = "dynamic";
      if (res.path) catalogPath = res.path;
      if (res.route.id && res.route.id !== routeId) {
        selectedRouteId = res.route.id;
      }
      onCatalogUpdated?.(nextRoutes);
    }
    return res;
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
    get activeContextEntries() { return activeContextEntries; },
    get activeContext() { return activeContext; },
    get activeContextMeta() { return activeContextMeta; },
    get activeMultiCtx() { return activeMultiCtx; },
    get authProfilesByScope() { return authProfilesByScope; },
    get activeAuthProfile() { return activeAuthProfile; },
    get activeAuthProfiles() { return activeAuthProfiles; },
    get activeToken() { return activeToken; },
    get fullUrl() { return fullUrl; },
    get history() { return history; },
    get fieldHistory() { return fieldHistory; },
    get favoriteIds() { return favoriteIds; },
    get favoriteSet() { return favoriteSet; },
    get favoriteRoutes() { return favoriteRoutes; },
    get recentRoutes() { return recentRoutes; },
    get openTabRoutes() { return openTabRoutes; },
    get routeTags() { return routeTags; },
    get allRouteTags() { return allRouteTags; },
    get onlyFavorites() { return onlyFavorites; },
    get onlyRecent() { return onlyRecent; },
    get selectedTag() { return selectedTag; },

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
    updateContextEntry,
    promoteContextEntry,
    togglePinContextEntry,
    pruneAutoContext,
    deleteContextEntry,
    deleteContextKey,
    clearContextScope,
    switchAuthProfile,
    renameAuthProfile,
    togglePinAuthProfile,
    deleteAuthProfile,
    addManualAuthProfile,
    applyCandidateToContext,
    sendRequest,
    replayHistory,
    clearHistory,
    getFieldHistory,
    recordFieldValue,
    removeFieldHistoryValue,
    clearFieldHistory,
    getSavedStateForRoute,
    saveStateForRoute,
    saveCatalogRoute,
    toggleFavorite,
    isFavorite,
    addRouteTag,
    removeRouteTag,
    toggleOnlyFavorites,
    toggleOnlyRecent,
    setSelectedTag,
    closeTab,
  };
}
