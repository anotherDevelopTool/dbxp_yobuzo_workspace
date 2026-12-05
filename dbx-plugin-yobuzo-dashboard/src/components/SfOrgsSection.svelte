<script>
  let {
    orgs = [],
    loading = false,
    busyTarget = "",
    onRefresh,
    onOpen,
    onSetDefault,
    onLoginWeb,
    onLogout,
  } = $props();

  let query = $state("");
  let categoryFilter = $state("ALL");
  let loginModalOpen = $state(false);
  let newAlias = $state("");
  let newInstanceUrl = $state("");
  let selectedUsername = $state("");

  let filtered = $derived(
    orgs.filter((org) => {
      if (categoryFilter !== "ALL" && org.category !== categoryFilter) {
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
    onLoginWeb(newAlias.trim() || null, newInstanceUrl.trim() || null);
    loginModalOpen = false;
    newAlias = "";
    newInstanceUrl = "";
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
        <option value="Org">Org</option>
        <option value="Sandbox">Sandbox</option>
        <option value="Scratch">Scratch</option>
        <option value="DevHub">DevHub</option>
      </select>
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
      <div class="form-grid">
        <label class="field">
          <span>Alias (可选)</span>
          <input class="input" bind:value={newAlias} placeholder="例如: staging-sf" />
        </label>
        <label class="field field-wide">
          <span>Instance URL (可选，Sandbox 填 https://test.salesforce.com)</span>
          <input class="input" bind:value={newInstanceUrl} placeholder="https://login.salesforce.com" />
        </label>
      </div>
      <div class="form-actions">
        <button type="submit" class="btn btn-primary btn-sm">拉起浏览器登录</button>
        <button type="button" class="btn btn-ghost btn-sm" onclick={() => (loginModalOpen = false)}>
          取消
        </button>
      </div>
    </form>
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
                  {#if !org.isDefaultUsername}
                    <button
                      class="btn btn-sm btn-ghost"
                      onclick={() => onSetDefault(target)}
                      disabled={busyTarget === target}
                    >
                      设为默认
                    </button>
                  {/if}
                  <button
                    class="btn btn-sm btn-ghost"
                    onclick={() => onLoginWeb(org.alias, org.instanceUrl)}
                    disabled={busyTarget === target}
                  >
                    重登
                  </button>
                  <button
                    class="btn btn-sm btn-ghost"
                    onclick={() => onLogout(target)}
                    disabled={busyTarget === target}
                  >
                    登出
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
