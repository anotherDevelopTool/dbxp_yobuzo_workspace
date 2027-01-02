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
  "errors",
  "success",
  "ok",
  "result",
  "timestamp",
  "version",
  "total",
  "totalcount",
  "page",
  "pages",
  "size",
  "pagesize",
  "limit",
  "offset",
  "hasnext",
  "hasprev",
]);

const MAX_EXTRACTED_KEYS = 60;
const MAX_VALUE_LEN = 200;

// Business alias groups for Tier 2 matching (0.92 score)
const ALIAS_GROUPS = [
  ["token", "accesstoken", "idtoken", "jwt", "authtoken", "bearertoken"],
  ["email", "mail", "mailaddress", "emailaddress"],
  ["phone", "tel", "phonenumber", "telno", "mobile", "mobileno"],
  ["userloginid", "loginid", "email", "mail"],
  ["userid", "uid", "accountid"],
  ["address", "addr", "fulladdress"],
];

// Semantic suffix guardrail: if both keys carry one of these canonical suffixes
// and they differ (e.g. driverId vs driverName, rideLat vs rideLng), reject fuzzy match.
const SUFFIX_CANON = [
  ["address", "address"],
  ["addr", "address"],
  ["email", "email"],
  ["mail", "email"],
  ["phone", "phone"],
  ["tel", "phone"],
  ["token", "token"],
  ["name", "name"],
  ["time", "time"],
  ["date", "date"],
  ["lat", "lat"],
  ["latitude", "lat"],
  ["lng", "lng"],
  ["lon", "lng"],
  ["longitude", "lng"],
  ["code", "code"],
  ["url", "url"],
  ["uri", "url"],
  ["flag", "flag"],
  ["status", "status"],
  ["count", "count"],
  ["price", "price"],
  ["fee", "price"],
  ["id", "id"],
];

function tokenizeKey(key) {
  const leaf = String(key || "").split(".").pop() || "";
  return leaf
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2")
    .replace(/[_\-.\[\]]+/g, " ")
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean);
}

function getSemanticSuffix(key) {
  const tokens = tokenizeKey(key);
  if (tokens.length === 0) return "";
  const last = tokens[tokens.length - 1];
  for (const [raw, canon] of SUFFIX_CANON) {
    if (last === raw) return canon;
  }
  return "";
}

function isAliasPair(aNorm, bNorm) {
  for (const group of ALIAS_GROUPS) {
    if (group.includes(aNorm) && group.includes(bNorm)) return true;
  }
  return false;
}

function jaroWinkler(s1, s2) {
  if (s1 === s2) return 1;
  const len1 = s1.length;
  const len2 = s2.length;
  if (len1 === 0 || len2 === 0) return 0;

  const matchDist = Math.max(0, Math.floor(Math.max(len1, len2) / 2) - 1);
  const m1 = new Array(len1).fill(false);
  const m2 = new Array(len2).fill(false);

  let matches = 0;
  for (let i = 0; i < len1; i++) {
    const start = Math.max(0, i - matchDist);
    const end = Math.min(i + matchDist + 1, len2);
    for (let j = start; j < end; j++) {
      if (m2[j] || s1[i] !== s2[j]) continue;
      m1[i] = true;
      m2[j] = true;
      matches++;
      break;
    }
  }
  if (matches === 0) return 0;

  let transpositions = 0;
  let k = 0;
  for (let i = 0; i < len1; i++) {
    if (!m1[i]) continue;
    while (!m2[k]) k++;
    if (s1[i] !== s2[k]) transpositions++;
    k++;
  }

  const jaro =
    (matches / len1 + matches / len2 + (matches - transpositions / 2) / matches) / 3;

  let prefix = 0;
  const maxPrefix = Math.min(4, len1, len2);
  for (let i = 0; i < maxPrefix; i++) {
    if (s1[i] === s2[i]) prefix++;
    else break;
  }
  return jaro + prefix * 0.1 * (1 - jaro);
}

function computeTokenSimilarity(aKey, bKey) {
  const ta = tokenizeKey(aKey);
  const tb = tokenizeKey(bKey);
  if (ta.length === 0 || tb.length === 0) return 0;
  const sa = new Set(ta);
  const sb = new Set(tb);
  let inter = 0;
  for (const t of sa) {
    if (sb.has(t)) inter++;
  }
  if (inter === 0) return 0;
  const union = sa.size + sb.size - inter;
  const jaccard = inter / union;
  const minSize = Math.min(sa.size, sb.size);
  const containment = inter / minSize;
  return Math.min(0.9, jaccard * 0.65 + containment * 0.25);
}

function isTypeCompatible(ctxVal, schema, templateVal) {
  const typ =
    schema?.type ||
    (typeof templateVal === "number"
      ? "number"
      : typeof templateVal === "boolean"
        ? "boolean"
        : undefined);
  if (!typ) return true;
  if (typ === "boolean") {
    return (
      typeof ctxVal === "boolean" ||
      String(ctxVal).toLowerCase() === "true" ||
      String(ctxVal).toLowerCase() === "false"
    );
  }
  if (typ === "integer" || typ === "number") {
    if (typeof ctxVal === "number") return Number.isFinite(ctxVal);
    return String(ctxVal).trim() !== "" && Number.isFinite(Number(ctxVal));
  }
  return true;
}

/**
 * 4-tier context lookup with safety guardrails:
 *   Tier 1 (1.00): exact dotted path, trailing-2-segment path, exact normalized match
 *   Tier 2 (0.92): business alias group & entity-aware path "id" match
 *   Tier 3 (0.78~0.90): camelCase/snake_case token Jaccard + containment
 *   Tier 4 (0.75~0.90): Jaro-Winkler character similarity
 * Returns { value, source, score, matchType, matchedKey } or null.
 */
export function lookupContextEntry(
  fieldName,
  ctxObj,
  routePath = "",
  fieldPath = "",
  ctxMeta = {},
  options = {},
) {
  if (!ctxObj || (!fieldName && !fieldPath)) return null;
  const threshold = Number.isFinite(options?.threshold) ? options.threshold : 0.78;
  const schema = options?.schema;
  const templateVal = options?.templateVal;

  const entries = Object.entries(ctxObj).filter(
    ([, v]) => v !== undefined && v !== null && v !== "",
  );
  if (entries.length === 0) return null;

  const makeHit = (k, v, score, matchType) => {
    const meta = ctxMeta?.[k] ? ` (${ctxMeta[k]})` : "";
    const pct = Math.round(score * 100);
    const label =
      matchType === "exact"
        ? `コンテキスト:${k}${meta}`
        : `コンテキスト:${k} (${pct}%)${meta}`;
    const multi = options?.multiCtx?.[k];
    const candidates =
      Array.isArray(multi) && multi.length > 0
        ? multi
        : [{ id: k, key: k, value: v, source: ctxMeta?.[k] || "" }];
    return { value: v, source: label, score, matchType, matchedKey: k, candidates };
  };

  // Tier 1a: Exact dotted field path match
  if (fieldPath) {
    const fpNorm = normKey(fieldPath);
    for (const [k, v] of entries) {
      if (k.includes(".") && normKey(k) === fpNorm) {
        return makeHit(k, v, 1, "exact");
      }
    }
    // Tier 1b: Trailing 2 segments (e.g. "ridePoint.address")
    const segs = fieldPath.split(".");
    if (segs.length >= 2) {
      const tail2 = segs.slice(-2).join(".").toLowerCase();
      for (const [k, v] of entries) {
        if (k.includes(".") && k.toLowerCase().endsWith(tail2)) {
          return makeHit(k, v, 1, "exact");
        }
      }
    }
  }

  const target = normKey(fieldName);
  if (!target) return null;

  // Tier 1c: Exact normalized flat key match
  for (const [k, v] of entries) {
    if (!k.includes(".") && normKey(k) === target) {
      return makeHit(k, v, 1, "exact");
    }
  }

  // Tier 2a: Entity-aware "id" match (e.g. /orders/{id} -> orderId)
  if (target === "id" && routePath) {
    const segs = routePath.toLowerCase().split("/").filter(Boolean);
    for (let i = segs.length - 1; i >= 0; i--) {
      const s = segs[i].replace(/s$/, "");
      const guess = normKey(`${s}Id`);
      for (const [k, v] of entries) {
        if (normKey(k) === guess && isTypeCompatible(v, schema, templateVal)) {
          return makeHit(k, v, 0.94, "alias");
        }
      }
    }
  }

  // Skip fuzzy matching if threshold is strict (>= 0.99)
  if (threshold >= 0.99) return null;

  const targetSuffix = getSemanticSuffix(fieldName);
  let best = null;

  for (const [k, v] of entries) {
    if (!isTypeCompatible(v, schema, templateVal)) continue;

    const kLeaf = k.includes(".") ? k.split(".").pop() : k;
    const kNorm = normKey(kLeaf);
    if (!kNorm) continue;

    // Tier 2b: Alias group match (0.92)
    if (isAliasPair(target, kNorm) && 0.92 >= threshold) {
      if (!best || 0.92 > best.score) {
        best = makeHit(k, v, 0.92, "alias");
      }
      continue;
    }

    // Safety guardrail: reject conflicting semantic suffixes (id vs name, lat vs lng, etc.)
    const kSuffix = getSemanticSuffix(kLeaf);
    if (targetSuffix && kSuffix && targetSuffix !== kSuffix) {
      continue;
    }

    // Avoid fuzzy matching very short generic names (e.g. "id" matching random "*id")
    if (target.length < 3 || kNorm.length < 3) continue;

    // Tier 3: Token similarity (Jaccard + containment)
    const tokScore = computeTokenSimilarity(fieldName, kLeaf);
    // Tier 4: Jaro-Winkler character similarity (capped at 0.90 so exact/alias win)
    const jwScore = Math.min(0.9, jaroWinkler(target, kNorm));
    const score = Math.max(tokScore, jwScore);

    if (score >= threshold && (!best || score > best.score)) {
      best = makeHit(k, v, score, "fuzzy");
    }
  }

  return best;
}

export function lookupContextValue(key, ctxObj, routePath = "", fieldPath = "") {
  const hit = lookupContextEntry(key, ctxObj, routePath, fieldPath);
  return hit ? hit.value : undefined;
}

export function coerceLike(rawVal, schema, templateVal = undefined) {
  if (rawVal === undefined || rawVal === null) return rawVal;
  const typ =
    schema?.type ||
    (typeof templateVal === "number"
      ? "number"
      : typeof templateVal === "boolean"
        ? "boolean"
        : undefined);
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
 * Recursively fills object fields from context and records structured hints in `hintsMap`.
 */
export function fillObjectFromContext(
  obj,
  schema,
  ctxObj,
  { routePath = "", prefix = "", hintsMap = {}, ctxMeta = {}, threshold = 0.78, multiCtx = null } = {},
) {
  if (!obj || typeof obj !== "object") return obj;
  if (Array.isArray(obj)) {
    return obj.map((it, idx) =>
      fillObjectFromContext(it, schema?.items, ctxObj, {
        routePath,
        prefix: `${prefix}[${idx}]`,
        hintsMap,
        ctxMeta,
        threshold,
        multiCtx,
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
        threshold,
        multiCtx,
      });
    } else {
      const hit = lookupContextEntry(key, ctxObj, routePath, curPath, ctxMeta, {
        threshold,
        schema: propSchema,
        templateVal: cur,
        multiCtx,
      });
      if (hit) {
        out[key] = coerceLike(hit.value, propSchema, cur);
        hintsMap[curPath] = {
          source: hit.source,
          score: hit.score,
          matchType: hit.matchType,
          matchedKey: hit.matchedKey,
          candidates: hit.candidates,
        };
      } else {
        out[key] = cur;
      }
    }
  }
  return out;
}

const MEDIA_KEY_RE =
  /(base64|image|img|photo|avatar|thumbnail|thumb|icon|pdf|attachment|filecontent|binary|signature)/i;
const DATA_URI_B64_RE = /^data:[a-z0-9.+-]+\/[a-z0-9.+-]+;base64,/i;
const JWT_RE = /^eyJ[A-Za-z0-9_-]+\.eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/;
const BASE64_BODY_RE = /^[A-Za-z0-9+/=_-]+$/;

function isBase64LikeValue(key, val) {
  if (typeof val !== "string") return false;
  const s = val.trim();
  if (s.length < 120) return false;
  if (DATA_URI_B64_RE.test(s)) return true;
  if (JWT_RE.test(s)) return false;
  if (MEDIA_KEY_RE.test(String(key || "")) && BASE64_BODY_RE.test(s)) return true;
  if (s.length >= 256 && BASE64_BODY_RE.test(s)) return true;
  return false;
}

function isNoiseValue(key, val) {
  if (val === null || val === undefined || val === "") return true;
  const low = String(key || "").toLowerCase();
  if (TOKEN_KEYS.has(low)) return false;
  if (isBase64LikeValue(key, val)) return true;
  if (typeof val === "string" && val.length > MAX_VALUE_LEN) return true;
  return false;
}

/**
 * Flatten ALL primitive leaf values from any pasted JSON object/array into dot-path keys.
 */
export function flattenAllJsonLeaves(parsedBody) {
  const out = {};
  function visit(node, relPath = "", depth = 0) {
    if (depth > 6 || node === null || node === undefined) return;
    if (Array.isArray(node)) {
      if (node.length > 0 && typeof node[0] === "object" && node[0] !== null) {
        visit(node[0], relPath, depth + 1);
      }
      return;
    }
    if (typeof node !== "object") {
      if (relPath && node !== "") {
        out[relPath] = node;
      }
      return;
    }
    for (const [k, v] of Object.entries(node)) {
      const curRel = relPath ? `${relPath}.${k}` : k;
      if (v === null || v === undefined || v === "") continue;
      if (typeof v === "object") {
        visit(v, curRel, depth + 1);
      } else {
        out[curRel] = v;
      }
    }
  }
  visit(parsedBody, "", 0);
  return out;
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
    if (Object.keys(extracted).length >= MAX_EXTRACTED_KEYS) return;
    if (Array.isArray(node)) {
      if (node.length > 0 && typeof node[0] === "object" && node[0] !== null) {
        for (const item of node.slice(0, 15)) {
          if (item && typeof item === "object" && !Array.isArray(item)) {
            const fields = {};
            for (const [k, v] of Object.entries(item)) {
              if (v !== null && v !== undefined && typeof v !== "object" && v !== "") {
                if (!SKIP_EXTRACT_KEYS.has(k.toLowerCase()) || k === "status") {
                  if (!isNoiseValue(k, v) && Object.keys(fields).length < 12) {
                    fields[k] = v;
                  }
                }
              }
            }
            if (Object.keys(fields).length > 0) {
              listCandidates.push(fields);
            }
          }
        }
        visit(node[0], "", depth + 1);
      }
      return;
    }

    if (typeof node !== "object") return;

    for (const [k, v] of Object.entries(node)) {
      if (Object.keys(extracted).length >= MAX_EXTRACTED_KEYS) break;
      const curRel = relPath ? `${relPath}.${k}` : k;
      const low = k.toLowerCase();

      if (v !== null && (typeof v === "string" || typeof v === "number" || typeof v === "boolean")) {
        if (SKIP_EXTRACT_KEYS.has(low) && depth <= 1) continue;
        if (isNoiseValue(k, v)) continue;

        if (curRel.includes(".")) {
          extracted[curRel] = v;
        }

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
