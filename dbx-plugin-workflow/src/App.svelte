<script>
  import { onDestroy, onMount } from "svelte";
  import {
    SvelteFlow,
    Background,
    Controls,
    MiniMap,
  } from "@xyflow/svelte";
  import "@xyflow/svelte/dist/style.css";
  import WorkflowNode from "./components/WorkflowNode.svelte";

  const nodeTypes = { workflow: WorkflowNode };

  let mode = $state("editor"); // "editor" | "runs"
  let workflows = $state([]);
  let activeWorkflowId = $state("");
  let wfName = $state("");
  let wfDesc = $state("");
  let wfPublished = $state(true);
  let wfInputSchemaText = $state("{}");

  let availableTools = $state([]);
  let toolSearch = $state("");

  let nodes = $state([]);
  let edges = $state([]);
  let selectedNodeId = $state("");

  let runs = $state([]);
  let activeRunId = $state("");
  let activeRunDetail = $state(null);
  let runNodes = $state([]);
  let runEdges = $state([]);
  let selectedRunNodeId = $state("");

  let toast = $state(null);
  let pollTimer = 0;

  async function invoke(method, params = {}) {
    const plain = JSON.parse(JSON.stringify(params ?? {}));
    return window.dbxPlugin.invoke(method, plain);
  }

  function showToast(msg, kind = "info") {
    toast = { msg, kind };
    setTimeout(() => {
      if (toast?.msg === msg) toast = null;
    }, 3200);
  }

  function toFlowNodes(rawNodes = [], stepMap = {}) {
    return rawNodes.map((n) => {
      const step = stepMap[n.id];
      return {
        id: n.id,
        type: "workflow",
        position: n.position || { x: 80, y: 100 },
        data: {
          label: n.label || n.id,
          nodeType: n.type || "mcp_tool",
          tool: n.tool || "",
          config: n.config || {},
          runStatus: step?.status || null,
          durationMs: step?.durationMs ?? null,
        },
      };
    });
  }

  function toFlowEdges(rawEdges = [], stepMap = {}) {
    return rawEdges.map((e, i) => {
      const srcStatus = stepMap[e.source]?.status;
      const animated = srcStatus === "running" || srcStatus === "waiting_confirm";
      const stroke =
        srcStatus === "success"
          ? "#10b981"
          : srcStatus === "failed"
            ? "#ef4444"
            : animated
              ? "#3b82f6"
              : "#6b7280";
      return {
        id: e.id || `e-${e.source}-${e.target}-${i}`,
        source: e.source,
        target: e.target,
        sourceHandle: e.sourceHandle || undefined,
        label: e.label || e.sourceHandle || undefined,
        animated,
        style: `stroke: ${stroke}; stroke-width: 2;`,
      };
    });
  }

  function loadWorkflowIntoEditor(wf) {
    if (!wf) return;
    activeWorkflowId = wf.id;
    wfName = wf.name || "";
    wfDesc = wf.description || "";
    wfPublished = wf.published ?? true;
    const def = wf.definition || {};
    wfInputSchemaText = JSON.stringify(def.inputSchema || {}, null, 2);
    nodes = toFlowNodes(def.nodes || []);
    edges = toFlowEdges(def.edges || []);
    selectedNodeId = "";
  }

  async function refreshAll() {
    try {
      const [wfRes, toolRes, runRes] = await Promise.all([
        invoke("workflow/list"),
        invoke("workflow/tools/available"),
        invoke("workflow/runs/list", { limit: 50 }),
      ]);
      workflows = wfRes.workflows || [];
      availableTools = toolRes.tools || [];
      runs = runRes.runs || [];

      if (!activeWorkflowId && workflows.length > 0) {
        loadWorkflowIntoEditor(workflows[0]);
      }
      if (!activeRunId && runs.length > 0) {
        await selectRun(runs[0].runId);
      }
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  async function selectRun(runId) {
    activeRunId = runId;
    try {
      const res = await invoke("workflow/runs/get", { runId });
      activeRunDetail = res.detail || null;
      if (activeRunDetail) {
        const stepMap = {};
        for (const s of activeRunDetail.steps || []) {
          stepMap[s.nodeId] = s;
        }
        const snap = activeRunDetail.definitionSnapshot || {};
        runNodes = toFlowNodes(snap.nodes || [], stepMap);
        runEdges = toFlowEdges(snap.edges || [], stepMap);
      }
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  async function pollActiveRuns() {
    try {
      const runRes = await invoke("workflow/runs/list", { limit: 50 });
      runs = runRes.runs || [];
      if (mode === "runs" && activeRunId) {
        await selectRun(activeRunId);
      }
    } catch {
      // ignore background poll errors
    }
  }

  function createNewWorkflow() {
    activeWorkflowId = "";
    wfName = "新建工作流";
    wfDesc = "";
    wfPublished = true;
    wfInputSchemaText = "{}";
    nodes = [];
    edges = [];
    selectedNodeId = "";
    mode = "editor";
  }

  function addNode(nodeType, toolObj = null, pos = null) {
    const id = `n${Date.now().toString(36).slice(-4)}`;
    const position = pos || {
      x: 120 + (nodes.length % 4) * 220,
      y: 80 + Math.floor(nodes.length / 4) * 130,
    };
    const config =
      nodeType === "human_confirm"
        ? { prompt: "请确认是否继续执行下一步操作？", options: ["确认继续", "取消"] }
        : nodeType === "condition"
          ? { expression: "" }
          : nodeType === "agent_task"
            ? { instruction: "" }
            : {};

    const newNode = {
      id,
      type: "workflow",
      position,
      data: {
        label: toolObj ? toolObj.name.split("__").pop() : nodeType === "human_confirm" ? "人工确认" : nodeType === "condition" ? "条件分支" : "AI 节点",
        nodeType,
        tool: toolObj?.name || "",
        config,
        runStatus: null,
        durationMs: null,
      },
    };
    nodes = [...nodes, newNode];
    selectedNodeId = id;
  }

  function onDragStartTool(e, nodeType, toolObj = null) {
    e.dataTransfer?.setData("application/dbx-node", JSON.stringify({ nodeType, toolObj }));
  }

  function onDropCanvas(e) {
    e.preventDefault();
    const raw = e.dataTransfer?.getData("application/dbx-node");
    if (!raw) return;
    try {
      const { nodeType, toolObj } = JSON.parse(raw);
      const rect = e.currentTarget.getBoundingClientRect();
      addNode(nodeType, toolObj, {
        x: Math.max(20, e.clientX - rect.left - 90),
        y: Math.max(20, e.clientY - rect.top - 30),
      });
    } catch {
      // ignore invalid drop
    }
  }

  function handleConnect(connection) {
    const id = `e-${connection.source}-${connection.target}-${Date.now().toString(36).slice(-3)}`;
    edges = [
      ...edges,
      {
        id,
        source: connection.source,
        target: connection.target,
        sourceHandle: connection.sourceHandle || undefined,
        label: connection.sourceHandle || undefined,
        style: "stroke: #6b7280; stroke-width: 2;",
      },
    ];
  }

  function deleteSelectedNode() {
    if (!selectedNodeId) return;
    nodes = nodes.filter((n) => n.id !== selectedNodeId);
    edges = edges.filter((e) => e.source !== selectedNodeId && e.target !== selectedNodeId);
    selectedNodeId = "";
  }

  async function saveCurrentWorkflow() {
    if (!wfName.trim()) {
      showToast("请填写工作流名称", "error");
      return;
    }
    let inputSchema = {};
    try {
      inputSchema = JSON.parse(wfInputSchemaText || "{}");
    } catch {
      showToast("入参 Schema 不是合法 JSON", "error");
      return;
    }

    const def = {
      inputSchema,
      nodes: nodes.map((n) => ({
        id: n.id,
        type: n.data.nodeType,
        label: n.data.label,
        tool: n.data.tool || undefined,
        position: n.position,
        config: n.data.config || {},
      })),
      edges: edges.map((e) => ({
        id: e.id,
        source: e.source,
        target: e.target,
        sourceHandle: e.sourceHandle || undefined,
        label: e.label || undefined,
      })),
    };

    try {
      const res = await invoke("workflow/save", {
        id: activeWorkflowId || undefined,
        name: wfName.trim(),
        description: wfDesc.trim(),
        published: wfPublished,
        definition: def,
      });
      const saved = res.workflow;
      activeWorkflowId = saved.id;
      showToast(`已保存「${saved.name}」(v${saved.version})`, "ok");
      await refreshAll();
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  async function terminateActiveRun() {
    if (!activeRunId) return;
    try {
      await invoke("workflow/runs/terminate", { runId: activeRunId });
      showToast("已终止运行实例", "ok");
      await pollActiveRuns();
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  let selectedNode = $derived(nodes.find((n) => n.id === selectedNodeId) || null);
  let selectedToolMeta = $derived(
    selectedNode?.data?.tool
      ? availableTools.find((t) => t.name === selectedNode.data.tool) || null
      : null,
  );
  let selectedRunStep = $derived(
    (activeRunDetail?.steps || []).find((s) => s.nodeId === selectedRunNodeId) || null,
  );
  let groupedTools = $derived.by(() => {
    const kw = toolSearch.trim().toLowerCase();
    const groups = {};
    for (const t of availableTools) {
      if (kw && !t.name.toLowerCase().includes(kw) && !t.description.toLowerCase().includes(kw)) {
        continue;
      }
      if (!groups[t.category]) groups[t.category] = [];
      groups[t.category].push(t);
    }
    return Object.entries(groups);
  });

  onMount(() => {
    refreshAll();
    pollTimer = setInterval(pollActiveRuns, 1000);
  });

  onDestroy(() => {
    clearInterval(pollTimer);
  });
</script>

<div class="shell">
  <header class="topbar">
    <div class="tabs">
      <button class:active={mode === "editor"} onclick={() => (mode = "editor")}>工作流编排</button>
      <button class:active={mode === "runs"} onclick={() => { mode = "runs"; pollActiveRuns(); }}>
        运行监控与历史
        {#if runs.some((r) => r.status === "running")}
          <span class="live-badge">运行中</span>
        {/if}
      </button>
    </div>

    {#if mode === "editor"}
      <div class="toolbar-actions">
        <select
          value={activeWorkflowId}
          onchange={(e) => {
            const wf = workflows.find((w) => w.id === e.currentTarget.value);
            if (wf) loadWorkflowIntoEditor(wf);
          }}
        >
          {#each workflows as wf}
            <option value={wf.id}>{wf.name} (v{wf.version})</option>
          {/each}
        </select>
        <button class="btn" onclick={createNewWorkflow}>+ 新建</button>
        <label class="chk">
          <input type="checkbox" bind:checked={wfPublished} />
          公开给 MCP
        </label>
        <button class="btn primary" onclick={saveCurrentWorkflow}>保存工作流</button>
      </div>
    {:else}
      <div class="toolbar-actions">
        <button class="btn" onclick={pollActiveRuns}>刷新记录</button>
        {#if activeRunDetail?.run?.status === "running"}
          <button class="btn danger" onclick={terminateActiveRun}>终止运行</button>
        {/if}
      </div>
    {/if}
  </header>

  {#if toast}
    <div class="toast" class:err={toast.kind === "error"}>{toast.msg}</div>
  {/if}

  {#if mode === "editor"}
    <div class="workspace">
      <aside class="sidebar">
        <div class="section-title">流程控制节点（拖入画布）</div>
        <div class="palette-list">
          <button class="palette-item" draggable="true" ondragstart={(e) => onDragStartTool(e, "human_confirm")} onclick={() => addNode("human_confirm")}>
            <span class="tag warn">人工</span> 人工确认节点
          </button>
          <button class="palette-item" draggable="true" ondragstart={(e) => onDragStartTool(e, "condition")} onclick={() => addNode("condition")}>
            <span class="tag purple">IF</span> 条件分支节点
          </button>
          <button class="palette-item" draggable="true" ondragstart={(e) => onDragStartTool(e, "agent_task")} onclick={() => addNode("agent_task")}>
            <span class="tag blue">AI</span> AI 推理节点
          </button>
        </div>

        <div class="section-title" style="margin-top: 12px;">DBX MCP 工具库</div>
        <input class="search" type="text" placeholder="搜索 MCP 工具..." bind:value={toolSearch} />
        <div class="tool-groups">
          {#each groupedTools as [cat, items]}
            <div class="cat-label">{cat}</div>
            {#each items as tool}
              <button
                class="palette-item"
                draggable="true"
                ondragstart={(e) => onDragStartTool(e, "mcp_tool", tool)}
                onclick={() => addNode("mcp_tool", tool)}
                title={tool.description}
              >
                <span class="tag" class:write={tool.access !== "read"}>{tool.access}</span>
                <span class="tname">{tool.name}</span>
              </button>
            {/each}
          {/each}
        </div>
      </aside>

      <main class="canvas-wrap" ondragover={(e) => e.preventDefault()} ondrop={onDropCanvas}>
        <SvelteFlow
          bind:nodes
          bind:edges
          {nodeTypes}
          colorMode="system"
          fitView
          onconnect={handleConnect}
          onnodeclick={({ node }) => (selectedNodeId = node.id)}
        >
          <Background />
          <Controls />
          <MiniMap />
        </SvelteFlow>
      </main>

      <aside class="inspector">
        {#if selectedNode}
          <div class="insp-head">
            <strong>节点配置 ({selectedNode.id})</strong>
            <button class="btn danger sm" onclick={deleteSelectedNode}>删除</button>
          </div>
          <label class="field">
            <span>节点标题</span>
            <input type="text" bind:value={selectedNode.data.label} />
          </label>

          {#if selectedNode.data.nodeType === "human_confirm"}
            <label class="field">
              <span>确认提示语（支持 {"{{nodeId.field}}"} 变量）</span>
              <textarea rows="3" bind:value={selectedNode.data.config.prompt}></textarea>
            </label>
            <label class="field">
              <span>分支选项（逗号分隔）</span>
              <input
                type="text"
                value={(selectedNode.data.config.options || []).join(", ")}
                onchange={(e) => {
                  selectedNode.data.config.options = e.currentTarget.value
                    .split(",")
                    .map((s) => s.trim())
                    .filter(Boolean);
                }}
              />
            </label>
          {:else if selectedNode.data.nodeType === "mcp_tool"}
            <div class="meta-box">
              <div><strong>MCP 工具：</strong><code>{selectedNode.data.tool}</code></div>
              {#if selectedToolMeta}
                <div class="muted">{selectedToolMeta.description}</div>
              {/if}
            </div>
            {#if selectedToolMeta?.inputSchema?.properties}
              {#each Object.entries(selectedToolMeta.inputSchema.properties) as [key, prop]}
                <label class="field">
                  <span>{key} <small>({prop.type || "any"})</small></span>
                  <input
                    type="text"
                    placeholder={prop.description || "留空由 AI 自动补全"}
                    value={selectedNode.data.config[key] ?? ""}
                    oninput={(e) => {
                      selectedNode.data.config[key] = e.currentTarget.value;
                    }}
                  />
                </label>
              {/each}
            {/if}
          {:else}
            <label class="field">
              <span>AI 执行 / 条件说明</span>
              <textarea
                rows="4"
                value={selectedNode.data.config.instruction ?? selectedNode.data.config.expression ?? ""}
                oninput={(e) => {
                  if (selectedNode.data.nodeType === "condition") {
                    selectedNode.data.config.expression = e.currentTarget.value;
                  } else {
                    selectedNode.data.config.instruction = e.currentTarget.value;
                  }
                }}
              ></textarea>
            </label>
          {/if}
        {:else}
          <div class="insp-head"><strong>工作流属性</strong></div>
          <label class="field">
            <span>工作流名称</span>
            <input type="text" bind:value={wfName} />
          </label>
          <label class="field">
            <span>描述</span>
            <textarea rows="3" bind:value={wfDesc}></textarea>
          </label>
          <label class="field">
            <span>入参 Schema (JSON)</span>
            <textarea rows="6" class="mono" bind:value={wfInputSchemaText}></textarea>
          </label>
        {/if}
      </aside>
    </div>
  {:else}
    <div class="workspace">
      <aside class="sidebar">
        <div class="section-title">运行与历史记录 ({runs.length})</div>
        <div class="tool-groups">
          {#each runs as r}
            <button
              class="run-item"
              class:selected={r.runId === activeRunId}
              onclick={() => selectRun(r.runId)}
            >
              <div class="run-top">
                <span class="run-name">{r.workflowName}</span>
                <span class="run-status {r.status}">{r.status}</span>
              </div>
              <div class="run-sub">{r.runId} · {new Date(r.startedAt).toLocaleString()}</div>
            </button>
          {/each}
        </div>
      </aside>

      <main class="canvas-wrap">
        <SvelteFlow
          nodes={runNodes}
          edges={runEdges}
          {nodeTypes}
          colorMode="system"
          fitView
          nodesDraggable={false}
          nodesConnectable={false}
          onnodeclick={({ node }) => (selectedRunNodeId = node.id)}
        >
          <Background />
          <Controls />
        </SvelteFlow>
      </main>

      <aside class="inspector">
        {#if activeRunDetail}
          <div class="insp-head"><strong>运行详情</strong></div>
          <div class="meta-box">
            <div><strong>Run ID：</strong><code>{activeRunDetail.run.runId}</code></div>
            <div><strong>状态：</strong>{activeRunDetail.run.status}</div>
            {#if activeRunDetail.run.summary}
              <div><strong>总结：</strong>{activeRunDetail.run.summary}</div>
            {/if}
          </div>
          {#if selectedRunStep}
            <div class="insp-head" style="margin-top: 10px;"><strong>节点：{selectedRunStep.nodeId}</strong></div>
            <div class="meta-box">
              <div><strong>状态：</strong>{selectedRunStep.status}</div>
              {#if selectedRunStep.inputSummary}
                <div class="io-label">入参：</div>
                <pre class="io-pre">{selectedRunStep.inputSummary}</pre>
              {/if}
              {#if selectedRunStep.outputSummary}
                <div class="io-label">出参：</div>
                <pre class="io-pre">{selectedRunStep.outputSummary}</pre>
              {/if}
              {#if selectedRunStep.errorMessage}
                <div class="io-label err">错误：</div>
                <pre class="io-pre err">{selectedRunStep.errorMessage}</pre>
              {/if}
            </div>
          {:else}
            <div class="muted" style="margin-top: 12px;">点击画布中的节点查看该步入参/出参日志。</div>
          {/if}
        {:else}
          <div class="muted">暂无运行记录。在 Antigravity 中执行工作流后，这里会实时显示执行图。</div>
        {/if}
      </aside>
    </div>
  {/if}
</div>

<style>
  :global(:root) {
    color-scheme: light dark;
    --wf-bg: #11141a;
    --wf-topbar: #161a22;
    --wf-panel: #151921;
    --wf-canvas: #0f1218;
    --wf-card: #1e222a;
    --wf-item: #1c212b;
    --wf-border: #2a303c;
    --wf-border-strong: #374151;
    --wf-text: #e5e7eb;
    --wf-text-muted: #d1d5db;
    --wf-muted: #9ca3af;
    --wf-active-tab: #232936;
  }

  @media (prefers-color-scheme: light) {
    :global(:root) {
      --wf-bg: #f4f6f9;
      --wf-topbar: #ffffff;
      --wf-panel: #f8fafc;
      --wf-canvas: #f1f5f9;
      --wf-card: #ffffff;
      --wf-item: #ffffff;
      --wf-border: #e2e8f0;
      --wf-border-strong: #cbd5e1;
      --wf-text: #0f172a;
      --wf-text-muted: #334155;
      --wf-muted: #64748b;
      --wf-active-tab: #e2e8f0;
    }
  }

  :global(html, body, #app) {
    margin: 0;
    padding: 0;
    height: 100%;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
    background: var(--wf-bg);
    color: var(--wf-text);
  }
  .shell {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  .topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 14px;
    border-bottom: 1px solid var(--wf-border);
    background: var(--wf-topbar);
    gap: 12px;
  }
  .tabs {
    display: flex;
    gap: 6px;
  }
  .tabs button {
    background: transparent;
    color: var(--wf-muted);
    border: 1px solid transparent;
    padding: 6px 12px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 13px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .tabs button.active {
    background: var(--wf-active-tab);
    color: var(--wf-text);
    border-color: var(--wf-border-strong);
  }
  .live-badge {
    background: #2563eb;
    color: #fff;
    font-size: 10px;
    padding: 1px 6px;
    border-radius: 999px;
  }
  .toolbar-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  select, input, textarea {
    background: var(--wf-card);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 6px;
    padding: 5px 8px;
    font-size: 12px;
  }
  .btn {
    background: var(--wf-active-tab);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 6px;
    padding: 5px 11px;
    font-size: 12px;
    cursor: pointer;
  }
  .btn.primary {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
  .btn.danger {
    background: #dc2626;
    border-color: #dc2626;
    color: #fff;
  }
  .btn.sm {
    padding: 3px 8px;
    font-size: 11px;
  }
  .chk {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--wf-text-muted);
  }
  .toast {
    position: fixed;
    top: 52px;
    right: 16px;
    z-index: 50;
    background: var(--wf-card);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    padding: 8px 14px;
    border-radius: 8px;
    font-size: 12px;
  }
  .toast.err {
    border-color: #ef4444;
    color: #ef4444;
  }
  .workspace {
    flex: 1;
    display: grid;
    grid-template-columns: 250px 1fr 290px;
    min-height: 0;
  }
  .sidebar, .inspector {
    border-right: 1px solid var(--wf-border);
    background: var(--wf-panel);
    padding: 10px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .inspector {
    border-right: none;
    border-left: 1px solid var(--wf-border);
  }
  .canvas-wrap {
    position: relative;
    height: 100%;
    background: var(--wf-canvas);
  }
  .section-title {
    font-size: 11px;
    font-weight: 600;
    color: var(--wf-muted);
    text-transform: uppercase;
  }
  .palette-list, .tool-groups {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .cat-label {
    font-size: 11px;
    color: var(--wf-muted);
    margin-top: 6px;
    font-weight: 600;
  }
  .palette-item {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    text-align: left;
    background: var(--wf-item);
    border: 1px solid var(--wf-border);
    color: var(--wf-text);
    padding: 6px 8px;
    border-radius: 6px;
    font-size: 12px;
    cursor: grab;
  }
  .tname {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tag {
    font-size: 10px;
    padding: 1px 5px;
    border-radius: 4px;
    background: rgba(16, 185, 129, 0.2);
    color: #10b981;
    flex-shrink: 0;
  }
  .tag.write {
    background: rgba(245, 158, 11, 0.2);
    color: #d97706;
  }
  .tag.warn {
    background: rgba(245, 158, 11, 0.2);
    color: #d97706;
  }
  .tag.purple {
    background: rgba(168, 85, 247, 0.2);
    color: #9333ea;
  }
  .tag.blue {
    background: rgba(59, 130, 246, 0.2);
    color: #2563eb;
  }
  .insp-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 13px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
  }
  .field span {
    color: var(--wf-text-muted);
  }
  .mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }
  .meta-box {
    background: var(--wf-item);
    border: 1px solid var(--wf-border);
    border-radius: 6px;
    padding: 8px;
    font-size: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .muted {
    color: var(--wf-muted);
    font-size: 11px;
  }
  .run-item {
    text-align: left;
    background: var(--wf-item);
    border: 1px solid var(--wf-border);
    border-radius: 6px;
    padding: 7px 9px;
    color: var(--wf-text);
    cursor: pointer;
  }
  .run-item.selected {
    border-color: #3b82f6;
  }
  .run-top {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    font-weight: 600;
  }
  .run-sub {
    font-size: 10.5px;
    color: var(--wf-muted);
    margin-top: 3px;
  }
  .run-status {
    font-size: 10.5px;
    text-transform: uppercase;
  }
  .run-status.running { color: #3b82f6; }
  .run-status.completed { color: #10b981; }
  .run-status.failed { color: #ef4444; }
  .run-status.cancelled, .run-status.timed_out { color: #f59e0b; }
  .io-label {
    margin-top: 6px;
    font-size: 11px;
    font-weight: 600;
  }
  .io-pre {
    margin: 2px 0 0;
    padding: 6px;
    background: var(--wf-bg);
    border-radius: 4px;
    font-size: 11px;
    overflow-x: auto;
    white-space: pre-wrap;
    word-break: break-all;
  }
  .err { color: #ef4444; }
</style>
