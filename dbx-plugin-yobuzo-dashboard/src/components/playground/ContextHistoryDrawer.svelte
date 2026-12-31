<script>
  import { getMethodColor } from "../../lib/playground/icons.js";

  let { store, onClose, onNotify } = $props();

  let tab = $state("context"); // context | history
  let newKey = $state("");
  let newVal = $state("");

  let ctxEntries = $derived(Object.entries(store.activeContext || {}));
  let scopeLabel = $derived.by(() => {
    const appShort = String(store.activeScope || "GLOBAL").replace(/^YOBUZO_/, "");
    return `${appShort} · ${store.envId || "local"}`;
  });

  function addCtx() {
    if (!newKey.trim()) return;
    store.setContextValue(newKey.trim(), newVal, "手動");
    newKey = "";
    newVal = "";
  }
</script>

<aside class="pg-drawer">
  <header class="pg-drawer-tabs">
    <button type="button" class:active={tab === "context"} onclick={() => (tab = "context")}>
      コンテキスト変数
    </button>
    <button type="button" class:active={tab === "history"} onclick={() => (tab = "history")}>
      送信履歴{#if store.history.length > 0} ({store.history.length}){/if}
    </button>
  </header>

  {#if tab === "context"}
    <div class="pg-drawer-body">
      <div class="pg-scope-bar">
        <span class="pg-scope-txt">スコープ: <strong>{scopeLabel}</strong></span>
        <button type="button" class="pg-clear-btn" onclick={() => store.clearContextScope()}>クリア</button>
      </div>

      <div class="pg-add-row">
        <input type="text" placeholder="変数名 (例: orderId)" bind:value={newKey} />
        <input
          type="text"
          placeholder="値"
          bind:value={newVal}
          onkeydown={(e) => e.key === "Enter" && addCtx()}
        />
      </div>

      <div class="pg-ctx-list">
        {#each ctxEntries as [k, v] (k)}
          {@const src = store.activeContextMeta?.[k]}
          <div class="pg-ctx-card">
            <div class="pg-ctx-top">
              <span class="pg-ctx-k">{k}</span>
              <button type="button" class="pg-ctx-del" onclick={() => store.deleteContextKey(k)}>削除</button>
            </div>
            <div class="pg-ctx-v">{String(v)}</div>
            {#if src}
              <div class="pg-ctx-src">抽出元: {src}</div>
            {/if}
          </div>
        {:else}
          <div class="pg-muted-empty">
            コンテキスト変数はまだありません。ログインや一覧取得 API を実行すると自動で抽出されます。
          </div>
        {/each}
      </div>

      {#if store.listCandidates.length > 0}
        <div class="pg-cand-sec">
          <div class="pg-cand-head">一覧からの候補レコード（クリックで適用）</div>
          {#each store.listCandidates as cand, idx}
            <button
              type="button"
              class="pg-cand-card"
              onclick={() => {
                store.applyCandidateToContext(cand);
                onNotify?.(`候補 #${idx + 1} をコンテキスト変数へ反映しました`, "success");
              }}
            >
              {Object.entries(cand).slice(0, 3).map(([k, v]) => `${k}: ${v}`).join(" · ")}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {:else}
    <div class="pg-drawer-body">
      <div class="pg-scope-bar">
        <span class="pg-scope-txt">最近の送信履歴</span>
        {#if store.history.length > 0}
          <button type="button" class="pg-clear-btn" onclick={() => store.clearHistory()}>クリア</button>
        {/if}
      </div>
      <div class="pg-hist-list">
        {#each store.history as h (h.id)}
          <button
            type="button"
            class="pg-hist-card"
            onclick={() => {
              store.replayHistory(h);
              onNotify?.("履歴のリクエストを復元しました", "info");
            }}
          >
            <div class="pg-hist-top">
              <span class="pg-hist-m" style:color={getMethodColor(h.method)}>{h.method}</span>
              <span class="pg-hist-st" class:ok={h.status >= 200 && h.status < 300} class:err={h.status === 0 || h.status >= 400}>
                {h.status || "ERR"} · {h.elapsedMs}ms
              </span>
            </div>
            <div class="pg-hist-url">{h.url}</div>
            <div class="pg-hist-time">{new Date(h.timestamp).toLocaleTimeString()}</div>
          </button>
        {:else}
          <div class="pg-muted-empty">送信履歴はまだありません。</div>
        {/each}
      </div>
    </div>
  {/if}
</aside>

<style>
  .pg-drawer {
    width: 312px;
    min-width: 260px;
    border-left: 1px solid var(--pg-divider, #cbd5e1);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex-shrink: 0;
  }

  .pg-drawer-tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    border-bottom: 1px solid var(--pg-border, #e2e8f0);
    background: var(--pg-solid, #ffffff);
    flex-shrink: 0;
  }

  .pg-drawer-tabs button {
    border: none;
    border-bottom: 2.5px solid transparent;
    background: transparent;
    padding: 10px 8px;
    font-size: 12px;
    font-weight: 700;
    color: var(--pg-muted, #64748b);
    cursor: pointer;
    transition: color 0.12s ease, border-color 0.12s ease;
  }
  .pg-drawer-tabs button:hover {
    color: var(--pg-text, #0f172a);
  }
  .pg-drawer-tabs button.active {
    color: #2563eb;
    border-bottom-color: #2563eb;
  }

  .pg-drawer-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--pg-bg-soft, #f8fafc);
  }

  .pg-scope-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .pg-scope-txt {
    font-size: 11.5px;
    color: var(--pg-muted, #64748b);
  }
  .pg-scope-txt strong {
    color: var(--pg-text, #334155);
  }

  .pg-clear-btn {
    padding: 3px 9px;
    border-radius: 7px;
    border: 1px solid var(--pg-red-border);
    background: var(--pg-red-bg);
    color: var(--pg-red-fg);
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
  }
  .pg-clear-btn:hover {
    filter: brightness(1.06);
  }

  .pg-add-row {
    display: grid;
    grid-template-columns: 1.25fr 1fr;
    gap: 6px;
  }
  .pg-add-row input {
    height: 30px;
    padding: 0 9px;
    border-radius: 8px;
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    font-size: 11.5px;
    min-width: 0;
  }
  .pg-add-row input:focus {
    outline: none;
    border-color: #3b82f6;
    box-shadow: 0 0 0 2px rgba(59, 130, 246, 0.12);
  }

  .pg-ctx-list,
  .pg-hist-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .pg-ctx-card {
    background: var(--pg-solid, #ffffff);
    border: 1px solid var(--pg-border, #e2e8f0);
    border-radius: 10px;
    padding: 9px 11px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    box-shadow: 0 1px 2px rgba(15, 23, 42, 0.04);
  }

  .pg-ctx-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .pg-ctx-k {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
    font-weight: 700;
    color: var(--pg-accent-fg);
    word-break: break-all;
  }

  .pg-ctx-del {
    padding: 2px 7px;
    border-radius: 6px;
    border: 1px solid var(--pg-red-border);
    background: var(--pg-red-bg);
    color: var(--pg-red-fg);
    font-size: 10.5px;
    font-weight: 700;
    cursor: pointer;
    flex-shrink: 0;
  }
  .pg-ctx-del:hover {
    filter: brightness(1.06);
  }

  .pg-ctx-v {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11.5px;
    color: var(--pg-text, #0f172a);
    line-height: 1.45;
    word-break: break-all;
    max-height: 140px;
    overflow-y: auto;
  }

  .pg-ctx-src {
    font-size: 10.5px;
    color: var(--pg-muted, #64748b);
  }

  .pg-cand-sec {
    margin-top: 4px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .pg-cand-head {
    font-size: 11px;
    font-weight: 700;
    color: var(--pg-muted, #64748b);
  }
  .pg-cand-card {
    text-align: left;
    padding: 7px 9px;
    border-radius: 8px;
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    font-size: 11px;
    cursor: pointer;
  }
  .pg-cand-card:hover {
    border-color: var(--pg-accent-border);
    background: var(--pg-accent-soft);
  }

  .pg-hist-card {
    text-align: left;
    padding: 8px 10px;
    border-radius: 9px;
    border: 1px solid var(--pg-border, #e2e8f0);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .pg-hist-card:hover {
    border-color: #93c5fd;
  }
  .pg-hist-top {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    font-weight: 700;
  }
  .pg-hist-st.ok { color: #16a34a; }
  .pg-hist-st.err { color: #dc2626; }
  .pg-hist-url {
    font-size: 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pg-hist-time {
    font-size: 10px;
    color: var(--pg-muted, #94a3b8);
  }

  .pg-muted-empty {
    padding: 16px 8px;
    text-align: center;
    font-size: 11.5px;
    color: var(--pg-muted, #64748b);
    line-height: 1.5;
  }
</style>
