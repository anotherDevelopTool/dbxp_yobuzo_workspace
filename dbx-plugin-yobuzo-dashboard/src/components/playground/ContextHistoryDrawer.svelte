<script>
  import { getMethodColor } from "../../lib/playground/icons.js";
  import { extractFromResponse, flattenAllJsonLeaves } from "../../lib/playground/contextEngine.js";

  let { store, onClose, onNotify, onAddHistoryToLocust } = $props();

  let tab = $state("context"); // context | history
  let newKey = $state("");
  let newVal = $state("");
  let ctxSearch = $state("");
  let ctxFilter = $state("all"); // "all" | "id" | "manual"
  let pasteOpen = $state(false);
  let pasteText = $state("");
  let pasteMode = $state("all"); // "key" | "all"

  const COMMON_ID_RE = /(id|token|email|mail|phone|tel|uid|code)$/i;

  let filteredCtxEntries = $derived.by(() => {
    const q = ctxSearch.trim().toLowerCase();
    return (store.activeContextEntries || []).filter((it) => {
      if (ctxFilter === "id") {
        if (!it.pinned && !COMMON_ID_RE.test(String(it.key || ""))) return false;
      } else if (ctxFilter === "manual") {
        const src = String(it.source || "");
        if (!it.pinned && src !== "手動" && src !== "JSON貼付" && !src.startsWith("账号:")) return false;
      }
      if (!q) return true;
      return (
        String(it.key || "").toLowerCase().includes(q) ||
        String(it.value || "").toLowerCase().includes(q) ||
        String(it.source || "").toLowerCase().includes(q)
      );
    });
  });

  let ctxEntries = $derived(Object.entries(store.activeContext || {}));
  let scopeLabel = $derived.by(() => {
    const appShort = String(store.activeScope || "GLOBAL").replace(/^YOBUZO_/, "");
    return `${appShort} · ${store.envId || "local"}`;
  });

  let pastePreview = $derived.by(() => {
    const raw = pasteText.trim();
    if (!raw) return { valid: false, empty: true, count: 0, parsed: null, err: "" };
    try {
      const parsed = JSON.parse(raw);
      if (!parsed || typeof parsed !== "object") {
        return { valid: false, empty: false, count: 0, parsed: null, err: "JSON オブジェクトまたは配列を入力してください" };
      }
      const data =
        pasteMode === "all"
          ? flattenAllJsonLeaves(parsed)
          : extractFromResponse(parsed).extracted;
      return { valid: true, empty: false, count: Object.keys(data).length, parsed, err: "" };
    } catch (e) {
      return { valid: false, empty: false, count: 0, parsed: null, err: String(e?.message || e) };
    }
  });

  function addCtx() {
    if (!newKey.trim()) return;
    store.setContextValue(newKey.trim(), newVal, "手動", { allowDuplicate: true });
    newKey = "";
    newVal = "";
  }

  let keyTotalCounts = $derived.by(() => {
    const counts = {};
    for (const item of store.activeContextEntries || []) {
      counts[item.key] = (counts[item.key] || 0) + 1;
    }
    return counts;
  });

  let keyOccurrences = $derived.by(() => {
    const seen = {};
    const map = {};
    for (const item of store.activeContextEntries || []) {
      seen[item.key] = (seen[item.key] || 0) + 1;
      map[item.id] = seen[item.key];
    }
    return map;
  });

  const API_SRC_COLORS = ["#10b981", "#0ea5e9", "#f59e0b", "#ec4899", "#6366f1", "#14b8a6"];

  function hashStr(s) {
    let h = 0;
    for (let i = 0; i < s.length; i++) {
      h = (h * 31 + s.charCodeAt(i)) | 0;
    }
    return Math.abs(h);
  }

  function sourceAccentColor(src) {
    const s = String(src || "").trim();
    if (!s) return "var(--pg-muted, #64748b)";
    if (s === "手動") return "#3b82f6";
    if (s === "JSON貼付") return "#8b5cf6";
    if (s === "レスポンス手動抽出") return "#06b6d4";
    return API_SRC_COLORS[hashStr(s) % API_SRC_COLORS.length];
  }

  function applyJsonPaste() {
    if (!pastePreview.valid || !pastePreview.parsed) return;
    const res = store.importJsonToContext(pastePreview.parsed, pasteMode);
    if (res.count > 0) {
      onNotify?.(`JSON から ${res.count} 件の変数をコンテキストへ展開しました`, "success");
      pasteText = "";
      pasteOpen = false;
    } else {
      onNotify?.("抽出できる項目が見つかりませんでした（「全項目」をお試しください）", "info");
    }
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
        <div class="pg-scope-actions">
          <button
            type="button"
            class="pg-ico-btn purple"
            class:active={pasteOpen}
            onclick={() => (pasteOpen = !pasteOpen)}
            title="JSON 贴付：粘贴 JSON 自动展开到上下文"
            aria-label="JSON 貼付"
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2 2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1" />
              <path d="M16 21h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1" />
            </svg>
          </button>
          <button
            type="button"
            class="pg-ico-btn amber"
            title="清理自动：保留手动、JSON 贴入、置顶与 Token，清理其余自动提取项"
            aria-label="清理自动"
            onclick={() => {
              const n = store.pruneAutoContext();
              onNotify?.(n > 0 ? `已清理 ${n} 条旧自动提取变量` : "没有可清理的自动提取变量", "info");
            }}
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M12 3v4" />
              <path d="M5.6 5.6l2.8 2.8" />
              <path d="M18.4 5.6l-2.8 2.8" />
              <path d="M7 13h10l-1.5 8h-7L7 13z" />
              <path d="M5 13h14" />
            </svg>
          </button>
          <button
            type="button"
            class="pg-ico-btn red"
            onclick={() => store.clearContextScope()}
            title="清空当前 Scope 的全部上下文变量"
            aria-label="清空全部"
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M3 6h18" />
              <path d="M8 6V4h8v2" />
              <path d="M19 6l-1 14H6L5 6" />
              <path d="M10 11v6M14 11v6" />
            </svg>
          </button>
        </div>
      </div>

      <div class="pg-sim-row">
        <span class="pg-sim-lbl">自動補完の類似度</span>
        <select
          class="pg-sim-select"
          value={String(store.similarityThreshold)}
          onchange={(e) => store.setSimilarityThreshold(e.currentTarget.value)}
        >
          <option value="0.99">厳格 (完全一致のみ)</option>
          <option value="0.78">標準 (0.78 推奨)</option>
          <option value="0.65">緩め (0.65)</option>
        </select>
      </div>

      {#if pasteOpen}
        <div class="pg-paste-box">
          <div class="pg-paste-head">
            <div class="pg-paste-seg">
              <button type="button" class:active={pasteMode === "key"} onclick={() => (pasteMode = "key")}>
                キー項目
              </button>
              <button type="button" class:active={pasteMode === "all"} onclick={() => (pasteMode = "all")}>
                全項目
              </button>
            </div>
            <button type="button" class="pg-paste-x" onclick={() => (pasteOpen = false)}>×</button>
          </div>
          <textarea
            class="pg-paste-textarea"
            placeholder={'{"token": "...", "user": {"email": "..."}}'}
            bind:value={pasteText}
            spellcheck="false"
          ></textarea>
          {#if !pastePreview.empty && !pastePreview.valid}
            <div class="pg-paste-err">⚠ {pastePreview.err}</div>
          {/if}
          <div class="pg-paste-foot">
            <span class="pg-paste-cnt">
              {#if pastePreview.valid}
                {pastePreview.count} 件を展開可能
              {:else}
                JSON を貼り付けて展開
              {/if}
            </span>
            <button
              type="button"
              class="pg-paste-apply"
              disabled={!pastePreview.valid || pastePreview.count === 0}
              onclick={applyJsonPaste}
            >
              展開して追加
            </button>
          </div>
        </div>
      {/if}

      <div class="pg-add-row">
        <input type="text" placeholder="変数名 (支持同名多条)" bind:value={newKey} />
        <input
          type="text"
          placeholder="値 (Enter 追加)"
          bind:value={newVal}
          onkeydown={(e) => e.key === "Enter" && addCtx()}
        />
        <button type="button" class="pg-add-btn" onclick={addCtx} disabled={!newKey.trim()}>+</button>
      </div>

      <div class="pg-src-legend">
        <span class="pg-sl-item"><i style:background="#3b82f6"></i>手動</span>
        <span class="pg-sl-item"><i style:background="#8b5cf6"></i>JSON貼付</span>
        <span class="pg-sl-item"><i style:background="#06b6d4"></i>手動抽出</span>
        <span class="pg-sl-item"><i style:background="#10b981"></i>API抽出</span>
        <span class="pg-sl-cnt">{filteredCtxEntries.length}/{store.activeContextEntries.length}</span>
      </div>

      <div class="pg-ctx-filter-bar">
        <input
          type="text"
          class="pg-ctx-search"
          placeholder="搜索 key / value / 来源..."
          bind:value={ctxSearch}
        />
        <div class="pg-ctx-fpills">
          <button type="button" class:active={ctxFilter === "all"} onclick={() => (ctxFilter = "all")}>全部</button>
          <button type="button" class:active={ctxFilter === "id"} onclick={() => (ctxFilter = "id")}>常用ID</button>
          <button type="button" class:active={ctxFilter === "manual"} onclick={() => (ctxFilter = "manual")}>手动</button>
        </div>
      </div>

      <div class="pg-ctx-list">
        {#each filteredCtxEntries as item (item.id)}
          {@const total = keyTotalCounts[item.key] || 1}
          {@const ord = keyOccurrences[item.id] || 1}
          <div class="pg-ctx-card" class:is-pinned={item.pinned} style:--src-color={sourceAccentColor(item.source)}>
            <div class="pg-ctx-top">
              <span class="pg-ctx-k">
                {item.key}
                {#if total > 1}
                  <span class="pg-ctx-ord" class:is-primary={ord === 1}>
                    {ord === 1 ? "#1 首选" : `#${ord}`}
                  </span>
                {/if}
              </span>
              <div class="pg-ctx-actions">
                <button
                  type="button"
                  class="pg-card-ico amber"
                  class:pinned={item.pinned}
                  onclick={() => store.togglePinContextEntry(item.id)}
                  title={item.pinned ? "取消置顶" : "置顶锁定（不被自动淘汰或新值顶掉）"}
                  aria-label="置顶"
                >
                  <svg viewBox="0 0 24 24" fill={item.pinned ? "currentColor" : "none"} stroke="currentColor" stroke-width="2" stroke-linejoin="round">
                    <polygon points="12 2 15.1 8.3 22 9.3 17 14.1 18.2 21 12 17.7 5.8 21 7 14.1 2 9.3 8.9 8.3 12 2" />
                  </svg>
                </button>
                {#if total > 1 && ord > 1}
                  <button
                    type="button"
                    class="pg-card-ico blue"
                    onclick={() => store.promoteContextEntry(item.id)}
                    title="设为 #1 首选（自动填充时优先使用）"
                    aria-label="设为首选"
                  >
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
                      <path d="M12 19V5" />
                      <path d="M5 12l7-7 7 7" />
                    </svg>
                  </button>
                {/if}
                <button
                  type="button"
                  class="pg-card-ico red"
                  onclick={() => store.deleteContextEntry(item.id)}
                  title="删除此变量"
                  aria-label="删除"
                >
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M3 6h18" />
                    <path d="M8 6V4h8v2" />
                    <path d="M19 6l-1 14H6L5 6" />
                  </svg>
                </button>
              </div>
            </div>
            <div class="pg-ctx-v">{String(item.value)}</div>
            {#if item.source}
              <div class="pg-ctx-src">抽出元: {item.source}</div>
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
              {#if h.status >= 200 && h.status < 300 && onAddHistoryToLocust}
                <span
                  role="button"
                  tabindex="0"
                  class="pg-hist-locust"
                  title="加入 Locust 压测"
                  onclick={(e) => {
                    e.stopPropagation();
                    onAddHistoryToLocust(h);
                  }}
                  onkeydown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      e.stopPropagation();
                      onAddHistoryToLocust(h);
                    }
                  }}
                >
                  + Locust
                </span>
              {/if}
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

  .pg-scope-actions {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .pg-paste-toggle {
    padding: 3px 8px;
    border-radius: 7px;
    border: 1px solid var(--pg-accent-border);
    background: var(--pg-solid);
    color: var(--pg-accent-fg);
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
  }
  .pg-paste-toggle.active,
  .pg-paste-toggle:hover {
    background: var(--pg-accent-soft);
  }

  .pg-sim-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 11px;
    color: var(--pg-muted);
  }
  .pg-sim-lbl {
    font-weight: 600;
  }
  .pg-sim-select {
    height: 24px;
    padding: 0 7px;
    border-radius: 6px;
    border: 1px solid var(--pg-border);
    background: var(--pg-solid);
    color: var(--pg-text);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }

  .pg-paste-box {
    border-radius: 10px;
    border: 1px solid var(--pg-accent-border);
    background: var(--pg-solid);
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .pg-paste-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .pg-paste-seg {
    display: inline-flex;
    padding: 2px;
    border-radius: 7px;
    background: var(--pg-panel);
    border: 1px solid var(--pg-border);
    gap: 2px;
  }
  .pg-paste-seg button {
    border: none;
    border-radius: 5px;
    padding: 2px 8px;
    font-size: 10.5px;
    font-weight: 700;
    background: transparent;
    color: var(--pg-muted);
    cursor: pointer;
  }
  .pg-paste-seg button.active {
    background: var(--pg-solid);
    color: var(--pg-accent-fg);
  }
  .pg-paste-x {
    border: none;
    background: transparent;
    color: var(--pg-muted);
    font-size: 15px;
    cursor: pointer;
    line-height: 1;
  }
  .pg-paste-textarea {
    width: 100%;
    min-height: 92px;
    box-sizing: border-box;
    padding: 7px 8px;
    border-radius: 7px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11px;
    line-height: 1.45;
    resize: vertical;
  }
  .pg-paste-textarea:focus {
    outline: none;
    border-color: #3b82f6;
  }
  .pg-paste-err {
    font-size: 10.5px;
    color: var(--pg-red-fg);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .pg-paste-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .pg-paste-cnt {
    font-size: 10.5px;
    color: var(--pg-muted);
  }
  .pg-paste-apply {
    padding: 4px 10px;
    border-radius: 7px;
    border: 1px solid #2563eb;
    background: #2563eb;
    color: #ffffff;
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
  }
  .pg-paste-apply:disabled {
    opacity: 0.45;
    cursor: not-allowed;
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

  .pg-src-legend {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 9px;
    font-size: 10px;
    color: var(--pg-muted);
    padding: 0 2px;
  }
  .pg-sl-item {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .pg-sl-item i {
    display: inline-block;
    width: 3px;
    height: 10px;
    border-radius: 2px;
  }

  .pg-ctx-card {
    background: var(--pg-solid, #ffffff);
    border: 1px solid var(--pg-border, #e2e8f0);
    border-left: 3px solid var(--src-color, #64748b);
    border-radius: 9px;
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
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
  .pg-hist-locust {
    margin-left: auto;
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid rgba(16, 185, 129, 0.45);
    background: rgba(16, 185, 129, 0.12);
    color: #10b981;
    cursor: pointer;
  }
  .pg-hist-locust:hover {
    background: rgba(16, 185, 129, 0.22);
  }
  .pg-add-btn {
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-panel, #f1f5f9);
    color: var(--pg-text, #0f172a);
    border-radius: 6px;
    padding: 0 9px;
    font-size: 14px;
    font-weight: 700;
    cursor: pointer;
  }
  .pg-add-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .pg-ctx-ord {
    margin-left: 5px;
    font-size: 9.5px;
    padding: 0 5px;
    border-radius: 999px;
    background: rgba(148, 163, 184, 0.16);
    color: var(--pg-muted, #64748b);
    font-weight: 600;
  }
  .pg-ctx-ord.is-primary {
    background: rgba(16, 185, 129, 0.16);
    color: #10b981;
  }
  .pg-ctx-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .pg-ctx-promote {
    border: none;
    background: rgba(59, 130, 246, 0.12);
    color: #3b82f6;
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 4px;
    cursor: pointer;
  }
  .pg-ctx-promote:hover {
    background: rgba(59, 130, 246, 0.22);
  }
  .pg-sl-cnt {
    margin-left: auto;
    font-size: 10px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    color: var(--pg-muted, #64748b);
  }
  .pg-ctx-filter-bar {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin-bottom: 6px;
  }
  .pg-ctx-search {
    width: 100%;
    height: 26px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.14));
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    font-size: 11px;
  }
  .pg-ctx-fpills {
    display: flex;
    gap: 4px;
  }
  .pg-ctx-fpills button {
    flex: 1;
    height: 22px;
    border-radius: 5px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.14));
    background: var(--pg-panel, #f1f5f9);
    color: var(--pg-text-soft, #475569);
    font-size: 10.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .pg-ctx-fpills button.active {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
  .pg-ctx-pin {
    border: none;
    background: transparent;
    color: var(--pg-muted, #94a3b8);
    font-size: 11px;
    cursor: pointer;
    padding: 0 3px;
  }
  .pg-ctx-pin.pinned {
    color: #d97706;
  }
  .pg-ctx-card.is-pinned {
    background: rgba(245, 158, 11, 0.06);
  }
  .pg-ico-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 24px;
    border-radius: 6px;
    border: 1px solid transparent;
    background: var(--pg-panel, #f1f5f9);
    cursor: pointer;
    padding: 0;
    transition: all 0.14s ease;
  }
  .pg-ico-btn svg {
    width: 14px;
    height: 14px;
  }
  .pg-ico-btn.purple {
    color: #8b5cf6;
    background: rgba(139, 92, 246, 0.11);
  }
  .pg-ico-btn.purple:hover,
  .pg-ico-btn.purple.active {
    background: rgba(139, 92, 246, 0.22);
    border-color: rgba(139, 92, 246, 0.45);
  }
  .pg-ico-btn.amber {
    color: #d97706;
    background: rgba(245, 158, 11, 0.12);
  }
  .pg-ico-btn.amber:hover {
    background: rgba(245, 158, 11, 0.24);
    border-color: rgba(245, 158, 11, 0.45);
  }
  .pg-ico-btn.red {
    color: #dc2626;
    background: rgba(239, 68, 68, 0.1);
  }
  .pg-ico-btn.red:hover {
    background: rgba(239, 68, 68, 0.2);
    border-color: rgba(239, 68, 68, 0.4);
  }
  .pg-card-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border: none;
    border-radius: 4px;
    background: transparent;
    padding: 0;
    cursor: pointer;
    opacity: 0.72;
    transition: all 0.12s ease;
  }
  .pg-card-ico svg {
    width: 13px;
    height: 13px;
  }
  .pg-card-ico:hover,
  .pg-card-ico.pinned {
    opacity: 1;
  }
  .pg-card-ico.amber {
    color: #d97706;
  }
  .pg-card-ico.amber:hover {
    background: rgba(245, 158, 11, 0.15);
  }
  .pg-card-ico.blue {
    color: #2563eb;
  }
  .pg-card-ico.blue:hover {
    background: rgba(37, 99, 235, 0.15);
  }
  .pg-card-ico.red {
    color: #ef4444;
  }
  .pg-card-ico.red:hover {
    background: rgba(239, 68, 68, 0.14);
  }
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
