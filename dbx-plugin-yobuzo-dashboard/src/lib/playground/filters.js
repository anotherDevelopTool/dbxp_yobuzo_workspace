export const DB_OP_FILTERS = [
  { id: "mutates", label: "更新", icon: "db_write" },
  { id: "readonly", label: "参照", icon: "db_read" },
];

export const INTEGRATION_FILTERS = [
  { id: "email", label: "メール", icon: "email" },
  { id: "push", label: "通知", icon: "push" },
  { id: "lambda", label: "Lambda", icon: "lambda" },
  { id: "sf", label: "Salesforce", icon: "sf" },
  { id: "s3", label: "S3", icon: "s3" },
  { id: "opensearch", label: "OpenSearch", icon: "opensearch" },
  { id: "eventbridge", label: "EventBridge", icon: "eventbridge" },
  { id: "sqs", label: "SQS", icon: "sqs" },
];

export function routeApps(route) {
  const usages = Array.isArray(route?.appUsages) ? route.appUsages : [];
  const apps = [...new Set(usages.map((u) => u?.app).filter(Boolean))];
  if (Array.isArray(route?.salesforceCalls) && route.salesforceCalls.length > 0 && !apps.includes("YOBUZO_SF")) {
    apps.push("YOBUZO_SF");
  }
  return apps.length > 0 ? apps : ["UNMAPPED"];
}

export function getRouteDbTables(route) {
  const set = new Set();
  for (const t of route?.tables || []) {
    if (t) set.add(String(t));
  }
  for (const t of route?.mutationTables || []) {
    if (t) set.add(String(t));
  }
  for (const lam of route?.lambdaSummaries || []) {
    for (const t of lam?.tables || []) {
      if (t) set.add(String(t));
    }
  }
  return [...set].sort();
}

export function getRouteSfObjects(route) {
  const set = new Set();
  for (const c of route?.salesforceCalls || []) {
    if (c?.object) set.add(String(c.object));
    if (c?.sobject) set.add(String(c.sobject));
    for (const q of c?.soqls || []) {
      if (q?.object) set.add(String(q.object));
    }
    for (const d of c?.dmlOps || []) {
      if (d?.object) set.add(String(d.object));
    }
    for (const m of c?.mutatedObjects || []) {
      if (m) set.add(String(m));
    }
  }
  return [...set].sort();
}

export function collectAllDataSources(routes) {
  const dbCounts = new Map();
  const sfCounts = new Map();
  for (const r of routes || []) {
    for (const t of getRouteDbTables(r)) {
      dbCounts.set(t, (dbCounts.get(t) || 0) + 1);
    }
    for (const o of getRouteSfObjects(r)) {
      sfCounts.set(o, (sfCounts.get(o) || 0) + 1);
    }
  }
  const dbTables = [...dbCounts.entries()]
    .sort((a, b) => a[0].localeCompare(b[0]))
    .map(([name, count]) => ({ name, count }));
  const sfObjects = [...sfCounts.entries()]
    .sort((a, b) => a[0].localeCompare(b[0]))
    .map(([name, count]) => ({ name, count }));
  return { dbTables, sfObjects };
}

function routeAwsText(route) {
  const parts = [];
  if (Array.isArray(route?.awsOps)) parts.push(JSON.stringify(route.awsOps));
  if (Array.isArray(route?.lambdaSummaries)) parts.push(JSON.stringify(route.lambdaSummaries));
  return parts.join(" ").toLowerCase();
}

export function matchesQuickFilters(route, quickSet) {
  if (!quickSet || quickSet.size === 0) return true;
  const aws = routeAwsText(route);
  for (const f of quickSet) {
    if (f === "mutates" && !route.mutatesData) return false;
    if (f === "readonly" && route.mutatesData) return false;
    if (f === "email" && !route.sendsEmail) return false;
    if (f === "push" && !route.sendsPush) return false;
    if (f === "lambda" && !(Array.isArray(route.lambdaSummaries) && route.lambdaSummaries.length > 0)) return false;
    if (f === "sqs" && !aws.includes("sqs")) return false;
    if (f === "s3" && !aws.includes("s3")) return false;
    if (f === "opensearch" && !aws.includes("opensearch") && !aws.includes("elastic")) return false;
    if (f === "eventbridge" && !aws.includes("eventbridge") && !aws.includes("events")) return false;
    if (
      f === "sf" &&
      !(Array.isArray(route.appUsages) && route.appUsages.some((u) => u?.app === "YOBUZO_SF")) &&
      !(Array.isArray(route.salesforceCalls) && route.salesforceCalls.length > 0)
    ) {
      return false;
    }
  }
  return true;
}

export function matchesDataSources(route, selectedDs) {
  if (!selectedDs || selectedDs.length === 0) return true;
  const tables = new Set(getRouteDbTables(route));
  const sfObjs = new Set(getRouteSfObjects(route));
  return selectedDs.some((ds) => {
    if (ds.startsWith("db:")) return tables.has(ds.slice(3));
    if (ds.startsWith("sf:")) return sfObjs.has(ds.slice(3));
    return tables.has(ds) || sfObjs.has(ds);
  });
}

export function matchesSearch(route, query) {
  const q = String(query || "").trim().toLowerCase();
  if (!q) return true;
  const hay = [
    route.method,
    route.path,
    route.summary,
    route.description,
    route.operationId,
    route.handler,
    ...(route.tags || []),
    ...getRouteDbTables(route),
    ...getRouteSfObjects(route),
    ...(route.salesforceCalls || []).flatMap((c) => [c?.endpoint || "", c?.apexClass || "", c?.apexMethod || ""]),
    ...(route.lambdaSummaries || []).map((l) => l?.name || ""),
  ]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
  return hay.includes(q);
}

/**
 * Group matched routes by primary App (matching original Playground sidebar style)
 */
export function buildAppGroups(
  catalog,
  { selectedApps = new Set(), search = "", quickFilters = new Set(), dataSources = [] } = {},
) {
  const routes = Array.isArray(catalog?.routes) ? catalog.routes : [];
  const groupsMap = new Map();
  let matchedCount = 0;

  for (const r of routes) {
    const apps = routeApps(r);
    if (selectedApps.size > 0 && !apps.some((a) => selectedApps.has(a))) continue;
    if (!matchesSearch(r, search)) continue;
    if (!matchesQuickFilters(r, quickFilters)) continue;
    if (!matchesDataSources(r, dataSources)) continue;
    matchedCount += 1;

    const targetApps =
      selectedApps.size > 0
        ? apps.filter((a) => selectedApps.has(a))
        : apps;
    for (const app of targetApps) {
      if (!groupsMap.has(app)) groupsMap.set(app, []);
      groupsMap.get(app).push(r);
    }
  }

  const ORDER = [
    "YOBUZO_ADMIN",
    "YOBUZO_APP",
    "YOBUZO_DESK",
    "YOBUZO_PLUS",
    "YOBUZO_USER",
    "YOBUZO_AWS",
    "YOBUZO_SF",
    "UNMAPPED",
  ];

  const groups = [...groupsMap.entries()]
    .sort((a, b) => {
      const ia = ORDER.indexOf(a[0]);
      const ib = ORDER.indexOf(b[0]);
      return (ia === -1 ? 99 : ia) - (ib === -1 ? 99 : ib);
    })
    .map(([app, items]) => ({
      app,
      count: items.length,
      items,
    }));

  return {
    groups,
    matchedCount,
    totalCount: routes.length,
  };
}
