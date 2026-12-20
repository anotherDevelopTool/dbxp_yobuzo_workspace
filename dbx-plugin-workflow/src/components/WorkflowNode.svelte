<script>
  import { Handle, Position } from "@xyflow/svelte";
  import NodeIcon from "./NodeIcon.svelte";

  let { id, data, selected = false } = $props();

  let menuOpen = $state(false);

  const statusMeta = {
    pending: { label: "待执行", color: "#94a3b8", ring: "rgba(148,163,184,0.22)" },
    running: { label: "执行中", color: "#3b82f6", ring: "rgba(59,130,246,0.35)" },
    waiting_confirm: { label: "待确认", color: "#f59e0b", ring: "rgba(245,158,11,0.4)" },
    success: { label: "成功", color: "#10b981", ring: "rgba(16,185,129,0.3)" },
    failed: { label: "失败", color: "#ef4444", ring: "rgba(239,68,68,0.35)" },
    skipped: { label: "已跳过", color: "#9ca3af", ring: "rgba(156,163,175,0.2)" },
    cancelled: { label: "已取消", color: "#f97316", ring: "rgba(249,115,22,0.3)" },
  };

  let nodeType = $derived(data?.nodeType || "mcp_tool");
  let isTrigger = $derived(nodeType === "trigger");
  let isDisabled = $derived(Boolean(data?.disabled));
  let st = $derived(statusMeta[data?.runStatus || ""] || null);
  let editable = $derived(Boolean(data?.editable));
  let connectedHandles = $derived(Array.isArray(data?.connectedHandles) ? data.connectedHandles : []);
  let notePreview = $derived(
    data?.settings?.displayNoteInFlow && data?.settings?.notes
      ? String(data.settings.notes).trim()
      : "",
  );

  let typeBadge = $derived.by(() => {
    switch (nodeType) {
      case "trigger":
        return "Trigger";
      case "if":
      case "condition":
        return "If";
      case "switch":
        return "Switch";
      case "human_confirm":
        return "Human Confirm";
      case "wait":
        return "Wait";
      case "code":
        return "Code";
      case "set":
        return "Edit Fields";
      case "http_request":
        return "HTTP Request";
      case "agent_task":
        return "AI Agent";
      default:
        return data?.tool ? data.tool.split("__").pop() : "MCP";
    }
  });

  let branches = $derived.by(() => {
    if (nodeType === "if" || nodeType === "condition") {
      return ["true", "false"];
    }
    if (nodeType === "switch") {
      const cases = Array.isArray(data?.config?.cases) && data.config.cases.length > 0
        ? data.config.cases
        : ["case 1", "case 2"];
      return [...cases, "fallback"];
    }
    if (nodeType === "human_confirm") {
      return Array.isArray(data?.config?.options) && data.config.options.length > 0
        ? data.config.options
        : ["确认", "取消"];
    }
    return null;
  });

  function branchTopPercent(idx, total) {
    if (total <= 1) return 50;
    const start = 24;
    const end = 76;
    return start + ((end - start) * idx) / (total - 1);
  }

  function runAction(fn) {
    menuOpen = false;
    fn?.(id);
  }
</script>

<svelte:window onclick={() => (menuOpen = false)} />

<div
  class="n8n-wrap"
  class:selected
  class:disabled={isDisabled}
  ondblclick={() => {
    if (editable) data?.onOpenDetail?.(id);
  }}
  role="group"
>
  {#if editable}
    <div class="hover-bar nodrag nopan">
      <button
        type="button"
        class="hbar-btn"
        title="打开详细画面"
        onclick={(e) => {
          e.stopPropagation();
          data?.onOpenDetail?.(id);
        }}
      >
        ▶
      </button>
      <button
        type="button"
        class="hbar-btn"
        title={isDisabled ? "启用节点" : "禁用节点"}
        onclick={(e) => {
          e.stopPropagation();
          data?.onToggleDisable?.(id);
        }}
      >
        ⏻
      </button>
      <button
        type="button"
        class="hbar-btn danger"
        title="删除节点"
        onclick={(e) => {
          e.stopPropagation();
          data?.onDeleteNode?.(id);
        }}
      >
        🗑
      </button>
      <button
        type="button"
        class="hbar-btn"
        title="更多操作"
        onclick={(e) => {
          e.stopPropagation();
          menuOpen = !menuOpen;
        }}
      >
        ···
      </button>
    </div>

    {#if menuOpen}
      <div
        class="ctx-menu nodrag nopan"
        onclick={(e) => e.stopPropagation()}
        role="menu"
      >
        <button type="button" class="ctx-item" onclick={() => runAction(data?.onOpenDetail)}>
          <span>Open...</span><kbd>Enter</kbd>
        </button>
        <button type="button" class="ctx-item" onclick={() => runAction(data?.onInspectNode)}>
          <span>Rename / Quick Edit</span><kbd>Space</kbd>
        </button>
        <button type="button" class="ctx-item" onclick={() => runAction(data?.onToggleDisable)}>
          <span>{isDisabled ? "Activate" : "Deactivate"}</span><kbd>D</kbd>
        </button>
        <button type="button" class="ctx-item" onclick={() => runAction(data?.onDuplicateNode)}>
          <span>Duplicate</span><kbd>Ctrl D</kbd>
        </button>
        <div class="ctx-sep"></div>
        <button type="button" class="ctx-item" onclick={() => { menuOpen = false; data?.onTidyLayout?.(); }}>
          <span>Tidy up workflow</span>
        </button>
        <div class="ctx-sep"></div>
        <button type="button" class="ctx-item danger" onclick={() => runAction(data?.onDeleteNode)}>
          <span>Delete</span><kbd>Del</kbd>
        </button>
      </div>
    {/if}
  {/if}

  <div class="tile-row">
    {#if isTrigger}
      <span class="trigger-bolt" title="Trigger">⚡</span>
    {:else}
      <Handle type="target" position={Position.Left} class="n8n-handle" />
    {/if}

    <div
      class="n8n-tile"
      class:trigger={isTrigger}
      style:--status-color={st ? st.color : "transparent"}
      style:--status-ring={st ? st.ring : "transparent"}
    >
      <NodeIcon {nodeType} tool={data?.tool || ""} size={32} />

      {#if st}
        <span
          class="status-chip"
          class:pulse={data?.runStatus === "running" || data?.runStatus === "waiting_confirm"}
          style:background={st.color}
          title={st.label}
        >
          {#if data?.runStatus === "success"}✓{:else if data?.runStatus === "failed"}!{:else}•{/if}
        </span>
      {/if}

      {#if branches}
        {#each branches as opt, i}
          {@const topPct = branchTopPercent(i, branches.length)}
          <Handle
            type="source"
            position={Position.Right}
            id={opt}
            style="top: {topPct}%;"
          />
          <div class="branch-anchor nodrag nopan" style="top: {topPct}%;">
            <span class="branch-lbl">{opt}</span>
            {#if editable && !connectedHandles.includes(opt)}
              <span class="stub-line"></span>
              <button
                type="button"
                class="plus-btn"
                title="添加下一步节点 ({opt})"
                onclick={(e) => {
                  e.stopPropagation();
                  data?.onAddFromPort?.(id, opt);
                }}
              >
                +
              </button>
            {/if}
          </div>
        {/each}
      {:else}
        <Handle type="source" position={Position.Right} />
        {#if editable && !connectedHandles.includes("default")}
          <div class="branch-anchor nodrag nopan" style="top: 50%;">
            <span class="stub-line"></span>
            <button
              type="button"
              class="plus-btn"
              title="添加下一步节点"
              onclick={(e) => {
                e.stopPropagation();
                data?.onAddFromPort?.(id, null);
              }}
            >
              +
            </button>
          </div>
        {/if}
      {/if}
    </div>
  </div>

  <div class="n8n-caption">
    <div class="n8n-label">{data?.label || typeBadge}</div>
    <div class="n8n-type">
      {typeBadge}
      {#if data?.durationMs != null}
        · {data.durationMs}ms
      {/if}
    </div>
    {#if notePreview}
      <div class="n8n-note">{notePreview}</div>
    {/if}
  </div>
</div>

<style>
  .n8n-wrap {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 124px;
    user-select: none;
  }
  .n8n-wrap.disabled {
    opacity: 0.45;
  }
  .hover-bar {
    position: absolute;
    top: -30px;
    display: flex;
    align-items: center;
    gap: 4px;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.15s;
    background: var(--wf-glass-modal, rgba(24, 29, 41, 0.72));
    backdrop-filter: var(--wf-glass-blur-sm, blur(14px) saturate(165%));
    -webkit-backdrop-filter: var(--wf-glass-blur-sm, blur(14px) saturate(165%));
    border: 1px solid var(--wf-glass-border, rgba(255, 255, 255, 0.16));
    border-radius: 999px;
    padding: 3px 7px;
    box-shadow: var(--wf-glass-shadow-sm, 0 6px 20px rgba(0, 0, 0, 0.28)), var(--wf-glass-specular, inset 0 1px 0 rgba(255, 255, 255, 0.2));
  }
  .n8n-wrap:hover .hover-bar,
  .n8n-wrap.selected .hover-bar {
    opacity: 1;
    pointer-events: auto;
  }
  .hbar-btn {
    background: transparent;
    border: none;
    color: var(--wf-muted, #9ca3af);
    cursor: pointer;
    font-size: 11px;
    padding: 2px 4px;
    border-radius: 4px;
    line-height: 1;
  }
  .hbar-btn:hover {
    color: var(--wf-text, #e5e7eb);
    background: rgba(148, 163, 184, 0.15);
  }
  .hbar-btn.danger:hover {
    color: #ef4444;
  }
  .ctx-menu {
    position: absolute;
    top: -4px;
    left: 102px;
    z-index: 100;
    min-width: 196px;
    background: var(--wf-glass-modal, rgba(22, 27, 38, 0.76));
    backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    -webkit-backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    border: 1px solid var(--wf-glass-border, rgba(255, 255, 255, 0.18));
    border-radius: var(--wf-radius-panel, 16px);
    padding: 6px;
    box-shadow: var(--wf-glass-shadow, 0 16px 40px rgba(0, 0, 0, 0.42)), var(--wf-glass-specular, inset 0 1px 0 rgba(255, 255, 255, 0.24));
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .ctx-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    text-align: left;
    background: transparent;
    border: none;
    color: var(--wf-text, #e5e7eb);
    padding: 7px 10px;
    border-radius: 10px;
    font-size: 12px;
    cursor: pointer;
    transition: background 0.12s ease;
  }
  .ctx-item:hover {
    background: rgba(59, 130, 246, 0.14);
  }
  .ctx-item.danger:hover {
    background: rgba(239, 68, 68, 0.14);
    color: #ef4444;
  }
  .ctx-item kbd {
    font-family: inherit;
    font-size: 10px;
    color: var(--wf-muted, #9ca3af);
    border: 1px solid var(--wf-border, #374151);
    border-radius: 4px;
    padding: 1px 5px;
  }
  .ctx-sep {
    height: 1px;
    background: var(--wf-border, #374151);
    margin: 3px 4px;
  }
  .tile-row {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .trigger-bolt {
    position: absolute;
    left: -18px;
    font-size: 12px;
    color: var(--wf-muted, #9ca3af);
  }
  .n8n-tile {
    position: relative;
    width: 78px;
    height: 78px;
    border-radius: var(--wf-radius-panel, 20px);
    background: var(--wf-glass-bg, rgba(255, 255, 255, 0.08));
    backdrop-filter: var(--wf-glass-blur-sm, blur(14px) saturate(165%));
    -webkit-backdrop-filter: var(--wf-glass-blur-sm, blur(14px) saturate(165%));
    border: 1.5px solid var(--wf-glass-border-strong, rgba(255, 255, 255, 0.24));
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: var(--wf-glass-shadow-sm, 0 8px 22px rgba(0, 0, 0, 0.24)), var(--wf-glass-specular, inset 0 1px 0 rgba(255, 255, 255, 0.25));
    transition: border-color 0.16s ease, box-shadow 0.16s ease, transform 0.16s ease;
  }
  .n8n-wrap:hover .n8n-tile {
    transform: translateY(-1px);
  }
  .n8n-tile.trigger {
    border-radius: 36px 20px 20px 36px;
  }
  .n8n-wrap.selected .n8n-tile {
    border-color: #3b82f6;
    box-shadow: 0 0 0 4px rgba(59, 130, 246, 0.22);
  }
  .n8n-tile[style*="--status-color: #"] {
    border-color: var(--status-color);
    box-shadow: 0 0 0 4px var(--status-ring);
  }
  .status-chip {
    position: absolute;
    right: -6px;
    bottom: -6px;
    width: 18px;
    height: 18px;
    border-radius: 999px;
    color: #fff;
    font-size: 10px;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 2px solid var(--wf-canvas, #11141a);
  }
  .status-chip.pulse {
    animation: wfPulse 1.2s ease-in-out infinite;
  }
  @keyframes wfPulse {
    0%, 100% { transform: scale(1); opacity: 1; }
    50% { transform: scale(1.18); opacity: 0.7; }
  }
  .branch-anchor {
    position: absolute;
    left: calc(100% + 6px);
    transform: translateY(-50%);
    display: flex;
    align-items: center;
    gap: 4px;
    white-space: nowrap;
    pointer-events: none;
  }
  .branch-lbl {
    font-size: 10.5px;
    color: var(--wf-muted, #9ca3af);
    background: var(--wf-canvas, transparent);
    padding: 0 2px;
  }
  .stub-line {
    width: 18px;
    height: 1.5px;
    background: var(--wf-border-strong, #64748b);
  }
  .plus-btn {
    pointer-events: auto;
    width: 20px;
    height: 20px;
    border-radius: 5px;
    border: 1px solid var(--wf-border-strong, #64748b);
    background: var(--wf-card, #1e222a);
    color: var(--wf-text, #e5e7eb);
    font-size: 14px;
    line-height: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
  }
  .plus-btn:hover {
    border-color: #3b82f6;
    color: #3b82f6;
  }
  .n8n-caption {
    margin-top: 7px;
    text-align: center;
    max-width: 142px;
  }
  .n8n-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--wf-text, #e5e7eb);
    line-height: 1.25;
    word-break: break-word;
  }
  .n8n-type {
    margin-top: 2px;
    font-size: 10.5px;
    color: var(--wf-muted, #9ca3af);
  }
  .n8n-note {
    margin-top: 3px;
    font-size: 10px;
    color: var(--wf-muted, #9ca3af);
    font-style: italic;
    max-width: 140px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
