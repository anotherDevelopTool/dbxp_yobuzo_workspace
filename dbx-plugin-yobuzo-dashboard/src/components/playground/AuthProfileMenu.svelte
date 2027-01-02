<script>
  import { formatShortLabel, getExpiryStatus } from "../../lib/playground/authProfiles.js";

  let { store, onToggleDrawer } = $props();

  let open = $state(false);
  let editingId = $state("");
  let editingLabel = $state("");
  let adding = $state(false);
  let addLabel = $state("");
  let addToken = $state("");
  let copiedId = $state("");
  let wrapEl = $state(null);

  let scopeShort = $derived(String(store.activeScope || "APP").replace(/^YOBUZO_/, ""));
  let profiles = $derived(store.activeAuthProfiles || []);
  let active = $derived(store.activeAuthProfile || null);
  let activeExpiry = $derived(active ? getExpiryStatus(active.expiresAt) : { expired: false, text: "" });

  let pillLabel = $derived.by(() => {
    if (active) {
      const count = profiles.length > 1 ? ` (${profiles.length})` : "";
      return `${scopeShort} · ${formatShortLabel(active, 12)}${count}`;
    }
    if (!store.activeToken) return `${scopeShort} · 未ログイン`;
    const tok = String(store.activeToken).replace(/^Bearer\s+/i, "");
    return `${scopeShort}: ${tok.slice(0, 10)}…`;
  });

  function handleWindowClick(e) {
    if (!open || !wrapEl) return;
    if (!e.isConnected && e.target?.isConnected === false) return;
    if (!wrapEl.contains(e.target)) {
      open = false;
      editingId = "";
      adding = false;
    }
  }

  function startRename(p, e) {
    e.stopPropagation();
    editingId = p.id;
    editingLabel = p.label || p.accountKey || "";
  }

  function commitRename(p) {
    if (editingLabel.trim()) {
      store.renameAuthProfile(p.id, editingLabel.trim());
    }
    editingId = "";
  }

  async function copyToken(p, e) {
    e.stopPropagation();
    try {
      await navigator.clipboard.writeText(p.token || "");
      copiedId = p.id;
      setTimeout(() => {
        if (copiedId === p.id) copiedId = "";
      }, 1200);
    } catch {
      // ignore clipboard errors
    }
  }

  function submitAdd() {
    if (!addToken.trim()) return;
    store.addManualAuthProfile({ label: addLabel.trim(), token: addToken.trim() });
    addLabel = "";
    addToken = "";
    adding = false;
  }
</script>

<svelte:window onclick={handleWindowClick} />

<div class="ap-wrap" bind:this={wrapEl}>
  <button
    type="button"
    class="pg-auth-pill"
    class:ok={Boolean(store.activeToken) && !activeExpiry.expired}
    class:warn={Boolean(store.activeToken) && activeExpiry.expired}
    onclick={() => (open = !open)}
    title="点击切换已保存的登录用户会话（最多 10 个 / Scope）"
  >
    <span class="pg-auth-dot"></span>
    <span>{pillLabel}</span>
    <span class="ap-caret">▾</span>
  </button>

  {#if open}
    <div
      class="ap-popover"
      role="menu"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => { if (e.key === "Escape") { open = false; adding = false; editingId = ""; } }}
    >
      <div class="ap-head">
        <strong>{scopeShort} 登录会话 ({profiles.length}/10)</strong>
        <button
          type="button"
          class="ap-link-btn"
          onclick={() => { open = false; onToggleDrawer?.(); }}
        >
          Context
        </button>
      </div>

      {#if profiles.length === 0}
        <div class="ap-empty">
          暂无多用户会话。调用登录 API 成功后会自动记录到这里（按用户去重，最多保留 10 个）。
        </div>
      {:else}
        <div class="ap-list">
          {#each profiles as p (p.id)}
            {@const exp = getExpiryStatus(p.expiresAt)}
            {@const isCurrent = active?.id === p.id}
            <div
              class="ap-item"
              class:current={isCurrent}
              class:other-env={p.envId && p.envId !== store.envId}
              role="menuitem"
              tabindex="0"
              onclick={() => { store.switchAuthProfile(p.id); open = false; }}
              onkeydown={(e) => { if (e.key === "Enter") { store.switchAuthProfile(p.id); open = false; } }}
            >
              <div class="ap-item-top">
                <span class="ap-check">{isCurrent ? "✓" : ""}</span>
                {#if editingId === p.id}
                  <input
                    class="ap-rename-input"
                    bind:value={editingLabel}
                    onclick={(e) => e.stopPropagation()}
                    onkeydown={(e) => {
                      if (e.key === "Enter") commitRename(p);
                      if (e.key === "Escape") editingId = "";
                    }}
                    onblur={() => commitRename(p)}
                  />
                {:else}
                  <span class="ap-label" title={p.label}>{p.label || p.accountKey}</span>
                {/if}
                {#if p.envId}
                  <span class="ap-env-tag">{p.envId}</span>
                {/if}
                <span class="ap-exp" class:expired={exp.expired}>{exp.text}</span>
              </div>

              <div class="ap-item-sub">
                <span class="ap-acct" title={p.accountKey}>{p.accountKey}</span>
                <div class="ap-actions">
                  <button type="button" class="ap-icon-btn" title="重命名" onclick={(e) => startRename(p, e)}>✎</button>
                  <button
                    type="button"
                    class="ap-icon-btn"
                    class:pinned={p.pinned}
                    title={p.pinned ? "取消置顶（允许自动淘汰）" : "置顶（不被自动淘汰）"}
                    onclick={(e) => { e.stopPropagation(); store.togglePinAuthProfile(p.id); }}
                  >
                    {p.pinned ? "★" : "☆"}
                  </button>
                  <button type="button" class="ap-icon-btn" title="复制 Token" onclick={(e) => copyToken(p, e)}>
                    {copiedId === p.id ? "已复制" : "复制"}
                  </button>
                  <button
                    type="button"
                    class="ap-icon-btn danger"
                    title="删除会话"
                    onclick={(e) => { e.stopPropagation(); store.deleteAuthProfile(p.id); }}
                  >
                    ×
                  </button>
                </div>
              </div>
            </div>
          {/each}
        </div>
      {/if}

      <div class="ap-foot">
        {#if adding}
          <div class="ap-add-form">
            <input
              type="text"
              class="ap-add-input"
              placeholder="备注名（如：乘客A / 管理员）"
              bind:value={addLabel}
            />
            <input
              type="text"
              class="ap-add-input mono"
              placeholder="粘贴 JWT 或 Bearer Token..."
              bind:value={addToken}
              onkeydown={(e) => { if (e.key === "Enter") submitAdd(); }}
            />
            <div class="ap-add-btns">
              <button type="button" class="ap-btn ghost" onclick={(e) => { e.stopPropagation(); adding = false; }}>取消</button>
              <button type="button" class="ap-btn primary" onclick={(e) => { e.stopPropagation(); submitAdd(); }}>保存并切换</button>
            </div>
          </div>
        {:else}
          <button type="button" class="ap-add-trigger" onclick={(e) => { e.stopPropagation(); adding = true; }}>
            + 手动添加 Token 会话
          </button>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .ap-wrap {
    position: relative;
    display: inline-flex;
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
    max-width: 240px;
    overflow: hidden;
    white-space: nowrap;
  }
  .pg-auth-pill > span:nth-child(2) {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pg-auth-pill.ok {
    background: var(--pg-green-bg);
    border-color: var(--pg-green-border);
    color: var(--pg-green-fg);
  }
  .pg-auth-pill.warn {
    background: rgba(245, 158, 11, 0.14);
    border-color: rgba(245, 158, 11, 0.45);
    color: #d97706;
  }
  .pg-auth-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--pg-muted);
    flex-shrink: 0;
  }
  .pg-auth-pill.ok .pg-auth-dot {
    background: var(--pg-green-fg);
    box-shadow: 0 0 0 3px rgba(22, 163, 74, 0.22);
  }
  .pg-auth-pill.warn .pg-auth-dot {
    background: #f59e0b;
    box-shadow: 0 0 0 3px rgba(245, 158, 11, 0.22);
  }
  .ap-caret {
    font-size: 9px;
    opacity: 0.75;
    flex-shrink: 0;
  }

  .ap-popover {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    width: 340px;
    max-height: 440px;
    display: flex;
    flex-direction: column;
    background: var(--pg-solid, #ffffff);
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.18));
    border-radius: 10px;
    box-shadow: 0 12px 32px rgba(15, 23, 42, 0.2);
    z-index: 80;
    overflow: hidden;
  }

  .ap-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    border-bottom: 1px solid var(--pg-border, rgba(15, 23, 42, 0.1));
    font-size: 12px;
    color: var(--pg-text, #0f172a);
    background: var(--pg-panel, #f8fafc);
  }
  .ap-link-btn {
    border: none;
    background: transparent;
    color: #2563eb;
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    padding: 2px 4px;
  }

  .ap-empty {
    padding: 16px 12px;
    font-size: 11.5px;
    color: var(--pg-muted, #64748b);
    line-height: 1.5;
  }

  .ap-list {
    overflow-y: auto;
    max-height: 290px;
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .ap-item {
    padding: 7px 8px;
    border-radius: 7px;
    border: 1px solid transparent;
    cursor: pointer;
    transition: background 0.12s ease;
  }
  .ap-item:hover {
    background: var(--pg-hover, #f1f5f9);
  }
  .ap-item.current {
    background: rgba(37, 99, 235, 0.08);
    border-color: rgba(37, 99, 235, 0.35);
  }
  .ap-item.other-env {
    opacity: 0.72;
  }

  .ap-item-top {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--pg-text, #0f172a);
  }
  .ap-check {
    width: 12px;
    font-size: 11px;
    font-weight: 800;
    color: #2563eb;
    flex-shrink: 0;
  }
  .ap-label {
    font-weight: 600;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ap-rename-input {
    flex: 1;
    min-width: 0;
    font-size: 11.5px;
    padding: 1px 5px;
    border-radius: 4px;
    border: 1px solid #3b82f6;
    background: var(--pg-solid, #fff);
    color: var(--pg-text, #0f172a);
  }
  .ap-env-tag {
    font-size: 9.5px;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--pg-panel, #e2e8f0);
    color: var(--pg-text-soft, #475569);
    text-transform: uppercase;
    flex-shrink: 0;
  }
  .ap-exp {
    font-size: 10px;
    color: #16a34a;
    font-weight: 600;
    flex-shrink: 0;
  }
  .ap-exp.expired {
    color: #dc2626;
  }

  .ap-item-sub {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    margin-top: 3px;
    padding-left: 18px;
  }
  .ap-acct {
    font-size: 10.5px;
    color: var(--pg-muted, #64748b);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ap-actions {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex-shrink: 0;
  }
  .ap-icon-btn {
    border: none;
    background: transparent;
    color: var(--pg-muted, #64748b);
    font-size: 10.5px;
    padding: 1px 4px;
    border-radius: 4px;
    cursor: pointer;
  }
  .ap-icon-btn:hover {
    background: var(--pg-panel, #e2e8f0);
    color: var(--pg-text, #0f172a);
  }
  .ap-icon-btn.pinned {
    color: #d97706;
  }
  .ap-icon-btn.danger:hover {
    background: rgba(220, 38, 38, 0.14);
    color: #dc2626;
  }

  .ap-foot {
    border-top: 1px solid var(--pg-border, rgba(15, 23, 42, 0.1));
    padding: 6px 8px;
    background: var(--pg-panel, #f8fafc);
  }
  .ap-add-trigger {
    width: 100%;
    height: 28px;
    border: 1px dashed var(--pg-border, rgba(15, 23, 42, 0.25));
    border-radius: 6px;
    background: transparent;
    color: var(--pg-text-soft, #475569);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .ap-add-trigger:hover {
    border-color: #3b82f6;
    color: #2563eb;
  }
  .ap-add-form {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .ap-add-input {
    height: 28px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.2));
    background: var(--pg-solid, #fff);
    color: var(--pg-text, #0f172a);
    font-size: 11.5px;
  }
  .ap-add-input.mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }
  .ap-add-btns {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
  .ap-btn {
    height: 26px;
    padding: 0 10px;
    border-radius: 6px;
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    border: 1px solid transparent;
  }
  .ap-btn.ghost {
    background: transparent;
    color: var(--pg-muted, #64748b);
  }
  .ap-btn.primary {
    background: #2563eb;
    color: #fff;
  }
</style>
