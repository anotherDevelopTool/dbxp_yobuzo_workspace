<script>
  import { Handle, Position } from "@xyflow/svelte";

  let { data, selected = false } = $props();

  const statusMeta = {
    pending: { label: "待执行", color: "#6b7280", ring: "rgba(107,114,128,0.25)" },
    running: { label: "执行中", color: "#3b82f6", ring: "rgba(59,130,246,0.35)" },
    waiting_confirm: { label: "待人工确认", color: "#f59e0b", ring: "rgba(245,158,11,0.4)" },
    success: { label: "成功", color: "#10b981", ring: "rgba(16,185,129,0.3)" },
    failed: { label: "失败", color: "#ef4444", ring: "rgba(239,68,68,0.35)" },
    skipped: { label: "已跳过", color: "#9ca3af", ring: "rgba(156,163,175,0.2)" },
    cancelled: { label: "已取消", color: "#f97316", ring: "rgba(249,115,22,0.3)" },
  };

  let st = $derived(statusMeta[data?.runStatus || ""] || null);
  let nodeType = $derived(data?.nodeType || "mcp_tool");
  let options = $derived(
    nodeType === "human_confirm" && Array.isArray(data?.config?.options) && data.config.options.length > 0
      ? data.config.options
      : nodeType === "condition"
        ? ["true", "false"]
        : null,
  );
</script>

<div
  class="wf-node"
  class:selected
  style:--status-color={st ? st.color : "transparent"}
  style:--status-ring={st ? st.ring : "transparent"}
>
  <Handle type="target" position={Position.Left} />

  <div class="wf-node-head">
    <span class="wf-badge" class:confirm={nodeType === "human_confirm"} class:cond={nodeType === "condition"}>
      {nodeType === "human_confirm" ? "人工确认" : nodeType === "condition" ? "条件" : nodeType === "agent_task" ? "AI" : "MCP"}
    </span>
    <span class="wf-title">{data?.label || "未命名节点"}</span>
    {#if st}
      <span class="wf-dot" class:pulse={data?.runStatus === "running" || data?.runStatus === "waiting_confirm"} title={st.label}></span>
    {/if}
  </div>

  <div class="wf-sub">
    {#if data?.tool}
      <code>{data.tool}</code>
    {:else if nodeType === "human_confirm"}
      <span>{data?.config?.prompt ? String(data.config.prompt).slice(0, 36) : "等待用户确认"}</span>
    {:else}
      <span>{data?.config?.instruction ? String(data.config.instruction).slice(0, 36) : "AI 处理节点"}</span>
    {/if}
  </div>

  {#if st}
    <div class="wf-status-row">
      <span class="wf-status-pill">{st.label}</span>
      {#if data?.durationMs != null}
        <span class="wf-dur">{data.durationMs}ms</span>
      {/if}
    </div>
  {/if}

  {#if options}
    <div class="wf-branches">
      {#each options as opt, i}
        <div class="wf-branch-row">
          <span>{opt}</span>
          <Handle
            type="source"
            position={Position.Right}
            id={opt}
            style="top: {56 + i * 22}px;"
          />
        </div>
      {/each}
    </div>
  {:else}
    <Handle type="source" position={Position.Right} />
  {/if}
</div>

<style>
  .wf-node {
    min-width: 200px;
    max-width: 240px;
    background: var(--wf-card, #1e222a);
    color: var(--wf-text, #e5e7eb);
    border: 1.5px solid var(--wf-border, #374151);
    border-radius: 10px;
    padding: 9px 11px;
    font-size: 12px;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.14);
    transition: border-color 0.15s, box-shadow 0.15s;
  }
  .wf-node.selected {
    border-color: #60a5fa;
    box-shadow: 0 0 0 3px rgba(96, 165, 250, 0.25);
  }
  .wf-node[style*="--status-color: #"] {
    border-color: var(--status-color);
    box-shadow: 0 0 0 3px var(--status-ring);
  }
  .wf-node-head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .wf-badge {
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 4px;
    background: rgba(59, 130, 246, 0.18);
    color: #93c5fd;
    flex-shrink: 0;
  }
  .wf-badge.confirm {
    background: rgba(245, 158, 11, 0.2);
    color: #fcd34d;
  }
  .wf-badge.cond {
    background: rgba(168, 85, 247, 0.2);
    color: #d8b4fe;
  }
  .wf-title {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
  }
  .wf-dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: var(--status-color);
    flex-shrink: 0;
  }
  .wf-dot.pulse {
    animation: wfPulse 1.2s ease-in-out infinite;
  }
  @keyframes wfPulse {
    0%, 100% { opacity: 1; transform: scale(1); }
    50% { opacity: 0.45; transform: scale(1.25); }
  }
  .wf-sub {
    margin-top: 5px;
    color: var(--wf-muted, #9ca3af);
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wf-sub code {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 10.5px;
  }
  .wf-status-row {
    margin-top: 6px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 10.5px;
  }
  .wf-status-pill {
    color: var(--status-color);
    font-weight: 600;
  }
  .wf-dur {
    color: var(--wf-muted, #9ca3af);
    font-variant-numeric: tabular-nums;
  }
  .wf-branches {
    margin-top: 6px;
    border-top: 1px dashed rgba(156, 163, 175, 0.25);
    padding-top: 4px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .wf-branch-row {
    display: flex;
    justify-content: flex-end;
    font-size: 10.5px;
    color: var(--wf-muted, #9ca3af);
    padding-right: 6px;
  }
</style>
