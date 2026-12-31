<script>
  import { onMount, onDestroy } from "svelte";
  import { createPlaygroundStore } from "../../lib/playground/store.svelte.js";
  import { createLocustStore } from "../../lib/playground/locustStore.svelte.js";
  import PlaygroundToolbar from "./PlaygroundToolbar.svelte";
  import RouteSidebar from "./RouteSidebar.svelte";
  import RequestPane from "./RequestPane.svelte";
  import ResponsePane from "./ResponsePane.svelte";
  import ContextHistoryDrawer from "./ContextHistoryDrawer.svelte";
  import RegenModal from "./RegenModal.svelte";
  import LocustWorkbench from "./LocustWorkbench.svelte";
  import QuickJumpModal from "./QuickJumpModal.svelte";

  let {
    invokeFn,
    ssmTunnels = [],
    onCatalogUpdated,
    onNotify,
  } = $props();

  const store = createPlaygroundStore(invokeFn, onCatalogUpdated);
  const locust = createLocustStore(invokeFn);

  // Open by default (matching original 3-column workbench)
  let subView = $state("debug"); // "debug" | "locust"
  let quickJumpOpen = $state(false);
  let drawerOpen = $state(true);

  function handleGlobalKeydown(e) {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      quickJumpOpen = !quickJumpOpen;
    }
  }

  function shortTabPath(p) {
    const segs = String(p || "/").split("/").filter(Boolean);
    return segs.length > 2 ? `…/${segs.slice(-2).join("/")}` : p;
  }
  let regenOpen = $state(false);
  let respHeightPct = $state(42);
  let mainEl = $state(null);
  let splitDrag = null;

  onMount(() => {
    store.loadCatalog().catch((e) => {
      onNotify?.(`加载 API Catalog 失败: ${e?.message || e}`, "error");
    });
    locust.loadScenarios(store.baseUrl);
  });

  onDestroy(() => {
    locust.dispose();
  });

  function addCurrentRequestToLocust() {
    const route = store.selectedRoute;
    if (!route) return;
    let relPath = route.path || "/";
    const query = {};
    for (const p of route.parameters || []) {
      const val = store.paramsMap[p.name];
      if (p.in === "path" && val !== undefined && val !== "") {
        relPath = relPath.replace(`{${p.name}}`, encodeURIComponent(String(val)));
      } else if (p.in === "query" && val !== undefined && val !== "") {
        query[p.name] = val;
      }
    }
    const headers = {};
    for (const h of store.headersList || []) {
      if (h.enabled && h.key?.trim()) headers[h.key.trim()] = h.value;
    }
    const res = locust.addTaskFromPlayground({
      method: route.method || "GET",
      path: relPath,
      summary: route.summary || "",
      headers,
      query,
      body: store.bodyText || "",
      baseUrl: store.baseUrl,
    });
    onNotify?.(`已加入 Locust 压测脚本（当前共 ${res.count} 个任务）`, "success");
  }

  function addHistoryItemToLocust(h) {
    if (!h) return;
    let relPath = h.routePath || "/";
    const query = {};
    try {
      const u = new URL(h.url);
      relPath = u.pathname || relPath;
      u.searchParams.forEach((v, k) => {
        query[k] = v;
      });
    } catch {
      // keep routePath
    }
    const headers = {};
    for (const item of h.headers || []) {
      if (item.enabled && item.key?.trim()) headers[item.key.trim()] = item.value;
    }
    const res = locust.addTaskFromPlayground({
      method: h.method || "GET",
      path: relPath,
      headers,
      query,
      body: h.bodyText || "",
      baseUrl: store.baseUrl,
    });
    onNotify?.(`已从历史加入 Locust（当前共 ${res.count} 个任务）`, "success");
  }

  function startSplit(e) {
    if (e.button !== 0 || !mainEl) return;
    e.preventDefault();
    e.currentTarget?.setPointerCapture?.(e.pointerId);
    splitDrag = { pointerId: e.pointerId };
  }

  function moveSplit(e) {
    if (!splitDrag || e.pointerId !== splitDrag.pointerId || !mainEl) return;
    const rect = mainEl.getBoundingClientRect();
    if (rect.height <= 0) return;
    const pct = ((rect.bottom - e.clientY) / rect.height) * 100;
    respHeightPct = Math.round(Math.min(Math.max(18, pct), 75) * 10) / 10;
  }

  function endSplit(e) {
    if (!splitDrag || e.pointerId !== splitDrag.pointerId) return;
    splitDrag = null;
  }
</script>

<svelte:window onkeydown={handleGlobalKeydown} />

<div class="pg-root">
  <PlaygroundToolbar
    {store}
    {ssmTunnels}
    {drawerOpen}
    {subView}
    locustTaskCount={locust.activeScenario?.tasks?.length || 0}
    locustRunning={!!locust.runStatus?.running}
    onSwitchSubView={(v) => (subView = v)}
    onOpenQuickJump={() => (quickJumpOpen = true)}
    onToggleDrawer={() => (drawerOpen = !drawerOpen)}
    onOpenRegen={() => (regenOpen = true)}
  />

  {#if subView === "locust"}
    <LocustWorkbench
      {locust}
      currentBaseUrl={store.baseUrl}
      {onNotify}
    />
  {:else}
  <div class="pg-workspace">
    <RouteSidebar {store} />

    <div class="pg-main" bind:this={mainEl}>
      {#if store.openTabRoutes.length > 0}
        <div class="pg-api-tabs" role="tablist" aria-label="最近打开的 API">
          {#each store.openTabRoutes as tabRoute (tabRoute.id)}
            {@const isAct = store.selectedRouteId === tabRoute.id}
            <div
              class="pg-api-tab"
              class:active={isAct}
              role="tab"
              tabindex="0"
              aria-selected={isAct}
              title={`${tabRoute.method} ${tabRoute.path}`}
              onclick={() => store.selectRoute(tabRoute)}
              onkeydown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  store.selectRoute(tabRoute);
                }
              }}
            >
              {#if store.isFavorite(tabRoute.id)}<span class="pg-tab-star">★</span>{/if}
              <span class="pg-tab-m {String(tabRoute.method || 'GET').toLowerCase()}">{tabRoute.method}</span>
              <span class="pg-tab-p">{shortTabPath(tabRoute.path)}</span>
              <button
                type="button"
                class="pg-tab-x"
                aria-label="关闭标签"
                onclick={(e) => {
                  e.stopPropagation();
                  store.closeTab(tabRoute.id);
                }}
              >
                ×
              </button>
            </div>
          {/each}
        </div>
      {/if}

      {#if !store.selectedRoute}
        <div class="pg-welcome-wrap">
          <div class="pg-welcome-card">
            <h2>API を選択してシミュレーションを開始</h2>
            <p>
              コンテキスト変数から <code>token</code>、各種 ID、ページング条件を自動補完し、レスポンス後に最新値を自動抽出します。
            </p>
          </div>
        </div>
      {:else}
        <div class="pg-req-wrap" style="height: {100 - respHeightPct}%;">
          <RequestPane {store} {onNotify} />
        </div>

        <div
          class="pg-splitter"
          role="separator"
          aria-orientation="horizontal"
          title="ドラッグしてリクエスト／レスポンス領域の高さを調整"
          onpointerdown={startSplit}
          onpointermove={moveSplit}
          onpointerup={endSplit}
          onpointercancel={endSplit}
        >
          <span class="pg-splitter-handle"></span>
        </div>

        <div class="pg-resp-wrap" style="height: {respHeightPct}%;">
          <ResponsePane
            {store}
            {onNotify}
            locustTaskCount={locust.activeScenario?.tasks?.length || 0}
            onAddToLocust={addCurrentRequestToLocust}
          />
        </div>
      {/if}
    </div>

    {#if drawerOpen}
      <ContextHistoryDrawer
        {store}
        onClose={() => (drawerOpen = false)}
        {onNotify}
        onAddHistoryToLocust={addHistoryItemToLocust}
      />
    {/if}
  </div>
  {/if}

  {#if regenOpen}
    <RegenModal
      {invokeFn}
      onRegenerated={(res) => {
        store.applyCatalog(res.catalog, "dynamic", res.catalogPath || "");
        onNotify?.(
          `Catalog 已更新 (${res.stats?.totalRoutes || res.catalog?.routes?.length || 0} APIs)，并已同步至 AWS 监控页`,
          "success",
        );
      }}
      onClose={() => (regenOpen = false)}
    />
  {/if}

  <QuickJumpModal
    open={quickJumpOpen}
    {store}
    onSelectRoute={(r) => {
      subView = "debug";
      store.selectRoute(r);
    }}
    onClose={() => (quickJumpOpen = false)}
  />
</div>

<style>
  /* System-synced Dark Theme Tokens (default, matching DBX App.svelte) */
  .pg-root {
    --pg-bg: #0b1120;
    --pg-bg-soft: #0f172a;
    --pg-solid: #111827;
    --pg-panel: #1e293b;
    --pg-hover: #1e293b;
    --pg-topbar-bg: rgba(15, 23, 42, 0.88);
    --pg-border: rgba(148, 163, 184, 0.22);
    --pg-divider: rgba(148, 163, 184, 0.28);
    --pg-text: #f1f5f9;
    --pg-text-soft: #cbd5e1;
    --pg-muted: #94a3b8;
    --pg-brand-a: #f8fafc;
    --pg-shadow-card: 0 2px 10px rgba(0, 0, 0, 0.35);
    --pg-shadow-pop: 0 18px 46px rgba(0, 0, 0, 0.55);
    --pg-handle: rgba(148, 163, 184, 0.45);
    --pg-dash-line: rgba(148, 163, 184, 0.25);

    /* Semantic accents (dark) */
    --pg-accent-soft: rgba(59, 130, 246, 0.18);
    --pg-accent-soft-2: rgba(59, 130, 246, 0.26);
    --pg-accent-border: rgba(96, 165, 250, 0.48);
    --pg-accent-fg: #93c5fd;
    --pg-accent-title: #bfdbfe;

    --pg-indigo-bg: rgba(99, 102, 241, 0.2);
    --pg-indigo-border: rgba(129, 140, 248, 0.42);
    --pg-indigo-fg: #c7d2fe;

    --pg-blue-bg: rgba(59, 130, 246, 0.2);
    --pg-blue-border: rgba(96, 165, 250, 0.42);
    --pg-blue-fg: #93c5fd;

    --pg-green-bg: rgba(34, 197, 94, 0.18);
    --pg-green-border: rgba(74, 222, 128, 0.4);
    --pg-green-fg: #86efac;

    --pg-amber-bg: rgba(245, 158, 11, 0.2);
    --pg-amber-border: rgba(251, 191, 36, 0.42);
    --pg-amber-fg: #fcd34d;

    --pg-orange-bg: rgba(249, 115, 22, 0.18);
    --pg-orange-border: rgba(251, 146, 60, 0.42);
    --pg-orange-fg: #fdba74;

    --pg-red-bg: rgba(239, 68, 68, 0.18);
    --pg-red-border: rgba(248, 113, 113, 0.42);
    --pg-red-fg: #fca5a5;

    --pg-purple-bg: rgba(168, 85, 247, 0.2);
    --pg-purple-border: rgba(192, 132, 252, 0.42);
    --pg-purple-fg: #d8b4fe;

    --pg-sky-bg: rgba(14, 165, 233, 0.18);
    --pg-sky-border: rgba(56, 189, 248, 0.42);
    --pg-sky-fg: #7dd3fc;

    --pg-pink-bg: rgba(236, 72, 153, 0.18);
    --pg-pink-border: rgba(244, 114, 182, 0.42);
    --pg-pink-fg: #f9a8d4;

    --pg-rose-bg: rgba(244, 63, 94, 0.18);
    --pg-rose-border: rgba(251, 113, 133, 0.42);
    --pg-rose-fg: #fda4af;

    /* Syntax / JSON tree (dark) */
    --pg-jt-key: #7dd3fc;
    --pg-jt-str: #86efac;
    --pg-jt-num: #fcd34d;
    --pg-jt-bool: #d8b4fe;
    --pg-sql-kw: #60a5fa;
    --pg-sql-str: #6ee7b7;
    --pg-sql-num: #fbbf24;

    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 540px;
    border: 1px solid var(--pg-divider);
    border-radius: 12px;
    overflow: hidden;
    color: var(--pg-text);
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Hiragino Sans", "Microsoft YaHei", sans-serif;
    font-size: 13px;
    line-height: 1.4;
    -webkit-font-smoothing: antialiased;
    background:
      radial-gradient(900px 500px at 8% -10%, rgba(59, 130, 246, 0.14), transparent 60%),
      radial-gradient(800px 480px at 95% 0%, rgba(16, 185, 129, 0.1), transparent 58%),
      radial-gradient(700px 500px at 50% 110%, rgba(99, 102, 241, 0.1), transparent 60%),
      var(--pg-bg);
  }

  /* System-synced Light Theme Tokens */
  @media (prefers-color-scheme: light) {
    .pg-root {
      --pg-bg: #f4f7fb;
      --pg-bg-soft: #f8fafc;
      --pg-solid: #ffffff;
      --pg-panel: #f1f5f9;
      --pg-hover: #f8fafc;
      --pg-topbar-bg: rgba(255, 255, 255, 0.85);
      --pg-border: rgba(15, 23, 42, 0.14);
      --pg-divider: #cbd5e1;
      --pg-text: #0f172a;
      --pg-text-soft: #334155;
      --pg-muted: #64748b;
      --pg-brand-a: #0f172a;
      --pg-shadow-card: 0 1px 3px rgba(15, 23, 42, 0.04);
      --pg-shadow-pop: 0 18px 42px rgba(15, 23, 42, 0.2);
      --pg-handle: #cbd5e1;
      --pg-dash-line: #cbd5e1;

      --pg-accent-soft: #eff6ff;
      --pg-accent-soft-2: #e0edff;
      --pg-accent-border: #93c5fd;
      --pg-accent-fg: #2563eb;
      --pg-accent-title: #1e3a8a;

      --pg-indigo-bg: #eef2ff;
      --pg-indigo-border: #c7d2fe;
      --pg-indigo-fg: #3730a3;

      --pg-blue-bg: #dbeafe;
      --pg-blue-border: #bfdbfe;
      --pg-blue-fg: #1d4ed8;

      --pg-green-bg: #dcfce7;
      --pg-green-border: #86efac;
      --pg-green-fg: #15803d;

      --pg-amber-bg: #fef3c7;
      --pg-amber-border: #fde68a;
      --pg-amber-fg: #b45309;

      --pg-orange-bg: #fff7ed;
      --pg-orange-border: #fed7aa;
      --pg-orange-fg: #c2410c;

      --pg-red-bg: #fee2e2;
      --pg-red-border: #fecaca;
      --pg-red-fg: #b91c1c;

      --pg-purple-bg: #f3e8ff;
      --pg-purple-border: #d8b4fe;
      --pg-purple-fg: #7e22ce;

      --pg-sky-bg: #f0f9ff;
      --pg-sky-border: #bae6fd;
      --pg-sky-fg: #0284c7;

      --pg-pink-bg: #fdf2f8;
      --pg-pink-border: #fbcfe8;
      --pg-pink-fg: #db2777;

      --pg-rose-bg: #fff1f2;
      --pg-rose-border: #fecdd3;
      --pg-rose-fg: #e11d48;

      --pg-jt-key: #0284c7;
      --pg-jt-str: #059669;
      --pg-jt-num: #d97706;
      --pg-jt-bool: #7c3aed;
      --pg-sql-kw: #2563eb;
      --pg-sql-str: #059669;
      --pg-sql-num: #d97706;

      background:
        radial-gradient(900px 500px at 8% -10%, rgba(59, 130, 246, 0.1), transparent 60%),
        radial-gradient(800px 480px at 95% 0%, rgba(16, 185, 129, 0.08), transparent 58%),
        radial-gradient(700px 500px at 50% 110%, rgba(99, 102, 241, 0.07), transparent 60%),
        var(--pg-bg);
    }
  }

  .pg-root :global(button),
  .pg-root :global(input),
  .pg-root :global(select) {
    font-family: inherit;
  }

  .pg-workspace {
    flex: 1;
    min-height: 0;
    display: flex;
    overflow: hidden;
  }

  .pg-main {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: transparent;
  }

  .pg-welcome-wrap {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 32px;
  }

  .pg-welcome-card {
    max-width: 520px;
    padding: 28px 32px;
    border-radius: 14px;
    border: 1px solid var(--pg-border);
    background: var(--pg-solid);
    box-shadow: 0 8px 24px rgba(15, 23, 42, 0.06);
    text-align: center;
  }

  .pg-welcome-card h2 {
    margin: 0 0 10px;
    font-size: 17px;
    font-weight: 800;
    color: var(--pg-text);
  }

  .pg-welcome-card p {
    margin: 0;
    font-size: 13px;
    line-height: 1.65;
    color: var(--pg-muted);
  }

  .pg-welcome-card code {
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--pg-accent-soft);
    color: #2563eb;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-weight: 700;
  }

  .pg-req-wrap,
  .pg-resp-wrap {
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .pg-splitter {
    height: 12px;
    cursor: row-resize;
    background: var(--pg-bg-soft);
    border-top: 1px solid var(--pg-border);
    border-bottom: 1px solid var(--pg-border);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    touch-action: none;
    transition: background 0.12s ease;
  }
  /* .pg-splitter handle uses theme var */
  .pg-splitter-handle {
    width: 44px;
    height: 4px;
    border-radius: 999px;
    background: var(--pg-handle);
    transition: background 0.12s ease, width 0.12s ease;
  }
  .pg-splitter:hover {
    background: var(--pg-accent-soft);
  }
  .pg-splitter:hover .pg-splitter-handle {
    background: #3b82f6;
    width: 56px;
  }

  .pg-api-tabs {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 5px 10px 0;
    background: var(--pg-bg-soft);
    border-bottom: 1px solid var(--pg-border);
    overflow-x: auto;
    scrollbar-width: none;
    flex-shrink: 0;
  }

  .pg-api-tabs::-webkit-scrollbar {
    display: none;
  }

  .pg-api-tab {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 8px;
    border: 1px solid transparent;
    border-bottom: none;
    border-radius: 6px 6px 0 0;
    font-size: 11px;
    color: var(--pg-muted);
    background: transparent;
    cursor: pointer;
    max-width: 210px;
    flex-shrink: 0;
  }

  .pg-api-tab:hover {
    color: var(--pg-text);
    background: rgba(148, 163, 184, 0.1);
  }

  .pg-api-tab.active {
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text);
    border-color: var(--pg-border);
    font-weight: 600;
  }

  .pg-tab-star {
    color: #f59e0b;
    font-size: 11px;
  }

  .pg-tab-m {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 9.5px;
    font-weight: 700;
    color: #3b82f6;
  }

  .pg-tab-m.get { color: #10b981; }
  .pg-tab-m.post { color: #3b82f6; }
  .pg-tab-m.put { color: #d97706; }
  .pg-tab-m.delete { color: #ef4444; }

  .pg-tab-p {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pg-tab-x {
    border: none;
    background: transparent;
    color: inherit;
    opacity: 0.5;
    font-size: 12px;
    line-height: 1;
    cursor: pointer;
    padding: 0 1px;
  }

  .pg-tab-x:hover {
    opacity: 1;
    color: #ef4444;
  }
</style>
