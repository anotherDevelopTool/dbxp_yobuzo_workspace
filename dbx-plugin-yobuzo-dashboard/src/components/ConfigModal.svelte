<script>
  import { tick } from "svelte";
  import { t } from "../lib/i18n.svelte.js";
  import {
    parseYamlSections,
    highlightYamlLine,
    checkYamlIssues,
  } from "../lib/yamlHelper.js";
  import { parseYaml, serializeYaml, deepClone } from "../lib/yamlCodec.js";
  import DynamicFieldsForm from "./DynamicFieldsForm.svelte";

  let {
    open = false,
    configPath = "",
    rawYaml = "",
    config = null,
    saving = false,
    onClose,
    onSaveYaml,
    onSetPath,
  } = $props();

  let draftYaml = $state("");
  let draftConfig = $state({});
  let draftPath = $state("");
  let viewMode = $state("form"); // "form" | "source"
  let selectedPath = $state("settings"); // e.g. "settings", "layout.sections.0", "presets.ssmTunnels.1", "monitorBoards.new-staging.widgets.0"
  let expandedNodes = $state({
    layout: true,
    "layout.sections": true,
    presets: true,
    "presets.salesforce": true,
    monitorBoards: true,
    playground: true,
  });
  let navFilter = $state("");
  let sourceError = $state("");
  let sourceEdited = $state(false);
  let newBoardName = $state("");

  // Source editor state
  let textareaEl = $state(null);
  let gutterEl = $state(null);
  let highlightEl = $state(null);
  let wrapLines = $state(false);
  let sourceSearch = $state("");
  let sourceMatchIdx = $state(0);
  let cursorLine = $state(1);
  let cursorCol = $state(1);
  let copied = $state(false);
  let pathExpanded = $state(false);
  let copyTimer;

  function ensureConfigShape(obj) {
    const c = deepClone(obj || {});
    if (c.version === undefined) c.version = 1;
    if (!c.settings || typeof c.settings !== "object") c.settings = {};
    if (!c.layout || typeof c.layout !== "object") c.layout = { columns: 12, gap: 16, sections: [] };
    if (!Array.isArray(c.layout.sections)) c.layout.sections = [];
    if (!c.presets || typeof c.presets !== "object") c.presets = {};
    if (!Array.isArray(c.presets.awsProfiles)) c.presets.awsProfiles = [];
    if (!Array.isArray(c.presets.ssmTunnels)) c.presets.ssmTunnels = [];
    if (!Array.isArray(c.presets.ssmTargets)) c.presets.ssmTargets = [];
    if (!Array.isArray(c.presets.ssmRemoteHosts)) c.presets.ssmRemoteHosts = [];
    if (!c.presets.salesforce || typeof c.presets.salesforce !== "object") c.presets.salesforce = {};
    if (!Array.isArray(c.presets.salesforce.pinnedAliases)) c.presets.salesforce.pinnedAliases = [];
    if (!Array.isArray(c.presets.salesforce.customLoginUrls)) c.presets.salesforce.customLoginUrls = [];
    if (!Array.isArray(c.presets.salesforce.quickPaths)) c.presets.salesforce.quickPaths = [];
    if (!c.presets.firebase || typeof c.presets.firebase !== "object") c.presets.firebase = {};
    if (!c.monitorBoards || typeof c.monitorBoards !== "object") c.monitorBoards = {};
    if (!c.playground || typeof c.playground !== "object") c.playground = {};
    if (!c.playground.paths || typeof c.playground.paths !== "object") c.playground.paths = {};
    return c;
  }

  $effect(() => {
    if (open) {
      draftYaml = rawYaml;
      draftPath = configPath;
      sourceError = "";
      sourceEdited = false;
      sourceSearch = "";
      sourceMatchIdx = 0;
      navFilter = "";
      pathExpanded = false;
      try {
        draftConfig = ensureConfigShape(rawYaml ? parseYaml(rawYaml) : config);
      } catch {
        draftConfig = ensureConfigShape(config);
      }
      if (!selectedPath) selectedPath = "settings";
    }
  });

  $effect(() => {
    return () => clearTimeout(copyTimer);
  });

  function syncYamlFromConfig() {
    draftYaml = serializeYaml(draftConfig);
    sourceEdited = false;
    sourceError = "";
  }

  function mutateConfig(updater) {
    updater(draftConfig);
    draftConfig = draftConfig;
    syncYamlFromConfig();
  }

  function switchMode(nextMode) {
    if (nextMode === viewMode) return;
    if (nextMode === "source") {
      if (!sourceEdited) syncYamlFromConfig();
      viewMode = "source";
      tick().then(syncScroll);
    } else {
      if (sourceEdited) {
        try {
          draftConfig = ensureConfigShape(parseYaml(draftYaml));
          sourceError = "";
          sourceEdited = false;
          viewMode = "form";
        } catch (err) {
          sourceError = err?.message || "YAML 解析失败，请先修正语法";
        }
      } else {
        viewMode = "form";
      }
    }
  }

  function toggleExpand(id) {
    expandedNodes = { ...expandedNodes, [id]: !expandedNodes[id] };
  }

  function selectNode(id, parentToExpand = null) {
    selectedPath = id;
    if (parentToExpand) {
      expandedNodes = { ...expandedNodes, [parentToExpand]: true };
    }
    if (viewMode !== "form") switchMode("form");
  }

  const isDirty = $derived(draftYaml.trim() !== String(rawYaml || "").trim());
  const sections = $derived(parseYamlSections(draftYaml));
  const rawLines = $derived(String(draftYaml || "").split(/\r?\n/));
  const lineCount = $derived(rawLines.length);
  const issues = $derived(checkYamlIssues(draftYaml));
  const boardKeys = $derived(Object.keys(draftConfig.monitorBoards || {}));

  const sourceMatches = $derived.by(() => {
    const q = sourceSearch.trim().toLowerCase();
    if (!q) return [];
    const list = [];
    for (let i = 0; i < rawLines.length; i++) {
      const idx = rawLines[i].toLowerCase().indexOf(q);
      if (idx !== -1) list.push({ line: i + 1, col: idx });
    }
    return list;
  });

  const highlightedHtml = $derived.by(() => {
    const q = sourceSearch.trim().toLowerCase();
    return rawLines
      .map((line, i) => {
        const html = highlightYamlLine(line);
        const isHit = q && line.toLowerCase().includes(q);
        const activeMatch = isHit && sourceMatches[sourceMatchIdx]?.line === i + 1;
        const cls = activeMatch
          ? "ym-line is-match-active"
          : isHit
            ? "ym-line is-match"
            : i + 1 === cursorLine
              ? "ym-line is-current"
              : "ym-line";
        return `<div class="${cls}">${html}</div>`;
      })
      .join("");
  });

  // 3-level navigation tree derived from draftConfig
  const navTree = $derived.by(() => {
    const c = draftConfig || {};
    const q = navFilter.trim().toLowerCase();

    const matches = (label, key = "") => {
      if (!q) return true;
      return label.toLowerCase().includes(q) || key.toLowerCase().includes(q);
    };

    const filterTree = (nodes) => {
      if (!q) return nodes;
      return nodes
        .map((n) => {
          const kids = n.children ? filterTree(n.children) : [];
          if (matches(n.label, n.id) || kids.length > 0) {
            return { ...n, children: kids };
          }
          return null;
        })
        .filter(Boolean);
    };

    const tree = [
      {
        id: "settings",
        label: "基础设置",
        sub: "settings",
        dot: "#3b82f6",
        children: [],
      },
      {
        id: "layout",
        label: "布局定制",
        sub: "layout",
        dot: "#8b5cf6",
        children: [
          { id: "layout.grid", label: "全局网格", badge: `${c.layout?.columns ?? 12}列` },
          {
            id: "layout.sections",
            label: "面板列表",
            badge: `${c.layout?.sections?.length ?? 0}`,
            children: (c.layout?.sections || []).map((s, i) => ({
              id: `layout.sections.${i}`,
              label: s.title || s.id || `面板 #${i + 1}`,
              badge: s.visible === false ? "隐藏" : `${s.colSpan ?? 12}`,
            })),
          },
        ],
      },
      {
        id: "presets",
        label: "预设配置",
        sub: "presets",
        dot: "#10b981",
        children: [
          {
            id: "presets.awsProfiles",
            label: "AWS Profiles",
            badge: `${c.presets?.awsProfiles?.length ?? 0}`,
            children: (c.presets?.awsProfiles || []).map((p, i) => ({
              id: `presets.awsProfiles.${i}`,
              label: p.label || p.name || `Profile #${i + 1}`,
            })),
          },
          {
            id: "presets.ssmTunnels",
            label: "SSM 端口转发",
            badge: `${c.presets?.ssmTunnels?.length ?? 0}`,
            children: (c.presets?.ssmTunnels || []).map((tItem, i) => ({
              id: `presets.ssmTunnels.${i}`,
              label: tItem.label || tItem.id || `隧道 #${i + 1}`,
              badge: tItem.localPort ? `:${tItem.localPort}` : "",
            })),
          },
          {
            id: "presets.ssmTargets",
            label: "跳板机 (Targets)",
            badge: `${c.presets?.ssmTargets?.length ?? 0}`,
          },
          {
            id: "presets.ssmRemoteHosts",
            label: "远程主机 (Hosts)",
            badge: `${c.presets?.ssmRemoteHosts?.length ?? 0}`,
          },
          {
            id: "presets.salesforce",
            label: "Salesforce",
            children: [
              { id: "presets.salesforce.base", label: "基础选项" },
              {
                id: "presets.salesforce.customLoginUrls",
                label: "登录地址",
                badge: `${c.presets?.salesforce?.customLoginUrls?.length ?? 0}`,
              },
              {
                id: "presets.salesforce.quickPaths",
                label: "快捷路径",
                badge: `${c.presets?.salesforce?.quickPaths?.length ?? 0}`,
              },
            ],
          },
          {
            id: "presets.firebase",
            label: "Firebase",
            badge: c.presets?.firebase?.credentialsPath ? "YAML" : "",
          },
        ],
      },
      {
        id: "monitorBoards",
        label: "监控看板",
        sub: "monitorBoards",
        dot: "#f59e0b",
        children: Object.entries(c.monitorBoards || {}).map(([env, board]) => ({
          id: `monitorBoards.${env}`,
          label: env,
          badge: `${board?.widgets?.length ?? 0}`,
          children: (board?.widgets || []).map((w, i) => ({
            id: `monitorBoards.${env}.widgets.${i}`,
            label: w.title || w.id || `Widget #${i + 1}`,
            badge: w.colSpan ? `${w.colSpan}` : "",
          })),
        })),
      },
      {
        id: "playground",
        label: "API Playground",
        sub: "playground",
        dot: "#06b6d4",
        children: [
          { id: "playground.scripts", label: "脚本与目录" },
          {
            id: "playground.paths",
            label: "项目根目录",
            badge: `${Object.keys(c.playground?.paths || {}).length}`,
          },
        ],
      },
    ];

    // Append any custom top-level sections
    const known = new Set(["version", "settings", "layout", "presets", "monitorBoards", "playground"]);
    for (const k of Object.keys(c)) {
      if (!known.has(k)) {
        tree.push({ id: `custom.${k}`, label: k, sub: "自定义", dot: "#64748b", children: [] });
      }
    }

    return filterTree(tree);
  });

  // Helper to resolve selectedPath segments
  const pathParts = $derived(selectedPath.split("."));

  function moveItem(arr, index, delta) {
    const target = index + delta;
    if (target < 0 || target >= arr.length) return;
    const [item] = arr.splice(index, 1);
    arr.splice(target, 0, item);
  }

  function addSection() {
    mutateConfig((c) => {
      c.layout.sections.push({
        id: `section-${c.layout.sections.length + 1}`,
        title: "新模块",
        type: "aws_sso",
        colSpan: 6,
        collapsed: false,
        visible: true,
      });
      selectedPath = `layout.sections.${c.layout.sections.length - 1}`;
      expandedNodes = { ...expandedNodes, layout: true, "layout.sections": true };
    });
  }

  function addAwsProfile() {
    mutateConfig((c) => {
      c.presets.awsProfiles.push({
        name: "new-profile",
        label: "新环境",
        region: "ap-northeast-1",
        color: "blue",
        description: "",
      });
      selectedPath = `presets.awsProfiles.${c.presets.awsProfiles.length - 1}`;
      expandedNodes = { ...expandedNodes, presets: true, "presets.awsProfiles": true };
    });
  }

  function addSsmTunnel() {
    mutateConfig((c) => {
      c.presets.ssmTunnels.push({
        id: `tunnel-${c.presets.ssmTunnels.length + 1}`,
        label: "新端口转发",
        profile: "",
        region: "ap-northeast-1",
        target: "",
        remoteHost: "",
        remotePort: 3306,
        localPort: 3306,
        notes: "",
      });
      selectedPath = `presets.ssmTunnels.${c.presets.ssmTunnels.length - 1}`;
      expandedNodes = { ...expandedNodes, presets: true, "presets.ssmTunnels": true };
    });
  }

  function addWidget(env) {
    mutateConfig((c) => {
      if (!c.monitorBoards[env]) c.monitorBoards[env] = { region: "ap-northeast-1", hours: 24, widgets: [] };
      if (!Array.isArray(c.monitorBoards[env].widgets)) c.monitorBoards[env].widgets = [];
      const widgets = c.monitorBoards[env].widgets;
      widgets.push({
        id: `widget-${Date.now().toString(36)}`,
        kind: "cloudwatch_metric",
        title: "新监控组件",
        subtitle: "",
        colSpan: 6,
        config: { namespace: "AWS/ECS", metricName: "CPUUtilization", unit: "%", scale: 1 },
      });
      selectedPath = `monitorBoards.${env}.widgets.${widgets.length - 1}`;
      expandedNodes = { ...expandedNodes, monitorBoards: true, [`monitorBoards.${env}`]: true };
    });
  }

  function addBoard() {
    const key = newBoardName.trim();
    if (!key || draftConfig.monitorBoards[key]) return;
    mutateConfig((c) => {
      c.monitorBoards[key] = { region: "ap-northeast-1", hours: 24, widgets: [] };
      selectedPath = `monitorBoards.${key}`;
      expandedNodes = { ...expandedNodes, monitorBoards: true, [`monitorBoards.${key}`]: true };
    });
    newBoardName = "";
  }

  function syncScroll() {
    if (!textareaEl) return;
    if (gutterEl) gutterEl.scrollTop = textareaEl.scrollTop;
    if (highlightEl) {
      highlightEl.scrollTop = textareaEl.scrollTop;
      highlightEl.scrollLeft = textareaEl.scrollLeft;
    }
  }

  function updateCursorPos() {
    if (!textareaEl) return;
    const pos = textareaEl.selectionStart || 0;
    const before = draftYaml.slice(0, pos);
    const parts = before.split(/\r?\n/);
    cursorLine = parts.length;
    cursorCol = parts[parts.length - 1].length + 1;
  }

  async function jumpToSourceLine(lineNum) {
    if (viewMode !== "source") switchMode("source");
    await tick();
    if (!textareaEl) return;
    const target = Math.max(1, Math.min(rawLines.length, lineNum));
    let offset = 0;
    for (let i = 0; i < target - 1; i++) offset += rawLines[i].length + 1;
    textareaEl.focus();
    textareaEl.setSelectionRange(offset, offset + (rawLines[target - 1]?.length || 0));
    cursorLine = target;
    cursorCol = 1;
    textareaEl.scrollTop = Math.max(0, (target - 5) * 20);
    syncScroll();
  }

  function stepSourceMatch(delta) {
    if (sourceMatches.length === 0) return;
    sourceMatchIdx = (sourceMatchIdx + delta + sourceMatches.length) % sourceMatches.length;
    jumpToSourceLine(sourceMatches[sourceMatchIdx].line);
  }

  function handleSourceKeydown(e) {
    if (e.key === "Tab") {
      e.preventDefault();
      const start = textareaEl.selectionStart;
      const end = textareaEl.selectionEnd;
      if (start === end) {
        draftYaml = draftYaml.slice(0, start) + "  " + draftYaml.slice(end);
        sourceEdited = true;
        tick().then(() => {
          textareaEl.setSelectionRange(start + 2, start + 2);
          updateCursorPos();
        });
      } else {
        const lineStart = draftYaml.lastIndexOf("\n", start - 1) + 1;
        const block = draftYaml.slice(lineStart, end);
        const updated = e.shiftKey
          ? block.replace(/^ {1,2}/gm, "")
          : block.replace(/^/gm, "  ");
        draftYaml = draftYaml.slice(0, lineStart) + updated + draftYaml.slice(end);
        sourceEdited = true;
        tick().then(() => {
          textareaEl.setSelectionRange(lineStart, lineStart + updated.length);
          updateCursorPos();
        });
      }
    } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      if (!saving) onSaveYaml(draftYaml);
    }
  }

  function handleBackdropKeydown(e) {
    if (e.key === "Escape") onClose?.();
  }

  async function copyYaml() {
    try {
      await navigator.clipboard.writeText(draftYaml);
      copied = true;
      clearTimeout(copyTimer);
      copyTimer = setTimeout(() => (copied = false), 1500);
    } catch {
      // ignore
    }
  }

  function revertDraft() {
    draftYaml = rawYaml;
    sourceEdited = false;
    sourceError = "";
    try {
      draftConfig = ensureConfigShape(rawYaml ? parseYaml(rawYaml) : config);
    } catch {
      draftConfig = ensureConfigShape(config);
    }
  }

  const WIDGET_KINDS = [
    { value: "cloudwatch_metric", label: "CloudWatch 指标 (cloudwatch_metric)" },
    { value: "cloudwatch_logs", label: "CloudWatch 日志 (cloudwatch_logs)" },
    { value: "jvm_prometheus", label: "JVM Prometheus (jvm_prometheus)" },
    { value: "api_latency", label: "API 调用与耗时 (api_latency)" },
    { value: "rds_internal", label: "RDS 内部状态 (rds_internal)" },
  ];

  const PLAYGROUND_PATH_LABELS = {
    serverRoot: "YOBUZO_SERVER",
    plusRoot: "YOBUZO_PLUS",
    appRoot: "YOBUZO_APP",
    adminRoot: "YOBUZO_ADMIN",
    deskRoot: "YOBUZO_DESK",
    userRoot: "YOBUZO_USER",
    awsRoot: "YOBUZO_AWS (Lambda/Glue)",
    sfRoot: "Salesforce (888-itforce-office)",
  };
</script>

{#if open}
  <div
    class="modal-backdrop ym-backdrop"
    role="presentation"
    onclick={onClose}
    onkeydown={handleBackdropKeydown}
  >
    <div
      class="modal-card ym-card"
      role="dialog"
      aria-modal="true"
      aria-label={t("cfgModalTitle")}
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={handleBackdropKeydown}
    >
      <!-- Header -->
      <div class="ym-header">
        <div class="ym-title-group">
          <h3>{t("cfgModalTitle")}</h3>
          {#if isDirty}
            <span class="ym-dirty-badge">未保存</span>
          {/if}
          {#if issues.length > 0}
            <button
              type="button"
              class="ym-issue-badge"
              onclick={() => jumpToSourceLine(issues[0].line)}
              title="点击跳转至问题行"
            >
              ⚠ {issues.length} 个提示
            </button>
          {/if}
        </div>

        <div class="ym-header-actions">
          <div class="ym-mode-switch" role="tablist">
            <button
              type="button"
              role="tab"
              aria-selected={viewMode === "form"}
              class="ym-mode-btn"
              class:is-active={viewMode === "form"}
              onclick={() => switchMode("form")}
            >
              表单视图
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={viewMode === "source"}
              class="ym-mode-btn"
              class:is-active={viewMode === "source"}
              onclick={() => switchMode("source")}
            >
              YAML 源码
            </button>
          </div>
          <button type="button" class="btn btn-ghost btn-sm" onclick={onClose}>
            {t("cfgClose")}
          </button>
        </div>
      </div>

      <!-- Collapsible File Path Bar -->
      <div class="ym-path-bar">
        <div class="ym-path-summary">
          <span class="ym-path-tag">文件</span>
          <code class="ym-path-code" title={configPath}>{configPath || "(默认内置)"}</code>
          <button type="button" class="ym-link-btn" onclick={() => (pathExpanded = !pathExpanded)}>
            {pathExpanded ? "收起路径编辑" : "切换路径"}
          </button>
        </div>
        {#if pathExpanded}
          <div class="ym-path-edit">
            <input
              class="input ym-path-input"
              bind:value={draftPath}
              placeholder="输入外部 .yaml 文件完整路径"
            />
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => onSetPath(draftPath)}
              disabled={saving}
            >
              {t("cfgSwitchPath")}
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => onSetPath("")}
              disabled={saving}
            >
              {t("cfgResetPath")}
            </button>
          </div>
        {/if}
      </div>

      {#if sourceError}
        <div class="ym-error-bar">⚠ {sourceError}</div>
      {/if}

      <!-- Body -->
      {#if viewMode === "form"}
        <div class="ym-visual-layout">
          <!-- 3-Level Left Navigation Tree -->
          <aside class="ym-nav" aria-label="YAML 配置导航">
            <input
              class="input ym-nav-filter"
              bind:value={navFilter}
              placeholder="筛选配置项..."
            />

            <div class="ym-tree-nav">
              {#each navTree as n1 (n1.id)}
                {@const hasKids1 = n1.children && n1.children.length > 0}
                {@const open1 = !!navFilter.trim() || !!expandedNodes[n1.id]}
                <div class="ym-n1">
                  <div class="ym-n-row" class:is-active={selectedPath === n1.id}>
                    {#if hasKids1}
                      <button
                        type="button"
                        class="ym-n-caret"
                        onclick={() => toggleExpand(n1.id)}
                        aria-label="展开/收起"
                      >
                        {open1 ? "▾" : "▸"}
                      </button>
                    {:else}
                      <span class="ym-n-caret-spacer"></span>
                    {/if}
                    <button
                      type="button"
                      class="ym-n-btn"
                      onclick={() => selectNode(n1.id)}
                    >
                      <span class="ym-nav-dot" style="background: {n1.dot}"></span>
                      <span class="ym-n-label">{n1.label}</span>
                    </button>
                  </div>

                  {#if hasKids1 && open1}
                    <div class="ym-n-kids">
                      {#each n1.children as n2 (n2.id)}
                        {@const hasKids2 = n2.children && n2.children.length > 0}
                        {@const open2 = !!navFilter.trim() || !!expandedNodes[n2.id]}
                        <div class="ym-n2">
                          <div class="ym-n-row is-lvl2" class:is-active={selectedPath === n2.id}>
                            {#if hasKids2}
                              <button
                                type="button"
                                class="ym-n-caret"
                                onclick={() => toggleExpand(n2.id)}
                                aria-label="展开/收起"
                              >
                                {open2 ? "▾" : "▸"}
                              </button>
                            {:else}
                              <span class="ym-n-caret-spacer"></span>
                            {/if}
                            <button
                              type="button"
                              class="ym-n-btn"
                              onclick={() => selectNode(n2.id, n1.id)}
                            >
                              <span class="ym-n-label">{n2.label}</span>
                              {#if n2.badge}
                                <span class="ym-n-badge">{n2.badge}</span>
                              {/if}
                            </button>
                          </div>

                          {#if hasKids2 && open2}
                            <div class="ym-n-kids is-lvl3">
                              {#each n2.children as n3 (n3.id)}
                                <div class="ym-n-row is-lvl3" class:is-active={selectedPath === n3.id}>
                                  <button
                                    type="button"
                                    class="ym-n-btn"
                                    onclick={() => selectNode(n3.id, n2.id)}
                                    title={n3.label}
                                  >
                                    <span class="ym-n-label">{n3.label}</span>
                                    {#if n3.badge}
                                      <span class="ym-n-badge">{n3.badge}</span>
                                    {/if}
                                  </button>
                                </div>
                              {/each}
                            </div>
                          {/if}
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          </aside>

          <!-- Right Form Editor Pane -->
          <div class="ym-form-pane">
            <!-- 1. SETTINGS -->
            {#if selectedPath === "settings"}
              <div class="ym-pane-head">
                <div>
                  <h4>基础设置 <code>settings</code></h4>
                  <p>CLI 执行路径、轮询频率与主题配置</p>
                </div>
              </div>
              <div class="ym-form-card">
                <div class="ym-form-grid">
                  <label class="ym-form-field">
                    <span>AWS CLI 路径 <code>awsCliPath</code></span>
                    <input
                      class="input"
                      value={draftConfig.settings?.awsCliPath ?? ""}
                      oninput={(e) => mutateConfig((c) => (c.settings.awsCliPath = e.currentTarget.value))}
                    />
                  </label>
                  <label class="ym-form-field">
                    <span>Salesforce CLI 路径 <code>sfCliPath</code></span>
                    <input
                      class="input"
                      value={draftConfig.settings?.sfCliPath ?? ""}
                      oninput={(e) => mutateConfig((c) => (c.settings.sfCliPath = e.currentTarget.value))}
                    />
                  </label>
                  <label class="ym-form-field">
                    <span>AWS 轮询间隔（秒） <code>awsPollIntervalSec</code></span>
                    <input
                      class="input"
                      type="number"
                      min="5"
                      step="5"
                      value={draftConfig.settings?.awsPollIntervalSec ?? 60}
                      oninput={(e) => mutateConfig((c) => (c.settings.awsPollIntervalSec = Number(e.currentTarget.value) || 0))}
                    />
                  </label>
                  <label class="ym-form-field">
                    <span>主题偏好 <code>theme</code></span>
                    <select
                      class="input"
                      value={draftConfig.settings?.theme ?? "auto"}
                      onchange={(e) => mutateConfig((c) => (c.settings.theme = e.currentTarget.value))}
                    >
                      <option value="auto">auto（跟随系统）</option>
                      <option value="dark">dark</option>
                      <option value="light">light</option>
                    </select>
                  </label>
                  <label class="ym-form-field ym-form-wide">
                    <span>API Catalog 文件路径 <code>apiCatalogPath</code>（留空使用内置）</span>
                    <input
                      class="input"
                      value={draftConfig.settings?.apiCatalogPath ?? ""}
                      oninput={(e) => mutateConfig((c) => (c.settings.apiCatalogPath = e.currentTarget.value))}
                    />
                  </label>
                </div>
              </div>

            <!-- 2. LAYOUT -->
            {:else if selectedPath === "layout" || selectedPath === "layout.grid"}
              <div class="ym-pane-head">
                <div>
                  <h4>布局定制 · 全局网格 <code>layout</code></h4>
                  <p>调整主面板的网格总列数与卡片间距</p>
                </div>
                <button type="button" class="btn btn-ghost btn-sm" onclick={addSection}>+ 新增面板</button>
              </div>
              <div class="ym-form-card">
                <div class="ym-form-grid">
                  <label class="ym-form-field">
                    <span>网格列数 <code>columns</code></span>
                    <input
                      class="input"
                      type="number"
                      min="1"
                      max="24"
                      value={draftConfig.layout?.columns ?? 12}
                      oninput={(e) => mutateConfig((c) => (c.layout.columns = Math.max(1, Number(e.currentTarget.value) || 12)))}
                    />
                  </label>
                  <label class="ym-form-field">
                    <span>间距 (px) <code>gap</code></span>
                    <input
                      class="input"
                      type="number"
                      min="0"
                      max="48"
                      value={draftConfig.layout?.gap ?? 16}
                      oninput={(e) => mutateConfig((c) => (c.layout.gap = Math.max(0, Number(e.currentTarget.value) || 0)))}
                    />
                  </label>
                </div>
              </div>

              {#if selectedPath === "layout"}
                <div class="ym-sub-title">面板顺序与列宽概览</div>
                <div class="ym-list-stack">
                  {#each draftConfig.layout.sections as sec, idx (sec.id || idx)}
                    <div class="ym-list-card" class:is-dim={sec.visible === false}>
                      <div class="ym-list-card-head">
                        <code class="ym-pill">{sec.id}</code>
                        <strong>{sec.title}</strong>
                        <span class="ym-muted">{sec.colSpan}/{draftConfig.layout.columns} 列</span>
                        <div class="ym-row-actions">
                          <button type="button" class="ym-mini-btn" disabled={idx === 0} onclick={() => mutateConfig((c) => moveItem(c.layout.sections, idx, -1))} title="上移">↑</button>
                          <button type="button" class="ym-mini-btn" disabled={idx === draftConfig.layout.sections.length - 1} onclick={() => mutateConfig((c) => moveItem(c.layout.sections, idx, 1))} title="下移">↓</button>
                          <button type="button" class="btn btn-ghost btn-sm" onclick={() => selectNode(`layout.sections.${idx}`, "layout.sections")}>编辑</button>
                        </div>
                      </div>
                    </div>
                  {/each}
                </div>
              {/if}

            {:else if selectedPath === "layout.sections"}
              <div class="ym-pane-head">
                <div>
                  <h4>面板列表 <code>layout.sections</code></h4>
                  <p>调整各主模块的顺序、宽度、显示隐藏与默认折叠状态</p>
                </div>
                <button type="button" class="btn btn-primary btn-sm" onclick={addSection}>+ 新增面板</button>
              </div>
              <div class="ym-list-stack">
                {#each draftConfig.layout.sections as sec, idx (sec.id || idx)}
                  <div class="ym-form-card">
                    <div class="ym-card-top">
                      <code class="ym-pill">{sec.id || `item-${idx}`}</code>
                      <div class="ym-row-actions">
                        <button type="button" class="ym-mini-btn" disabled={idx === 0} onclick={() => mutateConfig((c) => moveItem(c.layout.sections, idx, -1))}>↑</button>
                        <button type="button" class="ym-mini-btn" disabled={idx === draftConfig.layout.sections.length - 1} onclick={() => mutateConfig((c) => moveItem(c.layout.sections, idx, 1))}>↓</button>
                        <button type="button" class="ym-del-text" onclick={() => mutateConfig((c) => c.layout.sections.splice(idx, 1))}>删除</button>
                      </div>
                    </div>
                    <div class="ym-form-grid">
                      <label class="ym-form-field">
                        <span>标题 <code>title</code></span>
                        <input class="input" value={sec.title ?? ""} oninput={(e) => mutateConfig((c) => (c.layout.sections[idx].title = e.currentTarget.value))} />
                      </label>
                      <label class="ym-form-field">
                        <span>类型 <code>type</code></span>
                        <select class="input" value={sec.type ?? "aws_sso"} onchange={(e) => mutateConfig((c) => (c.layout.sections[idx].type = e.currentTarget.value))}>
                          <option value="aws_sso">aws_sso</option>
                          <option value="ssm_tunnels">ssm_tunnels</option>
                          <option value="sf_orgs">sf_orgs</option>
                          <option value="firebase">firebase</option>
                        </select>
                      </label>
                      <label class="ym-form-field ym-form-wide">
                        <span>列宽 <code>colSpan</code> ({sec.colSpan ?? 12} / {draftConfig.layout.columns ?? 12})</span>
                        <input type="range" min="1" max={draftConfig.layout.columns ?? 12} value={sec.colSpan ?? 12} oninput={(e) => mutateConfig((c) => (c.layout.sections[idx].colSpan = Number(e.currentTarget.value)))} />
                      </label>
                      <div class="ym-checks ym-form-wide">
                        <label class="ym-switch">
                          <input type="checkbox" checked={sec.visible !== false} onchange={(e) => mutateConfig((c) => (c.layout.sections[idx].visible = e.currentTarget.checked))} />
                          <span>显示该面板 (<code>visible</code>)</span>
                        </label>
                        <label class="ym-switch">
                          <input type="checkbox" checked={!!sec.collapsed} onchange={(e) => mutateConfig((c) => (c.layout.sections[idx].collapsed = e.currentTarget.checked))} />
                          <span>默认折叠 (<code>collapsed</code>)</span>
                        </label>
                      </div>
                    </div>
                  </div>
                {/each}
              </div>

            {:else if selectedPath.startsWith("layout.sections.")}
              {@const idx = Number(pathParts[2])}
              {@const sec = draftConfig.layout.sections[idx]}
              {#if sec}
                <div class="ym-pane-head">
                  <div>
                    <h4>编辑面板 · {sec.title || sec.id}</h4>
                    <p><code>layout.sections[{idx}]</code></p>
                  </div>
                  <button
                    type="button"
                    class="btn btn-ghost btn-sm ym-danger"
                    onclick={() => {
                      mutateConfig((c) => c.layout.sections.splice(idx, 1));
                      selectedPath = "layout.sections";
                    }}
                  >
                    删除此面板
                  </button>
                </div>
                <div class="ym-form-card">
                  <div class="ym-form-grid">
                    <label class="ym-form-field">
                      <span>唯一标识 <code>id</code></span>
                      <input class="input" value={sec.id ?? ""} oninput={(e) => mutateConfig((c) => (c.layout.sections[idx].id = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>类型 <code>type</code></span>
                      <select class="input" value={sec.type ?? "aws_sso"} onchange={(e) => mutateConfig((c) => (c.layout.sections[idx].type = e.currentTarget.value))}>
                        <option value="aws_sso">aws_sso</option>
                        <option value="ssm_tunnels">ssm_tunnels</option>
                        <option value="sf_orgs">sf_orgs</option>
                        <option value="firebase">firebase</option>
                      </select>
                    </label>
                    <label class="ym-form-field ym-form-wide">
                      <span>面板标题 <code>title</code></span>
                      <input class="input" value={sec.title ?? ""} oninput={(e) => mutateConfig((c) => (c.layout.sections[idx].title = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field ym-form-wide">
                      <span>列宽 <code>colSpan</code> ({sec.colSpan ?? 12} / {draftConfig.layout.columns ?? 12})</span>
                      <input type="range" min="1" max={draftConfig.layout.columns ?? 12} value={sec.colSpan ?? 12} oninput={(e) => mutateConfig((c) => (c.layout.sections[idx].colSpan = Number(e.currentTarget.value)))} />
                    </label>
                    <div class="ym-checks ym-form-wide">
                      <label class="ym-switch">
                        <input type="checkbox" checked={sec.visible !== false} onchange={(e) => mutateConfig((c) => (c.layout.sections[idx].visible = e.currentTarget.checked))} />
                        <span>显示 (<code>visible</code>)</span>
                      </label>
                      <label class="ym-switch">
                        <input type="checkbox" checked={!!sec.collapsed} onchange={(e) => mutateConfig((c) => (c.layout.sections[idx].collapsed = e.currentTarget.checked))} />
                        <span>默认折叠 (<code>collapsed</code>)</span>
                      </label>
                    </div>
                  </div>
                </div>
              {/if}

            <!-- 3. PRESETS OVERVIEW -->
            {:else if selectedPath === "presets"}
              <div class="ym-pane-head">
                <div>
                  <h4>预设配置 <code>presets</code></h4>
                  <p>从左侧二级/三级菜单选择具体类别进行表单编辑</p>
                </div>
              </div>
              <div class="ym-summary-grid">
                <button type="button" class="ym-summary-card" onclick={() => selectNode("presets.awsProfiles", "presets")}>
                  <span class="ym-summary-num">{draftConfig.presets.awsProfiles.length}</span>
                  <span>AWS Profiles</span>
                </button>
                <button type="button" class="ym-summary-card" onclick={() => selectNode("presets.ssmTunnels", "presets")}>
                  <span class="ym-summary-num">{draftConfig.presets.ssmTunnels.length}</span>
                  <span>SSM 端口转发</span>
                </button>
                <button type="button" class="ym-summary-card" onclick={() => selectNode("presets.ssmTargets", "presets")}>
                  <span class="ym-summary-num">{draftConfig.presets.ssmTargets.length}</span>
                  <span>跳板机 Targets</span>
                </button>
                <button type="button" class="ym-summary-card" onclick={() => selectNode("presets.ssmRemoteHosts", "presets")}>
                  <span class="ym-summary-num">{draftConfig.presets.ssmRemoteHosts.length}</span>
                  <span>远程主机 Hosts</span>
                </button>
                <button type="button" class="ym-summary-card" onclick={() => selectNode("presets.salesforce.quickPaths", "presets.salesforce")}>
                  <span class="ym-summary-num">{draftConfig.presets.salesforce.quickPaths.length}</span>
                  <span>SF 快捷路径</span>
                </button>
              </div>

            <!-- 3a. AWS PROFILES -->
            {:else if selectedPath === "presets.awsProfiles"}
              <div class="ym-pane-head">
                <div>
                  <h4>AWS Profiles <code>presets.awsProfiles</code></h4>
                  <p>配置常用 SSO Profile 的显示标签、区域与颜色</p>
                </div>
                <button type="button" class="btn btn-primary btn-sm" onclick={addAwsProfile}>+ 新增 Profile</button>
              </div>
              <div class="ym-list-stack">
                {#each draftConfig.presets.awsProfiles as p, idx (idx)}
                  <div class="ym-list-card">
                    <div class="ym-list-card-head">
                      <code class="ym-pill">{p.name}</code>
                      <strong>{p.label}</strong>
                      <span class="ym-muted">{p.region}</span>
                      <div class="ym-row-actions">
                        <button type="button" class="btn btn-ghost btn-sm" onclick={() => selectNode(`presets.awsProfiles.${idx}`, "presets.awsProfiles")}>编辑</button>
                        <button type="button" class="ym-del-text" onclick={() => mutateConfig((c) => c.presets.awsProfiles.splice(idx, 1))}>删除</button>
                      </div>
                    </div>
                  </div>
                {/each}
              </div>

            {:else if selectedPath.startsWith("presets.awsProfiles.")}
              {@const idx = Number(pathParts[2])}
              {@const p = draftConfig.presets.awsProfiles[idx]}
              {#if p}
                <div class="ym-pane-head">
                  <div>
                    <h4>编辑 AWS Profile · {p.label || p.name}</h4>
                    <p><code>presets.awsProfiles[{idx}]</code></p>
                  </div>
                  <button
                    type="button"
                    class="btn btn-ghost btn-sm ym-danger"
                    onclick={() => {
                      mutateConfig((c) => c.presets.awsProfiles.splice(idx, 1));
                      selectedPath = "presets.awsProfiles";
                    }}
                  >
                    删除
                  </button>
                </div>
                <div class="ym-form-card">
                  <div class="ym-form-grid">
                    <label class="ym-form-field">
                      <span>Profile 名称 <code>name</code></span>
                      <input class="input" value={p.name ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.awsProfiles[idx].name = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>显示标签 <code>label</code></span>
                      <input class="input" value={p.label ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.awsProfiles[idx].label = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>默认区域 <code>region</code></span>
                      <input class="input" value={p.region ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.awsProfiles[idx].region = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>徽章颜色 <code>color</code></span>
                      <select class="input" value={p.color ?? "amber"} onchange={(e) => mutateConfig((c) => (c.presets.awsProfiles[idx].color = e.currentTarget.value))}>
                        <option value="amber">amber</option>
                        <option value="blue">blue</option>
                        <option value="green">green</option>
                        <option value="red">red</option>
                        <option value="purple">purple</option>
                        <option value="slate">slate</option>
                      </select>
                    </label>
                    <label class="ym-form-field ym-form-wide">
                      <span>描述 <code>description</code></span>
                      <input class="input" value={p.description ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.awsProfiles[idx].description = e.currentTarget.value))} />
                    </label>
                  </div>
                </div>
              {/if}

            <!-- 3b. SSM TUNNELS -->
            {:else if selectedPath === "presets.ssmTunnels"}
              <div class="ym-pane-head">
                <div>
                  <h4>SSM 端口转发 <code>presets.ssmTunnels</code></h4>
                  <p>配置 RDS / JVM 等预设转发规则</p>
                </div>
                <button type="button" class="btn btn-primary btn-sm" onclick={addSsmTunnel}>+ 新增转发</button>
              </div>
              <div class="ym-list-stack">
                {#each draftConfig.presets.ssmTunnels as tn, idx (tn.id || idx)}
                  <div class="ym-list-card">
                    <div class="ym-list-card-head">
                      <code class="ym-pill">:{tn.localPort}</code>
                      <strong>{tn.label || tn.id}</strong>
                      <span class="ym-muted">{tn.profile} → :{tn.remotePort}</span>
                      <div class="ym-row-actions">
                        <button type="button" class="btn btn-ghost btn-sm" onclick={() => selectNode(`presets.ssmTunnels.${idx}`, "presets.ssmTunnels")}>编辑</button>
                        <button type="button" class="ym-del-text" onclick={() => mutateConfig((c) => c.presets.ssmTunnels.splice(idx, 1))}>删除</button>
                      </div>
                    </div>
                  </div>
                {/each}
              </div>

            {:else if selectedPath.startsWith("presets.ssmTunnels.")}
              {@const idx = Number(pathParts[2])}
              {@const tn = draftConfig.presets.ssmTunnels[idx]}
              {#if tn}
                <div class="ym-pane-head">
                  <div>
                    <h4>编辑 SSM 转发 · {tn.label || tn.id}</h4>
                    <p><code>presets.ssmTunnels[{idx}]</code></p>
                  </div>
                  <button
                    type="button"
                    class="btn btn-ghost btn-sm ym-danger"
                    onclick={() => {
                      mutateConfig((c) => c.presets.ssmTunnels.splice(idx, 1));
                      selectedPath = "presets.ssmTunnels";
                    }}
                  >
                    删除
                  </button>
                </div>
                <div class="ym-form-card">
                  <div class="ym-form-grid">
                    <label class="ym-form-field">
                      <span>唯一标识 <code>id</code></span>
                      <input class="input" value={tn.id ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.ssmTunnels[idx].id = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>显示名称 <code>label</code></span>
                      <input class="input" value={tn.label ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.ssmTunnels[idx].label = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>AWS Profile <code>profile</code></span>
                      <input class="input" value={tn.profile ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.ssmTunnels[idx].profile = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>区域 <code>region</code></span>
                      <input class="input" value={tn.region ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.ssmTunnels[idx].region = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>跳板机实例 ID <code>target</code></span>
                      <input class="input" value={tn.target ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.ssmTunnels[idx].target = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>Document Name <code>documentName</code></span>
                      <input class="input" value={tn.documentName ?? ""} placeholder="留空自动判断" oninput={(e) => mutateConfig((c) => {
                        const v = e.currentTarget.value;
                        if (v) c.presets.ssmTunnels[idx].documentName = v;
                        else delete c.presets.ssmTunnels[idx].documentName;
                      })} />
                    </label>
                    <label class="ym-form-field ym-form-wide">
                      <span>远程主机 <code>remoteHost</code>（本地端口转发可留空）</span>
                      <input class="input" value={tn.remoteHost ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.ssmTunnels[idx].remoteHost = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>远程端口 <code>remotePort</code></span>
                      <input class="input" type="number" value={tn.remotePort ?? 3306} oninput={(e) => mutateConfig((c) => (c.presets.ssmTunnels[idx].remotePort = Number(e.currentTarget.value) || 0))} />
                    </label>
                    <label class="ym-form-field">
                      <span>本地端口 <code>localPort</code></span>
                      <input class="input" type="number" value={tn.localPort ?? 3305} oninput={(e) => mutateConfig((c) => (c.presets.ssmTunnels[idx].localPort = Number(e.currentTarget.value) || 0))} />
                    </label>
                    <label class="ym-form-field ym-form-wide">
                      <span>备注 <code>notes</code></span>
                      <input class="input" value={tn.notes ?? ""} oninput={(e) => mutateConfig((c) => (c.presets.ssmTunnels[idx].notes = e.currentTarget.value))} />
                    </label>
                  </div>
                </div>
              {/if}

            <!-- 3c. SSM TARGETS / REMOTE HOSTS -->
            {:else if selectedPath === "presets.ssmTargets" || selectedPath === "presets.ssmRemoteHosts"}
              {@const isTarget = selectedPath === "presets.ssmTargets"}
              {@const listKey = isTarget ? "ssmTargets" : "ssmRemoteHosts"}
              {@const list = draftConfig.presets[listKey]}
              <div class="ym-pane-head">
                <div>
                  <h4>{isTarget ? "跳板机列表" : "远程主机列表"} <code>presets.{listKey}</code></h4>
                  <p>供新建端口转发时快速下拉选择</p>
                </div>
                <button
                  type="button"
                  class="btn btn-primary btn-sm"
                  onclick={() => mutateConfig((c) => c.presets[listKey].push({ value: "", label: "", port: isTarget ? null : 3306, region: "ap-northeast-1", accountId: "" }))}
                >
                  + 新增项
                </button>
              </div>
              <div class="ym-list-stack">
                {#each list as item, idx (idx)}
                  <div class="ym-form-card">
                    <div class="ym-card-top">
                      <code class="ym-pill">#{idx + 1}</code>
                      <button type="button" class="ym-del-text" onclick={() => mutateConfig((c) => c.presets[listKey].splice(idx, 1))}>删除</button>
                    </div>
                    <div class="ym-form-grid">
                      <label class="ym-form-field ym-form-wide">
                        <span>{isTarget ? "EC2 实例 ID" : "主机地址"} <code>value</code></span>
                        <input class="input" value={item.value ?? ""} oninput={(e) => mutateConfig((c) => (c.presets[listKey][idx].value = e.currentTarget.value))} />
                      </label>
                      <label class="ym-form-field">
                        <span>显示标签 <code>label</code></span>
                        <input class="input" value={item.label ?? ""} oninput={(e) => mutateConfig((c) => (c.presets[listKey][idx].label = e.currentTarget.value))} />
                      </label>
                      <label class="ym-form-field">
                        <span>端口 <code>port</code></span>
                        <input class="input" type="number" value={item.port ?? ""} placeholder="可选" oninput={(e) => mutateConfig((c) => (c.presets[listKey][idx].port = e.currentTarget.value === "" ? null : Number(e.currentTarget.value)))} />
                      </label>
                      <label class="ym-form-field">
                        <span>区域 <code>region</code></span>
                        <input class="input" value={item.region ?? ""} placeholder="可选" oninput={(e) => mutateConfig((c) => (c.presets[listKey][idx].region = e.currentTarget.value || null))} />
                      </label>
                      <label class="ym-form-field">
                        <span>AWS 账号 ID <code>accountId</code></span>
                        <input class="input" value={item.accountId ?? ""} oninput={(e) => mutateConfig((c) => (c.presets[listKey][idx].accountId = e.currentTarget.value))} />
                      </label>
                    </div>
                  </div>
                {/each}
              </div>

            <!-- 3e. FIREBASE -->
            {:else if selectedPath === "presets.firebase"}
              <div class="ym-pane-head">
                <div>
                  <h4>Firebase 预设 <code>presets.firebase</code></h4>
                  <p>优先从此处读取证书文件路径（留空时回退到 Connection 设置）</p>
                </div>
              </div>
              <div class="ym-form-card">
                <div class="ym-form-grid">
                  <label class="ym-form-field ym-form-wide">
                    <span>证书 JSON 路径 <code>credentialsPath</code>（多环境用 <code>;</code> 或换行分隔，支持 <code>env=路径</code>）</span>
                    <input
                      class="input ym-mono"
                      value={draftConfig.presets.firebase?.credentialsPath ?? ""}
                      placeholder="yobuzo-app=C:\path\to\app.json;yobuzo-dev=C:\path\to\dev.json"
                      oninput={(e) => mutateConfig((c) => (c.presets.firebase.credentialsPath = e.currentTarget.value))}
                    />
                  </label>
                  <label class="ym-form-field ym-form-wide">
                    <span>Web API Key <code>webApiKey</code>（供手机测试号换取 idToken）</span>
                    <input
                      class="input ym-mono"
                      value={draftConfig.presets.firebase?.webApiKey ?? ""}
                      placeholder="AIzaSy..."
                      oninput={(e) => mutateConfig((c) => (c.presets.firebase.webApiKey = e.currentTarget.value))}
                    />
                  </label>
                  <label class="ym-form-field">
                    <span>默认测试手机号 <code>testPhone</code></span>
                    <input
                      class="input ym-mono"
                      value={draftConfig.presets.firebase?.testPhone ?? ""}
                      placeholder="+819012345678"
                      oninput={(e) => mutateConfig((c) => (c.presets.firebase.testPhone = e.currentTarget.value))}
                    />
                  </label>
                  <label class="ym-form-field">
                    <span>默认固定验证码 <code>testCode</code></span>
                    <input
                      class="input ym-mono"
                      value={draftConfig.presets.firebase?.testCode ?? ""}
                      placeholder="123456"
                      oninput={(e) => mutateConfig((c) => (c.presets.firebase.testCode = e.currentTarget.value))}
                    />
                  </label>
                </div>
              </div>

            <!-- 3d. SALESFORCE -->
            {:else if selectedPath === "presets.salesforce" || selectedPath === "presets.salesforce.base"}
              <div class="ym-pane-head">
                <div>
                  <h4>Salesforce 预设 · 基础选项</h4>
                  <p><code>presets.salesforce</code></p>
                </div>
              </div>
              <div class="ym-form-card">
                <div class="ym-form-grid">
                  <label class="ym-form-field ym-form-wide">
                    <span>默认打开路径 <code>defaultOpenPath</code></span>
                    <input class="input" value={draftConfig.presets.salesforce.defaultOpenPath ?? ""} placeholder="/lightning/setup/SetupOneHome/home" oninput={(e) => mutateConfig((c) => (c.presets.salesforce.defaultOpenPath = e.currentTarget.value))} />
                  </label>
                  <label class="ym-form-field ym-form-wide">
                    <span>置顶别名 <code>pinnedAliases</code>（逗号分隔）</span>
                    <input class="input" value={(draftConfig.presets.salesforce.pinnedAliases || []).join(", ")} oninput={(e) => mutateConfig((c) => (c.presets.salesforce.pinnedAliases = e.currentTarget.value.split(",").map((s) => s.trim()).filter(Boolean)))} />
                  </label>
                  <div class="ym-checks ym-form-wide">
                    <label class="ym-switch">
                      <input type="checkbox" checked={!!draftConfig.presets.salesforce.hideExpiredScratch} onchange={(e) => mutateConfig((c) => (c.presets.salesforce.hideExpiredScratch = e.currentTarget.checked))} />
                      <span>隐藏已过期 Scratch Org (<code>hideExpiredScratch</code>)</span>
                    </label>
                  </div>
                </div>
              </div>

            {:else if selectedPath === "presets.salesforce.customLoginUrls" || selectedPath === "presets.salesforce.quickPaths"}
              {@const isLogin = selectedPath.endsWith("customLoginUrls")}
              {@const key = isLogin ? "customLoginUrls" : "quickPaths"}
              {@const valField = isLogin ? "url" : "path"}
              {@const list = draftConfig.presets.salesforce[key]}
              <div class="ym-pane-head">
                <div>
                  <h4>Salesforce · {isLogin ? "自定义登录地址" : "快捷路径"}</h4>
                  <p><code>presets.salesforce.{key}</code></p>
                </div>
                <button
                  type="button"
                  class="btn btn-primary btn-sm"
                  onclick={() => mutateConfig((c) => c.presets.salesforce[key].push({ label: "", [valField]: "" }))}
                >
                  + 新增项
                </button>
              </div>
              <div class="ym-list-stack">
                {#each list as item, idx (idx)}
                  <div class="ym-kv-card">
                    <input class="input" value={item.label ?? ""} placeholder="标签" oninput={(e) => mutateConfig((c) => (c.presets.salesforce[key][idx].label = e.currentTarget.value))} />
                    <input class="input ym-mono" value={item[valField] ?? ""} placeholder={isLogin ? "https://..." : "/lightning/..."} oninput={(e) => mutateConfig((c) => (c.presets.salesforce[key][idx][valField] = e.currentTarget.value))} />
                    <button type="button" class="ym-del-text" onclick={() => mutateConfig((c) => c.presets.salesforce[key].splice(idx, 1))}>删除</button>
                  </div>
                {/each}
              </div>

            <!-- 4. MONITOR BOARDS -->
            {:else if selectedPath === "monitorBoards"}
              <div class="ym-pane-head">
                <div>
                  <h4>监控看板 <code>monitorBoards</code></h4>
                  <p>按 AWS Profile 管理监控面板与组件</p>
                </div>
              </div>
              <div class="ym-inline-add">
                <input class="input" bind:value={newBoardName} placeholder="输入新 Profile 名称 (如 new-dev)" onkeydown={(e) => e.key === "Enter" && addBoard()} />
                <button type="button" class="btn btn-primary btn-sm" onclick={addBoard} disabled={!newBoardName.trim()}>+ 新增看板</button>
              </div>
              <div class="ym-summary-grid">
                {#each boardKeys as env (env)}
                  <button type="button" class="ym-summary-card" onclick={() => selectNode(`monitorBoards.${env}`, "monitorBoards")}>
                    <span class="ym-summary-num">{draftConfig.monitorBoards[env]?.widgets?.length ?? 0}</span>
                    <span>{env}</span>
                    <small class="ym-muted">{draftConfig.monitorBoards[env]?.region || "-"} · {draftConfig.monitorBoards[env]?.hours ?? 24}h</small>
                  </button>
                {/each}
              </div>

            {:else if pathParts[0] === "monitorBoards" && pathParts.length === 2}
              {@const env = pathParts[1]}
              {@const board = draftConfig.monitorBoards[env]}
              {#if board}
                <div class="ym-pane-head">
                  <div>
                    <h4>监控看板 · {env}</h4>
                    <p><code>monitorBoards.{env}</code></p>
                  </div>
                  <div class="ym-row-actions">
                    <button type="button" class="btn btn-primary btn-sm" onclick={() => addWidget(env)}>+ 新增组件</button>
                    <button
                      type="button"
                      class="btn btn-ghost btn-sm ym-danger"
                      onclick={() => {
                        mutateConfig((c) => delete c.monitorBoards[env]);
                        selectedPath = "monitorBoards";
                      }}
                    >
                      删除看板
                    </button>
                  </div>
                </div>
                <div class="ym-form-card">
                  <div class="ym-form-grid">
                    <label class="ym-form-field">
                      <span>区域 <code>region</code></span>
                      <input class="input" value={board.region ?? ""} oninput={(e) => mutateConfig((c) => (c.monitorBoards[env].region = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>默认时间跨度（小时） <code>hours</code></span>
                      <input class="input" type="number" min="1" value={board.hours ?? 24} oninput={(e) => mutateConfig((c) => (c.monitorBoards[env].hours = Number(e.currentTarget.value) || 24))} />
                    </label>
                  </div>
                </div>
                <div class="ym-sub-title">看板组件 ({board.widgets?.length ?? 0})</div>
                <div class="ym-list-stack">
                  {#each board.widgets || [] as w, idx (w.id || idx)}
                    <div class="ym-list-card">
                      <div class="ym-list-card-head">
                        <code class="ym-pill">{w.kind}</code>
                        <strong>{w.title}</strong>
                        <span class="ym-muted">colSpan {w.colSpan}</span>
                        <div class="ym-row-actions">
                          <button type="button" class="ym-mini-btn" disabled={idx === 0} onclick={() => mutateConfig((c) => moveItem(c.monitorBoards[env].widgets, idx, -1))}>↑</button>
                          <button type="button" class="ym-mini-btn" disabled={idx === board.widgets.length - 1} onclick={() => mutateConfig((c) => moveItem(c.monitorBoards[env].widgets, idx, 1))}>↓</button>
                          <button type="button" class="btn btn-ghost btn-sm" onclick={() => selectNode(`monitorBoards.${env}.widgets.${idx}`, `monitorBoards.${env}`)}>编辑</button>
                        </div>
                      </div>
                    </div>
                  {/each}
                </div>
              {/if}

            {:else if pathParts[0] === "monitorBoards" && pathParts[2] === "widgets"}
              {@const env = pathParts[1]}
              {@const idx = Number(pathParts[3])}
              {@const w = draftConfig.monitorBoards[env]?.widgets?.[idx]}
              {#if w}
                <div class="ym-pane-head">
                  <div>
                    <h4>编辑监控组件 · {w.title || w.id}</h4>
                    <p><code>monitorBoards.{env}.widgets[{idx}]</code></p>
                  </div>
                  <button
                    type="button"
                    class="btn btn-ghost btn-sm ym-danger"
                    onclick={() => {
                      mutateConfig((c) => c.monitorBoards[env].widgets.splice(idx, 1));
                      selectedPath = `monitorBoards.${env}`;
                    }}
                  >
                    删除组件
                  </button>
                </div>
                <div class="ym-form-card">
                  <div class="ym-form-grid">
                    <label class="ym-form-field">
                      <span>组件 ID <code>id</code></span>
                      <input class="input" value={w.id ?? ""} oninput={(e) => mutateConfig((c) => (c.monitorBoards[env].widgets[idx].id = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>组件类型 <code>kind</code></span>
                      <select class="input" value={w.kind ?? "cloudwatch_metric"} onchange={(e) => mutateConfig((c) => (c.monitorBoards[env].widgets[idx].kind = e.currentTarget.value))}>
                        {#each WIDGET_KINDS as wk}
                          <option value={wk.value}>{wk.label}</option>
                        {/each}
                      </select>
                    </label>
                    <label class="ym-form-field ym-form-wide">
                      <span>标题 <code>title</code></span>
                      <input class="input" value={w.title ?? ""} oninput={(e) => mutateConfig((c) => (c.monitorBoards[env].widgets[idx].title = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>副标题 <code>subtitle</code></span>
                      <input class="input" value={w.subtitle ?? ""} oninput={(e) => mutateConfig((c) => (c.monitorBoards[env].widgets[idx].subtitle = e.currentTarget.value))} />
                    </label>
                    <label class="ym-form-field">
                      <span>列宽 <code>colSpan</code></span>
                      <input class="input" type="number" min="1" max="60" value={w.colSpan ?? 6} oninput={(e) => mutateConfig((c) => (c.monitorBoards[env].widgets[idx].colSpan = Number(e.currentTarget.value) || 6))} />
                    </label>
                  </div>
                </div>
                <div class="ym-form-card">
                  <DynamicFieldsForm
                    title="组件参数 (config)"
                    data={w.config || {}}
                    onChange={(next) => mutateConfig((c) => (c.monitorBoards[env].widgets[idx].config = next))}
                  />
                </div>
              {/if}

            <!-- 5. PLAYGROUND -->
            {:else if selectedPath === "playground" || selectedPath === "playground.scripts"}
              <div class="ym-pane-head">
                <div>
                  <h4>API Playground · 脚本与目录 <code>playground</code></h4>
                  <p>指定扫描脚本与 api-catalog.json 输出路径</p>
                </div>
              </div>
              <div class="ym-form-card">
                <div class="ym-form-grid">
                  <label class="ym-form-field ym-form-wide">
                    <span>扫描脚本路径 <code>scriptPath</code></span>
                    <input class="input ym-mono" value={draftConfig.playground?.scriptPath ?? ""} oninput={(e) => mutateConfig((c) => (c.playground.scriptPath = e.currentTarget.value))} />
                  </label>
                  <label class="ym-form-field ym-form-wide">
                    <span>Catalog 路径 <code>catalogPath</code>（留空使用内置）</span>
                    <input class="input ym-mono" value={draftConfig.playground?.catalogPath ?? ""} oninput={(e) => mutateConfig((c) => (c.playground.catalogPath = e.currentTarget.value))} />
                  </label>
                </div>
              </div>

              {#if selectedPath === "playground"}
                <div class="ym-sub-title">各项目根目录</div>
                <div class="ym-form-card">
                  <div class="ym-form-grid">
                    {#each Object.keys(PLAYGROUND_PATH_LABELS) as pk}
                      <label class="ym-form-field ym-form-wide">
                        <span>{PLAYGROUND_PATH_LABELS[pk]} <code>{pk}</code></span>
                        <input class="input ym-mono" value={draftConfig.playground?.paths?.[pk] ?? ""} oninput={(e) => mutateConfig((c) => (c.playground.paths[pk] = e.currentTarget.value))} />
                      </label>
                    {/each}
                  </div>
                </div>
              {/if}

            {:else if selectedPath === "playground.paths"}
              <div class="ym-pane-head">
                <div>
                  <h4>API Playground · 项目根目录 <code>playground.paths</code></h4>
                  <p>生成 API 目录时扫描的本地仓库目录</p>
                </div>
              </div>
              <div class="ym-form-card">
                <div class="ym-form-grid">
                  {#each Object.keys(PLAYGROUND_PATH_LABELS) as pk}
                    <label class="ym-form-field ym-form-wide">
                      <span>{PLAYGROUND_PATH_LABELS[pk]} <code>{pk}</code></span>
                      <input class="input ym-mono" value={draftConfig.playground?.paths?.[pk] ?? ""} oninput={(e) => mutateConfig((c) => (c.playground.paths[pk] = e.currentTarget.value))} />
                    </label>
                  {/each}
                </div>
              </div>

            <!-- 6. CUSTOM FALLBACK -->
            {:else if selectedPath.startsWith("custom.")}
              {@const customKey = selectedPath.slice(7)}
              <div class="ym-pane-head">
                <div>
                  <h4>自定义段 <code>{customKey}</code></h4>
                </div>
              </div>
              <div class="ym-form-card">
                <DynamicFieldsForm
                  data={draftConfig[customKey] || {}}
                  onChange={(next) => mutateConfig((c) => (c[customKey] = next))}
                />
              </div>
            {/if}
          </div>
        </div>
      {:else}
        <!-- Source Code Editor View -->
        <div class="ym-source-wrap">
          <div class="ym-toolbar ym-source-toolbar">
            <div class="ym-jump-chips">
              {#each sections as sec (sec.name)}
                <button
                  type="button"
                  class="ym-jump-chip"
                  style="--sec-accent: {sec.meta.accent};"
                  onclick={() => jumpToSourceLine(sec.startLine)}
                  title="跳至 L{sec.startLine}"
                >
                  <span class="ym-chip-dot"></span>{sec.name}
                </button>
              {/each}
            </div>

            <div class="ym-source-tools">
              <div class="ym-find-box">
                <input
                  class="input ym-find-input"
                  bind:value={sourceSearch}
                  placeholder="查找..."
                  oninput={() => (sourceMatchIdx = 0)}
                  onkeydown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      stepSourceMatch(e.shiftKey ? -1 : 1);
                    }
                  }}
                />
                {#if sourceSearch.trim()}
                  <span class="ym-find-count">
                    {sourceMatches.length > 0 ? `${sourceMatchIdx + 1}/${sourceMatches.length}` : "0"}
                  </span>
                  <button type="button" class="ym-mini-btn" onclick={() => stepSourceMatch(-1)} title="上一个">↑</button>
                  <button type="button" class="ym-mini-btn" onclick={() => stepSourceMatch(1)} title="下一个">↓</button>
                {/if}
              </div>

              <button
                type="button"
                class="btn btn-ghost btn-sm"
                class:is-toggled={wrapLines}
                onclick={() => (wrapLines = !wrapLines)}
                title="切换自动换行"
              >
                换行
              </button>
              <button type="button" class="btn btn-ghost btn-sm" onclick={copyYaml}>
                {copied ? "已复制" : "复制"}
              </button>
              {#if isDirty}
                <button type="button" class="btn btn-ghost btn-sm" onclick={revertDraft}>
                  还原
                </button>
              {/if}
            </div>
          </div>

          {#if issues.length > 0}
            <div class="ym-issues-bar">
              {#each issues as iss}
                <button
                  type="button"
                  class="ym-issue-item"
                  class:is-error={iss.level === "error"}
                  onclick={() => jumpToSourceLine(iss.line)}
                >
                  L{iss.line}: {iss.message}
                </button>
              {/each}
            </div>
          {/if}

          <div class="ym-editor-shell" class:is-wrap={wrapLines}>
            <div class="ym-gutter" bind:this={gutterEl} aria-hidden="true">
              {#each rawLines as _, i}
                <div class="ym-ln" class:is-current={i + 1 === cursorLine}>{i + 1}</div>
              {/each}
            </div>
            <div class="ym-code-area">
              <pre class="ym-highlight" bind:this={highlightEl} aria-hidden="true">{@html highlightedHtml}</pre>
              <textarea
                bind:this={textareaEl}
                class="ym-textarea"
                bind:value={draftYaml}
                spellcheck="false"
                wrap={wrapLines ? "soft" : "off"}
                oninput={() => (sourceEdited = true)}
                onscroll={syncScroll}
                onclick={updateCursorPos}
                onkeyup={updateCursorPos}
                onkeydown={handleSourceKeydown}
              ></textarea>
            </div>
          </div>

          <div class="ym-status-bar">
            <span>行 {cursorLine}, 列 {cursorCol}</span>
            <span>共 {lineCount} 行 · {draftYaml.length} 字符</span>
            <span class="ym-status-hint">Tab 缩进 2 空格 · Ctrl/⌘+S 保存</span>
          </div>
        </div>
      {/if}

      <!-- Footer -->
      <div class="modal-footer ym-footer">
        <div class="ym-footer-left">
          {#if isDirty}
            <span class="ym-footer-note">有未保存的修改（保存时会经后端校验并热更新）</span>
          {:else}
            <span class="ym-footer-note">表单与 YAML 源码双向同步</span>
          {/if}
        </div>
        <div class="ym-footer-right">
          <button type="button" class="btn btn-ghost" onclick={onClose}>{t("cancel")}</button>
          <button
            type="button"
            class="btn btn-primary"
            onclick={() => onSaveYaml(draftYaml)}
            disabled={saving}
          >
            {saving ? t("saving") : t("cfgSaveBtn")}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .ym-card {
    --ym-bg: #0f131b;
    --ym-surface: #151b26;
    --ym-surface-2: #1c2433;
    --ym-code-bg: #0b0e14;
    --ym-key-top: #7dd3fc;
    --ym-key: #93c5fd;
    --ym-str: #86efac;
    --ym-num: #fbbf24;
    --ym-bool: #c4b5fd;
    --ym-null: #94a3b8;
    --ym-punct: #64748b;
    --ym-comment: #6b7280;
    --ym-dash: #38bdf8;
    --ym-match-bg: rgba(250, 204, 21, 0.18);
    --ym-match-active: rgba(250, 204, 21, 0.34);
    --ym-line-active: rgba(148, 163, 184, 0.09);

    width: min(1120px, 96vw);
    height: min(88vh, 860px);
    max-height: 92vh;
    background: var(--ym-bg);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 12px;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.42);
    overflow: hidden;
  }

  @media (prefers-color-scheme: light) {
    .ym-card {
      --ym-bg: #f8fafc;
      --ym-surface: #ffffff;
      --ym-surface-2: #f1f5f9;
      --ym-code-bg: #ffffff;
      --ym-key-top: #0369a1;
      --ym-key: #1d4ed8;
      --ym-str: #15803d;
      --ym-num: #b45309;
      --ym-bool: #6d28d9;
      --ym-null: #64748b;
      --ym-punct: #64748b;
      --ym-comment: #94a3b8;
      --ym-dash: #0284c7;
      --ym-match-bg: rgba(250, 204, 21, 0.25);
      --ym-match-active: rgba(245, 158, 11, 0.42);
      --ym-line-active: rgba(59, 130, 246, 0.06);
      box-shadow: 0 24px 64px rgba(15, 23, 42, 0.18);
    }
  }

  .ym-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 16px;
    background: var(--ym-surface);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .ym-title-group {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .ym-title-group h3 {
    margin: 0;
    font-size: 14.5px;
    font-weight: 600;
  }

  .ym-dirty-badge {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 999px;
    background: rgba(245, 158, 11, 0.16);
    color: #f59e0b;
    border: 1px solid rgba(245, 158, 11, 0.35);
    font-weight: 500;
  }

  .ym-issue-badge {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 999px;
    background: rgba(239, 68, 68, 0.12);
    color: #ef4444;
    border: 1px solid rgba(239, 68, 68, 0.3);
    cursor: pointer;
  }

  .ym-header-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ym-mode-switch {
    display: inline-flex;
    padding: 2px;
    border-radius: 7px;
    background: var(--ym-surface-2);
    border: 1px solid var(--border);
  }

  .ym-mode-btn {
    border: none;
    background: transparent;
    color: var(--muted);
    font-size: 12px;
    padding: 4px 10px;
    border-radius: 5px;
    cursor: pointer;
  }

  .ym-mode-btn.is-active {
    background: var(--accent, #3b82f6);
    color: #ffffff;
    font-weight: 500;
  }

  .ym-path-bar {
    padding: 6px 16px;
    background: var(--ym-surface-2);
    border-bottom: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex-shrink: 0;
  }

  .ym-path-summary {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11.5px;
  }

  .ym-path-tag {
    color: var(--muted);
    flex-shrink: 0;
  }

  .ym-path-code {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
    opacity: 0.9;
  }

  .ym-link-btn {
    border: none;
    background: transparent;
    color: var(--accent, #3b82f6);
    font-size: 11.5px;
    cursor: pointer;
    padding: 2px 4px;
    flex-shrink: 0;
  }

  .ym-path-edit {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .ym-path-input {
    flex: 1;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
    padding: 4px 8px;
  }

  .ym-error-bar {
    padding: 6px 16px;
    font-size: 12px;
    color: #ef4444;
    background: rgba(239, 68, 68, 0.1);
    border-bottom: 1px solid rgba(239, 68, 68, 0.3);
    flex-shrink: 0;
  }

  /* 3-level Tree Layout */
  .ym-visual-layout {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .ym-nav {
    width: 248px;
    flex-shrink: 0;
    border-right: 1px solid var(--border);
    background: var(--ym-surface);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .ym-nav-filter {
    margin: 8px 8px 4px;
    font-size: 11.5px;
    padding: 5px 8px;
  }

  .ym-tree-nav {
    flex: 1;
    overflow-y: auto;
    padding: 4px 6px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ym-n-row {
    display: flex;
    align-items: center;
    border-radius: 6px;
    gap: 1px;
  }

  .ym-n-row:hover {
    background: var(--ym-surface-2);
  }

  .ym-n-row.is-active {
    background: color-mix(in srgb, var(--accent, #3b82f6) 16%, transparent);
    color: var(--accent, #3b82f6);
  }

  .ym-n-caret {
    width: 18px;
    height: 24px;
    flex-shrink: 0;
    border: none;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
    font-size: 10px;
    padding: 0;
  }

  .ym-n-caret-spacer {
    width: 18px;
    flex-shrink: 0;
  }

  .ym-n-btn {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    border: none;
    background: transparent;
    color: inherit;
    font-size: 12px;
    padding: 5px 6px 5px 2px;
    cursor: pointer;
    text-align: left;
  }

  .ym-n-row.is-active .ym-n-btn {
    font-weight: 600;
  }

  .ym-n-row.is-lvl2 .ym-n-btn {
    font-size: 11.5px;
  }

  .ym-n-row.is-lvl3 .ym-n-btn {
    font-size: 11.2px;
    padding-left: 6px;
    opacity: 0.92;
  }

  .ym-n-kids {
    padding-left: 12px;
    border-left: 1px dashed color-mix(in srgb, var(--border) 70%, transparent);
    margin-left: 9px;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .ym-n-kids.is-lvl3 {
    padding-left: 8px;
    margin-left: 10px;
  }

  .ym-nav-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .ym-n-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ym-n-badge {
    font-size: 10px;
    color: var(--muted);
    background: var(--ym-surface-2);
    padding: 0 5px;
    border-radius: 999px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    flex-shrink: 0;
  }

  /* Right Form Pane */
  .ym-form-pane {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 14px 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .ym-pane-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .ym-pane-head h4 {
    margin: 0;
    font-size: 14.5px;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ym-pane-head h4 code,
  .ym-pane-head p code {
    font-size: 11px;
    color: var(--ym-key-top);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-weight: 400;
  }

  .ym-pane-head p {
    margin: 3px 0 0;
    font-size: 11.5px;
    color: var(--muted);
  }

  .ym-form-card {
    background: var(--ym-surface);
    border: 1px solid var(--border);
    border-radius: 9px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .ym-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .ym-form-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px 14px;
  }

  .ym-form-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    color: var(--muted);
  }

  .ym-form-field code {
    color: var(--ym-key);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 10.5px;
  }

  .ym-form-field input[type="range"] {
    accent-color: var(--accent, #3b82f6);
  }

  .ym-form-wide {
    grid-column: 1 / -1;
  }

  .ym-mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
  }

  .ym-checks {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
    padding-top: 4px;
  }

  .ym-switch {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text);
    cursor: pointer;
  }

  .ym-switch code {
    color: var(--ym-key);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
  }

  .ym-sub-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--muted);
    margin-top: 2px;
  }

  .ym-list-stack {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ym-list-card {
    background: var(--ym-surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 8px 12px;
  }

  .ym-list-card.is-dim {
    opacity: 0.55;
  }

  .ym-list-card-head {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }

  .ym-list-card-head strong {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ym-pill {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--ym-surface-2);
    color: var(--ym-key-top);
    flex-shrink: 0;
  }

  .ym-muted {
    color: var(--muted);
    font-size: 11px;
  }

  .ym-row-actions {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .ym-del-text {
    border: none;
    background: transparent;
    color: #ef4444;
    font-size: 11.5px;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 4px;
  }

  .ym-del-text:hover {
    background: rgba(239, 68, 68, 0.1);
  }

  :global(.btn.ym-danger) {
    color: #ef4444;
  }

  .ym-kv-card {
    display: grid;
    grid-template-columns: 180px minmax(0, 1fr) auto;
    gap: 8px;
    align-items: center;
    background: var(--ym-surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 8px 10px;
  }

  .ym-inline-add {
    display: flex;
    gap: 8px;
    max-width: 420px;
  }

  .ym-summary-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 10px;
  }

  .ym-summary-card {
    background: var(--ym-surface);
    border: 1px solid var(--border);
    border-radius: 9px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    cursor: pointer;
    color: var(--text);
    text-align: left;
  }

  .ym-summary-card:hover {
    border-color: var(--accent, #3b82f6);
  }

  .ym-summary-num {
    font-size: 20px;
    font-weight: 700;
    color: var(--ym-key-top);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  /* Source editor */
  .ym-toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--ym-surface);
    flex-shrink: 0;
  }

  .ym-source-wrap {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .ym-source-toolbar {
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 10px;
  }

  .ym-jump-chips {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
  }

  .ym-jump-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: 1px solid var(--border);
    background: var(--ym-surface-2);
    color: var(--text);
    font-size: 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    padding: 2px 7px;
    border-radius: 999px;
    cursor: pointer;
  }

  .ym-chip-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--sec-accent);
  }

  .ym-source-tools {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
  }

  .ym-find-box {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .ym-find-input {
    width: 140px;
    padding: 3px 7px;
    font-size: 11.5px;
  }

  .ym-find-count {
    font-size: 10.5px;
    color: var(--muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    min-width: 28px;
    text-align: center;
  }

  .ym-mini-btn {
    border: 1px solid var(--border);
    background: var(--ym-surface-2);
    color: var(--text);
    font-size: 11px;
    width: 22px;
    height: 22px;
    border-radius: 4px;
    cursor: pointer;
    padding: 0;
  }

  .ym-mini-btn:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  :global(.btn.is-toggled) {
    border-color: var(--accent, #3b82f6);
    color: var(--accent, #3b82f6);
  }

  .ym-issues-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 5px 12px;
    background: rgba(245, 158, 11, 0.1);
    border-bottom: 1px solid rgba(245, 158, 11, 0.3);
    flex-shrink: 0;
  }

  .ym-issue-item {
    border: none;
    background: transparent;
    color: #d97706;
    font-size: 11px;
    cursor: pointer;
    padding: 0 4px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .ym-issue-item.is-error {
    color: #ef4444;
  }

  .ym-editor-shell {
    flex: 1;
    min-height: 0;
    display: flex;
    background: var(--ym-code-bg);
    overflow: hidden;
    position: relative;
  }

  .ym-gutter {
    width: 46px;
    flex-shrink: 0;
    padding: 10px 0;
    overflow: hidden;
    background: color-mix(in srgb, var(--ym-surface) 75%, var(--ym-code-bg));
    border-right: 1px solid var(--border);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 12px;
    line-height: 20px;
    text-align: right;
    color: var(--muted);
    user-select: none;
  }

  .ym-ln {
    padding-right: 8px;
    opacity: 0.6;
  }

  .ym-ln.is-current {
    opacity: 1;
    color: var(--ym-key-top);
    font-weight: 600;
  }

  .ym-code-area {
    flex: 1;
    min-width: 0;
    position: relative;
    overflow: hidden;
  }

  .ym-highlight,
  .ym-textarea {
    position: absolute;
    inset: 0;
    margin: 0;
    padding: 10px 12px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 12px;
    line-height: 20px;
    tab-size: 2;
    letter-spacing: 0;
    border: none;
    outline: none;
    box-sizing: border-box;
    white-space: pre;
    overflow: auto;
  }

  .ym-editor-shell.is-wrap .ym-highlight,
  .ym-editor-shell.is-wrap .ym-textarea {
    white-space: pre-wrap;
    word-break: break-all;
  }

  .ym-highlight {
    pointer-events: none;
    color: var(--text);
  }

  .ym-textarea {
    background: transparent;
    color: transparent;
    caret-color: var(--text);
    resize: none;
  }

  .ym-textarea::selection {
    background: rgba(59, 130, 246, 0.32);
  }

  .ym-status-bar {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 4px 12px;
    font-size: 11px;
    color: var(--muted);
    background: var(--ym-surface);
    border-top: 1px solid var(--border);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    flex-shrink: 0;
  }

  .ym-status-hint {
    margin-left: auto;
    opacity: 0.75;
  }

  :global(.ym-line) {
    min-height: 20px;
  }
  :global(.ym-line.is-current) {
    background: var(--ym-line-active);
  }
  :global(.ym-line.is-match) {
    background: var(--ym-match-bg);
  }
  :global(.ym-line.is-match-active) {
    background: var(--ym-match-active);
  }
  :global(.yk-key-top) {
    color: var(--ym-key-top);
    font-weight: 700;
  }
  :global(.yk-key) {
    color: var(--ym-key);
  }
  :global(.yk-str) {
    color: var(--ym-str);
  }
  :global(.yk-num) {
    color: var(--ym-num);
  }
  :global(.yk-bool) {
    color: var(--ym-bool);
    font-weight: 600;
  }
  :global(.yk-null) {
    color: var(--ym-null);
    font-style: italic;
  }
  :global(.yk-punct) {
    color: var(--ym-punct);
  }
  :global(.yk-dash) {
    color: var(--ym-dash);
    font-weight: 600;
  }
  :global(.yk-comment) {
    color: var(--ym-comment);
    font-style: italic;
  }

  .ym-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--ym-surface);
    padding: 10px 16px;
    flex-shrink: 0;
  }

  .ym-footer-note {
    font-size: 11.5px;
    color: var(--muted);
  }

  .ym-footer-right {
    display: flex;
    gap: 8px;
  }
</style>
