<script>
  let {
    tunnels = [],
    awsProfiles = [],
    selectedProfile = "",
    busyMap = {},
    proxies = [],
    proxyBusy = false,
    onStart,
    onStop,
    onDelete,
    onSavePreset,
    onCopyText,
    onAwsLogin,
    onProxyStart,
    onProxyStop,
  } = $props();

  let showAllProfiles = $state(false);
  let proxyTunnelId = $state("");
  let proxyPort = $state(3305);
  let expandedProxyLogPort = $state(0);

  let proxyCandidates = $derived(
    tunnels.filter(
      (t) => !t.id.startsWith("__proxy_") && t.target?.trim() && t.remoteHost?.trim()
    )
  );

  $effect(() => {
    if (
      proxyCandidates.length > 0 &&
      (!proxyTunnelId || !proxyCandidates.some((t) => t.id === proxyTunnelId))
    ) {
      const preferred =
        proxyCandidates.find((t) => t.profile === selectedProfile) || proxyCandidates[0];
      proxyTunnelId = preferred.id;
      proxyPort = Number(preferred.localPort) || 3305;
    }
  });

  function onSelectProxyTunnel(id) {
    proxyTunnelId = id;
    const found = proxyCandidates.find((t) => t.id === id);
    if (found?.localPort) {
      proxyPort = Number(found.localPort);
    }
  }

  function submitStartProxy() {
    const t = proxyCandidates.find((c) => c.id === proxyTunnelId);
    if (!t) return;
    onProxyStart?.({
      proxyPort: Number(proxyPort),
      tunnel: {
        id: t.id,
        label: t.label,
        profile: t.profile,
        region: t.region,
        target: t.target,
        remoteHost: t.remoteHost,
        remotePort: Number(t.remotePort),
        localPort: Number(t.localPort),
      },
    });
  }

  function findProfile(name) {
    return awsProfiles.find((p) => p.name === name) || null;
  }

  function countForProfile(profileName) {
    return tunnels.filter((t) => t.profile === profileName).length;
  }

  function isSsoBlocked(profileObj) {
    return Boolean(profileObj && (profileObj.loggingIn || profileObj.status === "expired"));
  }

  let visibleTunnels = $derived.by(() => {
    if (showAllProfiles || !selectedProfile) {
      return tunnels;
    }
    const matched = tunnels.filter((t) => t.profile === selectedProfile);
    if (matched.length > 0) {
      return matched;
    }
    const prof = findProfile(selectedProfile);
    const safeId = selectedProfile.replace(/[^a-zA-Z0-9_-]/g, "-");
    return [
      {
        id: `default-${safeId}`,
        label: `${selectedProfile} 默认端口转发`,
        profile: selectedProfile,
        region: prof?.region || "ap-northeast-1",
        target: "",
        remoteHost: "",
        remotePort: 3306,
        localPort: 3305,
        status: "stopped",
        pid: null,
        startedAt: null,
        lastError: null,
        logs: [],
        isVirtualDefault: true,
      },
    ];
  });

  $effect(() => {
    if (selectedProfile && !formOpen) {
      const prof = findProfile(selectedProfile);
      form.profile = selectedProfile;
      if (prof?.region) {
        form.region = prof.region;
      }
    }
  });

  let formOpen = $state(false);
  let expandedLogId = $state("");
  let selectedId = $state("");

  let form = $state({
    id: "custom-rds",
    label: "自定义 RDS 转发",
    profile: "new-staging",
    region: "ap-northeast-1",
    target: "i-0115eab8cc07f9fd5",
    remoteHost: "yobuzo-staging-rds01.cj6yyi6wy6g3.ap-northeast-1.rds.amazonaws.com",
    remotePort: 3306,
    localPort: 3305,
  });

  function loadIntoForm(t) {
    selectedId = t.id;
    form = {
      id: t.id,
      label: t.label,
      profile: t.profile,
      region: t.region,
      target: t.target,
      remoteHost: t.remoteHost,
      remotePort: Number(t.remotePort),
      localPort: Number(t.localPort),
    };
    formOpen = true;
  }

  function submitStart(e) {
    e.preventDefault();
    onStart({
      ...form,
      remotePort: Number(form.remotePort),
      localPort: Number(form.localPort),
    });
  }

  function submitSavePreset() {
    onSavePreset({
      ...form,
      remotePort: Number(form.remotePort),
      localPort: Number(form.localPort),
      notes: `127.0.0.1:${form.localPort} -> ${form.remoteHost}:${form.remotePort}`,
    });
  }

  function toggleLogs(id) {
    expandedLogId = expandedLogId === id ? "" : id;
  }

  function startFromTunnel(t) {
    if (!t.target?.trim() || !t.remoteHost?.trim()) {
      loadIntoForm(t);
      return;
    }
    onStart({
      id: t.id,
      label: t.label,
      profile: t.profile,
      region: t.region,
      target: t.target,
      remoteHost: t.remoteHost,
      remotePort: Number(t.remotePort),
      localPort: Number(t.localPort),
    });
  }
</script>

<div class="module-body">
  <div class="proxy-panel">
    <div class="proxy-head">
      <div>
        <strong>按需自动唤醒代理 (MySQL 透传)</strong>
        <span class="muted-text"> · 默认关闭；手动开启后监听本地端口，收到 MySQL 请求时自动检查 SSO 并拉起 SSM 转发</span>
      </div>
      {#if proxies.length === 0}
        <span class="badge badge-muted">未开启</span>
      {:else}
        <span class="badge badge-ok">已开启 {proxies.length} 个代理</span>
      {/if}
    </div>

    <div class="proxy-controls">
      <label class="proxy-field">
        <span>目标转发环境</span>
        <select
          class="input"
          value={proxyTunnelId}
          onchange={(e) => onSelectProxyTunnel(e.currentTarget.value)}
          disabled={proxyCandidates.length === 0}
        >
          {#if proxyCandidates.length === 0}
            <option value="">无可用 SSM 隧道预设</option>
          {:else}
            {#each proxyCandidates as cand (cand.id)}
              <option value={cand.id}>
                {cand.label} ({cand.profile} · :{cand.localPort})
              </option>
            {/each}
          {/if}
        </select>
      </label>

      <label class="proxy-field proxy-port-field">
        <span>监听端口 (Proxy Port)</span>
        <input class="input" type="number" min="1" max="65535" bind:value={proxyPort} />
      </label>

      <button
        type="button"
        class="btn btn-primary btn-sm"
        disabled={proxyBusy || proxyCandidates.length === 0 || !proxyPort}
        onclick={submitStartProxy}
      >
        {proxyBusy ? "处理中..." : "开启按需代理"}
      </button>
    </div>

    {#if proxies.length > 0}
      <div class="proxy-list">
        {#each proxies as p (p.proxyPort)}
          <div class="proxy-item">
            <div class="proxy-item-top">
              <div class="proxy-item-info">
                <span class="badge {p.status === 'waking' ? 'badge-warn' : 'badge-ok'}">
                  {p.status === "waking" ? "正在唤醒 SSM..." : `监听中 :${p.proxyPort}`}
                </span>
                <strong>127.0.0.1:{p.proxyPort}</strong>
                <span class="muted-text">→ {p.label} ({p.profile})</span>
                <span class="muted-text">
                  · 内部 SSM: {p.internalPort ? `127.0.0.1:${p.internalPort}` : "待连接唤醒"}
                  · 活跃 {p.activeConnections} / 累计 {p.totalConnections}
                </span>
              </div>
              <div class="proxy-item-actions">
                <button
                  type="button"
                  class="btn btn-ghost btn-sm"
                  onclick={() =>
                    (expandedProxyLogPort =
                      expandedProxyLogPort === p.proxyPort ? 0 : p.proxyPort)}
                >
                  {expandedProxyLogPort === p.proxyPort ? "收起日志" : `日志 (${p.logs?.length || 0})`}
                </button>
                <button
                  type="button"
                  class="btn btn-danger btn-sm"
                  disabled={proxyBusy}
                  onclick={() => onProxyStop?.(p.proxyPort)}
                >
                  停止代理
                </button>
              </div>
            </div>
            {#if p.lastError}
              <div class="proxy-err">{p.lastError}</div>
            {/if}
            {#if expandedProxyLogPort === p.proxyPort && p.logs?.length}
              <pre class="proxy-logs">{p.logs.join("\n")}</pre>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>

  <div class="prereq-banner">
    <span>前置条件：启动 SSM 端口转发前，需确保对应 AWS Profile 的 SSO 登录处于有效状态。</span>
  </div>

  <div class="toolbar">
    <div class="toolbar-left">
      <span class="muted-text">
        {#if !showAllProfiles && selectedProfile}
          当前 Profile: <strong>{selectedProfile}</strong>（{visibleTunnels.length} 个卡片）
        {:else}
          全部转发配置（共 {visibleTunnels.length} 个）
        {/if}
      </span>
      {#if selectedProfile}
        <button
          class="btn btn-ghost btn-sm"
          onclick={() => (showAllProfiles = !showAllProfiles)}
        >
          {showAllProfiles ? `仅看 ${selectedProfile}` : "显示全部"}
        </button>
      {/if}
    </div>
    <button class="btn btn-ghost" onclick={() => (formOpen = !formOpen)}>
      {formOpen ? "收起参数表单" : "+ 快速指定参数"}
    </button>
  </div>

  {#if formOpen}
    {@const formProfile = findProfile(form.profile)}
    {@const formBlocked = isSsoBlocked(formProfile)}
    <form class="param-form" onsubmit={submitStart}>
      <div class="form-grid">
        <label class="field">
          <span>标识 ID</span>
          <input class="input" bind:value={form.id} required />
        </label>
        <label class="field">
          <span>显示名称</span>
          <input class="input" bind:value={form.label} required />
        </label>
        <label class="field">
          <span>AWS Profile</span>
          <input
            class="input"
            list="aws-profile-options"
            bind:value={form.profile}
            required
          />
          <datalist id="aws-profile-options">
            {#each awsProfiles as p}
              <option value={p.name}>{p.label}</option>
            {/each}
          </datalist>
        </label>
        <label class="field">
          <span>Region</span>
          <input class="input" bind:value={form.region} required />
        </label>
        <label class="field">
          <span>Target 实例 ID</span>
          <input class="input" bind:value={form.target} placeholder="i-..." required />
        </label>
        <label class="field field-wide">
          <span>Remote Host (RDS Endpoint)</span>
          <input class="input" bind:value={form.remoteHost} required />
        </label>
        <label class="field">
          <span>Remote Port</span>
          <input class="input" type="number" min="1" max="65535" bind:value={form.remotePort} required />
        </label>
        <label class="field">
          <span>Local Port</span>
          <input class="input" type="number" min="1" max="65535" bind:value={form.localPort} required />
        </label>
      </div>
      <div class="form-actions">
        {#if formProfile?.loggingIn}
          <span class="badge badge-warn">Profile {form.profile} 正在 SSO 认证中...</span>
        {:else if formProfile?.status === "expired"}
          <span class="badge badge-err">前置未满足：{form.profile} SSO 已过期</span>
          <button
            type="button"
            class="btn btn-primary btn-sm"
            onclick={() => onAwsLogin?.(form.profile)}
          >
            先登录 {form.profile}
          </button>
        {:else if formProfile?.status === "valid"}
          <span class="badge badge-ok">前置已就绪：{form.profile} SSO 有效</span>
        {/if}
        <button
          type="submit"
          class="btn btn-primary btn-sm"
          disabled={formBlocked}
          title={formBlocked ? `请先完成 ${form.profile} 的 AWS SSO 登录` : ""}
        >
          按此参数启动转发
        </button>
        <button type="button" class="btn btn-ghost btn-sm" onclick={submitSavePreset}>
          保存到 YAML 预设
        </button>
      </div>
    </form>
  {/if}

  <div class="list-stack">
    {#each visibleTunnels as tunnel (tunnel.id)}
      {@const running = tunnel.status === "connected" || tunnel.status === "starting"}
      {@const awsProf = findProfile(tunnel.profile)}
      {@const ssoBlocked = isSsoBlocked(awsProf)}
      {@const isSelected = selectedId === tunnel.id || expandedLogId === tunnel.id}
      <div
        class="item-card"
        class:is-active={tunnel.status === "connected"}
        class:is-starting={tunnel.status === "starting"}
        class:is-selected={isSelected}
        onclick={() => (selectedId = tunnel.id)}
        role="presentation"
      >
        <div class="item-main">
          <div class="item-title-row">
            <span class="item-title">{tunnel.label}</span>
            {#if tunnel.status === "connected"}
              <span class="badge badge-ok">已连接 · 127.0.0.1:{tunnel.localPort}</span>
            {:else if tunnel.status === "starting"}
              <span class="badge badge-warn">连接中...</span>
            {:else if tunnel.status === "error"}
              <span class="badge badge-err">异常退出</span>
            {:else}
              <span class="badge badge-muted">未启动</span>
            {/if}
            <code class="tag tag-mono">{tunnel.profile}</code>
            {#if awsProf?.loggingIn}
              <span class="badge badge-warn">SSO 认证中...</span>
            {:else if awsProf?.status === "valid"}
              <span class="badge badge-ok">SSO 就绪</span>
            {:else if awsProf?.status === "expired"}
              <span class="badge badge-err">SSO 已过期（需先登录）</span>
            {/if}
            <span class="tag">{tunnel.region}</span>
          </div>

          <div class="item-sub mono-sub">
            {#if tunnel.isVirtualDefault && (!tunnel.target || !tunnel.remoteHost)}
              尚未在 YAML 中配置 Target / Remote Host，请点击「改参」填写后启动或保存到 YAML 预设
            {:else}
              127.0.0.1:{tunnel.localPort} → {tunnel.remoteHost}:{tunnel.remotePort}
              <span class="sep">·</span>
              target: {tunnel.target}
            {/if}
          </div>

          {#if tunnel.lastError}
            <div class="error-inline">{tunnel.lastError}</div>
          {/if}
        </div>

        <div class="item-actions">
          {#if running}
            <button
              class="btn btn-sm btn-danger"
              onclick={() => onStop(tunnel.id)}
              disabled={Boolean(busyMap[tunnel.id])}
            >
              停止
            </button>
          {:else}
            {#if ssoBlocked && !awsProf?.loggingIn}
              <button
                class="btn btn-sm btn-primary"
                onclick={() => onAwsLogin?.(tunnel.profile)}
              >
                先登录 {tunnel.profile}
              </button>
            {/if}
            <button
              class="btn btn-sm {ssoBlocked ? 'btn-ghost' : 'btn-primary'}"
              onclick={() => startFromTunnel(tunnel)}
              disabled={Boolean(busyMap[tunnel.id]) || ssoBlocked}
              title={ssoBlocked ? `前置条件未满足：请先完成 ${tunnel.profile} 的 AWS SSO 登录` : ""}
            >
              启动转发
            </button>
          {/if}
          <button
            class="btn btn-sm btn-ghost"
            onclick={() => onCopyText(`127.0.0.1:${tunnel.localPort}`)}
            title="复制本地地址"
          >
            复制地址
          </button>
          <button
            class="btn btn-sm btn-ghost"
            onclick={() => loadIntoForm(tunnel)}
          >
            改参
          </button>
          <button
            class="btn btn-sm btn-ghost"
            onclick={() => toggleLogs(tunnel.id)}
          >
            {expandedLogId === tunnel.id ? "隐藏日志" : "日志"}
          </button>
          {#if !tunnel.isVirtualDefault && countForProfile(tunnel.profile) > 1}
            <button
              class="btn btn-sm btn-danger"
              onclick={() => onDelete?.(tunnel.id)}
              disabled={Boolean(busyMap[tunnel.id])}
              title="删除该转发卡片并同步从 YAML 预设中移除"
            >
              删除
            </button>
          {/if}
        </div>

        {#if expandedLogId === tunnel.id}
          <pre class="log-box">{tunnel.logs.length ? tunnel.logs.join("\n") : "暂无日志"}</pre>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .proxy-panel {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: 8px;
    background: var(--card);
    border: 1px solid var(--border);
  }
  .proxy-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 12.5px;
  }
  .proxy-controls {
    display: flex;
    align-items: flex-end;
    gap: 10px;
    flex-wrap: wrap;
  }
  .proxy-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    color: var(--muted);
    flex: 1 1 240px;
  }
  .proxy-port-field {
    flex: 0 0 140px;
  }
  .proxy-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .proxy-item {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--bg);
    border: 1px solid var(--border);
  }
  .proxy-item-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .proxy-item-info {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 12px;
  }
  .proxy-item-actions {
    display: flex;
    gap: 6px;
  }
  .proxy-err {
    font-size: 12px;
    color: var(--err);
  }
  .proxy-logs {
    margin: 0;
    padding: 8px;
    border-radius: 6px;
    background: var(--panel);
    border: 1px solid var(--border);
    font-family: ui-monospace, Consolas, monospace;
    font-size: 11px;
    max-height: 180px;
    overflow: auto;
    white-space: pre-wrap;
  }
</style>
