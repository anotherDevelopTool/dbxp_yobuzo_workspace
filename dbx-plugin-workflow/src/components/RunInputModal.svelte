<script>
  import { untrack } from "svelte";
  import { t } from "../i18n.svelte.js";

  let {
    workflowName = "",
    inputSchema = {},
    onClose,
    onStart,
    onStartAgy,
    onSuggestUi,
  } = $props();

  let values = $state({});
  let suggestedOptions = $state({});
  let suggesting = $state(false);
  let suggestErr = $state("");

  let fields = $derived(Object.entries(inputSchema || {}));

  function fieldOptions(key, meta) {
    const preset = Array.isArray(meta?.enum)
      ? meta.enum.map((v) => ({ label: String(v), value: String(v) }))
      : Array.isArray(meta?.options)
        ? meta.options.map((o) =>
            typeof o === "object" && o
              ? { label: String(o.label ?? o.value), value: String(o.value ?? o.label) }
              : { label: String(o), value: String(o) },
          )
        : [];
    const ai = Array.isArray(suggestedOptions[key]) ? suggestedOptions[key] : [];
    return preset.length > 0 ? preset : ai;
  }

  async function askAgyForInputOptions() {
    if (!onSuggestUi || suggesting || fields.length === 0) return;
    suggesting = true;
    suggestErr = "";
    try {
      const ctx = JSON.stringify({ workflowName, inputSchema }, null, 2);
      const res = await onSuggestUi({ mode: "inputs", context: ctx });
      const list = res?.suggestion?.fields;
      if (Array.isArray(list)) {
        const next = { ...suggestedOptions };
        for (const f of list) {
          if (f?.key && Array.isArray(f.options)) {
            next[f.key] = f.options
              .map((o) => ({
                label: String(o?.label ?? o?.value ?? "").trim(),
                value: String(o?.value ?? o?.label ?? "").trim(),
              }))
              .filter((o) => o.label);
          }
        }
        suggestedOptions = next;
      }
    } catch (e) {
      suggestErr = t("agySuggestFailed", { err: String(e?.message || e) });
    } finally {
      suggesting = false;
    }
  }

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
        {#if onSuggestUi}
          <div class="rim-suggest-row">
            <button
              type="button"
              class="btn sm suggest-btn"
              disabled={suggesting}
              onclick={askAgyForInputOptions}
            >
              {suggesting ? t("agySuggestLoading") : t("agySuggestBtn")}
            </button>
            {#if suggestErr}
              <small class="rim-err">{suggestErr}</small>
            {/if}
          </div>
        {/if}
        {#each fields as [key, meta]}
          {@const opts = fieldOptions(key, meta)}
          <div class="rim-field">
            <span>{key} <small>({meta?.type || "string"})</small></span>
            {#if opts.length > 0}
              <div class="rim-chips">
                {#each opts as opt}
                  <button
                    type="button"
                    class="rim-chip"
                    class:active={String(values[key] ?? "") === opt.value}
                    onclick={() => (values[key] = opt.value)}
                  >
                    {opt.label}
                  </button>
                {/each}
              </div>
            {/if}
            <input
              type="text"
              placeholder={meta?.description || ""}
              bind:value={values[key]}
            />
            {#if meta?.description}
              <small class="rim-hint">{meta.description}</small>
            {/if}
          </div>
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
    background: var(--wf-glass-backdrop, rgba(4, 7, 14, 0.42));
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .rim-card {
    width: 440px;
    max-width: 92vw;
    background: var(--wf-glass-modal, rgba(20, 25, 36, 0.72));
    backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    -webkit-backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    color: var(--wf-text, #e5e7eb);
    border: 1px solid var(--wf-glass-border-strong, rgba(255, 255, 255, 0.24));
    border-radius: var(--wf-radius-modal, 22px);
    overflow: hidden;
    box-shadow: var(--wf-glass-shadow, 0 20px 50px rgba(0, 0, 0, 0.45)), var(--wf-glass-specular, inset 0 1px 0 rgba(255, 255, 255, 0.25));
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
  .rim-suggest-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .suggest-btn {
    border-color: rgba(139, 92, 246, 0.5);
    background: rgba(139, 92, 246, 0.14);
    color: #c4b5fd;
    font-size: 11.5px;
    padding: 4px 10px;
  }
  .suggest-btn:hover:not(:disabled) {
    background: rgba(139, 92, 246, 0.24);
  }
  .rim-err {
    color: #f87171;
    font-size: 11px;
  }
  .rim-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-bottom: 2px;
  }
  .rim-chip {
    border: 1px solid var(--wf-border-strong);
    background: var(--wf-glass-card, var(--wf-card));
    color: var(--wf-text);
    border-radius: 999px;
    padding: 3px 10px;
    font-size: 11.5px;
    cursor: pointer;
    transition: background 0.12s ease, border-color 0.12s ease;
  }
  .rim-chip:hover {
    border-color: #3b82f6;
  }
  .rim-chip.active {
    background: rgba(59, 130, 246, 0.22);
    border-color: #3b82f6;
    color: #60a5fa;
    font-weight: 600;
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
