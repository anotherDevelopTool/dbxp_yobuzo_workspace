<script>
  let {
    tunnels = [],
    awsProfiles = [],
    selectedProfile = "",
    busyMap = {},
    onStart,
    onStop,
    onDelete,
    onSavePreset,
    onCopyText,
    onAwsLogin,
  } = $props();

  let showAllProfiles = $state(false);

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
