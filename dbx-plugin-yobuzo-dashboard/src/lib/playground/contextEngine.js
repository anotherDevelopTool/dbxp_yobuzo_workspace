export function normKey(key) {
  return String(key || "")
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "");
}

const TOKEN_KEYS = new Set([
  "token",
  "accesstoken",
  "access_token",
  "idtoken",
  "id_token",
  "refreshtoken",
  "refresh_token",
  "jwt",
  "firebasetoken",
  "devicetoken",
]);

const INTERESTING_KEYS = new Set([
  "email",
  "mail",
  "userloginid",
  "username",
  "phone",
  "tel",
  "manageid",
  "facilityid",
  "facilityname",
  "orderid",
  "driverid",
  "recipientid",
  "companyid",
  "carid",
  "areaid",
  "userid",
  "code",
  "uid",
  "accountid",
  "contactid",
]);

const SKIP_EXTRACT_KEYS = new Set([
  "status",
  "message",
  "msg",
  "error",
  "success",
  "ok",
  "result",
  "timestamp",
  "version",
]);

/**
 * Lookup a value in ctxObj with exact dotted path, trailing-2-segment path,
 * exact normalized key, entity-aware "id" match, and token aliases.
 * Returns { value, source } or null.
 */
export function lookupContextEntry(fieldName, ctxObj, routePath = "", fieldPath = "", ctxMeta = {}) {
  if (!ctxObj || (!fieldName && !fieldPath)) return null;

  // 0. Exact dotted field path match (e.g. "wayTo.ridePoint.address" or "recipient.name")
  if (fieldPath) {
    const fpNorm = normKey(fieldPath);
    for (const [k, v] of Object.entries(ctxObj)) {
      if (k.includes(".") && normKey(k) === fpNorm && v !== undefined && v !== null && v !== "") {
        const src = ctxMeta?.[k] ? ` (${ctxMeta[k]})` : "";
        return { value: v, source: `コンテキスト:${k}${src}` };
      }
    }
    const segs = fieldPath.split(".");
    if (segs.length >= 2) {
      const tail2 = segs.slice(-2).join(".").toLowerCase();
      for (const [k, v] of Object.entries(ctxObj)) {
        if (k.includes(".") && k.toLowerCase().endsWith(tail2) && v !== undefined && v !== null && v !== "") {
          const src = ctxMeta?.[k] ? ` (${ctxMeta[k]})` : "";
          return { value: v, source: `コンテキスト:${k}${src}` };
        }
      }
    }
  }

  const target = normKey(fieldName);
  if (!target) return null;

  // 1. Exact normalized match on flat keys
  for (const [k, v] of Object.entries(ctxObj)) {
    if (!k.includes(".") && normKey(k) === target && v !== undefined && v !== null && v !== "") {
      const src = ctxMeta?.[k] ? ` (${ctxMeta[k]})` : "";
      return { value: v, source: `コンテキスト:${k}${src}` };
    }
  }

  // 2. Entity-aware "id" match (e.g. /orders/{id} -> orderId)
  if (target === "id" && routePath) {
    const segs = routePath.toLowerCase().split("/").filter(Boolean);
    for (let i = segs.length - 1; i >= 0; i--) {
      const s = segs[i].replace(/s$/, "");
      const guess = normKey(`${s}Id`);
      for (const [k, v] of Object.entries(ctxObj)) {
        if (normKey(k) === guess && v !== undefined && v !== null && v !== "") {
          const src = ctxMeta?.[k] ? ` (${ctxMeta[k]})` : "";
          return { value: v, source: `コンテキスト:${k}${src}` };
        }
      }
    }
  }

  // 3. Common token aliases
  if (target.includes("token")) {
    for (const cand of ["token", "accessToken", "idToken", "firebaseToken", "deviceToken"]) {
      const val = ctxObj[cand];
      if (val !== undefined && val !== null && val !== "") {
        const src = ctxMeta?.[cand] ? ` (${ctxMeta[cand]})` : "";
        return { value: val, source: `コンテキスト:${cand}${src}` };
      }
    }
  }

  return null;
}

export function lookupContextValue(key, ctxObj, routePath = "", fieldPath = "") {
  const hit = lookupContextEntry(key, ctxObj, routePath, fieldPath);
  return hit ? hit.value : undefined;
}

export function coerceLike(rawVal, schema, templateVal = undefined) {
  if (rawVal === undefined || rawVal === null) return rawVal;
  const typ = schema?.type || (typeof templateVal === "number" ? "number" : typeof templateVal === "boolean" ? "boolean" : undefined);
  if (typ === "integer" || typ === "number") {
    const n = Number(rawVal);
    return Number.isFinite(n) && rawVal !== "" ? n : rawVal;
  }
  if (typ === "boolean") {
    if (typeof rawVal === "boolean") return rawVal;
    return String(rawVal).toLowerCase() === "true";
  }
  if (typ === "string" && typeof rawVal !== "string") {
    return String(rawVal);
  }
  return rawVal;
}

export function buildExampleFromSchema(schema, depth = 0) {
  if (!schema || depth > 5) return null;
  if (schema.example !== undefined) return schema.example;
  if (schema.default !== undefined) return schema.default;
  if (Array.isArray(schema.enum) && schema.enum.length > 0) return schema.enum[0];

  const typ = schema.type || (schema.properties ? "object" : schema.items ? "array" : "string");
  if (typ === "object") {
    const out = {};
    const props = schema.properties || {};
    for (const [k, propSchema] of Object.entries(props)) {
      out[k] = buildExampleFromSchema(propSchema, depth + 1);
    }
    return out;
  }
  if (typ === "array") {
    const item = buildExampleFromSchema(schema.items, depth + 1);
    return item !== null ? [item] : [];
  }
  if (typ === "integer" || typ === "number") return 0;
  if (typ === "boolean") return false;
  return "";
}

/**
 * Recursively fills object fields from context and records filled field paths in `hintsMap`.
 */
export function fillObjectFromContext(
  obj,
  schema,
  ctxObj,
  { routePath = "", prefix = "", hintsMap = {}, ctxMeta = {} } = {},
) {
  if (!obj || typeof obj !== "object") return obj;
  if (Array.isArray(obj)) {
    return obj.map((it, idx) =>
      fillObjectFromContext(it, schema?.items, ctxObj, {
        routePath,
        prefix: `${prefix}[${idx}]`,
        hintsMap,
        ctxMeta,
      }),
    );
  }
  const out = {};
  const props = schema?.properties || {};
  for (const key of Object.keys(obj)) {
    const propSchema = props[key];
    const cur = obj[key];
    const curPath = prefix ? `${prefix}.${key}` : key;
    if (cur && typeof cur === "object" && !Array.isArray(cur)) {
      out[key] = fillObjectFromContext(cur, propSchema, ctxObj, {
        routePath,
        prefix: curPath,
        hintsMap,
        ctxMeta,
      });
    } else {
      const hit = lookupContextEntry(key, ctxObj, routePath, curPath, ctxMeta);
      if (hit) {
        out[key] = coerceLike(hit.value, propSchema, cur);
        hintsMap[curPath] = hit.source;
      } else {
        out[key] = cur;
      }
    }
  }
  return out;
}

function isExtractableKey(k) {
  const low = String(k || "").toLowerCase();
  return (
    TOKEN_KEYS.has(low) ||
    INTERESTING_KEYS.has(low) ||
    low.endsWith("id") ||
    low.endsWith("_id") ||
    low.endsWith("name") ||
    low.endsWith("time") ||
    low.endsWith("address")
  );
}

/**
 * 1:1 port of original nested response extractor:
 * - Stores nested dotted paths (e.g. "wayTo.orderID", "wayTo.ridePoint.address", "recipient.name")
 * - Aliases parent.name -> recipientName / facilityName / driverName
 * - Seeds from first element of object arrays and collects listCandidates
 * - Protects primary wayTo.* flat keys from being overwritten by wayBack.*
 */
export function extractFromResponse(parsedBody) {
  const extracted = {};
  const listCandidates = [];

  function visit(node, relPath = "", depth = 0) {
    if (depth > 5 || node === null || node === undefined) return;
    if (Array.isArray(node)) {
      if (node.length > 0 && typeof node[0] === "object" && node[0] !== null) {
        for (const item of node.slice(0, 15)) {
          if (item && typeof item === "object" && !Array.isArray(item)) {
            const fields = {};
            for (const [k, v] of Object.entries(item)) {
              if (v !== null && v !== undefined && typeof v !== "object" && v !== "") {
                if (isExtractableKey(k) || k === "title" || k === "status") {
                  fields[k] = v;
                }
              }
            }
            if (Object.keys(fields).length > 0) {
              listCandidates.push(fields);
            }
          }
        }
        // Seed context from first item in the list
        visit(node[0], "", depth + 1);
      }
      return;
    }

    if (typeof node !== "object") return;

    for (const [k, v] of Object.entries(node)) {
      const curRel = relPath ? `${relPath}.${k}` : k;
      const low = k.toLowerCase();

      if (v !== null && (typeof v === "string" || typeof v === "number" || typeof v === "boolean")) {
        if (SKIP_EXTRACT_KEYS.has(low) && depth === 0) continue;
        if (v === "") continue;
        if (!isExtractableKey(k)) continue;

        // Store nested dotted path (e.g. "wayTo.orderID", "recipient.name")
        if (curRel.includes(".")) {
          extracted[curRel] = v;
        }

        // Protect primary wayTo.* flat keys from being overwritten by wayBack.*
        const isWayBack = curRel.startsWith("wayBack.");
        if (!isWayBack || extracted[k] === undefined) {
          if (low === "name" && relPath) {
            const parentSeg = relPath.split(".").pop();
            const alias = `${parentSeg}Name`;
            extracted[alias] = v;
          } else if (
            !relPath.includes("wayBack") &&
            !relPath.includes("ridePoint") &&
            !relPath.includes("destinationPoint")
          ) {
            extracted[k] = v;
          }
        }
      } else if (v && typeof v === "object") {
        visit(v, curRel, depth + 1);
      }
    }
  }

  visit(parsedBody, "", 0);
  return { extracted, listCandidates };
}
