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
  import NodePicker from "./components/NodePicker.svelte";
  import NodeDetailModal from "./components/NodeDetailModal.svelte";
  import CodeEditor from "./components/CodeEditor.svelte";
  import RunInputModal from "./components/RunInputModal.svelte";
  import HumanConfirmBar from "./components/HumanConfirmBar.svelte";
  import FlowViewportSync from "./components/FlowViewportSync.svelte";

  const nodeTypes = { workflow: WorkflowNode };

  let mode = $state("editor"); // "editor" | "runs"
  let rightPanel = $state("none"); // "none" | "picker" | "inspector" | "workflow"
  let pendingSource = $state(null); // { nodeId, sourceHandle, nodeLabel }
  let detailNodeId = $state("");
  let runModalOpen = $state(false);
  let confirmBusy = $state(false);

  let workflows = $state([]);
  let activeWorkflowId = $state("");
  let wfName = $state("");
  let wfDesc = $state("");
  let wfPublished = $state(true);
  let wfInputSchemaText = $state("{}");
  let wfAgentPrompt = $state("");

  let availableTools = $state([]);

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
  let editorFitKey = $state(0);
  let runsFitKey = $state(0);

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

  function computeConnectedMap(edgeList = []) {
    const map = {};
    for (const e of edgeList) {
      if (!map[e.source]) map[e.source] = [];
      map[e.source].push(e.sourceHandle || "default");
    }
    return map;
  }

  function openPickerFromPort(sourceNodeId, sourceHandle = null) {
    const src = nodes.find((n) => n.id === sourceNodeId);
    pendingSource = {
      nodeId: sourceNodeId,
      sourceHandle,
      nodeLabel: src?.data?.label || sourceNodeId,
    };
    rightPanel = "picker";
  }

  function toggleDisableNode(nodeId) {
    nodes = nodes.map((n) =>
      n.id === nodeId
        ? { ...n, data: { ...n.data, disabled: !n.data.disabled } }
        : n,
    );
  }

  function deleteNodeById(nodeId) {
    nodes = nodes.filter((n) => n.id !== nodeId);
    edges = edges.filter((e) => e.source !== nodeId && e.target !== nodeId);
    if (selectedNodeId === nodeId) {
      selectedNodeId = "";
      if (rightPanel === "inspector") rightPanel = "none";
    }
    syncConnectedHandles();
  }

  function inspectNodeById(nodeId) {
    selectedNodeId = nodeId;
    pendingSource = null;
    rightPanel = "inspector";
  }

  function openNodeDetail(nodeId) {
    selectedNodeId = nodeId;
    detailNodeId = nodeId;
  }

  function duplicateNodeById(nodeId) {
    const src = nodes.find((n) => n.id === nodeId);
    if (!src) return;
    const id = `n${Date.now().toString(36).slice(-4)}`;
    const copy = {
      id,
      type: "workflow",
      position: { x: src.position.x + 40, y: src.position.y + 40 },
      data: {
        ...JSON.parse(JSON.stringify(src.data)),
        label: `${src.data.label} (Copy)`,
        connectedHandles: [],
        onAddFromPort: openPickerFromPort,
        onToggleDisable: toggleDisableNode,
        onDeleteNode: deleteNodeById,
        onInspectNode: inspectNodeById,
        onOpenDetail: openNodeDetail,
        onDuplicateNode: duplicateNodeById,
        onTidyLayout: tidyLayout,
      },
    };
    nodes = [...nodes, copy];
    selectedNodeId = id;
  }

  function tidyLayout() {
    const depthMap = {};
    const inDeg = {};
    for (const n of nodes) {
      depthMap[n.id] = 0;
      inDeg[n.id] = 0;
    }
    for (const e of edges) {
      if (inDeg[e.target] !== undefined) inDeg[e.target] += 1;
    }
    const queue = nodes.filter((n) => inDeg[n.id] === 0).map((n) => n.id);
    while (queue.length > 0) {
      const cur = queue.shift();
      for (const e of edges) {
        if (e.source === cur) {
          depthMap[e.target] = Math.max(depthMap[e.target] || 0, (depthMap[cur] || 0) + 1);
          inDeg[e.target] -= 1;
          if (inDeg[e.target] <= 0) queue.push(e.target);
        }
      }
    }
    const colCounts = {};
    nodes = nodes.map((n) => {
      const col = depthMap[n.id] || 0;
      const row = colCounts[col] || 0;
      colCounts[col] = row + 1;
      return {
        ...n,
        position: { x: 80 + col * 260, y: 80 + row * 170 },
      };
    });
    showToast("已自动整理画布布局", "ok");
  }

  function syncConnectedHandles() {
    const connMap = computeConnectedMap(edges);
    nodes = nodes.map((n) => ({
      ...n,
      data: {
        ...n.data,
        connectedHandles: connMap[n.id] || [],
      },
    }));
  }

  function toFlowNodes(rawNodes = [], edgeList = [], stepMap = {}, editable = true) {
    const connMap = computeConnectedMap(edgeList);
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
          disabled: Boolean(n.disabled),
          config: n.config || {},
          settings: n.settings || {},
          editable,
          connectedHandles: connMap[n.id] || [],
          runStatus: step?.status || null,
          durationMs: step?.durationMs ?? null,
          onAddFromPort: editable ? openPickerFromPort : null,
          onToggleDisable: editable ? toggleDisableNode : null,
          onDeleteNode: editable ? deleteNodeById : null,
          onInspectNode: editable ? inspectNodeById : null,
          onOpenDetail: editable ? openNodeDetail : null,
          onDuplicateNode: editable ? duplicateNodeById : null,
          onTidyLayout: editable ? tidyLayout : null,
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
              : "#94a3b8";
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
    wfAgentPrompt = def.agentPrompt || "";
    const rawEdges = def.edges || [];
    nodes = toFlowNodes(def.nodes || [], rawEdges, {}, true);
    edges = toFlowEdges(rawEdges);
    selectedNodeId = "";
    pendingSource = null;
    rightPanel = "none";
    editorFitKey += 1;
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
    const changed = activeRunId !== runId;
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
        const rawEdges = snap.edges || [];
        runNodes = toFlowNodes(snap.nodes || [], rawEdges, stepMap, false);
        runEdges = toFlowEdges(rawEdges, stepMap);
        if (changed) {
          runsFitKey += 1;
        }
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
    wfAgentPrompt = "";
    const initNodes = [
      {
        id: "n1",
        type: "trigger",
        label: "Manual Trigger",
        position: { x: 100, y: 140 },
        config: {},
      },
    ];
    nodes = toFlowNodes(initNodes, [], {}, true);
    edges = [];
    editorFitKey += 1;
    selectedNodeId = "";
    pendingSource = null;
    rightPanel = "workflow";
    mode = "editor";
  }

  function defaultConfigFor(nodeType) {
    switch (nodeType) {
      case "human_confirm":
        return { prompt: "请确认是否继续执行下一步操作？", options: ["确认发送", "取消"] };
      case "if":
      case "condition":
        return { expression: "{{n1.value}} != null" };
      case "switch":
        return { expression: "{{inputs.envName}}", cases: ["yobuzo-app", "yobuzo-plus"] };
      case "wait":
        return { seconds: 5 };
      case "code":
        return { language: "javascript", code: "// 处理上游输出并返回新字段\nreturn { ...items };" };
      case "set":
        return { fieldsJson: "{\n  \"key\": \"value\"\n}" };
      case "http_request":
        return { method: "POST", url: "https://example.com/api", headersJson: "{}", bodyText: "{}" };
      case "agent_task":
        return { instruction: "" };
      default:
        return {};
    }
  }

  function addNodeFromPicker(nodeType, toolObj = null, defaultLabel = "") {
    const id = `n${Date.now().toString(36).slice(-4)}`;
    let position = {
      x: 120 + (nodes.length % 4) * 240,
      y: 100 + Math.floor(nodes.length / 4) * 150,
    };

    const src = pendingSource ? nodes.find((n) => n.id === pendingSource.nodeId) : null;
    if (src) {
      const siblingCount = edges.filter((e) => e.source === src.id).length;
      let yOffset = siblingCount * 130;
      if (pendingSource.sourceHandle === "false" || pendingSource.sourceHandle === "取消") {
        yOffset = 120;
      } else if (pendingSource.sourceHandle === "true" || pendingSource.sourceHandle === "确认发送") {
        yOffset = -60;
      }
      position = {
        x: src.position.x + 250,
        y: src.position.y + yOffset,
      };
    }

    const newNode = {
      id,
      type: "workflow",
      position,
      data: {
        label: defaultLabel || toolObj?.name?.split("__").pop() || nodeType,
        nodeType,
        tool: toolObj?.name || "",
        disabled: false,
        config: defaultConfigFor(nodeType),
        settings: {},
        editable: true,
        connectedHandles: [],
        runStatus: null,
        durationMs: null,
        onAddFromPort: openPickerFromPort,
        onToggleDisable: toggleDisableNode,
        onDeleteNode: deleteNodeById,
        onInspectNode: inspectNodeById,
        onOpenDetail: openNodeDetail,
        onDuplicateNode: duplicateNodeById,
        onTidyLayout: tidyLayout,
      },
    };

    nodes = [...nodes, newNode];

    if (src) {
      const edgeId = `e-${src.id}-${id}-${Date.now().toString(36).slice(-3)}`;
      edges = [
        ...edges,
        {
          id: edgeId,
          source: src.id,
          target: id,
          sourceHandle: pendingSource.sourceHandle || undefined,
          label: pendingSource.sourceHandle || undefined,
          style: "stroke: #94a3b8; stroke-width: 2;",
        },
      ];
      syncConnectedHandles();
    }

    pendingSource = null;
    selectedNodeId = id;
    rightPanel = "inspector";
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
        style: "stroke: #94a3b8; stroke-width: 2;",
      },
    ];
    syncConnectedHandles();
  }

  async function saveCurrentWorkflow() {
    if (!wfName.trim()) {
      showToast("请填写工作流名称", "error");
      return false;
    }
    let inputSchema = {};
    try {
      inputSchema = JSON.parse(wfInputSchemaText || "{}");
    } catch {
      showToast("入参 Schema 不是合法 JSON", "error");
      return false;
    }

    const def = {
      inputSchema,
      agentPrompt: wfAgentPrompt.trim() || undefined,
      nodes: nodes.map((n) => ({
        id: n.id,
        type: n.data.nodeType,
        label: n.data.label,
        tool: n.data.tool || undefined,
        disabled: Boolean(n.data.disabled) || undefined,
        position: n.position,
        config: n.data.config || {},
        settings: n.data.settings || undefined,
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
      return true;
    } catch (e) {
      showToast(String(e?.message || e), "error");
      return false;
    }
  }

  async function copyAiExecutionPrompt() {
    const wfLabel = activeWorkflowId ? `${wfName || "未命名工作流"} (workflowId: ${activeWorkflowId})` : (wfName || "当前工作流");
    const extra = wfAgentPrompt.trim() ? `\n\n【本工作流附加指令】\n${wfAgentPrompt.trim()}` : "";
    const text = `请帮我执行 DBX 工作流「${wfLabel}」。\n\n` +
      `【DBX Workflow AI 执行与交互规范】\n` +
      `1. 回写 DBX 保障（强制）：\n` +
      `   - 执行前先调用 get_workflow_definition 获取最新定义，并检查当前 MCP 是否已公开 start_workflow_run、report_workflow_step、finish_workflow_run（修改工作流时需 save_workflow）。\n` +
      `   - 正常情况下，启动时调用 start_workflow_run，每个节点执行前后调用 report_workflow_step 实时同步状态与摘要，结束时调用 finish_workflow_run。\n` +
      `   - 如果因 MCP 未公开写回工具或权限受限等原因无法回写 DBX，必须在第一时间明确告知用户「无法回写 DBX 及原因」，征得同意后再继续。\n` +
      `2. 友好交互规范（强制）：\n` +
      `   - 收集入参、human_confirm 人工确认或让用户从列表选择时，最大限度使用友好交互方式：优先使用选项卡/选择卡片、结构化输入框；遇到多候选勾选或通知预览微调等复杂场景，必要时使用 generative_ui 渲染交互界面向用户确认（不支持时再降级为结构化文本）。` +
      extra;
    try {
      await navigator.clipboard.writeText(text);
      showToast("已复制 AI 执行提示词到剪贴板", "ok");
    } catch {
      showToast("复制失败，请检查剪贴板权限", "error");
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

  async function startLocalExecution(inputs) {
    runModalOpen = false;
    const savedOk = await saveCurrentWorkflow();
    if (!savedOk || !activeWorkflowId) return;
    showToast("正在启动本地工作流...", "ok");
    try {
      const res = await invoke("workflow/run/local", {
        workflowId: activeWorkflowId,
        inputs,
      });
      const rid = res?.run?.runId;
      mode = "runs";
      if (res?.run) {
        runs = [res.run, ...runs.filter((r) => r.runId !== rid)];
      }
      if (rid) {
        await selectRun(rid);
        showToast(`已启动本地执行：${rid}`, "ok");
      }
      await pollActiveRuns();
    } catch (e) {
      showToast(`启动失败：${String(e?.message || e)}`, "error");
    }
  }

  async function submitHumanConfirm(nodeId, choice, note) {
    if (!activeRunId) return;
    confirmBusy = true;
    try {
      await invoke("workflow/runs/confirm", {
        runId: activeRunId,
        nodeId,
        choice,
        note: note || undefined,
      });
      showToast(`已提交确认：${choice}`, "ok");
      await pollActiveRuns();
    } catch (e) {
      showToast(String(e?.message || e), "error");
    } finally {
      confirmBusy = false;
    }
  }

  let selectedNode = $derived(nodes.find((n) => n.id === selectedNodeId) || null);
  let detailNode = $derived(nodes.find((n) => n.id === detailNodeId) || null);
  let parsedInputSchema = $derived.by(() => {
    try {
      return JSON.parse(wfInputSchemaText || "{}");
    } catch {
      return {};
    }
  });
  let selectedToolMeta = $derived(
    selectedNode?.data?.tool
      ? availableTools.find((t) => t.name === selectedNode.data.tool) || null
      : null,
  );
  let selectedRunStep = $derived(
    (activeRunDetail?.steps || []).find((s) => s.nodeId === selectedRunNodeId) || null,
  );
  let waitingConfirmStep = $derived(
    (activeRunDetail?.steps || []).find((s) => s.status === "waiting_confirm") || null,
  );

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
        <button class="btn" onclick={() => { pendingSource = null; rightPanel = rightPanel === "picker" ? "none" : "picker"; }}>+ 添加节点</button>
        <button class="btn" onclick={() => (rightPanel = rightPanel === "workflow" ? "none" : "workflow")}>工作流设置</button>
        <button class="btn" onclick={copyAiExecutionPrompt}>复制 AI 提示词</button>
        <label class="chk">
          <input type="checkbox" bind:checked={wfPublished} />
          公开给 MCP
        </label>
        <button class="btn primary" onclick={saveCurrentWorkflow}>保存</button>
        <button class="btn run-btn" onclick={() => (runModalOpen = true)}>▶ 执行工作流</button>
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
    <div class="editor-layout">
      <main class="canvas-wrap">
        <SvelteFlow
          bind:nodes
          bind:edges
          {nodeTypes}
          colorMode="system"
          fitView
          onconnect={handleConnect}
          onnodeclick={({ node }) => inspectNodeById(node.id)}
          onpaneclick={() => {
            selectedNodeId = "";
            pendingSource = null;
            rightPanel = "none";
          }}
        >
          <Background />
          <Controls />
          <MiniMap />
          <FlowViewportSync fitKey={editorFitKey} nodeCount={nodes.length} />
        </SvelteFlow>

        {#if rightPanel !== "none"}
          <aside class="floating-drawer" role="complementary">
          {#if rightPanel === "picker"}
            <NodePicker
              {availableTools}
              {pendingSource}
              onSelect={addNodeFromPicker}
              onClose={() => {
                pendingSource = null;
                rightPanel = "none";
              }}
            />
          {:else if rightPanel === "inspector" && selectedNode}
            <div class="insp-head">
              <strong>节点配置 ({selectedNode.id})</strong>
              <div class="insp-actions">
                <button class="btn sm" onclick={() => openNodeDetail(selectedNode.id)}>详细画面</button>
                <button class="btn danger sm" onclick={() => deleteNodeById(selectedNode.id)}>删除</button>
                <button class="close-btn" onclick={() => (rightPanel = "none")}>×</button>
              </div>
            </div>

            <label class="field">
              <span>节点标题</span>
              <input type="text" bind:value={selectedNode.data.label} />
            </label>

            {#if selectedNode.data.nodeType === "human_confirm"}
              <label class="field">
                <span>确认提示语（支持 {"{{nodeId.field}}"}）</span>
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
            {:else if selectedNode.data.nodeType === "if" || selectedNode.data.nodeType === "condition"}
              <label class="field">
                <span>条件表达式（满足走 true，否则走 false）</span>
                <textarea rows="3" class="mono" bind:value={selectedNode.data.config.expression}></textarea>
              </label>
            {:else if selectedNode.data.nodeType === "switch"}
              <label class="field">
                <span>匹配表达式</span>
                <input type="text" class="mono" bind:value={selectedNode.data.config.expression} />
              </label>
              <label class="field">
                <span>分支 Case（逗号分隔）</span>
                <input
                  type="text"
                  value={(selectedNode.data.config.cases || []).join(", ")}
                  onchange={(e) => {
                    selectedNode.data.config.cases = e.currentTarget.value
                      .split(",")
                      .map((s) => s.trim())
                      .filter(Boolean);
                  }}
                />
              </label>
            {:else if selectedNode.data.nodeType === "code"}
              <label class="field">
                <span>脚本语言</span>
                <select bind:value={selectedNode.data.config.language}>
                  <option value="javascript">JavaScript</option>
                  <option value="python">Python</option>
                </select>
              </label>
              <div class="field">
                <span>代码逻辑</span>
                <CodeEditor
                  language={selectedNode.data.config.language || "javascript"}
                  rows={10}
                  bind:value={selectedNode.data.config.code}
                />
              </div>
            {:else if selectedNode.data.nodeType === "set"}
              <label class="field">
                <span>字段映射 (JSON)</span>
                <textarea rows="6" class="mono" bind:value={selectedNode.data.config.fieldsJson}></textarea>
              </label>
            {:else if selectedNode.data.nodeType === "http_request"}
              <label class="field">
                <span>请求方法</span>
                <select bind:value={selectedNode.data.config.method}>
                  <option value="GET">GET</option>
                  <option value="POST">POST</option>
                  <option value="PUT">PUT</option>
                  <option value="DELETE">DELETE</option>
                </select>
              </label>
              <label class="field">
                <span>URL</span>
                <input type="text" class="mono" bind:value={selectedNode.data.config.url} />
              </label>
              <label class="field">
                <span>Headers (JSON)</span>
                <textarea rows="3" class="mono" bind:value={selectedNode.data.config.headersJson}></textarea>
              </label>
              <label class="field">
                <span>Body</span>
                <textarea rows="4" class="mono" bind:value={selectedNode.data.config.bodyText}></textarea>
              </label>
            {:else if selectedNode.data.nodeType === "wait"}
              <label class="field">
                <span>等待秒数</span>
                <input type="number" min="1" bind:value={selectedNode.data.config.seconds} />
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
                  {#if key.toLowerCase().includes("sql")}
                    <div class="field">
                      <span>{key} <small>({prop.type || "sql"})</small></span>
                      <CodeEditor
                        language="sql"
                        rows={10}
                        placeholder={prop.description || "SELECT ..."}
                        value={selectedNode.data.config[key] ?? ""}
                        oninput={(val) => {
                          selectedNode.data.config[key] = val;
                        }}
                      />
                    </div>
                  {:else}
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
                  {/if}
                {/each}
              {/if}
            {:else}
              <label class="field">
                <span>节点说明 / 指令</span>
                <textarea rows="4" bind:value={selectedNode.data.config.instruction}></textarea>
              </label>
            {/if}
          {:else}
            <div class="insp-head">
              <strong>工作流设置</strong>
              <button class="close-btn" onclick={() => (rightPanel = "none")}>×</button>
            </div>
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
            <label class="field">
              <span>AI 执行附加 Prompt（可选）</span>
              <textarea
                rows="4"
                placeholder="例如：选择用户与模板时使用 generative_ui 卡片预览，确认后再发送。"
                bind:value={wfAgentPrompt}
              ></textarea>
            </label>
            <button class="btn" onclick={copyAiExecutionPrompt}>复制完整 AI 执行提示词</button>
          {/if}
          </aside>
        {/if}
      </main>
    </div>
  {:else}
    <div class="runs-layout">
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
          <FlowViewportSync fitKey={runsFitKey} nodeCount={runNodes.length} />
        </SvelteFlow>
        {#if waitingConfirmStep}
          <HumanConfirmBar
            step={waitingConfirmStep}
            busy={confirmBusy}
            onConfirm={submitHumanConfirm}
          />
        {/if}
      </main>

      <aside class="right-drawer">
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

  {#if runModalOpen}
    <RunInputModal
      workflowName={wfName}
      inputSchema={parsedInputSchema}
      onClose={() => (runModalOpen = false)}
      onStart={startLocalExecution}
    />
  {/if}

  {#if detailNode}
    <NodeDetailModal
      node={detailNode}
      {nodes}
      {edges}
      inputSchema={parsedInputSchema}
      {availableTools}
      onClose={() => (detailNodeId = "")}
      onUpdateNode={() => {
        nodes = [...nodes];
      }}
    />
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
      --wf-canvas: #f8fafc;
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
    flex-wrap: wrap;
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
  .btn.run-btn {
    background: #059669;
    border-color: #059669;
    color: #fff;
    font-weight: 600;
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
  .editor-layout {
    flex: 1;
    position: relative;
    display: flex;
    min-height: 0;
  }
  .editor-layout .canvas-wrap {
    flex: 1;
    position: relative;
  }
  .floating-drawer {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: 370px;
    max-width: 90vw;
    z-index: 40;
    background: var(--wf-panel);
    border-left: 1px solid var(--wf-border-strong);
    padding: 14px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    box-shadow: -10px 0 30px rgba(0, 0, 0, 0.22);
    animation: slideInRight 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }
  @keyframes slideInRight {
    from {
      opacity: 0;
      transform: translateX(28px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }
  .runs-layout {
    flex: 1;
    display: grid;
    grid-template-columns: 250px 1fr 300px;
    min-height: 0;
  }
  .sidebar, .right-drawer {
    border-right: 1px solid var(--wf-border);
    background: var(--wf-panel);
    padding: 12px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
  }
  .right-drawer {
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
  .tool-groups {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .insp-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 13px;
  }
  .insp-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .close-btn {
    background: transparent;
    border: 1px solid var(--wf-border);
    color: var(--wf-muted);
    border-radius: 6px;
    width: 24px;
    height: 24px;
    cursor: pointer;
    font-size: 14px;
    line-height: 1;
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
