<script>
  import { t } from "../lib/i18n.svelte.js";
  import { isProdEnv } from "../lib/env.js";

  const DEFAULT_QUICK_PATHS = [
    { label: "Setup 首页", path: "/lightning/setup/SetupOneHome/home" },
    { label: "Object Manager", path: "/lightning/setup/ObjectManager/home" },
    { label: "Apex Classes", path: "/lightning/setup/ApexClasses/home" },
    { label: "Debug Logs", path: "/lightning/setup/ApexDebugLogs/home" },
    { label: "Developer Console", path: "/_ui/common/apex/debug/ApexCSIPage" },
  ];

  const DEFAULT_LOGIN_URLS = [
    { label: "Production", url: "https://login.salesforce.com" },
    { label: "Sandbox", url: "https://test.salesforce.com" },
  ];

  let {
    orgs = [],
    sfPreset = {},
    connectionScope = null,
    loading = false,
    busyTarget = "",
    onRefresh,
    onOpen,
    onRefreshToken,
    onDisplayOrg,
    onSetAlias,
    onSetDefault,
    onSetDefaultDevHub,
    onLoginWeb,
    onLogout,
    onDeleteScratch,
    onCopyText,
  } = $props();

  let query = $state("");
  let categoryFilter = $state("ALL");
  let hideExpired = $state(false);
  let scopeInitialized = false;

  $effect(() => {
    if (connectionScope && !scopeInitialized) {
      hideExpired = Boolean(connectionScope.hideExpired);
      scopeInitialized = true;
    }
  });

  let allowedCategories = $derived.by(() => {
    if (!connectionScope) return ["Org", "Sandbox", "Scratch", "DevHub"];
    const list = [];
    if (connectionScope.includeProduction) list.push("Org");
    if (connectionScope.includeSandbox) list.push("Sandbox");
    if (connectionScope.includeScratch) list.push("Scratch");
    if (connectionScope.includeDevHub) list.push("DevHub");
    return list;
  });
  let loginModalOpen = $state(false);
  let newAlias = $state("");
  let newInstanceUrl = $state("https://login.salesforce.com");
  let setDefaultOnLogin = $state(false);
  let setDevHubOnLogin = $state(false);
  let selectedUsername = $state("");
  let orgOrder = $state([]);
  let draggingUsername = $state("");
  let dragOverUsername = $state("");

  const ORDER_STORAGE_KEY = "yobuzo_sf_org_order";

  function loadOrgOrder() {
    try {
      const raw = localStorage.getItem(ORDER_STORAGE_KEY);
      const parsed = raw ? JSON.parse(raw) : [];
      if (Array.isArray(parsed)) orgOrder = parsed.map(String);
    } catch {
      orgOrder = [];
    }
  }

  function saveOrgOrder(order) {
    orgOrder = order;
    try {
      localStorage.setItem(ORDER_STORAGE_KEY, JSON.stringify(order));
    } catch {
      // ignore storage errors
    }
  }

  loadOrgOrder();

  function handleOrgDragStart(username, event) {
    draggingUsername = username;
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", username);
  }

  function handleOrgDragOver(username, event) {
    if (!draggingUsername || draggingUsername === username) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
    dragOverUsername = username;
  }

  function handleOrgDrop(targetUsername, event) {
    event.preventDefault();
    const src = draggingUsername || event.dataTransfer.getData("text/plain");
    draggingUsername = "";
    dragOverUsername = "";
    if (!src || src === targetUsername) return;

    // Build complete ordered username list from current orgs
    const allUsers = orgs.map((o) => o.username);
    const merged = [
      ...orgOrder.filter((u) => allUsers.includes(u)),
      ...allUsers.filter((u) => !orgOrder.includes(u)),
    ];
    const fromIdx = merged.indexOf(src);
    const toIdx = merged.indexOf(targetUsername);
    if (fromIdx < 0 || toIdx < 0) return;
    const [moved] = merged.splice(fromIdx, 1);
    merged.splice(toIdx, 0, moved);
    saveOrgOrder(merged);
  }

  function handleOrgDragEnd() {
    draggingUsername = "";
    dragOverUsername = "";
  }

  function handleDeleteLocalOrg(org, target) {
    if (org.isScratch) {
      confirmDeleteTarget = "";
      invalidateDetailCache(target);
      onDeleteScratch?.(target);
      if (detailOrg?.target === target) detailOrg = null;
      return;
    }
    confirmDeleteTarget = "";
    invalidateDetailCache(target);
    onLogout?.(target);
    if (detailOrg?.target === target) detailOrg = null;
  }

  let detailOrg = $state(null);
  let detailCache = $state({});
  let detailLoading = $state(false);
  let detailLoadingTarget = $state("");
  let tokenVisible = $state(false);
  let aliasDraft = $state("");
  let confirmDeleteTarget = $state("");
  let openMenuTarget = $state("");

  function toggleOpenMenu(target, event) {
    event?.stopPropagation?.();
    openMenuTarget = openMenuTarget === target ? "" : target;
  }

  function closeOpenMenu() {
    openMenuTarget = "";
  }

  function quickPathKind(path) {
    const s = String(path || "").toLowerCase();
    if (s.includes("objectmanager")) return "objects";
    if (s.includes("apexclasses")) return "code";
    if (s.includes("debuglogs")) return "logs";
    if (s.includes("apexcsipage") || s.includes("console")) return "console";
    if (s.includes("setup")) return "setup";
    return "link";
  }

  function invalidateDetailCache(target) {
    if (!target || !detailCache[target]) return;
    const next = { ...detailCache };
    delete next[target];
    detailCache = next;
  }

  let quickPaths = $derived(
    sfPreset?.quickPaths?.length ? sfPreset.quickPaths : DEFAULT_QUICK_PATHS
  );
  let loginUrlPresets = $derived(
    sfPreset?.customLoginUrls?.length ? sfPreset.customLoginUrls : DEFAULT_LOGIN_URLS
  );

  let filtered = $derived.by(() => {
    const base = orgs.filter((org) => {
      if (categoryFilter !== "ALL" && org.category !== categoryFilter) {
        return false;
      }
      if (
        hideExpired &&
        org.connectedStatus &&
        !["connected", "unknown"].includes(org.connectedStatus.toLowerCase())
      ) {
        return false;
      }
      const q = query.trim().toLowerCase();
      if (!q) return true;
      return (
        (org.alias || "").toLowerCase().includes(q) ||
        org.username.toLowerCase().includes(q) ||
        (org.orgId || "").toLowerCase().includes(q)
      );
    });
    if (!orgOrder.length) return base;
    const orderMap = new Map(orgOrder.map((u, i) => [u, i]));
    return [...base].sort((a, b) => {
      const ia = orderMap.has(a.username) ? orderMap.get(a.username) : 999999;
      const ib = orderMap.has(b.username) ? orderMap.get(b.username) : 999999;
      return ia - ib;
    });
  });

  function statusClass(status) {
    const lower = (status || "").toLowerCase();
    if (lower === "connected") return "badge-ok";
    if (lower === "unknown") return "badge-muted";
    return "badge-err";
  }

  function categoryTone(org) {
    if (org.category === "Production" || isProdEnv(org.alias, org.username, org.instanceUrl)) return "prod";
    if (org.category === "Scratch") return "scratch";
    if (org.category === "DevHub") return "devhub";
    if (org.category === "Sandbox") return "sandbox";
    return "org";
  }

  function shortHost(url) {
    if (!url) return "";
    try {
      return new URL(url).host;
    } catch {
      return String(url).replace(/^https?:\/\//, "").split("/")[0];
    }
  }

  let categoryCounts = $derived.by(() => {
    const counts = { ALL: orgs.length };
    for (const c of allowedCategories) counts[c] = 0;
    for (const org of orgs) {
      counts[org.category] = (counts[org.category] || 0) + 1;
    }
    return counts;
  });

  function submitNewLogin(e) {
    e.preventDefault();
    onLoginWeb(
      newAlias.trim() || null,
      newInstanceUrl.trim() || null,
      setDefaultOnLogin,
      setDevHubOnLogin
    );
    loginModalOpen = false;
    newAlias = "";
    setDefaultOnLogin = false;
    setDevHubOnLogin = false;
  }

  async function openDetail(org, forceRefresh = false) {
    const target = org.alias || org.username;
    if (!forceRefresh && detailOrg?.target === target) {
      detailOrg = null;
      return;
    }
    tokenVisible = false;
    aliasDraft = org.alias || "";
    if (!forceRefresh && detailCache[target]) {
      detailOrg = detailCache[target];
      return;
    }
    detailLoading = true;
    detailLoadingTarget = target;
    try {
      const info = await onDisplayOrg?.(target);
      if (info) {
        const entry = {
          target,
          username: org.username,
          cachedAt: new Date().toLocaleTimeString([], { hour12: false }),
          ...info,
        };
        detailCache = { ...detailCache, [target]: entry };
        detailOrg = entry;
      }
    } finally {
      detailLoading = false;
      detailLoadingTarget = "";
    }
  }

  function handleQuickPathPick(target, path, event) {
    event?.stopPropagation?.();
    openMenuTarget = "";
    if (path) {
      onOpen(target, path);
    }
  }

  function maskToken(token) {
    if (!token) return "-";
    if (token.length <= 16) return "••••••••";
    return `${token.slice(0, 10)}••••••••${token.slice(-6)}`;
  }
</script>

<svelte:window onclick={closeOpenMenu} onkeydown={(e) => e.key === "Escape" && closeOpenMenu()} />

<div class="module-body">
  <div class="toolbar toolbar-wrap">
    <div class="toolbar-left">
      <input
        class="input search-input"
        type="text"
        placeholder={t("sfSearchPlaceholder")}
        bind:value={query}
      />
      <select class="input select-sm" bind:value={categoryFilter}>
        <option value="ALL">{t("sfAllCategories")}</option>
        {#each allowedCategories as cat}
          <option value={cat}>{cat}</option>
        {/each}
      </select>
      <label class="check-inline">
        <input type="checkbox" bind:checked={hideExpired} />
        <span>{t("sfHideExpired")}</span>
      </label>
    </div>

    <div class="toolbar-right">
      <button
        class="btn btn-ghost btn-icon-sq sf-act-key"
        onclick={() => (loginModalOpen = !loginModalOpen)}
        title={t("sfLoginNew")}
        aria-label={t("sfLoginNew")}
      >
        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <line x1="12" y1="5" x2="12" y2="19" />
          <line x1="5" y1="12" x2="19" y2="12" />
        </svg>
      </button>
      <button
        class="btn btn-ghost btn-icon-sq sf-act-refresh"
        onclick={() => onRefresh(true)}
        disabled={loading}
        title={loading ? t("sfLoading") : t("sfQuickRefresh")}
        aria-label={t("sfQuickRefresh")}
      >
        <svg class:spin={loading} viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M21 12a9 9 0 1 1-2.64-6.36" />
          <path d="M21 3v6h-6" />
        </svg>
      </button>
      <button
        class="btn btn-primary btn-icon-sq"
        onclick={() => onRefresh(false)}
        disabled={loading}
        title={loading ? t("ssoChecking") : t("sfCheckStatus")}
        aria-label={t("sfCheckStatus")}
      >
        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
          <path d="m9 12 2 2 4-4" />
        </svg>
      </button>
    </div>
  </div>

  {#if loading || detailLoading || busyTarget}
    <div class="sf-progress-line" role="progressbar" aria-label="sf command running">
      <div class="sf-progress-fill"></div>
    </div>
  {/if}

  {#if loginModalOpen}
    <div class="param-form" role="region" aria-label="Salesforce OAuth 登录">
      <div class="toolbar-left">
        <span class="muted-text">快捷环境:</span>
        {#each loginUrlPresets as preset}
          <button
            type="button"
            class="btn btn-sm {newInstanceUrl === preset.url ? 'btn-primary' : 'btn-ghost'}"
            onclick={() => (newInstanceUrl = preset.url)}
          >
            {preset.label}
          </button>
        {/each}
      </div>

      <div class="form-grid">
        <label class="field">
          <span>Alias (别名，可选)</span>
          <input class="input" bind:value={newAlias} placeholder="例如: yobuzo-stg" />
        </label>
        <label class="field field-wide">
          <span>Instance URL (登录地址 / My Domain)</span>
          <input
            class="input"
            bind:value={newInstanceUrl}
            placeholder="https://login.salesforce.com"
          />
        </label>
      </div>

      <div class="toolbar toolbar-wrap">
        <div class="toolbar-left">
          <label class="check-inline">
            <input type="checkbox" bind:checked={setDefaultOnLogin} />
            <span>设为默认工作 Org (--set-default)</span>
          </label>
          <label class="check-inline">
            <input type="checkbox" bind:checked={setDevHubOnLogin} />
            <span>设为默认 DevHub</span>
          </label>
        </div>
        <div class="form-actions">
          <button type="button" class="btn btn-primary btn-sm" onclick={submitNewLogin}>拉起浏览器 OAuth 登录</button>
          <button type="button" class="btn btn-ghost btn-sm" onclick={() => (loginModalOpen = false)}>
            取消
          </button>
        </div>
      </div>
    </div>
  {/if}

  {#if detailOrg}
    {@const detailConnected = (detailOrg.connectedStatus || "").toLowerCase() === "connected"}
    <div class="sf-detail-card">
      <div class="sf-detail-head">
        <div class="sf-detail-title-wrap">
          <span class="sf-detail-ico">
            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M18 10h-1.26A8 8 0 1 0 9 20h9a5 5 0 0 0 0-10z" />
            </svg>
          </span>
          <div class="sf-detail-title-col">
            <div class="sf-detail-title-row">
              <strong>{detailOrg.target}</strong>
              <span class="badge {statusClass(detailOrg.connectedStatus)}">
                {detailConnected ? "● " : ""}{detailOrg.connectedStatus || "-"}
              </span>
            </div>
            <span class="sf-detail-sub">{detailOrg.username || ""}</span>
          </div>
        </div>
        <div class="sf-detail-head-actions">
          {#if detailOrg.cachedAt}
            <span class="sf-detail-time" title="缓存时间">{detailOrg.cachedAt}</span>
          {/if}
          <button
            type="button"
            class="btn btn-ghost btn-icon-sq"
            disabled={detailLoading}
            onclick={() => {
              const matched = orgs.find((o) => (o.alias || o.username) === detailOrg.target) || { alias: detailOrg.target, username: detailOrg.username };
              openDetail(matched, true);
            }}
            title="重新获取详情"
            aria-label="重新获取详情"
          >
            <svg class:spin={detailLoadingTarget === detailOrg.target} viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M21 12a9 9 0 1 1-2.64-6.36" />
              <path d="M21 3v6h-6" />
            </svg>
          </button>
          <button type="button" class="btn btn-ghost btn-icon-sq" onclick={() => (detailOrg = null)} title="关闭" aria-label="关闭">✕</button>
        </div>
      </div>

      <div class="sf-detail-kpis">
        <div class="sf-kpi">
          <span class="sf-kpi-lbl">Org ID</span>
          <div class="sf-kpi-val-row">
            <code class="sf-kpi-val" title={detailOrg.id || ""}>{detailOrg.id || "-"}</code>
            {#if detailOrg.id}
              <button type="button" class="sf-mini-copy" onclick={() => onCopyText?.(detailOrg.id)} title="复制 Org ID">⧉</button>
            {/if}
          </div>
        </div>
        <div class="sf-kpi">
          <span class="sf-kpi-lbl">API Version</span>
          <code class="sf-kpi-val">v{detailOrg.apiVersion || "-"}</code>
        </div>
        <div class="sf-kpi is-wide">
          <span class="sf-kpi-lbl">Instance URL</span>
          <div class="sf-kpi-val-row">
            <code class="sf-kpi-val" title={detailOrg.instanceUrl || ""}>{detailOrg.instanceUrl || "-"}</code>
            {#if detailOrg.instanceUrl}
              <button type="button" class="sf-mini-copy" onclick={() => onCopyText?.(detailOrg.instanceUrl)} title="复制 Instance URL">⧉</button>
            {/if}
          </div>
        </div>
      </div>

      <div class="sf-token-box">
        <div class="sf-token-head">
          <span class="sf-kpi-lbl">Access Token</span>
          <div class="sf-token-actions">
            {#if detailOrg.accessToken}
              <button type="button" class="btn btn-ghost btn-xs" onclick={() => (tokenVisible = !tokenVisible)}>
                {tokenVisible ? "隐藏" : "显示"}
              </button>
              <button type="button" class="btn btn-ghost btn-xs" onclick={() => onCopyText?.(detailOrg.accessToken)}>
                复制 Token
              </button>
            {/if}
            {#if detailOrg.sfdxAuthUrl}
              <button type="button" class="btn btn-ghost btn-xs" onclick={() => onCopyText?.(detailOrg.sfdxAuthUrl)}>
                复制 Auth URL
              </button>
            {/if}
          </div>
        </div>
        <code class="sf-token-val">{tokenVisible ? detailOrg.accessToken || "-" : maskToken(detailOrg.accessToken)}</code>
      </div>

      <div class="sf-alias-bar">
        <span class="sf-kpi-lbl">Alias</span>
        <input
          class="input sf-alias-input"
          bind:value={aliasDraft}
          placeholder="输入新 Alias 名称..."
        />
        <button
          type="button"
          class="btn btn-primary btn-sm"
          onclick={() => onSetAlias?.(aliasDraft, detailOrg.username)}
          disabled={!aliasDraft.trim() || busyTarget === detailOrg.target}
        >
          保存 Alias
        </button>
      </div>

      <div class="sf-detail-danger-row">
        <span class="sf-danger-desc">仅从本地 sf 注册信息中移除，不影响云端组织</span>
        <div class="sf-detail-danger-zone">
          {#if confirmDeleteTarget === detailOrg.target}
            {@const matchedOrg = orgs.find((o) => (o.alias || o.username) === detailOrg.target) || { alias: detailOrg.target, username: detailOrg.username, isScratch: false }}
            <span class="sf-danger-hint">确定移除？</span>
            <button
              type="button"
              class="btn btn-danger btn-sm"
              disabled={busyTarget === detailOrg.target}
              onclick={() => handleDeleteLocalOrg(matchedOrg, detailOrg.target)}
            >
              确认删除
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => (confirmDeleteTarget = "")}
            >
              取消
            </button>
          {:else}
            <button
              type="button"
              class="btn btn-danger btn-sm sf-detail-del-btn"
              disabled={busyTarget === detailOrg.target}
              onclick={() => (confirmDeleteTarget = detailOrg.target)}
              title="从本地 sf 注册信息中删除（不影响云端组织）"
            >
              <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <polyline points="3 6 5 6 21 6" />
                <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
              </svg>
              <span>从本地删除</span>
            </button>
          {/if}
        </div>
      </div>
    </div>
  {/if}

  <div class="sf-cat-chips">
    <button
      type="button"
      class="sf-cat-chip"
      class:is-active={categoryFilter === "ALL"}
      onclick={() => (categoryFilter = "ALL")}
    >
      {t("sfAllCategories")} <span class="sf-chip-cnt">({categoryCounts.ALL || 0})</span>
    </button>
    {#each allowedCategories as cat}
      <button
        type="button"
        class="sf-cat-chip is-{cat.toLowerCase()}"
        class:is-active={categoryFilter === cat}
        onclick={() => (categoryFilter = categoryFilter === cat ? "ALL" : cat)}
      >
        {cat} <span class="sf-chip-cnt">({categoryCounts[cat] || 0})</span>
      </button>
    {/each}
  </div>

  {#if filtered.length === 0}
    <div class="empty-state">
      {loading ? t("sfLoading") : t("sfEmpty")}
    </div>
  {:else}
    <div class="sf-card-list">
      {#each filtered as org (org.username)}
        {@const target = org.alias || org.username}
        {@const isSelected = selectedUsername === org.username}
        {@const isDefault = org.isDefaultUsername}
        {@const tone = categoryTone(org)}
        {@const isProd = tone === "prod"}
        {@const isConnected = (org.connectedStatus || "").toLowerCase() === "connected"}
        {@const isBusyCard = busyTarget === target || detailLoadingTarget === target}
        <div
          class="item-card sf-org-card tone-{tone}"
          class:is-connected={isConnected}
          class:is-expired={!isConnected && (org.connectedStatus || "").toLowerCase() !== "unknown"}
          class:is-active={isConnected && isDefault}
          class:is-default={isDefault}
          class:is-selected={isSelected}
          class:is-prod-card={isProd}
          class:is-busy={isBusyCard}
          class:is-dragging={draggingUsername === org.username}
          class:is-drag-over={dragOverUsername === org.username}
          draggable="true"
          ondragstart={(e) => handleOrgDragStart(org.username, e)}
          ondragover={(e) => handleOrgDragOver(org.username, e)}
          ondrop={(e) => handleOrgDrop(org.username, e)}
          ondragend={handleOrgDragEnd}
          onclick={() => (selectedUsername = org.username)}
          role="presentation"
        >
          <span class="sf-drag-handle" title="拖拽排序" aria-hidden="true">⋮⋮</span>
          <div class="sf-card-ico tone-{tone}" title={org.category}>
            <span
              class="sf-ico-status-dot"
              class:is-ok={isConnected}
              class:is-err={!isConnected && (org.connectedStatus || "").toLowerCase() !== "unknown"}
              title={org.connectedStatus}
            ></span>
            {#if isProd}
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
              </svg>
            {:else if tone === "scratch"}
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M10 2v7.31L4.26 19.3a2 2 0 0 0 1.74 3h12a2 2 0 0 0 1.74-3L14 9.31V2" />
                <line x1="8.5" y1="2" x2="15.5" y2="2" />
              </svg>
            {:else if tone === "devhub"}
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="4" y="4" width="16" height="16" rx="2" />
                <rect x="9" y="9" width="6" height="6" />
              </svg>
            {:else}
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M18 10h-1.26A8 8 0 1 0 9 20h9a5 5 0 0 0 0-10z" />
              </svg>
            {/if}
          </div>

          <div class="item-main">
            <div class="item-title-row">
              {#if isProd}
                <span class="badge-prod">{t("prodEnvBadge")}</span>
              {/if}
              <span class="item-title">{org.alias || org.username}</span>
              {#if org.isDefaultUsername}
                <span class="sf-default-pill">★ 默认</span>
              {/if}
              {#if org.isDefaultDevHubUsername}
                <span class="sf-devhub-pill">DevHub</span>
              {/if}
              <span class="badge {statusClass(org.connectedStatus)}">
                {isConnected ? "● " : ""}{org.connectedStatus}
              </span>
              {#if isBusyCard}
                <span class="sf-busy-pill">
                  <span class="sf-mini-spinner"></span>
                  执行中...
                </span>
              {/if}
            </div>

            <div class="sf-meta-chips">
              <span class="sf-chip is-cat tone-{tone}">{org.category}</span>
              {#if org.alias}
                <span class="sf-chip is-user" title={`Username: ${org.username}`}>{org.username}</span>
              {/if}
              {#if org.instanceUrl}
                <span class="sf-chip is-host" title={org.instanceUrl}>{shortHost(org.instanceUrl)}</span>
              {/if}
              {#if org.expirationDate}
                <span class="sf-chip is-exp" title={`到期时间: ${org.expirationDate}`}>⏳ {org.expirationDate}</span>
              {/if}
            </div>
          </div>

          <div class="row-actions sf-row-actions">
            <button
              class="btn btn-sm btn-icon-sq sf-act-refresh"
              onclick={(e) => { e.stopPropagation(); selectedUsername = org.username; invalidateDetailCache(target); onRefreshToken?.(target); }}
              disabled={busyTarget === target}
              title={t("sfRefreshToken")}
              aria-label={t("sfRefreshToken")}
            >
              <svg class:spin={busyTarget === target} viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M21 12a9 9 0 1 1-2.64-6.36" />
                <path d="M21 3v6h-6" />
              </svg>
            </button>
            <button
              class="btn btn-sm btn-icon-sq sf-act-info"
              class:is-open={detailOrg?.target === target}
              onclick={(e) => { e.stopPropagation(); selectedUsername = org.username; openDetail(org); }}
              disabled={detailLoading}
              title={t("sfDetails")}
              aria-label={t("sfDetails")}
            >
              {#if detailLoadingTarget === target}
                <span class="sf-mini-spinner"></span>
              {:else}
                <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <circle cx="12" cy="12" r="10" />
                  <line x1="12" y1="16" x2="12" y2="12" />
                  <line x1="12" y1="8" x2="12.01" y2="8" />
                </svg>
              {/if}
            </button>
            {#if !org.isDefaultUsername}
              <button
                class="btn btn-sm btn-icon-sq sf-act-star"
                onclick={(e) => { e.stopPropagation(); selectedUsername = org.username; onSetDefault(target); }}
                disabled={busyTarget === target}
                title={t("sfSetDefault")}
                aria-label={t("sfSetDefault")}
              >
                <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2" />
                </svg>
              </button>
            {/if}
            {#if org.isDevHub && !org.isDefaultDevHubUsername}
              <button
                class="btn btn-sm btn-icon-sq sf-act-hub"
                onclick={(e) => { e.stopPropagation(); selectedUsername = org.username; onSetDefaultDevHub?.(target); }}
                disabled={busyTarget === target}
                title={t("sfSetDevHub")}
                aria-label={t("sfSetDevHub")}
              >
                <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <rect x="4" y="4" width="16" height="16" rx="2" />
                  <rect x="9" y="9" width="6" height="6" />
                </svg>
              </button>
            {/if}
            <button
              class="btn btn-sm btn-icon-sq sf-act-key"
              onclick={(e) => { e.stopPropagation(); selectedUsername = org.username; invalidateDetailCache(target); onLoginWeb(org.alias, org.instanceUrl, false, false); }}
              disabled={busyTarget === target}
              title={t("sfRelogin")}
              aria-label={t("sfRelogin")}
            >
              <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="8" cy="15" r="4" />
                <path d="M10.85 12.15 19 4" />
                <path d="m18 5 2 2" />
                <path d="m15 8 2 2" />
              </svg>
            </button>
            <div class="sf-open-split">
              <button
                type="button"
                class="btn btn-sm btn-primary sf-open-main"
                onclick={(e) => { e.stopPropagation(); selectedUsername = org.username; openMenuTarget = ""; onOpen(target); }}
                disabled={busyTarget === target}
                title={t("sfOpenWeb")}
                aria-label={t("sfOpenWeb")}
              >
                <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
                  <polyline points="15 3 21 3 21 9" />
                  <line x1="10" y1="14" x2="21" y2="3" />
                </svg>
              </button>
              <button
                type="button"
                class="sf-open-caret"
                onclick={(e) => { selectedUsername = org.username; toggleOpenMenu(target, e); }}
                disabled={busyTarget === target}
                title="打开指定页面 (Quick Path)"
                aria-label="打开指定页面"
                aria-expanded={openMenuTarget === target}
              >▾</button>

              {#if openMenuTarget === target}
                <div class="sf-qp-menu" role="menu" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === "Escape" && closeOpenMenu()} tabindex="-1">
                  {#each quickPaths as qp (qp.path)}
                    {@const qKind = quickPathKind(qp.path)}
                    <button
                      type="button"
                      class="sf-qp-item"
                      role="menuitem"
                      onclick={(e) => handleQuickPathPick(target, qp.path, e)}
                    >
                      <span class="sf-qp-ico kind-{qKind}">
                        {#if qKind === "setup"}
                          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <circle cx="12" cy="12" r="3" />
                            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.77 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
                          </svg>
                        {:else if qKind === "objects"}
                          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z" />
                            <polyline points="3.27 6.96 12 12.01 20.73 6.96" />
                            <line x1="12" y1="22.08" x2="12" y2="12" />
                          </svg>
                        {:else if qKind === "code"}
                          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <polyline points="16 18 22 12 16 6" />
                            <polyline points="8 6 2 12 8 18" />
                          </svg>
                        {:else if qKind === "logs"}
                          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
                            <polyline points="14 2 14 8 20 8" />
                            <line x1="16" y1="13" x2="8" y2="13" />
                            <line x1="16" y1="17" x2="8" y2="17" />
                          </svg>
                        {:else if qKind === "console"}
                          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <polyline points="4 17 10 11 4 5" />
                            <line x1="12" y1="19" x2="20" y2="19" />
                          </svg>
                        {:else}
                          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
                            <polyline points="15 3 21 3 21 9" />
                            <line x1="10" y1="14" x2="21" y2="3" />
                          </svg>
                        {/if}
                      </span>
                      <span class="sf-qp-text">
                        <strong>{qp.label}</strong>
                        <small>{qp.path}</small>
                      </span>
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .sf-cat-chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .sf-cat-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 9px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    border: 1px solid var(--border);
    background: var(--card);
    color: var(--muted);
    cursor: pointer;
    transition: all 0.14s ease;
  }
  .sf-cat-chip:hover { color: var(--text); border-color: var(--text); }
  .sf-cat-chip.is-active { background: var(--text); color: var(--panel); border-color: var(--text); }
  .sf-cat-chip.is-sandbox.is-active { background: #2563eb; border-color: #2563eb; color: #fff; }
  .sf-cat-chip.is-scratch.is-active { background: #7c3aed; border-color: #7c3aed; color: #fff; }
  .sf-cat-chip.is-devhub.is-active { background: #d97706; border-color: #d97706; color: #fff; }
  .sf-cat-chip.is-org.is-active { background: #059669; border-color: #059669; color: #fff; }
  .sf-chip-cnt { opacity: 0.8; font-weight: 500; }

  .sf-card-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .sf-org-card {
    display: flex;
    align-items: center;
    gap: 10px;
    border-left: 3px solid var(--border);
  }
  .sf-org-card.tone-sandbox { border-left-color: #3b82f6; }
  .sf-org-card.tone-scratch { border-left-color: #8b5cf6; }
  .sf-org-card.tone-devhub { border-left-color: #f59e0b; }
  .sf-org-card.tone-org { border-left-color: #10b981; }
  .sf-org-card.tone-prod { border-left-color: var(--err); }
  .sf-org-card.is-connected {
    background: color-mix(in srgb, #10b981 5%, var(--card));
    border-color: color-mix(in srgb, #10b981 35%, var(--border));
  }
  .sf-org-card.is-expired {
    opacity: 0.78;
  }
  .sf-org-card.is-default {
    box-shadow: 0 0 0 1px rgba(245, 158, 11, 0.45);
  }

  .sf-card-ico {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    border-radius: 8px;
    flex-shrink: 0;
    border: 1px solid var(--border);
  }
  .sf-ico-status-dot {
    position: absolute;
    right: -3px;
    bottom: -3px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--muted);
    border: 2px solid var(--panel);
  }
  .sf-ico-status-dot.is-ok {
    background: #10b981;
    box-shadow: 0 0 0 2px rgba(16, 185, 129, 0.25);
  }
  .sf-ico-status-dot.is-err {
    background: #ef4444;
  }
  .sf-card-ico.tone-sandbox { background: rgba(59, 130, 246, 0.14); border-color: rgba(59, 130, 246, 0.4); color: #2563eb; }
  .sf-card-ico.tone-scratch { background: rgba(139, 92, 246, 0.14); border-color: rgba(139, 92, 246, 0.4); color: #7c3aed; }
  .sf-card-ico.tone-devhub { background: rgba(245, 158, 11, 0.15); border-color: rgba(245, 158, 11, 0.45); color: #d97706; }
  .sf-card-ico.tone-org { background: rgba(16, 185, 129, 0.14); border-color: rgba(16, 185, 129, 0.4); color: #059669; }
  .sf-card-ico.tone-prod { background: rgba(239, 68, 68, 0.15); border-color: rgba(239, 68, 68, 0.45); color: #ef4444; }

  .sf-default-pill {
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 700;
    background: rgba(245, 158, 11, 0.18);
    color: #d97706;
    border: 1px solid rgba(245, 158, 11, 0.45);
  }
  .sf-devhub-pill {
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    background: rgba(99, 102, 241, 0.16);
    color: #6366f1;
    border: 1px solid rgba(99, 102, 241, 0.4);
  }

  .sf-meta-chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    margin-top: 4px;
  }
  .sf-chip {
    display: inline-flex;
    align-items: center;
    padding: 1px 6px;
    border-radius: 999px;
    font-size: 10.5px;
    font-family: ui-monospace, monospace;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--muted);
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sf-chip.is-cat.tone-sandbox { background: rgba(59, 130, 246, 0.12); border-color: rgba(59, 130, 246, 0.35); color: #2563eb; font-weight: 600; }
  .sf-chip.is-cat.tone-scratch { background: rgba(139, 92, 246, 0.12); border-color: rgba(139, 92, 246, 0.35); color: #7c3aed; font-weight: 600; }
  .sf-chip.is-cat.tone-devhub { background: rgba(245, 158, 11, 0.12); border-color: rgba(245, 158, 11, 0.35); color: #d97706; font-weight: 600; }
  .sf-chip.is-cat.tone-org { background: rgba(16, 185, 129, 0.12); border-color: rgba(16, 185, 129, 0.35); color: #059669; font-weight: 600; }
  .sf-chip.is-cat.tone-prod { background: rgba(239, 68, 68, 0.12); border-color: rgba(239, 68, 68, 0.35); color: #ef4444; font-weight: 600; }
  .sf-chip.is-user { color: var(--text); }
  .sf-chip.is-exp { background: rgba(245, 158, 11, 0.1); border-color: rgba(245, 158, 11, 0.3); color: #d97706; }

  .sf-star-btn:hover {
    color: #d97706 !important;
    border-color: rgba(245, 158, 11, 0.5) !important;
    background: rgba(245, 158, 11, 0.12) !important;
  }
  .sf-act-refresh {
    color: #0284c7 !important;
    background: rgba(2, 132, 199, 0.1) !important;
    border: 1px solid rgba(2, 132, 199, 0.32) !important;
  }
  .sf-act-refresh:hover {
    background: rgba(2, 132, 199, 0.2) !important;
    border-color: #0284c7 !important;
  }
  .sf-act-info {
    color: #2563eb !important;
    background: rgba(37, 99, 235, 0.1) !important;
    border: 1px solid rgba(37, 99, 235, 0.32) !important;
  }
  .sf-act-info:hover,
  .sf-act-info.is-open {
    color: #fff !important;
    background: #2563eb !important;
    border-color: #2563eb !important;
  }
  .sf-act-star {
    color: #d97706 !important;
    background: rgba(245, 158, 11, 0.12) !important;
    border: 1px solid rgba(245, 158, 11, 0.38) !important;
  }
  .sf-act-star:hover {
    color: #fff !important;
    background: #d97706 !important;
    border-color: #d97706 !important;
  }
  .sf-act-hub {
    color: #4f46e5 !important;
    background: rgba(79, 70, 229, 0.1) !important;
    border: 1px solid rgba(79, 70, 229, 0.32) !important;
  }
  .sf-act-hub:hover {
    color: #fff !important;
    background: #4f46e5 !important;
    border-color: #4f46e5 !important;
  }
  .sf-act-key {
    color: #059669 !important;
    background: rgba(16, 185, 129, 0.11) !important;
    border: 1px solid rgba(16, 185, 129, 0.35) !important;
  }
  .sf-act-key:hover {
    color: #fff !important;
    background: #059669 !important;
    border-color: #059669 !important;
  }
  .sf-drag-handle {
    cursor: grab;
    color: var(--muted);
    user-select: none;
    font-size: 13px;
    line-height: 1;
    padding: 0 2px;
    opacity: 0.55;
    flex-shrink: 0;
  }
  .sf-org-card:hover .sf-drag-handle {
    opacity: 1;
  }
  .sf-org-card.is-dragging {
    opacity: 0.45;
  }
  .sf-org-card.is-drag-over {
    outline: 2px dashed var(--accent);
    outline-offset: 2px;
  }
  .sf-open-split {
    position: relative;
    display: inline-flex;
    align-items: stretch;
    border-radius: 6px;
    overflow: visible;
    flex-shrink: 0;
  }
  .sf-open-main {
    border-top-right-radius: 0 !important;
    border-bottom-right-radius: 0 !important;
    padding: 0 8px !important;
    min-height: 28px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .sf-open-caret {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    min-height: 28px;
    padding: 0;
    border: 1px solid var(--accent);
    border-left: 1px solid rgba(255, 255, 255, 0.35);
    border-top-right-radius: 6px;
    border-bottom-right-radius: 6px;
    background: var(--accent);
    color: #fff;
    font-size: 11px;
    cursor: pointer;
  }
  .sf-open-caret:hover {
    filter: brightness(1.08);
  }
  .sf-qp-menu {
    position: absolute;
    top: calc(100% + 5px);
    right: 0;
    z-index: 60;
    min-width: 230px;
    padding: 5px;
    border-radius: 9px;
    background: var(--panel);
    border: 1px solid var(--border);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.28);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .sf-qp-item {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 6px 8px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: background 0.12s ease;
  }
  .sf-qp-item:hover {
    background: color-mix(in srgb, var(--accent) 12%, var(--card));
  }
  .sf-qp-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border-radius: 6px;
    flex-shrink: 0;
  }
  .sf-qp-ico.kind-setup { background: rgba(37, 99, 235, 0.14); color: #2563eb; }
  .sf-qp-ico.kind-objects { background: rgba(124, 58, 237, 0.14); color: #7c3aed; }
  .sf-qp-ico.kind-code { background: rgba(5, 150, 105, 0.14); color: #059669; }
  .sf-qp-ico.kind-logs { background: rgba(217, 119, 6, 0.14); color: #d97706; }
  .sf-qp-ico.kind-console { background: rgba(79, 70, 229, 0.14); color: #4f46e5; }
  .sf-qp-ico.kind-link { background: rgba(2, 132, 199, 0.14); color: #0284c7; }
  .sf-qp-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 1px;
  }
  .sf-qp-text strong {
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
  }
  .sf-qp-text small {
    font-size: 10px;
    font-family: ui-monospace, monospace;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 175px;
  }
  .sf-progress-line {
    height: 3px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 18%, var(--border));
    overflow: hidden;
  }
  .sf-progress-fill {
    height: 100%;
    width: 36%;
    border-radius: 999px;
    background: linear-gradient(90deg, transparent, var(--accent), transparent);
    animation: sfIndeterminate 1.2s ease-in-out infinite;
  }
  @keyframes sfIndeterminate {
    0% { transform: translateX(-120%); }
    100% { transform: translateX(320%); }
  }
  .sf-org-card.is-busy {
    border-color: color-mix(in srgb, var(--accent) 55%, var(--border));
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 30%, transparent);
    animation: sfCardPulse 1.4s ease-in-out infinite;
  }
  @keyframes sfCardPulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.78; }
  }
  .sf-busy-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    background: rgba(59, 130, 246, 0.14);
    border: 1px solid rgba(59, 130, 246, 0.4);
    color: #3b82f6;
  }
  .sf-mini-spinner {
    display: inline-block;
    width: 11px;
    height: 11px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, currentColor 25%, transparent);
    border-top-color: currentColor;
    animation: sfSpin 0.7s linear infinite;
  }
  @keyframes sfSpin {
    to { transform: rotate(360deg); }
  }
  .sf-row-actions :global(button:active) {
    transform: scale(0.92);
  }
  .sf-detail-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--card);
    border: 1px solid color-mix(in srgb, var(--accent) 40%, var(--border));
    border-left: 4px solid #00a1e0;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.1);
  }
  .sf-detail-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--border);
  }
  .sf-detail-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }
  .sf-detail-time {
    font-size: 10.5px;
    font-family: ui-monospace, monospace;
    color: var(--muted);
    margin-right: 2px;
  }
  .sf-detail-title-wrap {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .sf-detail-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    border-radius: 8px;
    background: rgba(0, 161, 224, 0.14);
    border: 1px solid rgba(0, 161, 224, 0.4);
    color: #00a1e0;
    flex-shrink: 0;
  }
  .sf-detail-title-col {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .sf-detail-title-row {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
    font-size: 13.5px;
    color: var(--text);
  }
  .sf-detail-sub {
    font-size: 11px;
    font-family: ui-monospace, monospace;
    color: var(--muted);
  }
  .sf-detail-kpis {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    gap: 8px;
  }
  .sf-kpi {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 8px 10px;
    border-radius: 7px;
    background: var(--bg);
    border: 1px solid var(--border);
    min-width: 0;
  }
  .sf-kpi.is-wide {
    grid-column: span 2;
  }
  @media (max-width: 720px) {
    .sf-kpi.is-wide { grid-column: span 1; }
  }
  .sf-kpi-lbl {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }
  .sf-kpi-val-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .sf-kpi-val {
    font-size: 11.5px;
    font-family: ui-monospace, monospace;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sf-mini-copy {
    border: 1px solid var(--border);
    background: var(--panel);
    color: var(--muted);
    border-radius: 4px;
    padding: 0 5px;
    font-size: 11px;
    cursor: pointer;
    flex-shrink: 0;
    margin-left: auto;
  }
  .sf-mini-copy:hover {
    color: var(--accent);
    border-color: var(--accent);
  }
  .sf-token-box {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 8px 10px;
    border-radius: 7px;
    background: var(--bg);
    border: 1px dashed var(--border);
  }
  .sf-token-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .sf-token-actions {
    display: inline-flex;
    gap: 4px;
  }
  .sf-token-val {
    font-size: 11px;
    font-family: ui-monospace, monospace;
    color: var(--text);
    word-break: break-all;
  }
  .sf-alias-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding-top: 2px;
  }
  .sf-alias-input {
    flex: 1 1 180px;
    max-width: 280px;
    font-size: 12px;
    font-family: ui-monospace, monospace;
  }
  .sf-detail-danger-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    padding-top: 8px;
    border-top: 1px dashed var(--border);
  }
  .sf-danger-desc {
    font-size: 11px;
    color: var(--muted);
  }
  .sf-detail-danger-zone {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .sf-danger-hint {
    font-size: 11px;
    color: var(--err);
    font-weight: 600;
  }
  .sf-detail-del-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: #fff;
    background: var(--err);
    border-color: var(--err);
  }
  .sf-detail-del-btn:hover {
    filter: brightness(1.08);
  }
  .btn-xs {
    padding: 2px 7px;
    font-size: 11px;
  }
</style>
