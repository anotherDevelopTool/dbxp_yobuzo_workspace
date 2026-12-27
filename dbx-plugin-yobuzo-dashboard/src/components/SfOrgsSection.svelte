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

  let detailOrg = $state(null);
  let detailLoading = $state(false);
  let tokenVisible = $state(false);
  let aliasDraft = $state("");

  let quickPaths = $derived(
    sfPreset?.quickPaths?.length ? sfPreset.quickPaths : DEFAULT_QUICK_PATHS
  );
  let loginUrlPresets = $derived(
    sfPreset?.customLoginUrls?.length ? sfPreset.customLoginUrls : DEFAULT_LOGIN_URLS
  );

  let filtered = $derived(
    orgs.filter((org) => {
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
    })
  );

  function statusClass(status) {
    const lower = (status || "").toLowerCase();
    if (lower === "connected") return "badge-ok";
    if (lower === "unknown") return "badge-muted";
    return "badge-err";
  }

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

  async function openDetail(org) {
    const target = org.alias || org.username;
    if (detailOrg?.target === target) {
      detailOrg = null;
      return;
    }
    detailLoading = true;
    tokenVisible = false;
    aliasDraft = org.alias || "";
    try {
      const info = await onDisplayOrg?.(target);
      if (info) {
        detailOrg = { target, username: org.username, ...info };
      }
    } finally {
      detailLoading = false;
    }
  }

  function handleQuickPathChange(target, e) {
    const path = e.target.value;
    e.target.value = "";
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
        class="btn btn-ghost btn-icon-sq"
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
        class="btn btn-ghost btn-icon-sq"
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

  {#if loginModalOpen}
    <form class="param-form" onsubmit={submitNewLogin}>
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
          <button type="submit" class="btn btn-primary btn-sm">拉起浏览器 OAuth 登录</button>
          <button type="button" class="btn btn-ghost btn-sm" onclick={() => (loginModalOpen = false)}>
            取消
          </button>
        </div>
      </div>
    </form>
  {/if}

  {#if detailOrg}
    <div class="param-form detail-card">
      <div class="toolbar">
        <strong>组织详情：{detailOrg.target}</strong>
        <button class="btn btn-ghost btn-sm" onclick={() => (detailOrg = null)}>关闭</button>
      </div>
      <div class="detail-grid mono-sub">
        <div><span class="muted-text">Org ID:</span> {detailOrg.id || "-"}</div>
        <div><span class="muted-text">API Version:</span> {detailOrg.apiVersion || "-"}</div>
        <div><span class="muted-text">Status:</span> {detailOrg.connectedStatus || "-"}</div>
        <div><span class="muted-text">Instance:</span> {detailOrg.instanceUrl || "-"}</div>
        <div class="detail-wide">
          <span class="muted-text">Access Token:</span>
          <code>{tokenVisible ? detailOrg.accessToken || "-" : maskToken(detailOrg.accessToken)}</code>
          {#if detailOrg.accessToken}
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => (tokenVisible = !tokenVisible)}
            >
              {tokenVisible ? "隐藏" : "显示"}
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => onCopyText?.(detailOrg.accessToken)}
            >
              复制 Token
            </button>
          {/if}
          {#if detailOrg.sfdxAuthUrl}
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => onCopyText?.(detailOrg.sfdxAuthUrl)}
            >
              复制 Auth URL
            </button>
          {/if}
        </div>
      </div>

      <div class="toolbar toolbar-wrap">
        <div class="toolbar-left">
          <input
            class="input select-sm"
            bind:value={aliasDraft}
            placeholder="新 Alias 名称"
          />
          <button
            type="button"
            class="btn btn-ghost btn-sm"
            onclick={() => onSetAlias?.(aliasDraft, detailOrg.username)}
            disabled={!aliasDraft.trim()}
          >
            保存 Alias
          </button>
        </div>
        {#if detailOrg.instanceUrl}
          <button
            type="button"
            class="btn btn-ghost btn-sm"
            onclick={() => onCopyText?.(detailOrg.instanceUrl)}
          >
            复制 Instance URL
          </button>
        {/if}
      </div>
    </div>
  {/if}

  {#if filtered.length === 0}
    <div class="empty-state">
      {loading ? t("sfLoading") : t("sfEmpty")}
    </div>
  {:else}
    <div class="sf-table-wrap">
      <table class="sf-table">
        <thead>
          <tr>
            <th>Alias / Username</th>
            <th>类型</th>
            <th>状态</th>
            <th>到期时间</th>
            <th class="th-actions">操作</th>
          </tr>
        </thead>
        <tbody>
          {#each filtered as org (org.username)}
            {@const target = org.alias || org.username}
            {@const isSelected = selectedUsername === org.username}
            {@const isActive = org.isDefaultUsername}
            {@const isProd = org.category === "Production" || isProdEnv(org.alias, org.username, org.instanceUrl)}
            <tr
              class:is-active={isActive}
              class:is-selected={isSelected}
              class:is-prod-row={isProd}
              onclick={() => (selectedUsername = org.username)}
            >
              <td>
                <div class="sf-name">
                  {#if isProd}
                    <span class="badge-prod">{t("prodEnvBadge")}</span>
                  {/if}
                  <strong>{org.alias || org.username}</strong>
                  {#if org.isDefaultUsername}
                    <span class="badge badge-info">默认</span>
                  {/if}
                  {#if org.isDefaultDevHubUsername}
                    <span class="badge badge-info">DevHub</span>
                  {/if}
                </div>
                {#if org.alias}
                  <div class="sf-sub">{org.username}</div>
                {/if}
                {#if org.instanceUrl}
                  <div class="sf-sub">{org.instanceUrl}</div>
                {/if}
              </td>
              <td><span class="tag">{org.category}</span></td>
              <td>
                <span class="badge {statusClass(org.connectedStatus)}">
                  {org.connectedStatus}
                </span>
              </td>
              <td class="sf-sub">{org.expirationDate || "-"}</td>
              <td>
                <div class="row-actions sf-row-actions">
                  <select
                    class="input select-sm quick-select"
                    onchange={(e) => handleQuickPathChange(target, e)}
                    disabled={busyTarget === target}
                    title="Quick Path"
                  >
                    <option value="">▾</option>
                    {#each quickPaths as qp}
                      <option value={qp.path}>{qp.label}</option>
                    {/each}
                  </select>
                  <button
                    class="btn btn-sm btn-icon-sq btn-ghost"
                    onclick={() => onRefreshToken?.(target)}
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
                    class="btn btn-sm btn-icon-sq btn-ghost"
                    onclick={() => openDetail(org)}
                    disabled={detailLoading}
                    title={t("sfDetails")}
                    aria-label={t("sfDetails")}
                  >
                    <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <circle cx="12" cy="12" r="10" />
                      <line x1="12" y1="16" x2="12" y2="12" />
                      <line x1="12" y1="8" x2="12.01" y2="8" />
                    </svg>
                  </button>
                  {#if !org.isDefaultUsername}
                    <button
                      class="btn btn-sm btn-icon-sq btn-ghost"
                      onclick={() => onSetDefault(target)}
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
                      class="btn btn-sm btn-icon-sq btn-ghost"
                      onclick={() => onSetDefaultDevHub?.(target)}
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
                    class="btn btn-sm btn-icon-sq btn-ghost"
                    onclick={() => onLoginWeb(org.alias, org.instanceUrl, false, false)}
                    disabled={busyTarget === target}
                    title={t("sfRelogin")}
                    aria-label={t("sfRelogin")}
                  >
                    <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4" />
                      <polyline points="10 17 15 12 10 7" />
                      <line x1="15" y1="12" x2="3" y2="12" />
                    </svg>
                  </button>
                  {#if org.isScratch}
                    <button
                      class="btn btn-sm btn-icon-sq btn-danger"
                      onclick={() => onDeleteScratch?.(target)}
                      disabled={busyTarget === target}
                      title={t("sfDeleteScratch")}
                      aria-label={t("sfDeleteScratch")}
                    >
                      <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <polyline points="3 6 5 6 21 6" />
                        <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
                      </svg>
                    </button>
                  {:else}
                    <button
                      class="btn btn-sm btn-icon-sq btn-ghost"
                      onclick={() => onLogout(target)}
                      disabled={busyTarget === target}
                      title={t("sfLogout")}
                      aria-label={t("sfLogout")}
                    >
                      <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
                        <polyline points="16 17 21 12 16 7" />
                        <line x1="21" y1="12" x2="9" y2="12" />
                      </svg>
                    </button>
                  {/if}
                  <button
                    class="btn btn-sm btn-icon-sq btn-primary"
                    onclick={() => onOpen(target)}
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
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>
