<script>
  let {
    profiles = [],
    loading = false,
    verifyingMap = {},
    selectedProfile = "",
    onSelectProfile,
    onRefresh,
    onLogin,
    onLogout,
    onVerify,
  } = $props();

  let query = $state("");

  let filtered = $derived(
    profiles.filter((p) => {
      const q = query.trim().toLowerCase();
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.label.toLowerCase().includes(q) ||
        (p.region || "").toLowerCase().includes(q) ||
        (p.ssoAccountId || "").toLowerCase().includes(q) ||
        (p.ssoRoleName || "").toLowerCase().includes(q)
      );
    })
  );

  function formatRemaining(mins) {
    if (mins == null) return "";
    if (mins <= 0) return "已过期";
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return h > 0 ? `剩余 ${h}h ${m}m` : `剩余 ${m}m`;
  }
</script>

<div class="module-body">
  <div class="toolbar">
    <input
      class="input search-input"
      type="text"
      placeholder="筛选 Profile..."
      bind:value={query}
    />
    <button class="btn btn-ghost" onclick={onRefresh} disabled={loading}>
      {loading ? "检查中..." : "刷新状态"}
    </button>
  </div>

  {#if filtered.length === 0}
    <div class="empty-state">
      未找到匹配的 AWS Profile，请在 <code>~/.aws/config</code> 或 YAML 预设中配置。
    </div>
  {:else}
    <div class="list-stack">
      {#each filtered as profile (profile.name)}
        {@const isActive = profile.status === "valid"}
        {@const isSelected = selectedProfile === profile.name}
        <div
          class="item-card"
          class:is-active={isActive}
          class:is-starting={profile.loggingIn}
          class:is-selected={isSelected}
          onclick={() => onSelectProfile?.(profile.name)}
          role="presentation"
        >
          <div class="item-main">
            <div class="item-title-row">
              <span class="item-title">{profile.label}</span>
              {#if profile.label !== profile.name}
                <code class="tag tag-mono">{profile.name}</code>
              {/if}
              {#if profile.region}
                <span class="tag">{profile.region}</span>
              {/if}
              {#if profile.loggingIn}
                <span class="badge badge-warn">浏览器认证中...</span>
              {:else if profile.status === "valid"}
                <span class="badge badge-ok">
                  有效 · {formatRemaining(profile.remainingMinutes)}
                </span>
              {:else if profile.status === "expired"}
                <span class="badge badge-err">已过期</span>
              {:else}
                <span class="badge badge-muted">未检测到 SSO 缓存</span>
              {/if}
            </div>

            {#if profile.ssoAccountId || profile.ssoRoleName || profile.ssoSession}
              <div class="item-sub mono-sub">
                {#if profile.ssoSession}
                  Session: {profile.ssoSession}
                {/if}
                {#if profile.ssoSession && (profile.ssoAccountId || profile.ssoRoleName)}
                  <span> · </span>
                {/if}
                {#if profile.ssoAccountId}
                  Account: {profile.ssoAccountId}
                {/if}
                {#if profile.ssoAccountId && profile.ssoRoleName}
                  <span> · </span>
                {/if}
                {#if profile.ssoRoleName}
                  Role: {profile.ssoRoleName}
                {/if}
              </div>
            {/if}

            {#if profile.description}
              <div class="item-sub">{profile.description}</div>
            {/if}

            {#if profile.loggingIn && (profile.userCode || profile.authUrl)}
              <div class="auth-hint">
                {#if profile.userCode}
                  <span>验证码: <strong>{profile.userCode}</strong></span>
                {/if}
                {#if profile.authUrl}
                  <a href={profile.authUrl} target="_blank" rel="noreferrer">
                    打开认证页面
                  </a>
                {/if}
              </div>
            {/if}

            {#if profile.lastError}
              <div class="error-inline">{profile.lastError}</div>
            {/if}
          </div>

          <div class="item-actions">
            <button
              class="btn btn-sm {profile.status === 'expired' ? 'btn-primary' : 'btn-ghost'}"
              onclick={() => onLogin(profile.name)}
              disabled={profile.loggingIn}
            >
              {profile.loggingIn ? "登录中..." : profile.status === "valid" ? "重新登录" : "SSO 登录"}
            </button>
            {#if profile.status === "valid" && !profile.loggingIn}
              <button
                class="btn btn-sm btn-danger"
                onclick={() => onLogout?.(profile.name)}
                title="登出并清除本地 SSO 缓存，强制设为无效"
              >
                强制失效
              </button>
            {/if}
            <button
              class="btn btn-sm btn-ghost"
              onclick={() => onVerify(profile.name)}
              disabled={Boolean(verifyingMap[profile.name])}
              title="调用 aws sts get-caller-identity 实时校验"
            >
              {verifyingMap[profile.name] ? "校验中..." : "STS 校验"}
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>
