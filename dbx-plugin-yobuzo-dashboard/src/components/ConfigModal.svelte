<script>
  import { t } from "../lib/i18n.svelte.js";

  let {
    open = false,
    configPath = "",
    rawYaml = "",
    saving = false,
    onClose,
    onSaveYaml,
    onSetPath,
  } = $props();

  let draftYaml = $state("");
  let draftPath = $state("");

  $effect(() => {
    if (open) {
      draftYaml = rawYaml;
      draftPath = configPath;
    }
  });
</script>

{#if open}
  <div class="modal-backdrop" role="presentation" onclick={onClose}>
    <div
      class="modal-card"
      role="dialog"
      aria-modal="true"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="modal-header">
        <h3>{t("cfgModalTitle")}</h3>
        <button class="btn btn-ghost btn-sm" onclick={onClose}>{t("cfgClose")}</button>
      </div>

      <div class="modal-body">
        <div class="path-row">
          <label class="field field-wide">
            <span>{t("cfgPathLabel")}</span>
            <div class="path-input-group">
              <input class="input" bind:value={draftPath} />
              <button
                class="btn btn-ghost btn-sm"
                onclick={() => onSetPath(draftPath)}
                disabled={saving}
              >
                {t("cfgSwitchPath")}
              </button>
              <button
                class="btn btn-ghost btn-sm"
                onclick={() => onSetPath("")}
                disabled={saving}
              >
                {t("cfgResetPath")}
              </button>
            </div>
          </label>
        </div>

        <label class="field">
          <span>{t("cfgContentLabel")}</span>
          <textarea class="yaml-editor" bind:value={draftYaml} spellcheck="false"></textarea>
        </label>
      </div>

      <div class="modal-footer">
        <button class="btn btn-ghost" onclick={onClose}>{t("cancel")}</button>
        <button
          class="btn btn-primary"
          onclick={() => onSaveYaml(draftYaml)}
          disabled={saving}
        >
          {saving ? t("saving") : t("cfgSaveBtn")}
        </button>
      </div>
    </div>
  </div>
{/if}
