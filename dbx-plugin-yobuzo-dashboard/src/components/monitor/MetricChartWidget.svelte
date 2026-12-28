<script>
  import { t } from "../../lib/i18n.svelte.js";
  import AwsServiceIcon from "./AwsServiceIcon.svelte";

  let {
    widget,
    data = null,
    loading = false,
    tzOffset = 8,
    showBand = true,
    onRefresh,
    onUpdateConfig,
    onToggleWidth,
    onRemove,
  } = $props();

  const METRIC_PRESETS = {
    "AWS/ECS": [
      { metricName: "CPUUtilization", unit: "%", scale: 1 },
      { metricName: "MemoryUtilization", unit: "%", scale: 1 },
    ],
    "AWS/RDS": [
      { metricName: "DatabaseConnections", unit: "", scale: 1 },
      { metricName: "FreeableMemory", unit: " MiB", scale: 1 / (1024 * 1024) },
      { metricName: "CPUUtilization", unit: "%", scale: 1 },
      { metricName: "ReadIOPS", unit: " IOPS", scale: 1 },
      { metricName: "WriteIOPS", unit: " IOPS", scale: 1 },
      { metricName: "ReadLatency", unit: " ms", scale: 1000 },
      { metricName: "SwapUsage", unit: " MiB", scale: 1 / (1024 * 1024) },
    ],
    "AWS/EC2": [
      { metricName: "CPUUtilization", unit: "%", scale: 1 },
      { metricName: "NetworkIn", unit: " KiB", scale: 1 / 1024 },
      { metricName: "NetworkOut", unit: " KiB", scale: 1 / 1024 },
      { metricName: "StatusCheckFailed", unit: "", scale: 1 },
    ],
  };

  let editing = $state(false);
  let hoverIdx = $state(-1);

  const W = 540;
  const H = 195;
  const PAD = { top: 14, right: 14, bottom: 26, left: 52 };
  const plotW = W - PAD.left - PAD.right;
  const plotH = H - PAD.top - PAD.bottom;

  let points = $derived(data?.points || []);
  let summary = $derived(data?.summary || null);
  let unit = $derived(widget.config?.unit ?? data?.unit ?? "");
  let iconType = $derived(
    widget.config?.namespace === "AWS/ECS"
      ? "ecs"
      : widget.config?.namespace === "AWS/RDS"
        ? "rds"
        : widget.config?.namespace === "AWS/EC2"
          ? "ec2"
          : "metric"
  );
  let availablePresets = $derived(METRIC_PRESETS[widget.config?.namespace] || []);
  let payloadSizeKb = $derived(
    data ? (new TextEncoder().encode(JSON.stringify(data)).length / 1024).toFixed(1) : null
  );

  let bounds = $derived.by(() => {
    if (!points.length) return { yMin: 0, yMax: 1 };
    const min = Math.min(...points.map((p) => p.min));
    const max = Math.max(...points.map((p) => p.max));
    if (min === max) {
      return { yMin: Math.max(0, min - 1), yMax: max + 1 };
    }
    const pad = (max - min) * 0.12;
    return { yMin: Math.max(0, min - pad), yMax: max + pad };
  });

  function xOf(i) {
    return PAD.left + (points.length > 1 ? (i / (points.length - 1)) * plotW : plotW / 2);
  }
  function yOf(v) {
    const span = bounds.yMax - bounds.yMin || 1;
    return PAD.top + plotH - ((v - bounds.yMin) / span) * plotH;
  }

  let avgPath = $derived(
    points.map((p, i) => `${i === 0 ? "M" : "L"}${xOf(i).toFixed(1)},${yOf(p.avg).toFixed(1)}`).join(" ")
  );
  let bandPath = $derived.by(() => {
    if (!points.length) return "";
    const top = points.map((p, i) => `${i === 0 ? "M" : "L"}${xOf(i).toFixed(1)},${yOf(p.max).toFixed(1)}`).join(" ");
    const bot = [...points]
      .reverse()
      .map((p, ri) => `L${xOf(points.length - 1 - ri).toFixed(1)},${yOf(p.min).toFixed(1)}`)
      .join(" ");
    return `${top} ${bot} Z`;
  });

  function fmtTs(iso, withDate = false) {
    const ms = Date.parse(iso);
    if (Number.isNaN(ms)) return iso;
    const d = new Date(ms + tzOffset * 3600 * 1000);
    const mm = String(d.getUTCMonth() + 1).padStart(2, "0");
    const dd = String(d.getUTCDate()).padStart(2, "0");
    const hh = String(d.getUTCHours()).padStart(2, "0");
    const mi = String(d.getUTCMinutes()).padStart(2, "0");
    return withDate ? `${mm}-${dd} ${hh}:${mi}` : `${hh}:${mi}`;
  }

  function fmtVal(v) {
    if (v == null) return "-";
    const abs = Math.abs(v);
    const dec = abs >= 100 ? 1 : abs >= 10 ? 2 : 2;
    return `${Number(v).toFixed(dec)}${unit}`;
  }

  function handleMove(e) {
    if (!points.length) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const relX = ((e.clientX - rect.left) / rect.width) * plotW;
    const idx = Math.round(Math.max(0, Math.min(1, relX / plotW)) * (points.length - 1));
    hoverIdx = idx;
  }

  function selectPreset(preset) {
    editing = false;
    onUpdateConfig?.({
      ...widget,
      title: `${widget.config.resourceLabel || widget.config.namespace} · ${preset.metricName}`,
      config: {
        ...widget.config,
        metricName: preset.metricName,
        unit: preset.unit,
        scale: preset.scale,
      },
    });
  }
</script>

<div class="mon-widget">
  <div class="mon-widget-head">
    <div class="mon-widget-title-wrap">
      <span class="mon-drag-handle" title="Drag">⋮⋮</span>
      <AwsServiceIcon type={iconType} size={18} />
      <div class="min-w-0">
        <div class="mon-widget-title">{widget.title}</div>
        {#if widget.subtitle}
          <div class="mon-widget-sub">{widget.subtitle}</div>
        {/if}
      </div>
    </div>
    <div class="mon-widget-actions">
      {#if availablePresets.length > 0}
        <button type="button" class="btn btn-ghost btn-xs" onclick={() => (editing = !editing)}>
          {t("switchMetric")}
        </button>
      {/if}
      <button type="button" class="btn btn-ghost btn-xs" onclick={onRefresh} disabled={loading}>
        {loading ? "..." : t("refresh")}
      </button>
      <button type="button" class="btn btn-ghost btn-xs" onclick={onToggleWidth}>
        {(widget.colSpan || 30) === 60 ? "1/1" : (widget.colSpan || 30) === 30 ? "1/2" : (widget.colSpan || 30) === 20 ? "1/3" : (widget.colSpan || 30) === 15 ? "1/4" : (widget.colSpan || 30) === 12 ? "1/5" : (widget.colSpan || 30) === 10 ? "1/6" : `${Math.round(((widget.colSpan || 30) / 60) * 100)}%`}
      </button>
      <button type="button" class="btn btn-ghost btn-xs mon-del" onclick={onRemove}>✕</button>
    </div>
  </div>

  {#if editing && availablePresets.length > 0}
    <div class="mon-preset-bar">
      {#each availablePresets as p (p.metricName)}
        <button
          type="button"
          class="mon-preset-chip"
          class:active={widget.config?.metricName === p.metricName}
          onclick={() => selectPreset(p)}
        >
          {p.metricName}
        </button>
      {/each}
    </div>
  {/if}

  {#if loading}
    <div class="mon-progress-line"><div class="mon-progress-fill"></div></div>
  {/if}

  {#if summary}
    <div class="mon-kpi-row">
      <span>{t("avg")} <strong>{fmtVal(summary.avg)}</strong></span>
      <span>{t("latest")} <strong>{fmtVal(summary.latest)}</strong></span>
      <span>{t("min")} <strong>{fmtVal(summary.min)}</strong></span>
      <span>{t("max")} <strong>{fmtVal(summary.max)}</strong></span>
      {#if payloadSizeKb}
        <span class="mon-cap-tag">{data?.count ?? points.length} {t("pointsUnit")} · {payloadSizeKb} KB</span>
      {/if}
    </div>
  {/if}

  {#if data && data.ok === false}
    <div class="mon-err-box">{data.error || "Failed"}</div>
  {:else if loading && !points.length}
    <div class="mon-empty-box">{t("loadingMetrics")}</div>
  {:else if !points.length}
    <div class="mon-empty-box">{t("noDataWindow")}</div>
  {:else}
    <div class="mon-chart-wrap">
      <svg class="mon-svg" viewBox="0 0 {W} {H}">
        {#each [0, 1, 2, 3] as t}
          {@const val = bounds.yMin + ((bounds.yMax - bounds.yMin) * t) / 3}
          {@const y = yOf(val)}
          <line x1={PAD.left} y1={y} x2={W - PAD.right} y2={y} stroke="var(--border)" stroke-opacity="0.7" stroke-dasharray="3 3" />
          <text x={PAD.left - 6} y={y + 4} text-anchor="end" fill="var(--muted)" font-size="11">
            {val.toFixed(bounds.yMax - bounds.yMin < 2 ? 2 : 1)}
          </text>
        {/each}

        {#if showBand}
          <path d={bandPath} fill="rgba(59,130,246,0.18)" />
        {/if}
        <path d={avgPath} fill="none" stroke="var(--accent)" stroke-width="2" stroke-linejoin="round" />

        {#each [0, 0.5, 1] as frac}
          {@const idx = Math.round((points.length - 1) * frac)}
          <text
            x={xOf(idx)}
            y={H - 6}
            text-anchor={frac === 0 ? "start" : frac === 1 ? "end" : "middle"}
            fill="var(--muted)"
            font-size="11"
          >
            {fmtTs(points[idx].ts, frac === 0 || frac === 1)}
          </text>
        {/each}

        {#if hoverIdx >= 0 && points[hoverIdx]}
          {@const hp = points[hoverIdx]}
          <line x1={xOf(hoverIdx)} y1={PAD.top} x2={xOf(hoverIdx)} y2={PAD.top + plotH} stroke="var(--text)" stroke-opacity="0.35" stroke-dasharray="3 2" />
          <circle cx={xOf(hoverIdx)} cy={yOf(hp.avg)} r="4" fill="var(--accent)" stroke="var(--panel)" stroke-width="2" />
        {/if}

        <rect
          role="presentation"
          x={PAD.left}
          y={PAD.top}
          width={plotW}
          height={plotH}
          fill="transparent"
          style="cursor: crosshair"
          onpointermove={handleMove}
          onpointerleave={() => (hoverIdx = -1)}
        />
      </svg>

      <div class="mon-hover-readout" class:is-empty={hoverIdx < 0 || !points[hoverIdx]}>
        {#if hoverIdx >= 0 && points[hoverIdx]}
          {@const hp = points[hoverIdx]}
          <span>{fmtTs(hp.ts, true)} (UTC{tzOffset >= 0 ? `+${tzOffset}` : tzOffset})</span>
          <span>Avg: <strong>{fmtVal(hp.avg)}</strong></span>
          <span>Min: <strong>{fmtVal(hp.min)}</strong></span>
          <span>Max: <strong>{fmtVal(hp.max)}</strong></span>
        {:else}
          <span>&nbsp;</span>
        {/if}
      </div>
    </div>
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
  .mon-widget-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
  }
  .mon-widget-title-wrap {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    min-width: 0;
  }
  .mon-drag-handle {
    cursor: grab;
    color: var(--muted);
    user-select: none;
    font-size: 13px;
    line-height: 1.3;
  }
  .mon-widget-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
    word-break: break-word;
  }
  .mon-widget-sub {
    font-size: 11px;
    color: var(--muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    word-break: break-all;
  }
  .mon-widget-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }
  .mon-del:hover {
    color: var(--err);
  }
  .mon-progress-line {
    height: 2px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--border) 55%, transparent);
    overflow: hidden;
  }
  .mon-progress-fill {
    height: 100%;
    width: 32%;
    background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--accent) 55%, transparent), transparent);
    border-radius: 999px;
    animation: monSlide 2.2s linear infinite;
  }
  @keyframes monSlide {
    from { transform: translateX(-100%); }
    to { transform: translateX(350%); }
  }
  .mon-preset-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 6px 8px;
    border-radius: 6px;
    background: var(--card);
    border: 1px solid var(--border);
  }
  .mon-preset-chip {
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: transparent;
    color: var(--text);
    cursor: pointer;
  }
  .mon-preset-chip.active {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }
  .mon-kpi-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    font-size: 11px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .mon-kpi-row strong {
    color: var(--text);
    font-weight: 600;
  }
  .mon-cap-tag {
    margin-left: auto;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--card);
    color: var(--muted);
  }
  .mon-chart-wrap {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .mon-svg {
    width: 100%;
    height: auto;
    display: block;
    user-select: none;
  }
  .mon-hover-readout {
    display: flex;
    flex-wrap: nowrap;
    align-items: center;
    gap: 12px;
    font-size: 11px;
    min-height: 24px;
    padding: 4px 8px;
    border-radius: 6px;
    background: rgba(59, 130, 246, 0.12);
    color: var(--text);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    overflow: hidden;
  }
  .mon-hover-readout.is-empty {
    background: transparent;
  }
  .mon-empty-box {
    padding: 28px 12px;
    text-align: center;
    font-size: 12px;
    color: var(--muted);
  }
  .mon-err-box {
    padding: 10px;
    border-radius: 6px;
    font-size: 12px;
    color: var(--err);
    background: rgba(239, 68, 68, 0.1);
    border: 1px solid rgba(239, 68, 68, 0.3);
    word-break: break-word;
  }
  .btn-xs {
    padding: 2px 7px;
    font-size: 11px;
  }
</style>
