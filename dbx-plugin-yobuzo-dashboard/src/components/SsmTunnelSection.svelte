<script>
  import { t } from "../lib/i18n.svelte.js";
  import { isProdEnv } from "../lib/env.js";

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
    label: "自定义转发",
    profile: "new-staging",
    region: "ap-northeast-1",
    target: "i-01ec0d93f554fe3b4",
    remoteHost: "yobuzo-staging-rds01.cj6yyi6wy6g3.ap-northeast-1.rds.amazonaws.com",
    remotePort: 3306,
    localPort: 3305,
    documentName: "AWS-StartPortForwardingSessionToRemoteHost",
  });

  function isLocalDoc(doc) {
    return doc === "AWS-StartPortForwardingSession";
  }

  function loadIntoForm(t) {
    selectedId = t.id;
    const inferredDoc =
      t.documentName ||
      (!t.remoteHost?.trim() || t.remoteHost === "127.0.0.1" || t.remoteHost === "localhost"
        ? "AWS-StartPortForwardingSession"
        : "AWS-StartPortForwardingSessionToRemoteHost");
    form = {
      id: t.id,
      label: t.label,
      profile: t.profile,
      region: t.region,
      target: t.target,
      remoteHost: t.remoteHost || "",
      remotePort: Number(t.remotePort),
      localPort: Number(t.localPort),
      documentName: inferredDoc,
    };
    formOpen = true;
  }

  function submitStart(e) {
    e.preventDefault();
    onStart({
      ...form,
      remoteHost: isLocalDoc(form.documentName) ? "" : form.remoteHost,
      remotePort: Number(form.remotePort),
      localPort: Number(form.localPort),
    });
  }

  function submitSavePreset() {
    const localMode = isLocalDoc(form.documentName);
    onSavePreset({
      ...form,
      remoteHost: localMode ? "" : form.remoteHost,
      remotePort: Number(form.remotePort),
      localPort: Number(form.localPort),
      notes: localMode
        ? `127.0.0.1:${form.localPort} -> ${form.target}:${form.remotePort} (StartPortForwardingSession)`
        : `127.0.0.1:${form.localPort} -> ${form.remoteHost}:${form.remotePort}`,
    });
  }

  function toggleLogs(id) {
    expandedLogId = expandedLogId === id ? "" : id;
  }

  function startFromTunnel(t) {
    const localMode = isLocalDoc(t.documentName);
    if (!t.target?.trim() || (!localMode && !t.remoteHost?.trim())) {
      loadIntoForm(t);
      return;
    }
    onStart({
      id: t.id,
      label: t.label,
      profile: t.profile,
      region: t.region,
      target: t.target,
      remoteHost: localMode ? "" : t.remoteHost,
      remotePort: Number(t.remotePort),
      localPort: Number(t.localPort),
      documentName: t.documentName,
    });
  }
</script>

<div class="module-body">
  <div class="proxy-panel">
    <div class="proxy-head">
      <div>
        <strong>{t("ssmProxyTitle")}</strong>
        <span class="muted-text"> · {t("ssmProxyDesc")}</span>
      </div>
      {#if proxies.length === 0}
        <span class="badge badge-muted ssm-icon-badge" title={t("ssmProxyOff")} aria-label={t("ssmProxyOff")}>
          <span class="ssm-dot is-off"></span>
        </span>
      {:else}
        <span class="badge badge-ok ssm-icon-badge" title={t("ssmProxyOn", { n: proxies.length })} aria-label={t("ssmProxyOn", { n: proxies.length })}>
          <span class="ssm-dot is-on"></span>
          <span>{proxies.length}</span>
        </span>
      {/if}
    </div>

    <div class="proxy-controls">
      <label class="proxy-field">
        <span>{t("ssmProxyTarget")}</span>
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
        <span>{t("ssmProxyPort")}</span>
        <input class="input" type="number" min="1" max="65535" bind:value={proxyPort} />
      </label>

      <button
        type="button"
        class="btn btn-primary btn-sm btn-icon-sq"
        disabled={proxyBusy || proxyCandidates.length === 0 || !proxyPort}
        onclick={submitStartProxy}
        title={proxyBusy ? t("ssmProcessing") : t("ssmProxyStart")}
        aria-label={proxyBusy ? t("ssmProcessing") : t("ssmProxyStart")}
      >
        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <polygon points="5 3 19 12 5 21 5 3" />
        </svg>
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
                  class="btn btn-ghost btn-sm btn-icon-sq"
                  onclick={() =>
                    (expandedProxyLogPort =
                      expandedProxyLogPort === p.proxyPort ? 0 : p.proxyPort)}
                  title={`${t("ssmLogs")} (${p.logs?.length || 0})`}
                  aria-label={t("ssmLogs")}
                >
                  <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <polyline points="4 17 10 11 4 5" />
                    <line x1="12" y1="19" x2="20" y2="19" />
                  </svg>
                </button>
                <button
                  type="button"
                  class="btn btn-danger btn-sm btn-icon-sq"
                  disabled={proxyBusy}
                  onclick={() => onProxyStop?.(p.proxyPort)}
                  title={t("ssmProxyStop")}
                  aria-label={t("ssmProxyStop")}
                >
                  <svg viewBox="0 0 24 24" width="14" height="14" fill="currentColor" aria-hidden="true">
                    <rect x="6" y="6" width="12" height="12" rx="2" />
                  </svg>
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
    <span>{t("ssmPrereq")}</span>
  </div>

  <div class="toolbar">
    <div class="toolbar-left">
      <span class="muted-text">
        {#if !showAllProfiles && selectedProfile}
          Profile: <strong>{selectedProfile}</strong> ({visibleTunnels.length})
        {:else}
          All ({visibleTunnels.length})
        {/if}
      </span>
      {#if selectedProfile}
        <button
          class="btn btn-ghost btn-sm btn-icon-sq"
          onclick={() => (showAllProfiles = !showAllProfiles)}
          title={showAllProfiles ? t("ssmOnlyProfile", { profile: selectedProfile }) : t("ssmShowAll")}
          aria-label={showAllProfiles ? t("ssmOnlyProfile", { profile: selectedProfile }) : t("ssmShowAll")}
        >
          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            {#if showAllProfiles}
              <polygon points="22 3 2 3 10 12.46 10 19 14 21 14 12.46 22 3" />
            {:else}
              <rect x="3" y="3" width="7" height="7" rx="1" />
              <rect x="14" y="3" width="7" height="7" rx="1" />
              <rect x="3" y="14" width="7" height="7" rx="1" />
              <rect x="14" y="14" width="7" height="7" rx="1" />
            {/if}
          </svg>
        </button>
      {/if}
    </div>
    <button
      class="btn btn-ghost btn-sm btn-icon-sq"
      onclick={() => (formOpen = !formOpen)}
      title={formOpen ? t("ssmCollapseParams") : t("ssmQuickParams")}
      aria-label={formOpen ? t("ssmCollapseParams") : t("ssmQuickParams")}
    >
      <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        {#if formOpen}
          <line x1="5" y1="12" x2="19" y2="12" />
        {:else}
          <line x1="12" y1="5" x2="12" y2="19" />
          <line x1="5" y1="12" x2="19" y2="12" />
        {/if}
      </svg>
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
          <span>SSM Document (转发模式)</span>
          <select class="input" bind:value={form.documentName}>
            <option value="AWS-StartPortForwardingSessionToRemoteHost">
              AWS-StartPortForwardingSessionToRemoteHost (RDS / 远端主机)
            </option>
            <option value="AWS-StartPortForwardingSession">
              AWS-StartPortForwardingSession (EC2 本机端口，如 JVM :9010)
            </option>
          </select>
        </label>
        {#if !isLocalDoc(form.documentName)}
          <label class="field field-wide">
            <span>Remote Host (RDS Endpoint)</span>
            <input class="input" bind:value={form.remoteHost} required />
          </label>
        {/if}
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
      {@const isProd = isProdEnv(tunnel.profile, tunnel.label, tunnel.remoteHost)}
      <div
        class="item-card"
        class:is-active={tunnel.status === "connected"}
        class:is-starting={tunnel.status === "starting"}
        class:is-selected={isSelected}
        class:is-prod-card={isProd}
        onclick={() => (selectedId = tunnel.id)}
        role="presentation"
      >
        <div class="item-main">
          <div class="item-title-row">
            {#if isProd}
              <span class="badge-prod">{t("prodEnvBadge")}</span>
            {/if}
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
            {#if tunnel.documentName === "AWS-StartPortForwardingSession"}
              <span class="tag">EC2 Local</span>
            {/if}
          </div>

          <div class="item-sub mono-sub">
            {#if tunnel.isVirtualDefault && (!tunnel.target || (tunnel.documentName !== "AWS-StartPortForwardingSession" && !tunnel.remoteHost))}
              尚未在 YAML 中配置 Target / Remote Host，请点击编辑填写后启动或保存到 YAML 预设
            {:else if tunnel.documentName === "AWS-StartPortForwardingSession"}
              127.0.0.1:{tunnel.localPort} → localhost:{tunnel.remotePort}
              <span class="sep">·</span>
              target: {tunnel.target}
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

        <div class="item-actions ssm-actions">
          {#if running}
            <button
              class="btn btn-sm btn-icon-sq btn-danger"
              onclick={(e) => { e.stopPropagation(); onStop(tunnel.id); }}
              disabled={Boolean(busyMap[tunnel.id])}
              title={t("ssmStopForward")}
              aria-label={t("ssmStopForward")}
            >
              <svg viewBox="0 0 24 24" width="14" height="14" fill="currentColor" aria-hidden="true">
                <rect x="6" y="6" width="12" height="12" rx="2" />
              </svg>
            </button>
          {:else}
            {#if ssoBlocked && !awsProf?.loggingIn}
              <button
                class="btn btn-sm btn-icon-sq btn-primary"
                onclick={(e) => { e.stopPropagation(); onAwsLogin?.(tunnel.profile); }}
                title={`${t("ssoLoginBtn")} (${tunnel.profile})`}
                aria-label={t("ssoLoginBtn")}
              >
                <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4" />
                  <polyline points="10 17 15 12 10 7" />
                  <line x1="15" y1="12" x2="3" y2="12" />
                </svg>
              </button>
            {/if}
            <button
              class="btn btn-sm btn-icon-sq {ssoBlocked ? 'btn-ghost' : 'btn-primary'}"
              onclick={(e) => { e.stopPropagation(); startFromTunnel(tunnel); }}
              disabled={Boolean(busyMap[tunnel.id]) || ssoBlocked}
              title={ssoBlocked ? `${t("ssmPrereq")} (${tunnel.profile})` : t("ssmStartForward")}
              aria-label={t("ssmStartForward")}
            >
              <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <polygon points="5 3 19 12 5 21 5 3" />
              </svg>
            </button>
          {/if}
          <button
            class="btn btn-sm btn-icon-sq btn-ghost"
            onclick={(e) => { e.stopPropagation(); onCopyText(`127.0.0.1:${tunnel.localPort}`); }}
            title={t("ssmCopyAddr")}
            aria-label={t("ssmCopyAddr")}
          >
            <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="9" y="9" width="13" height="13" rx="2" />
              <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
            </svg>
          </button>
          <button
            class="btn btn-sm btn-icon-sq btn-ghost"
            onclick={(e) => { e.stopPropagation(); loadIntoForm(tunnel); }}
            title={t("ssmEditParams")}
            aria-label={t("ssmEditParams")}
          >
            <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M12 20h9" />
              <path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z" />
            </svg>
          </button>
          <button
            class="btn btn-sm btn-icon-sq btn-ghost"
            onclick={(e) => { e.stopPropagation(); toggleLogs(tunnel.id); }}
            title={t("ssmLogs")}
            aria-label={t("ssmLogs")}
          >
            <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <polyline points="4 17 10 11 4 5" />
              <line x1="12" y1="19" x2="20" y2="19" />
            </svg>
          </button>
          {#if !tunnel.isVirtualDefault && countForProfile(tunnel.profile) > 1}
            <button
              class="btn btn-sm btn-icon-sq btn-danger"
              onclick={(e) => { e.stopPropagation(); onDelete?.(tunnel.id); }}
              disabled={Boolean(busyMap[tunnel.id])}
              title="Delete"
              aria-label="Delete"
            >
              <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <polyline points="3 6 5 6 21 6" />
                <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
              </svg>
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
  .ssm-actions {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-wrap: nowrap;
    margin-left: auto;
  }
  .btn-icon-sq {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 5px 7px;
    min-width: 28px;
    min-height: 28px;
  }
  .ssm-icon-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 7px;
  }
  .ssm-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    display: inline-block;
  }
  .ssm-dot.is-off {
    background: var(--muted);
    opacity: 0.7;
  }
  .ssm-dot.is-on {
    background: var(--ok);
  }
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
