<script>
  import JsonTreeView from "./JsonTreeView.svelte";
  import { formatBytes } from "../../lib/playground/highlight.js";

  let { store, onNotify, onAddToLocust, locustTaskCount = 0 } = $props();

  let activeTab = $state("pretty"); // pretty | raw | headers | extracted
  let expandSignal = $state(0);
  let collapseSignal = $state(0);

  let resp = $derived(store.lastResponse);
  let parsedJson = $derived.by(() => {
    if (!resp?.body) return null;
    try {
      return JSON.parse(resp.body);
    } catch {
      return null;
    }
  });
  let extractedEntries = $derived(Object.entries(store.lastExtracted || {}));
  let headerEntries = $derived(Object.entries(resp?.headers || {}));

  async function copyBody() {
    if (!resp?.body) return;
    try {
      await navigator.clipboard.writeText(resp.body);
      onNotify?.("レスポンス JSON をコピーしました", "success");
    } catch {
      onNotify?.("コピーに失敗しました", "error");
    }
  }
</script>

<div class="resp-pane">
  <div class="resp-head">
    <div class="resp-head-left">
      <strong class="resp-title">Response</strong>
      {#if resp}
        <span class="resp-status" class:ok={resp.status >= 200 && resp.status < 300} class:err={resp.status === 0 || resp.status >= 400}>
          {resp.status || "ERR"} {resp.statusText || ""}
        </span>
        <span class="resp-stat">{resp.elapsedMs ?? 0} ms</span>
        <span class="resp-stat">{formatBytes(resp.sizeBytes)}</span>
      {/if}
    </div>

    <div class="resp-head-right">
      <div class="resp-tabs">
        <button type="button" class:active={activeTab === "pretty"} onclick={() => (activeTab = "pretty")}>
          JSON
        </button>
        <button type="button" class:active={activeTab === "raw"} onclick={() => (activeTab = "raw")}>
          Raw
        </button>
        <button type="button" class:active={activeTab === "headers"} onclick={() => (activeTab = "headers")}>
          Headers{#if headerEntries.length > 0} ({headerEntries.length}){/if}
        </button>
        <button type="button" class:active={activeTab === "extracted"} onclick={() => (activeTab = "extracted")}>
          今回抽出{#if extractedEntries.length > 0} ({extractedEntries.length}){/if}
        </button>
      </div>
    </div>
  </div>

  <div class="resp-subtools">
    <button type="button" class="resp-btn" disabled={parsedJson === null} onclick={() => (expandSignal += 1)}>
      すべて展開
    </button>
    <button type="button" class="resp-btn" disabled={parsedJson === null} onclick={() => (collapseSignal += 1)}>
      すべて折畳
    </button>
    <button type="button" class="resp-btn" disabled={!resp?.body} onclick={copyBody}>
      JSON コピー
    </button>
    {#if resp && resp.status >= 200 && resp.status < 300 && onAddToLocust}
      <button
        type="button"
        class="resp-btn locust-add"
        onclick={() => onAddToLocust()}
        title="将本次成功请求加入 Locust 压测脚本"
      >
        + 加入 Locust{#if locustTaskCount > 0} ({locustTaskCount}){/if}
      </button>
    {/if}
  </div>

  <div class="resp-body-wrap">
    <div class="resp-body-card">
      {#if !resp}
        <div class="resp-empty">「送信」をクリックするとレスポンスが表示されます</div>
      {:else if resp.error}
        <div class="resp-err-box">⚠ {resp.error}</div>
      {:else if activeTab === "pretty"}
        {#if parsedJson !== null}
          <JsonTreeView
            value={parsedJson}
            {expandSignal}
            {collapseSignal}
            onPickValue={(k, v) => {
              store.setContextValue(k, v, "レスポンス手動抽出");
              onNotify?.(`コンテキスト変数へ保存しました: ${k}`, "success");
            }}
          />
        {:else}
          <pre class="resp-pre">{resp.body}</pre>
        {/if}
      {:else if activeTab === "raw"}
        <pre class="resp-pre">{resp.body}</pre>
      {:else if activeTab === "headers"}
        <table class="resp-kv">
          <tbody>
            {#each headerEntries as [k, v]}
              <tr><td class="k">{k}</td><td>{v}</td></tr>
            {/each}
          </tbody>
        </table>
      {:else if activeTab === "extracted"}
        {#if extractedEntries.length === 0}
          <div class="resp-empty">今回自動抽出された変数はありません（JSON タブで任意のフィールドにホバーして追加できます）。</div>
        {:else}
          <table class="resp-kv">
            <tbody>
              {#each extractedEntries as [k, v]}
                <tr><td class="k">{k}</td><td><code>{String(v)}</code></td></tr>
              {/each}
            </tbody>
          </table>
        {/if}
      {/if}
    </div>
  </div>
</div>

<style>
  .resp-pane {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
    overflow: hidden;
    background: var(--pg-solid, #ffffff);
  }

  .resp-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 0 16px;
    border-bottom: 1px solid var(--pg-border, #e2e8f0);
    flex-shrink: 0;
  }

  .resp-head-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .resp-title {
    font-size: 13px;
    font-weight: 800;
    color: var(--pg-text, #0f172a);
  }

  .resp-tabs {
    display: flex;
    gap: 4px;
  }
  .resp-tabs button {
    background: transparent;
    border: none;
    border-bottom: 2.5px solid transparent;
    padding: 9px 10px;
    font-size: 12px;
    font-weight: 600;
    color: var(--pg-muted, #64748b);
    cursor: pointer;
    transition: color 0.12s ease, border-color 0.12s ease;
  }
  .resp-tabs button:hover {
    color: var(--pg-text, #0f172a);
  }
  .resp-tabs button.active {
    color: #2563eb;
    border-bottom-color: #2563eb;
    font-weight: 700;
  }

  .resp-subtools {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    padding: 8px 16px 4px;
    flex-shrink: 0;
  }

  .resp-status {
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 700;
    background: var(--pg-panel, #f1f5f9);
  }
  .resp-status.ok {
    background: var(--pg-green-bg);
    color: var(--pg-green-fg);
  }
  .resp-status.err {
    background: var(--pg-red-bg);
    color: var(--pg-red-fg);
  }
  .resp-stat {
    font-size: 11.5px;
    color: var(--pg-muted, #64748b);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }

  .resp-btn {
    padding: 4px 10px;
    border-radius: 7px;
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text-soft, #334155);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .resp-btn:hover:not(:disabled) {
    border-color: #93c5fd;
    color: #2563eb;
  }
  .resp-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .resp-btn.locust-add {
    margin-left: auto;
    border-color: rgba(16, 185, 129, 0.45);
    background: rgba(16, 185, 129, 0.12);
    color: #10b981;
    font-weight: 600;
  }

  .resp-body-wrap {
    flex: 1;
    min-height: 0;
    padding: 6px 16px 14px;
    display: flex;
    flex-direction: column;
  }

  .resp-body-card {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 12px 14px;
    border-radius: 10px;
    border: 1px solid var(--pg-border, #e2e8f0);
    background: var(--pg-solid, #ffffff);
  }

  .resp-empty {
    font-size: 12.5px;
    color: var(--pg-muted, #64748b);
  }

  .resp-err-box {
    padding: 10px 12px;
    border-radius: 9px;
    border: 1px solid var(--pg-red-border);
    background: var(--pg-red-bg);
    color: var(--pg-red-fg);
    font-size: 12px;
  }

  .resp-pre {
    margin: 0;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
    line-height: 1.55;
    white-space: pre-wrap;
    word-break: break-all;
    color: var(--pg-text, #0f172a);
  }

  .resp-kv {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }
  .resp-kv td {
    padding: 6px 8px;
    border-bottom: 1px solid var(--pg-border, #e2e8f0);
    word-break: break-all;
  }
  .resp-kv td.k {
    width: 34%;
    font-weight: 700;
    color: var(--pg-muted, #64748b);
  }
</style>
