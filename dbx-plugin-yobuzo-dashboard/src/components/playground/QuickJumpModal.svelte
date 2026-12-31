<script>
  import { tick } from "svelte";

  let {
    open = false,
    store,
    onSelectRoute,
    onClose,
  } = $props();

  let query = $state("");
  let activeIdx = $state(0);
  let inputEl = $state(null);

  $effect(() => {
    if (open) {
      query = "";
      activeIdx = 0;
      tick().then(() => inputEl?.focus());
    }
  });

  const recentSet = $derived(new Set(store.recentRoutes.map((r) => r.id)));

  const results = $derived.by(() => {
    const routes = store.routes || [];
    const tokens = query
      .trim()
      .toLowerCase()
      .split(/\s+/)
      .filter(Boolean);

    const scored = [];
    for (const r of routes) {
      const tags = (store.routeTags[r.id] || []).join(" ");
      const hay = `${r.method || ""} ${r.path || ""} ${r.summary || ""} ${r.operationId || ""} ${tags}`.toLowerCase();
      if (tokens.length > 0 && !tokens.every((tk) => hay.includes(tk))) continue;

      let score = 0;
      const isFav = store.isFavorite(r.id);
      const isRec = recentSet.has(r.id);
      if (isFav) score += 200;
      if (isRec) score += 100;
      if (tokens.length > 0) {
        const pathLow = String(r.path || "").toLowerCase();
        if (tokens.every((tk) => pathLow.includes(tk))) score += 50;
      }
      scored.push({ route: r, score, isFav, isRec, tags: store.routeTags[r.id] || [] });
    }

    scored.sort((a, b) => b.score - a.score);
    return scored.slice(0, 40);
  });

  $effect(() => {
    if (activeIdx >= results.length) activeIdx = Math.max(0, results.length - 1);
  });

  function pick(route) {
    if (!route) return;
    onSelectRoute?.(route);
    onClose?.();
  }

  function handleKeydown(e) {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose?.();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      if (results.length > 0) activeIdx = (activeIdx + 1) % results.length;
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (results.length > 0) activeIdx = (activeIdx - 1 + results.length) % results.length;
    } else if (e.key === "Enter") {
      e.preventDefault();
      pick(results[activeIdx]?.route);
    }
  }
</script>

{#if open}
  <div class="qj-backdrop" role="presentation" onclick={onClose}>
    <div
      class="qj-card"
      role="dialog"
      aria-modal="true"
      aria-label="快速跳转 API"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={handleKeydown}
    >
      <div class="qj-input-row">
        <svg class="qj-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="11" cy="11" r="7" />
          <path d="M21 21l-4.35-4.35" />
        </svg>
        <input
          bind:this={inputEl}
          class="qj-input"
          bind:value={query}
          placeholder="输入路径关键词、方法、#标签或摘要（支持空格多词过滤）..."
        />
        <span class="qj-kbd">ESC</span>
      </div>

      <div class="qj-list">
        {#if results.length === 0}
          <div class="qj-empty">没有匹配的 API</div>
        {:else}
          {#each results as item, i (item.route.id)}
            <button
              type="button"
              class="qj-item"
              class:active={i === activeIdx}
              onmouseenter={() => (activeIdx = i)}
              onclick={() => pick(item.route)}
            >
              <span class="qj-method {String(item.route.method || 'GET').toLowerCase()}">{item.route.method}</span>
              <div class="qj-main">
                <div class="qj-path">
                  <span>{item.route.path}</span>
                  {#each item.tags as tg}
                    <span class="qj-tag">#{tg}</span>
                  {/each}
                </div>
                {#if item.route.summary || item.route.operationId}
                  <div class="qj-sub">{item.route.summary || item.route.operationId}</div>
                {/if}
              </div>
              <div class="qj-badges">
                {#if item.isFav}<span class="qj-badge fav">★ 收藏</span>{/if}
                {#if item.isRec}<span class="qj-badge rec">最近</span>{/if}
              </div>
            </button>
          {/each}
        {/if}
      </div>

      <div class="qj-foot">
        <span>↑↓ 选择</span>
        <span>Enter 跳转</span>
        <span>共 {results.length} 条匹配</span>
      </div>
    </div>
  </div>
{/if}

<style>
  .qj-backdrop {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: rgba(15, 23, 42, 0.45);
    backdrop-filter: blur(2px);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 10vh;
  }

  .qj-card {
    width: min(680px, 94vw);
    max-height: 70vh;
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    border: 1px solid var(--pg-border, #cbd5e1);
    border-radius: 12px;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.35);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .qj-input-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--pg-border, #e2e8f0);
  }

  .qj-ico {
    width: 17px;
    height: 17px;
    opacity: 0.55;
    flex-shrink: 0;
  }

  .qj-input {
    flex: 1;
    border: none;
    background: transparent;
    color: inherit;
    font-size: 13.5px;
    outline: none;
  }

  .qj-kbd {
    font-size: 10px;
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid var(--pg-border, #cbd5e1);
    color: var(--pg-muted, #64748b);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .qj-list {
    flex: 1;
    overflow-y: auto;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .qj-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    border: none;
    background: transparent;
    color: inherit;
    padding: 8px 10px;
    border-radius: 8px;
    cursor: pointer;
    text-align: left;
  }

  .qj-item.active {
    background: rgba(37, 99, 235, 0.12);
  }

  .qj-method {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 10.5px;
    font-weight: 700;
    min-width: 48px;
    text-align: center;
    padding: 2px 6px;
    border-radius: 5px;
    background: rgba(59, 130, 246, 0.14);
    color: #3b82f6;
    flex-shrink: 0;
  }

  .qj-method.get {
    background: rgba(16, 185, 129, 0.14);
    color: #10b981;
  }

  .qj-method.post {
    background: rgba(59, 130, 246, 0.14);
    color: #3b82f6;
  }

  .qj-method.put {
    background: rgba(245, 158, 11, 0.14);
    color: #d97706;
  }

  .qj-method.delete {
    background: rgba(239, 68, 68, 0.14);
    color: #ef4444;
  }

  .qj-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .qj-path {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 12px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qj-tag {
    font-size: 10px;
    padding: 0 5px;
    border-radius: 4px;
    background: rgba(59, 130, 246, 0.12);
    color: #3b82f6;
    font-family: inherit;
  }

  .qj-sub {
    font-size: 11px;
    color: var(--pg-muted, #64748b);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qj-badges {
    display: flex;
    gap: 4px;
    flex-shrink: 0;
  }

  .qj-badge {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: 999px;
    font-weight: 600;
  }

  .qj-badge.fav {
    background: rgba(245, 158, 11, 0.16);
    color: #d97706;
  }

  .qj-badge.rec {
    background: rgba(59, 130, 246, 0.14);
    color: #3b82f6;
  }

  .qj-empty {
    padding: 28px;
    text-align: center;
    color: var(--pg-muted, #64748b);
    font-size: 12.5px;
  }

  .qj-foot {
    display: flex;
    gap: 14px;
    padding: 7px 14px;
    border-top: 1px solid var(--pg-border, #e2e8f0);
    font-size: 11px;
    color: var(--pg-muted, #64748b);
  }

  .qj-foot span:last-child {
    margin-left: auto;
  }
</style>
