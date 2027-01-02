<script>
  import JsonObjectFormNode from "./JsonObjectFormNode.svelte";

  let { store, route, onClose, onNotify } = $props();

  let viewMode = $state("form"); // "form" | "json"
  let activeTab = $state("state");
  let editorText = $state("");
  let originalCatalogText = $state("");
  let originalStateText = $state("");
  let originalMergedText = $state("");
  let saving = $state(false);
  let copied = $state(false);
  let loadedRouteId = $state("");
  let expandSignal = $state(0);
  let collapseSignal = $state(0);

  const TAB_META = {
    state: { label: "保存状态", color: "#8b5cf6", icon: "bookmark" },
    basic: { label: "基本情报", color: "#3b82f6", icon: "info" },
    parameters: { label: "parameters", color: "#10b981", icon: "sliders" },
    requestBody: { label: "requestBody", color: "#f59e0b", icon: "braces" },
    responses: { label: "responses", color: "#06b6d4", icon: "reply" },
    appUsages: { label: "appUsages", color: "#2563eb", icon: "layers" },
    actions: { label: "actions", color: "#7c3aed", icon: "db" },
    tables: { label: "tables", color: "#0d9488", icon: "db" },
    mutationTables: { label: "mutationTables", color: "#ea580c", icon: "db" },
    salesforceCalls: { label: "salesforceCalls", color: "#0284c7", icon: "cloud" },
    lambdaSummaries: { label: "lambdaSummaries", color: "#d97706", icon: "bolt" },
    awsOps: { label: "awsOps", color: "#f97316", icon: "bolt" },
    emailCalls: { label: "emailCalls", color: "#16a34a", icon: "mail" },
    pushCalls: { label: "pushCalls", color: "#db2777", icon: "bell" },
    tags: { label: "tags", color: "#ec4899", icon: "tag" },
  };

  const TAB_ORDER = [
    "state",
    "basic",
    "parameters",
    "requestBody",
    "responses",
    "appUsages",
    "actions",
    "tables",
    "mutationTables",
    "salesforceCalls",
    "lambdaSummaries",
    "awsOps",
    "emailCalls",
    "pushCalls",
    "tags",
  ];

  function buildMerged(rt) {
    const stateObj = store.getSavedStateForRoute(rt?.id) || {
      savedPayload: null,
      favorite: false,
      tags: [],
    };
    return {
      catalog: rt || {},
      state: stateObj,
    };
  }

  $effect(() => {
    const rid = route?.id || "";
    if (rid !== loadedRouteId) {
      loadedRouteId = rid;
      const merged = buildMerged(route);
      originalCatalogText = JSON.stringify(merged.catalog, null, 2);
      originalStateText = JSON.stringify(merged.state, null, 2);
      originalMergedText = JSON.stringify(merged, null, 2);
      editorText = originalMergedText;
      activeTab = "state";
    }
  });

  let dirty = $derived(editorText !== originalMergedText);

  let status = $derived.by(() => {
    const raw = String(editorText || "");
    const lines = raw ? raw.split(/\r?\n/).length : 0;
    const bytes = new Blob([raw]).size;
    try {
      const parsed = JSON.parse(raw);
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        return { valid: false, lines, bytes, err: "根节点必须是 JSON 对象", obj: null };
      }
      return { valid: true, lines, bytes, err: "", obj: parsed };
    } catch (e) {
      return { valid: false, lines, bytes, err: String(e?.message || e), obj: null };
    }
  });

  function countOf(v) {
    if (Array.isArray(v)) return v.length;
    if (v && typeof v === "object") return Object.keys(v).length;
    return 0;
  }

  let catalogBasicKeys = $derived.by(() => {
    const cat = status.obj?.catalog || {};
    return Object.keys(cat).filter((k) => {
      const v = cat[k];
      return v === null || typeof v !== "object";
    });
  });

  let basicObj = $derived.by(() => {
    const cat = status.obj?.catalog || {};
    const out = {};
    for (const k of catalogBasicKeys) out[k] = cat[k];
    return out;
  });

  let tabs = $derived.by(() => {
    if (!status.obj) return [];
    const cat = status.obj.catalog || {};
    const list = [
      { id: "state", count: countOf(status.obj.state), ...(TAB_META.state) },
      { id: "basic", count: catalogBasicKeys.length, ...(TAB_META.basic) },
    ];
    for (const [k, v] of Object.entries(cat)) {
      if (v !== null && typeof v === "object") {
        const meta = TAB_META[k] || { label: k, color: "#64748b", icon: "node" };
        list.push({ id: k, count: countOf(v), ...meta });
      }
    }
    return list.sort((a, b) => {
      const ia = TAB_ORDER.indexOf(a.id);
      const ib = TAB_ORDER.indexOf(b.id);
      return (ia === -1 ? 99 : ia) - (ib === -1 ? 99 : ib);
    });
  });

  $effect(() => {
    if (tabs.length > 0 && !tabs.some((t) => t.id === activeTab)) {
      activeTab = tabs[0].id;
    }
  });

  function updateSection(section, nextVal) {
    if (!status.obj) return;
    editorText = JSON.stringify({ ...status.obj, [section]: nextVal }, null, 2);
  }

  function updateCatalogKey(key, nextVal) {
    if (!status.obj) return;
    const nextCat = { ...(status.obj.catalog || {}), [key]: nextVal };
    editorText = JSON.stringify({ ...status.obj, catalog: nextCat }, null, 2);
  }

  function updateBasicObj(nextBasic) {
    if (!status.obj) return;
    const prevCat = status.obj.catalog || {};
    const nextCat = {};
    for (const [k, v] of Object.entries(prevCat)) {
      if (v !== null && typeof v === "object") {
        nextCat[k] = v;
      } else if (Object.prototype.hasOwnProperty.call(nextBasic, k)) {
        nextCat[k] = nextBasic[k];
      }
    }
    for (const [k, v] of Object.entries(nextBasic)) {
      if (!(k in nextCat)) nextCat[k] = v;
    }
    editorText = JSON.stringify({ ...status.obj, catalog: nextCat }, null, 2);
  }

  function formatJson() {
    try {
      editorText = JSON.stringify(JSON.parse(editorText), null, 2);
    } catch (e) {
      onNotify?.(`JSON 语法错误，无法格式化: ${e?.message || e}`, "error");
    }
  }

  function revertJson() {
    editorText = originalMergedText;
  }

  async function copyJson() {
    try {
      await navigator.clipboard.writeText(editorText);
      copied = true;
      setTimeout(() => (copied = false), 1300);
    } catch {
      onNotify?.("复制失败", "error");
    }
  }

  async function saveAll() {
    if (!route || !status.valid || !status.obj || saving) return;
    const nextCatalog = status.obj.catalog;
    const nextState = status.obj.state;
    const nextCatText = JSON.stringify(nextCatalog ?? {}, null, 2);
    const nextStateText = JSON.stringify(nextState ?? {}, null, 2);
    const catalogChanged = nextCatText !== originalCatalogText;
    const stateChanged = nextStateText !== originalStateText;

    if (!catalogChanged && !stateChanged) return;

    saving = true;
    try {
      const savedParts = [];
      if (catalogChanged) {
        await store.saveCatalogRoute(route.id, nextCatalog);
        originalCatalogText = nextCatText;
        savedParts.push("api-catalog.json");
      }
      if (stateChanged) {
        store.saveStateForRoute(route.id, nextState);
        originalStateText = nextStateText;
        savedParts.push("playground-state.json");
      }
      originalMergedText = JSON.stringify({ catalog: nextCatalog, state: nextState }, null, 2);
      editorText = originalMergedText;
      onNotify?.(`已保存：${savedParts.join(" + ")}`, "success");
    } catch (e) {
      onNotify?.(`保存失败: ${e?.message || e}`, "error");
    } finally {
      saving = false;
    }
  }

  function handleKeydown(e) {
    if (e.key === "Tab") {
      e.preventDefault();
      const el = e.currentTarget;
      const start = el.selectionStart;
      const end = el.selectionEnd;
      editorText = editorText.slice(0, start) + "  " + editorText.slice(end);
      queueMicrotask(() => {
        el.selectionStart = el.selectionEnd = start + 2;
      });
    } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      saveAll();
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      saveAll();
    }
  }}
/>

{#snippet tabIcon(icon)}
  {#if icon === "bookmark"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/></svg>
  {:else if icon === "info"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 16v-4M12 8h.01"/></svg>
  {:else if icon === "sliders"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/></svg>
  {:else if icon === "braces"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2 2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1"/><path d="M16 21h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1"/></svg>
  {:else if icon === "reply"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 17l-5-5 5-5"/><path d="M20 18v-2a4 4 0 0 0-4-4H4"/></svg>
  {:else if icon === "layers"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/></svg>
  {:else if icon === "db"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><ellipse cx="12" cy="5" rx="8" ry="3"/><path d="M4 5v14c0 1.7 3.6 3 8 3s8-1.3 8-3V5"/><path d="M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"/></svg>
  {:else if icon === "cloud"}
    <svg viewBox="0 0 24 24" fill="currentColor"><path d="M6.5 19h11a4.5 4.5 0 0 0 .9-8.9A6 6 0 0 0 6.8 8.3 4.5 4.5 0 0 0 6.5 19z"/></svg>
  {:else if icon === "bolt"}
    <svg viewBox="0 0 24 24" fill="currentColor"><path d="M13 2L4 14h7l-1 8 9-12h-7l1-8z"/></svg>
  {:else if icon === "mail"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3 7l9 6 9-6"/></svg>
  {:else if icon === "bell"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9"/></svg>
  {:else if icon === "tag"}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="M20.6 13.4l-7.2 7.2a2 2 0 0 1-2.8 0L2 12V2h10l8.6 8.6a2 2 0 0 1 0 2.8z"/><circle cx="7" cy="7" r="1.5"/></svg>
  {:else}
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="4" y="4" width="16" height="16" rx="3"/><path d="M8 12h8M12 8v8"/></svg>
  {/if}
{/snippet}

<div class="rje-root">
  <div class="rje-bar">
    <div class="rje-left">
      <div class="rje-seg" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={viewMode === "form"}
          class:active={viewMode === "form"}
          onclick={() => (viewMode = "form")}
        >
          フォーム
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={viewMode === "json"}
          class:active={viewMode === "json"}
          onclick={() => (viewMode = "json")}
        >
          JSON
        </button>
      </div>
      {#if dirty}
        <span class="rje-dirty">● 未保存</span>
      {/if}
    </div>

    <div class="rje-actions">
      {#if viewMode === "form" && status.valid}
        <button type="button" class="rje-ico-btn sky" onclick={() => (expandSignal += 1)} title="全部展开" aria-label="全部展开">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M7 15l5 5 5-5" /><path d="M7 9l5-5 5 5" />
          </svg>
        </button>
        <button type="button" class="rje-ico-btn slate" onclick={() => (collapseSignal += 1)} title="全部折叠" aria-label="全部折叠">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M7 20l5-5 5 5" /><path d="M7 4l5 5 5-5" />
          </svg>
        </button>
      {/if}
      <button type="button" class="rje-ico-btn indigo" onclick={formatJson} title="格式化 JSON" aria-label="格式化">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
          <path d="M4 6h16M8 12h12M8 18h8" />
        </svg>
      </button>
      <button type="button" class="rje-ico-btn {copied ? 'green' : 'cyan'}" onclick={copyJson} title={copied ? "已复制" : "复制 JSON"} aria-label="复制">
        {#if copied}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
            <path d="M20 6L9 17l-5-5" />
          </svg>
        {:else}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <rect x="9" y="9" width="13" height="13" rx="2" /><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
          </svg>
        {/if}
      </button>
      <button type="button" class="rje-ico-btn amber" disabled={!dirty} onclick={revertJson} title="还原未保存修改" aria-label="还原">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><path d="M3 3v5h5" />
        </svg>
      </button>
      <button
        type="button"
        class="rje-ico-btn primary"
        disabled={!status.valid || !dirty || saving}
        onclick={saveAll}
        title={saving ? "保存中..." : "保存 (Ctrl+S)"}
        aria-label="保存"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z" />
          <path d="M17 21v-8H7v8" /><path d="M7 3v5h8" />
        </svg>
      </button>
      <button type="button" class="rje-ico-btn slate" onclick={onClose} title="返回请求视图" aria-label="返回">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M18 6L6 18M6 6l12 12" />
        </svg>
      </button>
    </div>
  </div>

  {#if viewMode === "form"}
    {#if !status.valid || !status.obj}
      <div class="rje-err-box">
        JSON 语法有误，请切换到 <strong>JSON</strong> 视图修正后再使用フォーム：{status.err}
      </div>
    {:else}
      <div class="rje-tab-strip" role="tablist">
        {#each tabs as t (t.id)}
          <button
            type="button"
            role="tab"
            class="rje-node-tab"
            class:active={activeTab === t.id}
            style:--tab-color={t.color}
            aria-selected={activeTab === t.id}
            onclick={() => (activeTab = t.id)}
          >
            <span class="rje-tab-ico">{@render tabIcon(t.icon)}</span>
            <span class="rje-tab-lbl">{t.label}</span>
            <span class="rje-tab-cnt">{t.count}</span>
          </button>
        {/each}
      </div>

      <div class="rje-form-scroll">
        {#if activeTab === "state"}
          <JsonObjectFormNode
            name="state"
            value={status.obj.state ?? {}}
            depth={0}
            accent="#8b5cf6"
            {expandSignal}
            {collapseSignal}
            onChange={(nv) => updateSection("state", nv)}
          />
        {:else if activeTab === "basic"}
          <JsonObjectFormNode
            name="basic"
            value={basicObj}
            depth={0}
            accent="#3b82f6"
            {expandSignal}
            {collapseSignal}
            onChange={(nv) => updateBasicObj(nv)}
          />
        {:else}
          {@const tabMeta = TAB_META[activeTab] || { color: "#64748b" }}
          <JsonObjectFormNode
            name={activeTab}
            value={status.obj.catalog?.[activeTab]}
            depth={0}
            accent={tabMeta.color}
            {expandSignal}
            {collapseSignal}
            onChange={(nv) => updateCatalogKey(activeTab, nv)}
          />
        {/if}
      </div>
    {/if}
  {:else}
    <div class="rje-editor-shell" class:invalid={!status.valid}>
      <textarea
        class="rje-textarea"
        bind:value={editorText}
        onkeydown={handleKeydown}
        spellcheck="false"
      ></textarea>
    </div>
  {/if}

  <div class="rje-foot">
    <div class="rje-foot-left">
      {#if status.valid}
        <span class="rje-badge ok">✓ 合法 JSON</span>
      {:else}
        <span class="rje-badge err" title={status.err}>⚠ {status.err}</span>
      {/if}
    </div>
    <span class="rje-stat">{status.lines} 行 · {status.bytes} B · Ctrl+S 保存</span>
  </div>
</div>

<style>
  .rje-root {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    background: var(--pg-solid, #ffffff);
  }

  .rje-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
    flex-shrink: 0;
  }

  .rje-left {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .rje-seg {
    display: inline-flex;
    padding: 2px;
    border-radius: 7px;
    background: var(--pg-panel, #f1f5f9);
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.14));
  }

  .rje-seg button {
    border: none;
    background: transparent;
    color: var(--pg-text-soft, #475569);
    font-size: 11.5px;
    font-weight: 600;
    padding: 3px 10px;
    border-radius: 5px;
    cursor: pointer;
  }

  .rje-seg button.active {
    background: #2563eb;
    color: #fff;
  }

  .rje-dirty {
    font-size: 11px;
    font-weight: 700;
    color: #d97706;
  }

  .rje-actions {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .rje-ico-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 26px;
    border-radius: 6px;
    border: 1px solid transparent;
    cursor: pointer;
    padding: 0;
    transition: all 0.14s ease;
  }
  .rje-ico-btn svg {
    width: 14px;
    height: 14px;
  }
  .rje-ico-btn:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }
  .rje-ico-btn.sky { color: #0284c7; background: rgba(14, 165, 233, 0.12); }
  .rje-ico-btn.sky:hover:not(:disabled) { background: rgba(14, 165, 233, 0.22); }
  .rje-ico-btn.slate { color: #475569; background: var(--pg-panel, #f1f5f9); }
  .rje-ico-btn.slate:hover:not(:disabled) { background: rgba(100, 116, 139, 0.2); }
  .rje-ico-btn.indigo { color: #4f46e5; background: rgba(99, 102, 241, 0.12); }
  .rje-ico-btn.indigo:hover:not(:disabled) { background: rgba(99, 102, 241, 0.22); }
  .rje-ico-btn.cyan { color: #0891b2; background: rgba(6, 182, 212, 0.12); }
  .rje-ico-btn.cyan:hover:not(:disabled) { background: rgba(6, 182, 212, 0.22); }
  .rje-ico-btn.green { color: #16a34a; background: rgba(34, 197, 94, 0.16); }
  .rje-ico-btn.amber { color: #d97706; background: rgba(245, 158, 11, 0.13); }
  .rje-ico-btn.amber:hover:not(:disabled) { background: rgba(245, 158, 11, 0.24); }
  .rje-ico-btn.primary { color: #fff; background: #2563eb; }
  .rje-ico-btn.primary:hover:not(:disabled) { background: #1d4ed8; }

  .rje-tab-strip {
    display: flex;
    align-items: center;
    gap: 5px;
    overflow-x: auto;
    padding: 2px 0 6px;
    border-bottom: 1px solid var(--pg-border, rgba(15, 23, 42, 0.1));
    flex-shrink: 0;
  }

  .rje-node-tab {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 28px;
    padding: 0 9px;
    border-radius: 7px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.12));
    background: var(--pg-panel, #f8fafc);
    color: var(--pg-text-soft, #475569);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    flex-shrink: 0;
    transition: all 0.12s ease;
  }
  .rje-node-tab:hover {
    border-color: var(--tab-color, #3b82f6);
    color: var(--pg-text, #0f172a);
  }
  .rje-node-tab.active {
    border-color: var(--tab-color, #3b82f6);
    background: color-mix(in srgb, var(--tab-color, #3b82f6) 13%, transparent);
    color: var(--tab-color, #3b82f6);
  }
  .rje-tab-ico {
    display: inline-flex;
    width: 13px;
    height: 13px;
    color: var(--tab-color, #64748b);
    flex-shrink: 0;
  }
  .rje-tab-ico :global(svg) {
    width: 13px;
    height: 13px;
  }
  .rje-tab-cnt {
    font-size: 9.5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    opacity: 0.72;
    padding: 0 4px;
    border-radius: 999px;
    background: var(--pg-solid, rgba(255, 255, 255, 0.65));
  }

  .rje-form-scroll {
    flex: 1;
    min-height: 180px;
    overflow-y: auto;
    padding: 2px;
  }

  .rje-err-box {
    flex: 1;
    padding: 14px;
    border-radius: 8px;
    border: 1px solid rgba(239, 68, 68, 0.4);
    background: rgba(239, 68, 68, 0.08);
    color: #dc2626;
    font-size: 12px;
  }

  .rje-editor-shell {
    flex: 1;
    min-height: 180px;
    display: flex;
    border-radius: 8px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.16));
    overflow: hidden;
    background: var(--pg-code-bg, #f8fafc);
  }
  .rje-editor-shell.invalid {
    border-color: #ef4444;
  }

  .rje-textarea {
    flex: 1;
    width: 100%;
    height: 100%;
    resize: none;
    border: none;
    outline: none;
    padding: 10px 12px;
    background: transparent;
    color: var(--pg-text, #0f172a);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
    line-height: 1.5;
    tab-size: 2;
  }

  .rje-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 11px;
    flex-shrink: 0;
  }
  .rje-foot-left {
    min-width: 0;
    overflow: hidden;
  }
  .rje-badge {
    font-weight: 600;
  }
  .rje-badge.ok {
    color: #16a34a;
  }
  .rje-badge.err {
    color: #dc2626;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    display: block;
  }
  .rje-stat {
    color: var(--pg-muted, #64748b);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    white-space: nowrap;
    flex-shrink: 0;
  }
</style>
