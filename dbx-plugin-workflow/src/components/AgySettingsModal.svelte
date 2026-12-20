<script>
  import { t } from "../i18n.svelte.js";

  let {
    settings = {},
    detectedCliPath = "",
    onSave,
    onClose,
  } = $props();

  let draft = $state({
    cliPath: settings?.cliPath || "",
    httpProxy: settings?.httpProxy || "",
    httpsProxy: settings?.httpsProxy || "",
    noProxy: settings?.noProxy || "",
    workspace: settings?.workspace || "",
    model: settings?.model || "",
    permissionMode: settings?.permissionMode || "",
    extraEnv: settings?.extraEnv || "",
  });
  let busy = $state(false);

  $effect(() => {
    draft = {
      cliPath: settings?.cliPath || "",
      httpProxy: settings?.httpProxy || "",
      httpsProxy: settings?.httpsProxy || "",
      noProxy: settings?.noProxy || "",
      workspace: settings?.workspace || "",
      model: settings?.model || "",
      permissionMode: settings?.permissionMode || "",
      extraEnv: settings?.extraEnv || "",
    };
  });

  function fillExampleProxy() {
    draft.httpProxy = "http://127.0.0.1:7897";
    draft.httpsProxy = "http://127.0.0.1:7897";
    draft.noProxy = "localhost,127.0.0.1,::1";
  }

  async function handleSave() {
    busy = true;
    try {
      await onSave?.({ ...draft });
      onClose?.();
    } finally {
      busy = false;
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
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>
        </div>
        <strong class="head-title">{t("agySetTitle")}</strong>
      </div>
      <button type="button" class="close-btn" onclick={onClose} title="Esc">×</button>
    </header>

    <div class="modal-body">
      <div class="section">
        <div class="section-head">
          <span>{t("agySetProxySection")}</span>
          <button type="button" class="btn sm" onclick={fillExampleProxy}>{t("agySetFillProxy")}</button>
        </div>
        <div class="grid2">
          <label class="field">
            <span>HTTP_PROXY</span>
            <input type="text" placeholder="http://127.0.0.1:7897" bind:value={draft.httpProxy} />
          </label>
          <label class="field">
            <span>HTTPS_PROXY</span>
            <input type="text" placeholder="http://127.0.0.1:7897" bind:value={draft.httpsProxy} />
          </label>
        </div>
        <label class="field">
          <span>NO_PROXY</span>
          <input type="text" placeholder="localhost,127.0.0.1,::1" bind:value={draft.noProxy} />
        </label>
      </div>

      <div class="section">
        <div class="section-head">
          <span>{t("agySetRuntimeSection")}</span>
        </div>
        <label class="field">
          <span>{t("agySetCliPath")}</span>
          <input
            type="text"
            placeholder={detectedCliPath || "agy.exe"}
            bind:value={draft.cliPath}
          />
          {#if detectedCliPath}
            <small class="hint">{t("agySetDetected", { path: detectedCliPath })}</small>
          {/if}
        </label>
        <div class="grid2">
          <label class="field">
            <span>{t("agySetWorkspace")}</span>
            <input type="text" placeholder="C:\path\to\workspace" bind:value={draft.workspace} />
          </label>
          <label class="field">
            <span>{t("agySetModel")}</span>
            <input type="text" placeholder="flash / pro / default" bind:value={draft.model} />
          </label>
        </div>
        <label class="field">
          <span>{t("agySetPermissionMode")}</span>
          <select bind:value={draft.permissionMode}>
            <option value="">{t("agyPermDefault")}</option>
            <option value="auto">{t("agyPermAuto")}</option>
            <option value="accept-edits">{t("agyPermAcceptEdits")}</option>
            <option value="skip-permissions">{t("agyPermSkip")}</option>
          </select>
          <small class="hint">{t("agySetPermissionHint")}</small>
        </label>
        <label class="field">
          <span>{t("agySetExtraEnv")}</span>
          <textarea
            rows="3"
            class="mono"
            placeholder="KEY=VALUE"
            bind:value={draft.extraEnv}
          ></textarea>
        </label>
      </div>
    </div>

    <footer class="modal-foot">
      <button type="button" class="btn" disabled={busy} onclick={onClose}>{t("gpCancelBtn")}</button>
      <button type="button" class="btn primary" disabled={busy} onclick={handleSave}>
        {busy ? t("gpSavingBtn") : t("agySetSaveBtn")}
      </button>
    </footer>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 225;
    background: rgba(0, 0, 0, 0.56);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }
  .modal-shell {
    width: min(620px, 94vw);
    max-height: 88vh;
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
  }
  .head-left {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .head-icon {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    background: rgba(16, 185, 129, 0.14);
    color: #10b981;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .head-title {
    font-size: 14px;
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
  .modal-body {
    padding: 14px 16px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    background: var(--wf-panel);
  }
  .section {
    background: var(--wf-card);
    border: 1px solid var(--wf-border);
    border-radius: 10px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12px;
    font-weight: 700;
    color: var(--wf-text);
  }
  .grid2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
  }
  .field span {
    color: var(--wf-text-muted);
  }
  .field input,
  .field select,
  .field textarea {
    background: var(--wf-bg);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 7px;
    padding: 6px 9px;
    font-size: 12px;
    outline: none;
  }
  .field input:focus,
  .field textarea:focus {
    border-color: #3b82f6;
  }
  .mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }
  .hint {
    font-size: 10.5px;
    color: var(--wf-muted);
  }
  .modal-foot {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--wf-border);
    background: var(--wf-panel);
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
  .btn.sm {
    padding: 3px 8px;
    font-size: 11px;
  }
  .btn.primary {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
</style>
