<script>
  import { renderMarkdown } from "../markdown.js";
  import { t } from "../i18n.svelte.js";

  let {
    fileName = "report.md",
    filePath = "",
    content = "",
    onClose,
  } = $props();

  let viewMode = $state("preview"); // "preview" | "raw"
  let copied = $state(false);

  let html = $derived(renderMarkdown(content));

  async function copyContent() {
    try {
      await navigator.clipboard.writeText(content || "");
      copied = true;
      setTimeout(() => (copied = false), 1800);
    } catch {
      // ignore clipboard errors
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onClose?.();
  }}
/>

<div class="modal-backdrop" onclick={onClose} role="dialog" aria-modal="true" tabindex="-1">
  <div class="modal-shell" onclick={(e) => e.stopPropagation()} role="presentation">
    <header class="modal-head">
      <div class="head-left">
        <div class="head-icon" aria-hidden="true">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/><line x1="10" y1="9" x2="8" y2="9"/></svg>
        </div>
        <div class="head-meta">
          <strong class="head-title">{fileName}</strong>
          {#if filePath}
            <div class="head-path" title={filePath}>{filePath}</div>
          {/if}
        </div>
      </div>
      <div class="head-right">
        <div class="seg">
          <button type="button" class:active={viewMode === "preview"} onclick={() => (viewMode = "preview")}>{t("mrPreviewTab")}</button>
          <button type="button" class:active={viewMode === "raw"} onclick={() => (viewMode = "raw")}>{t("mrRawTab")}</button>
        </div>
        <button type="button" class="btn sm" onclick={copyContent}>
          {copied ? t("mrCopiedBtn") : t("mrCopyBtn")}
        </button>
        <button type="button" class="close-btn" onclick={onClose} title="Esc">×</button>
      </div>
    </header>

    <div class="modal-body">
      {#if viewMode === "preview"}
        <div class="md-preview">
          {@html html}
        </div>
      {:else}
        <pre class="md-raw">{content}</pre>
      {/if}
    </div>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 230;
    background: var(--wf-glass-backdrop, rgba(4, 7, 14, 0.42));
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }
  .modal-shell {
    width: min(1040px, 94vw);
    height: min(760px, 88vh);
    background: var(--wf-glass-modal, rgba(20, 25, 36, 0.72));
    backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    -webkit-backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    color: var(--wf-text, #e5e7eb);
    border: 1px solid var(--wf-glass-border-strong, rgba(255, 255, 255, 0.24));
    border-radius: var(--wf-radius-modal, 22px);
    box-shadow: var(--wf-glass-shadow, 0 24px 64px rgba(0, 0, 0, 0.48)), var(--wf-glass-specular, inset 0 1px 0 rgba(255, 255, 255, 0.25));
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-bottom: 1px solid var(--wf-border);
    gap: 12px;
  }
  .head-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .head-icon {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    background: rgba(59, 130, 246, 0.14);
    color: #60a5fa;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .head-meta {
    min-width: 0;
  }
  .head-title {
    font-size: 14px;
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .head-path {
    font-size: 11px;
    color: var(--wf-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .head-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }
  .seg {
    display: inline-flex;
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    border-radius: 7px;
    padding: 2px;
    gap: 2px;
  }
  .seg button {
    background: transparent;
    border: none;
    color: var(--wf-muted);
    padding: 4px 10px;
    font-size: 11.5px;
    border-radius: 5px;
    cursor: pointer;
  }
  .seg button.active {
    background: var(--wf-active-tab);
    color: var(--wf-text);
  }
  .btn.sm {
    background: var(--wf-active-tab);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 7px;
    padding: 4px 10px;
    font-size: 11.5px;
    cursor: pointer;
  }
  .close-btn {
    background: transparent;
    border: 1px solid var(--wf-border);
    color: var(--wf-muted);
    width: 28px;
    height: 28px;
    border-radius: 7px;
    cursor: pointer;
    font-size: 16px;
    line-height: 1;
  }
  .close-btn:hover {
    color: var(--wf-text);
    border-color: var(--wf-border-strong);
  }
  .modal-body {
    flex: 1;
    overflow-y: auto;
    background: transparent;
    padding: 18px 22px;
  }
  .md-raw {
    margin: 0;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12.5px;
    line-height: 1.6;
    white-space: pre-wrap;
    word-break: break-word;
    color: var(--wf-text);
  }
  .md-preview {
    font-size: 13px;
    line-height: 1.65;
    color: var(--wf-text);
  }
  .md-preview :global(h1),
  .md-preview :global(h2),
  .md-preview :global(h3),
  .md-preview :global(h4) {
    margin: 14px 0 6px;
    line-height: 1.35;
  }
  .md-preview :global(h1) {
    font-size: 19px;
    border-bottom: 1px solid var(--wf-border);
    padding-bottom: 6px;
  }
  .md-preview :global(h2) {
    font-size: 15.5px;
    border-bottom: 1px solid var(--wf-border);
    padding-bottom: 4px;
  }
  .md-preview :global(p) {
    margin: 6px 0;
  }
  .md-preview :global(ul),
  .md-preview :global(ol) {
    margin: 6px 0;
    padding-left: 22px;
  }
  .md-preview :global(li) {
    margin: 3px 0;
  }
  .md-preview :global(hr) {
    border: none;
    border-top: 1px solid var(--wf-border);
    margin: 12px 0;
  }
  .md-preview :global(a) {
    color: #60a5fa;
    text-decoration: underline;
  }
  .md-preview :global(code) {
    background: var(--wf-card);
    border: 1px solid var(--wf-border);
    padding: 1px 5px;
    border-radius: 4px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
  }
  .md-preview :global(pre) {
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    border-radius: 8px;
    padding: 10px 12px;
    overflow-x: auto;
    margin: 8px 0;
  }
  .md-preview :global(pre code) {
    background: none;
    border: none;
    padding: 0;
  }
  .md-preview :global(blockquote) {
    margin: 8px 0;
    padding: 6px 12px;
    border-left: 3px solid #3b82f6;
    background: rgba(59, 130, 246, 0.08);
    border-radius: 0 6px 6px 0;
    color: var(--wf-text-muted);
  }
  .md-preview :global(.md-table-wrap) {
    overflow-x: auto;
    margin: 10px 0;
  }
  .md-preview :global(table) {
    width: 100%;
    border-collapse: collapse;
    font-size: 12.5px;
  }
  .md-preview :global(th),
  .md-preview :global(td) {
    border: 1px solid var(--wf-border-strong);
    padding: 6px 10px;
    text-align: left;
  }
  .md-preview :global(th) {
    background: var(--wf-card);
    font-weight: 600;
  }
  .md-preview :global(tr:nth-child(even) td) {
    background: rgba(148, 163, 184, 0.05);
  }
</style>
