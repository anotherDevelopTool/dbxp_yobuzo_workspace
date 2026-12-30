<script>
  import { t } from "../lib/i18n.svelte.js";
  import { isProdEnv } from "../lib/env.js";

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
    onOpenMonitor,
    onAddProfile,
    onUpdateProfile,
    onDeleteProfile,
  } = $props();

  let query = $state("");
  let addFormOpen = $state(false);
  let editingProfileName = $state("");
  let addBusy = $state(false);
  let confirmDeleteName = $state("");
  let form = $state({
    name: "",
    label: "",
    ssoStartUrl: "",
    ssoRegion: "ap-northeast-1",
    ssoAccountId: "",
    ssoRoleName: "ReadOnlyAccess",
    region: "ap-northeast-1",
    ssoSession: "",
    description: "",
  });

  let startUrlSuggestions = $derived(
    [...new Set(profiles.map((p) => p.ssoStartUrl).filter(Boolean))]
  );
  let accountSuggestions = $derived(
    [...new Set(profiles.map((p) => p.ssoAccountId).filter(Boolean))]
  );

  function openAddForm() {
    if (addFormOpen && !editingProfileName) {
      addFormOpen = false;
      return;
    }
    editingProfileName = "";
    addFormOpen = true;
    form = {
      name: "",
      label: "",
      ssoStartUrl: startUrlSuggestions[0] || "",
      ssoRegion: "ap-northeast-1",
      ssoAccountId: "",
      ssoRoleName: "ReadOnlyAccess",
      region: "ap-northeast-1",
      ssoSession: "",
      description: "",
    };
  }

  function openEditForm(profile, event) {
    event?.stopPropagation?.();
    onSelectProfile?.(profile.name);
    if (addFormOpen && editingProfileName === profile.name) {
      addFormOpen = false;
      editingProfileName = "";
      return;
    }
    editingProfileName = profile.name;
    addFormOpen = true;
    form = {
      name: profile.name,
      label: profile.label && profile.label !== profile.name ? profile.label : "",
      ssoStartUrl: profile.ssoStartUrl || startUrlSuggestions[0] || "",
      ssoRegion: profile.ssoRegion || profile.region || "ap-northeast-1",
      ssoAccountId: profile.ssoAccountId || "",
      ssoRoleName: profile.ssoRoleName || "ReadOnlyAccess",
      region: profile.region || "ap-northeast-1",
      ssoSession: profile.ssoSession || profile.name,
      description: profile.description || "",
    };
  }

  async function submitAddProfile(e) {
    e?.preventDefault?.();
    const handler = editingProfileName ? onUpdateProfile : onAddProfile;
    if (!handler) return;
    addBusy = true;
    try {
      const ok = await handler({
        name: form.name.trim(),
        label: form.label.trim() || undefined,
        ssoStartUrl: form.ssoStartUrl.trim(),
        ssoRegion: form.ssoRegion.trim(),
        ssoAccountId: form.ssoAccountId.trim(),
        ssoRoleName: form.ssoRoleName.trim(),
        region: form.region.trim() || form.ssoRegion.trim(),
        ssoSession: form.ssoSession.trim() || form.name.trim(),
        description: form.description.trim() || undefined,
      });
      if (ok) {
        addFormOpen = false;
        editingProfileName = "";
      }
    } finally {
      addBusy = false;
    }
  }

  function envRank(profile) {
    if (isProdEnv(profile.name, profile.label, profile.description)) return 2;
    const text = [profile.name, profile.label, profile.description]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    if (/(?:^|[-_./\s])(?:staging|stg)(?:$|[-_./\s])/.test(text)) return 0;
    return 1;
  }

  let filtered = $derived(
    profiles
      .filter((p) => {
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
      .sort((a, b) => {
        const ra = envRank(a);
        const rb = envRank(b);
        if (ra !== rb) return ra - rb;
        const la = a.name.toLowerCase();
        const lb = b.name.toLowerCase();
        if (la < lb) return -1;
        if (la > lb) return 1;
        return a.name.localeCompare(b.name);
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
      placeholder={t("ssoFilterPlaceholder")}
      bind:value={query}
    />
    <button
      type="button"
      class="btn btn-sm btn-icon-sq sso-add-btn"
      onclick={openAddForm}
      title={addFormOpen ? "关闭表单" : "新增 AWS SSO Profile"}
      aria-label="新增 AWS SSO Profile"
    >
      <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        {#if addFormOpen}
          <line x1="18" y1="6" x2="6" y2="18" />
          <line x1="6" y1="6" x2="18" y2="18" />
        {:else}
          <line x1="12" y1="5" x2="12" y2="19" />
          <line x1="5" y1="12" x2="19" y2="12" />
        {/if}
      </svg>
    </button>
    <button
      class="btn btn-ghost btn-icon-sq"
      onclick={onRefresh}
      disabled={loading}
      title={loading ? t("ssoChecking") : t("ssoRefresh")}
      aria-label={loading ? t("ssoChecking") : t("ssoRefresh")}
    >
      <svg class:spin={loading} viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M21 12a9 9 0 1 1-2.64-6.36" />
        <path d="M21 3v6h-6" />
      </svg>
    </button>
  </div>

  {#if addFormOpen}
    {@const formIsProd = isProdEnv(form.name, form.label, form.description)}
    <div class="sso-def-form" class:is-prod={formIsProd} role="region" aria-label={editingProfileName ? "修改 AWS SSO Profile" : "新增 AWS SSO Profile"}>
      <!-- Header + Live Preview (matching SSM definition style) -->
      <div class="sso-def-head">
        <div class="sso-def-title-row">
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="8" cy="15" r="4" />
            <path d="M10.85 12.15 19 4" />
            <path d="m18 5 2 2" />
            <path d="m15 8 2 2" />
          </svg>
          <strong>{editingProfileName ? `修改 AWS SSO Profile` : `新增 AWS SSO Profile`}</strong>
          {#if formIsProd}
            <span class="badge-prod">PROD</span>
          {/if}
          <span class="sso-def-sub">~/.aws/config</span>
        </div>
        <div class="sso-def-preview">
          <span class="p-node is-name">{form.name || "profile-name"}</span>
          <span class="p-sep">·</span>
          <span class="p-node is-acc">{form.ssoAccountId || "12-digit Account"}</span>
          <span class="p-sep">·</span>
          <span class="p-node is-role">{form.ssoRoleName || "Role"}</span>
          <span class="p-sep">·</span>
          <span class="p-node is-reg">{form.region || form.ssoRegion || "region"}</span>
        </div>
      </div>

      <!-- Group 1: Basic Info -->
      <div class="sso-def-group is-basic">
        <div class="sso-group-lbl">
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2" />
            <circle cx="12" cy="7" r="4" />
          </svg>
          <span>基础信息</span>
        </div>
        <div class="form-grid">
          <label class="field">
            <span>Profile 名称 *</span>
            <input
              class="input mono-in"
              bind:value={form.name}
              placeholder="e.g. dev-readonly"
              readonly={Boolean(editingProfileName)}
              required
            />
          </label>
          <label class="field">
            <span>显示名称 (可选)</span>
            <input class="input" bind:value={form.label} placeholder="e.g. Dev (ap-northeast-1)" />
          </label>
          <label class="field field-wide">
            <span>备注说明 (可选)</span>
            <input class="input" bind:value={form.description} placeholder="环境说明..." />
          </label>
        </div>
      </div>

      <!-- Group 2: SSO Portal & Session -->
      <div class="sso-def-group is-sso">
        <div class="sso-group-lbl">
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="10" />
            <line x1="2" y1="12" x2="22" y2="12" />
            <path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" />
          </svg>
          <span>SSO 门户与独立会话 (登出互不影响)</span>
        </div>
        <div class="form-grid">
          <label class="field field-wide">
            <span>SSO Start URL *</span>
            <input class="input mono-in" list="sso-start-urls" bind:value={form.ssoStartUrl} placeholder="https://xxx.awsapps.com/start" required />
            <datalist id="sso-start-urls">
              {#each startUrlSuggestions as u}
                <option value={u}></option>
              {/each}
            </datalist>
          </label>
          <label class="field">
            <span>SSO Region *</span>
            <input class="input mono-in" bind:value={form.ssoRegion} placeholder="ap-northeast-1" required />
          </label>
          <label class="field">
            <span>SSO Session (留空同 Profile 名)</span>
            <input class="input mono-in" bind:value={form.ssoSession} placeholder={form.name || "独立会话名"} />
          </label>
        </div>
      </div>

      <!-- Group 3: Account & Role -->
      <div class="sso-def-group is-role">
        <div class="sso-group-lbl">
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
          </svg>
          <span>目标账户与权限角色</span>
        </div>
        <div class="form-grid">
          <label class="field">
            <span>SSO Account ID (12位) *</span>
            <input class="input mono-in" list="sso-account-ids" bind:value={form.ssoAccountId} placeholder="795834144449" maxlength="12" required />
            <datalist id="sso-account-ids">
              {#each accountSuggestions as a}
                <option value={a}></option>
              {/each}
            </datalist>
          </label>
          <label class="field">
            <span>SSO Role Name *</span>
            <input class="input mono-in" list="sso-role-names" bind:value={form.ssoRoleName} placeholder="ReadOnlyAccess" required />
            <datalist id="sso-role-names">
              <option value="ReadOnlyAccess"></option>
              <option value="AdministratorAccess"></option>
            </datalist>
          </label>
          <label class="field">
            <span>CLI Region</span>
            <input class="input mono-in" bind:value={form.region} placeholder="ap-northeast-1" />
          </label>
        </div>
      </div>

      <div class="sso-add-actions">
        <button type="button" class="btn btn-ghost btn-sm" onclick={() => { addFormOpen = false; editingProfileName = ""; }}>取消</button>
        <button type="button" class="btn btn-primary btn-sm" disabled={addBusy} onclick={submitAddProfile}>
          {addBusy ? "保存中..." : editingProfileName ? "保存修改" : "添加 Profile"}
        </button>
      </div>
    </div>
  {/if}

  {#if filtered.length === 0}
    <div class="empty-state">
      {t("ssoEmpty")}
    </div>
  {:else}
    <div class="list-stack">
      {#each filtered as profile (profile.name)}
        {@const isActive = profile.status === "valid"}
        {@const isSelected = selectedProfile === profile.name}
        {@const isProd = isProdEnv(profile.name, profile.label, profile.description)}
        <div
          class="item-card sso-card"
          class:is-active={isActive}
          class:is-starting={profile.loggingIn}
          class:is-selected={isSelected}
          class:is-prod-card={isProd}
          onclick={() => onSelectProfile?.(profile.name)}
          role="presentation"
        >
          <div class="sso-card-ico" class:is-valid={isActive} class:is-prod={isProd} class:is-warn={profile.loggingIn}>
            {#if isProd}
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
              </svg>
            {:else}
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="8" cy="15" r="4" />
                <path d="M10.85 12.15 19 4" />
                <path d="m18 5 2 2" />
                <path d="m15 8 2 2" />
              </svg>
            {/if}
          </div>

          <div class="item-main">
            <div class="item-title-row">
              {#if isProd}
                <span class="badge-prod">{t("prodEnvBadge")}</span>
              {/if}
              <span class="item-title">{profile.label}</span>
              {#if profile.label !== profile.name}
                <code class="tag tag-mono">{profile.name}</code>
              {/if}
              {#if profile.region}
                <span class="tag">{profile.region}</span>
              {/if}
              {#if profile.loggingIn}
                <span class="badge badge-warn">{t("ssoLoggingInBadge")}</span>
              {:else if profile.status === "valid"}
                <span class="badge badge-ok">
                  {t("ssoValid")} · {formatRemaining(profile.remainingMinutes)}
                </span>
              {:else if profile.status === "expired"}
                <span class="badge badge-err">{t("ssoExpired")}</span>
              {:else}
                <span class="badge badge-muted">{t("ssoUnknown")}</span>
              {/if}
            </div>

            {#if profile.ssoAccountId || profile.ssoRoleName || profile.ssoSession}
              <div class="sso-meta-chips">
                {#if profile.ssoSession}
                  <span class="meta-chip is-session" title={`Session: ${profile.ssoSession}`}>{profile.ssoSession}</span>
                {/if}
                {#if profile.ssoAccountId}
                  <span class="meta-chip is-account" title={`Account: ${profile.ssoAccountId}`}>{profile.ssoAccountId}</span>
                {/if}
                {#if profile.ssoRoleName}
                  {@const isReadOnlyRole = /readonly/i.test(profile.ssoRoleName)}
                  {@const isAdminRole = /admin/i.test(profile.ssoRoleName)}
                  <span
                    class="meta-chip"
                    class:is-role-ro={isReadOnlyRole}
                    class:is-role-admin={isAdminRole}
                    class:is-role-other={!isReadOnlyRole && !isAdminRole}
                    title={`Role: ${profile.ssoRoleName}`}
                  >{profile.ssoRoleName}</span>
                {/if}
              </div>
            {/if}

            {#if profile.description}
              <div class="item-sub sso-desc">{profile.description}</div>
            {/if}

            {#if profile.loggingIn && (profile.userCode || profile.authUrl)}
              <div class="auth-hint">
                {#if profile.userCode}
                  <span>{t("ssoAuthCode")}: <strong>{profile.userCode}</strong></span>
                {/if}
                {#if profile.authUrl}
                  <a href={profile.authUrl} target="_blank" rel="noreferrer">
                    {t("ssoOpenAuthPage")}
                  </a>
                {/if}
              </div>
            {/if}

            {#if profile.lastError}
              <div class="error-inline">{profile.lastError}</div>
            {/if}
          </div>

          <div class="item-actions sso-actions">
            <button
              class="btn btn-sm btn-icon-sq {profile.status === 'expired' ? 'btn-primary' : 'btn-ghost'}"
              onclick={(e) => {
                e.stopPropagation();
                onSelectProfile?.(profile.name);
                onLogin(profile.name);
              }}
              disabled={profile.loggingIn}
              title={profile.loggingIn ? t("ssoLoggingInBtn") : profile.status === "valid" ? t("ssoReloginBtn") : t("ssoLoginBtn")}
              aria-label={profile.loggingIn ? t("ssoLoggingInBtn") : profile.status === "valid" ? t("ssoReloginBtn") : t("ssoLoginBtn")}
            >
              <svg class:spin={profile.loggingIn} viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="8" cy="15" r="4" />
                <path d="M10.85 12.15 19 4" />
                <path d="m18 5 2 2" />
                <path d="m15 8 2 2" />
              </svg>
            </button>

            {#if profile.status === "valid" && !profile.loggingIn}
              <button
                class="btn btn-sm btn-icon-sq btn-danger"
                onclick={(e) => {
                  e.stopPropagation();
                  onSelectProfile?.(profile.name);
                  onLogout?.(profile.name);
                }}
                title={t("ssoForceLogoutBtn")}
                aria-label={t("ssoForceLogoutBtn")}
              >
                <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M18.36 6.64a9 9 0 1 1-12.73 0" />
                  <line x1="12" y1="2" x2="12" y2="12" />
                </svg>
              </button>
            {/if}

            <button
              class="btn btn-sm btn-icon-sq btn-ghost"
              onclick={(e) => {
                e.stopPropagation();
                onSelectProfile?.(profile.name);
                onVerify(profile.name);
              }}
              disabled={Boolean(verifyingMap[profile.name])}
              title={verifyingMap[profile.name] ? t("ssoVerifyingBtn") : t("ssoVerifyBtn")}
              aria-label={verifyingMap[profile.name] ? t("ssoVerifyingBtn") : t("ssoVerifyBtn")}
            >
              <svg class:spin={Boolean(verifyingMap[profile.name])} viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
                <path d="m9 12 2 2 4-4" />
              </svg>
            </button>

            <button
              class="btn btn-sm btn-icon-sq btn-primary sso-open-monitor"
              onclick={(e) => {
                e.stopPropagation();
                onSelectProfile?.(profile.name);
                onOpenMonitor?.(profile);
              }}
              disabled={profile.status !== "valid" || profile.loggingIn || Boolean(verifyingMap[profile.name])}
              title={profile.status === "valid"
                ? t("openMonitorTitleValid")
                : t("openMonitorTitleInvalid")}
              aria-label={t("openMonitorBtn")}
            >
              <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="2" y="3" width="20" height="14" rx="2" />
                <path d="M6 10h2.5l1.5-3.5 2.5 7 1.5-3.5H18" />
                <path d="M8 21h8M12 17v4" />
              </svg>
            </button>

            {#if onUpdateProfile}
              <button
                type="button"
                class="btn btn-sm btn-icon-sq sso-edit-btn"
                class:is-editing={addFormOpen && editingProfileName === profile.name}
                onclick={(e) => openEditForm(profile, e)}
                title={`修改 ${profile.name}`}
                aria-label={`修改 ${profile.name}`}
              >
                <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M12 20h9" />
                  <path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z" />
                </svg>
              </button>
            {/if}

            {#if onDeleteProfile}
              {#if confirmDeleteName === profile.name}
                <button
                  type="button"
                  class="btn btn-sm btn-danger"
                  onclick={(e) => {
                    e.stopPropagation();
                    confirmDeleteName = "";
                    onDeleteProfile(profile.name);
                  }}
                >删除</button>
                <button
                  type="button"
                  class="btn btn-sm btn-ghost"
                  onclick={(e) => {
                    e.stopPropagation();
                    confirmDeleteName = "";
                  }}
                >取消</button>
              {:else}
                <button
                  type="button"
                  class="btn btn-sm btn-icon-sq sso-del-btn"
                  onclick={(e) => {
                    e.stopPropagation();
                    onSelectProfile?.(profile.name);
                    confirmDeleteName = profile.name;
                  }}
                  title={`从 ~/.aws/config 删除 ${profile.name}`}
                  aria-label={`删除 ${profile.name}`}
                >
                  <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <polyline points="3 6 5 6 21 6" />
                    <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
                  </svg>
                </button>
              {/if}
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .sso-card {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .sso-card-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 8px;
    flex-shrink: 0;
    margin-top: 1px;
    background: var(--bg);
    border: 1px solid var(--border);
    color: var(--muted);
  }
  .sso-card-ico.is-valid {
    background: rgba(16, 185, 129, 0.14);
    border-color: rgba(16, 185, 129, 0.45);
    color: #059669;
  }
  .sso-card-ico.is-warn {
    background: rgba(245, 158, 11, 0.16);
    border-color: rgba(245, 158, 11, 0.45);
    color: #d97706;
  }
  .sso-card-ico.is-prod {
    background: rgba(239, 68, 68, 0.14);
    border-color: rgba(239, 68, 68, 0.45);
    color: #ef4444;
  }
  .sso-meta-chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    margin-top: 4px;
  }
  .meta-chip {
    display: inline-flex;
    align-items: center;
    padding: 1px 6px;
    border-radius: 999px;
    font-size: 10.5px;
    font-family: ui-monospace, monospace;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--muted);
  }
  .meta-chip.is-session {
    background: rgba(59, 130, 246, 0.12);
    border-color: rgba(59, 130, 246, 0.35);
    color: #3b82f6;
  }
  .meta-chip.is-account {
    background: rgba(245, 158, 11, 0.12);
    border-color: rgba(245, 158, 11, 0.35);
    color: #d97706;
  }
  .meta-chip.is-role-ro {
    background: rgba(16, 185, 129, 0.12);
    border-color: rgba(16, 185, 129, 0.35);
    color: #059669;
    font-weight: 600;
  }
  .meta-chip.is-role-admin {
    background: rgba(239, 68, 68, 0.12);
    border-color: rgba(239, 68, 68, 0.35);
    color: #dc2626;
    font-weight: 600;
  }
  .meta-chip.is-role-other {
    background: rgba(139, 92, 246, 0.12);
    border-color: rgba(139, 92, 246, 0.35);
    color: #7c3aed;
  }
  .sso-desc {
    margin-top: 3px;
    font-size: 11px;
  }
  .sso-add-btn {
    color: #059669 !important;
    background: rgba(16, 185, 129, 0.12) !important;
    border: 1px solid rgba(16, 185, 129, 0.4) !important;
  }
  .sso-add-btn:hover {
    color: #fff !important;
    background: #059669 !important;
    border-color: #059669 !important;
  }
  .sso-def-form {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: 10px;
    background: var(--card);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--border));
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.06);
  }
  .sso-def-form.is-prod {
    border-color: color-mix(in srgb, var(--err) 55%, var(--border));
    border-left: 4px solid var(--err);
  }
  .sso-def-head {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--border);
  }
  .sso-def-title-row {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 13px;
    color: var(--text);
  }
  .sso-def-sub {
    margin-left: auto;
    font-size: 10.5px;
    font-family: ui-monospace, monospace;
    color: var(--muted);
  }
  .sso-def-preview {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-family: ui-monospace, monospace;
  }
  .p-node {
    padding: 2px 7px;
    border-radius: 6px;
    border: 1px solid var(--border);
    font-weight: 600;
  }
  .p-node.is-name { background: rgba(59, 130, 246, 0.14); border-color: rgba(59, 130, 246, 0.4); color: #3b82f6; }
  .p-node.is-acc { background: rgba(245, 158, 11, 0.14); border-color: rgba(245, 158, 11, 0.4); color: #d97706; }
  .p-node.is-role { background: rgba(139, 92, 246, 0.14); border-color: rgba(139, 92, 246, 0.4); color: #7c3aed; }
  .p-node.is-reg { background: rgba(16, 185, 129, 0.14); border-color: rgba(16, 185, 129, 0.4); color: #059669; }
  .p-sep { color: var(--muted); font-weight: 700; }
  .sso-def-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border-radius: 8px;
    background: var(--bg);
    border: 1px solid var(--border);
    border-left: 3px solid var(--border);
  }
  .sso-def-group.is-basic { border-left-color: #3b82f6; }
  .sso-def-group.is-sso { border-left-color: #8b5cf6; }
  .sso-def-group.is-role { border-left-color: #10b981; }
  .sso-group-lbl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--muted);
  }
  .mono-in {
    font-family: ui-monospace, monospace;
  }
  .sso-edit-btn {
    color: #2563eb;
    background: rgba(37, 99, 235, 0.08);
    border: 1px solid rgba(37, 99, 235, 0.28);
  }
  .sso-edit-btn:hover,
  .sso-edit-btn.is-editing {
    color: #fff;
    background: #2563eb;
    border-color: #2563eb;
  }
  .sso-add-actions {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
  .sso-del-btn {
    color: var(--muted);
    background: transparent;
    border: 1px solid transparent;
  }
  .sso-del-btn:hover {
    color: var(--err);
    background: rgba(239, 68, 68, 0.12);
    border-color: rgba(239, 68, 68, 0.4);
  }
  .sso-actions {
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
  .sso-open-monitor {
    margin-left: 2px;
  }
  .spin {
    animation: ssoSpin 0.9s linear infinite;
  }
  @keyframes ssoSpin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
</style>
