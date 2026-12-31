<script>
  import { ENV_PRESETS } from "../../lib/playground/store.svelte.js";
  import ServiceBrandIcon from "../ServiceBrandIcon.svelte";

  let {
    store,
    ssmTunnels = [],
    drawerOpen = true,
    subView = "debug",
    locustTaskCount = 0,
    locustRunning = false,
    onSwitchSubView,
    onOpenQuickJump,
    onToggleDrawer,
    onOpenRegen,
  } = $props();

  let runningTunnels = $derived(
    (ssmTunnels || []).filter((t) => t?.running && t?.localPort),
  );

  let totalRoutes = $derived(store.catalog?.meta?.stats?.totalRoutes || store.routes.length || 0);
  let mappedRoutes = $derived(store.catalog?.meta?.stats?.mappedRoutes || 0);

  let tokenShortLabel = $derived.by(() => {
    if (!store.activeToken) return "未ログイン";
    const scopeShort = String(store.activeScope || "APP").replace(/^YOBUZO_/, "");
    const tok = String(store.activeToken).replace(/^Bearer\s+/i, "");
    return `${scopeShort}: ${tok.slice(0, 10)}…`;
  });

  function handleEnvChange(e) {
    const val = e.currentTarget.value;
    if (val.startsWith("ssm:")) {
      const port = val.slice(4);
      store.setEnv("custom", `http://127.0.0.1:${port}`);
    } else {
      store.setEnv(val);
    }
  }
</script>

<header class="pg-topbar">
  <div class="pg-brand">
    <ServiceBrandIcon type="api_playground" size={20} />
    <strong>API Playground</strong>
    <span class="pg-meta-badge" title={store.catalogPath || store.catalogSource || ""}>
      {#if totalRoutes > 0}
        {totalRoutes} API · {mappedRoutes} 連携済
      {:else}
        読込中...
      {/if}
    </span>
    <div class="pg-subview-switch" role="tablist">
      <button
        type="button"
        role="tab"
        aria-selected={subView === "debug"}
        class="pg-sv-btn"
        class:active={subView === "debug"}
        onclick={() => onSwitchSubView?.("debug")}
      >
        API 调试
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={subView === "locust"}
        class="pg-sv-btn"
        class:active={subView === "locust"}
        onclick={() => onSwitchSubView?.("locust")}
      >
        {#if locustRunning}<span class="pg-locust-live"></span>{/if}
        Locust 压测{#if locustTaskCount > 0} ({locustTaskCount}){/if}
      </button>
    </div>
    <button
      type="button"
      class="pg-qj-trigger"
      onclick={() => onOpenQuickJump?.()}
      title="快速跳转 API (Ctrl+K / ⌘K)"
    >
      <span>🔍</span>
      <kbd>Ctrl+K</kbd>
    </button>
  </div>

  <div class="pg-topbar-controls">
    <label class="pg-ctrl-group">
      <span>環境</span>
      <select class="pg-env-select" value={store.envId} onchange={handleEnvChange}>
        {#each ENV_PRESETS as env (env.id)}
          <option value={env.id}>{env.id === "local" ? "Local" : env.id === "staging" ? "Staging" : "Custom"}</option>
        {/each}
        {#if runningTunnels.length > 0}
          <optgroup label="SSM 隧道">
            {#each runningTunnels as tun (tun.id)}
              <option value={`ssm:${tun.localPort}`}>
                SSM: {tun.label || tun.id} (:{tun.localPort})
              </option>
            {/each}
          </optgroup>
        {/if}
      </select>
    </label>

    <input
      type="text"
      class="pg-base-input"
      placeholder="http://127.0.0.1:40000"
      value={store.baseUrl}
      oninput={(e) => store.setBaseUrl(e.currentTarget.value)}
    />

    <button
      type="button"
      class="pg-auth-pill"
      class:ok={Boolean(store.activeToken)}
      onclick={onToggleDrawer}
      title="クリックしてコンテキスト変数を表示"
    >
      <span class="pg-auth-dot"></span>
      <span>{tokenShortLabel}</span>
    </button>

    <button type="button" class="pg-tb-btn" onclick={onOpenRegen} title="最新コードを再スキャンして API カタログを更新">
      再生成
    </button>

    <button
      type="button"
      class="pg-tb-btn ghost"
      class:active={drawerOpen}
      onclick={onToggleDrawer}
      title="コンテキスト変数ドロワーの表示切替"
    >
      コンテキスト
    </button>
  </div>
</header>

<style>
  .pg-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 16px;
    background: var(--pg-topbar-bg, rgba(255, 255, 255, 0.85));
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    border-bottom: 1px solid var(--pg-divider, #cbd5e1);
    box-shadow: 0 2px 10px rgba(15, 23, 42, 0.05);
    flex-shrink: 0;
    z-index: 20;
    flex-wrap: wrap;
  }

  .pg-brand {
    display: flex;
    align-items: center;
    gap: 9px;
    white-space: nowrap;
  }

  .pg-brand strong {
    font-size: 14px;
    font-weight: 800;
    letter-spacing: -0.01em;
    background: linear-gradient(120deg, var(--pg-brand-a, #0f172a) 10%, #2563eb 60%, #0891b2 100%);
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }

  .pg-brand-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: linear-gradient(135deg, #3b82f6, #6366f1, #06b6d4);
    box-shadow: 0 0 10px rgba(59, 130, 246, 0.45);
    flex-shrink: 0;
  }

  .pg-subview-switch {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border-radius: 8px;
    background: var(--pg-panel, #f1f5f9);
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.14));
    margin-left: 4px;
  }

  .pg-sv-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: transparent;
    color: var(--pg-text-soft, #475569);
    font-size: 11.5px;
    font-weight: 600;
    padding: 3px 10px;
    border-radius: 6px;
    cursor: pointer;
  }

  .pg-sv-btn.active {
    background: #2563eb;
    color: #ffffff;
  }

  .pg-locust-live {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #10b981;
    box-shadow: 0 0 6px #10b981;
  }

  .pg-qj-trigger {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.14));
    background: var(--pg-panel, #f1f5f9);
    color: var(--pg-text-soft, #475569);
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 7px;
    cursor: pointer;
  }

  .pg-qj-trigger:hover {
    border-color: #3b82f6;
    color: #2563eb;
  }

  .pg-qj-trigger kbd {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 10px;
    opacity: 0.85;
  }

  .pg-meta-badge {
    font-size: 11px;
    font-weight: 600;
    color: var(--pg-text-soft, #334155);
    background: var(--pg-panel, #f1f5f9);
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.14));
    padding: 2px 9px;
    border-radius: 999px;
  }

  .pg-topbar-controls {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .pg-ctrl-group {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--pg-muted, #64748b);
    font-weight: 600;
  }

  .pg-env-select {
    height: 30px;
    padding: 0 8px;
    border-radius: 8px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.16));
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .pg-base-input {
    width: 220px;
    height: 30px;
    padding: 0 10px;
    border-radius: 8px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.16));
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
  }
  .pg-base-input:focus {
    outline: none;
    border-color: #3b82f6;
    box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.12);
  }

  .pg-auth-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 11px;
    border-radius: 999px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.15));
    background: var(--pg-panel, #f1f5f9);
    color: var(--pg-muted, #64748b);
    font-size: 11.5px;
    font-weight: 600;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .pg-auth-pill.ok {
    background: var(--pg-green-bg);
    border-color: var(--pg-green-border);
    color: var(--pg-green-fg);
  }
  .pg-auth-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--pg-muted);
  }
  .pg-auth-pill.ok .pg-auth-dot {
    background: var(--pg-green-fg);
    box-shadow: 0 0 0 3px rgba(22, 163, 74, 0.22);
  }

  .pg-tb-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 30px;
    padding: 0 11px;
    border-radius: 8px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.16));
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.12s ease;
  }
  .pg-tb-btn:hover {
    border-color: #93c5fd;
    background: var(--pg-hover, #f8fafc);
  }
  .pg-tb-btn.ghost {
    border-color: transparent;
    background: transparent;
  }
  .pg-tb-btn.ghost:hover {
    background: var(--pg-panel, #f1f5f9);
  }
  .pg-tb-btn.active {
    background: var(--pg-accent-soft);
    border-color: var(--pg-accent-border);
    color: var(--pg-accent-fg);
  }
</style>
