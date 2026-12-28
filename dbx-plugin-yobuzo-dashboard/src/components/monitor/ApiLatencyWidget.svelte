<script>
  import { onMount } from "svelte";
  import { t } from "../../lib/i18n.svelte.js";
  import { defaultLookupApiMeta, formatApiMetaTooltip } from "../../lib/apiCatalog.js";
  import { extractPodIpFromMessage, podTagStyle } from "../../lib/podBadge.js";
  import AwsServiceIcon from "./AwsServiceIcon.svelte";
  import TimeRangePicker from "./TimeRangePicker.svelte";

  let {
    widget,
    data = null,
    loading = false,
    logGroups = [],
    tzOffset = 8,
    lookupApiMeta = defaultLookupApiMeta,
    onFetchPublicIp,
    onQueryLogs,
    onCopyText,
    onRunQuery,
    onUpdateConfig,
    onToggleWidth,
    onRemove,
  } = $props();

  const API_PALETTE = [
    "#3b82f6",
    "#10b981",
    "#f59e0b",
    "#ef4444",
    "#8b5cf6",
    "#ec4899",
    "#06b6d4",
    "#84cc16",
    "#f97316",
    "#14b8a6",
  ];

  let draftLogGroup = $state("");
  let draftTimeMode = $state("relative");
  let draftMinutes = $state(10);
  let draftStartTime = $state("");
  let draftEndTime = $state("");
  let draftPathFilter = $state("");
  let draftExcludeHealth = $state(false);
  let draftOnlyMyIp = $state(false);
  let myPublicIp = $state("");
  let ipLoading = $state(false);
  let ipError = $state("");
  let excludedApis = $state({});
  let showApiFilter = $state(false);
  let apiFilterSearch = $state("");
  let selectedCallerApp = $state("");
  let selectedPodIp = $state("");
  let hoverBucketIdx = $state(-1);
  let hoverPoint = $state(null);
  let selectedPointKey = $state("");

  // Surrounding logs popup state
  let aroundOpen = $state(false);
  let aroundLoading = $state(false);
  let aroundError = $state("");
  let aroundEvents = $state([]);
  let aroundPoint = $state(null);
  let aroundPadSec = $state(1);
  let aroundStrictPath = $state(false);
  let aroundOnlyCurrentReq = $state(true);
  let aroundQueryMeta = $state({ startIso: "", endIso: "", pattern: "", logGroup: "" });

  function isApiEnvelopeLine(msg) {
    return / called from /.test(String(msg || ""));
  }

  function matchesPointEnvelope(msg, pt) {
    const s = String(msg || "");
    if (!s.includes(" called from ")) return false;
    if (pt.path && !s.includes(pt.path)) return false;
    if (pt.method && !s.includes(` ${pt.method} `)) return false;
    return true;
  }

  let displayedAroundEvents = $derived.by(() => {
    if (!aroundOnlyCurrentReq || !aroundPoint || aroundEvents.length === 0) {
      return aroundEvents;
    }
    const pt = aroundPoint;
    const isStartEnv = (msg) => matchesPointEnvelope(msg, pt) && /\bstart called from\b/.test(msg);
    const isEndEnv = (msg) => matchesPointEnvelope(msg, pt) && /\bend called from\b/.test(msg);

    // Find the start line closest to pt.ts
    let startIdx = -1;
    let bestDiff = Infinity;
    for (let i = 0; i < aroundEvents.length; i++) {
      const ev = aroundEvents[i];
      if (!isStartEnv(ev.message)) continue;
      const t = ev.timestampMs || Date.parse(ev.timestamp) || 0;
      const diff = Math.abs(t - pt.ts);
      if (diff < bestDiff) {
        bestDiff = diff;
        startIdx = i;
      }
    }

    // Find the matching end line after startIdx
    let endIdx = -1;
    if (startIdx >= 0) {
      for (let i = startIdx + 1; i < aroundEvents.length; i++) {
        if (isEndEnv(aroundEvents[i].message)) {
          endIdx = i;
          break;
        }
      }
    }

    if (startIdx >= 0) {
      const hi = endIdx >= 0 ? endIdx : aroundEvents.length - 1;
      const sliced = [];
      for (let i = startIdx; i <= hi; i++) {
        const ev = aroundEvents[i];
        // Drop other APIs' start/end envelope lines even if interleaved in time
        if (isApiEnvelopeLine(ev.message) && !matchesPointEnvelope(ev.message, pt)) {
          continue;
        }
        sliced.push(ev);
      }
      if (sliced.length > 0) return sliced;
    }

    // Fallback: hide other APIs' envelope lines and keep tightly around [ts - 300ms, ts + durMs + 500ms]
    const winLo = pt.ts - 300;
    const winHi = pt.ts + (Number(pt.durMs) || 0) + 500;
    return aroundEvents.filter((ev) => {
      if (isApiEnvelopeLine(ev.message) && !matchesPointEnvelope(ev.message, pt)) {
        return false;
      }
      if (matchesPointEnvelope(ev.message, pt)) return true;
      const t = ev.timestampMs || Date.parse(ev.timestamp) || 0;
      return t >= winLo && t <= winHi;
    });
  });

  function buildAroundFilterPattern(pt, strictPath) {
    const terms = [];
    if (pt.podIp) terms.push(`"${pt.podIp}"`);
    if (pt.ip && pt.ip !== "-") terms.push(`"${pt.ip}"`);
    if (strictPath && pt.path) terms.push(`"${pt.path}"`);
    return terms.join(" ");
  }

  async function fetchAroundLogs(pt, padSec = aroundPadSec, strictPath = aroundStrictPath) {
    if (!pt || !onQueryLogs) return;
    const lg = data?.logGroup || widget.config?.logGroup || draftLogGroup.trim();
    if (!lg) return;
    const padMs = Math.max(1, Number(padSec) || 2) * 1000;
    const startMs = Math.max(0, pt.ts - padMs);
    const endMs = pt.ts + (Number(pt.durMs) || 0) + padMs;
    const startIso = new Date(startMs).toISOString();
    const endIso = new Date(endMs).toISOString();
    const pattern = buildAroundFilterPattern(pt, strictPath);

    aroundPoint = pt;
    aroundOpen = true;
    aroundLoading = true;
    aroundError = "";
    aroundQueryMeta = { startIso, endIso, pattern, logGroup: lg };
    try {
      const res = await onQueryLogs({
        logGroup: lg,
        mode: "filter",
        pattern,
        startTime: startIso,
        endTime: endIso,
        limit: 100,
      });
      if (res?.error) {
        aroundError = res.error;
        aroundEvents = [];
      } else {
        const list = Array.isArray(res?.events) ? [...res.events] : [];
        // Show chronologically (oldest -> newest) so request precedes response
        list.sort((a, b) => (a.timestampMs || Date.parse(a.timestamp) || 0) - (b.timestampMs || Date.parse(b.timestamp) || 0));
        aroundEvents = list;
      }
    } catch (err) {
      aroundError = err?.message || String(err);
      aroundEvents = [];
    } finally {
      aroundLoading = false;
    }
  }

  function closeAroundModal() {
    aroundOpen = false;
  }

  function copyAroundLogs() {
    const text = displayedAroundEvents
      .map((ev) => `[${fmtTimeAxis(ev.timestampMs || Date.parse(ev.timestamp) || 0)}] ${ev.message}`)
      .join("\n");
    if (!text) return;
    if (onCopyText) {
      onCopyText(text, `Copied ${displayedAroundEvents.length} log lines`);
    } else if (navigator.clipboard?.writeText) {
      navigator.clipboard.writeText(text);
    }
  }

  function isHighlightedAroundLine(msg) {
    const s = String(msg || "");
    return /ERROR|Exception|WARN|called from|request|response/i.test(s);
  }

  function pointKeyOf(d) {
    return `${d.ts}|${d.apiIdx}|${d.durMs}|${d.ip}|${d.podIp}`;
  }

  function toggleSelectPoint(d, e) {
    e?.stopPropagation?.();
    const k = pointKeyOf(d);
    selectedPointKey = selectedPointKey === k ? "" : k;
  }

  const APP_TAG_COLORS = {
    YOBUZO_PLUS: { fg: "#2563eb", bg: "rgba(37, 99, 235, 0.16)", border: "rgba(37, 99, 235, 0.5)" },
    YOBUZO_APP: { fg: "#059669", bg: "rgba(16, 185, 129, 0.16)", border: "rgba(16, 185, 129, 0.5)" },
    YOBUZO_DESK: { fg: "#7c3aed", bg: "rgba(139, 92, 246, 0.16)", border: "rgba(139, 92, 246, 0.5)" },
    YOBUZO_ADMIN: { fg: "#d97706", bg: "rgba(245, 158, 11, 0.18)", border: "rgba(245, 158, 11, 0.55)" },
  };

  function appTagStyle(appName) {
    const c = APP_TAG_COLORS[appName] || {
      fg: "#0284c7",
      bg: "rgba(2, 132, 199, 0.15)",
      border: "rgba(2, 132, 199, 0.45)",
    };
    return `--tag-fg:${c.fg};--tag-bg:${c.bg};--tag-border:${c.border};`;
  }

  function toggleCallerFilter(appName) {
    selectedCallerApp = selectedCallerApp === appName ? "" : appName;
  }

  function togglePodFilter(podIp) {
    selectedPodIp = selectedPodIp === podIp ? "" : podIp;
  }

  let availablePodIps = $derived.by(() => {
    const podCatalog = data?.podCatalog || [];
    const rawPts = data?.callPoints || [];
    if (!podCatalog.length || !rawPts.length) return [];
    const counts = new Map();
    for (const p of rawPts) {
      const podIdx = p[4];
      if (podIdx == null || podIdx < 0 || !podCatalog[podIdx]) continue;
      const podIp = podCatalog[podIdx];
      counts.set(podIp, (counts.get(podIp) || 0) + 1);
    }
    return [...counts.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  });
  let initialized = $state(false);

  $effect(() => {
    if (!initialized) {
      initialized = true;
      draftLogGroup = widget.config?.logGroup || "";
      draftTimeMode = widget.config?.timeMode || (widget.config?.startTime ? "absolute" : "relative");
      draftMinutes = widget.config?.minutes || 10;
      draftStartTime = widget.config?.startTime || "";
      draftEndTime = widget.config?.endTime || "";
      draftPathFilter = widget.config?.pathFilter || "";
      draftExcludeHealth = Boolean(widget.config?.excludeHealthCheck);
      draftOnlyMyIp = Boolean(widget.config?.onlyMyIp);
    }
  });

  async function detectPublicIp() {
    ipLoading = true;
    ipError = "";
    try {
      if (onFetchPublicIp) {
        const res = await onFetchPublicIp();
        if (res?.ok && res?.ip) {
          myPublicIp = String(res.ip).trim();
          return;
        }
        ipError = res?.error || t("apiOnlyMyIpFailed");
      }
      const endpoints = [
        { url: "https://api.ipify.org?format=json", json: true },
        { url: "https://api.ipify.org", json: false },
        { url: "https://checkip.amazonaws.com", json: false },
        { url: "https://ifconfig.me/ip", json: false },
      ];
      for (const ep of endpoints) {
        try {
          const resp = await fetch(ep.url, { cache: "no-store" });
          if (!resp.ok) continue;
          const ip = ep.json
            ? String((await resp.json())?.ip || "").trim()
            : String(await resp.text()).trim();
          if (ip) {
            myPublicIp = ip;
            ipError = "";
            return;
          }
        } catch {
          // try next endpoint
        }
      }
      if (!myPublicIp) {
        ipError = ipError || t("apiOnlyMyIpFailed");
      }
    } finally {
      ipLoading = false;
    }
  }

  onMount(() => {
    detectPublicIp();
  });

  function applyPathFilter(path) {
    draftPathFilter = path || "";
  }

  function handleOnlyMyIpChange() {
    onUpdateConfig?.({
      ...widget,
      config: {
        ...widget.config,
        onlyMyIp: draftOnlyMyIp,
      },
    });
  }

  let displayTitle = $derived(
    widget.config?.logGroup
      ? `${t("apiLatencyTitle")} · ${widget.config.logGroup}`
      : t("apiLatencyTitle")
  );

  let isCustomLogGroup = $derived(
    Boolean(draftLogGroup) && !logGroups.some((g) => g.name === draftLogGroup)
  );

  let payloadSizeKb = $derived(
    data ? (new TextEncoder().encode(JSON.stringify(data)).length / 1024).toFixed(1) : null
  );

  function apiKeyOf(row) {
    return `${row.method} ${row.path}`;
  }

  function apiColor(idx) {
    return API_PALETTE[idx % API_PALETTE.length];
  }

  function toggleApi(row) {
    const k = apiKeyOf(row);
    excludedApis = { ...excludedApis, [k]: !excludedApis[k] };
  }

  function selectAllApis() {
    excludedApis = {};
  }

  function clearAllApis() {
    const next = {};
    for (const row of data?.byApi || []) {
      next[apiKeyOf(row)] = true;
    }
    excludedApis = next;
  }

  function invertApis() {
    const next = {};
    for (const row of data?.byApi || []) {
      const k = apiKeyOf(row);
      if (!excludedApis[k]) next[k] = true;
    }
    excludedApis = next;
  }

  function fmtTimeAxis(ms) {
    const d = new Date(ms + tzOffset * 3600_000);
    const hh = String(d.getUTCHours()).padStart(2, "0");
    const mm = String(d.getUTCMinutes()).padStart(2, "0");
    const ss = String(d.getUTCSeconds()).padStart(2, "0");
    return `${hh}:${mm}:${ss}`;
  }

  let displayByApi = $derived.by(() => {
    const byApi = data?.byApi || [];
    const podCatalog = data?.podCatalog || [];
    const activePodIdx = selectedPodIp ? podCatalog.indexOf(selectedPodIp) : -1;
    const filterByMyIp = draftOnlyMyIp && Boolean(myPublicIp);
    const filterByPod = Boolean(selectedPodIp);
    if (!filterByMyIp && !filterByPod) {
      return byApi.map((row, idx) => ({ ...row, _origIdx: idx }));
    }
    const rawPts = data?.callPoints || [];
    const ipCatalog = data?.ipCatalog || [];
    const myIpIdx = filterByMyIp ? ipCatalog.indexOf(myPublicIp) : -1;
    if ((filterByMyIp && myIpIdx < 0) || (filterByPod && activePodIdx < 0)) return [];
    const buckets = new Map();
    for (const p of rawPts) {
      if (filterByMyIp && p[3] !== myIpIdx) continue;
      if (filterByPod && p[4] !== activePodIdx) continue;
      const list = buckets.get(p[2]) || [];
      list.push(p[1]);
      buckets.set(p[2], list);
    }
    const out = [];
    byApi.forEach((row, idx) => {
      const durs = buckets.get(idx);
      if (!durs || !durs.length) return;
      durs.sort((a, b) => a - b);
      const count = durs.length;
      const avgMs = Math.round((durs.reduce((s, v) => s + v, 0) / count) * 10) / 10;
      const p95Ms = durs[Math.min(count - 1, Math.max(0, Math.ceil(count * 0.95) - 1))];
      out.push({
        ...row,
        _origIdx: idx,
        count,
        avgMs,
        p95Ms,
        minMs: durs[0],
        maxMs: durs[count - 1],
      });
    });
    return out;
  });

  let availableCallerApps = $derived.by(() => {
    const counts = new Map();
    for (const row of displayByApi) {
      const meta = lookupApiMeta?.(row.method, row.path);
      const apps = meta?.apps?.length ? meta.apps : [];
      for (const a of apps) {
        counts.set(a, (counts.get(a) || 0) + 1);
      }
    }
    return [...counts.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  });

  let filteredDisplayByApi = $derived.by(() => {
    const q = apiFilterSearch.trim().toLowerCase();
    return displayByApi.filter((row) => {
      const meta = lookupApiMeta?.(row.method, row.path);
      if (selectedCallerApp && !(meta?.apps || []).includes(selectedCallerApp)) {
        return false;
      }
      if (!q) return true;
      return (
        row.path.toLowerCase().includes(q) ||
        row.method.toLowerCase().includes(q) ||
        (meta?.summary || "").toLowerCase().includes(q) ||
        (meta?.operationId || "").toLowerCase().includes(q)
      );
    });
  });

  let visibleApiCount = $derived(
    displayByApi.filter((r) => !excludedApis[apiKeyOf(r)]).length
  );

  let chartModel = $derived.by(() => {
    const byApi = data?.byApi || [];
    const rawPts = data?.callPoints || [];
    if (!byApi.length || !rawPts.length) {
      return null;
    }

    const ipCatalog = data?.ipCatalog || [];
    const podCatalog = data?.podCatalog || [];
    const myIpIdx = draftOnlyMyIp && myPublicIp ? ipCatalog.indexOf(myPublicIp) : -1;
    const activePodIdx = selectedPodIp ? podCatalog.indexOf(selectedPodIp) : -1;
    if ((draftOnlyMyIp && myPublicIp && myIpIdx < 0) || (selectedPodIp && activePodIdx < 0)) {
      return {
        empty: true,
        totalCalls: 0,
        avgMs: 0,
        p95Ms: 0,
        minMs: 0,
        maxMs: 0,
        uniqueIps: 0,
        peakUsers: 0,
        buckets: [],
        dots: [],
      };
    }

    const allowedIdx = new Set();
    byApi.forEach((row, idx) => {
      if (!excludedApis[apiKeyOf(row)]) allowedIdx.add(idx);
    });

    const pts = rawPts.filter(
      (p) =>
        allowedIdx.has(p[2]) &&
        (myIpIdx < 0 || p[3] === myIpIdx) &&
        (activePodIdx < 0 || p[4] === activePodIdx)
    );
    if (!pts.length) {
      return {
        empty: true,
        totalCalls: 0,
        avgMs: 0,
        p95Ms: 0,
        minMs: 0,
        maxMs: 0,
        uniqueIps: 0,
        peakUsers: 0,
        buckets: [],
        dots: [],
      };
    }

    let minTs = pts[0][0];
    let maxTs = pts[0][0];
    let maxDur = 1;
    let minDur = pts[0][1];
    let sumDur = 0;
    const durs = [];
    const allIpSet = new Set();

    for (const p of pts) {
      if (p[0] < minTs) minTs = p[0];
      if (p[0] > maxTs) maxTs = p[0];
      if (p[1] > maxDur) maxDur = p[1];
      if (p[1] < minDur) minDur = p[1];
      sumDur += p[1];
      durs.push(p[1]);
      allIpSet.add(p[3]);
    }
    durs.sort((a, b) => a - b);
    const p95Idx = Math.min(durs.length - 1, Math.max(0, Math.ceil(durs.length * 0.95) - 1));
    const avgMs = Math.round((sumDur / pts.length) * 10) / 10;
    const p95Ms = durs[p95Idx];

    const spanMs = Math.max(1000, maxTs - minTs);
    const bucketCount = Math.min(48, Math.max(12, Math.round(spanMs / 15_000)));
    const bucketMs = spanMs / bucketCount;
    const bucketSec = Math.max(1, bucketMs / 1000);

    const buckets = Array.from({ length: bucketCount }, (_, i) => ({
      idx: i,
      startMs: minTs + i * bucketMs,
      endMs: minTs + (i + 1) * bucketMs,
      durs: [],
      ipSet: new Set(),
    }));

    for (const p of pts) {
      const startB = Math.min(bucketCount - 1, Math.max(0, Math.floor((p[0] - minTs) / bucketMs)));
      const endB = Math.min(
        bucketCount - 1,
        Math.max(startB, Math.floor((p[0] + p[1] - minTs) / bucketMs))
      );
      buckets[startB].durs.push(p[1]);
      for (let b = startB; b <= endB; b++) {
        buckets[b].ipSet.add(p[3]);
      }
    }

    let peakUsers = 0;
    let maxRps = 0.1;
    const processedBuckets = buckets.map((b) => {
      const cnt = b.durs.length;
      const users = b.ipSet.size;
      if (users > peakUsers) peakUsers = users;
      const rps = Math.round((cnt / bucketSec) * 100) / 100;
      if (rps > maxRps) maxRps = rps;
      let bAvg = 0;
      let bP95 = 0;
      if (cnt > 0) {
        b.durs.sort((a, c) => a - c);
        bAvg = Math.round((b.durs.reduce((s, v) => s + v, 0) / cnt) * 10) / 10;
        bP95 = b.durs[Math.min(cnt - 1, Math.max(0, Math.ceil(cnt * 0.95) - 1))];
      }
      return {
        idx: b.idx,
        midMs: (b.startMs + b.endMs) / 2,
        count: cnt,
        users,
        rps,
        avg: bAvg,
        p95: bP95,
      };
    });

    const W = 760;
    const padL = 46;
    const padR = 44;
    const padT = 12;
    const h1 = 190;
    const h2 = 125;
    const padB = 22;
    const plotW = W - padL - padR;
    const plotH1 = h1 - padT - padB;
    const plotH2 = h2 - padT - padB;
    const xOf = (ts) => padL + ((ts - minTs) / spanMs) * plotW;
    const yLat = (ms) => padT + plotH1 - (Math.min(ms, maxDur) / (maxDur || 1)) * plotH1;
    const yUsers = (u) => padT + plotH2 - (u / Math.max(1, peakUsers)) * plotH2;
    const yRps = (r) => padT + plotH2 - (r / Math.max(0.1, maxRps)) * plotH2;

    const activeBuckets = processedBuckets.filter((b) => b.count > 0);
    const avgLine = activeBuckets.map((b) => `${xOf(b.midMs).toFixed(1)},${yLat(b.avg).toFixed(1)}`).join(" ");
    const p95Line = activeBuckets.map((b) => `${xOf(b.midMs).toFixed(1)},${yLat(b.p95).toFixed(1)}`).join(" ");
    const usersLine = processedBuckets.map((b) => `${xOf(b.midMs).toFixed(1)},${yUsers(b.users).toFixed(1)}`).join(" ");
    const rpsLine = processedBuckets.map((b) => `${xOf(b.midMs).toFixed(1)},${yRps(b.rps).toFixed(1)}`).join(" ");

    const firstX = xOf(processedBuckets[0].midMs).toFixed(1);
    const lastX = xOf(processedBuckets[processedBuckets.length - 1].midMs).toFixed(1);
    const baseY2 = (padT + plotH2).toFixed(1);
    const usersArea = `${firstX},${baseY2} ${usersLine} ${lastX},${baseY2}`;

    const dots = pts.map((p) => {
      const row = byApi[p[2]];
      const meta = row ? lookupApiMeta?.(row.method, row.path) : null;
      return {
        x: xOf(p[0]),
        y: yLat(p[1]),
        ts: p[0],
        durMs: p[1],
        apiIdx: p[2],
        color: apiColor(p[2]),
        apiLabel: row ? `${row.method} ${row.path}` : "",
        path: row?.path || "",
        method: row?.method || "",
        summary: meta?.summary || "",
        ip: ipCatalog[p[3]] || "-",
        podIp: p[4] != null && p[4] >= 0 ? podCatalog[p[4]] || "" : "",
      };
    });

    return {
      empty: false,
      W,
      h1,
      h2,
      padL,
      padR,
      padT,
      padB,
      plotW,
      plotH1,
      plotH2,
      minTs,
      maxTs,
      spanMs,
      maxDur,
      peakUsers,
      maxRps,
      totalCalls: pts.length,
      avgMs,
      p95Ms,
      minMs: minDur,
      maxMs: maxDur,
      uniqueIps: allIpSet.size,
      buckets: processedBuckets,
      avgLine,
      p95Line,
      usersLine,
      usersArea,
      rpsLine,
      dots,
      xOf,
    };
  });

  function onChartMove(e, svgEl, model) {
    if (!model || model.empty || !svgEl) return;
    const rect = svgEl.getBoundingClientRect();
    const relX = ((e.clientX - rect.left) / Math.max(1, rect.width)) * model.W;
    const ratio = Math.max(0, Math.min(1, (relX - model.padL) / Math.max(1, model.plotW)));
    hoverBucketIdx = Math.min(
      model.buckets.length - 1,
      Math.max(0, Math.floor(ratio * model.buckets.length))
    );
  }

  function execute() {
    const lg = draftLogGroup.trim();
    if (!lg) return;
    const isAbs = draftTimeMode === "absolute" && draftStartTime && draftEndTime;
    const rangeLabel = isAbs
      ? `${new Date(draftStartTime).toLocaleString()} → ${new Date(draftEndTime).toLocaleString()}`
      : t("lastPreset", { label: `${draftMinutes}m` });
    const next = {
      ...widget,
      title: `${t("apiLatencyTitle")} · ${lg}`,
      subtitle: `${rangeLabel}${draftExcludeHealth ? ` · ${t("apiExcludeTag")}` : ""}`,
      config: {
        logGroup: lg,
        timeMode: draftTimeMode,
        minutes: Number(draftMinutes) || 10,
        startTime: isAbs ? draftStartTime : "",
        endTime: isAbs ? draftEndTime : "",
        pathFilter: draftPathFilter,
        excludeHealthCheck: draftExcludeHealth,
        onlyMyIp: draftOnlyMyIp,
      },
    };
    onUpdateConfig?.(next);
    onRunQuery?.(next);
  }
</script>

<div class="mon-widget">
  <div class="mon-widget-head">
    <div class="mon-widget-title-wrap">
      <span class="mon-drag-handle">⋮⋮</span>
      <AwsServiceIcon type="api_latency" size={18} />
      <div class="min-w-0">
        <div class="mon-widget-title">{displayTitle}</div>
        {#if widget.subtitle}
          <div class="mon-widget-sub">{widget.subtitle}</div>
        {/if}
      </div>
    </div>
    <div class="mon-widget-actions">
      <button type="button" class="btn btn-ghost btn-xs" onclick={onToggleWidth}>
        {(widget.colSpan || 30) === 60 ? "1/1" : (widget.colSpan || 30) === 30 ? "1/2" : (widget.colSpan || 30) === 20 ? "1/3" : (widget.colSpan || 30) === 15 ? "1/4" : (widget.colSpan || 30) === 12 ? "1/5" : (widget.colSpan || 30) === 10 ? "1/6" : `${Math.round(((widget.colSpan || 30) / 60) * 100)}%`}
      </button>
      <button type="button" class="btn btn-ghost btn-xs mon-del" onclick={onRemove}>✕</button>
    </div>
  </div>

  <div class="api-controls">
    <div class="api-row">
      {#if logGroups.length > 0}
        <select
          class="input api-lg-select"
          value={isCustomLogGroup ? "__custom__" : draftLogGroup}
          onchange={(e) => {
            const v = e.currentTarget.value;
            if (v !== "__custom__") {
              draftLogGroup = v;
            }
          }}
          title={t("apiSelectLg")}
        >
          <option value="">{t("apiSelectLg")}</option>
          {#each logGroups as g (g.name)}
            <option value={g.name}>{g.name}</option>
          {/each}
          {#if isCustomLogGroup}
            <option value="__custom__">{t("apiCustomLg", { lg: draftLogGroup })}</option>
          {/if}
        </select>
      {/if}

      <input
        class="input api-lg-input"
        type="text"
        bind:value={draftLogGroup}
        placeholder={t("apiInputLgPlaceholder")}
        onkeydown={(e) => e.key === "Enter" && execute()}
      />
    </div>

    <div class="api-row">
      <TimeRangePicker
        mode={draftTimeMode}
        minutes={draftMinutes}
        startTime={draftStartTime}
        endTime={draftEndTime}
        compact={true}
        onChange={(r) => {
          draftTimeMode = r.mode;
          draftMinutes = r.minutes;
          draftStartTime = r.startTime;
          draftEndTime = r.endTime;
        }}
      />

      <input
        class="input api-filter-input"
        type="text"
        bind:value={draftPathFilter}
        placeholder={t("apiPathFilterPlaceholder")}
        onkeydown={(e) => e.key === "Enter" && execute()}
      />

      <label class="api-check">
        <input type="checkbox" bind:checked={draftExcludeHealth} />
        <span>{t("apiExcludeHealth")}</span>
      </label>

      <label
        class="api-check api-ip-toggle"
        class:is-on={draftOnlyMyIp && Boolean(myPublicIp)}
        title={myPublicIp ? `${t("apiOnlyMyIp")}: ${myPublicIp}` : ipError || t("apiOnlyMyIpLoading")}
      >
        <input
          type="checkbox"
          bind:checked={draftOnlyMyIp}
          onchange={handleOnlyMyIpChange}
        />
        <span>{t("apiOnlyMyIp")}</span>
        {#if ipLoading}
          <span class="api-ip-badge">...</span>
        {:else if myPublicIp}
          <code class="api-ip-badge">{myPublicIp}</code>
        {:else if ipError}
          <button
            type="button"
            class="api-ip-retry"
            onclick={(e) => { e.preventDefault(); e.stopPropagation(); detectPublicIp(); }}
            title={ipError}
          >↻</button>
        {/if}
      </label>

      <button
        type="button"
        class="btn btn-primary btn-xs"
        onclick={execute}
        disabled={loading || !draftLogGroup.trim()}
      >
        {loading ? t("apiRunning") : t("apiRunBtn")}
      </button>
    </div>
  </div>

  {#if loading}
    <div class="mon-progress-line"><div class="mon-progress-fill"></div></div>
  {/if}

  {#if data?.error}
    <div class="mon-err-box">{data.error}</div>
  {:else if data}
    {@const ov = chartModel && !chartModel.empty ? chartModel : data.overall || { totalCalls: 0, avgMs: 0, p95Ms: 0, minMs: 0, maxMs: 0 }}
    <div class="api-kpis">
      <div class="api-kpi">
        <span class="api-kpi-label">{t("apiTotalCalls")}</span>
        <strong class="api-kpi-val">{ov.totalCalls}</strong>
      </div>
      <div class="api-kpi">
        <span class="api-kpi-label">{t("apiUsersKpi")}</span>
        <strong class="api-kpi-val">{chartModel?.peakUsers ?? 0} / {chartModel?.uniqueIps ?? 0}</strong>
      </div>
      <div class="api-kpi">
        <span class="api-kpi-label">{t("apiAvgMs")} / P95</span>
        <strong class="api-kpi-val">{ov.avgMs} / {ov.p95Ms} ms</strong>
      </div>
      <div class="api-kpi">
        <span class="api-kpi-label">{t("apiMaxMinMs")}</span>
        <strong class="api-kpi-val">{ov.maxMs} / {ov.minMs} ms</strong>
      </div>
    </div>

    <div class="api-meta">
      <span>{t("apiMatchedLogs", { n: data.rawEventCount })}{data.pagesScanned ? t("apiScannedPages", { p: data.pagesScanned }) : ""}</span>
      {#if data.unmatchedStart > 0 || data.unmatchedEnd > 0}
        <span>start {data.unmatchedStart} / end {data.unmatchedEnd}</span>
      {/if}
      {#if data.truncated}
        <span class="api-warn">{t("apiTruncated")}</span>
      {/if}
      {#if payloadSizeKb}
        <span class="api-cap-tag">{payloadSizeKb} KB</span>
      {/if}
    </div>

    {#if availablePodIps.length > 0}
      <div class="api-pod-bar">
        <button
          type="button"
          class="api-pod-chip"
          class:is-active={!selectedPodIp}
          onclick={() => (selectedPodIp = "")}
        >
          All Pods ({(data?.callPoints || []).length})
        </button>
        {#each availablePodIps as [podIp, cnt] (podIp)}
          <button
            type="button"
            class="api-pod-chip is-colored"
            class:is-active={selectedPodIp === podIp}
            style={podTagStyle(podIp)}
            title={`ECS Pod IP: ${podIp}`}
            onclick={() => togglePodFilter(podIp)}
          >
            Pod {podIp} <span class="chip-cnt">({cnt})</span>
          </button>
        {/each}
      </div>
    {/if}

    {#if (data.byApi || []).length === 0}
      <div class="mon-empty-box">{t("apiNoCalls")}</div>
    {:else}
      {#if chartModel && !chartModel.empty}
        {@const m = chartModel}
        {@const hb = hoverBucketIdx >= 0 ? m.buckets[hoverBucketIdx] : null}
        {@const selectedPoint = selectedPointKey ? m.dots.find((d) => pointKeyOf(d) === selectedPointKey) || null : null}
        {@const activePoint = hoverPoint || selectedPoint}
        {@const isPinned = Boolean(selectedPoint && !hoverPoint)}

        <!-- Chart 1: Locust-style Response Time Scatter & Trend -->
        <div class="locust-chart-box">
          <div class="locust-chart-head">
            <span class="locust-chart-title">{t("apiChartLatencyTitle")}</span>
            <div class="locust-legend">
              <span><i class="lg-line" style="background:#f59e0b"></i>P95</span>
              <span><i class="lg-line" style="background:#3b82f6"></i>Avg</span>
            </div>
          </div>
          <svg
            class="locust-svg"
            viewBox="0 0 {m.W} {m.h1}"
            role="img"
            aria-label={t("apiChartLatencyTitle")}
            onmousemove={(e) => onChartMove(e, e.currentTarget, m)}
            onmouseleave={() => { hoverBucketIdx = -1; hoverPoint = null; }}
            onclick={() => (selectedPointKey = "")}
          >
            <!-- Y Grid -->
            {#each [0, 0.25, 0.5, 0.75, 1] as frac}
              {@const y = m.padT + m.plotH1 * (1 - frac)}
              {@const val = Math.round(m.maxDur * frac)}
              <line x1={m.padL} y1={y} x2={m.W - m.padR} y2={y} stroke="var(--border)" stroke-dasharray="3,3" />
              <text x={m.padL - 6} y={y + 3} text-anchor="end" class="ax-txt">{val}</text>
            {/each}

            <!-- X Time Ticks -->
            {#each [0, 0.25, 0.5, 0.75, 1] as frac}
              {@const x = m.padL + m.plotW * frac}
              {@const ts = m.minTs + m.spanMs * frac}
              <text x={x} y={m.h1 - 5} text-anchor="middle" class="ax-txt">{fmtTimeAxis(ts)}</text>
            {/each}

            <!-- Discrete scatter points -->
            {#each m.dots as d}
              {@const isSel = selectedPointKey && pointKeyOf(d) === selectedPointKey}
              {@const isHov = hoverPoint === d}
              <circle
                cx={d.x}
                cy={d.y}
                r={isSel ? 5.5 : isHov ? 4.5 : 2.6}
                fill={d.color}
                fill-opacity={isSel || isHov ? 1 : 0.72}
                stroke={isSel ? "#fff" : isHov ? "#fff" : "none"}
                stroke-width={isSel ? 2 : 1}
                style="cursor: pointer;"
                role="presentation"
                onmouseenter={() => (hoverPoint = d)}
                onmouseleave={() => (hoverPoint = null)}
                onclick={(e) => toggleSelectPoint(d, e)}
              />
            {/each}

            {#if selectedPoint}
              <circle
                cx={selectedPoint.x}
                cy={selectedPoint.y}
                r="9.5"
                fill="none"
                stroke={selectedPoint.color}
                stroke-width="2"
                stroke-opacity="0.75"
                pointer-events="none"
              />
              <circle
                cx={selectedPoint.x}
                cy={selectedPoint.y}
                r="5.5"
                fill={selectedPoint.color}
                stroke="#fff"
                stroke-width="2"
                pointer-events="none"
              />
            {/if}

            <!-- Trend curves -->
            {#if m.p95Line}
              <polyline fill="none" stroke="#f59e0b" stroke-width="1.6" stroke-dasharray="4,2" points={m.p95Line} />
            {/if}
            {#if m.avgLine}
              <polyline fill="none" stroke="#3b82f6" stroke-width="1.8" points={m.avgLine} />
            {/if}

            <!-- Crosshair -->
            {#if hb}
              {@const cx = m.xOf(hb.midMs)}
              <line x1={cx} y1={m.padT} x2={cx} y2={m.padT + m.plotH1} stroke="var(--muted)" stroke-dasharray="2,2" pointer-events="none" />
            {/if}
          </svg>
          <div class="locust-hover-bar">
            {#if activePoint}
              <span
                class="locust-hover-pill"
                class:is-pinned={isPinned}
                title={`${activePoint.apiLabel}${activePoint.summary ? ` (${activePoint.summary})` : ""} · ${activePoint.durMs} ms · IP ${activePoint.ip}${activePoint.podIp ? ` · Pod ${activePoint.podIp}` : ""}`}
              >
                {fmtTimeAxis(activePoint.ts)} · {activePoint.apiLabel}{activePoint.summary ? ` (${activePoint.summary})` : ""} · <strong>{activePoint.durMs} ms</strong> · IP {activePoint.ip}{activePoint.podIp ? ` · Pod ${activePoint.podIp}` : ""}
              </span>
              {#if selectedPoint}
                {#if onQueryLogs}
                  <button
                    type="button"
                    class="locust-around-btn"
                    onclick={() => fetchAroundLogs(selectedPoint)}
                    title={t("apiAroundLogsTitle")}
                  >{t("apiFetchAroundLogs")}</button>
                {/if}
                <button
                  type="button"
                  class="locust-unpin-btn"
                  title="Clear selection"
                  onclick={() => (selectedPointKey = "")}
                >✕</button>
              {/if}
            {:else if hb}
              <span class="locust-hover-pill">
                {fmtTimeAxis(hb.midMs)} · Avg {hb.avg}ms · P95 {hb.p95}ms · {hb.count} calls
              </span>
            {:else}
              <span class="locust-hover-placeholder">&nbsp;</span>
            {/if}
          </div>
        </div>

        <!-- Chart 2: Concurrent Users (IP) & RPS -->
        <div class="locust-chart-box">
          <div class="locust-chart-head">
            <span class="locust-chart-title">{t("apiChartUsersTitle")}</span>
            <div class="locust-legend">
              <span><i class="lg-line" style="background:#10b981"></i>{t("apiLegendUsers")}</span>
              <span><i class="lg-line" style="background:#6366f1"></i>{t("apiLegendRps")}</span>
            </div>
          </div>
          <svg
            class="locust-svg"
            viewBox="0 0 {m.W} {m.h2}"
            role="img"
            aria-label={t("apiChartUsersTitle")}
            onmousemove={(e) => onChartMove(e, e.currentTarget, m)}
            onmouseleave={() => (hoverBucketIdx = -1)}
          >
            {#each [0, 0.5, 1] as frac}
              {@const y = m.padT + m.plotH2 * (1 - frac)}
              <line x1={m.padL} y1={y} x2={m.W - m.padR} y2={y} stroke="var(--border)" stroke-dasharray="3,3" />
              <text x={m.padL - 6} y={y + 3} text-anchor="end" class="ax-txt">{Math.round(m.peakUsers * frac)}</text>
              <text x={m.W - m.padR + 6} y={y + 3} text-anchor="start" class="ax-txt">{(m.maxRps * frac).toFixed(1)}</text>
            {/each}

            {#each [0, 0.25, 0.5, 0.75, 1] as frac}
              {@const x = m.padL + m.plotW * frac}
              {@const ts = m.minTs + m.spanMs * frac}
              <text x={x} y={m.h2 - 5} text-anchor="middle" class="ax-txt">{fmtTimeAxis(ts)}</text>
            {/each}

            <polygon points={m.usersArea} fill="#10b981" fill-opacity="0.16" />
            <polyline fill="none" stroke="#10b981" stroke-width="2" points={m.usersLine} />
            <polyline fill="none" stroke="#6366f1" stroke-width="1.5" stroke-dasharray="4,2" points={m.rpsLine} />

            {#if hb}
              {@const cx = m.xOf(hb.midMs)}
              <line x1={cx} y1={m.padT} x2={cx} y2={m.padT + m.plotH2} stroke="var(--muted)" stroke-dasharray="2,2" pointer-events="none" />
            {/if}
          </svg>
          <div class="locust-hover-bar">
            {#if hb}
              <span class="locust-hover-pill">
                {fmtTimeAxis(hb.midMs)} · <strong>{hb.users}</strong> IPs · {hb.rps} req/s
              </span>
            {:else}
              <span class="locust-hover-placeholder">&nbsp;</span>
            {/if}
          </div>
        </div>
      {:else}
        <div class="mon-empty-box">
          {draftOnlyMyIp && myPublicIp ? t("apiNoCallsForMyIp", { ip: myPublicIp }) : t("apiNoCalls")}
        </div>
      {/if}

      <!-- Collapsible Filterable API List (below charts, collapsed by default) -->
      <div class="api-filter-panel">
        <div class="api-filter-head">
          <button
            type="button"
            class="api-filter-toggle"
            onclick={() => (showApiFilter = !showApiFilter)}
          >
            <span class="api-caret">{showApiFilter ? "▾" : "▸"}</span>
            <span class="api-filter-title">{t("apiFilterListTitle", { shown: visibleApiCount, total: displayByApi.length })}</span>
          </button>
          {#if showApiFilter}
            <div class="api-filter-btns">
              <input
                class="input api-filter-search"
                type="text"
                bind:value={apiFilterSearch}
                placeholder={t("apiCatalogSearchPlaceholder")}
              />
              <button type="button" class="btn btn-ghost btn-xs" onclick={selectAllApis}>{t("apiSelectAll")}</button>
              <button type="button" class="btn btn-ghost btn-xs" onclick={invertApis}>{t("apiInvertSel")}</button>
              <button type="button" class="btn btn-ghost btn-xs" onclick={clearAllApis}>{t("apiClearSel")}</button>
            </div>
          {/if}
        </div>

        {#if showApiFilter}
          {#if availableCallerApps.length > 0}
            <div class="api-caller-bar">
              <button
                type="button"
                class="api-caller-chip"
                class:is-active={!selectedCallerApp}
                onclick={() => (selectedCallerApp = "")}
              >
                All ({displayByApi.length})
              </button>
              {#each availableCallerApps as [appName, cnt] (appName)}
                <button
                  type="button"
                  class="api-caller-chip is-colored"
                  class:is-active={selectedCallerApp === appName}
                  style={appTagStyle(appName)}
                  onclick={() => toggleCallerFilter(appName)}
                >
                  {appName} <span class="chip-cnt">{cnt}</span>
                </button>
              {/each}
            </div>
          {/if}
          <div class="api-table-wrap api-filter-table-wrap">
            <table class="api-table">
              <thead>
                <tr>
                  <th style="width: 28px;"></th>
                  <th>{t("apiColApi")}</th>
                  <th style="width: 34px;"></th>
                  <th class="num">{t("apiColCount")}</th>
                  <th class="num">{t("apiColAvg")}</th>
                  <th class="num">P95</th>
                  <th class="num">{t("apiMaxMinMs")}</th>
                </tr>
              </thead>
              <tbody>
                {#each filteredDisplayByApi as row (apiKeyOf(row))}
                  {@const checked = !excludedApis[apiKeyOf(row)]}
                  {@const isFiltered = draftPathFilter.trim() === row.path}
                  {@const meta = lookupApiMeta?.(row.method, row.path)}
                  {@const tip = formatApiMetaTooltip(meta)}
                  <tr class:is-off={!checked} onclick={() => toggleApi(row)} style="cursor: pointer;" title={tip}>
                    <td>
                      <input
                        type="checkbox"
                        {checked}
                        onclick={(e) => e.stopPropagation()}
                        onchange={() => toggleApi(row)}
                      />
                    </td>
                    <td class="mono api-name-cell">
                      <div class="api-name-main">
                        <span class="api-dot" style="background: {apiColor(row._origIdx)}; margin-right: 5px;"></span>
                        <span class="api-method">{row.method}</span>
                        <span>{row.path}</span>
                      </div>
                      {#if meta?.summary || meta?.apps?.length}
                        <div class="api-summary-line">
                          {#if meta.summary}
                            <span class="api-summary-text">{meta.summary}</span>
                          {/if}
                          {#if meta.apps?.length}
                            {#each meta.apps as appName (appName)}
                              <button
                                type="button"
                                class="api-app-tag"
                                class:is-active={selectedCallerApp === appName}
                                style={appTagStyle(appName)}
                                title={`Filter by ${appName}`}
                                onclick={(e) => { e.stopPropagation(); toggleCallerFilter(appName); }}
                              >{appName}</button>
                            {/each}
                          {/if}
                        </div>
                      {/if}
                    </td>
                    <td style="text-align: center;">
                      <button
                        type="button"
                        class="api-quick-fill"
                        class:active={isFiltered}
                        title={t("apiQuickFilterPath")}
                        aria-label={t("apiQuickFilterPath")}
                        onclick={(e) => { e.stopPropagation(); applyPathFilter(row.path); }}
                      >⌖</button>
                    </td>
                    <td class="num"><strong>{row.count}</strong></td>
                    <td class="num">{row.avgMs} ms</td>
                    <td class="num">{row.p95Ms} ms</td>
                    <td class="num">{row.maxMs} / {row.minMs} ms</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </div>
    {/if}
  {:else}
    <div class="mon-empty-box">{t("apiIdle")}</div>
  {/if}
</div>

{#if aroundOpen}
  <div
    class="around-backdrop"
    role="presentation"
    onclick={closeAroundModal}
    onkeydown={(e) => e.key === "Escape" && closeAroundModal()}
  >
    <div
      class="around-modal"
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.key === "Escape" && closeAroundModal()}
    >
      <div class="around-head">
        <div class="around-title-wrap">
          <div class="around-title">
            {t("apiAroundLogsTitle")} · <span class="mono">{aroundPoint?.apiLabel || ""}</span>
            {#if aroundPoint?.summary}
              <span class="around-summary">({aroundPoint.summary})</span>
            {/if}
          </div>
          <div class="around-sub">
            <span class="mono">{aroundQueryMeta.logGroup}</span>
            <span>·</span>
            <span class="mono">{fmtTimeAxis(Date.parse(aroundQueryMeta.startIso) || 0)} ~ {fmtTimeAxis(Date.parse(aroundQueryMeta.endIso) || 0)}</span>
            {#if aroundPoint?.podIp}
              <span class="around-pod-pill" style={podTagStyle(aroundPoint.podIp)}>Pod {aroundPoint.podIp}</span>
            {/if}
            {#if aroundPoint?.ip && aroundPoint.ip !== "-"}
              <span class="around-ip-pill">IP {aroundPoint.ip}</span>
            {/if}
            <span>· {aroundPoint?.durMs ?? 0} ms</span>
          </div>
        </div>
        <button type="button" class="btn btn-ghost btn-xs" onclick={closeAroundModal}>✕</button>
      </div>

      <div class="around-toolbar">
        <span class="around-lbl">{t("apiAroundLogsWindow")}:</span>
        {#each [1, 2, 5] as sec}
          <button
            type="button"
            class="btn btn-xs {aroundPadSec === sec ? 'btn-primary' : 'btn-ghost'}"
            disabled={aroundLoading}
            onclick={() => { aroundPadSec = sec; fetchAroundLogs(aroundPoint, sec, aroundStrictPath); }}
          >±{sec}s</button>
        {/each}
        <label class="around-check">
          <input type="checkbox" bind:checked={aroundOnlyCurrentReq} />
          <span>过滤其他 API</span>
        </label>
        <label class="around-check">
          <input
            type="checkbox"
            bind:checked={aroundStrictPath}
            onchange={() => fetchAroundLogs(aroundPoint, aroundPadSec, aroundStrictPath)}
          />
          <span>{t("apiAroundLogsStrictPath")}</span>
        </label>
        <code class="around-pattern" title={aroundQueryMeta.pattern}>{aroundQueryMeta.pattern || "*"}</code>
        <button
          type="button"
          class="btn btn-ghost btn-xs"
          style="margin-left: auto;"
          disabled={!displayedAroundEvents.length}
          onclick={copyAroundLogs}
        >{t("apiAroundLogsCopy")} ({displayedAroundEvents.length}{aroundOnlyCurrentReq && displayedAroundEvents.length !== aroundEvents.length ? `/${aroundEvents.length}` : ""})</button>
      </div>

      <div class="around-body">
        {#if aroundLoading}
          <div class="mon-empty-box">{t("apiAroundLogsLoading")}</div>
        {:else if aroundError}
          <div class="mon-err-box">{aroundError}</div>
        {:else if displayedAroundEvents.length === 0}
          <div class="mon-empty-box">{t("apiAroundLogsEmpty")}</div>
        {:else}
          <div class="around-log-list">
            {#each displayedAroundEvents as ev}
              {@const parsed = extractPodIpFromMessage(ev.message)}
              <div class="around-log-row" class:is-hl={isHighlightedAroundLine(ev.message)}>
                <span class="around-ts">{fmtTimeAxis(ev.timestampMs || Date.parse(ev.timestamp) || 0)}</span>
                {#if parsed.podIp}
                  <span class="around-pod-pill" style={podTagStyle(parsed.podIp)}>{parsed.podIp}</span>
                {/if}
                <span class="around-msg">{parsed.podIp ? parsed.body : ev.message}</span>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .mon-widget {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: var(--panel);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px;
    min-width: 0;
  }
  .mon-widget-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 8px; }
  .mon-widget-title-wrap { display: flex; align-items: flex-start; gap: 6px; min-width: 0; }
  .mon-drag-handle { cursor: grab; color: var(--muted); user-select: none; }
  .mon-widget-title { font-size: 13px; font-weight: 600; color: var(--text); word-break: break-all; }
  .mon-widget-sub { font-size: 11px; color: var(--muted); }
  .mon-widget-actions { display: flex; gap: 4px; flex-shrink: 0; }
  .mon-del:hover { color: var(--err); }
  .btn-xs { padding: 4px 10px; font-size: 11px; }
  .api-controls { display: flex; flex-direction: column; gap: 6px; }
  .api-row { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .api-lg-select { flex: 1 1 220px; max-width: 100%; font-size: 12px; font-family: ui-monospace, monospace; }
  .api-lg-input { flex: 1 1 200px; font-size: 12px; font-family: ui-monospace, monospace; }
  .api-filter-input { flex: 1 1 140px; font-size: 12px; }
  .api-check { display: inline-flex; align-items: center; gap: 4px; font-size: 11.5px; color: var(--text); cursor: pointer; user-select: none; }
  .api-ip-toggle.is-on .api-ip-badge { color: var(--accent); border-color: color-mix(in srgb, var(--accent) 45%, var(--border)); background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .api-ip-badge { font-size: 10.5px; padding: 0 5px; border-radius: 999px; border: 1px solid var(--border); background: var(--card); color: var(--muted); font-family: ui-monospace, monospace; }
  .api-ip-retry { border: 1px solid var(--border); background: var(--card); color: var(--err); border-radius: 999px; padding: 0 5px; font-size: 10.5px; cursor: pointer; line-height: 1.4; }
  .api-quick-fill { border: 1px solid var(--border); background: transparent; color: var(--muted); border-radius: 4px; padding: 0 5px; font-size: 12px; line-height: 1.3; cursor: pointer; }
  .api-quick-fill:hover { color: var(--accent); border-color: var(--accent); background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .api-quick-fill.active { color: #fff; background: var(--accent); border-color: var(--accent); }
  .mon-progress-line { height: 2px; border-radius: 999px; background: color-mix(in srgb, var(--border) 55%, transparent); overflow: hidden; }
  .mon-progress-fill { height: 100%; width: 32%; background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--accent) 55%, transparent), transparent); border-radius: 999px; animation: apiSlide 2.2s linear infinite; }
  @keyframes apiSlide { from { transform: translateX(-100%); } to { transform: translateX(350%); } }
  .api-kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); gap: 8px; }
  .api-kpi { padding: 7px 10px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); display: flex; flex-direction: column; gap: 2px; }
  .api-kpi-label { font-size: 11px; color: var(--muted); }
  .api-kpi-val { font-size: 14px; font-weight: 600; color: var(--text); font-variant-numeric: tabular-nums; }
  .api-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; font-size: 11px; color: var(--muted); }
  .api-pod-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; }
  .api-pod-chip {
    display: inline-flex; align-items: center; gap: 4px;
    padding: 2px 8px; border-radius: 999px;
    font-size: 10.5px; font-weight: 600; font-family: ui-monospace, monospace;
    border: 1px solid var(--border); background: var(--card); color: var(--muted);
    cursor: pointer; transition: all 0.15s ease;
  }
  .api-pod-chip.is-active { background: var(--text); color: var(--panel); border-color: var(--text); }
  .api-pod-chip.is-colored { color: var(--pod-fg); background: var(--pod-bg); border-color: var(--pod-border); }
  .api-pod-chip.is-colored.is-active { color: #fff; background: var(--pod-fg); border-color: var(--pod-fg); }
  .api-warn { color: var(--warn); font-weight: 600; }
  .api-filter-panel { display: flex; flex-direction: column; gap: 6px; padding: 6px 8px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); }
  .api-filter-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
  .api-filter-toggle { display: inline-flex; align-items: center; gap: 6px; border: none; background: transparent; padding: 2px 0; cursor: pointer; color: var(--text); }
  .api-caret { font-size: 11px; color: var(--muted); }
  .api-filter-title { font-size: 11.5px; font-weight: 600; color: var(--text); }
  .api-filter-btns { display: inline-flex; gap: 4px; align-items: center; flex-wrap: wrap; }
  .api-filter-search { width: 165px; padding: 2px 7px; font-size: 11px; }
  .api-name-cell { white-space: normal !important; }
  .api-name-main { display: flex; align-items: center; flex-wrap: wrap; gap: 2px; white-space: nowrap; }
  .api-summary-line { display: flex; align-items: center; flex-wrap: wrap; gap: 5px; margin-top: 2px; padding-left: 13px; font-family: inherit; }
  .api-summary-text { font-size: 10.5px; color: var(--muted); }
  .api-caller-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; padding: 2px 0; }
  .api-caller-chip {
    display: inline-flex; align-items: center; gap: 4px;
    padding: 2px 8px; border-radius: 999px;
    font-size: 10.5px; font-weight: 600; font-family: ui-monospace, monospace;
    border: 1px solid var(--border); background: var(--panel); color: var(--muted);
    cursor: pointer; transition: all 0.15s ease;
  }
  .api-caller-chip:hover { color: var(--text); border-color: var(--text); }
  .api-caller-chip.is-active { background: var(--text); color: var(--panel); border-color: var(--text); }
  .api-caller-chip.is-colored { color: var(--tag-fg); background: var(--tag-bg); border-color: var(--tag-border); }
  .api-caller-chip.is-colored.is-active { color: #fff; background: var(--tag-fg); border-color: var(--tag-fg); box-shadow: 0 0 0 1px var(--tag-fg); }
  .chip-cnt { opacity: 0.8; font-weight: 500; }
  .api-app-tag {
    font-size: 10px; font-weight: 700; padding: 1px 6px; border-radius: 999px;
    border: 1px solid var(--tag-border); background: var(--tag-bg); color: var(--tag-fg);
    font-family: ui-monospace, monospace; cursor: pointer; line-height: 1.35;
    transition: all 0.15s ease;
  }
  .api-app-tag:hover { filter: brightness(1.08); box-shadow: 0 0 0 1px var(--tag-border); }
  .api-app-tag.is-active { color: #fff; background: var(--tag-fg); border-color: var(--tag-fg); }
  .api-filter-table-wrap { max-height: 220px; overflow-y: auto; }
  .api-table tr.is-off { opacity: 0.48; }
  .api-dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; flex-shrink: 0; vertical-align: middle; }
  .locust-chart-box { display: flex; flex-direction: column; gap: 4px; padding: 8px 10px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); }
  .locust-chart-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: nowrap; min-height: 20px; }
  .locust-chart-title { font-size: 11.5px; font-weight: 600; color: var(--text); white-space: nowrap; }
  .locust-legend { display: inline-flex; align-items: center; gap: 10px; font-size: 11px; color: var(--muted); flex-wrap: nowrap; flex-shrink: 0; }
  .lg-line { display: inline-block; width: 10px; height: 2.5px; margin-right: 4px; vertical-align: middle; border-radius: 2px; }
  .locust-hover-bar { height: 22px; min-height: 22px; display: flex; align-items: center; gap: 4px; overflow: hidden; }
  .locust-hover-pill {
    display: block; max-width: 100%; padding: 1px 6px; border-radius: 4px;
    background: var(--panel); border: 1px solid var(--border); color: var(--text);
    font-family: ui-monospace, monospace; font-size: 10.5px; line-height: 18px;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .locust-hover-pill.is-pinned {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, var(--panel));
  }
  .locust-around-btn {
    flex-shrink: 0; border: 1px solid var(--accent); background: color-mix(in srgb, var(--accent) 14%, var(--panel));
    color: var(--accent); border-radius: 4px; padding: 0 7px; height: 20px; font-size: 10.5px; font-weight: 600;
    line-height: 18px; cursor: pointer; white-space: nowrap;
  }
  .locust-around-btn:hover { background: var(--accent); color: #fff; }
  .locust-unpin-btn {
    flex-shrink: 0; border: 1px solid var(--border); background: var(--panel); color: var(--muted);
    border-radius: 4px; padding: 0 5px; height: 20px; font-size: 10px; line-height: 18px; cursor: pointer;
  }
  .locust-unpin-btn:hover { color: var(--err); border-color: var(--err); }
  .locust-hover-placeholder { display: block; height: 20px; font-size: 10.5px; }
  .locust-svg { width: 100%; height: auto; display: block; overflow: visible; user-select: none; outline: none; -webkit-tap-highlight-color: transparent; }
  .ax-txt { font-size: 10px; fill: var(--muted); font-variant-numeric: tabular-nums; }
  .api-cap-tag { margin-left: auto; padding: 1px 6px; border-radius: 999px; border: 1px solid var(--border); background: var(--card); font-variant-numeric: tabular-nums; }
  .api-table-wrap { overflow-x: auto; border: 1px solid var(--border); border-radius: 6px; background: var(--card); }
  .api-table { width: 100%; border-collapse: collapse; font-size: 11.5px; }
  .api-table th, .api-table td { padding: 5px 8px; border-bottom: 1px solid var(--border); text-align: left; white-space: nowrap; }
  .api-table th { font-weight: 600; color: var(--muted); background: var(--panel); position: sticky; top: 0; }
  .api-table .num { text-align: right; font-variant-numeric: tabular-nums; }
  .api-table .mono { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 11px; }
  .api-method { display: inline-block; padding: 0 4px; border-radius: 3px; background: rgba(59, 130, 246, 0.14); color: var(--accent); font-weight: 600; margin-right: 3px; }
  .mon-empty-box { padding: 18px; text-align: center; font-size: 12px; color: var(--muted); }
  .mon-err-box { padding: 10px; border-radius: 6px; font-size: 12px; color: var(--err); background: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3); word-break: break-word; }
  .around-backdrop {
    position: fixed; inset: 0; z-index: 9999;
    background: rgba(0, 0, 0, 0.55);
    display: flex; align-items: center; justify-content: center;
    padding: 20px;
  }
  .around-modal {
    width: min(1040px, 94vw); max-height: 82vh;
    background: var(--panel); color: var(--text);
    border: 1px solid var(--border); border-radius: 10px;
    display: flex; flex-direction: column; overflow: hidden;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.45);
  }
  .around-head {
    display: flex; align-items: flex-start; justify-content: space-between; gap: 10px;
    padding: 12px 14px; border-bottom: 1px solid var(--border); background: var(--card);
  }
  .around-title-wrap { min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .around-title { font-size: 13px; font-weight: 600; color: var(--text); word-break: break-all; }
  .around-summary { font-size: 12px; font-weight: 400; color: var(--muted); margin-left: 4px; }
  .around-sub { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; font-size: 11px; color: var(--muted); }
  .around-pod-pill {
    padding: 0 5px; border-radius: 999px; font-size: 10px; font-weight: 700;
    font-family: ui-monospace, monospace; border: 1px solid var(--pod-border);
    background: var(--pod-bg); color: var(--pod-fg); flex-shrink: 0;
  }
  .around-ip-pill {
    padding: 0 5px; border-radius: 999px; font-size: 10px; font-family: ui-monospace, monospace;
    border: 1px solid var(--border); background: var(--panel); color: var(--text);
  }
  .around-toolbar {
    display: flex; flex-wrap: wrap; align-items: center; gap: 6px;
    padding: 8px 14px; border-bottom: 1px solid var(--border); font-size: 11px;
  }
  .around-lbl { color: var(--muted); }
  .around-check { display: inline-flex; align-items: center; gap: 4px; color: var(--text); cursor: pointer; }
  .around-pattern {
    padding: 1px 6px; border-radius: 4px; background: var(--card); border: 1px solid var(--border);
    font-family: ui-monospace, monospace; font-size: 10.5px; color: var(--muted);
    max-width: 280px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  .around-body { flex: 1; min-height: 180px; overflow-y: auto; padding: 10px 14px; }
  .around-log-list { display: flex; flex-direction: column; gap: 3px; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 11px; }
  .around-log-row {
    display: flex; align-items: flex-start; gap: 8px;
    padding: 4px 7px; border-radius: 4px; background: var(--card); border: 1px solid transparent;
  }
  .around-log-row.is-hl { border-color: color-mix(in srgb, var(--accent) 45%, var(--border)); background: color-mix(in srgb, var(--accent) 7%, var(--card)); }
  .around-ts { flex-shrink: 0; color: var(--accent); font-variant-numeric: tabular-nums; }
  .around-msg { min-width: 0; white-space: pre-wrap; word-break: break-word; color: var(--text); }
</style>
