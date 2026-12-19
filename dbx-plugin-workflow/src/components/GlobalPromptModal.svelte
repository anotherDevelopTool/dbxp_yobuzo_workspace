<script>
  import { tick } from "svelte";
  import { t } from "../i18n.svelte.js";

  let {
    value = "",
    isCustom = false,
    onSave,
    onReset,
    onClose,
  } = $props();

  let draft = $state(value || "");
  let viewMode = $state("split"); // "split" | "edit" | "preview"
  let busy = $state(false);
  let editorEl = $state(null);

  $effect(() => {
    draft = value || "";
  });

  function escHtml(str) {
    return str
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function renderInline(text) {
    let s = escHtml(text);
    s = s.replace(/`([^`]+)`/g, "<code>$1</code>");
    s = s.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
    s = s.replace(/\*([^*]+)\*/g, "<em>$1</em>");
    return s;
  }

  function renderMarkdown(md) {
    const lines = (md || "").replace(/\r\n/g, "\n").split("\n");
    const out = [];
    let inCode = false;
    let codeBuf = [];
    let listType = "";

    const closeList = () => {
      if (listType) {
        out.push(`</${listType}>`);
        listType = "";
      }
    };

    for (const line of lines) {
      if (line.trim().startsWith("```")) {
        closeList();
        if (!inCode) {
          inCode = true;
          codeBuf = [];
        } else {
          out.push(`<pre><code>${escHtml(codeBuf.join("\n"))}</code></pre>`);
          inCode = false;
        }
        continue;
      }
      if (inCode) {
        codeBuf.push(line);
        continue;
      }

      const trimmed = line.trim();
      if (!trimmed) {
        closeList();
        continue;
      }

      const heading = trimmed.match(/^(#{1,4})\s+(.+)$/);
      if (heading) {
        closeList();
        const lvl = heading[1].length;
        out.push(`<h${lvl}>${renderInline(heading[2])}</h${lvl}>`);
        continue;
      }

      if (/^---+$/.test(trimmed)) {
        closeList();
        out.push("<hr />");
        continue;
      }

      if (trimmed.startsWith("> ")) {
        closeList();
        out.push(`<blockquote>${renderInline(trimmed.slice(2))}</blockquote>`);
        continue;
      }

      const ul = line.match(/^\s*[-*]\s+(.+)$/);
      if (ul) {
        if (listType !== "ul") {
          closeList();
          listType = "ul";
          out.push("<ul>");
        }
        out.push(`<li>${renderInline(ul[1])}</li>`);
        continue;
      }

      const ol = line.match(/^\s*\d+\.\s+(.+)$/);
      if (ol) {
        if (listType !== "ol") {
          closeList();
          listType = "ol";
          out.push("<ol>");
        }
        out.push(`<li>${renderInline(ol[1])}</li>`);
        continue;
      }

      closeList();
      out.push(`<p>${renderInline(trimmed)}</p>`);
    }

    if (inCode) {
      out.push(`<pre><code>${escHtml(codeBuf.join("\n"))}</code></pre>`);
    }
    closeList();
    return out.join("\n");
  }

  let previewHtml = $derived(renderMarkdown(draft));

  async function wrapSelection(prefix, suffix = "", placeholder = "文本") {
    if (!editorEl) return;
    const start = editorEl.selectionStart ?? draft.length;
    const end = editorEl.selectionEnd ?? draft.length;
    const selected = draft.slice(start, end) || placeholder;
    draft = draft.slice(0, start) + prefix + selected + suffix + draft.slice(end);
    await tick();
    editorEl.focus();
    editorEl.setSelectionRange(start + prefix.length, start + prefix.length + selected.length);
  }

  async function insertLinePrefix(prefix) {
    if (!editorEl) return;
    const start = editorEl.selectionStart ?? 0;
    const lineStart = draft.lastIndexOf("\n", start - 1) + 1;
    draft = draft.slice(0, lineStart) + prefix + draft.slice(lineStart);
    await tick();
    editorEl.focus();
    editorEl.setSelectionRange(start + prefix.length, start + prefix.length);
  }

  async function handleSave() {
    busy = true;
    try {
      await onSave?.(draft);
      onClose?.();
    } finally {
      busy = false;
    }
  }

  async function handleReset() {
    busy = true;
    try {
      await onReset?.();
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onClose?.();
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      handleSave();
    }
  }}
/>

<div class="modal-backdrop" onclick={onClose} role="dialog" aria-modal="true" tabindex="-1">
  <div class="modal-shell" onclick={(e) => e.stopPropagation()} role="presentation">
    <header class="modal-head">
      <div class="head-left">
        <div class="head-icon" aria-hidden="true">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><path d="m9 12 2 2 4-4"/></svg>
        </div>
        <strong class="head-title">{t("gpTitle")}</strong>
        <span class="status-pill" class:custom={isCustom}>
          {isCustom ? t("gpCustom") : t("gpDefault")}
        </span>
      </div>
      <div class="head-right">
        <div class="seg">
          <button type="button" class:active={viewMode === "split"} onclick={() => (viewMode = "split")}>{t("gpSplit")}</button>
          <button type="button" class:active={viewMode === "edit"} onclick={() => (viewMode = "edit")}>{t("gpEdit")}</button>
          <button type="button" class:active={viewMode === "preview"} onclick={() => (viewMode = "preview")}>{t("gpPreview")}</button>
        </div>
        <button type="button" class="close-btn" onclick={onClose} title="Esc">×</button>
      </div>
    </header>

    {#if viewMode !== "preview"}
      <div class="md-toolbar">
        <button type="button" class="md-btn" onclick={() => insertLinePrefix("## ")} title={t("gpH2")}>H2</button>
        <button type="button" class="md-btn" onclick={() => wrapSelection("**", "**", "bold")} title={t("gpBold")}><b>B</b></button>
        <button type="button" class="md-btn" onclick={() => wrapSelection("*", "*", "italic")} title={t("gpItalic")}><i>I</i></button>
        <button type="button" class="md-btn" onclick={() => wrapSelection("`", "`", "code")} title={t("gpInlineCode")}>&lt;/&gt;</button>
        <button type="button" class="md-btn" onclick={() => wrapSelection("```\n", "\n```", "code")} title={t("gpCodeBlock")}>```</button>
        <button type="button" class="md-btn" onclick={() => insertLinePrefix("- ")} title={t("gpList")}>• {t("gpList")}</button>
        <button type="button" class="md-btn" onclick={() => insertLinePrefix("> ")} title={t("gpQuote")}>&gt; {t("gpQuote")}</button>
        <span class="md-tip">{t("gpTip")}</span>
      </div>
    {/if}

    <div class="modal-body" class:single={viewMode !== "split"}>
      {#if viewMode !== "preview"}
        <section class="pane editor-pane">
          <textarea
            bind:this={editorEl}
            class="md-textarea"
            bind:value={draft}
            placeholder={t("gpPlaceholder")}
            spellcheck="false"
          ></textarea>
        </section>
      {/if}

      {#if viewMode !== "edit"}
        <section class="pane preview-pane">
          <div class="preview-label">{t("gpPreviewLabel")}</div>
          <div class="md-preview">
            {@html previewHtml}
          </div>
        </section>
      {/if}
    </div>

    <footer class="modal-foot">
      <div class="foot-left">
        {#if isCustom}
          <button type="button" class="btn" disabled={busy} onclick={handleReset}>{t("gpResetBtn")}</button>
        {/if}
      </div>
      <div class="foot-right">
        <button type="button" class="btn" disabled={busy} onclick={onClose}>{t("gpCancelBtn")}</button>
        <button type="button" class="btn primary" disabled={busy} onclick={handleSave}>
          {busy ? t("gpSavingBtn") : t("gpSaveBtn")}
        </button>
      </div>
    </footer>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 220;
    background: rgba(0, 0, 0, 0.56);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }
  .modal-shell {
    width: min(1040px, 94vw);
    height: min(740px, 88vh);
    background: var(--wf-topbar, #161a22);
    color: var(--wf-text, #e5e7eb);
    border: 1px solid var(--wf-border-strong, #374151);
    border-radius: 14px;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.48);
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
    background: rgba(245, 158, 11, 0.14);
    color: #f59e0b;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .head-title {
    font-size: 14px;
    white-space: nowrap;
  }
  .status-pill {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--wf-active-tab);
    color: var(--wf-muted);
  }
  .status-pill.custom {
    background: rgba(16, 185, 129, 0.16);
    color: #10b981;
  }
  .head-right {
    display: flex;
    align-items: center;
    gap: 10px;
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
  .md-toolbar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 7px 16px;
    border-bottom: 1px solid var(--wf-border);
    background: var(--wf-panel);
    flex-wrap: wrap;
  }
  .md-btn {
    background: var(--wf-card);
    color: var(--wf-text-muted);
    border: 1px solid var(--wf-border);
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11.5px;
    cursor: pointer;
  }
  .md-btn:hover {
    color: var(--wf-text);
    border-color: var(--wf-border-strong);
    background: var(--wf-active-tab);
  }
  .md-tip {
    margin-left: auto;
    font-size: 11px;
    color: var(--wf-muted);
  }
  .modal-body {
    flex: 1;
    display: grid;
    grid-template-columns: 1fr 1fr;
    min-height: 0;
  }
  .modal-body.single {
    grid-template-columns: 1fr;
  }
  .pane {
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .editor-pane {
    border-right: 1px solid var(--wf-border);
  }
  .md-textarea {
    flex: 1;
    width: 100%;
    box-sizing: border-box;
    resize: none;
    border: none;
    border-radius: 0;
    padding: 14px 16px;
    background: var(--wf-bg);
    color: var(--wf-text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12.5px;
    line-height: 1.6;
    outline: none;
  }
  .preview-pane {
    background: var(--wf-panel);
    overflow-y: auto;
    padding: 12px 18px 18px;
  }
  .preview-label {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--wf-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    margin-bottom: 8px;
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
    margin: 12px 0 6px;
    line-height: 1.35;
  }
  .md-preview :global(h2) {
    font-size: 15px;
    border-bottom: 1px solid var(--wf-border);
    padding-bottom: 4px;
  }
  .md-preview :global(p) {
    margin: 6px 0;
  }
  .md-preview :global(ul),
  .md-preview :global(ol) {
    margin: 6px 0;
    padding-left: 20px;
  }
  .md-preview :global(li) {
    margin: 3px 0;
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
    border-left: 3px solid #f59e0b;
    background: rgba(245, 158, 11, 0.08);
    border-radius: 0 6px 6px 0;
    color: var(--wf-text-muted);
  }
  .modal-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    border-top: 1px solid var(--wf-border);
    background: var(--wf-panel);
  }
  .foot-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .btn {
    background: var(--wf-active-tab);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 7px;
    padding: 6px 13px;
    font-size: 12px;
    cursor: pointer;
  }
  .btn.primary {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
  .btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
</style>
