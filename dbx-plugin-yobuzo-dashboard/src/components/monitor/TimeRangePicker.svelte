<script>
  import { t } from "../../lib/i18n.svelte.js";

  /**
   * AWS CloudWatch Logs Insights style time range picker.
   * Supports both Relative presets (10m/30m/1h/3h/6h/12h/24h/3d/7d)
   * and Absolute [startTime, endTime] concrete intervals.
   */
  let {
    mode = "relative",
    minutes = 60,
    startTime = "",
    endTime = "",
    compact = false,
    onChange,
  } = $props();

  const PRESETS = [
    { label: "10m", mins: 10 },
    { label: "30m", mins: 30 },
    { label: "1h", mins: 60 },
    { label: "3h", mins: 180 },
    { label: "6h", mins: 360 },
    { label: "12h", mins: 720 },
    { label: "24h", mins: 1440 },
    { label: "3d", mins: 4320 },
    { label: "7d", mins: 10080 },
  ];

  const localOffsetMin = -new Date().getTimezoneOffset();
  const localSign = localOffsetMin >= 0 ? "+" : "-";
  const localHoursStr = String(Math.floor(Math.abs(localOffsetMin) / 60));
  const localMinsRem = Math.abs(localOffsetMin) % 60;
  const localOffsetLabel = localMinsRem
    ? `UTC${localSign}${localHoursStr}:${String(localMinsRem).padStart(2, "0")}`
    : `UTC${localSign}${localHoursStr}`;

  let tzMode = $state("local");

  function activeOffsetMin() {
    if (tzMode === "utc") return 0;
    if (tzMode === "utc8") return 480;
    if (tzMode === "utc9") return 540;
    return localOffsetMin;
  }

  function toPickerValue(iso) {
    const ms = iso ? Date.parse(iso) : NaN;
    const baseMs = Number.isNaN(ms) ? Date.now() : ms;
    const d = new Date(baseMs + activeOffsetMin() * 60_000);
    const pad = (n) => String(n).padStart(2, "0");
    return `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}T${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}:${pad(d.getUTCSeconds())}`;
  }

  function fromPickerValue(val) {
    if (!val) return "";
    const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?/.exec(val.trim());
    if (!m) return "";
    const [, y, mo, da, h, mi, s = "0"] = m;
    const utcMs =
      Date.UTC(Number(y), Number(mo) - 1, Number(da), Number(h), Number(mi), Number(s)) -
      activeOffsetMin() * 60_000;
    return new Date(utcMs).toISOString();
  }

  function switchMode(nextMode) {
    if (nextMode === mode) return;
    if (nextMode === "absolute") {
      const end = endTime ? new Date(endTime) : new Date();
      const start = startTime
        ? new Date(startTime)
        : new Date(end.getTime() - (Number(minutes) || 60) * 60 * 1000);
      onChange?.({
        mode: "absolute",
        minutes,
        startTime: start.toISOString(),
        endTime: end.toISOString(),
      });
    } else {
      onChange?.({
        mode: "relative",
        minutes: Number(minutes) || 60,
        startTime: "",
        endTime: "",
      });
    }
  }

  function pickPreset(mins) {
    onChange?.({
      mode: "relative",
      minutes: mins,
      startTime: "",
      endTime: "",
    });
  }

  function updateAbs(which, localStr) {
    const iso = fromPickerValue(localStr);
    if (!iso) return;
    onChange?.({
      mode: "absolute",
      minutes,
      startTime: which === "start" ? iso : startTime,
      endTime: which === "end" ? iso : endTime,
    });
  }
</script>

<div class="cw-trp" class:is-compact={compact}>
  <div class="cw-trp-tabs" role="group" aria-label="Time mode">
    <button
      type="button"
      class="cw-trp-tab"
      class:active={mode !== "absolute"}
      onclick={() => switchMode("relative")}
    >
      {t("timeRelative")}
    </button>
    <button
      type="button"
      class="cw-trp-tab"
      class:active={mode === "absolute"}
      onclick={() => switchMode("absolute")}
    >
      {t("timeAbsolute")}
    </button>
  </div>

  {#if mode === "absolute"}
    <div class="cw-trp-abs">
      <select class="input cw-tz-select" bind:value={tzMode} aria-label="Timezone">
        <option value="local">{t("timeLocalLabel")} ({localOffsetLabel})</option>
        <option value="utc9">UTC+9 (JST)</option>
        <option value="utc8">UTC+8</option>
        <option value="utc">UTC</option>
      </select>
      <input
        class="input cw-dt"
        type="datetime-local"
        step="1"
        value={toPickerValue(startTime)}
        oninput={(e) => updateAbs("start", e.currentTarget.value)}
        onchange={(e) => updateAbs("start", e.currentTarget.value)}
        aria-label="开始时间"
      />
      <span class="cw-sep">→</span>
      <input
        class="input cw-dt"
        type="datetime-local"
        step="1"
        value={toPickerValue(endTime)}
        oninput={(e) => updateAbs("end", e.currentTarget.value)}
        onchange={(e) => updateAbs("end", e.currentTarget.value)}
        aria-label="结束时间"
      />
    </div>
  {:else}
    <select
      class="input cw-rel-select"
      value={Number(minutes) || 60}
      onchange={(e) => pickPreset(Number(e.currentTarget.value))}
      aria-label="相对时间范围"
    >
      {#each PRESETS as p (p.mins)}
        <option value={p.mins}>{t("lastPreset", { label: p.label })}</option>
      {/each}
    </select>
  {/if}
</div>

<style>
  .cw-trp {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
  }
  .cw-trp-tabs {
    display: inline-flex;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
    background: var(--card);
  }
  .cw-trp-tab {
    border: none;
    background: transparent;
    color: var(--muted);
    font-size: 11px;
    padding: 3px 7px;
    cursor: pointer;
    line-height: 1.3;
  }
  .cw-trp-tab.active {
    background: var(--accent);
    color: #fff;
    font-weight: 600;
  }
  .cw-rel-select {
    font-size: 11.5px;
    padding: 3px 7px;
    width: auto;
  }
  .cw-trp-abs {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }
  .cw-dt {
    font-size: 11px;
    padding: 2px 6px;
    width: auto;
    font-variant-numeric: tabular-nums;
  }
  .cw-tz-select {
    font-size: 11px;
    padding: 2px 6px;
    width: auto;
  }
  .cw-sep {
    font-size: 11px;
    color: var(--muted);
  }
</style>
