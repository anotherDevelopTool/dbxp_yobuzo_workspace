<script>
  import { t } from "../../lib/i18n.svelte.js";
  import AwsServiceIcon from "./AwsServiceIcon.svelte";
  import TimeRangePicker from "./TimeRangePicker.svelte";

  let {
    widget,
    data = null,
    loading = false,
    logGroups = [],
    tzOffset = 8,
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
  let excludedApis = $state({});
  let showApiFilter = $state(false);
  let hoverBucketIdx = $state(-1);
  let hoverPoint = $state(null);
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
    }
  });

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

  let visibleApiCount = $derived(
    (data?.byApi || []).filter((r) => !excludedApis[apiKeyOf(r)]).length
  );

  let chartModel = $derived.by(() => {
    const byApi = data?.byApi || [];
    const rawPts = data?.callPoints || [];
    if (!byApi.length || !rawPts.length) {
      return null;
    }

    const allowedIdx = new Set();
    byApi.forEach((row, idx) => {
      if (!excludedApis[apiKeyOf(row)]) allowedIdx.add(idx);
    });

    const pts = rawPts.filter((p) => allowedIdx.has(p[2]));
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

    const ipCatalog = data?.ipCatalog || [];
    const dots = pts.map((p) => ({
      x: xOf(p[0]),
      y: yLat(p[1]),
      ts: p[0],
      durMs: p[1],
      apiIdx: p[2],
      color: apiColor(p[2]),
      apiLabel: byApi[p[2]] ? `${byApi[p[2]].method} ${byApi[p[2]].path}` : "",
      ip: ipCatalog[p[3]] || "-",
    }));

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
        {(widget.colSpan || 6) >= 12 ? t("fullWidth") : (widget.colSpan || 6) <= 4 ? t("thirdWidth") : t("halfWidth")}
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

    {#if (data.byApi || []).length === 0}
      <div class="mon-empty-box">{t("apiNoCalls")}</div>
    {:else}
      {#if chartModel && !chartModel.empty}
        {@const m = chartModel}
        {@const hb = hoverBucketIdx >= 0 ? m.buckets[hoverBucketIdx] : null}

        <!-- Chart 1: Locust-style Response Time Scatter & Trend -->
        <div class="locust-chart-box">
          <div class="locust-chart-head">
            <span class="locust-chart-title">{t("apiChartLatencyTitle")}</span>
            <div class="locust-legend">
              <span><i class="lg-line" style="background:#f59e0b"></i>P95</span>
              <span><i class="lg-line" style="background:#3b82f6"></i>Avg</span>
              {#if hoverPoint}
                <span class="locust-hover-pill">
                  {fmtTimeAxis(hoverPoint.ts)} · {hoverPoint.apiLabel} · <strong>{hoverPoint.durMs} ms</strong> · IP {hoverPoint.ip}
                </span>
              {:else if hb}
                <span class="locust-hover-pill">
                  {fmtTimeAxis(hb.midMs)} · Avg {hb.avg}ms · P95 {hb.p95}ms · {hb.count} calls
                </span>
              {/if}
            </div>
          </div>
          <svg
            class="locust-svg"
            viewBox="0 0 {m.W} {m.h1}"
            role="img"
            aria-label={t("apiChartLatencyTitle")}
            onmousemove={(e) => onChartMove(e, e.currentTarget, m)}
            onmouseleave={() => { hoverBucketIdx = -1; hoverPoint = null; }}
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
              <circle
                cx={d.x}
                cy={d.y}
                r={hoverPoint === d ? 4.5 : 2.6}
                fill={d.color}
                fill-opacity="0.72"
                stroke={hoverPoint === d ? "#fff" : "none"}
                stroke-width="1"
                role="presentation"
                onmouseenter={() => (hoverPoint = d)}
                onmouseleave={() => (hoverPoint = null)}
              />
            {/each}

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
              <line x1={cx} y1={m.padT} x2={cx} y2={m.padT + m.plotH1} stroke="var(--muted)" stroke-dasharray="2,2" />
            {/if}
          </svg>
        </div>

        <!-- Chart 2: Concurrent Users (IP) & RPS -->
        <div class="locust-chart-box">
          <div class="locust-chart-head">
            <span class="locust-chart-title">{t("apiChartUsersTitle")}</span>
            <div class="locust-legend">
              <span><i class="lg-line" style="background:#10b981"></i>{t("apiLegendUsers")}</span>
              <span><i class="lg-line" style="background:#6366f1"></i>{t("apiLegendRps")}</span>
              {#if hb}
                <span class="locust-hover-pill">
                  {fmtTimeAxis(hb.midMs)} · <strong>{hb.users}</strong> IPs · {hb.rps} req/s
                </span>
              {/if}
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
              <line x1={cx} y1={m.padT} x2={cx} y2={m.padT + m.plotH2} stroke="var(--muted)" stroke-dasharray="2,2" />
            {/if}
          </svg>
        </div>
      {:else}
        <div class="mon-empty-box">{t("apiNoCalls")}</div>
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
            <span class="api-filter-title">{t("apiFilterListTitle", { shown: visibleApiCount, total: data.byApi.length })}</span>
          </button>
          {#if showApiFilter}
            <div class="api-filter-btns">
              <button type="button" class="btn btn-ghost btn-xs" onclick={selectAllApis}>{t("apiSelectAll")}</button>
              <button type="button" class="btn btn-ghost btn-xs" onclick={invertApis}>{t("apiInvertSel")}</button>
              <button type="button" class="btn btn-ghost btn-xs" onclick={clearAllApis}>{t("apiClearSel")}</button>
            </div>
          {/if}
        </div>

        {#if showApiFilter}
          <div class="api-table-wrap api-filter-table-wrap">
            <table class="api-table">
              <thead>
                <tr>
                  <th style="width: 28px;"></th>
                  <th>{t("apiColApi")}</th>
                  <th class="num">{t("apiColCount")}</th>
                  <th class="num">{t("apiColAvg")}</th>
                  <th class="num">P95</th>
                  <th class="num">{t("apiMaxMinMs")}</th>
                </tr>
              </thead>
              <tbody>
                {#each data.byApi as row, idx (apiKeyOf(row))}
                  {@const checked = !excludedApis[apiKeyOf(row)]}
                  <tr class:is-off={!checked} onclick={() => toggleApi(row)} style="cursor: pointer;">
                    <td>
                      <input
                        type="checkbox"
                        {checked}
                        onclick={(e) => e.stopPropagation()}
                        onchange={() => toggleApi(row)}
                      />
                    </td>
                    <td class="mono">
                      <span class="api-dot" style="background: {apiColor(idx)}; margin-right: 5px;"></span>
                      <span class="api-method">{row.method}</span>
                      {row.path}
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
  .mon-progress-line { height: 2px; border-radius: 999px; background: color-mix(in srgb, var(--border) 55%, transparent); overflow: hidden; }
  .mon-progress-fill { height: 100%; width: 32%; background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--accent) 55%, transparent), transparent); border-radius: 999px; animation: apiSlide 2.2s linear infinite; }
  @keyframes apiSlide { from { transform: translateX(-100%); } to { transform: translateX(350%); } }
  .api-kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); gap: 8px; }
  .api-kpi { padding: 7px 10px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); display: flex; flex-direction: column; gap: 2px; }
  .api-kpi-label { font-size: 11px; color: var(--muted); }
  .api-kpi-val { font-size: 14px; font-weight: 600; color: var(--text); font-variant-numeric: tabular-nums; }
  .api-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; font-size: 11px; color: var(--muted); }
  .api-warn { color: var(--warn); font-weight: 600; }
  .api-filter-panel { display: flex; flex-direction: column; gap: 6px; padding: 6px 8px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); }
  .api-filter-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
  .api-filter-toggle { display: inline-flex; align-items: center; gap: 6px; border: none; background: transparent; padding: 2px 0; cursor: pointer; color: var(--text); }
  .api-caret { font-size: 11px; color: var(--muted); }
  .api-filter-title { font-size: 11.5px; font-weight: 600; color: var(--text); }
  .api-filter-btns { display: inline-flex; gap: 4px; }
  .api-filter-table-wrap { max-height: 220px; overflow-y: auto; }
  .api-table tr.is-off { opacity: 0.48; }
  .api-dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; flex-shrink: 0; vertical-align: middle; }
  .locust-chart-box { display: flex; flex-direction: column; gap: 4px; padding: 8px 10px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); }
  .locust-chart-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
  .locust-chart-title { font-size: 11.5px; font-weight: 600; color: var(--text); }
  .locust-legend { display: inline-flex; align-items: center; gap: 10px; font-size: 11px; color: var(--muted); flex-wrap: wrap; }
  .lg-line { display: inline-block; width: 10px; height: 2.5px; margin-right: 4px; vertical-align: middle; border-radius: 2px; }
  .locust-hover-pill { padding: 1px 6px; border-radius: 4px; background: var(--panel); border: 1px solid var(--border); color: var(--text); font-family: ui-monospace, monospace; font-size: 10.5px; }
  .locust-svg { width: 100%; height: auto; display: block; overflow: visible; }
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
</style>
