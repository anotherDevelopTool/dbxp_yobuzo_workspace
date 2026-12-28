<script>
  import { t } from "../../lib/i18n.svelte.js";
  import AwsServiceIcon from "./AwsServiceIcon.svelte";

  let {
    widget,
    data = null,
    loading = false,
    ssmTunnels = [],
    onRefresh,
    onUpdateConfig,
    onToggleWidth,
    onRemove,
  } = $props();

  let editing = $state(false);
  let draftTitle = $state("");
  let draftUrl = $state("http://127.0.0.1:9010/metrics");
  let initialized = $state(false);

  $effect(() => {
    if (!initialized) {
      initialized = true;
      editing = !widget.config?.url;
      draftTitle = widget.title || t("jvmTitle");
      draftUrl = widget.config?.url || "http://127.0.0.1:9010/metrics";
    }
  });

  let displayTitle = $derived(
    !widget.title ||
      widget.title === "JVM Prometheus 监控" ||
      widget.title === "JVM Prometheus (:9010)"
      ? t("jvmTitle")
      : widget.title
  );

  let activeTunnels = $derived(
    (ssmTunnels || []).filter((t) => t.status === "connected" || t.localPort)
  );

  function saveForm() {
    const cleanUrl = draftUrl.trim();
    if (!cleanUrl) return;
    editing = false;
    onUpdateConfig?.({
      ...widget,
      title: draftTitle.trim() || t("jvmTitle"),
      subtitle: cleanUrl,
      config: { ...widget.config, url: cleanUrl },
    });
  }

  function applyTunnel(port) {
    if (!port) return;
    draftUrl = `http://127.0.0.1:${port}/metrics`;
  }
</script>

<div class="mon-widget">
  <div class="mon-widget-head">
    <div class="mon-widget-title-wrap">
      <span class="mon-drag-handle">⋮⋮</span>
      <AwsServiceIcon type="jvm" size={18} />
      <div class="min-w-0">
        <div class="mon-widget-title">{displayTitle}</div>
        <div class="mon-widget-sub">{widget.config?.url || "-"}</div>
      </div>
    </div>
    <div class="mon-widget-actions">
      <button
        type="button"
        class="btn btn-ghost btn-xs icon-btn"
        onclick={() => (editing = !editing)}
        title={editing ? t("cancel") : t("config")}
        aria-label={editing ? t("cancel") : t("config")}
      >
        {#if editing}
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <line x1="18" y1="6" x2="6" y2="18" />
            <line x1="6" y1="6" x2="18" y2="18" />
          </svg>
        {:else}
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.77 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
          </svg>
        {/if}
      </button>
      <button
        type="button"
        class="btn btn-ghost btn-xs icon-btn"
        onclick={onRefresh}
        disabled={loading || !widget.config?.url}
        title={loading ? t("scraping") : t("scrape")}
        aria-label={loading ? t("scraping") : t("scrape")}
      >
        <svg class:spin={loading} viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <polyline points="22 12 18 12 15 21 9 3 6 12 2 12" />
        </svg>
      </button>
      <button type="button" class="btn btn-ghost btn-xs" onclick={onToggleWidth}>
        {(widget.colSpan || 30) === 60 ? "1/1" : (widget.colSpan || 30) === 30 ? "1/2" : (widget.colSpan || 30) === 20 ? "1/3" : (widget.colSpan || 30) === 15 ? "1/4" : (widget.colSpan || 30) === 12 ? "1/5" : (widget.colSpan || 30) === 10 ? "1/6" : `${Math.round(((widget.colSpan || 30) / 60) * 100)}%`}
      </button>
      <button type="button" class="btn btn-ghost btn-xs mon-del" onclick={onRemove}>✕</button>
    </div>
  </div>

  {#if editing}
    <div class="jvm-form">
      <div class="jvm-field">
        <label for={`jvm-title-${widget.id}`}>{t("jvmCardName")}</label>
        <input id={`jvm-title-${widget.id}`} class="input" type="text" bind:value={draftTitle} placeholder={t("jvmCardPlaceholder")} />
      </div>
      <div class="jvm-field">
        <label for={`jvm-url-${widget.id}`}>Prometheus Metrics URL</label>
        <input id={`jvm-url-${widget.id}`} class="input" type="text" bind:value={draftUrl} placeholder="http://127.0.0.1:9010/metrics" />
      </div>
      {#if activeTunnels.length > 0}
        <div class="jvm-field">
          <span class="jvm-label">{t("jvmLinkTunnel")}</span>
          <div class="jvm-tunnel-chips">
            {#each activeTunnels as t (t.id)}
              <button
                type="button"
                class="mon-preset-chip"
                onclick={() => applyTunnel(t.localPort)}
              >
                {t.label} (:{t.localPort})
              </button>
            {/each}
          </div>
        </div>
      {/if}
      <div class="jvm-form-actions">
        <button type="button" class="btn btn-primary btn-xs" onclick={saveForm}>{t("saveAndScrape")}</button>
      </div>
    </div>
  {:else if !data}
    <div class="mon-empty-box">{loading ? t("scraping") : t("jvmIdleHint")}</div>
  {:else if !data.available}
    <div class="mon-err-box">
      <div>{data.error || t("jvmUnreachable")}</div>
      <div class="jvm-hint">{t("jvmForwardHint")}</div>
    </div>
  {:else}
    {@const m = data.memoryMib}
    {@const heapPct = m.heapMax > 0 ? (m.heapUsed / m.heapMax) * 100 : 0}
    {@const osFreePct = m.osTotal > 0 ? (m.osFree / m.osTotal) * 100 : 0}
    <div class="jvm-meta">
      <span>OpenJDK {data.info?.version || "-"}</span>
      <span>Uptime {data.uptimeHours}h</span>
      <span>{t("jvmScrapeTime", { ms: data.scrapeDurationMs })}</span>
      {#if data.rawBytes}
        <span class="jvm-cap-tag">{t("jvmRawSize", { kb: (data.rawBytes / 1024).toFixed(1) })}</span>
      {/if}
    </div>

    <div class="jvm-grid">
      <div class="jvm-kpi">
        <div class="jvm-kpi-label">Heap Used</div>
        <div class="jvm-kpi-val">{m.heapUsed} / {m.heapMax} MiB</div>
        <div class="jvm-kpi-sub">{heapPct.toFixed(1)}% · Committed {m.heapCommitted}</div>
      </div>
      <div class="jvm-kpi">
        <div class="jvm-kpi-label">Non-Heap + Buffers</div>
        <div class="jvm-kpi-val">{(m.nonheapUsed + m.mappedUsed + m.directUsed).toFixed(1)} MiB</div>
        <div class="jvm-kpi-sub">RSS {m.rss} · Meta {m.metaspaceUsed} · Direct {m.directUsed}</div>
      </div>
      <div class="jvm-kpi">
        <div class="jvm-kpi-label">G1GC</div>
        <div class="jvm-kpi-val">{data.gc.youngAvgMs} ms</div>
        <div class="jvm-kpi-sub">{t("jvmGcSub", { y: data.gc.youngCount, o: data.gc.oldCount })}</div>
      </div>
      <div class="jvm-kpi" class:is-warn={osFreePct < 10}>
        <div class="jvm-kpi-label">{t("jvmOsFree")}</div>
        <div class="jvm-kpi-val">{m.osFree} MiB</div>
        <div class="jvm-kpi-sub">{osFreePct.toFixed(1)}% · Total {m.osTotal} · Swap {m.swapTotal}</div>
      </div>
    </div>

    <div class="jvm-bars">
      <div class="jvm-bar-item">
        <div class="jvm-bar-top"><span>G1 Old Gen</span><span>{m.oldUsed} / {m.oldMax} MiB ({t("jvmAfterGc", { v: m.oldAfterGc })})</span></div>
        <div class="jvm-track"><div class="jvm-fill c1" style="width:{Math.min(100, (m.oldUsed / (m.oldMax || 1)) * 100)}%"></div></div>
      </div>
      <div class="jvm-bar-item">
        <div class="jvm-bar-top"><span>Metaspace</span><span>{m.metaspaceUsed} / {m.metaspaceCommitted} MiB</span></div>
        <div class="jvm-track"><div class="jvm-fill c2" style="width:{Math.min(100, (m.metaspaceUsed / (m.metaspaceCommitted || 1)) * 100)}%"></div></div>
      </div>
      <div class="jvm-bar-item">
        <div class="jvm-bar-top"><span>Direct / Mapped Buffer</span><span>Direct {m.directUsed} MiB · Mapped {m.mappedUsed} MiB</span></div>
        <div class="jvm-track"><div class="jvm-fill c3" style="width:{Math.min(100, (m.directUsed / 128) * 100)}%"></div></div>
      </div>
    </div>

    <div class="jvm-footer">
      <span>{t("jvmThreadSummary", { cur: data.threads.current, peak: data.threads.peak, dl: data.threads.deadlocked })}</span>
      <span>RUNNABLE {data.threads.states?.RUNNABLE ?? 0} · BLOCKED {data.threads.states?.BLOCKED ?? 0}</span>
      <span>FD {data.fds.open}/{data.fds.max}</span>
      <span>Load {data.cpu.loadAvg}</span>
    </div>
  {/if}
</div>

<style>
  .mon-widget {
    display: flex;
    flex-direction: column;
    gap: 10px;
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
  .mon-widget-sub { font-size: 11px; color: var(--muted); font-family: ui-monospace, monospace; word-break: break-all; }
  .mon-widget-actions { display: flex; gap: 4px; flex-shrink: 0; }
  .mon-del:hover { color: var(--err); }
  .btn-xs { padding: 2px 7px; font-size: 11px; }
  .icon-btn { display: inline-flex; align-items: center; justify-content: center; padding: 3px 6px; }
  .spin { animation: jvmSpin 0.9s linear infinite; }
  @keyframes jvmSpin { to { transform: rotate(360deg); } }
  .jvm-form { display: flex; flex-direction: column; gap: 8px; padding: 8px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); }
  .jvm-field { display: flex; flex-direction: column; gap: 4px; font-size: 11px; }
  .jvm-field label, .jvm-label { color: var(--muted); }
  .jvm-tunnel-chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .mon-preset-chip { font-size: 11px; padding: 3px 8px; border-radius: 999px; border: 1px solid var(--border); background: var(--panel); color: var(--text); cursor: pointer; }
  .jvm-form-actions { display: flex; justify-content: flex-end; }
  .jvm-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; font-size: 11px; color: var(--muted); }
  .jvm-cap-tag { margin-left: auto; padding: 1px 6px; border-radius: 999px; border: 1px solid var(--border); background: var(--card); color: var(--muted); font-variant-numeric: tabular-nums; }
  .jvm-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 8px; }
  .jvm-kpi { padding: 8px 10px; border-radius: 8px; border: 1px solid var(--border); background: var(--card); color: var(--text); }
  .jvm-kpi.is-warn { border-color: var(--warn); }
  .jvm-kpi-label { font-size: 11px; color: var(--muted); }
  .jvm-kpi-val { font-size: 15px; font-weight: 600; margin-top: 2px; color: var(--text); font-variant-numeric: tabular-nums; }
  .jvm-kpi-sub { font-size: 11px; color: var(--muted); margin-top: 2px; font-variant-numeric: tabular-nums; }
  .jvm-bars { display: flex; flex-direction: column; gap: 7px; font-size: 11px; color: var(--text); }
  .jvm-bar-top { display: flex; justify-content: space-between; gap: 8px; margin-bottom: 3px; font-variant-numeric: tabular-nums; }
  .jvm-track { height: 6px; border-radius: 999px; background: var(--border); overflow: hidden; }
  .jvm-fill { height: 100%; border-radius: 999px; }
  .jvm-fill.c1 { background: var(--accent); }
  .jvm-fill.c2 { background: #8b5cf6; }
  .jvm-fill.c3 { background: var(--ok); }
  .jvm-footer { display: flex; flex-wrap: wrap; gap: 12px; font-size: 11px; color: var(--muted); padding-top: 6px; border-top: 1px solid var(--border); }
  .mon-empty-box { padding: 20px; text-align: center; font-size: 12px; color: var(--muted); }
  .mon-err-box { padding: 10px; border-radius: 6px; font-size: 12px; color: var(--err); background: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3); word-break: break-word; }
  .jvm-hint { margin-top: 4px; font-size: 11px; color: var(--muted); }
</style>
