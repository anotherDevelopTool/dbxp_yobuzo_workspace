<script>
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
        <h3>外部 YAML 配置与 Layout 定制</h3>
        <button class="btn btn-ghost btn-sm" onclick={onClose}>关闭</button>
      </div>

      <div class="modal-body">
        <div class="path-row">
          <label class="field field-wide">
            <span>当前配置文件路径（可指定外部任意 .yaml 文件路径）</span>
            <div class="path-input-group">
              <input class="input" bind:value={draftPath} />
              <button
                class="btn btn-ghost btn-sm"
                onclick={() => onSetPath(draftPath)}
                disabled={saving}
              >
                切换路径
              </button>
              <button
                class="btn btn-ghost btn-sm"
                onclick={() => onSetPath("")}
                disabled={saving}
                title="恢复默认配置文件路径"
              >
                恢复默认
              </button>
            </div>
          </label>
        </div>

        <label class="field">
          <span>YAML 内容（修改 <code>layout</code> 可实时调整模块顺序、列宽 <code>colSpan</code> 与显示隐藏）</span>
          <textarea class="yaml-editor" bind:value={draftYaml} spellcheck="false"></textarea>
        </label>
      </div>

      <div class="modal-footer">
        <button class="btn btn-ghost" onclick={onClose}>取消</button>
        <button
          class="btn btn-primary"
          onclick={() => onSaveYaml(draftYaml)}
          disabled={saving}
        >
          {saving ? "保存中..." : "校验并保存 YAML"}
        </button>
      </div>
    </div>
  </div>
{/if}
