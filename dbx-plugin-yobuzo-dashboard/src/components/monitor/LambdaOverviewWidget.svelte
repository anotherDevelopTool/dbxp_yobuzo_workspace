<script>
  import { t } from "../../lib/i18n.svelte.js";
  import AwsServiceIcon from "./AwsServiceIcon.svelte";
  import TimeRangePicker from "./TimeRangePicker.svelte";

  let {
    widget,
    data = null,
    loading = false,
    tzOffset = 8,
    onRunQuery,
    onUpdateConfig,
    onToggleWidth,
    onRemove,
  } = $props();

  const FN_PALETTE = [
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

  let draftTimeMode = $state("relative");
  let draftMinutes = $state(60);
  let draftStartTime = $state("");
  let draftEndTime = $state("");
  let draftNameFilter = $state("");
  let draftPrefix = $state("/aws/lambda/");
  let onlyActive = $state(false);
  let excludedFns = $state({});
  let showFnList = $state(false);
  let hoverPoint = $state(null);
  let selectedPointKey = $state("");
  let initialized = $state(false);

  function fnColor(idx) {
    return FN_PALETTE[idx % FN_PALETTE.length];
  }

  function pointKeyOf(d) {
    return `${d.ts}|${d.fnName}|${d.durMs}|${d.memUsed}`;
  }

  function toggleFn(fnName) {
    excludedFns = { ...excludedFns, [fnName]: !excludedFns[fnName] };
  }

  function selectAllFns() {
    excludedFns = {};
  }

  function clearAllFns() {
    const next = {};
    for (const f of visibleFunctions) next[f.functionName] = true;
    excludedFns = next;
  }

  function invertFns() {
    const next = {};
    for (const f of visibleFunctions) {
      if (!excludedFns[f.functionName]) next[f.functionName] = true;
    }
    excludedFns = next;
  }

  function fmtTimeAxis(ms) {
    const d = new Date(ms + tzOffset * 3600_000);
    const hh = String(d.getUTCHours()).padStart(2, "0");
    const mm = String(d.getUTCMinutes()).padStart(2, "0");
    const ss = String(d.getUTCSeconds()).padStart(2, "0");
    return `${hh}:${mm}:${ss}`;
  }

  function toggleSelectPoint(d, e) {
    e?.stopPropagation?.();
    const k = pointKeyOf(d);
    selectedPointKey = selectedPointKey === k ? "" : k;
  }

  $effect(() => {
    if (!initialized) {
      initialized = true;
      draftTimeMode = widget.config?.timeMode || (widget.config?.startTime ? "absolute" : "relative");
      draftMinutes = widget.config?.minutes || 60;
      draftStartTime = widget.config?.startTime || "";
      draftEndTime = widget.config?.endTime || "";
      draftNameFilter = widget.config?.nameFilter || "";
      draftPrefix = widget.config?.logGroupPrefix || "/aws/lambda/";
      onlyActive = Boolean(widget.config?.onlyActive);
    }
  });

  let displayTitle = $derived(
    !widget.title ||
      widget.title === "Lambda 全景监控" ||
      widget.title === "Lambda Overview" ||
      widget.title === "Lambda 一覧監視"
      ? t("lambdaTitle")
      : widget.title
  );

  let payloadSizeKb = $derived(
    data ? (new TextEncoder().encode(JSON.stringify(data)).length / 1024).toFixed(1) : null
  );

  let visibleFunctions = $derived(
    (data?.functions || []).filter((f) => !onlyActive || f.invocations > 0 || f.errors > 0)
  );

  let selectedFnCount = $derived(
    visibleFunctions.filter((f) => !excludedFns[f.functionName]).length
  );

  let scatterModel = $derived.by(() => {
    const fns = visibleFunctions;
    if (!fns.length) return null;
    const rawPts = [];
    fns.forEach((f, idx) => {
      if (excludedFns[f.functionName]) return;
      const pts = f.reportPoints || [];
      for (const p of pts) {
        const ts = Number(p[0]) || 0;
        const durMs = Number(p[1]) || 0;
        const memUsed = Number(p[2]) || 0;
        const memSize = Number(p[3]) || Number(f.memorySizeMb) || 0;
        const cold = Boolean(p[4]);
        const isErr = Boolean(p[5]);
        rawPts.push({
          ts,
          durMs,
          memUsed,
          memSize,
          memPct: memSize > 0 ? Math.round((memUsed / memSize) * 1000) / 10 : 0,
          cold,
          isErr,
          fnName: f.functionName,
          color: fnColor(idx),
        });
      }
    });
    if (!rawPts.length) return { empty: true, dots: [] };

    let minTs = rawPts[0].ts;
    let maxTs = rawPts[0].ts;
    let maxDur = 1;
    let maxMem = 1;
    for (const p of rawPts) {
      if (p.ts < minTs) minTs = p.ts;
      if (p.ts > maxTs) maxTs = p.ts;
      if (p.durMs > maxDur) maxDur = p.durMs;
      if (p.memUsed > maxMem) maxMem = p.memUsed;
    }
    const spanMs = Math.max(1000, maxTs - minTs);
    const W = 760;
    const h = 155;
    const padL = 48;
    const padR = 16;
    const padT = 12;
    const padB = 22;
    const plotW = W - padL - padR;
    const plotH = h - padT - padB;
    const xOf = (ts) => padL + ((ts - minTs) / spanMs) * plotW;
    const yDur = (ms) => padT + plotH - (ms / maxDur) * plotH;
    const yMem = (mb) => padT + plotH - (mb / maxMem) * plotH;

    const bucketCount = Math.min(36, Math.max(10, Math.round(spanMs / 60_000)));
    const bucketMs = spanMs / bucketCount;
    const buckets = Array.from({ length: bucketCount }, (_, i) => ({
      midMs: minTs + (i + 0.5) * bucketMs,
      durs: [],
      mems: [],
    }));
    for (const p of rawPts) {
      const bi = Math.min(bucketCount - 1, Math.max(0, Math.floor((p.ts - minTs) / bucketMs)));
      buckets[bi].durs.push(p.durMs);
      buckets[bi].mems.push(p.memUsed);
    }
    const durAvgPts = [];
    const durP95Pts = [];
    const memAvgPts = [];
    const memMaxPts = [];
    for (const b of buckets) {
      if (!b.durs.length) continue;
      b.durs.sort((a, c) => a - c);
      const dAvg = b.durs.reduce((s, v) => s + v, 0) / b.durs.length;
      const dP95 = b.durs[Math.min(b.durs.length - 1, Math.max(0, Math.ceil(b.durs.length * 0.95) - 1))];
      const mAvg = b.mems.reduce((s, v) => s + v, 0) / b.mems.length;
      const mMax = Math.max(...b.mems);
      const x = xOf(b.midMs).toFixed(1);
      durAvgPts.push(`${x},${yDur(dAvg).toFixed(1)}`);
      durP95Pts.push(`${x},${yDur(dP95).toFixed(1)}`);
      memAvgPts.push(`${x},${yMem(mAvg).toFixed(1)}`);
      memMaxPts.push(`${x},${yMem(mMax).toFixed(1)}`);
    }

    const dots = rawPts.map((p) => ({
      ...p,
      x: xOf(p.ts),
      yDur: yDur(p.durMs),
      yMem: yMem(p.memUsed),
    }));

    return {
      empty: false,
      W,
      h,
      padL,
      padR,
      padT,
      padB,
      plotW,
      plotH,
      minTs,
      maxTs,
      spanMs,
      maxDur,
      maxMem,
      dots,
      durAvgLine: durAvgPts.join(" "),
      durP95Line: durP95Pts.join(" "),
      memAvgLine: memAvgPts.join(" "),
      memMaxLine: memMaxPts.join(" "),
    };
  });

  function execute() {
    const prefix = draftPrefix.trim() || "/aws/lambda/";
    const isAbs = draftTimeMode === "absolute" && draftStartTime && draftEndTime;
    const rangeLabel = isAbs
      ? `${new Date(draftStartTime).toLocaleString()} → ${new Date(draftEndTime).toLocaleString()}`
      : t("lastPreset", { label: `${draftMinutes}m` });
    const next = {
      ...widget,
      title: t("lambdaTitle"),
      subtitle: `${prefix}* · ${rangeLabel}${draftNameFilter.trim() ? ` · "${draftNameFilter.trim()}"` : ""}`,
      config: {
        timeMode: draftTimeMode,
        minutes: Number(draftMinutes) || 60,
        startTime: isAbs ? draftStartTime : "",
        endTime: isAbs ? draftEndTime : "",
        nameFilter: draftNameFilter,
        logGroupPrefix: prefix,
        onlyActive,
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
      <AwsServiceIcon type="lambda" size={18} />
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

  <div class="lam-controls">
    <input
      class="input lam-prefix"
      type="text"
      bind:value={draftPrefix}
      placeholder="/aws/lambda/"
      title={t("lamPrefixTitle")}
    />
    <input
      class="input lam-filter"
      type="text"
      bind:value={draftNameFilter}
      placeholder={t("lamFilterPlaceholder")}
      onkeydown={(e) => e.key === "Enter" && execute()}
    />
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
    <label class="lam-check">
      <input type="checkbox" bind:checked={onlyActive} />
      <span>{t("lamOnlyActive")}</span>
    </label>
    <button
      type="button"
      class="btn btn-primary btn-xs icon-btn"
      onclick={execute}
      disabled={loading}
      title={loading ? t("scanning") : t("lamRunBtn")}
      aria-label={loading ? t("scanning") : t("lamRunBtn")}
    >
      <svg class:spin={loading} viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="12" cy="12" r="9" />
        <circle cx="12" cy="12" r="3" />
        <line x1="12" y1="3" x2="12" y2="9" />
      </svg>
    </button>
  </div>

  {#if loading}
    <div class="mon-progress-line"><div class="mon-progress-fill"></div></div>
  {/if}

  {#if data?.error}
    <div class="mon-err-box">{data.error}</div>
  {:else if data}
    {@const s = data.summary || {}}
    <div class="lam-kpis">
      <div class="lam-kpi">
        <span class="lam-kpi-label">{t("lamScannedKpi")}</span>
        <strong class="lam-kpi-val">{data.scannedFunctions} ({s.activeFunctions ?? 0})</strong>
      </div>
      <div class="lam-kpi">
        <span class="lam-kpi-label">{t("lamCallsKpi")}</span>
        <strong class="lam-kpi-val">{s.totalInvocations ?? 0} ({s.totalColdStarts ?? 0})</strong>
      </div>
      <div class="lam-kpi" class:is-err={(s.totalErrors ?? 0) > 0 || (s.totalThrottles ?? 0) > 0}>
        <span class="lam-kpi-label">{t("lamErrKpi")}</span>
        <strong class="lam-kpi-val">{s.totalErrors ?? 0} / {s.totalThrottles ?? 0}</strong>
      </div>
      <div class="lam-kpi" class:is-warn={(s.peakMemoryPct ?? 0) >= 85}>
        <span class="lam-kpi-label">{t("lamPeakMemKpi")}</span>
        <strong class="lam-kpi-val">{(s.peakMemoryPct ?? 0).toFixed(1)}%</strong>
      </div>
    </div>

    <div class="lam-meta">
      <span>{t("lamMeta", { n: data.totalDiscovered })}</span>
      {#if data.functionsTruncated}
        <span class="lam-warn">{t("lamTruncated")}</span>
      {/if}
      {#if data.logsPartial}
        <span class="lam-warn">限时保护：部分低频函数跳过日志解析，已保留指标数</span>
      {/if}
      {#if payloadSizeKb}
        <span class="lam-cap-tag">{payloadSizeKb} KB</span>
      {/if}
    </div>

    {#if visibleFunctions.length === 0}
      <div class="mon-empty-box">{t("lamEmpty")}</div>
    {:else}
      {#if scatterModel && !scatterModel.empty}
        {@const sm = scatterModel}
        {@const selPt = selectedPointKey ? sm.dots.find((d) => pointKeyOf(d) === selectedPointKey) || null : null}
        {@const actPt = hoverPoint || selPt}
        {@const isPinned = Boolean(selPt && !hoverPoint)}

        <!-- Chart 1: Execution Duration Scatter -->
        <div class="lam-chart-box">
          <div class="lam-chart-head">
            <span class="lam-chart-title">执行时间分布 (ms)</span>
            <div class="lam-legend">
              <span><i class="lg-line" style="background:#f59e0b"></i>P95</span>
              <span><i class="lg-line" style="background:#3b82f6"></i>Avg</span>
            </div>
          </div>
          <svg
            class="lam-svg"
            viewBox="0 0 {sm.W} {sm.h}"
            role="img"
            aria-label="Lambda execution duration scatter chart"
            onclick={() => (selectedPointKey = "")}
            onmouseleave={() => (hoverPoint = null)}
          >
            {#each [0, 0.25, 0.5, 0.75, 1] as frac}
              {@const y = sm.padT + sm.plotH * (1 - frac)}
              <line x1={sm.padL} y1={y} x2={sm.W - sm.padR} y2={y} stroke="var(--border)" stroke-dasharray="3,3" />
              <text x={sm.padL - 6} y={y + 3} text-anchor="end" class="ax-txt">{Math.round(sm.maxDur * frac)}</text>
            {/each}
            {#each [0, 0.25, 0.5, 0.75, 1] as frac}
              {@const x = sm.padL + sm.plotW * frac}
              <text x={x} y={sm.h - 5} text-anchor="middle" class="ax-txt">{fmtTimeAxis(sm.minTs + sm.spanMs * frac)}</text>
            {/each}
            {#each sm.dots as d}
              {@const isSel = selectedPointKey && pointKeyOf(d) === selectedPointKey}
              {@const isHov = hoverPoint === d}
              <circle
                cx={d.x}
                cy={d.yDur}
                r={isSel ? 5 : isHov ? 4.2 : 2.6}
                fill={d.isErr ? "#ef4444" : d.color}
                fill-opacity={isSel || isHov ? 1 : 0.72}
                stroke={isSel || isHov ? "#fff" : "none"}
                stroke-width={isSel ? 1.8 : 1}
                style="cursor: pointer;"
                role="presentation"
                onmouseenter={() => (hoverPoint = d)}
                onmouseleave={() => (hoverPoint = null)}
                onclick={(e) => toggleSelectPoint(d, e)}
              />
            {/each}
            {#if selPt}
              <circle cx={selPt.x} cy={selPt.yDur} r="9" fill="none" stroke={selPt.color} stroke-width="2" stroke-opacity="0.75" pointer-events="none" />
              <circle cx={selPt.x} cy={selPt.yDur} r="5" fill={selPt.isErr ? "#ef4444" : selPt.color} stroke="#fff" stroke-width="1.8" pointer-events="none" />
            {/if}
            {#if sm.durP95Line}
              <polyline fill="none" stroke="#f59e0b" stroke-width="1.5" stroke-dasharray="4,2" points={sm.durP95Line} pointer-events="none" />
            {/if}
            {#if sm.durAvgLine}
              <polyline fill="none" stroke="#3b82f6" stroke-width="1.7" points={sm.durAvgLine} pointer-events="none" />
            {/if}
          </svg>
          <div class="lam-hover-bar">
            {#if actPt}
              <span class="lam-hover-pill" class:is-pinned={isPinned}>
                {fmtTimeAxis(actPt.ts)} · {actPt.fnName} · <strong>{actPt.durMs} ms</strong> · {actPt.memUsed}/{actPt.memSize} MB ({actPt.memPct}%){actPt.cold ? " · ColdStart" : ""}{actPt.isErr ? " · ERROR" : ""}
              </span>
              {#if selPt}
                <button type="button" class="lam-unpin-btn" onclick={() => (selectedPointKey = "")}>✕</button>
              {/if}
            {:else}
              <span class="lam-hover-placeholder">&nbsp;</span>
            {/if}
          </div>
        </div>

        <!-- Chart 2: Memory Usage Scatter -->
        <div class="lam-chart-box">
          <div class="lam-chart-head">
            <span class="lam-chart-title">使用内存分布 (MB)</span>
            <div class="lam-legend">
              <span><i class="lg-line" style="background:#ef4444"></i>Max</span>
              <span><i class="lg-line" style="background:#10b981"></i>Avg</span>
            </div>
          </div>
          <svg
            class="lam-svg"
            viewBox="0 0 {sm.W} {sm.h}"
            role="img"
            aria-label="Lambda memory usage scatter chart"
            onclick={() => (selectedPointKey = "")}
            onmouseleave={() => (hoverPoint = null)}
          >
            {#each [0, 0.25, 0.5, 0.75, 1] as frac}
              {@const y = sm.padT + sm.plotH * (1 - frac)}
              <line x1={sm.padL} y1={y} x2={sm.W - sm.padR} y2={y} stroke="var(--border)" stroke-dasharray="3,3" />
              <text x={sm.padL - 6} y={y + 3} text-anchor="end" class="ax-txt">{Math.round(sm.maxMem * frac)}</text>
            {/each}
            {#each [0, 0.25, 0.5, 0.75, 1] as frac}
              {@const x = sm.padL + sm.plotW * frac}
              <text x={x} y={sm.h - 5} text-anchor="middle" class="ax-txt">{fmtTimeAxis(sm.minTs + sm.spanMs * frac)}</text>
            {/each}
            {#each sm.dots as d}
              {@const isSel = selectedPointKey && pointKeyOf(d) === selectedPointKey}
              {@const isHov = hoverPoint === d}
              <circle
                cx={d.x}
                cy={d.yMem}
                r={isSel ? 5 : isHov ? 4.2 : 2.6}
                fill={d.color}
                fill-opacity={isSel || isHov ? 1 : 0.72}
                stroke={isSel || isHov ? "#fff" : "none"}
                stroke-width={isSel ? 1.8 : 1}
                style="cursor: pointer;"
                role="presentation"
                onmouseenter={() => (hoverPoint = d)}
                onmouseleave={() => (hoverPoint = null)}
                onclick={(e) => toggleSelectPoint(d, e)}
              />
            {/each}
            {#if selPt}
              <circle cx={selPt.x} cy={selPt.yMem} r="9" fill="none" stroke={selPt.color} stroke-width="2" stroke-opacity="0.75" pointer-events="none" />
              <circle cx={selPt.x} cy={selPt.yMem} r="5" fill={selPt.color} stroke="#fff" stroke-width="1.8" pointer-events="none" />
            {/if}
            {#if sm.memMaxLine}
              <polyline fill="none" stroke="#ef4444" stroke-width="1.4" stroke-dasharray="4,2" points={sm.memMaxLine} pointer-events="none" />
            {/if}
            {#if sm.memAvgLine}
              <polyline fill="none" stroke="#10b981" stroke-width="1.7" points={sm.memAvgLine} pointer-events="none" />
            {/if}
          </svg>
          <div class="lam-hover-bar">
            {#if actPt}
              <span class="lam-hover-pill" class:is-pinned={isPinned}>
                {fmtTimeAxis(actPt.ts)} · {actPt.fnName} · <strong>{actPt.memUsed}/{actPt.memSize} MB ({actPt.memPct}%)</strong> · {actPt.durMs} ms
              </span>
            {:else}
              <span class="lam-hover-placeholder">&nbsp;</span>
            {/if}
          </div>
        </div>
      {/if}

      <!-- Collapsible Filterable Function List -->
      <div class="lam-filter-panel">
        <div class="lam-filter-head">
          <button type="button" class="lam-filter-toggle" onclick={() => (showFnList = !showFnList)}>
            <span class="lam-caret">{showFnList ? "▾" : "▸"}</span>
            <span class="lam-filter-title">函数一览筛选 ({selectedFnCount}/{visibleFunctions.length})</span>
          </button>
          {#if showFnList}
            <div class="lam-filter-btns">
              <button type="button" class="btn btn-ghost btn-xs" onclick={selectAllFns}>全选</button>
              <button type="button" class="btn btn-ghost btn-xs" onclick={invertFns}>反选</button>
              <button type="button" class="btn btn-ghost btn-xs" onclick={clearAllFns}>清空</button>
            </div>
          {/if}
        </div>

        {#if showFnList}
          <div class="lam-table-wrap">
            <table class="lam-table">
              <thead>
                <tr>
                  <th style="width: 28px;"></th>
                  <th>{t("lamColFn")}</th>
                  <th>{t("lamColStatus")}</th>
                  <th class="num">{t("lamColCalls")}</th>
                  <th class="num">{t("lamColErrs")}</th>
                  <th class="num">{t("lamColDur")}</th>
                  <th>{t("lamColMem")}</th>
                </tr>
              </thead>
              <tbody>
                {#each visibleFunctions as f, idx (f.logGroup)}
                  {@const checked = !excludedFns[f.functionName]}
                  <tr class:is-off={!checked} onclick={() => toggleFn(f.functionName)} style="cursor: pointer;">
                    <td>
                      <input
                        type="checkbox"
                        {checked}
                        onclick={(e) => e.stopPropagation()}
                        onchange={() => toggleFn(f.functionName)}
                      />
                    </td>
                    <td class="mono" title={f.logGroup}>
                      <span class="lam-dot" style="background: {fnColor(idx)}; margin-right: 5px;"></span>
                      {f.functionName}
                    </td>
                    <td>
                      {#if f.status === "error"}
                        <span class="lam-pill is-err">{t("statusErr")}</span>
                      {:else if f.status === "ok"}
                        <span class="lam-pill is-ok">{t("statusOk")}</span>
                      {:else}
                        <span class="lam-pill is-idle">{t("statusIdle")}</span>
                      {/if}
                    </td>
                    <td class="num">
                      <strong>{f.invocations}</strong>
                      {#if f.coldStarts > 0}
                        <span class="muted"> ({f.coldStarts})</span>
                      {/if}
                    </td>
                    <td class="num" class:err-text={f.errors > 0 || f.throttles > 0}>
                      {f.errors} / {f.throttles}
                    </td>
                    <td class="num">
                      {#if f.reportCount > 0}
                        {f.avgMs} / {f.p95Ms} / {f.maxMs} ms
                      {:else}
                        <span class="muted">-</span>
                      {/if}
                    </td>
                    <td>
                      {#if f.memorySizeMb > 0}
                        <div class="lam-mem-cell">
                          <span class="num">{f.maxMemoryUsedMb}/{f.memorySizeMb} MB ({f.memoryPct}%)</span>
                          <div class="lam-mem-bar">
                            <div
                              class="lam-mem-fill"
                              class:is-warn={f.memoryPct >= 80}
                              style="width: {Math.min(100, f.memoryPct)}%"
                            ></div>
                          </div>
                        </div>
                      {:else}
                        <span class="muted">-</span>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </div>
    {/if}
  {:else}
    <div class="mon-empty-box">{t("lamIdle")}</div>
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
  .mon-widget-title { font-size: 13px; font-weight: 600; color: var(--text); }
  .mon-widget-sub { font-size: 11px; color: var(--muted); }
  .mon-widget-actions { display: flex; gap: 4px; flex-shrink: 0; }
  .mon-del:hover { color: var(--err); }
  .btn-xs { padding: 4px 10px; font-size: 11px; }
  .lam-controls { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .lam-prefix { width: 135px; font-size: 12px; font-family: ui-monospace, monospace; }
  .lam-filter { flex: 1 1 160px; font-size: 12px; }
  .lam-select { font-size: 12px; width: auto; }
  .lam-check { display: inline-flex; align-items: center; gap: 4px; font-size: 11.5px; color: var(--text); cursor: pointer; user-select: none; }
  .icon-btn { display: inline-flex; align-items: center; justify-content: center; padding: 4px 8px; }
  .spin { animation: lamSpin 0.9s linear infinite; }
  @keyframes lamSpin { to { transform: rotate(360deg); } }
  .mon-progress-line { height: 2px; border-radius: 999px; background: color-mix(in srgb, var(--border) 55%, transparent); overflow: hidden; }
  .mon-progress-fill { height: 100%; width: 32%; background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--accent) 55%, transparent), transparent); border-radius: 999px; animation: lamSlide 2.2s linear infinite; }
  @keyframes lamSlide { from { transform: translateX(-100%); } to { transform: translateX(350%); } }
  .lam-kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(130px, 1fr)); gap: 8px; }
  .lam-kpi { padding: 7px 10px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); display: flex; flex-direction: column; gap: 2px; }
  .lam-kpi.is-err { border-color: var(--err); }
  .lam-kpi.is-warn { border-color: var(--warn); }
  .lam-kpi-label { font-size: 11px; color: var(--muted); }
  .lam-kpi-val { font-size: 14px; font-weight: 600; color: var(--text); font-variant-numeric: tabular-nums; }
  .lam-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; font-size: 11px; color: var(--muted); }
  .lam-warn { color: var(--warn); font-weight: 600; }
  .lam-cap-tag { margin-left: auto; padding: 1px 6px; border-radius: 999px; border: 1px solid var(--border); background: var(--card); font-variant-numeric: tabular-nums; }
  .lam-chart-box { display: flex; flex-direction: column; gap: 4px; padding: 8px 10px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); }
  .lam-chart-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: nowrap; min-height: 20px; }
  .lam-chart-title { font-size: 11.5px; font-weight: 600; color: var(--text); white-space: nowrap; }
  .lam-legend { display: inline-flex; align-items: center; gap: 10px; font-size: 11px; color: var(--muted); flex-shrink: 0; }
  .lg-line { display: inline-block; width: 10px; height: 2.5px; margin-right: 4px; vertical-align: middle; border-radius: 2px; }
  .lam-svg { width: 100%; height: auto; display: block; overflow: visible; user-select: none; outline: none; }
  .ax-txt { font-size: 10px; fill: var(--muted); font-variant-numeric: tabular-nums; }
  .lam-hover-bar { height: 22px; min-height: 22px; display: flex; align-items: center; gap: 4px; overflow: hidden; }
  .lam-hover-pill {
    display: block; max-width: 100%; padding: 1px 6px; border-radius: 4px;
    background: var(--panel); border: 1px solid var(--border); color: var(--text);
    font-family: ui-monospace, monospace; font-size: 10.5px; line-height: 18px;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .lam-hover-pill.is-pinned { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 12%, var(--panel)); }
  .lam-unpin-btn {
    flex-shrink: 0; border: 1px solid var(--border); background: var(--panel); color: var(--muted);
    border-radius: 4px; padding: 0 5px; height: 20px; font-size: 10px; line-height: 18px; cursor: pointer;
  }
  .lam-unpin-btn:hover { color: var(--err); border-color: var(--err); }
  .lam-hover-placeholder { display: block; height: 20px; font-size: 10.5px; }
  .lam-filter-panel { display: flex; flex-direction: column; gap: 6px; padding: 6px 8px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); }
  .lam-filter-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
  .lam-filter-toggle { display: inline-flex; align-items: center; gap: 6px; border: none; background: transparent; padding: 2px 0; cursor: pointer; color: var(--text); }
  .lam-caret { font-size: 11px; color: var(--muted); }
  .lam-filter-title { font-size: 11.5px; font-weight: 600; color: var(--text); }
  .lam-filter-btns { display: inline-flex; gap: 4px; }
  .lam-table tr.is-off { opacity: 0.45; }
  .lam-dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; flex-shrink: 0; vertical-align: middle; }
  .lam-table-wrap { overflow-x: auto; max-height: 300px; overflow-y: auto; border: 1px solid var(--border); border-radius: 6px; background: var(--card); }
  .lam-table { width: 100%; border-collapse: collapse; font-size: 11.5px; }
  .lam-table th, .lam-table td { padding: 5px 8px; border-bottom: 1px solid var(--border); text-align: left; white-space: nowrap; }
  .lam-table th { font-weight: 600; color: var(--muted); background: var(--panel); position: sticky; top: 0; }
  .lam-table .num { text-align: right; font-variant-numeric: tabular-nums; }
  .lam-table .mono { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 11px; }
  .lam-table .muted { color: var(--muted); }
  .lam-table .err-text { color: var(--err); font-weight: 600; }
  .lam-pill { display: inline-block; padding: 1px 6px; border-radius: 999px; font-size: 10.5px; font-weight: 600; }
  .lam-pill.is-ok { color: var(--ok); background: rgba(16, 185, 129, 0.14); }
  .lam-pill.is-err { color: var(--err); background: rgba(239, 68, 68, 0.14); }
  .lam-pill.is-idle { color: var(--muted); background: rgba(148, 163, 184, 0.14); }
  .lam-mem-cell { display: flex; flex-direction: column; gap: 3px; min-width: 130px; }
  .lam-mem-bar { height: 5px; border-radius: 999px; background: var(--border); overflow: hidden; }
  .lam-mem-fill { height: 100%; background: var(--accent); border-radius: 999px; }
  .lam-mem-fill.is-warn { background: var(--warn); }
  .mon-empty-box { padding: 18px; text-align: center; font-size: 12px; color: var(--muted); }
  .mon-err-box { padding: 10px; border-radius: 6px; font-size: 12px; color: var(--err); background: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3); word-break: break-word; }
</style>
