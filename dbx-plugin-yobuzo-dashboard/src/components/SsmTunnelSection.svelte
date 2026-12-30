<script>
  import { t } from "../lib/i18n.svelte.js";
  import { isProdEnv } from "../lib/env.js";

  let {
    tunnels = [],
    awsProfiles = [],
    selectedProfile = "",
    ssmTargetOptions = [],
    ssmRemoteHostOptions = [],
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
  let targetCustomMode = $state(false);
  let remoteHostCustomMode = $state(false);

  let currentAccountId = $derived(
    awsProfiles.find((p) => p.name === form.profile)?.ssoAccountId || ""
  );

  function accountIdOfProfile(profileName) {
    return awsProfiles.find((p) => p.name === profileName)?.ssoAccountId || "";
  }

  function matchesCurrentAwsAccount(optAccountId, optProfile) {
    const acc = String(optAccountId || "").trim();
    const prof = String(optProfile || "").trim();
    if (acc && currentAccountId && acc !== currentAccountId) return false;
    if (acc && !currentAccountId) {
      // If current profile has no resolved accountId yet, fall back to profile check if present
      if (prof && form.profile && prof !== form.profile) return false;
    }
    if (!acc && prof && form.profile && prof !== form.profile) return false;
    return true;
  }

  let mergedTargetOptions = $derived.by(() => {
    const map = new Map();
    for (const opt of ssmTargetOptions || []) {
      const val = String(opt?.value || "").trim();
      if (!val) continue;
      if (!matchesCurrentAwsAccount(opt.accountId, opt.profile)) continue;
      map.set(val, {
        value: val,
        label: opt.label ? `${opt.label} (${val})` : val,
        region: opt.region || "",
      });
    }
    for (const tn of tunnels || []) {
      const val = String(tn?.target || "").trim();
      if (!val || map.has(val)) continue;
      const tnAcc = accountIdOfProfile(tn.profile);
      if (!matchesCurrentAwsAccount(tnAcc, tn.profile)) continue;
      map.set(val, {
        value: val,
        label: tn.label ? `${tn.label} (${val})` : val,
        region: tn.region || "",
      });
    }
    return [...map.values()];
  });

  let mergedRemoteHostOptions = $derived.by(() => {
    const map = new Map();
    for (const opt of ssmRemoteHostOptions || []) {
      const val = String(opt?.value || "").trim();
      if (!val) continue;
      if (!matchesCurrentAwsAccount(opt.accountId, opt.profile)) continue;
      map.set(val, {
        value: val,
        label: opt.label ? `${opt.label} (${val})` : val,
        port: opt.port || 0,
      });
    }
    for (const tn of tunnels || []) {
      const val = String(tn?.remoteHost || "").trim();
      if (!val || val === "127.0.0.1" || val === "localhost" || map.has(val)) continue;
      const tnAcc = accountIdOfProfile(tn.profile);
      if (!matchesCurrentAwsAccount(tnAcc, tn.profile)) continue;
      map.set(val, {
        value: val,
        label: tn.label ? `${tn.label} (${val})` : val,
        port: tn.remotePort || 0,
      });
    }
    return [...map.values()];
  });

  function isTargetInOptions(val) {
    return mergedTargetOptions.some((o) => o.value === val);
  }

  function isRemoteHostInOptions(val) {
    return mergedRemoteHostOptions.some((o) => o.value === val);
  }

  function handleTargetSelect(e) {
    const v = e.currentTarget.value;
    if (v === "__custom__") {
      targetCustomMode = true;
      form.target = "";
      return;
    }
    targetCustomMode = false;
    form.target = v;
    const matched = mergedTargetOptions.find((o) => o.value === v);
    if (matched?.region) form.region = matched.region;
  }

  function handleRemoteHostSelect(e) {
    const v = e.currentTarget.value;
    if (v === "__custom__") {
      remoteHostCustomMode = true;
      form.remoteHost = "";
      return;
    }
    remoteHostCustomMode = false;
    form.remoteHost = v;
    const matched = mergedRemoteHostOptions.find((o) => o.value === v);
    if (matched?.port) form.remotePort = matched.port;
  }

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
    {@const formIsProd = isProdEnv(form.profile, form.label, form.remoteHost)}
    {@const formIsLocal = isLocalDoc(form.documentName)}
    <div class="ssm-def-form" class:is-prod={formIsProd} role="region" aria-label="转发规则定义">
      <!-- Form Header with Live Route Preview -->
      <div class="ssm-def-head">
        <div class="ssm-def-title-row">
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M4 17l6-6-6-6" />
            <path d="M12 19h8" />
          </svg>
          <strong>转发规则定义</strong>
          {#if formIsProd}
            <span class="badge-prod">PROD</span>
          {/if}
          {#if currentAccountId}
            <span class="ssm-acc-pill">Account {currentAccountId}</span>
          {/if}
        </div>
        <div class="ssm-route-preview">
          <span class="route-node is-local">127.0.0.1:{form.localPort || "?"}</span>
          <span class="route-arrow">→</span>
          <span class="route-node is-ec2" title={form.target || ""}>{form.target || "EC2 Target"}</span>
          {#if !formIsLocal}
            <span class="route-arrow">→</span>
            <span class="route-node is-remote" title={form.remoteHost || ""}>{(form.remoteHost || "Remote Host").split(".")[0]}:{form.remotePort || "?"}</span>
          {:else}
            <span class="route-node is-remote">:{form.remotePort || "?"}</span>
          {/if}
        </div>
      </div>

      <!-- Group 1: Identity & Auth -->
      <div class="ssm-def-group is-auth">
        <div class="ssm-group-label">
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="8" cy="15" r="4" />
            <path d="M10.85 12.15 19 4" />
            <path d="m18 5 2 2" />
          </svg>
          <span>基础信息与 AWS 认证</span>
        </div>
        <div class="form-grid">
          <label class="field">
            <span>标识 ID</span>
            <input class="input" bind:value={form.id} required placeholder="staging-rds01" />
          </label>
          <label class="field">
            <span>显示名称</span>
            <input class="input" bind:value={form.label} required placeholder="Staging RDS01 (MySQL)" />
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
            <input class="input" bind:value={form.region} required placeholder="ap-northeast-1" />
          </label>
        </div>
      </div>

      <!-- Group 2: Forwarding Mode (Segmented Cards) -->
      <div class="ssm-def-group is-mode">
        <div class="ssm-group-label">
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <polyline points="16 3 21 3 21 8" />
            <line x1="4" y1="20" x2="21" y2="3" />
            <polyline points="21 16 21 21 16 21" />
            <line x1="15" y1="15" x2="21" y2="21" />
          </svg>
          <span>转发模式 (SSM Document)</span>
        </div>
        <div class="ssm-mode-cards">
          <button
            type="button"
            class="ssm-mode-card"
            class:is-active={!formIsLocal}
            onclick={() => (form.documentName = "AWS-StartPortForwardingSessionToRemoteHost")}
          >
            <span class="mode-ico is-remote-ico">
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <ellipse cx="12" cy="5" rx="9" ry="3" />
                <path d="M21 12c0 1.66-4 3-9 3s-9-1.34-9-3" />
                <path d="M3 5v14c0 1.66 4 3 9 3s9-1.34 9-3V5" />
              </svg>
            </span>
            <span class="mode-text">
              <strong>远端主机 (RDS / OpenSearch / 内网)</strong>
              <small>AWS-StartPortForwardingSessionToRemoteHost</small>
            </span>
          </button>
          <button
            type="button"
            class="ssm-mode-card"
            class:is-active={formIsLocal}
            onclick={() => (form.documentName = "AWS-StartPortForwardingSession")}
          >
            <span class="mode-ico is-ec2-ico">
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="2" y="3" width="20" height="8" rx="2" />
                <rect x="2" y="13" width="20" height="8" rx="2" />
                <line x1="6" y1="7" x2="6.01" y2="7" />
                <line x1="6" y1="17" x2="6.01" y2="17" />
              </svg>
            </span>
            <span class="mode-text">
              <strong>EC2 本机端口 (JVM / 监控端口)</strong>
              <small>AWS-StartPortForwardingSession</small>
            </span>
          </button>
        </div>
      </div>

      <!-- Group 3: Target, Host & Ports -->
      <div class="ssm-def-group is-target">
        <div class="ssm-group-label">
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="3" width="7" height="7" rx="1" />
            <rect x="14" y="14" width="7" height="7" rx="1" />
            <path d="M10 6.5h4a2 2 0 0 1 2 2V14" />
          </svg>
          <span>目标实例与端口映射</span>
        </div>
        <div class="form-grid">
          <label class="field field-wide">
            <span class="field-icon-label">
              <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="#f59e0b" stroke-width="2.2" aria-hidden="true">
                <rect x="3" y="4" width="18" height="16" rx="2" />
              </svg>
              Target 实例 ID (EC2)
            </span>
            {#if targetCustomMode || (form.target && !isTargetInOptions(form.target) && mergedTargetOptions.length > 0)}
              <div class="ssm-input-row">
                <input class="input" bind:value={form.target} placeholder="i-..." required />
                {#if mergedTargetOptions.length > 0}
                  <button
                    type="button"
                    class="btn btn-ghost btn-sm"
                    onclick={() => (targetCustomMode = false)}
                    title="返回下拉选择"
                  >▾</button>
                {/if}
              </div>
            {:else}
              <select
                class="input"
                value={form.target}
                onchange={handleTargetSelect}
                required
              >
                <option value="">-- 选择 Target 实例 ID --</option>
                {#each mergedTargetOptions as opt (opt.value)}
                  <option value={opt.value}>{opt.label}</option>
                {/each}
                <option value="__custom__">+ 手动输入其他实例 ID...</option>
              </select>
            {/if}
          </label>

          {#if !formIsLocal}
            <label class="field field-wide">
              <span class="field-icon-label">
                <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="#10b981" stroke-width="2.2" aria-hidden="true">
                  <ellipse cx="12" cy="6" rx="8" ry="3" />
                  <path d="M4 6v12c0 1.66 3.58 3 8 3s8-1.34 8-3V6" />
                </svg>
                Remote Host (RDS / OpenSearch / Endpoint)
              </span>
              {#if remoteHostCustomMode || (form.remoteHost && !isRemoteHostInOptions(form.remoteHost) && mergedRemoteHostOptions.length > 0)}
                <div class="ssm-input-row">
                  <input class="input" bind:value={form.remoteHost} placeholder="RDS / OpenSearch Endpoint..." required />
                  {#if mergedRemoteHostOptions.length > 0}
                    <button
                      type="button"
                      class="btn btn-ghost btn-sm"
                      onclick={() => (remoteHostCustomMode = false)}
                      title="返回下拉选择"
                    >▾</button>
                  {/if}
                </div>
              {:else}
                <select
                  class="input"
                  value={form.remoteHost}
                  onchange={handleRemoteHostSelect}
                  required
                >
                  <option value="">-- 选择 Remote Host --</option>
                  {#each mergedRemoteHostOptions as opt (opt.value)}
                    <option value={opt.value}>{opt.label}</option>
                  {/each}
                  <option value="__custom__">+ 手动输入其他 Host...</option>
                </select>
              {/if}
            </label>
          {/if}

          <label class="field">
            <span class="field-icon-label">
              <span class="port-dot is-local-dot"></span>
              Local Port (本机监听)
            </span>
            <input class="input mono-input" type="number" min="1" max="65535" bind:value={form.localPort} required />
          </label>
          <label class="field">
            <span class="field-icon-label">
              <span class="port-dot is-remote-dot"></span>
              Remote Port (目标端口)
            </span>
            <input class="input mono-input" type="number" min="1" max="65535" bind:value={form.remotePort} required />
          </label>
        </div>
      </div>

      <div class="form-actions ssm-def-actions">
        {#if formProfile?.loggingIn}
          <span class="badge badge-warn">Profile {form.profile} 正在 SSO 认证中...</span>
        {:else if formProfile?.status === "expired"}
          <span class="badge badge-err">前置未满足：{form.profile} SSO 已过期</span>
          <button
            type="button"
            class="btn btn-primary btn-sm ssm-btn-ico"
            onclick={() => onAwsLogin?.(form.profile)}
          >
            <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <circle cx="8" cy="15" r="4" />
              <path d="M10.85 12.15 19 4" />
              <path d="m18 5 2 2" />
            </svg>
            先登录 {form.profile}
          </button>
        {:else if formProfile?.status === "valid"}
          <span class="badge badge-ok">前置已就绪：{form.profile} SSO 有效</span>
        {/if}
        <button
          type="button"
          class="btn btn-primary btn-sm"
          disabled={formBlocked}
          onclick={submitStart}
          title={formBlocked ? `请先完成 ${form.profile} 的 AWS SSO 登录` : ""}
        >
          按此参数启动转发
        </button>
        <button type="button" class="btn btn-ghost btn-sm" onclick={submitSavePreset}>
          保存到 YAML 预设
        </button>
      </div>
    </div>
  {/if}

  <div class="list-stack">
    {#each visibleTunnels as tunnel (tunnel.id)}
      {@const running = tunnel.status === "connected" || tunnel.status === "starting"}
      {@const awsProf = findProfile(tunnel.profile)}
      {@const ssoBlocked = isSsoBlocked(awsProf)}
      {@const isSelected = selectedId === tunnel.id || expandedLogId === tunnel.id}
      {@const isProd = isProdEnv(tunnel.profile, tunnel.label, tunnel.remoteHost)}
      {@const isLocalTunnel = tunnel.documentName === "AWS-StartPortForwardingSession"}
      <div
        class="item-card ssm-tunnel-card"
        class:is-active={tunnel.status === "connected"}
        class:is-starting={tunnel.status === "starting"}
        class:is-selected={isSelected}
        class:is-prod-card={isProd}
        onclick={() => (selectedId = tunnel.id)}
        role="presentation"
      >
        <div
          class="ssm-card-ico"
          class:is-local-ico={isLocalTunnel}
          class:is-remote-ico={!isLocalTunnel}
          class:is-connected={tunnel.status === "connected"}
          class:is-prod={isProd}
          title={isLocalTunnel ? "EC2 Local Port" : "Remote Host (RDS / OpenSearch)"}
        >
          {#if isLocalTunnel}
            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="2" y="3" width="20" height="8" rx="2" />
              <rect x="2" y="13" width="20" height="8" rx="2" />
              <line x1="6" y1="7" x2="6.01" y2="7" />
              <line x1="6" y1="17" x2="6.01" y2="17" />
            </svg>
          {:else}
            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <ellipse cx="12" cy="5" rx="9" ry="3" />
              <path d="M21 12c0 1.66-4 3-9 3s-9-1.34-9-3" />
              <path d="M3 5v14c0 1.66 4 3 9 3s9-1.34 9-3V5" />
            </svg>
          {/if}
        </div>

        <div class="item-main">
          <div class="item-title-row">
            {#if isProd}
              <span class="badge-prod">{t("prodEnvBadge")}</span>
            {/if}
            <span class="item-title">{tunnel.label}</span>
            {#if tunnel.status === "connected"}
              <span class="badge badge-ok">已连接 · :{tunnel.localPort}</span>
            {:else if tunnel.status === "starting"}
              <span class="badge badge-warn">连接中...</span>
            {:else if tunnel.status === "error"}
              <span class="badge badge-err">异常退出</span>
            {:else}
              <span class="badge badge-muted">未启动</span>
            {/if}
            <code class="tag tag-mono ssm-prof-chip">{tunnel.profile}</code>
            {#if awsProf?.loggingIn}
              <span class="badge badge-warn">SSO 认证中...</span>
            {:else if awsProf?.status === "valid"}
              <span class="badge badge-ok">SSO ✓</span>
            {:else if awsProf?.status === "expired"}
              <span class="badge badge-err">SSO 过期</span>
            {/if}
            <span class="tag">{tunnel.region}</span>
          </div>

          <div class="ssm-card-route">
            {#if tunnel.isVirtualDefault && (!tunnel.target || (!isLocalTunnel && !tunnel.remoteHost))}
              <span class="item-sub">尚未在 YAML 中配置 Target / Remote Host，请点击编辑填写后启动或保存到 YAML 预设</span>
            {:else}
              <span class="route-node is-local">127.0.0.1:{tunnel.localPort}</span>
              <span class="route-arrow">→</span>
              {#if tunnel.target}
                <span class="route-node is-ec2" title={`Target: ${tunnel.target}`}>{tunnel.target}</span>
              {/if}
              {#if isLocalTunnel}
                <span class="route-arrow">→</span>
                <span class="route-node is-remote">localhost:{tunnel.remotePort}</span>
              {:else if tunnel.remoteHost}
                <span class="route-arrow">→</span>
                <span class="route-node is-remote" title={`${tunnel.remoteHost}:${tunnel.remotePort}`}>
                  {tunnel.remoteHost.split(".")[0]}:{tunnel.remotePort}
                </span>
              {/if}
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
                  <circle cx="8" cy="15" r="4" />
                  <path d="M10.85 12.15 19 4" />
                  <path d="m18 5 2 2" />
                  <path d="m15 8 2 2" />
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
  .ssm-def-form {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: 10px;
    background: var(--card);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--border));
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.06);
  }
  .ssm-def-form.is-prod {
    border-color: color-mix(in srgb, var(--err) 55%, var(--border));
    border-left: 4px solid var(--err);
  }
  .ssm-def-head {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--border);
  }
  .ssm-def-title-row {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 13px;
    color: var(--text);
  }
  .ssm-acc-pill {
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-family: ui-monospace, monospace;
    background: rgba(59, 130, 246, 0.14);
    color: #3b82f6;
    border: 1px solid rgba(59, 130, 246, 0.35);
    font-weight: 600;
  }
  .ssm-route-preview {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    font-family: ui-monospace, monospace;
    font-size: 11px;
  }
  .route-node {
    padding: 2px 7px;
    border-radius: 6px;
    border: 1px solid var(--border);
    max-width: 240px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .route-node.is-local {
    background: rgba(59, 130, 246, 0.14);
    border-color: rgba(59, 130, 246, 0.4);
    color: #3b82f6;
    font-weight: 600;
  }
  .route-node.is-ec2 {
    background: rgba(245, 158, 11, 0.14);
    border-color: rgba(245, 158, 11, 0.4);
    color: #d97706;
    font-weight: 600;
  }
  .route-node.is-remote {
    background: rgba(16, 185, 129, 0.14);
    border-color: rgba(16, 185, 129, 0.4);
    color: #059669;
    font-weight: 600;
  }
  .route-arrow {
    color: var(--muted);
    font-weight: 700;
  }
  .ssm-def-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border-radius: 8px;
    background: var(--bg);
    border: 1px solid var(--border);
    border-left: 3px solid var(--border);
  }
  .ssm-def-group.is-auth {
    border-left-color: #3b82f6;
  }
  .ssm-def-group.is-mode {
    border-left-color: #8b5cf6;
  }
  .ssm-def-group.is-target {
    border-left-color: #10b981;
  }
  .ssm-group-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--muted);
  }
  .ssm-mode-cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 8px;
  }
  .ssm-mode-card {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 11px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--card);
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .ssm-mode-card:hover {
    border-color: var(--accent);
  }
  .ssm-mode-card.is-active {
    border-color: #8b5cf6;
    background: rgba(139, 92, 246, 0.12);
    box-shadow: 0 0 0 1px rgba(139, 92, 246, 0.35);
  }
  .mode-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border-radius: 7px;
    flex-shrink: 0;
  }
  .mode-ico.is-remote-ico {
    background: rgba(16, 185, 129, 0.16);
    color: #059669;
  }
  .mode-ico.is-ec2-ico {
    background: rgba(245, 158, 11, 0.16);
    color: #d97706;
  }
  .mode-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 2px;
  }
  .mode-text strong {
    font-size: 12px;
    color: var(--text);
  }
  .mode-text small {
    font-size: 10px;
    font-family: ui-monospace, monospace;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .field-icon-label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .ssm-input-row {
    display: flex;
    gap: 4px;
  }
  .port-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    display: inline-block;
  }
  .port-dot.is-local-dot {
    background: #3b82f6;
  }
  .port-dot.is-remote-dot {
    background: #10b981;
  }
  .mono-input {
    font-family: ui-monospace, monospace;
    font-variant-numeric: tabular-nums;
  }
  .ssm-def-actions {
    padding-top: 4px;
  }
  .ssm-btn-ico {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .ssm-tunnel-card {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .ssm-card-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 8px;
    flex-shrink: 0;
    margin-top: 1px;
    border: 1px solid var(--border);
  }
  .ssm-card-ico.is-remote-ico {
    background: rgba(16, 185, 129, 0.14);
    border-color: rgba(16, 185, 129, 0.4);
    color: #059669;
  }
  .ssm-card-ico.is-local-ico {
    background: rgba(245, 158, 11, 0.14);
    border-color: rgba(245, 158, 11, 0.4);
    color: #d97706;
  }
  .ssm-card-ico.is-prod {
    background: rgba(239, 68, 68, 0.14);
    border-color: rgba(239, 68, 68, 0.45);
    color: #ef4444;
  }
  .ssm-card-ico.is-connected {
    box-shadow: 0 0 0 2px rgba(16, 185, 129, 0.25);
  }
  .ssm-prof-chip {
    background: rgba(59, 130, 246, 0.12);
    border-color: rgba(59, 130, 246, 0.35);
    color: #3b82f6;
  }
  .ssm-card-route {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    margin-top: 5px;
    font-family: ui-monospace, monospace;
    font-size: 11px;
  }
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
