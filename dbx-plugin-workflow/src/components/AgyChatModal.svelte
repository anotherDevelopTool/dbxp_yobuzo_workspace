<script>
  import { tick } from "svelte";
  import { renderMarkdown } from "../markdown.js";
  import { t } from "../i18n.svelte.js";

  let {
    session = null,
    sending = false,
    onSend,
    onStop,
    onClose,
  } = $props();

  let inputText = $state("");
  let scrollEl = $state(null);

  let messages = $derived(session?.messages || []);
  let status = $derived(session?.status || "running");
  let isActive = $derived(status === "running" || status === "waiting_input");

  let lastMsgLen = $derived(messages.length > 0 ? (messages[messages.length - 1]?.text?.length || 0) : 0);

  $effect(() => {
    const _len = messages.length;
    const _chars = lastMsgLen;
    tick().then(() => {
      if (scrollEl) {
        scrollEl.scrollTop = scrollEl.scrollHeight;
      }
    });
  });

  async function submit() {
    const txt = inputText.trim();
    if (!txt || sending) return;
    inputText = "";
    await onSend?.(session.sessionId, txt);
  }

  function handleKeydown(e) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      submit();
    }
  }

  function statusLabel(st) {
    switch (st) {
      case "running":
        return t("agyStatusRunning");
      case "waiting_input":
        return t("agyStatusWaiting");
      case "completed":
        return t("agyStatusCompleted");
      case "stopped":
        return t("agyStatusStopped");
      case "failed":
        return t("agyStatusFailed");
      default:
        return st;
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onClose?.();
  }}
/>

<div class="modal-backdrop" onclick={onClose} role="dialog" aria-modal="true" tabindex="-1">
  <div class="chat-shell" onclick={(e) => e.stopPropagation()} role="presentation">
    <header class="chat-head">
      <div class="head-left">
        <div class="head-icon" class:waiting={status === "waiting_input"}>
          <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>
        </div>
        <div class="head-meta">
          <strong class="head-title">{session?.workflowName || "Antigravity"}</strong>
          <div class="head-sub">
            <code>{session?.sessionId}</code>
            <span class="st-pill {status}">{statusLabel(status)}</span>
          </div>
        </div>
      </div>
      <div class="head-right">
        {#if isActive}
          <button type="button" class="btn danger sm" onclick={() => onStop?.(session.sessionId)}>
            {t("agyStopBtn")}
          </button>
        {/if}
        <button type="button" class="close-btn" onclick={onClose} title="Esc">×</button>
      </div>
    </header>

    <div class="chat-body" bind:this={scrollEl}>
      {#each messages as msg (msg.id)}
        {#if msg.role === "tool"}
          <div class="msg-tool">{msg.text}</div>
        {:else if msg.role === "system"}
          <div class="msg-system">{msg.text}</div>
        {:else if msg.role === "user"}
          <div class="msg-row user">
            <div class="bubble user">
              <pre class="user-pre">{msg.text}</pre>
            </div>
          </div>
        {:else}
          <div class="msg-row assistant">
            <div class="bubble assistant md-preview">
              {@html renderMarkdown(msg.text)}
            </div>
          </div>
        {/if}
      {:else}
        <div class="empty-hint">{t("agyEmptyChat")}</div>
      {/each}

      {#if status === "running"}
        <div class="typing-hint">
          <span class="pulse-dot"></span>
          {t("agyThinking")}
        </div>
      {/if}
    </div>

    <footer class="chat-foot">
      {#if status === "waiting_input"}
        <div class="wait-banner">{t("agyWaitBanner")}</div>
      {/if}
      <div class="input-row">
        <textarea
          rows="2"
          placeholder={t("agyInputPlaceholder")}
          bind:value={inputText}
          onkeydown={handleKeydown}
          disabled={sending}
        ></textarea>
        <button type="button" class="btn primary send-btn" disabled={sending || !inputText.trim()} onclick={submit}>
          {t("agySendBtn")}
        </button>
      </div>
    </footer>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 235;
    background: rgba(0, 0, 0, 0.56);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 18px;
  }
  .chat-shell {
    width: min(860px, 94vw);
    height: min(740px, 88vh);
    background: var(--wf-topbar, #161a22);
    color: var(--wf-text, #e5e7eb);
    border: 1px solid var(--wf-border-strong, #374151);
    border-radius: 14px;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.5);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .chat-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 11px 16px;
    border-bottom: 1px solid var(--wf-border);
    gap: 10px;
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
    border-radius: 9px;
    background: rgba(59, 130, 246, 0.16);
    color: #60a5fa;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .head-icon.waiting {
    background: rgba(245, 158, 11, 0.2);
    color: #f59e0b;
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
  .head-sub {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--wf-muted);
    margin-top: 2px;
  }
  .st-pill {
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    background: var(--wf-active-tab);
  }
  .st-pill.running {
    background: rgba(59, 130, 246, 0.2);
    color: #60a5fa;
  }
  .st-pill.completed {
    background: rgba(16, 185, 129, 0.2);
    color: #34d399;
  }
  .st-pill.waiting_input {
    background: rgba(245, 158, 11, 0.22);
    color: #fbbf24;
  }
  .st-pill.failed {
    background: rgba(239, 68, 68, 0.2);
    color: #f87171;
  }
  .st-pill.stopped {
    color: var(--wf-muted);
  }
  .head-right {
    display: flex;
    align-items: center;
    gap: 8px;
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
  .chat-body {
    flex: 1;
    overflow-y: auto;
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--wf-bg);
  }
  .msg-row {
    display: flex;
  }
  .msg-row.user {
    justify-content: flex-end;
  }
  .msg-row.assistant {
    justify-content: flex-start;
  }
  .bubble {
    max-width: 82%;
    border-radius: 12px;
    padding: 9px 13px;
    font-size: 12.5px;
    line-height: 1.55;
  }
  .bubble.user {
    background: rgba(37, 99, 235, 0.22);
    border: 1px solid rgba(59, 130, 246, 0.45);
    color: var(--wf-text);
  }
  .user-pre {
    margin: 0;
    font-family: inherit;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .bubble.assistant {
    background: var(--wf-card);
    border: 1px solid var(--wf-border-strong);
    color: var(--wf-text);
  }
  .msg-tool {
    align-self: flex-start;
    font-size: 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    color: #a78bfa;
    background: rgba(167, 139, 250, 0.1);
    border: 1px solid rgba(167, 139, 250, 0.25);
    padding: 2px 8px;
    border-radius: 6px;
  }
  .msg-system {
    align-self: center;
    font-size: 11px;
    color: var(--wf-muted);
    background: var(--wf-panel);
    border: 1px solid var(--wf-border);
    padding: 3px 10px;
    border-radius: 999px;
    max-width: 90%;
    word-break: break-word;
  }
  .md-preview :global(p) {
    margin: 4px 0;
  }
  .md-preview :global(h1),
  .md-preview :global(h2),
  .md-preview :global(h3) {
    margin: 8px 0 4px;
    font-size: 13.5px;
  }
  .md-preview :global(pre) {
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    border-radius: 6px;
    padding: 8px;
    overflow-x: auto;
    margin: 6px 0;
  }
  .md-preview :global(code) {
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    padding: 1px 4px;
    border-radius: 4px;
    font-size: 11.5px;
  }
  .md-preview :global(.md-table-wrap) {
    overflow-x: auto;
    margin: 6px 0;
  }
  .md-preview :global(table) {
    border-collapse: collapse;
    font-size: 12px;
    width: 100%;
  }
  .md-preview :global(th),
  .md-preview :global(td) {
    border: 1px solid var(--wf-border-strong);
    padding: 4px 8px;
  }
  .typing-hint {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 11.5px;
    color: var(--wf-muted);
  }
  .pulse-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #3b82f6;
    animation: pulse 1.2s infinite ease-in-out;
  }
  @keyframes pulse {
    0%, 100% { opacity: 0.35; transform: scale(0.9); }
    50% { opacity: 1; transform: scale(1.15); }
  }
  .chat-foot {
    padding: 10px 14px;
    border-top: 1px solid var(--wf-border);
    background: var(--wf-panel);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .wait-banner {
    font-size: 11.5px;
    font-weight: 600;
    color: #f59e0b;
  }
  .input-row {
    display: flex;
    gap: 8px;
    align-items: flex-end;
  }
  .input-row textarea {
    flex: 1;
    resize: none;
    background: var(--wf-bg);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 8px;
    padding: 7px 10px;
    font-size: 12.5px;
    font-family: inherit;
    outline: none;
  }
  .input-row textarea:focus {
    border-color: #3b82f6;
  }
  .send-btn {
    height: 44px;
    padding: 0 18px;
  }
  .btn {
    background: var(--wf-active-tab);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 7px;
    padding: 5px 12px;
    font-size: 12px;
    cursor: pointer;
  }
  .btn.sm {
    padding: 4px 10px;
    font-size: 11.5px;
  }
  .btn.primary {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
  .btn.danger {
    background: #dc2626;
    border-color: #dc2626;
    color: #fff;
  }
  .btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
  .empty-hint {
    color: var(--wf-muted);
    font-size: 12px;
    text-align: center;
    margin-top: 24px;
  }
</style>
