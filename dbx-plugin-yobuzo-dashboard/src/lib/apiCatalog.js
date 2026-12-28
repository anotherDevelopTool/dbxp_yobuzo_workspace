import builtinCatalog from "./api-catalog.json";

function normalizeRouteEntry(r) {
  if (!r || !r.method || !r.path) return null;
  const method = String(r.method).toUpperCase().trim();
  const path = String(r.path).trim();
  if (!method || !path) return null;

  let handler = String(r.handler || "").trim();
  if (handler) {
    const m = handler.match(/([^/\\]+\.(?:kt|java|ts|js|dart|py)(?::\d+(?:-\d+)?)?)/);
    if (m) handler = m[1];
  }

  let apps = [];
  if (Array.isArray(r.apps)) {
    apps = r.apps.map((a) => String(a).trim()).filter(Boolean);
  } else if (Array.isArray(r.callers)) {
    apps = [...new Set(r.callers.map((c) => String(c?.app || "").trim()).filter(Boolean))].sort();
  }

  return {
    method,
    path,
    summary: String(r.summary || "").trim(),
    operationId: String(r.operationId || "").trim(),
    apps,
    handler,
  };
}

function normalizeQueryPath(rawPath) {
  if (!rawPath) return "";
  const noQuery = String(rawPath).split("?")[0].trim();
  if (noQuery.length > 1 && noQuery.endsWith("/")) {
    return noQuery.slice(0, -1);
  }
  return noQuery;
}

function compileTemplate(pattern) {
  const clean = normalizeQueryPath(pattern);
  const segments = clean.split("/");
  const staticCount = segments.filter((s) => s && !(s.startsWith("{") && s.endsWith("}"))).length;
  const regexStr = segments
    .map((seg) => {
      if (seg.startsWith("{") && seg.endsWith("}")) return "[^/]+";
      return seg.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    })
    .join("/");
  return {
    regex: new RegExp(`^${regexStr}$`),
    staticCount,
    length: clean.length,
  };
}

export function createApiCatalogMatcher(rawList) {
  const source = Array.isArray(rawList) && rawList.length > 0 ? rawList : builtinCatalog;
  const exactMap = new Map();
  const templateList = [];
  const cache = new Map();

  for (const item of source) {
    const entry = normalizeRouteEntry(item);
    if (!entry) continue;
    const cleanPath = normalizeQueryPath(entry.path);
    if (cleanPath.includes("{") && cleanPath.includes("}")) {
      const compiled = compileTemplate(cleanPath);
      templateList.push({ ...compiled, entry });
    } else {
      exactMap.set(`${entry.method} ${cleanPath}`, entry);
    }
  }

  // Prefer routes with more static segments, then longer path patterns
  templateList.sort((a, b) => b.staticCount - a.staticCount || b.length - a.length);

  return function lookupApiMeta(method, rawPath) {
    const m = String(method || "").toUpperCase().trim();
    const p = normalizeQueryPath(rawPath);
    if (!m || !p) return null;

    const key = `${m} ${p}`;
    if (cache.has(key)) return cache.get(key);

    let hit = exactMap.get(key) || null;
    if (!hit) {
      for (const tpl of templateList) {
        if (tpl.entry.method === m && tpl.regex.test(p)) {
          hit = tpl.entry;
          break;
        }
      }
    }
    cache.set(key, hit);
    return hit;
  };
}

export const defaultLookupApiMeta = createApiCatalogMatcher(builtinCatalog);

export function formatApiMetaTooltip(meta) {
  if (!meta) return "";
  const parts = [];
  if (meta.summary) parts.push(meta.summary);
  if (meta.operationId) parts.push(`operationId: ${meta.operationId}`);
  if (meta.handler) parts.push(`handler: ${meta.handler}`);
  if (meta.apps?.length) parts.push(`apps: ${meta.apps.join(", ")}`);
  return parts.join("\n");
}
