<script>
  import { untrack } from "svelte";
  import { t } from "../i18n.svelte.js";

  let {
    workflowName = "",
    inputSchema = {},
    onClose,
    onStart,
    onStartAgy,
  } = $props();

  let values = $state({});

  let fields = $derived(Object.entries(inputSchema || {}));

  $effect(() => {
    const currentFields = fields;
    const prev = untrack(() => values);
    const next = {};
    for (const [k, meta] of currentFields) {
      if (prev[k] !== undefined) {
        next[k] = prev[k];
      } else if (k === "username") {
        next[k] = "xu.jingjiang@itforce.co.jp";
      } else if (k === "envName") {
        next[k] = "yobuzo-app";
      } else {
        next[k] = meta?.default ?? "";
      }
    }
    values = next;
  });

  function submit(e) {
    e.preventDefault();
    onStart?.({ ...values });
  }
</script>

<div class="rim-backdrop" onclick={onClose} role="dialog" aria-modal="true" tabindex="-1">
  <form class="rim-card" onclick={(e) => e.stopPropagation()} onsubmit={submit}>
    <header class="rim-head">
      <div>
        <div class="rim-title">{t("rimTitle")}</div>
        <div class="rim-sub">{workflowName}</div>
      </div>
      <button type="button" class="rim-close" onclick={onClose}>×</button>
    </header>

    <div class="rim-body">
      {#if fields.length === 0}
        <div class="rim-empty">{t("rimEmpty")}</div>
      {:else}
        {#each fields as [key, meta]}
          <label class="rim-field">
            <span>{key} <small>({meta?.type || "string"})</small></span>
            <input
              type="text"
              placeholder={meta?.description || ""}
              bind:value={values[key]}
            />
            {#if meta?.description}
              <small class="rim-hint">{meta.description}</small>
            {/if}
          </label>
        {/each}
      {/if}
    </div>

    <footer class="rim-foot">
      <button type="button" class="btn" onclick={onClose}>{t("rimCancel")}</button>
      <div class="rim-actions">
        <button type="button" class="btn" onclick={submit}>{t("rimStart")}</button>
        {#if onStartAgy}
          <button type="button" class="btn primary" onclick={() => onStartAgy?.({ ...values })}>
            {t("agyStartBtn")}
          </button>
        {/if}
      </div>
    </footer>
  </form>
</div>

<style>
  .rim-backdrop {
    position: fixed;
    inset: 0;
    z-index: 210;
    background: rgba(0, 0, 0, 0.52);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .rim-card {
    width: 440px;
    max-width: 92vw;
    background: var(--wf-topbar, #161a22);
    color: var(--wf-text, #e5e7eb);
    border: 1px solid var(--wf-border-strong, #374151);
    border-radius: 12px;
    overflow: hidden;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.45);
  }
  .rim-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-bottom: 1px solid var(--wf-border);
  }
  .rim-title {
    font-size: 14px;
    font-weight: 700;
  }
  .rim-sub {
    font-size: 11.5px;
    color: var(--wf-muted);
    margin-top: 2px;
  }
  .rim-close {
    background: transparent;
    border: 1px solid var(--wf-border);
    color: var(--wf-muted);
    width: 26px;
    height: 26px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 16px;
  }
  .rim-body {
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-height: 60vh;
    overflow-y: auto;
  }
  .rim-empty {
    font-size: 12px;
    color: var(--wf-muted);
  }
  .rim-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
  }
  .rim-field input {
    background: var(--wf-card);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 6px;
    padding: 7px 9px;
    font-size: 12px;
  }
  .rim-hint {
    color: var(--wf-muted);
    font-size: 11px;
  }
  .rim-foot {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--wf-border);
  }
  .rim-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .btn {
    background: var(--wf-active-tab);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 6px;
    padding: 6px 12px;
    font-size: 12px;
    cursor: pointer;
  }
  .btn.primary {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
    font-weight: 600;
  }
</style>
