<script>
  import { t } from "../i18n.svelte.js";

  let {
    step,
    busy = false,
    onConfirm,
  } = $props();

  let note = $state("");

  let parsed = $derived.by(() => {
    try {
      return JSON.parse(step?.inputSummary || "{}");
    } catch {
      return { prompt: step?.inputSummary || "请确认是否继续执行？", options: ["确认发送", "取消"] };
    }
  });

  let prompt = $derived(parsed?.prompt || t("hcDefaultPrompt"));
  let options = $derived(
    Array.isArray(parsed?.options) && parsed.options.length > 0
      ? parsed.options
      : ["确认发送", "取消"],
  );
  let contextPreview = $derived(parsed?.contextPreview || null);
</script>

<div class="hc-banner">
  <div class="hc-head">
    <div class="hc-badge">{t("hcBadge", { id: step.nodeId })}</div>
  </div>
  <div class="hc-prompt">{prompt}</div>

  {#if contextPreview}
    <details class="hc-ctx">
      <summary>{t("hcContextPreview")}</summary>
      <pre>{JSON.stringify(contextPreview, null, 2)}</pre>
    </details>
  {/if}

  <div class="hc-actions">
    <input
      class="hc-note"
      type="text"
      placeholder={t("hcNotePlaceholder")}
      bind:value={note}
      disabled={busy}
    />
    <div class="hc-btns">
      {#each options as opt, i}
        {@const isCancel = opt.includes("取消") || opt.toLowerCase() === "cancel"}
        <button
          type="button"
          class="hc-btn"
          class:primary={!isCancel && i === 0}
          class:danger={isCancel}
          disabled={busy}
          onclick={() => onConfirm?.(step.nodeId, opt, note)}
        >
          {opt}
        </button>
      {/each}
    </div>
  </div>
</div>

<style>
  .hc-banner {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 16px;
    z-index: 45;
    background: var(--wf-glass-modal, rgba(20, 25, 36, 0.74));
    backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    -webkit-backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    border: 1.5px solid rgba(245, 158, 11, 0.72);
    border-radius: var(--wf-radius-panel, 20px);
    padding: 13px 15px;
    box-shadow: var(--wf-glass-shadow, 0 14px 36px rgba(0, 0, 0, 0.36)), inset 0 1px 0 rgba(255, 255, 255, 0.22);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .hc-badge {
    display: inline-block;
    font-size: 11.5px;
    font-weight: 700;
    color: #f59e0b;
  }
  .hc-prompt {
    font-size: 13px;
    font-weight: 500;
    color: var(--wf-text);
    line-height: 1.45;
  }
  .hc-ctx summary {
    font-size: 11.5px;
    color: var(--wf-muted);
    cursor: pointer;
  }
  .hc-ctx pre {
    margin: 6px 0 0;
    padding: 8px;
    max-height: 130px;
    overflow: auto;
    border-radius: 6px;
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    font-size: 11px;
  }
  .hc-actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }
  .hc-note {
    flex: 1;
    min-width: 180px;
    background: var(--wf-card);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 6px;
    padding: 6px 9px;
    font-size: 12px;
  }
  .hc-btns {
    display: flex;
    gap: 8px;
  }
  .hc-btn {
    background: var(--wf-active-tab);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 7px;
    padding: 6px 14px;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .hc-btn.primary {
    background: #10b981;
    border-color: #10b981;
    color: #fff;
  }
  .hc-btn.danger {
    background: rgba(239, 68, 68, 0.14);
    border-color: #ef4444;
    color: #ef4444;
  }
  .hc-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
