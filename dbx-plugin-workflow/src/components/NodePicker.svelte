<script>
  import NodeIcon from "./NodeIcon.svelte";

  let {
    availableTools = [],
    pendingSource = null,
    onSelect,
    onClose,
  } = $props();

  let search = $state("");
  let activeCategoryId = $state(""); // "" = Layer 1, non-empty = Layer 2

  const categories = $derived.by(() => {
    // Group MCP tools by category
    const mcpGroups = {};
    for (const t of availableTools) {
      if (!mcpGroups[t.category]) mcpGroups[t.category] = [];
      mcpGroups[t.category].push({
        nodeType: "mcp_tool",
        toolObj: t,
        label: t.name.split("__").pop(),
        fullName: t.name,
        desc: t.description,
        access: t.access,
      });
    }

    return [
      {
        id: "ai",
        title: "AI",
        desc: "Build autonomous agents, summarize or analyze data",
        iconType: "agent_task",
        sections: [
          {
            title: "AI Nodes",
            items: [
              { nodeType: "agent_task", label: "AI Agent", desc: "由 AI 汇总、推理或生成后续参数" },
            ],
          },
        ],
      },
      {
        id: "mcp",
        title: "Action in an app (DBX MCP)",
        desc: "Run SQL queries, Firebase FCM, MIKO Notes, etc.",
        iconType: "http_request",
        sections: Object.entries(mcpGroups).map(([cat, items]) => ({
          title: cat,
          items,
        })),
      },
      {
        id: "transform",
        title: "Data transformation",
        desc: "Manipulate, filter or convert data (Code, Set)",
        iconType: "set",
        sections: [
          {
            title: "Popular",
            items: [
              { nodeType: "code", label: "Code", desc: "Run custom JavaScript or Python code" },
              { nodeType: "set", label: "Edit Fields (Set)", desc: "Modify, add, or remove item fields" },
            ],
          },
        ],
      },
      {
        id: "flow",
        title: "Flow",
        desc: "Branch, merge or pause the flow (If, Switch, Wait)",
        iconType: "if",
        sections: [
          {
            title: "Routing & Control",
            items: [
              { nodeType: "if", label: "If", desc: "Route items to true or false branch" },
              { nodeType: "switch", label: "Switch", desc: "Route items based on multiple cases" },
              { nodeType: "wait", label: "Wait", desc: "Pause execution for a specified duration" },
            ],
          },
        ],
      },
      {
        id: "core",
        title: "Core",
        desc: "Run code, make HTTP requests, etc.",
        iconType: "code",
        sections: [
          {
            title: "Core Utilities",
            items: [
              { nodeType: "http_request", label: "HTTP Request", desc: "Make REST API or Webhook requests" },
              { nodeType: "code", label: "Code", desc: "Run custom JavaScript or Python code" },
              { nodeType: "set", label: "Edit Fields (Set)", desc: "Map or transform variables" },
            ],
          },
        ],
      },
      {
        id: "human",
        title: "Human review",
        desc: "Request approval in chat before making tool calls",
        iconType: "human_confirm",
        sections: [
          {
            title: "Human in the loop",
            items: [
              { nodeType: "human_confirm", label: "Human Confirm", desc: "暂停并弹出选项卡让用户确认或取消" },
            ],
          },
        ],
      },
      {
        id: "trigger",
        title: "Add another trigger",
        desc: "Triggers start your workflow",
        iconType: "trigger",
        sections: [
          {
            title: "Triggers",
            items: [
              { nodeType: "trigger", label: "Manual Trigger", desc: "When clicking 'Execute workflow' or chat trigger" },
            ],
          },
        ],
      },
    ];
  });

  let activeCategory = $derived(
    categories.find((c) => c.id === activeCategoryId) || null,
  );

  // When searching, search across all items (or within activeCategory if inside Layer 2)
  let searchResults = $derived.by(() => {
    const kw = search.trim().toLowerCase();
    if (!kw) return [];
    const pool = activeCategory ? [activeCategory] : categories;
    const seen = new Set();
    const out = [];
    for (const cat of pool) {
      for (const sec of cat.sections) {
        for (const item of sec.items) {
          const uniq = item.fullName || `${item.nodeType}:${item.label}`;
          if (seen.has(uniq)) continue;
          if (
            item.label.toLowerCase().includes(kw) ||
            (item.fullName || "").toLowerCase().includes(kw) ||
            (item.desc || "").toLowerCase().includes(kw)
          ) {
            seen.add(uniq);
            out.push(item);
          }
        }
      }
    }
    return out;
  });

  function pickItem(item) {
    onSelect(item.nodeType, item.toolObj || null, item.label);
  }
</script>

<div class="picker">
  <!-- Header -->
  <div class="picker-head">
    {#if activeCategory}
      <div class="head-nav">
        <button class="back-btn" onclick={() => { activeCategoryId = ""; search = ""; }} title="返回上一层">
          ←
        </button>
        <NodeIcon nodeType={activeCategory.iconType} size={18} />
        <span class="picker-title">{activeCategory.title}</span>
      </div>
    {:else}
      <div>
        <div class="picker-title">What happens next?</div>
        {#if pendingSource}
          <div class="picker-sub">
            连接到 <code>{pendingSource.nodeLabel || pendingSource.nodeId}</code>
            {#if pendingSource.sourceHandle}
              · <code>{pendingSource.sourceHandle}</code>
            {/if}
          </div>
        {/if}
      </div>
    {/if}
    <button class="close-btn" onclick={onClose} title="关闭">×</button>
  </div>

  <!-- Search -->
  <div class="search-wrap">
    <span class="search-ico">⌕</span>
    <input
      class="picker-search"
      type="text"
      placeholder="Search nodes..."
      bind:value={search}
    />
  </div>

  <!-- Body -->
  <div class="picker-body">
    {#if search.trim()}
      {#if searchResults.length === 0}
        <div class="empty-msg">未找到匹配节点</div>
      {:else}
        <div class="sec-list">
          {#each searchResults as item}
            <button class="node-row" onclick={() => pickItem(item)}>
              <div class="row-icon">
                <NodeIcon nodeType={item.nodeType} tool={item.fullName || ""} size={20} />
              </div>
              <div class="row-info">
                <div class="row-title-line">
                  <span class="row-title">{item.fullName || item.label}</span>
                  {#if item.access}
                    <span class="access-pill" class:write={item.access !== "read"}>{item.access}</span>
                  {/if}
                </div>
                <div class="row-desc">{item.desc}</div>
              </div>
              <span class="arrow">→</span>
            </button>
          {/each}
        </div>
      {/if}
    {:else if activeCategory}
      <!-- Layer 2: Category Sections -->
      {#each activeCategory.sections as sec}
        <div class="sec-head">{sec.title}</div>
        <div class="sec-list">
          {#each sec.items as item}
            <button class="node-row" onclick={() => pickItem(item)}>
              <div class="row-icon">
                <NodeIcon nodeType={item.nodeType} tool={item.fullName || ""} size={20} />
              </div>
              <div class="row-info">
                <div class="row-title-line">
                  <span class="row-title">{item.fullName || item.label}</span>
                  {#if item.access}
                    <span class="access-pill" class:write={item.access !== "read"}>{item.access}</span>
                  {/if}
                </div>
                <div class="row-desc">{item.desc}</div>
              </div>
              <span class="arrow">→</span>
            </button>
          {/each}
        </div>
      {/each}
    {:else}
      <!-- Layer 1: Categories -->
      <div class="cat-list">
        {#each categories as cat}
          <button
            class="cat-row"
            class:sep-top={cat.id === "trigger"}
            onclick={() => (activeCategoryId = cat.id)}
          >
            <div class="cat-icon">
              <NodeIcon nodeType={cat.iconType} size={20} />
            </div>
            <div class="cat-info">
              <div class="cat-title">{cat.title}</div>
              <div class="cat-desc">{cat.desc}</div>
            </div>
            <span class="arrow">→</span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .picker-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-bottom: 10px;
  }
  .head-nav {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .back-btn {
    background: transparent;
    border: 1px solid var(--wf-border);
    color: var(--wf-text);
    border-radius: 6px;
    width: 26px;
    height: 26px;
    cursor: pointer;
    font-size: 14px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .back-btn:hover {
    background: var(--wf-active-tab);
  }
  .picker-title {
    font-size: 15px;
    font-weight: 700;
    color: var(--wf-text);
  }
  .picker-sub {
    font-size: 11px;
    color: var(--wf-muted);
    margin-top: 2px;
  }
  .close-btn {
    background: transparent;
    border: 1px solid var(--wf-border);
    color: var(--wf-muted);
    border-radius: 6px;
    width: 26px;
    height: 26px;
    cursor: pointer;
    font-size: 16px;
    line-height: 1;
    flex-shrink: 0;
  }
  .search-wrap {
    position: relative;
    margin-bottom: 10px;
  }
  .search-ico {
    position: absolute;
    left: 10px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--wf-muted);
    font-size: 14px;
    pointer-events: none;
  }
  .picker-search {
    width: 100%;
    box-sizing: border-box;
    background: var(--wf-card);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 8px;
    padding: 8px 10px 8px 30px;
    font-size: 12.5px;
    outline: none;
  }
  .picker-search:focus {
    border-color: #3b82f6;
  }
  .picker-body {
    flex: 1;
    overflow-y: auto;
    padding-right: 2px;
  }
  .cat-list,
  .sec-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .cat-row,
  .node-row {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    text-align: left;
    padding: 10px 10px;
    border-radius: 8px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--wf-text);
    cursor: pointer;
    transition: background 0.12s, border-color 0.12s;
  }
  .cat-row:hover,
  .node-row:hover {
    background: var(--wf-card);
    border-color: var(--wf-border);
  }
  .cat-row.sep-top {
    margin-top: 8px;
    padding-top: 14px;
    border-top: 1px solid var(--wf-border);
    border-radius: 0 0 8px 8px;
  }
  .cat-icon,
  .row-icon {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .cat-info,
  .row-info {
    flex: 1;
    min-width: 0;
  }
  .cat-title,
  .row-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--wf-text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row-title-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .cat-desc,
  .row-desc {
    font-size: 11.5px;
    color: var(--wf-muted);
    margin-top: 2px;
    line-height: 1.35;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .arrow {
    color: var(--wf-muted);
    font-size: 14px;
    flex-shrink: 0;
    opacity: 0.7;
  }
  .sec-head {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--wf-muted);
    padding: 10px 8px 4px;
  }
  .access-pill {
    font-size: 10px;
    padding: 1px 5px;
    border-radius: 4px;
    background: rgba(16, 185, 129, 0.16);
    color: #10b981;
    flex-shrink: 0;
  }
  .access-pill.write {
    background: rgba(245, 158, 11, 0.16);
    color: #d97706;
  }
  .empty-msg {
    padding: 24px;
    text-align: center;
    color: var(--wf-muted);
    font-size: 12px;
  }
</style>
