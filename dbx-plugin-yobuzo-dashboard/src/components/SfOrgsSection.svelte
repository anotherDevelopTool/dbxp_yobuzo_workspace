<script>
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
        placeholder="搜索 Alias / Username / Org ID..."
        bind:value={query}
      />
      <select class="input select-sm" bind:value={categoryFilter}>
        <option value="ALL">全部分类</option>
        {#each allowedCategories as cat}
          <option value={cat}>{cat}</option>
        {/each}
      </select>
      <label class="check-inline">
        <input type="checkbox" bind:checked={hideExpired} />
        <span>隐藏已过期</span>
      </label>
    </div>

    <div class="toolbar-right">
      <button class="btn btn-ghost" onclick={() => (loginModalOpen = !loginModalOpen)}>
        + 登录新组织
      </button>
      <button class="btn btn-ghost" onclick={() => onRefresh(true)} disabled={loading}>
        {loading ? "加载中..." : "快速刷新"}
      </button>
      <button class="btn btn-primary" onclick={() => onRefresh(false)} disabled={loading}>
        {loading ? "检查中..." : "检查连接状态"}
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
      {loading ? "正在读取 sf org list..." : "暂无匹配的 Salesforce 组织，点击「检查连接状态」或「登录新组织」。"}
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
            <tr
              class:is-active={isActive}
              class:is-selected={isSelected}
              onclick={() => (selectedUsername = org.username)}
            >
              <td>
                <div class="sf-name">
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
                <div class="row-actions">
                  <button
                    class="btn btn-sm btn-primary"
                    onclick={() => onOpen(target)}
                    disabled={busyTarget === target}
                  >
                    打开网页
                  </button>
                  <select
                    class="input select-sm quick-select"
                    onchange={(e) => handleQuickPathChange(target, e)}
                    disabled={busyTarget === target}
                    title="直达指定页面"
                  >
                    <option value="">直达页面 ▾</option>
                    {#each quickPaths as qp}
                      <option value={qp.path}>{qp.label}</option>
                    {/each}
                  </select>
                  <button
                    class="btn btn-sm btn-ghost"
                    onclick={() => onRefreshToken?.(target)}
                    disabled={busyTarget === target}
                    title="调用 sf org display 尝试刷新 Access Token"
                  >
                    {busyTarget === target ? "处理中..." : "刷 Token"}
                  </button>
                  <button
                    class="btn btn-sm btn-ghost"
                    onclick={() => openDetail(org)}
                    disabled={detailLoading}
                    title="查看 Org ID、Access Token 与修改 Alias"
                  >
                    详情
                  </button>
                  {#if !org.isDefaultUsername}
                    <button
                      class="btn btn-sm btn-ghost"
                      onclick={() => onSetDefault(target)}
                      disabled={busyTarget === target}
                    >
                      设为默认
                    </button>
                  {/if}
                  {#if org.isDevHub && !org.isDefaultDevHubUsername}
                    <button
                      class="btn btn-sm btn-ghost"
                      onclick={() => onSetDefaultDevHub?.(target)}
                      disabled={busyTarget === target}
                    >
                      设 DevHub
                    </button>
                  {/if}
                  <button
                    class="btn btn-sm btn-ghost"
                    onclick={() => onLoginWeb(org.alias, org.instanceUrl, false, false)}
                    disabled={busyTarget === target}
                  >
                    重登
                  </button>
                  {#if org.isScratch}
                    <button
                      class="btn btn-sm btn-danger"
                      onclick={() => onDeleteScratch?.(target)}
                      disabled={busyTarget === target}
                    >
                      删 Scratch
                    </button>
                  {:else}
                    <button
                      class="btn btn-sm btn-ghost"
                      onclick={() => onLogout(target)}
                      disabled={busyTarget === target}
                    >
                      登出
                    </button>
                  {/if}
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>
