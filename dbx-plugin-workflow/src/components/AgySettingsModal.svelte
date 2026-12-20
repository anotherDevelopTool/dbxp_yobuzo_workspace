<script>
  import { t } from "../i18n.svelte.js";

  let {
    settings = {},
    detectedCliPath = "",
    onSave,
    onClose,
  } = $props();

  const MODEL_GROUPS = [
    {
      label: "Gemini (Helium / Neon / Carbon / Hydrogen)",
      options: [
        { value: "gemini-helium-medium", label: "Gemini Helium (Medium) · 推荐默认" },
        { value: "gemini-helium-high", label: "Gemini Helium (High)" },
        { value: "gemini-helium-low", label: "Gemini Helium (Low)" },
        { value: "gemini-helium-xhigh", label: "Gemini Helium (XHigh)" },
        { value: "gemini-4-neon-medium", label: "Gemini Neon (Medium)" },
        { value: "gemini-4-neon-high", label: "Gemini Neon (High)" },
        { value: "gemini-4-neon-low", label: "Gemini Neon (Low)" },
        { value: "gemini-4-neon-xhigh", label: "Gemini Neon (XHigh)" },
        { value: "gemini-4-carbon-medium", label: "Gemini Carbon (Medium)" },
        { value: "gemini-4-carbon-high", label: "Gemini Carbon (High)" },
        { value: "gemini-4-carbon-low", label: "Gemini Carbon (Low)" },
        { value: "gemini-4-hydrogen-medium", label: "Gemini Hydrogen (Medium)" },
        { value: "gemini-4-hydrogen-high", label: "Gemini Hydrogen (High)" },
        { value: "gemini-4-hydrogen-low", label: "Gemini Hydrogen (Low)" },
        { value: "gemini-4-hydrogen-xhigh", label: "Gemini Hydrogen (XHigh)" },
      ],
    },
    {
      label: "Orchestrator",
      options: [
        { value: "gemini-pro-orchestrator-neon", label: "Orchestrator (Neon)" },
        { value: "gemini-pro-orchestrator", label: "Orchestrator (Carbon)" },
      ],
    },
    {
      label: "Claude (第三方额度)",
      options: [
        { value: "claude-sonnet-5-5-medium", label: "Claude Sonnet 5.5 (Medium)" },
        { value: "claude-sonnet-5-5-high", label: "Claude Sonnet 5.5 (High)" },
        { value: "claude-sonnet-5-5-low", label: "Claude Sonnet 5.5 (Low)" },
        { value: "claude-opus-5-5-medium", label: "Claude Opus 5.5 (Medium)" },
        { value: "claude-opus-5-5-high", label: "Claude Opus 5.5 (High)" },
        { value: "claude-opus-5-5-low", label: "Claude Opus 5.5 (Low)" },
      ],
    },
  ];

  const ALL_PRESET_MODELS = new Set([
    "",
    ...MODEL_GROUPS.flatMap((g) => g.options.map((o) => o.value)),
  ]);
  const DEFAULT_MODEL = "gemini-helium-medium";

  let draft = $state({
    cliPath: settings?.cliPath || "",
    httpProxy: settings?.httpProxy || "",
    httpsProxy: settings?.httpsProxy || "",
    noProxy: settings?.noProxy || "",
    workspace: settings?.workspace || "",
    model: settings?.model || DEFAULT_MODEL,
    permissionMode: settings?.permissionMode || "",
    extraEnv: settings?.extraEnv || "",
  });
  let customModelMode = $state(
    Boolean(settings?.model) && !ALL_PRESET_MODELS.has(settings.model),
  );
  let busy = $state(false);

  $effect(() => {
    const nextModel = settings?.model || DEFAULT_MODEL;
    draft = {
      cliPath: settings?.cliPath || "",
      httpProxy: settings?.httpProxy || "",
      httpsProxy: settings?.httpsProxy || "",
      noProxy: settings?.noProxy || "",
      workspace: settings?.workspace || "",
      model: nextModel,
      permissionMode: settings?.permissionMode || "",
      extraEnv: settings?.extraEnv || "",
    };
    customModelMode = Boolean(nextModel) && !ALL_PRESET_MODELS.has(nextModel);
  });

  function handleModelSelect(e) {
    const val = e.currentTarget.value;
    if (val === "__custom__") {
      customModelMode = true;
    } else {
      customModelMode = false;
      draft.model = val;
    }
  }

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
            <select
              value={customModelMode ? "__custom__" : draft.model}
              onchange={handleModelSelect}
            >
              {#each MODEL_GROUPS as group}
                <optgroup label={group.label}>
                  {#each group.options as opt}
                    <option value={opt.value}>{opt.label}</option>
                  {/each}
                </optgroup>
              {/each}
              <option value="">CLI 默认（不传 --model）</option>
              <option value="__custom__">手动输入自定义模型 ID…</option>
            </select>
            {#if customModelMode}
              <input
                type="text"
                class="mono"
                placeholder="例如：gemini-helium-medium"
                bind:value={draft.model}
              />
            {/if}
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
    background: var(--wf-glass-backdrop, rgba(4, 7, 14, 0.42));
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }
  .modal-shell {
    width: min(620px, 94vw);
    max-height: 88vh;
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
    background: transparent;
  }
  .section {
    background: var(--wf-glass-card);
    border: 1px solid var(--wf-glass-border);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.14);
    border-radius: 16px;
    padding: 13px;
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
    border-top: 1px solid var(--wf-glass-border);
    background: transparent;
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
