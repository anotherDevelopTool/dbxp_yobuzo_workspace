<script>
  import { t } from "../../lib/i18n.svelte.js";
  import { extractPodIpFromMessage, podTagStyle, shortStreamId } from "../../lib/podBadge.js";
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

  let draftLogGroup = $state("");
  let draftMode = $state("filter");
  let draftPattern = $state("");
  let draftTimeMode = $state("relative");
  let draftMinutes = $state(60);
  let draftStartTime = $state("");
  let draftEndTime = $state("");
  let draftLimit = $state(50);
  let expandedIdx = $state(-1);
  let selectedPodIp = $state("");
  let initialized = $state(false);

  let parsedEvents = $derived.by(() => {
    const raw = data?.events || [];
    return raw.map((ev) => {
      const { podIp, body } = extractPodIpFromMessage(ev.message);
      return {
        ...ev,
        podIp,
        body: podIp ? body : ev.message,
        streamShort: shortStreamId(ev.logStreamName),
      };
    });
  });

  let availablePods = $derived.by(() => {
    const counts = new Map();
    for (const ev of parsedEvents) {
      if (!ev.podIp) continue;
      counts.set(ev.podIp, (counts.get(ev.podIp) || 0) + 1);
    }
    return [...counts.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  });

  let visibleEvents = $derived(
    selectedPodIp ? parsedEvents.filter((ev) => ev.podIp === selectedPodIp) : parsedEvents
  );

  function togglePodFilter(podIp) {
    selectedPodIp = selectedPodIp === podIp ? "" : podIp;
    expandedIdx = -1;
  }

  $effect(() => {
    if (!initialized) {
      initialized = true;
      draftLogGroup = widget.config?.logGroup || "";
      draftMode = widget.config?.mode || "filter";
      draftPattern = widget.config?.pattern || "";
      draftTimeMode = widget.config?.timeMode || (widget.config?.startTime ? "absolute" : "relative");
      draftMinutes = widget.config?.minutes || 60;
      draftStartTime = widget.config?.startTime || "";
      draftEndTime = widget.config?.endTime || "";
      draftLimit = widget.config?.limit || 50;
    }
  });

  let displayTitle = $derived(
    widget.config?.logGroup ? `Logs · ${widget.config.logGroup}` : t("logsTitle")
  );

  let payloadSizeKb = $derived(
    data ? (new TextEncoder().encode(JSON.stringify(data)).length / 1024).toFixed(1) : null
  );

  function execute() {
    const lg = draftLogGroup.trim();
    if (!lg) return;
    const isAbs = draftTimeMode === "absolute" && draftStartTime && draftEndTime;
    const next = {
      ...widget,
      title: `Logs · ${lg}`,
      subtitle: `${draftMode === "insights" ? "Insights" : "Filter"} · ${isAbs ? `${fmtTs(draftStartTime)} → ${fmtTs(draftEndTime)}` : t("lastPreset", { label: `${draftMinutes}m` })}`,
      config: {
        logGroup: lg,
        mode: draftMode,
        pattern: draftPattern,
        timeMode: draftTimeMode,
        minutes: Number(draftMinutes) || 60,
        startTime: isAbs ? draftStartTime : "",
        endTime: isAbs ? draftEndTime : "",
        limit: Number(draftLimit) || 50,
      },
    };
    onUpdateConfig?.(next);
    onRunQuery?.(next);
  }

  function fmtTs(iso) {
    const ms = Date.parse(iso);
    if (Number.isNaN(ms)) return iso || "-";
    const d = new Date(ms + tzOffset * 3600 * 1000);
    const mm = String(d.getUTCMonth() + 1).padStart(2, "0");
    const dd = String(d.getUTCDate()).padStart(2, "0");
    const hh = String(d.getUTCHours()).padStart(2, "0");
    const mi = String(d.getUTCMinutes()).padStart(2, "0");
    const ss = String(d.getUTCSeconds()).padStart(2, "0");
    return `${mm}-${dd} ${hh}:${mi}:${ss}`;
  }
</script>

<div class="mon-widget">
  <div class="mon-widget-head">
    <div class="mon-widget-title-wrap">
      <span class="mon-drag-handle">⋮⋮</span>
      <AwsServiceIcon type="logs" size={18} />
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

  <div class="logs-controls">
    <div class="logs-row">
      <input
        class="input logs-group-input"
        type="text"
        list={`lg-list-${widget.id}`}
        bind:value={draftLogGroup}
        placeholder={t("logsGroupPlaceholder")}
      />
      <datalist id={`lg-list-${widget.id}`}>
        {#each logGroups as g (g.name)}
          <option value={g.name}></option>
        {/each}
      </datalist>

      <select class="input logs-select" bind:value={draftMode}>
        <option value="filter">Filter Pattern</option>
        <option value="insights">Logs Insights</option>
      </select>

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

      <select class="input logs-select" bind:value={draftLimit}>
        <option value={25}>{t("logsLimitUnit", { n: 25 })}</option>
        <option value={50}>{t("logsLimitUnit", { n: 50 })}</option>
        <option value={100}>{t("logsLimitUnit", { n: 100 })}</option>
      </select>
    </div>

    <div class="logs-row">
      <input
        class="input logs-pattern-input"
        type="text"
        bind:value={draftPattern}
        placeholder={draftMode === "insights"
          ? "fields @timestamp, @message | filter @message like /ERROR/ | sort @timestamp desc | limit 50"
          : t("logsPatternFilter")}
        onkeydown={(e) => e.key === "Enter" && execute()}
      />
      <button
        type="button"
        class="btn btn-primary btn-xs"
        onclick={execute}
        disabled={loading || !draftLogGroup.trim()}
      >
        {loading ? t("logsRunning") : t("logsRun")}
      </button>
    </div>
  </div>

  {#if data?.error}
    <div class="mon-err-box">{data.error}</div>
  {:else if data}
    <div class="logs-meta">
      <span>{t("logsStatus")}: {data.status}</span>
      <span>{t("logsMatched", { n: data.count })}</span>
      {#if selectedPodIp}
        <span>→ {visibleEvents.length}</span>
      {/if}
      {#if payloadSizeKb}
        <span class="logs-cap-tag">{payloadSizeKb} KB</span>
      {/if}
    </div>
    {#if availablePods.length > 0}
      <div class="pod-filter-bar">
        <button
          type="button"
          class="pod-chip"
          class:is-active={!selectedPodIp}
          onclick={() => (selectedPodIp = "")}
        >
          All Pods ({parsedEvents.length})
        </button>
        {#each availablePods as [podIp, cnt] (podIp)}
          <button
            type="button"
            class="pod-chip is-colored"
            class:is-active={selectedPodIp === podIp}
            style={podTagStyle(podIp)}
            onclick={() => togglePodFilter(podIp)}
          >
            {podIp} <span class="pod-cnt">({cnt})</span>
          </button>
        {/each}
      </div>
    {/if}
    {#if visibleEvents.length === 0}
      <div class="mon-empty-box">{t("logsEmpty")}</div>
    {:else}
      <div class="logs-list">
        {#each visibleEvents as ev, i}
          <div
            class="log-line"
            class:expanded={expandedIdx === i}
            role="button"
            tabindex="0"
            onclick={() => (expandedIdx = expandedIdx === i ? -1 : i)}
            onkeydown={(e) => e.key === "Enter" && (expandedIdx = expandedIdx === i ? -1 : i)}
          >
            <span class="log-ts">{fmtTs(ev.timestamp)}</span>
            {#if ev.podIp}
              <button
                type="button"
                class="pod-badge"
                class:is-active={selectedPodIp === ev.podIp}
                style={podTagStyle(ev.podIp)}
                title={ev.logStreamName ? `Pod ${ev.podIp}\nStream: ${ev.logStreamName}` : `Pod ${ev.podIp}`}
                onclick={(e) => { e.stopPropagation(); togglePodFilter(ev.podIp); }}
              >{ev.podIp}</button>
            {:else if ev.streamShort}
              <span class="pod-stream-tag" title={ev.logStreamName}>{ev.streamShort}</span>
            {/if}
            <span class="log-msg">{ev.body}</span>
          </div>
        {/each}
      </div>
    {/if}
  {:else}
    <div class="mon-empty-box">{t("logsIdle")}</div>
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
  .logs-controls { display: flex; flex-direction: column; gap: 6px; }
  .logs-row { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .logs-group-input { flex: 1 1 220px; font-size: 12px; font-family: ui-monospace, monospace; }
  .logs-pattern-input { flex: 1 1 260px; font-size: 12px; font-family: ui-monospace, monospace; }
  .logs-select { font-size: 12px; width: auto; }
  .logs-meta { display: flex; align-items: center; gap: 12px; font-size: 11px; color: var(--muted); }
  .logs-cap-tag { margin-left: auto; padding: 1px 6px; border-radius: 999px; border: 1px solid var(--border); background: var(--card); color: var(--muted); font-variant-numeric: tabular-nums; }
  .logs-list {
    max-height: 260px;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--card);
    color: var(--text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11px;
  }
  .log-line {
    display: flex;
    gap: 8px;
    padding: 5px 8px;
    border-bottom: 1px solid var(--border);
    cursor: pointer;
  }
  .log-line:hover { background: rgba(59, 130, 246, 0.08); }
  .log-ts { flex-shrink: 0; color: var(--accent); font-variant-numeric: tabular-nums; }
  .pod-filter-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; }
  .pod-chip {
    display: inline-flex; align-items: center; gap: 4px;
    padding: 2px 8px; border-radius: 999px;
    font-size: 10.5px; font-weight: 600; font-family: ui-monospace, monospace;
    border: 1px solid var(--border); background: var(--card); color: var(--muted);
    cursor: pointer; transition: all 0.15s ease;
  }
  .pod-chip.is-active { background: var(--text); color: var(--panel); border-color: var(--text); }
  .pod-chip.is-colored { color: var(--pod-fg); background: var(--pod-bg); border-color: var(--pod-border); }
  .pod-chip.is-colored.is-active { color: #fff; background: var(--pod-fg); border-color: var(--pod-fg); }
  .pod-cnt { opacity: 0.85; font-weight: 500; }
  .pod-badge {
    flex-shrink: 0; padding: 0 5px; border-radius: 999px;
    font-size: 10px; font-weight: 700; font-family: ui-monospace, monospace;
    border: 1px solid var(--pod-border); background: var(--pod-bg); color: var(--pod-fg);
    cursor: pointer; line-height: 1.4;
  }
  .pod-badge.is-active { color: #fff; background: var(--pod-fg); border-color: var(--pod-fg); }
  .pod-stream-tag {
    flex-shrink: 0; padding: 0 4px; border-radius: 4px;
    font-size: 10px; font-family: ui-monospace, monospace;
    border: 1px solid var(--border); background: var(--panel); color: var(--muted);
  }
  .log-msg {
    min-width: 0;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .log-line.expanded .log-msg {
    white-space: pre-wrap;
    word-break: break-all;
  }
  .mon-empty-box { padding: 18px; text-align: center; font-size: 12px; color: var(--muted); }
  .mon-err-box { padding: 10px; border-radius: 6px; font-size: 12px; color: var(--err); background: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3); word-break: break-word; }
</style>
