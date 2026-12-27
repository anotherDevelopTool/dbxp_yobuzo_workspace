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
      placeholder={t("ssoFilterPlaceholder")}
      bind:value={query}
    />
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
          class="item-card"
          class:is-active={isActive}
          class:is-starting={profile.loggingIn}
          class:is-selected={isSelected}
          class:is-prod-card={isProd}
          onclick={() => onSelectProfile?.(profile.name)}
          role="presentation"
        >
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
                onLogin(profile.name);
              }}
              disabled={profile.loggingIn}
              title={profile.loggingIn ? t("ssoLoggingInBtn") : profile.status === "valid" ? t("ssoReloginBtn") : t("ssoLoginBtn")}
              aria-label={profile.loggingIn ? t("ssoLoggingInBtn") : profile.status === "valid" ? t("ssoReloginBtn") : t("ssoLoginBtn")}
            >
              <svg class:spin={profile.loggingIn} viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4" />
                <polyline points="10 17 15 12 10 7" />
                <line x1="15" y1="12" x2="3" y2="12" />
              </svg>
            </button>

            {#if profile.status === "valid" && !profile.loggingIn}
              <button
                class="btn btn-sm btn-icon-sq btn-danger"
                onclick={(e) => {
                  e.stopPropagation();
                  onLogout?.(profile.name);
                }}
                title={t("ssoForceLogoutBtn")}
                aria-label={t("ssoForceLogoutBtn")}
              >
                <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
                  <polyline points="16 17 21 12 16 7" />
                  <line x1="21" y1="12" x2="9" y2="12" />
                </svg>
              </button>
            {/if}

            <button
              class="btn btn-sm btn-icon-sq btn-ghost"
              onclick={(e) => {
                e.stopPropagation();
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
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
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
