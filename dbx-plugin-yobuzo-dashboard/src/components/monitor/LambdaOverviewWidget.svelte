<script>
  import { t } from "../../lib/i18n.svelte.js";
  import AwsServiceIcon from "./AwsServiceIcon.svelte";
  import TimeRangePicker from "./TimeRangePicker.svelte";

  let {
    widget,
    data = null,
    loading = false,
    onRunQuery,
    onUpdateConfig,
    onToggleWidth,
    onRemove,
  } = $props();

  let draftTimeMode = $state("relative");
  let draftMinutes = $state(60);
  let draftStartTime = $state("");
  let draftEndTime = $state("");
  let draftNameFilter = $state("");
  let draftPrefix = $state("/aws/lambda/");
  let onlyActive = $state(false);
  let initialized = $state(false);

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
        {(widget.colSpan || 6) >= 12 ? t("fullWidth") : (widget.colSpan || 6) <= 4 ? t("thirdWidth") : t("halfWidth")}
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
      {#if payloadSizeKb}
        <span class="lam-cap-tag">{payloadSizeKb} KB</span>
      {/if}
    </div>

    {#if visibleFunctions.length === 0}
      <div class="mon-empty-box">{t("lamEmpty")}</div>
    {:else}
      <div class="lam-table-wrap">
        <table class="lam-table">
          <thead>
            <tr>
              <th>{t("lamColFn")}</th>
              <th>{t("lamColStatus")}</th>
              <th class="num">{t("lamColCalls")}</th>
              <th class="num">{t("lamColErrs")}</th>
              <th class="num">{t("lamColDur")}</th>
              <th>{t("lamColMem")}</th>
            </tr>
          </thead>
          <tbody>
            {#each visibleFunctions as f (f.logGroup)}
              <tr>
                <td class="mono" title={f.logGroup}>{f.functionName}</td>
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
