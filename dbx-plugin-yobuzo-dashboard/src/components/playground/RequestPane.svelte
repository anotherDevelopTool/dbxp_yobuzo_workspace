<script>
  import BodyFormNode from "./BodyFormNode.svelte";
  import HistoryInput from "./HistoryInput.svelte";
  import SchemaView from "./SchemaView.svelte";
  import SqlHandlerView from "./SqlHandlerView.svelte";
  import FlowChartView from "./FlowChartView.svelte";
  import RouteJsonEditor from "./RouteJsonEditor.svelte";

  let { store, onNotify } = $props();

  let activeTab = $state("body"); // body | params | headers | schema | sql | flow
  let jsonEditMode = $state(false);
  let formExpandSignal = $state(0);
  let formCollapseSignal = $state(0);
  let jsonCopied = $state(false);
  let addingTag = $state(false);
  let newTagText = $state("");
  let openParamPicker = $state("");

  let route = $derived(store.selectedRoute);
  let currentTags = $derived(route ? store.routeTags[route.id] || [] : []);
  let currentFav = $derived(route ? store.isFavorite(route.id) : false);
  let reqSchema = $derived(route?.requestBody?.schema || null);
  let respSchema = $derived.by(() => {
    const resps = route?.responses || {};
    return resps["200"]?.schema || resps["201"]?.schema || Object.values(resps)[0]?.schema || null;
  });

  let parsedBodyObj = $derived.by(() => {
    try {
      const p = JSON.parse(store.bodyText || "{}");
      return p && typeof p === "object" && !Array.isArray(p) ? p : null;
    } catch {
      return null;
    }
  });

  let hasFormStructure = $derived(
    Boolean(reqSchema?.properties && Object.keys(reqSchema.properties).length > 0) ||
      Boolean(parsedBodyObj && Object.keys(parsedBodyObj).length > 0),
  );

  let jsonStatus = $derived.by(() => {
    const raw = String(store.bodyText || "");
    if (!raw.trim()) return { valid: true, empty: true, lines: 0, bytes: 0, err: "" };
    const lines = raw.split(/\r?\n/).length;
    const bytes = new Blob([raw]).size;
    try {
      JSON.parse(raw);
      return { valid: true, empty: false, lines, bytes, err: "" };
    } catch (e) {
      return { valid: false, empty: false, lines, bytes, err: String(e?.message || e) };
    }
  });

  function handleJsonKeydown(e) {
    if (e.key === "Tab") {
      e.preventDefault();
      const el = e.currentTarget;
      const start = el.selectionStart;
      const end = el.selectionEnd;
      const val = store.bodyText || "";
      store.bodyText = val.slice(0, start) + "  " + val.slice(end);
      queueMicrotask(() => {
        el.selectionStart = el.selectionEnd = start + 2;
      });
    }
  }

  async function copyBodyJson() {
    if (!store.bodyText) return;
    try {
      await navigator.clipboard.writeText(store.bodyText);
      jsonCopied = true;
      setTimeout(() => (jsonCopied = false), 1400);
    } catch {
      onNotify?.("コピーに失敗しました", "error");
    }
  }

  function methodTone(method) {
    const m = String(method || "GET").toUpperCase();
    if (m === "GET") return "get";
    if (m === "POST") return "post";
    if (m === "PUT") return "put";
    if (m === "DELETE") return "delete";
    if (m === "PATCH") return "patch";
    return "other";
  }

  function handleBodyFormChange(nextObj) {
    store.bodyText = JSON.stringify(nextObj, null, 2);
  }

  function formatBody() {
    try {
      store.bodyText = JSON.stringify(JSON.parse(store.bodyText), null, 2);
    } catch {
      onNotify?.("Body が正しい JSON ではないため整形できません", "error");
    }
  }

  function addHeader() {
    store.headersList = [...store.headersList, { key: "", value: "", enabled: true }];
  }

  function removeHeader(idx) {
    store.headersList = store.headersList.filter((_, i) => i !== idx);
  }

  function handleAutoFill() {
    const n = store.autoFillFromContext();
    onNotify?.(
      n > 0 ? `コンテキスト変数から ${n} 箇所を自動補完しました` : "コンテキスト変数に一致する項目がありません",
      "info",
    );
  }

  async function handleSend() {
    try {
      await store.sendRequest();
    } catch (e) {
      onNotify?.(`送信エラー: ${e?.message || e}`, "error");
    }
  }
</script>

{#if route}
  <div class="req-pane">
    <!-- URL & Send Bar (starts directly here, matching original Playground) -->
    <div class="req-url-bar">
      <span class="req-method {methodTone(route.method)}">{route.method}</span>
      <input type="text" class="req-url-input" readonly value={store.fullUrl} title={route.summary || route.path} />
      <button
        type="button"
        class="req-fav-btn"
        class:active={currentFav}
        onclick={() => store.toggleFavorite(route.id)}
        title={currentFav ? "取消收藏" : "收藏此 API"}
      >
        {currentFav ? "★" : "☆"}
      </button>
      <button
        type="button"
        class="req-ico-btn amber"
        onclick={handleAutoFill}
        title="自動補完：从当前 App 上下文自动填充参数与 Body"
        aria-label="自動補完"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M15 4V2M15 16v-2M8 9h2M20 9h2M17.8 11.8L19 13M17.8 6.2L19 5M3 21l9-9M12.2 6.2L11 5" />
        </svg>
      </button>
      <button
        type="button"
        class="req-ico-btn indigo"
        class:editing={jsonEditMode}
        onclick={() => (jsonEditMode = !jsonEditMode)}
        title={jsonEditMode ? "退出编辑并返回请求视图" : "编辑当前 API（api-catalog.json + playground-state.json）"}
        aria-label="編集"
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M12 20h9" />
          <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z" />
        </svg>
      </button>
      <button type="button" class="req-btn send" disabled={store.sending} onclick={handleSend}>
        {store.sending ? "送信中..." : "送信"}
      </button>
    </div>

    {#if jsonEditMode}
      <RouteJsonEditor
        {store}
        {route}
        {onNotify}
        onClose={() => (jsonEditMode = false)}
      />
    {:else}
    <!-- Request Tabs -->
    <div class="req-tabs">
      <button type="button" class:active={activeTab === "body"} onclick={() => (activeTab = "body")}>
        Body (JSON)
      </button>
      <button type="button" class:active={activeTab === "params"} onclick={() => (activeTab = "params")}>
        Params{#if (route.parameters || []).length > 0} ({(route.parameters || []).length}){/if}
      </button>
      <button type="button" class:active={activeTab === "headers"} onclick={() => (activeTab = "headers")}>
        Headers
      </button>

      <div class="req-tags-bar">
        {#each currentTags as tg (tg)}
          <span class="req-tag-chip">
            #{tg}
            <button type="button" onclick={() => store.removeRouteTag(route.id, tg)} aria-label="删除标签">×</button>
          </span>
        {/each}
        {#if addingTag}
          <input
            class="req-tag-input"
            bind:value={newTagText}
            placeholder="标签名..."
            onkeydown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                store.addRouteTag(route.id, newTagText);
                newTagText = "";
                addingTag = false;
              } else if (e.key === "Escape") {
                addingTag = false;
              }
            }}
            onblur={() => {
              if (newTagText.trim()) store.addRouteTag(route.id, newTagText);
              newTagText = "";
              addingTag = false;
            }}
          />
        {:else}
          <button type="button" class="req-tag-add" onclick={() => (addingTag = true)} title="为当前 API 添加场景标签">
            + 标签
          </button>
        {/if}
      </div>
      <button type="button" class:active={activeTab === "schema"} onclick={() => (activeTab = "schema")}>
        Schema
      </button>
      <button type="button" class:active={activeTab === "sql"} onclick={() => (activeTab = "sql")}>
        SQL & Handler
      </button>
      <button type="button" class:active={activeTab === "flow"} onclick={() => (activeTab = "flow")}>
        呼出フロー図
      </button>
    </div>

    <!-- Tab Body -->
    <div class="req-body">
      {#if activeTab === "body"}
        <div class="req-card">
          <div class="req-subbar">
            <div class="req-sub-left">
              <div class="req-seg">
                <button type="button" class:active={store.bodyMode === "json"} onclick={() => (store.bodyMode = "json")}>
                  JSON
                </button>
                <button type="button" class:active={store.bodyMode === "form"} onclick={() => (store.bodyMode = "form")}>
                  フォーム
                </button>
              </div>
              <span class="req-sub-hint">OpenAPI Schema + コンテキスト変数から自動補完しました</span>
            </div>
            <div class="req-sub-actions">
              {#if store.bodyMode === "form" && hasFormStructure}
                <button type="button" class="req-pill-btn" onclick={() => (formExpandSignal += 1)}>すべて展開</button>
                <button type="button" class="req-pill-btn" onclick={() => (formCollapseSignal += 1)}>すべて折畳</button>
              {/if}
              <button type="button" class="req-pill-btn" onclick={formatBody}>整形</button>
              <button type="button" class="req-pill-btn" onclick={() => store.resetBodyToSchema()}>サンプルに戻す</button>
            </div>
          </div>

          {#if store.bodyMode === "json"}
            <div class="req-json-shell" class:invalid={!jsonStatus.valid}>
              <div class="req-json-bar">
                <div class="req-json-meta">
                  {#if jsonStatus.empty}
                    <span class="req-jbadge muted">空 Body</span>
                  {:else if jsonStatus.valid}
                    <span class="req-jbadge ok">✓ 有効 JSON</span>
                  {:else}
                    <span class="req-jbadge err" title={jsonStatus.err}>⚠ 構文エラー</span>
                  {/if}
                  {#if !jsonStatus.empty}
                    <span class="req-jstat">{jsonStatus.lines} 行 · {jsonStatus.bytes} B</span>
                  {/if}
                </div>
                <button
                  type="button"
                  class="req-jcopy"
                  disabled={!store.bodyText}
                  onclick={copyBodyJson}
                >
                  {jsonCopied ? "済" : "コピー"}
                </button>
              </div>
              <textarea
                class="req-textarea"
                placeholder="JSON Request Body..."
                bind:value={store.bodyText}
                onkeydown={handleJsonKeydown}
                spellcheck="false"
              ></textarea>
              {#if !jsonStatus.valid && jsonStatus.err}
                <div class="req-jerr">{jsonStatus.err}</div>
              {/if}
            </div>
          {:else if !hasFormStructure}
            <div class="req-muted">このエンドポイントには構造化 Body フィールドがありません。JSON モードで編集してください。</div>
          {:else}
            <div class="req-form-tree">
              <BodyFormNode
                {store}
                schema={reqSchema}
                value={parsedBodyObj || {}}
                requiredKeys={reqSchema?.required || []}
                fillHints={store.fillHints}
                expandSignal={formExpandSignal}
                collapseSignal={formCollapseSignal}
                onChange={handleBodyFormChange}
              />
            </div>
          {/if}
        </div>

      {:else if activeTab === "params"}
        <div class="req-card">
          {#if (route.parameters || []).length === 0}
            <div class="req-muted">この API には Path / Query パラメータがありません。</div>
          {:else}
            <div class="req-hdr-top">
              <span class="req-hdr-meta">Params ({(route.parameters || []).length})</span>
            </div>
            <div class="req-param-table">
              <div class="req-param-head">
                <span>Name</span>
                <span>In</span>
                <span>Value</span>
                <span>説明</span>
              </div>
              {#each route.parameters as p (p.name)}
                {@const pHintRaw = store.fillHints?.[`param.${p.name}`]}
                {@const pHint = pHintRaw ? (typeof pHintRaw === "string" ? { source: pHintRaw, score: 1, matchType: "exact" } : pHintRaw) : null}
                {@const pFuzzy = Boolean(pHint && pHint.matchType !== "exact")}
                <div class="req-param-row" class:auto-exact={Boolean(pHint) && !pFuzzy} class:auto-fuzzy={pFuzzy}>
                  <span class="req-param-k">
                    <code>{p.name}</code>
                    {#if p.required}<span class="req-star">*</span>{/if}
                    {#if pHint}
                      {#if Array.isArray(pHint.candidates) && pHint.candidates.length > 1}
                        <span class="req-ctx-wrap">
                          <button
                            type="button"
                            class="req-ctx-pill is-multi"
                            class:fuzzy={pFuzzy}
                            title={`${pHint.source} (点击选择多个候选值)`}
                            onclick={() => (openParamPicker = openParamPicker === p.name ? "" : p.name)}
                          >
                            {pFuzzy ? `~${Math.round((pHint.score || 0) * 100)}%` : "ctx"} · {pHint.candidates.length} ▾
                          </button>
                          {#if openParamPicker === p.name}
                            <div class="req-ctx-picker">
                              {#each pHint.candidates as cand, ci (cand.id || ci)}
                                <button
                                  type="button"
                                  class="req-ctx-opt"
                                  class:active={String(store.paramsMap[p.name] ?? "") === String(cand.value ?? "")}
                                  onclick={() => {
                                    store.paramsMap = { ...store.paramsMap, [p.name]: String(cand.value ?? "") };
                                    openParamPicker = "";
                                  }}
                                >
                                  <span class="req-ctx-opt-val">{String(cand.value)}</span>
                                  <span class="req-ctx-opt-meta">{ci === 0 ? "#1 首选" : `#${ci + 1}`}{cand.source ? ` · ${cand.source}` : ""}</span>
                                </button>
                              {/each}
                            </div>
                          {/if}
                        </span>
                      {:else}
                        <span class="req-ctx-pill" class:fuzzy={pFuzzy} title={pHint.source}>
                          {pFuzzy ? `~${Math.round((pHint.score || 0) * 100)}%` : "ctx"}
                        </span>
                      {/if}
                    {/if}
                  </span>
                  <span class="req-param-in {p.in === 'path' ? 'is-path' : 'is-query'}">{p.in}</span>
                  <HistoryInput
                    {store}
                    fieldKey={p.name}
                    variant="table"
                    placeholder={p.example || p.name}
                    value={store.paramsMap[p.name] ?? ""}
                    onInput={(v) => {
                      store.paramsMap = { ...store.paramsMap, [p.name]: v };
                    }}
                  />
                  <span class="req-param-desc" title={p.description || ""}>{p.description || "—"}</span>
                </div>
              {/each}
            </div>
          {/if}
        </div>

      {:else if activeTab === "headers"}
        <div class="req-card">
          <div class="req-hdr-top">
            <span class="req-hdr-meta">Headers ({store.headersList.length})</span>
            <button type="button" class="req-pill-btn sm" onclick={addHeader}>+ Header 追加</button>
          </div>
          <div class="req-hdr-table">
            <div class="req-hdr-head">
              <span></span>
              <span>Key</span>
              <span>Value</span>
              <span></span>
            </div>
            {#each store.headersList as h, idx}
              {@const isAuthAuto = h.key.toLowerCase() === "authorization" && Boolean(store.fillHints?.["header.Authorization"])}
              <div class="req-header-row" class:disabled={!h.enabled} class:auto-auth={isAuthAuto}>
                <input
                  type="checkbox"
                  class="req-hdr-chk"
                  checked={h.enabled}
                  onchange={(e) => {
                    store.headersList = store.headersList.map((item, i) =>
                      i === idx ? { ...item, enabled: e.currentTarget.checked } : item,
                    );
                  }}
                />
                <input
                  type="text"
                  class="req-hdr-input"
                  placeholder="Header 名"
                  value={h.key}
                  oninput={(e) => {
                    store.headersList = store.headersList.map((item, i) =>
                      i === idx ? { ...item, key: e.currentTarget.value } : item,
                    );
                  }}
                />
                <HistoryInput
                  {store}
                  fieldKey={h.key || "header"}
                  variant="table"
                  placeholder="値"
                  value={h.value}
                  onInput={(v) => {
                    store.headersList = store.headersList.map((item, i) =>
                      i === idx ? { ...item, value: v } : item,
                    );
                  }}
                />
                <button
                  type="button"
                  class="req-hdr-del"
                  title="削除"
                  onclick={() => removeHeader(idx)}
                >
                  ×
                </button>
              </div>
            {/each}
          </div>
        </div>

      {:else if activeTab === "schema"}
        <SchemaView
          {reqSchema}
          {respSchema}
          schemaSource={route.schemaSource}
        />

      {:else if activeTab === "sql"}
        <SqlHandlerView {route} />

      {:else if activeTab === "flow"}
        <FlowChartView {route} />
      {/if}
    </div>
    {/if}
  </div>
{/if}

<style>
  .req-pane {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
    overflow: hidden;
    background: transparent;
  }

  .req-url-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 11px 16px 9px;
    background: var(--pg-solid, #ffffff);
    flex-shrink: 0;
  }

  .req-method {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 52px;
    height: 30px;
    padding: 0 10px;
    border-radius: 8px;
    font-size: 11.5px;
    font-weight: 800;
    letter-spacing: 0.03em;
    flex-shrink: 0;
  }
  .req-method.post { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }
  .req-method.get { background: var(--pg-green-bg); color: var(--pg-green-fg); }
  .req-method.put { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .req-method.delete { background: var(--pg-red-bg); color: var(--pg-red-fg); }
  .req-method.patch { background: var(--pg-purple-bg); color: var(--pg-purple-fg); }
  .req-method.other { background: var(--pg-panel); color: var(--pg-text-soft); }

  .req-url-input {
    flex: 1;
    min-width: 0;
    height: 34px;
    padding: 0 12px;
    border-radius: 9px;
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-bg-soft, #f8fafc);
    color: var(--pg-text, #0f172a);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12.5px;
  }

  .req-btn {
    height: 34px;
    padding: 0 14px;
    border-radius: 9px;
    font-size: 12.5px;
    font-weight: 700;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.12s ease;
  }
  .req-btn.outline {
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #334155);
  }
  .req-btn.outline:hover {
    border-color: #93c5fd;
    background: var(--pg-hover, #f8fafc);
  }
  .req-btn.outline.editing {
    border-color: #2563eb;
    background: rgba(37, 99, 235, 0.1);
    color: #2563eb;
  }
  .req-ico-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    border-radius: 9px;
    border: 1px solid transparent;
    cursor: pointer;
    padding: 0;
    flex-shrink: 0;
    transition: all 0.14s ease;
  }
  .req-ico-btn svg {
    width: 16px;
    height: 16px;
  }
  .req-ico-btn.amber {
    color: #d97706;
    background: rgba(245, 158, 11, 0.12);
    border-color: rgba(245, 158, 11, 0.3);
  }
  .req-ico-btn.amber:hover {
    background: rgba(245, 158, 11, 0.22);
  }
  .req-ico-btn.indigo {
    color: #4f46e5;
    background: rgba(99, 102, 241, 0.12);
    border-color: rgba(99, 102, 241, 0.3);
  }
  .req-ico-btn.indigo:hover,
  .req-ico-btn.indigo.editing {
    background: rgba(79, 70, 229, 0.22);
    border-color: #4f46e5;
  }
  .req-btn.send {
    border: 1px solid #2563eb;
    background: #2563eb;
    color: #ffffff;
    box-shadow: 0 4px 12px rgba(37, 99, 235, 0.25);
  }
  .req-btn.send:hover:not(:disabled) {
    background: #1d4ed8;
  }
  .req-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .req-tabs {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 16px;
    background: var(--pg-solid, #ffffff);
    border-bottom: 1px solid var(--pg-border, #e2e8f0);
    overflow-x: auto;
    flex-shrink: 0;
  }
  .req-tabs button {
    background: transparent;
    border: none;
    border-bottom: 2.5px solid transparent;
    padding: 8px 10px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--pg-muted, #64748b);
    cursor: pointer;
    white-space: nowrap;
    transition: color 0.12s ease, border-color 0.12s ease;
  }
  .req-tabs button:hover {
    color: var(--pg-text, #0f172a);
  }
  .req-tabs button.active {
    color: #2563eb;
    border-bottom-color: #2563eb;
    font-weight: 700;
  }

  .req-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px 16px;
    background: var(--pg-bg-soft, #f8fafc);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .req-card {
    background: var(--pg-solid, #ffffff);
    border: 1px solid var(--pg-border, #e2e8f0);
    border-radius: 12px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    box-shadow: 0 1px 3px rgba(15, 23, 42, 0.04);
    flex: 1;
    min-height: 0;
  }

  .req-subbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
  }
  .req-sub-left {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .req-sub-hint {
    font-size: 12px;
    color: var(--pg-muted, #64748b);
  }
  .req-sub-actions {
    display: flex;
    gap: 6px;
  }

  .req-seg {
    display: inline-flex;
    align-items: center;
    padding: 2px;
    border: 1px solid var(--pg-border, #cbd5e1);
    border-radius: 9px;
    background: var(--pg-panel, #f1f5f9);
    gap: 2px;
  }
  .req-seg button {
    padding: 4px 11px;
    font-size: 12px;
    font-weight: 600;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--pg-muted, #475569);
    cursor: pointer;
    transition: all 0.12s ease;
  }
  .req-seg button.active {
    background: var(--pg-solid, #ffffff);
    color: #2563eb;
    box-shadow: 0 1px 3px rgba(15, 23, 42, 0.08);
  }

  .req-pill-btn {
    padding: 5px 11px;
    font-size: 12px;
    font-weight: 600;
    border-radius: 8px;
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text-soft, #334155);
    cursor: pointer;
    transition: all 0.12s ease;
  }
  .req-pill-btn:hover {
    border-color: #93c5fd;
    color: #2563eb;
  }

  .req-json-shell {
    flex: 1;
    min-height: 120px;
    display: flex;
    flex-direction: column;
    border-radius: 10px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    overflow: hidden;
    transition: border-color 0.12s ease, box-shadow 0.12s ease;
  }
  .req-json-shell:focus-within {
    border-color: #3b82f6;
    box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.12);
  }
  .req-json-shell.invalid {
    border-color: var(--pg-red-border);
  }
  .req-json-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 10px;
    background: var(--pg-panel);
    border-bottom: 1px solid var(--pg-border);
  }
  .req-json-meta {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .req-jbadge {
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 700;
  }
  .req-jbadge.ok { background: var(--pg-green-bg); color: var(--pg-green-fg); }
  .req-jbadge.err { background: var(--pg-red-bg); color: var(--pg-red-fg); }
  .req-jbadge.muted { background: var(--pg-solid); color: var(--pg-muted); }
  .req-jstat {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 10.5px;
    color: var(--pg-muted);
  }
  .req-jcopy {
    padding: 2px 8px;
    border-radius: 5px;
    border: 1px solid var(--pg-border);
    background: var(--pg-solid);
    color: var(--pg-text-soft);
    font-size: 10.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .req-jcopy:hover:not(:disabled) {
    border-color: var(--pg-accent-border);
    color: var(--pg-accent-fg);
  }
  .req-jcopy:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .req-jerr {
    padding: 5px 11px;
    background: var(--pg-red-bg);
    border-top: 1px solid var(--pg-red-border);
    color: var(--pg-red-fg);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11px;
  }

  .req-textarea {
    flex: 1;
    min-height: 100px;
    width: 100%;
    height: 100%;
    box-sizing: border-box;
    padding: 11px 14px;
    border: none;
    background: transparent;
    color: var(--pg-text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
    line-height: 1.55;
    tab-size: 2;
    resize: none;
    overflow: auto;
  }
  .req-textarea:focus {
    outline: none;
  }

  .req-form-tree {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }

  .req-param-table {
    border: 1px solid var(--pg-border);
    border-radius: 8px;
    overflow: hidden;
    background: var(--pg-solid);
  }
  .req-param-head {
    display: grid;
    grid-template-columns: minmax(130px, 0.85fr) 54px minmax(150px, 1.2fr) minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    padding: 4px 8px;
    background: var(--pg-panel);
    border-bottom: 1px solid var(--pg-border);
    font-size: 10.5px;
    font-weight: 700;
    color: var(--pg-muted);
  }
  .req-param-row {
    display: grid;
    grid-template-columns: minmax(130px, 0.85fr) 54px minmax(150px, 1.2fr) minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    padding: 3px 8px;
    border-bottom: 1px solid var(--pg-border);
    transition: background 0.1s ease;
  }
  .req-param-row:last-child {
    border-bottom: none;
  }
  .req-param-row:hover {
    background: var(--pg-hover);
  }
  .req-param-row.auto-exact {
    background: var(--pg-green-bg);
  }
  .req-param-row.auto-fuzzy {
    background: var(--pg-amber-bg);
  }
  .req-param-k {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    font-weight: 600;
    min-width: 0;
  }
  .req-param-k code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .req-param-in {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 1px 6px;
    border-radius: 5px;
    font-size: 10px;
    font-weight: 700;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    background: var(--pg-panel);
    color: var(--pg-muted);
  }
  .req-param-in.is-path {
    background: var(--pg-blue-bg);
    color: var(--pg-blue-fg);
  }
  .req-param-in.is-query {
    background: var(--pg-sky-bg);
    color: var(--pg-sky-fg);
  }
  .req-param-desc {
    font-size: 11px;
    color: var(--pg-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .req-star {
    color: #ef4444;
    font-weight: 700;
  }
  .req-ctx-pill {
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--pg-green-bg);
    border: 1px solid var(--pg-green-border);
    color: var(--pg-green-fg);
    font-size: 10px;
    font-weight: 800;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .req-ctx-pill.fuzzy {
    background: var(--pg-amber-bg);
    border-color: var(--pg-amber-border);
    color: var(--pg-amber-fg);
  }
  .req-input.ctx-filled {
    background: var(--pg-green-bg);
    border-color: var(--pg-green-border);
  }
  .req-input.ctx-fuzzy {
    background: var(--pg-amber-bg);
    border-color: var(--pg-amber-border);
  }

  .req-pill-btn.sm {
    padding: 3px 9px;
    font-size: 11px;
    border-radius: 6px;
  }

  .req-hdr-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .req-hdr-meta {
    font-size: 11.5px;
    font-weight: 700;
    color: var(--pg-muted);
  }
  .req-hdr-table {
    border: 1px solid var(--pg-border);
    border-radius: 8px;
    overflow: hidden;
    background: var(--pg-solid);
  }
  .req-hdr-head {
    display: grid;
    grid-template-columns: 28px minmax(140px, 0.8fr) minmax(0, 1.5fr) 28px;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    background: var(--pg-panel);
    border-bottom: 1px solid var(--pg-border);
    font-size: 10.5px;
    font-weight: 700;
    color: var(--pg-muted);
  }
  .req-header-row {
    display: grid;
    grid-template-columns: 28px minmax(140px, 0.8fr) minmax(0, 1.5fr) 28px;
    gap: 6px;
    align-items: center;
    padding: 3px 8px;
    border-bottom: 1px solid var(--pg-border);
    transition: background 0.1s ease;
  }
  .req-header-row:last-child {
    border-bottom: none;
  }
  .req-header-row:hover {
    background: var(--pg-hover);
  }
  .req-header-row.auto-auth {
    background: var(--pg-green-bg);
  }
  .req-header-row.disabled {
    opacity: 0.55;
  }
  .req-hdr-chk {
    width: 14px;
    height: 14px;
    accent-color: #3b82f6;
    margin: 0 auto;
    cursor: pointer;
  }
  .req-hdr-input {
    height: 25px;
    padding: 0 7px;
    border-radius: 5px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--pg-text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11.5px;
    min-width: 0;
  }
  .req-hdr-input:hover {
    border-color: var(--pg-border);
    background: var(--pg-bg-soft);
  }
  .req-hdr-input:focus {
    outline: none;
    border-color: #3b82f6;
    background: var(--pg-solid);
  }
  .req-hdr-del {
    width: 22px;
    height: 22px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--pg-muted);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
    margin: 0 auto;
  }
  .req-hdr-del:hover {
    background: var(--pg-red-bg);
    color: var(--pg-red-fg);
  }

  .req-input {
    height: 26px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11.5px;
    min-width: 0;
  }
  .req-input:focus {
    outline: none;
    border-color: #3b82f6;
  }

  .req-schema-bar {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }

  .req-schema-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  .req-schema-title {
    font-size: 12.5px;
    font-weight: 800;
    color: var(--pg-text, #0f172a);
    padding-bottom: 6px;
    border-bottom: 1px solid var(--pg-border, #e2e8f0);
  }

  .req-muted {
    font-size: 12px;
    color: var(--pg-muted, #64748b);
  }

  .req-fav-btn {
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-panel, #f8fafc);
    color: var(--pg-muted, #94a3b8);
    border-radius: 6px;
    width: 30px;
    height: 30px;
    font-size: 15px;
    line-height: 1;
    cursor: pointer;
    flex-shrink: 0;
  }

  .req-fav-btn.active {
    color: #f59e0b;
    border-color: rgba(245, 158, 11, 0.45);
    background: rgba(245, 158, 11, 0.12);
  }

  .req-tags-bar {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
    padding-right: 4px;
  }

  .req-tag-chip {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 10.5px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 999px;
    background: rgba(59, 130, 246, 0.12);
    color: #3b82f6;
  }

  .req-tag-chip button {
    border: none;
    background: transparent;
    color: inherit;
    cursor: pointer;
    padding: 0;
    font-size: 11px;
    line-height: 1;
  }

  .req-tag-add {
    border: 1px dashed var(--pg-border, #cbd5e1);
    background: transparent;
    color: var(--pg-muted, #64748b);
    font-size: 10.5px;
    padding: 1px 7px;
    border-radius: 999px;
    cursor: pointer;
  }

  .req-tag-add:hover {
    color: #3b82f6;
    border-color: #3b82f6;
  }

  .req-tag-input {
    width: 86px;
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid #3b82f6;
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    outline: none;
  }

  .req-ctx-wrap {
    position: relative;
    display: inline-flex;
  }

  button.req-ctx-pill.is-multi {
    cursor: pointer;
    font-family: inherit;
  }

  .req-ctx-picker {
    position: absolute;
    left: 0;
    top: calc(100% + 4px);
    z-index: 40;
    min-width: 210px;
    max-width: 300px;
    background: var(--pg-solid, #ffffff);
    border: 1px solid var(--pg-border, #cbd5e1);
    border-radius: 8px;
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.25);
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .req-ctx-opt {
    border: none;
    background: transparent;
    color: var(--pg-text, #0f172a);
    text-align: left;
    padding: 5px 7px;
    border-radius: 5px;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .req-ctx-opt:hover,
  .req-ctx-opt.active {
    background: rgba(59, 130, 246, 0.14);
  }

  .req-ctx-opt-val {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .req-ctx-opt-meta {
    font-size: 9.5px;
    color: var(--pg-muted, #64748b);
  }
</style>
