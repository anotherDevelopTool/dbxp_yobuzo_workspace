export const MAX_PROFILES_PER_SCOPE = 10;

const TOKEN_KEYS = ["token", "accesstoken", "access_token", "idtoken", "jwt"];
const ACCOUNT_KEYS = [
  "userloginid",
  "loginid",
  "driveremail",
  "driver_email",
  "useremail",
  "user_email",
  "adminemail",
  "admin_email",
  "email",
  "phonenumber",
  "phone_number",
  "phone",
  "tel",
  "username",
  "driverid",
  "driver_id",
  "userid",
  "user_id",
];
const NAME_KEYS = ["drivername", "driver_name", "username", "user_name", "name", "displayname", "nickname", "fullname"];
const ROLE_KEYS = ["role", "userrole", "userauthority", "usertype", "authority", "accounttype"];
const USER_ID_KEYS = ["driverid", "driver_id", "userid", "user_id", "recipientid", "memberid", "adminid", "id"];

export function normalizeToken(raw) {
  return String(raw || "").trim().replace(/^Bearer\s+/i, "").trim();
}

export function decodeJwtPayload(rawToken) {
  const tok = normalizeToken(rawToken);
  const parts = tok.split(".");
  if (parts.length !== 3) return null;
  try {
    let b64 = parts[1].replace(/-/g, "+").replace(/_/g, "/");
    while (b64.length % 4) b64 += "=";
    const bin = atob(b64);
    const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
    const json = new TextDecoder().decode(bytes);
    const obj = JSON.parse(json);
    return obj && typeof obj === "object" ? obj : null;
  } catch {
    return null;
  }
}

function findFirstStringByKeys(obj, keys, maxDepth = 4) {
  if (!obj || typeof obj !== "object" || maxDepth < 0) return "";
  if (Array.isArray(obj)) return "";
  for (const [k, v] of Object.entries(obj)) {
    const low = k.toLowerCase();
    if (keys.includes(low) && (typeof v === "string" || typeof v === "number")) {
      const s = String(v).trim();
      if (s) return s;
    }
  }
  for (const v of Object.values(obj)) {
    if (v && typeof v === "object" && !Array.isArray(v)) {
      const hit = findFirstStringByKeys(v, keys, maxDepth - 1);
      if (hit) return hit;
    }
  }
  return "";
}

function findTokenInObject(obj, maxDepth = 4) {
  if (!obj || typeof obj !== "object" || maxDepth < 0) return "";
  if (Array.isArray(obj)) return "";
  for (const [k, v] of Object.entries(obj)) {
    if (TOKEN_KEYS.includes(k.toLowerCase()) && typeof v === "string") {
      const tok = normalizeToken(v);
      if (tok.length >= 16) return tok;
    }
  }
  for (const v of Object.values(obj)) {
    if (v && typeof v === "object" && !Array.isArray(v)) {
      const hit = findTokenInObject(v, maxDepth - 1);
      if (hit) return hit;
    }
  }
  return "";
}

export function extractLoginIdentity({ route, bodyText, responseJson, envId }) {
  const token = findTokenInObject(responseJson);
  if (!token) return null;

  let reqBody = null;
  if (typeof bodyText === "string" && bodyText.trim()) {
    try {
      reqBody = JSON.parse(bodyText);
    } catch {
      reqBody = null;
    }
  }

  const claims = decodeJwtPayload(token) || {};
  const idTokenStr = reqBody?.idToken || reqBody?.id_token || "";
  const idTokenClaims = idTokenStr ? decodeJwtPayload(idTokenStr) || {} : {};
  const idTokenAccount =
    idTokenClaims.phone_number ||
    idTokenClaims.email ||
    idTokenClaims.preferred_username ||
    idTokenClaims.user_id ||
    idTokenClaims.sub ||
    "";
  const claimAccount =
    claims.driverEmail ||
    claims.userEmail ||
    claims.email ||
    claims.phone_number ||
    claims.preferred_username ||
    claims.driverId ||
    claims.userID ||
    claims.user_id ||
    claims.sub ||
    "";

  const accountKey =
    findFirstStringByKeys(reqBody, ACCOUNT_KEYS, 2) ||
    String(idTokenAccount || "").trim() ||
    findFirstStringByKeys(responseJson, ["driveremail", "useremail", "email", "userloginid", "loginid", "phonenumber", "phone", "driverid", "userid"], 3) ||
    String(claimAccount || "").trim() ||
    `token-${token.slice(-10)}`;

  const displayName =
    findFirstStringByKeys(responseJson, NAME_KEYS, 3) ||
    String(claims.driverName || claims.name || idTokenClaims.name || "").trim() ||
    String(claims.driverEmail || "").trim() ||
    "";

  const userId =
    findFirstStringByKeys(responseJson, USER_ID_KEYS, 3) ||
    String(claims.driverId || claims.userID || claims.user_id || claims.sub || idTokenClaims.user_id || idTokenClaims.sub || "").trim() ||
    "";

  const role =
    findFirstStringByKeys(responseJson, ROLE_KEYS, 3) ||
    String(claims.role || claims.userAuthority || "").trim() ||
    "";

  let expiresAt = "";
  if (Number.isFinite(claims.exp)) {
    expiresAt = new Date(Number(claims.exp) * 1000).toISOString();
  }

  const label = displayName && displayName !== accountKey
    ? `${displayName} (${accountKey})`
    : accountKey;

  const extra = {};
  if (userId) extra.userId = userId;
  if (role) extra.role = role;

  const method = String(route?.method || "POST").toUpperCase();
  const path = String(route?.path || "");
  return {
    id: `prof-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
    label,
    customLabel: false,
    pinned: false,
    accountKey,
    envId: envId || "custom",
    token,
    userId,
    role,
    loginApi: path ? `${method} ${path}` : "",
    loggedInAt: new Date().toISOString(),
    expiresAt,
    extra,
  };
}

export function upsertAuthProfile(allByScope, scope, incoming, max = MAX_PROFILES_PER_SCOPE) {
  const prevBucket = allByScope?.[scope] || { activeProfileId: "", profiles: [] };
  const list = Array.isArray(prevBucket.profiles) ? [...prevBucket.profiles] : [];
  const normAccount = String(incoming.accountKey || "").trim().toLowerCase();
  const normEnv = String(incoming.envId || "").trim().toLowerCase();

  const existingIdx = list.findIndex(
    (p) =>
      String(p.envId || "").trim().toLowerCase() === normEnv &&
      String(p.accountKey || "").trim().toLowerCase() === normAccount &&
      normAccount !== "",
  );

  let saved;
  if (existingIdx >= 0) {
    const old = list.splice(existingIdx, 1)[0];
    saved = {
      ...old,
      ...incoming,
      id: old.id,
      label: old.customLabel ? old.label : incoming.label,
      customLabel: Boolean(old.customLabel),
      pinned: Boolean(old.pinned),
      extra: { ...(old.extra || {}), ...(incoming.extra || {}) },
    };
  } else {
    saved = { ...incoming };
  }

  list.unshift(saved);

  // Evict oldest auto-saved, non-pinned, non-custom-labeled entries beyond max
  while (list.length > max) {
    let evictIdx = -1;
    for (let i = list.length - 1; i >= 1; i -= 1) {
      if (!list[i].pinned && !list[i].customLabel) {
        evictIdx = i;
        break;
      }
    }
    if (evictIdx === -1) {
      for (let i = list.length - 1; i >= 1; i -= 1) {
        if (!list[i].pinned) {
          evictIdx = i;
          break;
        }
      }
    }
    if (evictIdx === -1) evictIdx = list.length - 1;
    list.splice(evictIdx, 1);
  }

  return {
    ...(allByScope || {}),
    [scope]: {
      activeProfileId: saved.id,
      profiles: list,
    },
  };
}

export function getScopeProfiles(allByScope, scope, envId) {
  const bucket = allByScope?.[scope];
  const list = Array.isArray(bucket?.profiles) ? bucket.profiles : [];
  const activeId = bucket?.activeProfileId || "";
  const sorted = [...list].sort((a, b) => {
    const aEnv = a.envId === envId ? 0 : 1;
    const bEnv = b.envId === envId ? 0 : 1;
    if (aEnv !== bEnv) return aEnv - bEnv;
    return String(b.loggedInAt || "").localeCompare(String(a.loggedInAt || ""));
  });
  const activeProfile =
    list.find((p) => p.id === activeId) ||
    sorted[0] ||
    null;
  return { activeProfile, profiles: sorted, activeProfileId: activeProfile?.id || "" };
}

export function getExpiryStatus(expiresAt) {
  if (!expiresAt) return { expired: false, text: "期限未知" };
  const ts = Date.parse(expiresAt);
  if (!Number.isFinite(ts)) return { expired: false, text: "期限未知" };
  const diffMs = ts - Date.now();
  if (diffMs <= 0) return { expired: true, text: "已过期" };
  const mins = Math.floor(diffMs / 60000);
  if (mins < 60) return { expired: false, text: `剩 ${Math.max(1, mins)}m` };
  const hours = Math.floor(mins / 60);
  if (hours < 48) return { expired: false, text: `剩 ${hours}h` };
  const days = Math.floor(hours / 24);
  return { expired: false, text: `剩 ${days}d` };
}

export function formatShortLabel(profile, maxLen = 14) {
  const raw = String(profile?.label || profile?.accountKey || "User").trim();
  const short = raw.length > maxLen ? `${raw.slice(0, maxLen)}…` : raw;
  return short;
}
