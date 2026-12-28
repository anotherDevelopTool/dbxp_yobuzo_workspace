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
  import GlobalPromptModal from "./components/GlobalPromptModal.svelte";
  import MarkdownReportModal from "./components/MarkdownReportModal.svelte";
  import AgySettingsModal from "./components/AgySettingsModal.svelte";
  import AgyChatModal from "./components/AgyChatModal.svelte";
  import { syncHostLocale, t } from "./i18n.svelte.js";

  const nodeTypes = { workflow: WorkflowNode };

  let mode = $state("editor"); // "editor" | "runs"
  let rightPanel = $state("none"); // "none" | "picker" | "inspector" | "workflow"
  let pendingSource = $state(null); // { nodeId, sourceHandle, nodeLabel }
  let detailNodeId = $state("");
  let runModalOpen = $state(false);
  let globalPromptModalOpen = $state(false);
  let reportModal = $state(null); // { fileName, filePath, content } | null
  let agySettingsOpen = $state(false);
  let agySettings = $state({});
  let agyDetectedCliPath = $state("");
  let agySessions = $state([]);
  let activeAgySessionId = $state("");
  let activeAgySession = $state(null);
  let agySending = $state(false);
  let confirmBusy = $state(false);
  let wfDrawerOpen = $state(true);
  let runsDrawerOpen = $state(true);
  let wfSearch = $state("");
  let pendingDeleteWfId = $state("");
  let pendingDeleteRunId = $state("");

  let workflows = $state([]);
  let filteredWorkflows = $derived(
    workflows.filter((w) => {
      const q = wfSearch.trim().toLowerCase();
      if (!q) return true;
      return (
        (w.name || "").toLowerCase().includes(q) ||
        (w.id || "").toLowerCase().includes(q) ||
        (w.description || "").toLowerCase().includes(q)
      );
    }),
  );
  let activeWorkflowId = $state("");
  let wfName = $state("");
  let wfDesc = $state("");
  let wfPublished = $state(true);
  let wfInputSchemaText = $state("{}");
  let wfAgentPrompt = $state("");
  let globalAgentGuidelines = $state("");
  let globalGuidelinesIsCustom = $state(false);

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
  let stopLocaleSync = () => {};
  let editorFitKey = $state(0);
  let runsFitKey = $state(0);

  const STYLE_OPTIONS = [
    { id: "classic", labelKey: "styleClassic", descKey: "styleClassicDesc", swatch: "linear-gradient(135deg, #1e222a, #3b82f6)" },
    { id: "glass", labelKey: "styleGlass", descKey: "styleGlassDesc", swatch: "linear-gradient(135deg, rgba(148,163,184,0.65), rgba(56,189,248,0.55))" },
    { id: "aurora", labelKey: "styleAurora", descKey: "styleAuroraDesc", swatch: "linear-gradient(135deg, #7c3aed, #06b6d4)" },
    { id: "paper", labelKey: "stylePaper", descKey: "stylePaperDesc", swatch: "linear-gradient(135deg, #f5f2eb, #94a3b8)" },
  ];

  let uiStyle = $state("classic");
  let styleMenuOpen = $state(false);
  let toolbarMode = $state("ribbon"); // "ribbon" | "floating"
  let floatingOrient = $state("horizontal"); // "horizontal" | "vertical"
  let floatingPos = $state({ x: 300, y: 16 });
  let headerEl = $state(null);
  let importInputEl = $state(null);
  let dragState = null;
  let chatWidthPct = $state(50);
  let chatResizeState = null;

  function startChatResize(e) {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    e.currentTarget?.setPointerCapture?.(e.pointerId);
    chatResizeState = {
      pointerId: e.pointerId,
    };
  }

  function moveChatResize(e) {
    if (!chatResizeState || e.pointerId !== chatResizeState.pointerId) return;
    const totalW = typeof window !== "undefined" ? window.innerWidth : 1200;
    const pct = ((totalW - e.clientX) / totalW) * 100;
    chatWidthPct = Math.round(Math.min(Math.max(25, pct), 85) * 10) / 10;
  }

  function endChatResize(e) {
    if (!chatResizeState || e.pointerId !== chatResizeState.pointerId) return;
    chatResizeState = null;
    try {
      localStorage.setItem("wf-chat-width-pct", String(chatWidthPct));
    } catch {
      // ignore storage errors
    }
  }

  function clampFloatingPos(x, y) {
    if (typeof window === "undefined") return { x, y };
    const w = headerEl?.offsetWidth || 260;
    const h = headerEl?.offsetHeight || 60;
    const maxX = Math.max(8, window.innerWidth - Math.min(w, window.innerWidth - 16) - 8);
    const maxY = Math.max(8, window.innerHeight - Math.min(h, window.innerHeight - 16) - 8);
    return {
      x: Math.round(Math.min(Math.max(8, x), maxX)),
      y: Math.round(Math.min(Math.max(8, y), maxY)),
    };
  }

  function saveToolbarPrefs() {
    try {
      localStorage.setItem(
        "wf-toolbar-prefs",
        JSON.stringify({ mode: toolbarMode, orient: floatingOrient, pos: floatingPos }),
      );
    } catch {
      // ignore storage errors
    }
  }

  function toggleToolbarMode() {
    toolbarMode = toolbarMode === "ribbon" ? "floating" : "ribbon";
    styleMenuOpen = false;
    if (toolbarMode === "floating") {
      floatingPos = clampFloatingPos(floatingPos.x, floatingPos.y);
    }
    saveToolbarPrefs();
  }

  function toggleFloatingOrient() {
    floatingOrient = floatingOrient === "horizontal" ? "vertical" : "horizontal";
    styleMenuOpen = false;
    requestAnimationFrame(() => {
      floatingPos = clampFloatingPos(floatingPos.x, floatingPos.y);
      saveToolbarPrefs();
    });
  }

  function startToolbarDrag(e) {
    if (toolbarMode !== "floating") return;
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const target = e.currentTarget;
    target?.setPointerCapture?.(e.pointerId);
    dragState = {
      pointerId: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      origX: floatingPos.x,
      origY: floatingPos.y,
    };
  }

  function moveToolbarDrag(e) {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    const dx = e.clientX - dragState.startX;
    const dy = e.clientY - dragState.startY;
    floatingPos = clampFloatingPos(dragState.origX + dx, dragState.origY + dy);
  }

  function endToolbarDrag(e) {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    dragState = null;
    saveToolbarPrefs();
  }

  function applyUiStyle(next) {
    const valid = STYLE_OPTIONS.some((s) => s.id === next) ? next : "classic";
    uiStyle = valid;
    if (typeof document !== "undefined") {
      document.documentElement.setAttribute("data-wf-style", valid);
    }
    try {
      localStorage.setItem("wf-ui-style", valid);
    } catch {
      // ignore storage quota errors
    }
  }

  function selectUiStyle(next) {
    applyUiStyle(next);
    styleMenuOpen = false;
  }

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
      const [wfRes, toolRes, runRes, settingsRes, agySetRes, agyListRes] = await Promise.all([
        invoke("workflow/list"),
        invoke("workflow/tools/available"),
        invoke("workflow/runs/list", { limit: 50 }),
        invoke("workflow/settings/get"),
        invoke("workflow/agy/settings/get"),
        invoke("workflow/agy/list"),
      ]);
      workflows = wfRes.workflows || [];
      availableTools = toolRes.tools || [];
      runs = runRes.runs || [];
      globalAgentGuidelines = settingsRes?.agentExecutionGuidelines || "";
      globalGuidelinesIsCustom = Boolean(settingsRes?.isCustom);
      agySettings = agySetRes?.settings || {};
      agyDetectedCliPath = agySetRes?.detectedCliPath || "";
      agySessions = agyListRes?.sessions || [];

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
      const [runRes, agyListRes] = await Promise.all([
        invoke("workflow/runs/list", { limit: 50 }),
        invoke("workflow/agy/list"),
      ]);
      runs = runRes.runs || [];
      agySessions = agyListRes?.sessions || [];
      if (mode === "runs" && activeRunId) {
        await selectRun(activeRunId);
      }
      if (activeAgySessionId) {
        const sRes = await invoke("workflow/agy/get", { sessionId: activeAgySessionId });
        if (sRes?.session) activeAgySession = sRes.session;
      }
    } catch {
      // ignore background poll errors
    }
  }

  function createNewWorkflow() {
    activeWorkflowId = "";
    wfName = t("newWfTitle");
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
      showToast(t("toastNeedWfName"), "error");
      return false;
    }
    let inputSchema = {};
    try {
      inputSchema = JSON.parse(wfInputSchemaText || "{}");
    } catch {
      showToast(t("toastInvalidSchema"), "error");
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
      showToast(t("toastSavedWf", { name: saved.name, version: saved.version }), "ok");
      await refreshAll();
      return true;
    } catch (e) {
      showToast(String(e?.message || e), "error");
      return false;
    }
  }

  async function exportCurrentWorkflow() {
    if (!wfName.trim() && nodes.length === 0) {
      showToast(t("toastNeedWfName"), "error");
      return;
    }
    let inputSchema = {};
    try {
      inputSchema = JSON.parse(wfInputSchemaText || "{}");
    } catch {
      showToast(t("toastInvalidSchema"), "error");
      return;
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
    const payload = {
      format: "dbx-workflow",
      schemaVersion: 1,
      exportedAt: new Date().toISOString(),
      workflow: {
        id: activeWorkflowId || undefined,
        name: wfName.trim() || "untitled-workflow",
        description: wfDesc.trim(),
        published: wfPublished,
        definition: def,
      },
    };
    const safeName = (activeWorkflowId || wfName.trim() || "workflow")
      .replace(/[^a-zA-Z0-9_\-]+/g, "_");
    const fileName = `${safeName}.workflow.json`;
    const jsonText = JSON.stringify(payload, null, 2);

    try {
      const res = await invoke("workflow/files/export-json", {
        fileName,
        content: jsonText,
      });
      if (res?.path) {
        try {
          await navigator.clipboard?.writeText(res.path);
        } catch {
          // ignore clipboard errors
        }
        showToast(t("toastExportedWf", { file: res.path }), "ok");
        return;
      }
    } catch {
      // fall back to browser blob download
    }

    const blob = new Blob([jsonText], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = fileName;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    showToast(t("toastExportedWf", { file: fileName }), "ok");
  }

  function triggerImportWorkflow() {
    if (importInputEl) {
      importInputEl.value = "";
      importInputEl.click();
    }
  }

  async function handleImportFile(e) {
    const file = e?.currentTarget?.files?.[0];
    if (!file) return;
    try {
      const rawText = await file.text();
      const parsed = JSON.parse(rawText);
      const fallbackName = file.name.replace(/\.workflow\.json$|\.json$/i, "") || "Imported Workflow";
      const candidates = Array.isArray(parsed)
        ? parsed
        : Array.isArray(parsed?.workflows)
          ? parsed.workflows
          : [parsed?.workflow && typeof parsed.workflow === "object" ? parsed.workflow : parsed];

      let lastSaved = null;
      for (const item of candidates) {
        if (!item || typeof item !== "object") continue;
        const def =
          item.definition && typeof item.definition === "object"
            ? item.definition
            : Array.isArray(item.nodes)
              ? {
                  inputSchema: item.inputSchema || {},
                  agentPrompt: item.agentPrompt || undefined,
                  nodes: item.nodes,
                  edges: Array.isArray(item.edges) ? item.edges : [],
                }
              : null;
        if (!def || !Array.isArray(def.nodes)) {
          throw new Error("无效的工作流 JSON 结构（缺少 definition.nodes）");
        }
        const res = await invoke("workflow/save", {
          id: typeof item.id === "string" && item.id.trim() ? item.id.trim() : undefined,
          name: String(item.name || fallbackName).trim(),
          description: String(item.description || "").trim(),
          published: item.published !== false,
          definition: def,
        });
        lastSaved = res?.workflow || null;
      }

      if (lastSaved) {
        await refreshAll();
        loadWorkflowIntoEditor(lastSaved);
        mode = "editor";
        showToast(t("toastImportedWf", { name: lastSaved.name }), "ok");
      }
    } catch (err) {
      showToast(t("toastImportFailed", { err: String(err?.message || err) }), "error");
    }
  }

  async function saveGlobalGuidelines(nextText) {
    try {
      const res = await invoke("workflow/settings/save", {
        agentExecutionGuidelines: nextText ?? globalAgentGuidelines,
      });
      globalAgentGuidelines = res?.agentExecutionGuidelines || "";
      globalGuidelinesIsCustom = Boolean(res?.isCustom);
      showToast(t("toastSavedGlobal"), "ok");
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  async function resetGlobalGuidelines() {
    try {
      const res = await invoke("workflow/settings/save", { reset: true });
      globalAgentGuidelines = res?.agentExecutionGuidelines || "";
      globalGuidelinesIsCustom = Boolean(res?.isCustom);
      showToast(t("toastResetGlobal"), "ok");
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  async function copyAiExecutionPrompt() {
    const wfLabel = activeWorkflowId ? `${wfName || t("unsavedWf")} (workflowId: ${activeWorkflowId})` : (wfName || t("unsavedWf"));
    const extra = wfAgentPrompt.trim() ? `\n\n【Workflow Prompt】\n${wfAgentPrompt.trim()}` : "";
    const baseGuidelines = globalAgentGuidelines.trim()
      ? `\n\n${globalAgentGuidelines.trim()}`
      : "";
    const text = `Please execute DBX workflow "${wfLabel}".\nCall get_workflow_definition first and follow the guidelines below.${baseGuidelines}${extra}`;
    try {
      await navigator.clipboard.writeText(text);
      showToast(t("toastCopiedPrompt"), "ok");
    } catch {
      showToast(t("toastCopyFailed"), "error");
    }
  }

  async function terminateActiveRun() {
    if (!activeRunId) return;
    try {
      await invoke("workflow/runs/terminate", { runId: activeRunId });
      showToast(t("toastTerminated"), "ok");
      await pollActiveRuns();
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  async function deleteWorkflowItem(wf, e) {
    e?.stopPropagation();
    if (pendingDeleteWfId !== wf.id) {
      pendingDeleteWfId = wf.id;
      setTimeout(() => {
        if (pendingDeleteWfId === wf.id) pendingDeleteWfId = "";
      }, 3000);
      return;
    }
    pendingDeleteWfId = "";
    try {
      await invoke("workflow/delete", { id: wf.id });
      workflows = workflows.filter((w) => w.id !== wf.id);
      if (activeWorkflowId === wf.id) {
        if (workflows.length > 0) {
          loadWorkflowIntoEditor(workflows[0]);
        } else {
          createNewWorkflow();
        }
      }
      showToast(t("toastDeletedWf", { name: wf.name }), "ok");
    } catch (err) {
      showToast(t("toastDeleteFailed", { err: String(err?.message || err) }), "error");
    }
  }

  async function deleteRunItem(r, e) {
    e?.stopPropagation();
    if (pendingDeleteRunId !== r.runId) {
      pendingDeleteRunId = r.runId;
      setTimeout(() => {
        if (pendingDeleteRunId === r.runId) pendingDeleteRunId = "";
      }, 3000);
      return;
    }
    pendingDeleteRunId = "";
    try {
      await invoke("workflow/runs/delete", { runId: r.runId });
      runs = runs.filter((item) => item.runId !== r.runId);
      if (activeRunId === r.runId) {
        activeRunId = "";
        activeRunDetail = null;
        runNodes = [];
        runEdges = [];
        selectedRunNodeId = "";
        if (runs.length > 0) {
          await selectRun(runs[0].runId);
        }
      }
      showToast(t("toastDeletedRun", { id: r.runId }), "ok");
    } catch (err) {
      showToast(t("toastDeleteFailed", { err: String(err?.message || err) }), "error");
    }
  }

  async function startLocalExecution(inputs) {
    runModalOpen = false;
    const savedOk = await saveCurrentWorkflow();
    if (!savedOk || !activeWorkflowId) return;
    showToast(t("toastStartingRun"), "ok");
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
        showToast(t("toastStartedRun", { id: rid }), "ok");
      }
      await pollActiveRuns();
    } catch (e) {
      showToast(t("toastStartFailed", { err: String(e?.message || e) }), "error");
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
      showToast(t("toastConfirmed", { choice }), "ok");
      await pollActiveRuns();
    } catch (e) {
      showToast(String(e?.message || e), "error");
    } finally {
      confirmBusy = false;
    }
  }

  function parseSummarySegments(summary) {
    const text = String(summary || "");
    const re = /\[([^\]]+)\]\((file:\/\/[^)\s]+|[A-Za-z]:\\[^)\s]+\.(?:md|markdown)|\/[^)\s]+\.(?:md|markdown))\)|(file:\/\/[^\s)]+\.(?:md|markdown))/gi;
    const out = [];
    let last = 0;
    let m;
    while ((m = re.exec(text)) !== null) {
      if (m.index > last) {
        out.push({ kind: "text", text: text.slice(last, m.index) });
      }
      if (m[1] && m[2]) {
        out.push({ kind: "md_link", label: m[1], target: m[2] });
      } else if (m[3]) {
        const clean = m[3];
        const parts = clean.split(/[\\/]/);
        out.push({ kind: "md_link", label: parts[parts.length - 1] || clean, target: clean });
      }
      last = m.index + m[0].length;
    }
    if (last < text.length) {
      out.push({ kind: "text", text: text.slice(last) });
    }
    return out;
  }

  async function openMarkdownReport(targetPath) {
    try {
      const res = await invoke("workflow/files/read-markdown", { path: targetPath });
      reportModal = {
        fileName: res?.fileName || "report.md",
        filePath: res?.path || targetPath,
        content: res?.content || "",
      };
    } catch (e) {
      showToast(t("mrOpenError", { err: String(e?.message || e) }), "error");
    }
  }

  async function saveAgySettings(nextSettings) {
    try {
      const res = await invoke("workflow/agy/settings/save", { settings: nextSettings });
      agySettings = res?.settings || {};
      agyDetectedCliPath = res?.detectedCliPath || agyDetectedCliPath;
      showToast(t("agySavedToast"), "ok");
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  async function startAgyExecution(inputs) {
    runModalOpen = false;
    const savedOk = await saveCurrentWorkflow();
    if (!savedOk || !activeWorkflowId) return;
    try {
      const res = await invoke("workflow/agy/start", {
        workflowId: activeWorkflowId,
        inputs,
      });
      const sess = res?.session;
      if (sess) {
        agySessions = [sess, ...agySessions.filter((s) => s.sessionId !== sess.sessionId)];
        activeAgySessionId = sess.sessionId;
        activeAgySession = sess;
        mode = "runs";
        runsDrawerOpen = true;
        showToast(t("agyStartedToast", { id: sess.sessionId }), "ok");
      }
    } catch (e) {
      showToast(t("agyStartFailed", { err: String(e?.message || e) }), "error");
    }
  }

  async function openAgyChat(sessionId) {
    activeAgySessionId = sessionId;
    try {
      const res = await invoke("workflow/agy/get", { sessionId });
      activeAgySession = res?.session || null;
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  async function sendAgyMessage(sessionId, text) {
    agySending = true;
    try {
      const res = await invoke("workflow/agy/send", { sessionId, text });
      if (res?.session) {
        activeAgySession = res.session;
        agySessions = agySessions.map((s) => (s.sessionId === sessionId ? res.session : s));
      }
    } catch (e) {
      showToast(String(e?.message || e), "error");
    } finally {
      agySending = false;
    }
  }

  async function stopAgySession(sessionId) {
    try {
      const res = await invoke("workflow/agy/stop", { sessionId });
      if (res?.session) {
        activeAgySession = res.session;
        agySessions = agySessions.map((s) => (s.sessionId === sessionId ? res.session : s));
      }
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  async function openInBrowser() {
    try {
      const res = await invoke("workflow/ui/open-browser");
      if (res?.opened && res?.url) {
        showToast(t("openBrowserToast", { url: res.url }), "ok");
      } else if (res?.message) {
        showToast(res.message, "ok");
      }
    } catch (e) {
      showToast(String(e?.message || e), "error");
    }
  }

  function getDefaultInputs() {
    const defaults = {};
    for (const [k, meta] of Object.entries(parsedInputSchema || {})) {
      if (meta?.default !== undefined) defaults[k] = meta.default;
    }
    return defaults;
  }

  let agyAttentionCount = $derived(agySessions.filter((s) => s.needsAttention).length);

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
    stopLocaleSync = syncHostLocale();
    try {
      const saved = localStorage.getItem("wf-ui-style");
      applyUiStyle(saved || "classic");
      const rawTb = localStorage.getItem("wf-toolbar-prefs");
      const savedChatW = Number(localStorage.getItem("wf-chat-width-pct"));
      if (Number.isFinite(savedChatW) && savedChatW >= 25 && savedChatW <= 85) {
        chatWidthPct = savedChatW;
      }
      if (rawTb) {
        const parsed = JSON.parse(rawTb);
        if (parsed?.mode === "floating" || parsed?.mode === "ribbon") {
          toolbarMode = parsed.mode;
        }
        if (parsed?.orient === "vertical" || parsed?.orient === "horizontal") {
          floatingOrient = parsed.orient;
        }
        if (typeof parsed?.pos?.x === "number" && typeof parsed?.pos?.y === "number") {
          floatingPos = clampFloatingPos(parsed.pos.x, parsed.pos.y);
        }
      }
    } catch {
      applyUiStyle("classic");
    }
    const onResize = () => {
      if (toolbarMode === "floating") {
        floatingPos = clampFloatingPos(floatingPos.x, floatingPos.y);
      }
    };
    window.addEventListener("resize", onResize);
    refreshAll();
    pollTimer = setInterval(pollActiveRuns, 1000);
    return () => window.removeEventListener("resize", onResize);
  });

  // When the Agy chat modal is open, poll that active session faster (350ms) for live streaming echo.
  $effect(() => {
    const sid = activeAgySessionId;
    if (!sid) return;
    let cancelled = false;
    const fastTimer = setInterval(async () => {
      if (cancelled) return;
      try {
        const sRes = await invoke("workflow/agy/get", { sessionId: sid });
        if (!cancelled && sRes?.session) {
          activeAgySession = sRes.session;
          agySessions = agySessions.map((s) => (s.sessionId === sid ? sRes.session : s));
        }
      } catch {
        // ignore transient poll errors
      }
    }, 350);
    return () => {
      cancelled = true;
      clearInterval(fastTimer);
    };
  });

  onDestroy(() => {
    stopLocaleSync();
    clearInterval(pollTimer);
  });
</script>

<svelte:window onclick={() => (styleMenuOpen = false)} />
<input
  bind:this={importInputEl}
  type="file"
  accept=".json,application/json"
  style="display: none;"
  onchange={handleImportFile}
/>

<div class="shell">
  <header
    bind:this={headerEl}
    class="ribbon-shell"
    class:is-floating={toolbarMode === "floating"}
    class:is-vertical={toolbarMode === "floating" && floatingOrient === "vertical"}
    style={toolbarMode === "floating" ? `left: ${floatingPos.x}px; top: ${floatingPos.y}px;` : ""}
  >
    {#if toolbarMode === "floating"}
      <button
        type="button"
        class="tb-drag-handle"
        title={t("tbDragTip")}
        aria-label={t("tbDragTip")}
        onpointerdown={startToolbarDrag}
        onpointermove={moveToolbarDrag}
        onpointerup={endToolbarDrag}
        onpointercancel={endToolbarDrag}
      >
        <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor">
          <circle cx="9" cy="6" r="1.8"/><circle cx="15" cy="6" r="1.8"/>
          <circle cx="9" cy="12" r="1.8"/><circle cx="15" cy="12" r="1.8"/>
          <circle cx="9" cy="18" r="1.8"/><circle cx="15" cy="18" r="1.8"/>
        </svg>
      </button>
    {/if}
    <!-- Left: Tabs + active workflow pill -->
    <div class="ribbon-left">
      <div class="ribbon-tabs">
        <button class="ribbon-tab" class:active={mode === "editor"} onclick={() => { mode = "editor"; wfDrawerOpen = true; }} title={t("tabEditor")}>
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="6" height="6" rx="1"/><rect x="15" y="3" width="6" height="6" rx="1"/><rect x="9" y="15" width="6" height="6" rx="1"/><path d="M6 9v3a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V9"/><path d="M12 13v2"/></svg>
          <span>{t("tabEditor")}</span>
        </button>
        <button class="ribbon-tab" class:active={mode === "runs"} onclick={() => { mode = "runs"; runsDrawerOpen = true; pollActiveRuns(); }} title={t("tabRuns")}>
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="22 12 18 12 15 21 9 3 6 12 2 12"/></svg>
          <span>{t("tabRuns")}</span>
          {#if agyAttentionCount > 0}
            <span class="attention-badge">{t("agyBadgeWaiting", { count: agyAttentionCount })}</span>
          {:else if runs.some((r) => r.status === "running") || agySessions.some((s) => s.status === "running")}
            <span class="live-badge">{t("liveRunning")}</span>
          {/if}
        </button>
      </div>
      {#if mode === "editor" && wfName}
        <div class="wf-title-pill" title={activeWorkflowId || t("unsavedWf")}>
          <span class="wf-dot" class:pub={wfPublished}></span>
          <span class="wf-title-text">{wfName}</span>
        </div>
      {/if}
    </div>

    <!-- Right: Excel-style Ribbon Groups aligned with tab area -->
    <div class="ribbon-bar">
      {#if mode === "editor"}
        <!-- Group: File -->
        <div class="ribbon-group">
          <div class="ribbon-group-body">
            <button type="button" class="rb-btn-lg tone-new" onclick={createNewWorkflow} title={t("newWfTip")}>
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="12" y1="18" x2="12" y2="12"/><line x1="9" y1="15" x2="15" y2="15"/></svg>
              <span>{t("rbNew")}</span>
            </button>
            <button type="button" class="rb-btn-lg tone-save" onclick={saveCurrentWorkflow} title={t("saveWfTip")}>
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/></svg>
              <span>{t("rbSave")}</span>
            </button>
            <div class="rb-stack">
              <button type="button" class="rb-btn-sm" onclick={exportCurrentWorkflow} title={t("exportWfTip")}>
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
                <span>{t("rbExport")}</span>
              </button>
              <button type="button" class="rb-btn-sm" onclick={triggerImportWorkflow} title={t("importWfTip")}>
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>
                <span>{t("rbImport")}</span>
              </button>
            </div>
          </div>
          <div class="ribbon-group-label">{t("rbGroupFile")}</div>
        </div>

        <span class="ribbon-sep"></span>

        <!-- Group: Design -->
        <div class="ribbon-group">
          <div class="ribbon-group-body">
            <button
              type="button"
              class="rb-btn-lg tone-node"
              class:active={rightPanel === "picker"}
              onclick={() => { pendingSource = null; rightPanel = rightPanel === "picker" ? "none" : "picker"; }}
              title={t("addNodeTip")}
            >
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="12" height="12" rx="3"/><path d="M19 14v6"/><path d="M16 17h6"/></svg>
              <span>{t("rbAddNode")}</span>
            </button>
            <button
              type="button"
              class="rb-btn-lg tone-settings"
              class:active={rightPanel === "workflow"}
              onclick={() => (rightPanel = rightPanel === "workflow" ? "none" : "workflow")}
              title={t("wfSettingsTip")}
            >
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="6" x2="20" y2="6"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="18" x2="20" y2="18"/><circle cx="9" cy="6" r="2" fill="var(--wf-topbar)"/><circle cx="15" cy="12" r="2" fill="var(--wf-topbar)"/><circle cx="10" cy="18" r="2" fill="var(--wf-topbar)"/></svg>
              <span>{t("rbSettings")}</span>
            </button>
          </div>
          <div class="ribbon-group-label">{t("rbGroupDesign")}</div>
        </div>

        <span class="ribbon-sep"></span>

        <!-- Group: AI & Agent -->
        <div class="ribbon-group">
          <div class="ribbon-group-body">
            <button
              type="button"
              class="rb-btn-lg tone-ai"
              class:active={globalPromptModalOpen}
              onclick={() => (globalPromptModalOpen = true)}
              title={t("globalPromptTip")}
            >
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><path d="m9 12 2 2 4-4"/></svg>
              <span>{t("rbGlobalPrompt")}</span>
              {#if globalGuidelinesIsCustom}
                <span class="rb-dot"></span>
              {/if}
            </button>
            <div class="rb-stack">
              <button type="button" class="rb-btn-sm tone-ai" onclick={copyAiExecutionPrompt} title={t("copyPromptTip")}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3-1.912 5.813a2 2 0 0 1-1.275 1.275L3 12l5.813 1.912a2 2 0 0 1 1.275 1.275L12 21l1.912-5.813a2 2 0 0 1 1.275-1.275L21 12l-5.813-1.912a2 2 0 0 1-1.275-1.275L12 3Z"/></svg>
                <span>{t("rbCopyPrompt")}</span>
              </button>
              <button type="button" class="rb-btn-sm tone-agy" class:active={agySettingsOpen} onclick={() => (agySettingsOpen = true)} title={t("agySettingsTip")}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>
                <span>{t("rbAgyEnv")}</span>
              </button>
            </div>
          </div>
          <div class="ribbon-group-label">{t("rbGroupAi")}</div>
        </div>

        <span class="ribbon-sep"></span>

        <!-- Group: Publish -->
        <div class="ribbon-group">
          <div class="ribbon-group-body">
            <button
              type="button"
              class="rb-btn-lg"
              class:active-mcp={wfPublished}
              onclick={() => (wfPublished = !wfPublished)}
              title={wfPublished ? t("mcpOnTip") : t("mcpOffTip")}
            >
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>
              <span>{t("rbMcp")}</span>
              {#if wfPublished}
                <span class="rb-dot"></span>
              {/if}
            </button>
          </div>
          <div class="ribbon-group-label">{t("rbGroupPublish")}</div>
        </div>

        <span class="ribbon-sep"></span>

        <!-- Group: Run (direct 1-click Local & Agy buttons) -->
        <div class="ribbon-group">
          <div class="ribbon-group-body">
            <button type="button" class="rb-btn-lg run-local" onclick={() => startLocalExecution(getDefaultInputs())} title={t("rimStart")}>
              <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="6 4 20 12 6 20 6 4"/></svg>
              <span>{t("rbRunLocal")}</span>
            </button>
            <button type="button" class="rb-btn-lg run-cta" onclick={() => startAgyExecution(getDefaultInputs())} title={t("agyStartBtn")}>
              <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>
              <span>{t("rbRunAgy")}</span>
            </button>
            <button type="button" class="rb-btn-lg tone-settings rb-mini" onclick={() => (runModalOpen = true)} title={t("runWfTip")}>
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.77 1.02 1.42 1.15H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>
              <span>{t("rbRunParams")}</span>
            </button>
          </div>
          <div class="ribbon-group-label">{t("rbGroupRun")}</div>
        </div>
      {:else}
        <!-- Monitor Ribbon -->
        <div class="ribbon-group">
          <div class="ribbon-group-body">
            <button type="button" class="rb-btn-lg tone-new" onclick={pollActiveRuns} title={t("refreshRunsTip")}>
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polyline points="23 4 23 10 17 10"/><polyline points="1 20 1 14 7 14"/><path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/></svg>
              <span>{t("rbRefresh")}</span>
            </button>
            {#if activeRunDetail?.run?.status === "running"}
              <button type="button" class="rb-btn-lg tone-danger" onclick={terminateActiveRun} title={t("stopRunTip")}>
                <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor" stroke="none"><rect x="6" y="6" width="12" height="12" rx="2"/></svg>
                <span>{t("rbStop")}</span>
              </button>
            {/if}
          </div>
          <div class="ribbon-group-label">{t("rbGroupMonitor")}</div>
        </div>

        <span class="ribbon-sep"></span>

        <div class="ribbon-group">
          <div class="ribbon-group-body">
            <button type="button" class="rb-btn-lg tone-agy" class:active={agySettingsOpen} onclick={() => (agySettingsOpen = true)} title={t("agySettingsTip")}>
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>
              <span>{t("rbAgyEnv")}</span>
            </button>
            <button type="button" class="rb-btn-lg tone-ai" class:active={globalPromptModalOpen} onclick={() => (globalPromptModalOpen = true)} title={t("globalPromptTip")}>
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><path d="m9 12 2 2 4-4"/></svg>
              <span>{t("rbGlobalPrompt")}</span>
            </button>
          </div>
          <div class="ribbon-group-label">{t("rbGroupEnv")}</div>
        </div>
      {/if}
    </div>

    <!-- Far right: Collapsed More Menu (Style & Toolbar Layout) -->
    <div class="ribbon-style-wrap">
      <button
        type="button"
        class="rb-btn-lg tone-settings rb-mini"
        class:active={styleMenuOpen}
        onclick={(e) => {
          e.stopPropagation();
          styleMenuOpen = !styleMenuOpen;
        }}
        title={t("rbMoreTip")}
        aria-label={t("rbMoreTip")}
      >
        <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
          <circle cx="5" cy="12" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="19" cy="12" r="2"/>
        </svg>
      </button>

      {#if styleMenuOpen}
        <div
          class="style-popover"
          role="menu"
          tabindex="-1"
          onclick={(e) => e.stopPropagation()}
          onkeydown={(e) => { if (e.key === "Escape") styleMenuOpen = false; }}
        >
          <div class="popover-section-label">{t("menuLayoutSection")}</div>
          <div class="popover-layout-row">
            <button type="button" class="popover-pill" onclick={toggleToolbarMode}>
              {#if toolbarMode === "ribbon"}
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="8" width="16" height="8" rx="3"/><path d="M9 12h6"/><path d="M12 3v3"/><path d="m9 5 3-2 3 2"/></svg>
                <span>{t("tbFloat")}</span>
              {:else}
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="6" rx="2"/><path d="M12 21v-8"/><path d="m9 16 3-3 3 3"/></svg>
                <span>{t("tbDock")}</span>
              {/if}
            </button>
            {#if toolbarMode === "floating"}
              <button type="button" class="popover-pill" onclick={toggleFloatingOrient}>
                {#if floatingOrient === "horizontal"}
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="8" y="3" width="8" height="18" rx="2"/><line x1="8" y1="9" x2="16" y2="9"/><line x1="8" y1="15" x2="16" y2="15"/></svg>
                  <span>{t("tbVert")}</span>
                {:else}
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="8" width="18" height="8" rx="2"/><line x1="9" y1="8" x2="9" y2="16"/><line x1="15" y1="8" x2="15" y2="16"/></svg>
                  <span>{t("tbHoriz")}</span>
                {/if}
              </button>
            {/if}
          </div>

          <div class="popover-layout-row">
            <button
              type="button"
              class="popover-pill"
              onclick={() => {
                styleMenuOpen = false;
                openInBrowser();
              }}
              title={t("openBrowserTip")}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/></svg>
              <span>{t("rbOpenBrowser")}</span>
            </button>
          </div>

          <div class="popover-sep"></div>
          <div class="popover-section-label">{t("menuStyleSection")}</div>
          {#each STYLE_OPTIONS as opt}
            <button
              type="button"
              class="style-opt"
              class:active={uiStyle === opt.id}
              onclick={() => selectUiStyle(opt.id)}
            >
              <span class="style-swatch" style:background={opt.swatch}></span>
              <span class="style-meta">
                <span class="style-name">{t(opt.labelKey)}</span>
                <span class="style-desc">{t(opt.descKey)}</span>
              </span>
              {#if uiStyle === opt.id}
                <span class="style-check">✓</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>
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
            wfDrawerOpen = false;
          }}
        >
          <Background />
          <Controls />
          <MiniMap />
          <FlowViewportSync fitKey={editorFitKey} nodeCount={nodes.length} />
        </SvelteFlow>

        <aside class="left-drawer" class:collapsed={!wfDrawerOpen} aria-label={t("wfListTitle", { count: workflows.length })}>
          <div class="left-drawer-head">
            <span class="left-drawer-title">{t("wfListTitle", { count: workflows.length })}</span>
            <button
              class="icon-btn sm"
              onclick={() => (wfDrawerOpen = false)}
              title={t("collapseWfList")}
              aria-label={t("collapseWfList")}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 18 9 12 15 6"/></svg>
            </button>
          </div>
          <input
            class="left-search"
            type="text"
            placeholder={t("searchWfPlaceholder")}
            bind:value={wfSearch}
          />
          <div class="left-list">
            {#each filteredWorkflows as wf}
              <div
                class="wf-card"
                class:selected={wf.id === activeWorkflowId}
                role="button"
                tabindex="0"
                onclick={() => loadWorkflowIntoEditor(wf)}
                onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); loadWorkflowIntoEditor(wf); } }}
              >
                <div class="wf-card-top">
                  <span class="wf-card-name">{wf.name}</span>
                  <div class="wf-card-right">
                    <span class="wf-ver">v{wf.version}</span>
                    <button
                      type="button"
                      class="card-del-btn"
                      class:armed={pendingDeleteWfId === wf.id}
                      onclick={(e) => deleteWorkflowItem(wf, e)}
                      title={pendingDeleteWfId === wf.id ? t("deleteWfConfirmTitle") : t("deleteWfTitle")}
                      aria-label={t("deleteWfTitle")}
                    >
                      {#if pendingDeleteWfId === wf.id}
                        {t("deleteConfirm")}
                      {:else}
                        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/></svg>
                      {/if}
                    </button>
                  </div>
                </div>
                {#if wf.description}
                  <div class="wf-card-desc">{wf.description}</div>
                {/if}
                <div class="wf-card-meta">
                  <span class="wf-tag" class:pub={wf.published}>{wf.published ? t("tagMcp") : t("tagPrivate")}</span>
                  <span class="wf-id">{wf.id}</span>
                </div>
              </div>
            {:else}
              <div class="muted" style="padding: 8px 4px;">{t("emptyWfList")}</div>
            {/each}
          </div>
        </aside>

        {#if !wfDrawerOpen}
          <button
            class="left-grabber"
            onclick={() => (wfDrawerOpen = true)}
            title={t("expandWfList")}
            aria-label={t("expandWfList")}
          >
            <span class="grabber-dots">⋮</span>
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 18 15 12 9 6"/></svg>
          </button>
        {/if}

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
              <strong>{t("wfSettingsTitle")}</strong>
              <button class="close-btn" onclick={() => (rightPanel = "none")}>×</button>
            </div>
            <label class="field">
              <span>{t("wfNameLabel")}</span>
              <input type="text" bind:value={wfName} />
            </label>
            <label class="field">
              <span>{t("wfDescLabel")}</span>
              <textarea rows="3" bind:value={wfDesc}></textarea>
            </label>
            <label class="field">
              <span>{t("wfSchemaLabel")}</span>
              <textarea rows="6" class="mono" bind:value={wfInputSchemaText}></textarea>
            </label>
            <label class="field">
              <span>{t("wfAgentPromptLabel")}</span>
              <textarea
                rows="3"
                placeholder={t("wfAgentPromptPlaceholder")}
                bind:value={wfAgentPrompt}
              ></textarea>
            </label>
            <button class="btn" onclick={copyAiExecutionPrompt}>{t("copyFullPromptBtn")}</button>
          {/if}
          </aside>
        {/if}
      </main>
    </div>
  {:else}
    <div class="runs-layout" class:has-chat={Boolean(activeAgySession)} class:drawer-open={runsDrawerOpen}>
      <main class="canvas-wrap">
        {#if !activeAgySession}
          <SvelteFlow
            nodes={runNodes}
            edges={runEdges}
            {nodeTypes}
            colorMode="system"
            fitView
            nodesDraggable={false}
            nodesConnectable={false}
            onnodeclick={({ node }) => (selectedRunNodeId = node.id)}
            onpaneclick={() => (runsDrawerOpen = false)}
          >
            <Background />
            <Controls />
            <FlowViewportSync fitKey={runsFitKey} nodeCount={runNodes.length} />
          </SvelteFlow>
        {/if}

        <aside class="left-drawer" class:collapsed={!runsDrawerOpen} aria-label={t("runsListTitle", { count: runs.length })}>
          <div class="left-drawer-head">
            <span class="left-drawer-title">{t("runsListTitle", { count: runs.length })}</span>
            <button
              class="icon-btn sm"
              onclick={() => (runsDrawerOpen = false)}
              title={t("collapseRunsList")}
              aria-label={t("collapseRunsList")}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 18 9 12 15 6"/></svg>
            </button>
          </div>
          <div class="left-list">
            {#if agySessions.length > 0}
              <div class="drawer-subhead">{t("agyTasksSection", { count: agySessions.length })}</div>
              {#each agySessions as sess (sess.sessionId)}
                <button
                  type="button"
                  class="agy-task-card"
                  class:attention={sess.needsAttention}
                  class:selected={sess.sessionId === activeAgySessionId}
                  onclick={() => openAgyChat(sess.sessionId)}
                >
                  <div class="run-top">
                    <span class="run-name">{sess.workflowName}</span>
                    {#if sess.needsAttention}
                      <span class="task-badge attention">{t("agyNeedHumanBadge")}</span>
                    {:else}
                      <span class="run-status {sess.status}">{sess.status}</span>
                    {/if}
                  </div>
                  {#if sess.lastMessagePreview}
                    <div class="agy-preview">{sess.lastMessagePreview}</div>
                  {/if}
                  <div class="run-sub">{sess.sessionId} · {new Date(sess.updatedAt).toLocaleTimeString()}</div>
                </button>
              {/each}
              <div class="settings-sep" style="margin: 6px 0;"></div>
            {/if}
            {#each runs as r}
              <div
                class="run-item"
                class:selected={r.runId === activeRunId}
                role="button"
                tabindex="0"
                onclick={() => {
                  activeAgySessionId = "";
                  activeAgySession = null;
                  selectRun(r.runId);
                }}
                onkeydown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    activeAgySessionId = "";
                    activeAgySession = null;
                    selectRun(r.runId);
                  }
                }}
              >
                <div class="run-top">
                  <span class="run-name">{r.workflowName}</span>
                  <div class="wf-card-right">
                    <span class="run-status {r.status}">{r.status}</span>
                    <button
                      type="button"
                      class="card-del-btn"
                      class:armed={pendingDeleteRunId === r.runId}
                      onclick={(e) => deleteRunItem(r, e)}
                      title={pendingDeleteRunId === r.runId ? t("deleteWfConfirmTitle") : t("deleteRunTitle")}
                      aria-label={t("deleteRunTitle")}
                    >
                      {#if pendingDeleteRunId === r.runId}
                        {t("deleteConfirm")}
                      {:else}
                        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/></svg>
                      {/if}
                    </button>
                  </div>
                </div>
                <div class="run-sub">{r.runId} · {new Date(r.startedAt).toLocaleString()}</div>
              </div>
            {:else}
              <div class="muted" style="padding: 8px 4px;">{t("emptyRunsList")}</div>
            {/each}
          </div>
        </aside>

        {#if !runsDrawerOpen}
          <button
            class="left-grabber"
            onclick={() => (runsDrawerOpen = true)}
            title={t("expandRunsList")}
            aria-label={t("expandRunsList")}
          >
            <span class="grabber-dots">⋮</span>
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 18 15 12 9 6"/></svg>
          </button>
        {/if}

        {#if waitingConfirmStep}
          <HumanConfirmBar
            step={waitingConfirmStep}
            busy={confirmBusy}
            onConfirm={submitHumanConfirm}
          />
        {/if}
      </main>

      {#if activeAgySession}
        <aside class="right-drawer chat-drawer" style="width: {chatWidthPct}%;">
          <div
            class="chat-resizer"
            role="separator"
            aria-orientation="vertical"
            aria-label="调整会话窗口宽度"
            title="按住左右拖拽调整宽度"
            tabindex="0"
            onpointerdown={startChatResize}
            onpointermove={moveChatResize}
            onpointerup={endChatResize}
            onpointercancel={endChatResize}
          >
            <span class="chat-resizer-grip"></span>
          </div>
          <AgyChatModal
            docked={true}
            session={activeAgySession}
            sending={agySending}
            onSend={sendAgyMessage}
            onStop={stopAgySession}
            onSuggestUi={(payload) => invoke("workflow/agy/suggest-ui", payload)}
            onClose={() => {
              activeAgySessionId = "";
              activeAgySession = null;
            }}
          />
        </aside>
      {:else}
        <aside class="right-drawer">
        {#if activeRunDetail}
          <div class="insp-head"><strong>{t("runDetailTitle")}</strong></div>
          <div class="meta-box">
            <div><strong>{t("runIdLabel")}</strong><code>{activeRunDetail.run.runId}</code></div>
            <div><strong>{t("statusLabel")}</strong>{activeRunDetail.run.status}</div>
            {#if activeRunDetail.run.summary}
              <div class="summary-block">
                <strong>{t("summaryLabel")}</strong>
                <span class="summary-text">
                  {#each parseSummarySegments(activeRunDetail.run.summary) as seg}
                    {#if seg.kind === "md_link"}
                      <button
                        type="button"
                        class="md-link-btn"
                        onclick={() => openMarkdownReport(seg.target)}
                        title={seg.target}
                      >
                        📄 {seg.label}
                      </button>
                    {:else}
                      {seg.text}
                    {/if}
                  {/each}
                </span>
              </div>
            {/if}
          </div>
          {#if selectedRunStep}
            <div class="insp-head" style="margin-top: 10px;"><strong>{t("nodeLabel", { id: selectedRunStep.nodeId })}</strong></div>
            <div class="meta-box">
              <div><strong>{t("statusLabel")}</strong>{selectedRunStep.status}</div>
              {#if selectedRunStep.inputSummary}
                <div class="io-label">{t("inputLabel")}</div>
                <pre class="io-pre">{selectedRunStep.inputSummary}</pre>
              {/if}
              {#if selectedRunStep.outputSummary}
                <div class="io-label">{t("outputLabel")}</div>
                <pre class="io-pre">{selectedRunStep.outputSummary}</pre>
              {/if}
              {#if selectedRunStep.errorMessage}
                <div class="io-label err">{t("errorLabel")}</div>
                <pre class="io-pre err">{selectedRunStep.errorMessage}</pre>
              {/if}
            </div>
          {:else}
            <div class="muted" style="margin-top: 12px;">{t("clickNodeHint")}</div>
          {/if}
        {:else}
          <div class="muted">{t("noRunsHint")}</div>
        {/if}
      </aside>
      {/if}
    </div>
  {/if}

  {#if runModalOpen}
    <RunInputModal
      workflowName={wfName}
      inputSchema={parsedInputSchema}
      onClose={() => (runModalOpen = false)}
      onStart={startLocalExecution}
      onStartAgy={startAgyExecution}
      onSuggestUi={(payload) => invoke("workflow/agy/suggest-ui", payload)}
    />
  {/if}

  {#if agySettingsOpen}
    <AgySettingsModal
      settings={agySettings}
      detectedCliPath={agyDetectedCliPath}
      onSave={saveAgySettings}
      onClose={() => (agySettingsOpen = false)}
    />
  {/if}

  {#if globalPromptModalOpen}
    <GlobalPromptModal
      value={globalAgentGuidelines}
      isCustom={globalGuidelinesIsCustom}
      onSave={saveGlobalGuidelines}
      onReset={resetGlobalGuidelines}
      onClose={() => (globalPromptModalOpen = false)}
    />
  {/if}

  {#if reportModal}
    <MarkdownReportModal
      fileName={reportModal.fileName}
      filePath={reportModal.filePath}
      content={reportModal.content}
      onClose={() => (reportModal = null)}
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
  /* Default / Liquid Glass (iOS 26 style) */
  :global(:root),
  :global(:root[data-wf-style="glass"]) {
    color-scheme: light dark;
    --wf-bg: #0c0f16;
    --wf-topbar: rgba(22, 27, 38, 0.62);
    --wf-panel: rgba(21, 26, 36, 0.58);
    --wf-canvas: #0b0e15;
    --wf-canvas-bg:
      radial-gradient(circle at 14% 18%, rgba(56, 189, 248, 0.14), transparent 42%),
      radial-gradient(circle at 86% 24%, rgba(167, 139, 250, 0.13), transparent 44%),
      radial-gradient(circle at 52% 88%, rgba(16, 185, 129, 0.1), transparent 46%),
      #0b0e15;
    --wf-card: rgba(255, 255, 255, 0.07);
    --wf-item: rgba(255, 255, 255, 0.055);
    --wf-border: rgba(255, 255, 255, 0.11);
    --wf-border-strong: rgba(255, 255, 255, 0.2);
    --wf-text: #f1f5f9;
    --wf-text-muted: #d1d5db;
    --wf-muted: #94a3b8;
    --wf-active-tab: rgba(255, 255, 255, 0.13);
    --wf-glass-bg: rgba(24, 29, 41, 0.56);
    --wf-glass-modal: rgba(20, 25, 36, 0.72);
    --wf-glass-card: rgba(255, 255, 255, 0.068);
    --wf-glass-card-hover: rgba(255, 255, 255, 0.12);
    --wf-glass-border: rgba(255, 255, 255, 0.16);
    --wf-glass-border-strong: rgba(255, 255, 255, 0.26);
    --wf-glass-specular: inset 0 1px 0 rgba(255, 255, 255, 0.26), inset 0 -1px 0 rgba(255, 255, 255, 0.04);
    --wf-glass-shadow: 0 16px 42px rgba(0, 0, 0, 0.44), 0 2px 10px rgba(0, 0, 0, 0.26);
    --wf-glass-shadow-sm: 0 8px 22px rgba(0, 0, 0, 0.28);
    --wf-glass-blur: blur(24px) saturate(185%);
    --wf-glass-blur-sm: blur(14px) saturate(165%);
    --wf-glass-backdrop: rgba(4, 7, 14, 0.42);
    --wf-radius-panel: 20px;
    --wf-radius-card: 14px;
    --wf-radius-modal: 22px;
  }

  /* Classic (solid flat previous theme) */
  :global(:root[data-wf-style="classic"]) {
    --wf-bg: #11141a;
    --wf-topbar: #161a22;
    --wf-panel: #151921;
    --wf-canvas: #0f1218;
    --wf-canvas-bg: #0f1218;
    --wf-card: #1e222a;
    --wf-item: #1c212b;
    --wf-border: #2a303c;
    --wf-border-strong: #374151;
    --wf-text: #e5e7eb;
    --wf-text-muted: #d1d5db;
    --wf-muted: #9ca3af;
    --wf-active-tab: #232936;
    --wf-glass-bg: #151921;
    --wf-glass-modal: #161a22;
    --wf-glass-card: #1c212b;
    --wf-glass-card-hover: #232936;
    --wf-glass-border: #2a303c;
    --wf-glass-border-strong: #374151;
    --wf-glass-specular: none;
    --wf-glass-shadow: 0 12px 32px rgba(0, 0, 0, 0.34);
    --wf-glass-shadow-sm: 0 2px 10px rgba(0, 0, 0, 0.2);
    --wf-glass-blur: none;
    --wf-glass-blur-sm: none;
    --wf-glass-backdrop: rgba(0, 0, 0, 0.56);
    --wf-radius-panel: 12px;
    --wf-radius-card: 8px;
    --wf-radius-modal: 14px;
  }

  /* Aurora (violet/cyan neon glow style) */
  :global(:root[data-wf-style="aurora"]) {
    --wf-bg: #0a0b1a;
    --wf-topbar: rgba(16, 17, 40, 0.72);
    --wf-panel: rgba(15, 16, 36, 0.68);
    --wf-canvas: #090a18;
    --wf-canvas-bg:
      radial-gradient(circle at 12% 14%, rgba(139, 92, 246, 0.24), transparent 40%),
      radial-gradient(circle at 88% 20%, rgba(6, 182, 212, 0.2), transparent 42%),
      radial-gradient(circle at 50% 92%, rgba(236, 72, 153, 0.14), transparent 44%),
      #090a18;
    --wf-card: rgba(124, 58, 237, 0.11);
    --wf-item: rgba(15, 23, 42, 0.55);
    --wf-border: rgba(139, 92, 246, 0.24);
    --wf-border-strong: rgba(34, 211, 238, 0.38);
    --wf-text: #f3f4ff;
    --wf-text-muted: #c7d2fe;
    --wf-muted: #94a3c8;
    --wf-active-tab: rgba(124, 58, 237, 0.24);
    --wf-glass-bg: rgba(15, 17, 38, 0.62);
    --wf-glass-modal: rgba(13, 15, 34, 0.78);
    --wf-glass-card: rgba(139, 92, 246, 0.09);
    --wf-glass-card-hover: rgba(34, 211, 238, 0.14);
    --wf-glass-border: rgba(139, 92, 246, 0.32);
    --wf-glass-border-strong: rgba(34, 211, 238, 0.52);
    --wf-glass-specular: inset 0 1px 0 rgba(196, 181, 253, 0.38), 0 0 18px rgba(124, 58, 237, 0.14);
    --wf-glass-shadow: 0 18px 46px rgba(4, 6, 22, 0.62), 0 0 28px rgba(6, 182, 212, 0.1);
    --wf-glass-shadow-sm: 0 8px 24px rgba(4, 6, 22, 0.42);
    --wf-glass-blur: blur(22px) saturate(190%);
    --wf-glass-blur-sm: blur(12px) saturate(170%);
    --wf-glass-backdrop: rgba(5, 4, 18, 0.52);
    --wf-radius-panel: 16px;
    --wf-radius-card: 11px;
    --wf-radius-modal: 18px;
  }

  /* Minimal Paper (warm calm editorial matte style) */
  :global(:root[data-wf-style="paper"]) {
    --wf-bg: #1c1b19;
    --wf-topbar: #24221f;
    --wf-panel: #22201d;
    --wf-canvas: #191816;
    --wf-canvas-bg: #191816;
    --wf-card: #292622;
    --wf-item: #272420;
    --wf-border: #3a3630;
    --wf-border-strong: #4e483f;
    --wf-text: #f3eee4;
    --wf-text-muted: #d6cec0;
    --wf-muted: #9e9586;
    --wf-active-tab: #332f2a;
    --wf-glass-bg: #22201d;
    --wf-glass-modal: #24221f;
    --wf-glass-card: #2a2723;
    --wf-glass-card-hover: #35312c;
    --wf-glass-border: #3a3630;
    --wf-glass-border-strong: #4e483f;
    --wf-glass-specular: none;
    --wf-glass-shadow: 0 10px 26px rgba(0, 0, 0, 0.28);
    --wf-glass-shadow-sm: 0 4px 12px rgba(0, 0, 0, 0.18);
    --wf-glass-blur: none;
    --wf-glass-blur-sm: none;
    --wf-glass-backdrop: rgba(18, 16, 14, 0.56);
    --wf-radius-panel: 10px;
    --wf-radius-card: 7px;
    --wf-radius-modal: 12px;
  }

  @media (prefers-color-scheme: light) {
    :global(:root),
    :global(:root[data-wf-style="glass"]) {
      --wf-bg: #eef2f8;
      --wf-topbar: rgba(255, 255, 255, 0.64);
      --wf-panel: rgba(255, 255, 255, 0.58);
      --wf-canvas: #edf2f8;
      --wf-canvas-bg:
        radial-gradient(circle at 14% 18%, rgba(56, 189, 248, 0.16), transparent 42%),
        radial-gradient(circle at 86% 24%, rgba(167, 139, 250, 0.14), transparent 44%),
        radial-gradient(circle at 52% 88%, rgba(16, 185, 129, 0.11), transparent 46%),
        #edf2f8;
      --wf-card: rgba(255, 255, 255, 0.68);
      --wf-item: rgba(255, 255, 255, 0.58);
      --wf-border: rgba(15, 23, 42, 0.1);
      --wf-border-strong: rgba(15, 23, 42, 0.16);
      --wf-text: #0f172a;
      --wf-text-muted: #334155;
      --wf-muted: #64748b;
      --wf-active-tab: rgba(255, 255, 255, 0.78);
      --wf-glass-bg: rgba(255, 255, 255, 0.62);
      --wf-glass-modal: rgba(255, 255, 255, 0.78);
      --wf-glass-card: rgba(255, 255, 255, 0.56);
      --wf-glass-card-hover: rgba(255, 255, 255, 0.84);
      --wf-glass-border: rgba(255, 255, 255, 0.78);
      --wf-glass-border-strong: rgba(15, 23, 42, 0.14);
      --wf-glass-specular: inset 0 1.5px 0 rgba(255, 255, 255, 0.94), inset 0 -1px 0 rgba(15, 23, 42, 0.05);
      --wf-glass-shadow: 0 16px 42px rgba(15, 23, 42, 0.13), 0 2px 10px rgba(15, 23, 42, 0.06);
      --wf-glass-shadow-sm: 0 8px 22px rgba(15, 23, 42, 0.09);
      --wf-glass-backdrop: rgba(15, 23, 42, 0.22);
    }

    :global(:root[data-wf-style="classic"]) {
      --wf-bg: #f4f6f9;
      --wf-topbar: #ffffff;
      --wf-panel: #f8fafc;
      --wf-canvas: #f8fafc;
      --wf-canvas-bg: #f8fafc;
      --wf-card: #ffffff;
      --wf-item: #ffffff;
      --wf-border: #e2e8f0;
      --wf-border-strong: #cbd5e1;
      --wf-text: #0f172a;
      --wf-text-muted: #334155;
      --wf-muted: #64748b;
      --wf-active-tab: #e2e8f0;
      --wf-glass-bg: #f8fafc;
      --wf-glass-modal: #ffffff;
      --wf-glass-card: #ffffff;
      --wf-glass-card-hover: #e2e8f0;
      --wf-glass-border: #e2e8f0;
      --wf-glass-border-strong: #cbd5e1;
      --wf-glass-specular: none;
      --wf-glass-shadow: 0 12px 28px rgba(15, 23, 42, 0.12);
      --wf-glass-shadow-sm: 0 2px 10px rgba(15, 23, 42, 0.06);
      --wf-glass-backdrop: rgba(15, 23, 42, 0.35);
    }

    :global(:root[data-wf-style="aurora"]) {
      --wf-bg: #f2f4ff;
      --wf-topbar: rgba(255, 255, 255, 0.72);
      --wf-panel: rgba(248, 249, 255, 0.68);
      --wf-canvas: #f2f4ff;
      --wf-canvas-bg:
        radial-gradient(circle at 12% 14%, rgba(139, 92, 246, 0.2), transparent 40%),
        radial-gradient(circle at 88% 20%, rgba(6, 182, 212, 0.18), transparent 42%),
        radial-gradient(circle at 50% 92%, rgba(236, 72, 153, 0.12), transparent 44%),
        #f2f4ff;
      --wf-card: rgba(255, 255, 255, 0.66);
      --wf-item: rgba(255, 255, 255, 0.6);
      --wf-border: rgba(124, 58, 237, 0.18);
      --wf-border-strong: rgba(8, 145, 178, 0.28);
      --wf-text: #1e1b4b;
      --wf-text-muted: #3730a3;
      --wf-muted: #64748b;
      --wf-active-tab: rgba(139, 92, 246, 0.14);
      --wf-glass-bg: rgba(255, 255, 255, 0.64);
      --wf-glass-modal: rgba(255, 255, 255, 0.8);
      --wf-glass-card: rgba(255, 255, 255, 0.62);
      --wf-glass-card-hover: rgba(236, 254, 255, 0.82);
      --wf-glass-border: rgba(139, 92, 246, 0.24);
      --wf-glass-border-strong: rgba(8, 145, 178, 0.36);
      --wf-glass-specular: inset 0 1px 0 rgba(255, 255, 255, 0.94), 0 0 16px rgba(124, 58, 237, 0.08);
      --wf-glass-shadow: 0 16px 40px rgba(49, 46, 129, 0.13);
      --wf-glass-shadow-sm: 0 6px 20px rgba(49, 46, 129, 0.08);
      --wf-glass-backdrop: rgba(30, 27, 75, 0.24);
    }

    :global(:root[data-wf-style="paper"]) {
      --wf-bg: #f6f3ed;
      --wf-topbar: #fbf9f5;
      --wf-panel: #f4f0e8;
      --wf-canvas: #f2eee6;
      --wf-canvas-bg: #f2eee6;
      --wf-card: #fffdf9;
      --wf-item: #fffdf9;
      --wf-border: #dfd8ca;
      --wf-border-strong: #c9bfad;
      --wf-text: #2c2823;
      --wf-text-muted: #514a40;
      --wf-muted: #7d7466;
      --wf-active-tab: #e8e1d3;
      --wf-glass-bg: #f4f0e8;
      --wf-glass-modal: #fbf9f5;
      --wf-glass-card: #fffdf9;
      --wf-glass-card-hover: #efe9dc;
      --wf-glass-border: #dfd8ca;
      --wf-glass-border-strong: #c9bfad;
      --wf-glass-specular: none;
      --wf-glass-shadow: 0 10px 26px rgba(44, 40, 35, 0.09);
      --wf-glass-shadow-sm: 0 3px 10px rgba(44, 40, 35, 0.05);
      --wf-glass-backdrop: rgba(44, 40, 35, 0.28);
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
  .ribbon-shell {
    display: flex;
    flex-direction: row;
    align-items: stretch;
    justify-content: space-between;
    background: var(--wf-glass-bg);
    backdrop-filter: var(--wf-glass-blur);
    -webkit-backdrop-filter: var(--wf-glass-blur);
    border-bottom: 1px solid var(--wf-glass-border);
    box-shadow: var(--wf-glass-shadow-sm), var(--wf-glass-specular);
    padding: 0 8px 0 10px;
    gap: 8px;
    z-index: 30;
    min-height: 54px;
  }
  .ribbon-left {
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: flex-start;
    gap: 3px;
    padding: 4px 6px 4px 0;
    border-right: 1px solid var(--wf-border);
    flex-shrink: 0;
    min-width: 168px;
  }
  .ribbon-tabs {
    display: flex;
    gap: 3px;
  }
  .ribbon-tab {
    background: transparent;
    color: var(--wf-muted);
    border: 1px solid transparent;
    padding: 4px 9px;
    border-radius: 999px;
    cursor: pointer;
    font-size: 11.5px;
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
    transition: background 0.16s ease, color 0.16s ease, border-color 0.16s ease, box-shadow 0.16s ease;
  }
  .ribbon-tab:hover {
    color: var(--wf-text);
    background: var(--wf-glass-card);
  }
  .ribbon-tab.active {
    background: var(--wf-glass-card-hover);
    color: var(--wf-text);
    border-color: var(--wf-glass-border-strong);
    box-shadow: var(--wf-glass-specular), 0 4px 12px rgba(0, 0, 0, 0.12);
    font-weight: 600;
  }
  .ribbon-bar {
    display: flex;
    align-items: stretch;
    justify-content: flex-end;
    gap: 1px;
    padding: 3px 2px 1px;
    overflow-x: auto;
    flex: 1;
    min-width: 0;
  }
  .ribbon-group {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    padding: 0 4px;
    gap: 2px;
    flex-shrink: 0;
  }
  .ribbon-group-body {
    display: flex;
    align-items: center;
    gap: 2px;
    flex: 1;
  }
  .ribbon-group-label {
    font-size: 9.5px;
    color: var(--wf-muted);
    letter-spacing: 0.02em;
    line-height: 1.05;
    user-select: none;
  }
  .ribbon-sep {
    width: 1px;
    align-self: stretch;
    margin: 2px 2px 11px;
    background: var(--wf-border);
    flex-shrink: 0;
  }
  .rb-btn-lg {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    min-width: 48px;
    height: 44px;
    padding: 3px 6px;
    border-radius: 10px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--wf-text);
    font-size: 10.5px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
    transition: background 0.16s ease, border-color 0.16s ease, transform 0.1s ease, box-shadow 0.16s ease;
  }
  .rb-btn-lg:hover {
    background: var(--wf-glass-card-hover);
    border-color: var(--wf-glass-border);
    box-shadow: var(--wf-glass-specular);
  }
  .rb-btn-lg:active {
    transform: scale(0.96);
  }
  .rb-btn-lg.active {
    background: rgba(59, 130, 246, 0.16);
    border-color: rgba(59, 130, 246, 0.5);
  }
  .rb-btn-lg.tone-new svg { color: #38bdf8; }
  .rb-btn-lg.tone-save svg { color: #3b82f6; }
  .rb-btn-lg.tone-node svg { color: #a78bfa; }
  .rb-btn-lg.tone-settings svg { color: #94a3b8; }
  .rb-btn-lg.tone-ai svg { color: #f59e0b; }
  .rb-btn-lg.tone-agy svg { color: #10b981; }
  .rb-btn-lg.tone-danger svg { color: #ef4444; }
  .rb-btn-lg.tone-style svg { color: #ec4899; }
  .ribbon-style-wrap {
    position: relative;
    display: flex;
    align-items: center;
    gap: 2px;
    padding-left: 6px;
    border-left: 1px solid var(--wf-border);
    flex-shrink: 0;
  }
  .tb-drag-handle {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 18px;
    min-height: 26px;
    padding: 0;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--wf-muted);
    cursor: grab;
    touch-action: none;
    flex-shrink: 0;
    transition: background 0.14s ease, color 0.14s ease;
  }
  .tb-drag-handle:hover {
    background: var(--wf-glass-card-hover);
    color: var(--wf-text);
  }
  .tb-drag-handle:active {
    cursor: grabbing;
  }
  /* Floating Dock Mode (Horizontal) */
  .ribbon-shell.is-floating {
    position: fixed;
    z-index: 60;
    min-height: 0;
    max-width: calc(100vw - 16px);
    padding: 4px 6px;
    gap: 4px;
    align-items: center;
    border: 1px solid var(--wf-glass-border-strong);
    border-radius: var(--wf-radius-panel, 16px);
    box-shadow: var(--wf-glass-shadow), var(--wf-glass-specular);
    background: var(--wf-glass-modal);
  }
  .ribbon-shell.is-floating .ribbon-left {
    flex-direction: row;
    align-items: center;
    min-width: 0;
    padding: 0 4px 0 0;
    gap: 3px;
  }
  .ribbon-shell.is-floating .wf-title-pill {
    display: none;
  }
  .ribbon-shell.is-floating .ribbon-bar {
    flex: 0 1 auto;
    justify-content: flex-start;
    align-items: center;
    padding: 0;
    gap: 2px;
  }
  .ribbon-shell.is-floating .ribbon-group {
    padding: 0 1px;
    gap: 0;
  }
  .ribbon-shell.is-floating .ribbon-group-label {
    display: none;
  }
  .ribbon-shell.is-floating .ribbon-sep {
    margin: 4px 2px;
    height: 18px;
    align-self: center;
  }
  .ribbon-shell.is-floating .rb-btn-lg {
    min-width: 28px;
    height: 28px;
    padding: 0;
    border-radius: 8px;
    gap: 0;
  }
  .ribbon-shell.is-floating .rb-btn-lg svg {
    width: 15px;
    height: 15px;
  }
  .ribbon-shell.is-floating .rb-btn-lg span:not(.rb-dot) {
    display: none;
  }
  .ribbon-shell.is-floating .rb-stack {
    flex-direction: row;
    gap: 1px;
  }
  .ribbon-shell.is-floating .rb-btn-sm {
    width: 28px;
    height: 28px;
    padding: 0;
    justify-content: center;
    border-radius: 8px;
  }
  .ribbon-shell.is-floating .rb-btn-sm svg {
    width: 14px;
    height: 14px;
  }
  .ribbon-shell.is-floating .rb-btn-sm span {
    display: none;
  }
  .ribbon-shell.is-floating .ribbon-style-wrap {
    padding-left: 4px;
  }
  .ribbon-shell.is-floating .ribbon-tab {
    padding: 5px 6px;
  }
  .ribbon-shell.is-floating .ribbon-tab span:not(.attention-badge):not(.live-badge) {
    display: none;
  }
  /* Floating Dock Mode (Vertical) */
  .ribbon-shell.is-floating.is-vertical {
    flex-direction: column;
    max-width: none;
    max-height: calc(100vh - 16px);
    padding: 6px 4px;
    gap: 3px;
    align-items: center;
  }
  .ribbon-shell.is-floating.is-vertical .tb-drag-handle {
    width: 28px;
    min-height: 16px;
    transform: rotate(90deg);
  }
  .ribbon-shell.is-floating.is-vertical .ribbon-left {
    flex-direction: column;
    padding: 0 0 4px 0;
    border-right: none;
    border-bottom: 1px solid var(--wf-border);
  }
  .ribbon-shell.is-floating.is-vertical .ribbon-tabs {
    flex-direction: column;
    align-items: center;
  }
  .ribbon-shell.is-floating.is-vertical .ribbon-bar {
    flex-direction: column;
    overflow-x: visible;
    overflow-y: auto;
    max-height: calc(100vh - 200px);
    gap: 2px;
  }
  .ribbon-shell.is-floating.is-vertical .ribbon-group-body {
    flex-direction: column;
    gap: 2px;
  }
  .ribbon-shell.is-floating.is-vertical .rb-stack {
    flex-direction: column;
  }
  .ribbon-shell.is-floating.is-vertical .ribbon-sep {
    width: 18px;
    height: 1px;
    margin: 2px 0;
  }
  .ribbon-shell.is-floating.is-vertical .ribbon-style-wrap {
    flex-direction: column;
    padding-left: 0;
    padding-top: 4px;
    border-left: none;
    border-top: 1px solid var(--wf-border);
  }
  .ribbon-shell.is-floating.is-vertical .style-popover {
    top: auto;
    bottom: 0;
    right: calc(100% + 10px);
  }
  .style-popover {
    position: absolute;
    top: calc(100% + 8px);
    right: 0;
    width: 228px;
    padding: 6px;
    border-radius: var(--wf-radius-panel, 16px);
    background: var(--wf-glass-modal);
    backdrop-filter: var(--wf-glass-blur);
    -webkit-backdrop-filter: var(--wf-glass-blur);
    border: 1px solid var(--wf-glass-border-strong);
    box-shadow: var(--wf-glass-shadow), var(--wf-glass-specular);
    display: flex;
    flex-direction: column;
    gap: 3px;
    z-index: 120;
  }
  .style-opt {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    text-align: left;
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--wf-radius-card, 10px);
    padding: 8px 10px;
    color: var(--wf-text);
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }
  .style-opt:hover {
    background: var(--wf-glass-card-hover);
    border-color: var(--wf-glass-border);
  }
  .style-opt.active {
    background: var(--wf-glass-card-hover);
    border-color: rgba(59, 130, 246, 0.55);
  }
  .style-swatch {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.35);
    flex-shrink: 0;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.22);
  }
  .style-meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }
  .style-name {
    font-size: 12px;
    font-weight: 600;
    line-height: 1.2;
  }
  .style-desc {
    font-size: 10.5px;
    color: var(--wf-muted);
    margin-top: 2px;
    line-height: 1.25;
  }
  .style-check {
    font-size: 12px;
    font-weight: 700;
    color: #3b82f6;
  }
  .popover-section-label {
    font-size: 10px;
    font-weight: 600;
    color: var(--wf-muted);
    letter-spacing: 0.03em;
    padding: 4px 8px 2px;
    user-select: none;
  }
  .popover-layout-row {
    display: flex;
    gap: 5px;
    padding: 2px 4px 4px;
  }
  .popover-pill {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 6px 8px;
    border-radius: var(--wf-radius-card, 9px);
    border: 1px solid var(--wf-glass-border);
    background: var(--wf-glass-card);
    color: var(--wf-text);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }
  .popover-pill:hover {
    background: var(--wf-glass-card-hover);
    border-color: var(--wf-glass-border-strong);
  }
  .popover-sep {
    height: 1px;
    background: var(--wf-border);
    margin: 3px 4px;
  }
  .rb-btn-lg.active-mcp {
    background: rgba(16, 185, 129, 0.14);
    border-color: rgba(16, 185, 129, 0.45);
    color: #34d399;
  }
  .rb-btn-lg.run-local {
    background: rgba(37, 99, 235, 0.16);
    border-color: rgba(59, 130, 246, 0.55);
    color: #60a5fa;
    font-weight: 600;
    min-width: 50px;
  }
  .rb-btn-lg.run-local:hover {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
  .rb-btn-lg.run-cta {
    background: #059669;
    border-color: #059669;
    color: #fff;
    font-weight: 600;
    min-width: 50px;
  }
  .rb-btn-lg.run-cta:hover {
    background: #047857;
    border-color: #047857;
  }
  .rb-btn-lg.rb-mini {
    min-width: 38px;
    padding: 3px 5px;
  }
  .rb-dot {
    position: absolute;
    top: 4px;
    right: 5px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #10b981;
  }
  .rb-stack {
    display: flex;
    flex-direction: column;
    gap: 1px;
    justify-content: center;
  }
  .rb-btn-sm {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 21px;
    padding: 0 6px;
    border-radius: 5px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--wf-text-muted);
    font-size: 10.5px;
    cursor: pointer;
    white-space: nowrap;
    transition: background 0.12s ease, border-color 0.12s ease, color 0.12s ease;
  }
  .rb-btn-sm:hover {
    background: var(--wf-active-tab);
    border-color: var(--wf-border);
    color: var(--wf-text);
  }
  .rb-btn-sm.tone-ai svg { color: #f59e0b; }
  .rb-btn-sm.tone-agy svg { color: #10b981; }
  .rb-btn-sm.active {
    background: rgba(16, 185, 129, 0.14);
    border-color: rgba(16, 185, 129, 0.45);
    color: var(--wf-text);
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
  .topbar-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .wf-title-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 11px;
    border-radius: 999px;
    background: var(--wf-glass-card);
    border: 1px solid var(--wf-glass-border);
    box-shadow: var(--wf-glass-specular);
    font-size: 12px;
    color: var(--wf-text);
    max-width: 260px;
  }
  .wf-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--wf-muted);
    flex-shrink: 0;
  }
  .wf-dot.pub {
    background: #10b981;
  }
  .wf-title-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  .tabs {
    display: flex;
    gap: 6px;
  }
  .tabs button {
    background: transparent;
    color: var(--wf-muted);
    border: 1px solid transparent;
    padding: 6px 11px;
    border-radius: 7px;
    cursor: pointer;
    font-size: 12.5px;
    display: flex;
    align-items: center;
    gap: 6px;
    transition: background 0.14s ease, color 0.14s ease, border-color 0.14s ease;
  }
  .tabs button:hover {
    color: var(--wf-text);
    background: var(--wf-card);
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
  .attention-badge {
    background: #f59e0b;
    color: #111827;
    font-size: 10px;
    font-weight: 700;
    padding: 1px 7px;
    border-radius: 999px;
    animation: badgePulse 1.5s infinite ease-in-out;
  }
  @keyframes badgePulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.65; }
  }
  .icon-btn.tone-agy {
    color: #10b981;
  }
  .icon-btn.tone-agy:hover,
  .icon-btn.tone-agy.active {
    background: rgba(16, 185, 129, 0.15);
    border-color: rgba(16, 185, 129, 0.45);
    color: #34d399;
  }
  .drawer-subhead {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--wf-muted);
    letter-spacing: 0.02em;
    padding: 2px 2px 0;
  }
  .agy-task-card {
    text-align: left;
    background: rgba(16, 185, 129, 0.12);
    backdrop-filter: var(--wf-glass-blur-sm);
    -webkit-backdrop-filter: var(--wf-glass-blur-sm);
    border: 1px solid rgba(16, 185, 129, 0.4);
    border-radius: 14px;
    padding: 9px 11px;
    color: var(--wf-text);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 3px;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.16);
    transition: transform 0.12s ease, background 0.14s ease;
  }
  .agy-task-card:hover {
    transform: translateY(-1px);
    background: rgba(16, 185, 129, 0.18);
  }
  .agy-task-card.selected {
    border-color: #3b82f6;
    background: rgba(59, 130, 246, 0.16);
    box-shadow: 0 0 0 1px rgba(59, 130, 246, 0.35);
  }
  .agy-task-card.attention {
    background: rgba(245, 158, 11, 0.12);
    border-color: #f59e0b;
    box-shadow: 0 0 0 1px rgba(245, 158, 11, 0.25);
  }
  .task-badge.attention {
    font-size: 10px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 999px;
    background: #f59e0b;
    color: #111827;
  }
  .agy-preview {
    font-size: 11px;
    color: var(--wf-text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .toolbar-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .tool-group {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px;
    border-radius: 10px;
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
  }
  .tool-divider {
    width: 1px;
    height: 18px;
    background: var(--wf-border-strong);
    margin: 0 1px;
  }
  .icon-btn {
    position: relative;
    width: 31px;
    height: 31px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 7px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--wf-text-muted);
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease, border-color 0.14s ease, transform 0.1s ease;
  }
  .icon-btn.sm {
    width: 24px;
    height: 24px;
    border-radius: 6px;
  }
  .icon-btn:hover {
    background: var(--wf-active-tab);
    color: var(--wf-text);
    border-color: var(--wf-border-strong);
  }
  .icon-btn:active {
    transform: scale(0.94);
  }
  .icon-btn[data-tip]::after {
    content: attr(data-tip);
    position: absolute;
    top: calc(100% + 8px);
    left: 50%;
    transform: translateX(-50%) translateY(-2px);
    padding: 4px 8px;
    border-radius: 6px;
    background: #0f172a;
    color: #f8fafc;
    border: 1px solid rgba(148, 163, 184, 0.25);
    font-size: 11px;
    font-weight: 500;
    white-space: nowrap;
    pointer-events: none;
    opacity: 0;
    z-index: 80;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.3);
    transition: opacity 0.12s ease, transform 0.12s ease;
  }
  .icon-btn[data-tip]:hover::after {
    opacity: 1;
    transform: translateX(-50%) translateY(0);
    transition-delay: 90ms;
  }
  .icon-btn.tone-new {
    color: #38bdf8;
  }
  .icon-btn.tone-new:hover {
    background: rgba(56, 189, 248, 0.14);
    border-color: rgba(56, 189, 248, 0.4);
  }
  .icon-btn.tone-node {
    color: #a78bfa;
  }
  .icon-btn.tone-node:hover,
  .icon-btn.tone-node.active {
    background: rgba(167, 139, 250, 0.16);
    border-color: rgba(167, 139, 250, 0.5);
    color: #c4b5fd;
  }
  .icon-btn.tone-settings {
    color: #94a3b8;
  }
  .icon-btn.tone-settings:hover,
  .icon-btn.tone-settings.active {
    background: rgba(148, 163, 184, 0.16);
    border-color: rgba(148, 163, 184, 0.45);
    color: var(--wf-text);
  }
  .icon-btn.tone-ai {
    color: #f59e0b;
  }
  .icon-btn.tone-ai:hover {
    background: rgba(245, 158, 11, 0.15);
    border-color: rgba(245, 158, 11, 0.45);
    color: #fbbf24;
  }
  .icon-btn.active {
    background: rgba(59, 130, 246, 0.16);
    border-color: #3b82f6;
    color: #60a5fa;
  }
  .icon-btn.active-mcp {
    background: rgba(16, 185, 129, 0.15);
    border-color: rgba(16, 185, 129, 0.55);
    color: #10b981;
  }
  .mcp-dot {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #10b981;
    box-shadow: 0 0 0 2px var(--wf-card);
  }
  .icon-btn.primary {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
  .icon-btn.primary:hover {
    background: #1d4ed8;
    border-color: #1d4ed8;
    color: #fff;
  }
  .icon-btn.run-btn {
    background: #059669;
    border-color: #059669;
    color: #fff;
  }
  .icon-btn.run-btn:hover {
    background: #047857;
    border-color: #047857;
    color: #fff;
  }
  .icon-btn.danger {
    background: #dc2626;
    border-color: #dc2626;
    color: #fff;
  }
  .icon-btn.danger:hover {
    background: #b91c1c;
    border-color: #b91c1c;
    color: #fff;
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
    top: 76px;
    right: 16px;
    z-index: 50;
    background: var(--wf-glass-modal);
    backdrop-filter: var(--wf-glass-blur-sm);
    -webkit-backdrop-filter: var(--wf-glass-blur-sm);
    color: var(--wf-text);
    border: 1px solid var(--wf-glass-border-strong);
    box-shadow: var(--wf-glass-shadow-sm), var(--wf-glass-specular);
    padding: 9px 15px;
    border-radius: 999px;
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
    top: 12px;
    right: 12px;
    bottom: 12px;
    width: 370px;
    max-width: 90vw;
    z-index: 40;
    background: var(--wf-glass-bg);
    backdrop-filter: var(--wf-glass-blur);
    -webkit-backdrop-filter: var(--wf-glass-blur);
    border: 1px solid var(--wf-glass-border);
    border-radius: var(--wf-radius-panel, 20px);
    padding: 14px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    box-shadow: var(--wf-glass-shadow), var(--wf-glass-specular);
    animation: slideInRight 0.2s cubic-bezier(0.16, 1, 0.3, 1);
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
    position: relative;
    display: grid;
    grid-template-columns: 1fr 300px;
    min-height: 0;
    transition: grid-template-columns 0.18s ease;
  }
  .runs-layout .canvas-wrap :global(.svelte-flow) {
    transition: margin-left 0.22s cubic-bezier(0.16, 1, 0.3, 1), width 0.22s cubic-bezier(0.16, 1, 0.3, 1);
  }
  .runs-layout.drawer-open .canvas-wrap :global(.svelte-flow) {
    margin-left: 296px;
    width: calc(100% - 296px);
  }
  .runs-layout.has-chat {
    grid-template-columns: 1fr;
  }
  .runs-layout.has-chat .canvas-wrap :global(.svelte-flow) {
    display: none;
  }
  .right-drawer.chat-drawer {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: 40;
    min-width: 320px;
    max-width: 90vw;
    padding: 0;
    overflow: visible;
    border-left: 1px solid var(--wf-border-strong);
    background: var(--wf-topbar);
    box-shadow: -12px 0 36px rgba(0, 0, 0, 0.22);
    animation: slideInRight 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }
  .chat-resizer {
    position: absolute;
    top: 0;
    bottom: 0;
    left: -5px;
    width: 10px;
    cursor: col-resize;
    z-index: 45;
    display: flex;
    align-items: center;
    justify-content: center;
    touch-action: none;
  }
  .chat-resizer::before {
    content: "";
    position: absolute;
    top: 0;
    bottom: 0;
    left: 4px;
    width: 2px;
    background: transparent;
    transition: background 0.14s ease;
  }
  .chat-resizer:hover::before,
  .chat-resizer:active::before {
    background: #3b82f6;
  }
  .chat-resizer-grip {
    position: relative;
    width: 4px;
    height: 44px;
    border-radius: 999px;
    background: var(--wf-border-strong);
    border: 1px solid var(--wf-border);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.2);
    transition: background 0.14s ease, height 0.14s ease, border-color 0.14s ease;
  }
  .chat-resizer:hover .chat-resizer-grip,
  .chat-resizer:active .chat-resizer-grip {
    background: #3b82f6;
    border-color: #60a5fa;
    height: 58px;
  }
  .left-drawer {
    position: absolute;
    top: 12px;
    left: 12px;
    bottom: 12px;
    width: 272px;
    max-width: 82vw;
    z-index: 35;
    background: var(--wf-glass-bg);
    backdrop-filter: var(--wf-glass-blur);
    -webkit-backdrop-filter: var(--wf-glass-blur);
    border: 1px solid var(--wf-glass-border);
    border-radius: var(--wf-radius-panel, 20px);
    padding: 13px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    box-shadow: var(--wf-glass-shadow), var(--wf-glass-specular);
    transition: transform 0.24s cubic-bezier(0.16, 1, 0.3, 1), opacity 0.2s ease;
  }
  .left-drawer.collapsed {
    transform: translateX(calc(-100% - 20px));
    opacity: 0;
    pointer-events: none;
  }
  .left-drawer-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .left-drawer-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--wf-text);
    letter-spacing: 0.02em;
  }
  .left-search {
    width: 100%;
    box-sizing: border-box;
    padding: 6px 9px;
    font-size: 12px;
    border-radius: 7px;
  }
  .left-list {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-right: 2px;
  }
  .wf-card {
    text-align: left;
    background: var(--wf-glass-card);
    border: 1px solid var(--wf-glass-border);
    border-radius: var(--wf-radius-card, 14px);
    padding: 9px 11px;
    color: var(--wf-text);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 4px;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12);
    transition: border-color 0.16s ease, background 0.16s ease, transform 0.12s ease, box-shadow 0.16s ease;
  }
  .wf-card:hover {
    border-color: var(--wf-glass-border-strong);
    background: var(--wf-glass-card-hover);
    box-shadow: var(--wf-glass-specular), 0 6px 16px rgba(0, 0, 0, 0.14);
    transform: translateY(-1px);
  }
  .wf-card.selected {
    border-color: rgba(59, 130, 246, 0.65);
    background: rgba(59, 130, 246, 0.16);
    box-shadow: inset 0 1px 0 rgba(147, 197, 253, 0.35), 0 0 0 1px rgba(59, 130, 246, 0.22);
  }
  .wf-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .wf-card-right {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }
  .card-run-btn {
    border: 1px solid rgba(16, 185, 129, 0.35);
    background: rgba(16, 185, 129, 0.12);
    color: #10b981;
    border-radius: 5px;
    padding: 2px 4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    line-height: 1;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease, color 0.14s ease;
  }
  .card-run-btn:hover {
    background: #059669;
    border-color: #059669;
    color: #fff;
  }
  .card-del-btn {
    border: 1px solid transparent;
    background: transparent;
    color: var(--wf-muted);
    border-radius: 5px;
    padding: 2px 4px;
    font-size: 10.5px;
    line-height: 1;
    cursor: pointer;
    opacity: 0;
    transition: opacity 0.14s ease, color 0.14s ease, background 0.14s ease, border-color 0.14s ease;
  }
  .wf-card:hover .card-del-btn,
  .run-item:hover .card-del-btn,
  .card-del-btn.armed {
    opacity: 1;
  }
  .card-del-btn:hover {
    color: #ef4444;
    background: rgba(239, 68, 68, 0.12);
  }
  .card-del-btn.armed {
    color: #fff;
    background: #dc2626;
    border-color: #dc2626;
    padding: 2px 6px;
    font-weight: 600;
  }
  .wf-card-name {
    font-size: 12.5px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wf-ver {
    font-size: 10.5px;
    color: var(--wf-muted);
    flex-shrink: 0;
  }
  .wf-card-desc {
    font-size: 11px;
    color: var(--wf-muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    line-height: 1.35;
  }
  .wf-card-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 2px;
  }
  .wf-tag {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--wf-active-tab);
    color: var(--wf-muted);
  }
  .wf-tag.pub {
    background: rgba(16, 185, 129, 0.16);
    color: #10b981;
  }
  .wf-id {
    font-size: 10.5px;
    color: var(--wf-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .left-grabber {
    position: absolute;
    left: 0;
    top: 50%;
    transform: translateY(-50%);
    z-index: 36;
    width: 24px;
    height: 62px;
    padding: 0;
    border: 1px solid var(--wf-glass-border);
    border-left: none;
    border-radius: 0 14px 14px 0;
    background: var(--wf-glass-bg);
    backdrop-filter: var(--wf-glass-blur-sm);
    -webkit-backdrop-filter: var(--wf-glass-blur-sm);
    color: var(--wf-text-muted);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    box-shadow: var(--wf-glass-shadow-sm), var(--wf-glass-specular);
    transition: width 0.14s ease, background 0.14s ease, color 0.14s ease;
  }
  .left-grabber:hover {
    width: 29px;
    background: var(--wf-glass-card-hover);
    color: var(--wf-text);
  }
  .grabber-dots {
    font-size: 11px;
    line-height: 1;
    opacity: 0.7;
  }
  .right-drawer {
    border-left: 1px solid var(--wf-glass-border);
    background: var(--wf-glass-bg);
    backdrop-filter: var(--wf-glass-blur);
    -webkit-backdrop-filter: var(--wf-glass-blur);
    box-shadow: var(--wf-glass-specular);
    padding: 13px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
  }
  .right-drawer.chat-drawer {
    padding: 0;
    overflow: hidden;
    animation: slideInRight 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }
  .canvas-wrap {
    position: relative;
    height: 100%;
    background: var(--wf-canvas-bg, var(--wf-canvas));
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
  .settings-sep {
    height: 1px;
    background: var(--wf-border);
    margin: 4px 0;
  }
  .field span {
    color: var(--wf-text-muted);
  }
  .mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }
  .meta-box {
    background: var(--wf-glass-card);
    border: 1px solid var(--wf-glass-border);
    border-radius: var(--wf-radius-card, 14px);
    padding: 10px 11px;
    font-size: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.14);
  }
  .muted {
    color: var(--wf-muted);
    font-size: 11px;
  }
  .run-item {
    text-align: left;
    background: var(--wf-glass-card);
    border: 1px solid var(--wf-glass-border);
    border-radius: var(--wf-radius-card, 13px);
    padding: 8px 10px;
    color: var(--wf-text);
    cursor: pointer;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12);
    transition: border-color 0.16s ease, background 0.16s ease, transform 0.12s ease;
  }
  .run-item:hover {
    background: var(--wf-glass-card-hover);
    border-color: var(--wf-glass-border-strong);
    transform: translateY(-1px);
  }
  .run-item.selected {
    border-color: rgba(59, 130, 246, 0.65);
    background: rgba(59, 130, 246, 0.15);
    box-shadow: inset 0 1px 0 rgba(147, 197, 253, 0.3);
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
  .summary-block {
    line-height: 1.5;
    word-break: break-word;
  }
  .md-link-btn {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 1px 7px;
    margin: 2px 2px;
    border-radius: 6px;
    border: 1px solid rgba(59, 130, 246, 0.45);
    background: rgba(59, 130, 246, 0.14);
    color: #60a5fa;
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }
  .md-link-btn:hover {
    background: rgba(59, 130, 246, 0.24);
    border-color: #60a5fa;
  }
</style>
