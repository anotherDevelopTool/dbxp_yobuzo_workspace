<script>
  import { DB_OP_FILTERS, INTEGRATION_FILTERS } from "../../lib/playground/filters.js";

  let { store } = $props();

  let popoverOpen = $state(false);
  let dsOpen = $state(false);
  let dsSearch = $state("");
  let collapsedGroups = $state({});

  const APP_PILLS = [
    { id: "YOBUZO_ADMIN", label: "ADMIN", icon: "shield" },
    { id: "YOBUZO_APP", label: "APP", icon: "phone" },
    { id: "YOBUZO_DESK", label: "DESK", icon: "monitor" },
    { id: "YOBUZO_PLUS", label: "PLUS", icon: "plus" },
    { id: "YOBUZO_USER", label: "USER", icon: "user" },
    { id: "YOBUZO_AWS", label: "AWS", icon: "bolt" },
    { id: "YOBUZO_SF", label: "Salesforce", icon: "cloud", accent: "sf" },
  ];

  const ALL_QUICK_MAP = new Map(
    [...DB_OP_FILTERS, ...INTEGRATION_FILTERS].map((f) => [f.id, f.label]),
  );

  let filteredSf = $derived.by(() => {
    const q = dsSearch.trim().toLowerCase();
    return (store.dataSources.sfObjects || []).filter((item) => !q || item.name.toLowerCase().includes(q));
  });

  let filteredDb = $derived.by(() => {
    const q = dsSearch.trim().toLowerCase();
    return (store.dataSources.dbTables || []).filter((item) => !q || item.name.toLowerCase().includes(q));
  });

  let activeFilterCount = $derived(
    store.selectedApps.size + store.quickFilters.size + store.selectedDataSources.length,
  );

  function routeMatchesTagAndFav(route) {
    if (store.onlyFavorites && !store.isFavorite(route.id)) return false;
    if (store.onlyRecent && !store.recentRoutes.some((r) => r.id === route.id)) return false;
    if (store.selectedTag) {
      const tags = store.routeTags[route.id] || [];
      if (!tags.includes(store.selectedTag)) return false;
    }
    return true;
  }

  let displayGroups = $derived.by(() => {
    const groups = store.groupedData.groups || [];
    if (!store.onlyFavorites && !store.onlyRecent && !store.selectedTag) return groups;
    return groups
      .map((g) => {
        const items = g.items.filter(routeMatchesTagAndFav);
        return { ...g, items, count: items.length };
      })
      .filter((g) => g.items.length > 0);
  });

  let displayTotal = $derived.by(() => {
    const uniq = new Set();
    for (const g of displayGroups) {
      for (const r of g.items) uniq.add(r.id);
    }
    return uniq.size;
  });

  let hasAnyFilter = $derived(
    Boolean(store.search.trim()) ||
      activeFilterCount > 0 ||
      store.onlyFavorites ||
      store.onlyRecent ||
      Boolean(store.selectedTag),
  );

  let activeSummaryChips = $derived.by(() => {
    const chips = [];
    for (const appId of store.selectedApps) {
      const found = APP_PILLS.find((p) => p.id === appId);
      chips.push({
        key: `app:${appId}`,
        label: found?.label || appId,
        tone: "app",
        remove: () => store.toggleAppFilter(appId),
      });
    }
    for (const qId of store.quickFilters) {
      chips.push({
        key: `qf:${qId}`,
        label: ALL_QUICK_MAP.get(qId) || qId,
        tone: "qf",
        remove: () => store.toggleQuickFilter(qId),
      });
    }
    for (const dsKey of store.selectedDataSources) {
      chips.push({
        key: `ds:${dsKey}`,
        label: dsChipLabel(dsKey),
        tone: "ds",
        remove: () => store.toggleDataSource(dsKey),
      });
    }
    return chips;
  });

  function toggleGroup(app) {
    collapsedGroups = { ...collapsedGroups, [app]: !collapsedGroups[app] };
  }

  function getAppIconKey(app) {
    const found = APP_PILLS.find((p) => p.id === app);
    return found?.icon || "shield";
  }

  function methodTone(method) {
    const m = String(method || "GET").toUpperCase();
    if (m === "GET") return "get";
    if (m === "POST") return "post";
    if (m === "PUT") return "put";
    if (m === "DELETE") return "delete";
    if (m === "PATCH") return "patch";
    return "other";
  }

  function routeMiniBadges(route) {
    const list = [];
    if (route.mutatesData) {
      list.push({ key: "db_write", title: "DB 更新" });
    } else {
      list.push({ key: "db_read", title: "DB 参照 / Read-only" });
    }
    const awsText = JSON.stringify([route.awsOps || [], route.lambdaSummaries || []]).toLowerCase();
    if (awsText.includes("s3")) list.push({ key: "s3", title: "S3" });
    if (route.sendsEmail) list.push({ key: "email", title: "メール送信" });
    if (route.sendsPush) list.push({ key: "push", title: "プッシュ通知" });
    if (Array.isArray(route.lambdaSummaries) && route.lambdaSummaries.length > 0) {
      list.push({ key: "lambda", title: "AWS Lambda" });
    }
    if (Array.isArray(route.salesforceCalls) && route.salesforceCalls.length > 0) {
      list.push({ key: "sf", title: "Salesforce" });
    }
    if (awsText.includes("opensearch") || awsText.includes("elastic")) {
      list.push({ key: "opensearch", title: "OpenSearch" });
    }
    if (awsText.includes("eventbridge") || awsText.includes("events")) {
      list.push({ key: "eventbridge", title: "EventBridge" });
    }
    if (awsText.includes("sqs")) list.push({ key: "sqs", title: "SQS" });
    return list;
  }

  function dsChipLabel(dsKey) {
    if (dsKey.startsWith("sf:")) return `SF・${dsKey.slice(3)}`;
    if (dsKey.startsWith("db:")) return `DB・${dsKey.slice(3)}`;
    return dsKey;
  }

  function handleWindowClick() {
    dsOpen = false;
    popoverOpen = false;
  }

  function handleWindowKeydown(e) {
    if (e.key === "Escape") {
      dsOpen = false;
      popoverOpen = false;
    }
  }
</script>

<svelte:window onclick={handleWindowClick} onkeydown={handleWindowKeydown} />

<aside class="sb-root">
  <!-- Compact Top Search + Filter Popover Trigger (Option B) -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="sb-compact-bar" onclick={(e) => e.stopPropagation()}>
    <div class="sb-search-row">
      <div class="sb-search-box">
        <svg class="ico muted" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="11" cy="11" r="7" />
          <path d="M21 21l-4.35-4.35" />
        </svg>
        <input
          type="search"
          class="sb-search-input"
          placeholder="パス / テーブル / SObject / 概要..."
          bind:value={store.search}
        />
      </div>

      <button
        type="button"
        class="sb-filter-trigger"
        class:open={popoverOpen}
        class:has-active={activeFilterCount > 0}
        onclick={() => {
          popoverOpen = !popoverOpen;
          if (!popoverOpen) dsOpen = false;
        }}
        title="詳細フィルターを開く"
      >
        <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1">
          <path d="M3 4h18l-7 8v6l-4 2v-8L3 4z" stroke-linejoin="round" />
        </svg>
        <span>フィルター</span>
        {#if activeFilterCount > 0}
          <span class="sb-trigger-badge">{activeFilterCount}</span>
        {/if}
      </button>
    </div>

    {#if store.favoriteRoutes.length > 0 || store.recentRoutes.length > 0 || store.allRouteTags.length > 0}
      <div class="sb-quick-strip">
        {#if store.favoriteRoutes.length > 0}
          <button
            type="button"
            class="sb-quick-pill star"
            class:active={store.onlyFavorites}
            onclick={() => store.toggleOnlyFavorites()}
            title="点击仅显示收藏的 API"
          >
            ★ 收藏 ({store.favoriteRoutes.length})
          </button>
        {/if}
        {#if store.recentRoutes.length > 0}
          <button
            type="button"
            class="sb-quick-pill rec"
            class:active={store.onlyRecent}
            onclick={() => store.toggleOnlyRecent()}
            title="点击仅显示最近使用的 API"
          >
            🕘 最近 ({store.recentRoutes.length})
          </button>
        {/if}
        {#each store.allRouteTags as tg (tg.name)}
          <button
            type="button"
            class="sb-quick-pill tag"
            class:active={store.selectedTag === tg.name}
            onclick={() => store.setSelectedTag(tg.name)}
          >
            #{tg.name} ({tg.count})
          </button>
        {/each}
      </div>
    {/if}

    {#if activeSummaryChips.length > 0}
      <div class="sb-active-chips">
        {#each activeSummaryChips as c (c.key)}
          <span class="sb-active-chip {c.tone}">
            <span>{c.label}</span>
            <button type="button" onclick={c.remove} aria-label="解除">×</button>
          </span>
        {/each}
        <button type="button" class="sb-mini-reset" onclick={() => store.resetFilters()}>すべて解除</button>
      </div>
    {/if}

    <!-- Floating Popover Filter Card -->
    {#if popoverOpen}
      <div class="sb-popover" onclick={() => (dsOpen = false)}>
        <div class="sb-filter-head">
          <div class="sb-filter-title">
            <svg class="ico blue" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M3 4h18l-7 8v6l-4 2v-8L3 4z" stroke-linejoin="round" />
            </svg>
            <span>フィルター / 検索</span>
            {#if activeFilterCount > 0}
              <span class="sb-trigger-badge">{activeFilterCount}</span>
            {/if}
          </div>
          <div class="sb-pop-actions">
            {#if hasAnyFilter}
              <button type="button" class="sb-reset-btn" onclick={() => store.resetFilters()}>リセット</button>
            {/if}
            <button type="button" class="sb-close-btn" onclick={() => (popoverOpen = false)} aria-label="閉じる">×</button>
          </div>
        </div>

        <!-- 対象 App (複数選択) -->
        <div class="sb-sec">
          <div class="sb-sec-title">対象 App (複数選択)</div>
          <div class="sb-pill-wrap">
            <button
              type="button"
              class="sb-pill"
              class:active={store.selectedApps.size === 0}
              onclick={() => store.clearAppFilter()}
            >
              すべて
            </button>

            {#each APP_PILLS as app (app.id)}
              {@const active = store.selectedApps.has(app.id)}
              <button
                type="button"
                class="sb-pill"
                class:active
                class:sf-pill={app.accent === "sf"}
                onclick={() => store.toggleAppFilter(app.id)}
              >
                {#if app.icon === "shield"}
                  <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M12 3l7 3v5c0 4.5-3 8.2-7 10-4-1.8-7-5.5-7-10V6l7-3z" />
                  </svg>
                {:else if app.icon === "phone"}
                  <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <rect x="7" y="2" width="10" height="20" rx="2" />
                    <path d="M11 18h2" />
                  </svg>
                {:else if app.icon === "monitor"}
                  <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <rect x="2" y="3" width="20" height="14" rx="2" />
                    <path d="M8 21h8M12 17v4" />
                  </svg>
                {:else if app.icon === "plus"}
                  <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                    <path d="M12 5v14M5 12h14" />
                  </svg>
                {:else if app.icon === "user"}
                  <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <circle cx="12" cy="8" r="4" />
                    <path d="M5 20c0-3.5 3.1-6 7-6s7 2.5 7 6" />
                  </svg>
                {:else if app.icon === "bolt"}
                  <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M13 2L4 14h7l-1 8 9-12h-7l1-8z" stroke-linejoin="round" />
                  </svg>
                {:else if app.icon === "cloud"}
                  <svg class="ico sky" viewBox="0 0 24 24" fill="currentColor">
                    <path d="M6.5 19h11a4.5 4.5 0 0 0 .9-8.9A6 6 0 0 0 6.8 8.3 4.5 4.5 0 0 0 6.5 19z" />
                  </svg>
                {/if}
                <span>{app.label}</span>
              </button>
            {/each}
          </div>
        </div>

        <!-- DB 操作 -->
        <div class="sb-sec">
          <div class="sb-sec-title">DB 操作</div>
          <div class="sb-pill-wrap">
            {#each DB_OP_FILTERS as f (f.id)}
              <button
                type="button"
                class="sb-pill"
                class:active={store.quickFilters.has(f.id)}
                onclick={() => store.toggleQuickFilter(f.id)}
              >
                {#if f.icon === "db_write"}
                  <svg class="ico orange" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <ellipse cx="12" cy="5" rx="8" ry="3" />
                    <path d="M4 5v14c0 1.7 3.6 3 8 3s8-1.3 8-3V5" />
                    <path d="M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3" />
                  </svg>
                {:else}
                  <svg class="ico green" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7z" />
                    <circle cx="12" cy="12" r="3" />
                  </svg>
                {/if}
                <span>{f.label}</span>
              </button>
            {/each}
          </div>
        </div>

        <!-- 通知・外部連携 -->
        <div class="sb-sec">
          <div class="sb-sec-title">通知・外部連携</div>
          <div class="sb-pill-wrap">
            {#each INTEGRATION_FILTERS as f (f.id)}
              <button
                type="button"
                class="sb-pill"
                class:active={store.quickFilters.has(f.id)}
                onclick={() => store.toggleQuickFilter(f.id)}
              >
                {#if f.icon === "email"}
                  <svg class="ico blue" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <rect x="3" y="5" width="18" height="14" rx="2" />
                    <path d="M3 7l9 6 9-6" />
                  </svg>
                {:else if f.icon === "push"}
                  <svg class="ico purple" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9" />
                    <path d="M13.73 21a2 2 0 0 1-3.46 0" />
                  </svg>
                {:else if f.icon === "lambda"}
                  <svg class="ico amber" viewBox="0 0 24 24" fill="currentColor">
                    <path d="M13 2L4 14h7l-1 8 9-12h-7l1-8z" />
                  </svg>
                {:else if f.icon === "sf"}
                  <svg class="ico sky" viewBox="0 0 24 24" fill="currentColor">
                    <path d="M6.5 19h11a4.5 4.5 0 0 0 .9-8.9A6 6 0 0 0 6.8 8.3 4.5 4.5 0 0 0 6.5 19z" />
                  </svg>
                {:else if f.icon === "s3"}
                  <svg class="ico green" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M5 7h14l-1.5 12a2 2 0 0 1-2 1.8h-7a2 2 0 0 1-2-1.8L5 7z" />
                    <path d="M4 7c0-1.1 3.6-2 8-2s8 .9 8 2" />
                  </svg>
                {:else if f.icon === "opensearch"}
                  <svg class="ico blue" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <circle cx="11" cy="11" r="7" />
                    <path d="M21 21l-4.35-4.35" />
                  </svg>
                {:else if f.icon === "eventbridge"}
                  <svg class="ico pink" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <circle cx="12" cy="12" r="9" />
                    <path d="M12 7v5l3 2" />
                  </svg>
                {:else if f.icon === "sqs"}
                  <svg class="ico rose" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <rect x="4" y="4" width="16" height="16" rx="2" />
                    <path d="M8 9h8M8 12h8M8 15h8" />
                  </svg>
                {/if}
                <span>{f.label}</span>
              </button>
            {/each}
          </div>
        </div>

        <!-- データソース (DB テーブル / SF オブジェクト) -->
        <div class="sb-sec sb-ds-wrap" onclick={(e) => e.stopPropagation()}>
          <div class="sb-sec-title">データソース (DB テーブル / SF オブジェクト)</div>

          {#if store.selectedDataSources.length > 0}
            <div class="sb-ds-chips">
              {#each store.selectedDataSources as ds (ds)}
                <span class="sb-ds-chip">
                  <span>{dsChipLabel(ds)}</span>
                  <button type="button" onclick={() => store.toggleDataSource(ds)}>×</button>
                </span>
              {/each}
            </div>
          {/if}

          <div class="sb-ds-input-box" class:focused={dsOpen}>
            <svg class="ico muted" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <ellipse cx="12" cy="5" rx="8" ry="3" />
              <path d="M4 5v14c0 1.7 3.6 3 8 3s8-1.3 8-3V5" />
              <path d="M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3" />
            </svg>
            <input
              type="text"
              class="sb-ds-input"
              placeholder="入力して複数選択..."
              bind:value={dsSearch}
              onfocus={() => (dsOpen = true)}
              onclick={() => (dsOpen = true)}
            />
          </div>

          {#if dsOpen}
            <div class="sb-ds-dropdown">
              {#if filteredSf.length > 0}
                <div class="sb-ds-group-title">
                  SALESFORCE オブジェクト (SOBJECT) ({filteredSf.length})
                </div>
                {#each filteredSf as item (item.name)}
                  {@const key = `sf:${item.name}`}
                  <label class="sb-ds-opt">
                    <input
                      type="checkbox"
                      checked={store.selectedDataSources.includes(key)}
                      onchange={() => store.toggleDataSource(key)}
                    />
                    <span class="sb-ds-label">
                      <span class="sb-ds-prefix">SF</span>
                      <span class="sb-ds-dot">・</span>
                      <span class="sb-ds-name">{item.name}</span>
                    </span>
                    <span class="sb-ds-cnt">{item.count}</span>
                  </label>
                {/each}
              {/if}

              {#if filteredDb.length > 0}
                <div class="sb-ds-group-title">
                  DB テーブル (MYSQL) ({filteredDb.length})
                </div>
                {#each filteredDb as item (item.name)}
                  {@const key = `db:${item.name}`}
                  <label class="sb-ds-opt">
                    <input
                      type="checkbox"
                      checked={store.selectedDataSources.includes(key)}
                      onchange={() => store.toggleDataSource(key)}
                    />
                    <span class="sb-ds-label">
                      <span class="sb-ds-prefix">DB</span>
                      <span class="sb-ds-dot">・</span>
                      <span class="sb-ds-name">{item.name}</span>
                    </span>
                    <span class="sb-ds-cnt">{item.count}</span>
                  </label>
                {/each}
              {/if}

              {#if filteredSf.length === 0 && filteredDb.length === 0}
                <div class="sb-ds-empty">該当するデータソースがありません</div>
              {/if}
            </div>
          {/if}
        </div>
      </div>
    {/if}
  </div>

  <!-- Stats bar -->
  <div class="sb-stats">
    <span>{displayTotal} 件の API を表示</span>
    {#if hasAnyFilter}
      <button
        type="button"
        class="sb-clear-all"
        onclick={() => {
          store.resetFilters();
          if (store.onlyFavorites) store.toggleOnlyFavorites();
          if (store.onlyRecent) store.toggleOnlyRecent();
          if (store.selectedTag) store.setSelectedTag(store.selectedTag);
        }}
      >
        クリア
      </button>
    {/if}
  </div>

  {#snippet routeCard(route, groupApp)}
    {@const active = store.selectedRouteId === route.id && store.activeScope === groupApp}
    {@const fav = store.isFavorite(route.id)}
    {@const tags = store.routeTags[route.id] || []}
    {@const miniBadges = routeMiniBadges(route)}
    <button
      type="button"
      class="sb-route-card"
      class:active
      onclick={() => store.selectRoute(route, groupApp)}
    >
      <div class="sb-route-top">
        <span class="sb-method {methodTone(route.method)}">{route.method}</span>
        <span class="sb-path" title={route.path}>{route.path}</span>
        <span
          role="button"
          tabindex="0"
          class="sb-star-btn"
          class:fav
          title={fav ? "取消收藏" : "收藏此 API"}
          onclick={(e) => {
            e.stopPropagation();
            store.toggleFavorite(route.id);
          }}
          onkeydown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              e.stopPropagation();
              store.toggleFavorite(route.id);
            }
          }}
        >
          {fav ? "★" : "☆"}
        </span>
      </div>

      {#if miniBadges.length > 0 || tags.length > 0}
        <div class="sb-mini-row">
          {#each miniBadges as b (b.key)}
            <span class="sb-mini {b.key}" title={b.title}>
              {#if b.key === "db_write"}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1">
                  <ellipse cx="12" cy="5" rx="8" ry="3" />
                  <path d="M4 5v14c0 1.7 3.6 3 8 3s8-1.3 8-3V5" />
                  <path d="M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3" />
                </svg>
              {:else if b.key === "db_read"}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1">
                  <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7z" />
                  <circle cx="12" cy="12" r="3" />
                </svg>
              {:else if b.key === "s3"}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1">
                  <path d="M5 7h14l-1.5 12a2 2 0 0 1-2 1.8h-7a2 2 0 0 1-2-1.8L5 7z" />
                  <path d="M4 7c0-1.1 3.6-2 8-2s8 .9 8 2" />
                </svg>
              {:else if b.key === "email"}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1">
                  <rect x="3" y="5" width="18" height="14" rx="2" />
                  <path d="M3 7l9 6 9-6" />
                </svg>
              {:else if b.key === "push"}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1">
                  <path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9" />
                </svg>
              {:else if b.key === "lambda"}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="currentColor">
                  <path d="M13 2L4 14h7l-1 8 9-12h-7l1-8z" />
                </svg>
              {:else if b.key === "sf"}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="currentColor">
                  <path d="M6.5 19h11a4.5 4.5 0 0 0 .9-8.9A6 6 0 0 0 6.8 8.3 4.5 4.5 0 0 0 6.5 19z" />
                </svg>
              {:else if b.key === "opensearch"}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1">
                  <circle cx="11" cy="11" r="7" />
                  <path d="M21 21l-4.35-4.35" />
                </svg>
              {:else if b.key === "eventbridge"}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1">
                  <circle cx="12" cy="12" r="9" />
                  <path d="M12 7v5l3 2" />
                </svg>
              {:else}
                <svg class="mini-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1">
                  <rect x="4" y="4" width="16" height="16" rx="2" />
                  <path d="M8 9h8M8 12h8M8 15h8" />
                </svg>
              {/if}
            </span>
          {/each}
          {#each tags as tg (tg)}
            <span class="sb-tag-badge">#{tg}</span>
          {/each}
        </div>
      {/if}

      {#if route.summary || route.operationId}
        <div class="sb-summary-row">
          <span class="sb-summary-tag">SUMMARY</span>
          <span class="sb-summary-txt">{route.summary || route.operationId}</span>
        </div>
      {/if}
    </button>
  {/snippet}

  <!-- Full-Height Grouped Route List -->
  <div class="sb-list">
    {#if store.loadingCatalog}
      <div class="sb-empty">API Catalog を読み込み中...</div>
    {:else if displayGroups.length === 0}
      <div class="sb-empty">条件に一致する API がありません</div>
    {:else}
        {#each displayGroups as group (group.app)}
          {@const collapsed = Boolean(collapsedGroups[group.app])}
          {@const iconKey = getAppIconKey(group.app)}
          <div class="sb-group">
            <button type="button" class="sb-group-head" onclick={() => toggleGroup(group.app)}>
              <span class="sb-group-left">
                <span class="sb-caret">{collapsed ? "▸" : "▾"}</span>
                <span class="sb-app-badge">
                  {#if iconKey === "shield"}
                    <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="M12 3l7 3v5c0 4.5-3 8.2-7 10-4-1.8-7-5.5-7-10V6l7-3z" />
                    </svg>
                  {:else if iconKey === "phone"}
                    <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <rect x="7" y="2" width="10" height="20" rx="2" />
                      <path d="M11 18h2" />
                    </svg>
                  {:else if iconKey === "monitor"}
                    <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <rect x="2" y="3" width="20" height="14" rx="2" />
                      <path d="M8 21h8M12 17v4" />
                    </svg>
                  {:else if iconKey === "cloud"}
                    <svg class="ico sky" viewBox="0 0 24 24" fill="currentColor">
                      <path d="M6.5 19h11a4.5 4.5 0 0 0 .9-8.9A6 6 0 0 0 6.8 8.3 4.5 4.5 0 0 0 6.5 19z" />
                    </svg>
                  {:else}
                    <svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="M13 2L4 14h7l-1 8 9-12h-7l1-8z" stroke-linejoin="round" />
                    </svg>
                  {/if}
                  <span>{group.app}</span>
                </span>
              </span>
              <span class="sb-group-cnt">{group.count}</span>
            </button>

            {#if !collapsed}
              <div class="sb-group-items">
                {#each group.items as route (`${group.app}:${route.id}`)}
                  {@render routeCard(route, group.app)}
                {/each}
              </div>
            {/if}
          </div>
        {/each}
    {/if}
  </div>
</aside>

<style>
  .sb-root {
    position: relative;
    width: 348px;
    min-width: 280px;
    max-width: 420px;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--pg-divider, #e2e8f0);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    flex-shrink: 0;
  }

  /* Compact Sticky Top Search + Popover Trigger */
  .sb-compact-bar {
    position: relative;
    padding: 10px 10px 9px;
    display: flex;
    flex-direction: column;
    gap: 7px;
    flex-shrink: 0;
    background: var(--pg-solid, #ffffff);
  }

  .sb-search-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .sb-search-box {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 34px;
    padding: 0 10px;
    border-radius: 10px;
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-bg-soft, #f8fafc);
    transition: border-color 0.12s ease, box-shadow 0.12s ease;
  }
  .sb-search-box:focus-within {
    border-color: #3b82f6;
    background: var(--pg-solid, #ffffff);
    box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.12);
  }

  .sb-search-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--pg-text, #0f172a);
    font-size: 12px;
  }
  .sb-search-input:focus {
    outline: none;
  }

  .sb-filter-trigger {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 34px;
    padding: 0 10px;
    border-radius: 10px;
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text-soft, #334155);
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
    white-space: nowrap;
    flex-shrink: 0;
    transition: all 0.12s ease;
  }
  .sb-filter-trigger:hover {
    border-color: #93c5fd;
    color: #2563eb;
    background: var(--pg-accent-soft, #eff6ff);
  }
  .sb-filter-trigger.open,
  .sb-filter-trigger.has-active {
    border-color: #60a5fa;
    background: var(--pg-accent-soft, #eff6ff);
    color: #2563eb;
  }

  .sb-trigger-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 999px;
    background: #2563eb;
    color: #ffffff;
    font-size: 10.5px;
    font-weight: 800;
  }

  .sb-active-chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }

  .sb-active-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 7px;
    font-size: 11px;
    font-weight: 700;
    background: var(--pg-accent-soft);
    border: 1px solid var(--pg-accent-border);
    color: var(--pg-accent-fg);
  }
  .sb-active-chip.qf {
    background: var(--pg-orange-bg);
    border-color: var(--pg-orange-border);
    color: var(--pg-orange-fg);
  }
  .sb-active-chip.ds {
    background: var(--pg-green-bg);
    border-color: var(--pg-green-border);
    color: var(--pg-green-fg);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .sb-active-chip button {
    border: none;
    background: transparent;
    color: inherit;
    cursor: pointer;
    padding: 0;
    font-size: 12.5px;
    line-height: 1;
  }

  .sb-mini-reset {
    border: none;
    background: transparent;
    color: var(--pg-muted);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    padding: 2px 4px;
  }
  .sb-mini-reset:hover {
    color: var(--pg-red-fg);
  }

  /* Floating Popover Filter Card */
  .sb-popover {
    position: absolute;
    left: 10px;
    top: calc(100% + 2px);
    width: 356px;
    max-width: calc(100vw - 24px);
    max-height: min(74vh, 560px);
    overflow-y: auto;
    z-index: 90;
    padding: 12px 13px 14px;
    border: 1.5px solid var(--pg-accent-border);
    border-radius: 14px;
    background: var(--pg-solid);
    box-shadow: var(--pg-shadow-pop);
    display: flex;
    flex-direction: column;
    gap: 11px;
  }

  .sb-filter-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--pg-border);
  }

  .sb-filter-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 800;
    color: var(--pg-accent-title);
  }

  .sb-pop-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .sb-reset-btn {
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text-soft);
    border-radius: 6px;
    padding: 2px 8px;
    font-size: 10.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .sb-reset-btn:hover {
    border-color: var(--pg-accent-border);
    color: var(--pg-text);
  }

  .sb-close-btn {
    border: none;
    background: transparent;
    color: var(--pg-muted);
    font-size: 18px;
    line-height: 1;
    padding: 2px 5px;
    border-radius: 6px;
    cursor: pointer;
  }
  .sb-close-btn:hover {
    background: var(--pg-panel);
    color: var(--pg-text);
  }

  .sb-sec {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .sb-sec-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    font-weight: 700;
    color: var(--pg-text-soft, #334155);
  }
  .sb-sec-title::before {
    content: "";
    display: inline-block;
    width: 3px;
    height: 12px;
    border-radius: 2px;
    background: #3b82f6;
  }

  .sb-pill-wrap {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .sb-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 27px;
    padding: 0 9px;
    border-radius: 8px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.12s ease;
  }
  .sb-pill:hover {
    border-color: var(--pg-accent-border);
    background: var(--pg-hover);
  }
  .sb-pill.active {
    background: var(--pg-accent-soft);
    border-color: var(--pg-accent-border);
    color: var(--pg-accent-fg);
    box-shadow: 0 0 0 1px rgba(59, 130, 246, 0.18);
  }
  .sb-pill.sf-pill {
    background: var(--pg-sky-bg);
    border-color: var(--pg-sky-border);
    color: var(--pg-sky-fg);
  }
  .sb-pill.sf-pill.active {
    filter: brightness(1.06);
  }

  .ico {
    width: 13px;
    height: 13px;
    flex-shrink: 0;
  }
  .ico.blue { color: #2563eb; }
  .ico.sky { color: #0284c7; }
  .ico.orange { color: #ea580c; }
  .ico.green { color: #059669; }
  .ico.purple { color: #7c3aed; }
  .ico.amber { color: #d97706; }
  .ico.pink { color: #db2777; }
  .ico.rose { color: #e11d48; }
  .ico.muted { color: #64748b; }

  /* DataSource Multi-Select inside Popover */
  .sb-ds-wrap {
    position: relative;
  }

  .sb-ds-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .sb-ds-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--pg-accent-soft);
    border: 1px solid var(--pg-accent-border);
    color: var(--pg-accent-fg);
    font-size: 11px;
    font-weight: 600;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .sb-ds-chip button {
    border: none;
    background: transparent;
    color: inherit;
    cursor: pointer;
    padding: 0;
    font-size: 13px;
    line-height: 1;
  }

  .sb-ds-input-box {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 33px;
    padding: 0 10px;
    border-radius: 10px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    transition: border-color 0.12s ease, box-shadow 0.12s ease;
  }
  .sb-ds-input-box.focused {
    border-color: #3b82f6;
    box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.14);
  }
  .sb-ds-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    font-size: 12px;
    color: var(--pg-text, #0f172a);
  }
  .sb-ds-input:focus {
    outline: none;
  }

  .sb-ds-dropdown {
    margin-top: 4px;
    max-height: 220px;
    overflow-y: auto;
    border-radius: 10px;
    border: 1px solid var(--pg-accent-border);
    background: var(--pg-solid);
    box-shadow: var(--pg-shadow-card);
    padding: 6px 0;
  }

  .sb-ds-group-title {
    padding: 6px 12px 4px;
    font-size: 10.5px;
    font-weight: 800;
    color: var(--pg-muted, #475569);
    letter-spacing: 0.02em;
  }

  .sb-ds-opt {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 12px;
    cursor: pointer;
    font-size: 12px;
    color: var(--pg-text, #0f172a);
  }
  .sb-ds-opt:hover {
    background: var(--pg-hover, #f1f5f9);
  }
  .sb-ds-opt input[type="checkbox"] {
    width: 14px;
    height: 14px;
    accent-color: #2563eb;
    margin: 0;
    flex-shrink: 0;
  }
  .sb-ds-label {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sb-ds-prefix {
    color: var(--pg-text-soft, #334155);
    font-weight: 600;
  }
  .sb-ds-dot {
    color: #94a3b8;
  }
  .sb-ds-name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sb-ds-cnt {
    font-size: 11.5px;
    color: var(--pg-muted, #64748b);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    flex-shrink: 0;
  }
  .sb-ds-empty {
    padding: 12px;
    text-align: center;
    font-size: 12px;
    color: var(--pg-muted, #64748b);
  }

  /* Stats Bar */
  .sb-stats {
    padding: 6px 14px;
    border-top: 1px solid var(--pg-border, #e2e8f0);
    border-bottom: 1px solid var(--pg-border, #e2e8f0);
    background: var(--pg-bg-soft, #f8fafc);
    font-size: 12px;
    font-weight: 600;
    color: var(--pg-muted, #475569);
    flex-shrink: 0;
  }

  /* Full-Height Scrollable Route List */
  .sb-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 10px 18px;
  }

  .sb-empty {
    padding: 28px 14px;
    text-align: center;
    font-size: 12px;
    color: var(--pg-muted, #64748b);
  }

  .sb-group {
    margin-bottom: 10px;
  }

  .sb-group-head {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 5px 6px;
    border: none;
    background: transparent;
    cursor: pointer;
    border-radius: 8px;
  }
  .sb-group-head:hover {
    background: var(--pg-hover, #f8fafc);
  }
  .sb-group-left {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .sb-caret {
    font-size: 10px;
    color: #2563eb;
    width: 10px;
    text-align: center;
  }
  .sb-app-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 9px;
    border-radius: 7px;
    background: var(--pg-indigo-bg);
    border: 1px solid var(--pg-indigo-border);
    color: var(--pg-indigo-fg);
    font-size: 10.5px;
    font-weight: 700;
    line-height: 1.2;
    letter-spacing: 0.01em;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "Hiragino Sans", sans-serif;
  }
  .sb-group-cnt {
    font-size: 12px;
    font-weight: 700;
    color: var(--pg-muted);
  }

  .sb-group-items {
    margin-left: 11px;
    padding-left: 10px;
    border-left: 1px dashed var(--pg-dash-line);
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 4px;
  }

  .sb-route-card {
    width: 100%;
    text-align: left;
    border: 1px solid transparent;
    border-radius: 10px;
    background: transparent;
    padding: 7px 9px;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-family: inherit;
    line-height: 1.35;
    transition: background 0.12s ease, border-color 0.12s ease;
  }
  .sb-route-card:hover {
    background: var(--pg-hover, #f8fafc);
    border-color: var(--pg-border, #e2e8f0);
  }
  .sb-route-card.active {
    background: var(--pg-accent-soft, #eff6ff);
    border-color: #93c5fd;
  }

  .sb-route-top {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .sb-method {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 44px;
    padding: 3px 6px;
    border-radius: 5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 10px;
    font-weight: 700;
    line-height: 1;
    letter-spacing: 0.02em;
    flex-shrink: 0;
  }
  .sb-method.post { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }
  .sb-method.put { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .sb-method.get { background: var(--pg-green-bg); color: var(--pg-green-fg); }
  .sb-method.delete { background: var(--pg-red-bg); color: var(--pg-red-fg); }
  .sb-method.patch { background: var(--pg-purple-bg); color: var(--pg-purple-fg); }
  .sb-method.other { background: var(--pg-panel); color: var(--pg-text-soft); }

  .sb-path {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
    font-weight: 500;
    color: var(--pg-text, #0f172a);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sb-mini-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
  }

  .sb-mini {
    width: 23px;
    height: 23px;
    border-radius: 6px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 1px solid transparent;
  }
  .mini-ico {
    width: 13px;
    height: 13px;
  }

  .sb-mini.db_read { background: var(--pg-green-bg); border-color: var(--pg-green-border); color: var(--pg-green-fg); }
  .sb-mini.db_write { background: var(--pg-orange-bg); border-color: var(--pg-orange-border); color: var(--pg-orange-fg); }
  .sb-mini.s3 { background: var(--pg-green-bg); border-color: var(--pg-green-border); color: var(--pg-green-fg); }
  .sb-mini.email { background: var(--pg-blue-bg); border-color: var(--pg-blue-border); color: var(--pg-blue-fg); }
  .sb-mini.push { background: var(--pg-purple-bg); border-color: var(--pg-purple-border); color: var(--pg-purple-fg); }
  .sb-mini.lambda { background: var(--pg-amber-bg); border-color: var(--pg-amber-border); color: var(--pg-amber-fg); }
  .sb-mini.sf { background: var(--pg-sky-bg); border-color: var(--pg-sky-border); color: var(--pg-sky-fg); }
  .sb-mini.opensearch { background: var(--pg-blue-bg); border-color: var(--pg-blue-border); color: var(--pg-blue-fg); }
  .sb-mini.eventbridge { background: var(--pg-pink-bg); border-color: var(--pg-pink-border); color: var(--pg-pink-fg); }
  .sb-mini.sqs { background: var(--pg-rose-bg); border-color: var(--pg-rose-border); color: var(--pg-rose-fg); }

  .sb-summary-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .sb-summary-tag {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 9px;
    font-weight: 700;
    line-height: 1.2;
    letter-spacing: 0.02em;
    color: var(--pg-muted, #64748b);
    background: var(--pg-panel, #f1f5f9);
    padding: 2px 5px;
    border-radius: 4px;
    flex-shrink: 0;
  }

  .sb-summary-txt {
    font-size: 11.5px;
    color: var(--pg-muted, #475569);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sb-quick-strip {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .sb-quick-pill {
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.14));
    background: var(--pg-panel, #f8fafc);
    color: var(--pg-text-soft, #475569);
    font-size: 10.5px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 999px;
    cursor: pointer;
  }

  .sb-quick-pill.star.active {
    background: rgba(245, 158, 11, 0.16);
    border-color: rgba(245, 158, 11, 0.45);
    color: #d97706;
  }

  .sb-quick-pill.tag.active,
  .sb-quick-pill.rec.active {
    background: rgba(59, 130, 246, 0.16);
    border-color: rgba(59, 130, 246, 0.45);
    color: #2563eb;
  }

  .sb-clear-all {
    margin-left: auto;
    border: none;
    background: transparent;
    color: #3b82f6;
    font-size: 11px;
    cursor: pointer;
    padding: 0 2px;
  }

  .sb-star-btn {
    margin-left: auto;
    font-size: 13px;
    line-height: 1;
    color: var(--pg-muted, #94a3b8);
    opacity: 0;
    transition: opacity 0.12s ease, transform 0.12s ease, color 0.12s ease;
    padding: 0 2px;
    flex-shrink: 0;
  }

  .sb-route-card:hover .sb-star-btn,
  .sb-star-btn.fav {
    opacity: 1;
  }

  .sb-star-btn.fav {
    color: #f59e0b;
  }

  .sb-star-btn:hover {
    transform: scale(1.15);
  }

  .sb-tag-badge {
    font-size: 10px;
    padding: 0 5px;
    border-radius: 4px;
    background: rgba(59, 130, 246, 0.12);
    color: #3b82f6;
    font-weight: 600;
  }

  .sb-pinned-head.fav {
    color: #d97706;
  }

  .sb-pinned-head.rec {
    color: #2563eb;
  }
</style>
