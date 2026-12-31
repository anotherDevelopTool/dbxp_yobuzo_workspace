<script>
  import { onMount } from "svelte";

  let { invokeFn, onRegenerated, onClose } = $props();

  const PATH_FIELDS = [
    { key: "serverRoot", label: "YOBUZO_SERVER" },
    { key: "plusRoot", label: "YOBUZO_PLUS" },
    { key: "appRoot", label: "YOBUZO_APP" },
    { key: "adminRoot", label: "YOBUZO_ADMIN" },
    { key: "deskRoot", label: "YOBUZO_DESK" },
    { key: "userRoot", label: "YOBUZO_USER" },
    { key: "awsRoot", label: "YOBUZO_AWS (Lambda/Glue)" },
    { key: "sfRoot", label: "888-itforce-office (SF)" },
  ];

  let scriptPath = $state("");
  let defaultScriptPath = $state("");
  let paths = $state({});
  let defaultPaths = $state({});
  let running = $state(false);
  let error = $state("");
  let result = $state(null);

  let showAdded = $state(false);
  let showChanged = $state(false);
  let showRemoved = $state(false);

  onMount(async () => {
    try {
      const res = await invokeFn("dashboard/playground/paths/get");
      scriptPath = res?.scriptPath || "";
      defaultScriptPath = res?.defaultScriptPath || "";
      paths = { ...(res?.paths || {}) };
      defaultPaths = { ...(res?.defaultPaths || {}) };
    } catch (e) {
      error = String(e?.message || e);
    }
  });

  function resetToDefault() {
    scriptPath = defaultScriptPath;
    paths = { ...defaultPaths };
  }

  async function runRegenerate() {
    if (running) return;
    running = true;
    error = "";
    result = null;
    showAdded = false;
    showChanged = false;
    showRemoved = false;
    try {
      const res = await invokeFn("dashboard/playground/regenerate", {
        scriptPath: scriptPath.trim(),
        paths: { ...paths },
        saveToConfig: true,
      });
      const parsedCatalog =
        typeof res?.catalogJson === "string"
          ? JSON.parse(res.catalogJson)
          : res?.catalog;
      const hydrated = parsedCatalog ? { ...res, catalog: parsedCatalog } : res;
      result = hydrated;
      if (hydrated?.catalog) {
        onRegenerated?.(hydrated);
      }
    } catch (e) {
      error = String(e?.message || e);
    } finally {
      running = false;
    }
  }

  function formatDiffItem(item) {
    if (typeof item === "string") return item;
    if (item && typeof item === "object") {
      const m = item.method ? `${item.method} ` : "";
      const p = item.path || item.id || JSON.stringify(item);
      return `${m}${p}`;
    }
    return String(item ?? "");
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && !running && onClose?.()} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="rg-backdrop" onclick={() => !running && onClose?.()} role="dialog" aria-modal="true" tabindex="-1">
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="rg-modal" onclick={(e) => e.stopPropagation()}>
    <header class="rg-head">
      <strong>カタログ再生成・スキャン対象パス</strong>
      <button type="button" class="rg-x" disabled={running} onclick={onClose} aria-label="閉じる">×</button>
    </header>

    <div class="rg-body">
      <p class="rg-hint">
        実行するスキャンスクリプトと各プロジェクトのスキャン対象フォルダを指定して再生成できます（空欄の場合は既定値を使用）。設定は保存されます。
      </p>

      <label class="rg-row">
        <span class="rg-label plain">スキャンスクリプト</span>
        <input type="text" class="rg-input" bind:value={scriptPath} placeholder={defaultScriptPath} />
      </label>

      <div class="rg-divider"></div>

      <div class="rg-rows">
        {#each PATH_FIELDS as f (f.key)}
          <label class="rg-row">
            <span class="rg-label mono-lbl">{f.label}</span>
            <input type="text" class="rg-input" bind:value={paths[f.key]} placeholder={defaultPaths[f.key] || ""} />
          </label>
        {/each}
      </div>

      {#if error}
        <div class="rg-err">⚠ {error}</div>
      {/if}

      {#if result}
        {@const total = result.stats?.totalRoutes ?? result.catalog?.routes?.length ?? 0}
        {@const added = Array.isArray(result.diff?.added) ? result.diff.added : []}
        {@const changed = Array.isArray(result.diff?.changed) ? result.diff.changed : []}
        {@const removed = Array.isArray(result.diff?.removed) ? result.diff.removed : []}
        <div class="rg-result">
          <div class="rg-res-top">
            <strong class="rg-res-title">再生成完了（{result.elapsedMs}ms）</strong>
            {#if result.catalog?.meta?.generatedAt}
              <span class="rg-res-time">{result.catalog.meta.generatedAt}</span>
            {/if}
          </div>

          <div class="rg-res-script">Script: {result.usedScript}</div>

          <div class="rg-stat-grid">
            <div class="rg-stat-card">
              <div class="rg-stat-num blue">{total}</div>
              <div class="rg-stat-lbl">合計 API</div>
            </div>
            <div class="rg-stat-card">
              <div class="rg-stat-num green">+{added.length}</div>
              <div class="rg-stat-lbl">追加</div>
            </div>
            <div class="rg-stat-card">
              <div class="rg-stat-num amber">~{changed.length}</div>
              <div class="rg-stat-lbl">更新</div>
            </div>
            <div class="rg-stat-card">
              <div class="rg-stat-num red">-{removed.length}</div>
              <div class="rg-stat-lbl">削除</div>
            </div>
          </div>

          {#if added.length > 0}
            <div class="rg-diff-sec">
              <button type="button" class="rg-diff-toggle green" onclick={() => (showAdded = !showAdded)}>
                <span>{showAdded ? "▾" : "▸"} 追加された API（{added.length} 件）</span>
              </button>
              {#if showAdded}
                <ul class="rg-diff-list">
                  {#each added as item}
                    <li>{formatDiffItem(item)}</li>
                  {/each}
                </ul>
              {/if}
            </div>
          {/if}

          {#if changed.length > 0}
            <div class="rg-diff-sec">
              <button type="button" class="rg-diff-toggle amber" onclick={() => (showChanged = !showChanged)}>
                <span>{showChanged ? "▾" : "▸"} 更新された API（{changed.length} 件）</span>
              </button>
              {#if showChanged}
                <ul class="rg-diff-list">
                  {#each changed as item}
                    <li>{formatDiffItem(item)}</li>
                  {/each}
                </ul>
              {/if}
            </div>
          {/if}

          {#if removed.length > 0}
            <div class="rg-diff-sec">
              <button type="button" class="rg-diff-toggle red" onclick={() => (showRemoved = !showRemoved)}>
                <span>{showRemoved ? "▾" : "▸"} 削除された API（{removed.length} 件）</span>
              </button>
              {#if showRemoved}
                <ul class="rg-diff-list">
                  {#each removed as item}
                    <li>{formatDiffItem(item)}</li>
                  {/each}
                </ul>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <footer class="rg-foot">
      <button type="button" class="rg-btn outline" disabled={running} onclick={resetToDefault}>
        既定パスに戻す
      </button>
      <div class="rg-foot-right">
        <button type="button" class="rg-btn ghost" disabled={running} onclick={onClose}>閉じる</button>
        <button type="button" class="rg-btn primary" disabled={running} onclick={runRegenerate}>
          {running ? "再生成中..." : "再生成を実行"}
        </button>
      </div>
    </footer>
  </div>
</div>

<style>
  .rg-backdrop {
    position: fixed;
    inset: 0;
    z-index: 200;
    background: rgba(15, 23, 42, 0.42);
    backdrop-filter: blur(2px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }

  .rg-modal {
    width: min(760px, 94vw);
    max-height: 90vh;
    border-radius: 16px;
    border: 1px solid var(--pg-border);
    background: var(--pg-solid);
    color: var(--pg-text);
    box-shadow: var(--pg-shadow-pop);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .rg-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 15px 22px;
    border-bottom: 1px solid var(--pg-border);
    font-size: 15px;
    font-weight: 800;
    color: var(--pg-text);
  }

  .rg-x {
    background: transparent;
    border: none;
    color: var(--pg-muted);
    font-size: 20px;
    line-height: 1;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 6px;
  }
  .rg-x:hover {
    background: var(--pg-panel);
    color: var(--pg-text);
  }

  .rg-body {
    padding: 16px 22px 18px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .rg-hint {
    margin: 0;
    font-size: 12.5px;
    color: var(--pg-muted);
    line-height: 1.55;
  }

  .rg-divider {
    height: 1px;
    background: var(--pg-border);
    margin: 2px 0;
  }

  .rg-rows {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .rg-row {
    display: grid;
    grid-template-columns: 185px minmax(0, 1fr);
    align-items: center;
    gap: 12px;
  }

  .rg-label {
    font-size: 12px;
    color: var(--pg-text-soft);
  }
  .rg-label.plain {
    font-weight: 600;
    font-size: 12.5px;
  }
  .rg-label.mono-lbl {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-weight: 700;
    font-size: 11.5px;
    color: var(--pg-text-soft);
  }

  .rg-input {
    width: 100%;
    height: 34px;
    padding: 0 11px;
    border-radius: 8px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
    box-sizing: border-box;
    transition: border-color 0.12s ease, box-shadow 0.12s ease;
  }
  .rg-input:focus {
    outline: none;
    border-color: #3b82f6;
    box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.14);
  }

  .rg-err {
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--pg-red-bg);
    border: 1px solid var(--pg-red-border);
    color: var(--pg-red-fg);
    font-size: 12px;
    line-height: 1.5;
    word-break: break-word;
  }

  /* Result Card */
  .rg-result {
    margin-top: 4px;
    padding: 14px 16px;
    border-radius: 12px;
    border: 1px solid var(--pg-accent-border);
    background: var(--pg-accent-soft);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .rg-res-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .rg-res-title {
    font-size: 13.5px;
    font-weight: 800;
    color: var(--pg-text);
  }

  .rg-res-time {
    font-size: 12px;
    color: var(--pg-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }

  .rg-res-script {
    font-size: 11.5px;
    color: var(--pg-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    word-break: break-all;
  }

  .rg-stat-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
  }

  .rg-stat-card {
    background: var(--pg-solid);
    border: 1px solid var(--pg-border);
    border-radius: 10px;
    padding: 10px 8px;
    text-align: center;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .rg-stat-num {
    font-size: 19px;
    font-weight: 800;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    line-height: 1.2;
  }
  .rg-stat-num.blue { color: var(--pg-accent-fg); }
  .rg-stat-num.green { color: var(--pg-green-fg); }
  .rg-stat-num.amber { color: var(--pg-amber-fg); }
  .rg-stat-num.red { color: var(--pg-red-fg); }

  .rg-stat-lbl {
    font-size: 11px;
    font-weight: 600;
    color: var(--pg-muted);
  }

  .rg-diff-sec {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .rg-diff-toggle {
    align-self: flex-start;
    border: none;
    background: transparent;
    padding: 2px 0;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
  }
  .rg-diff-toggle.green { color: var(--pg-green-fg); }
  .rg-diff-toggle.amber { color: var(--pg-amber-fg); }
  .rg-diff-toggle.red { color: var(--pg-red-fg); }

  .rg-diff-list {
    margin: 0;
    padding: 8px 12px 8px 24px;
    background: var(--pg-solid);
    border: 1px solid var(--pg-border);
    border-radius: 8px;
    max-height: 150px;
    overflow-y: auto;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11.5px;
    color: var(--pg-text-soft);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .rg-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 13px 22px;
    border-top: 1px solid var(--pg-border);
    background: var(--pg-solid);
  }

  .rg-foot-right {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .rg-btn {
    height: 36px;
    padding: 0 15px;
    border-radius: 9px;
    font-size: 12.5px;
    font-weight: 700;
    cursor: pointer;
    transition: all 0.12s ease;
  }
  .rg-btn.outline {
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text-soft);
  }
  .rg-btn.outline:hover {
    background: var(--pg-panel);
    border-color: var(--pg-accent-border);
  }
  .rg-btn.ghost {
    border: none;
    background: transparent;
    color: var(--pg-text-soft);
  }
  .rg-btn.ghost:hover {
    background: var(--pg-panel);
  }
  .rg-btn.primary {
    border: 1px solid #2563eb;
    background: #2563eb;
    color: #ffffff;
    box-shadow: 0 2px 8px rgba(37, 99, 235, 0.28);
  }
  .rg-btn.primary:hover {
    background: #1d4ed8;
  }
  .rg-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
</style>
