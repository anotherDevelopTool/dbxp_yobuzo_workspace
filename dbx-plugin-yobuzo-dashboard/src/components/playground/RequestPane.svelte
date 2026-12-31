<script>
  import JsonTreeView from "./JsonTreeView.svelte";
  import BodyFormNode from "./BodyFormNode.svelte";
  import SqlHandlerView from "./SqlHandlerView.svelte";
  import FlowChartView from "./FlowChartView.svelte";

  let { store, onNotify } = $props();

  let activeTab = $state("body"); // body | params | headers | schema | sql | flow
  let expandSignal = $state(0);
  let collapseSignal = $state(0);

  let route = $derived(store.selectedRoute);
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
        class="req-btn outline"
        onclick={handleAutoFill}
        title="現在の App コンテキストからパラメータと Body を自動補完"
      >
        自動補完
      </button>
      <button type="button" class="req-btn send" disabled={store.sending} onclick={handleSend}>
        {store.sending ? "送信中..." : "送信"}
      </button>
    </div>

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
              <button type="button" class="req-pill-btn" onclick={formatBody}>整形</button>
              <button type="button" class="req-pill-btn" onclick={() => store.resetBodyToSchema()}>サンプルに戻す</button>
            </div>
          </div>

          {#if store.bodyMode === "json"}
            <textarea
              class="req-textarea"
              placeholder="JSON Request Body..."
              bind:value={store.bodyText}
              spellcheck="false"
            ></textarea>
          {:else if !hasFormStructure}
            <div class="req-muted">このエンドポイントには構造化 Body フィールドがありません。JSON モードで編集してください。</div>
          {:else}
            <div class="req-form-tree">
              <BodyFormNode
                schema={reqSchema}
                value={parsedBodyObj || {}}
                requiredKeys={reqSchema?.required || []}
                fillHints={store.fillHints}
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
            <div class="req-param-list">
              {#each route.parameters as p (p.name)}
                {@const pCtx = store.fillHints?.[`param.${p.name}`]}
                <label class="req-param-row">
                  <span class="req-param-k">
                    <code>{p.name}</code>
                    <span class="req-param-in">{p.in}</span>
                    {#if p.required}<span class="req-star">*</span>{/if}
                    {#if pCtx}<span class="req-ctx-pill" title={pCtx}>ctx</span>{/if}
                  </span>
                  <input
                    type="text"
                    class="req-input"
                    class:ctx-filled={Boolean(pCtx)}
                    placeholder={p.description || p.example || p.name}
                    value={store.paramsMap[p.name] ?? ""}
                    oninput={(e) => {
                      store.paramsMap = { ...store.paramsMap, [p.name]: e.currentTarget.value };
                    }}
                  />
                </label>
              {/each}
            </div>
          {/if}
        </div>

      {:else if activeTab === "headers"}
        <div class="req-card">
          <div class="req-headers">
            {#each store.headersList as h, idx}
              <div class="req-header-row">
                <input
                  type="checkbox"
                  checked={h.enabled}
                  onchange={(e) => {
                    store.headersList = store.headersList.map((item, i) =>
                      i === idx ? { ...item, enabled: e.currentTarget.checked } : item,
                    );
                  }}
                />
                <input
                  type="text"
                  class="req-input"
                  placeholder="Header 名"
                  value={h.key}
                  oninput={(e) => {
                    store.headersList = store.headersList.map((item, i) =>
                      i === idx ? { ...item, key: e.currentTarget.value } : item,
                    );
                  }}
                />
                <input
                  type="text"
                  class="req-input"
                  placeholder="値"
                  value={h.value}
                  oninput={(e) => {
                    store.headersList = store.headersList.map((item, i) =>
                      i === idx ? { ...item, value: e.currentTarget.value } : item,
                    );
                  }}
                />
                <button type="button" class="req-pill-btn" onclick={() => removeHeader(idx)}>×</button>
              </div>
            {/each}
            <div>
              <button type="button" class="req-pill-btn" onclick={addHeader}>+ Header 追加</button>
            </div>
          </div>
        </div>

      {:else if activeTab === "schema"}
        <div class="req-schema-bar">
          <button type="button" class="req-pill-btn" onclick={() => (expandSignal += 1)}>すべて展開</button>
          <button type="button" class="req-pill-btn" onclick={() => (collapseSignal += 1)}>すべて折畳</button>
        </div>
        <div class="req-schema-grid">
          <div class="req-card">
            <div class="req-schema-title">Request Schema</div>
            {#if reqSchema}
              <JsonTreeView value={reqSchema} {expandSignal} {collapseSignal} />
            {:else}
              <div class="req-muted">Request Schema なし</div>
            {/if}
          </div>
          <div class="req-card">
            <div class="req-schema-title">Response Schema (200)</div>
            {#if respSchema}
              <JsonTreeView value={respSchema} {expandSignal} {collapseSignal} />
            {:else}
              <div class="req-muted">Response Schema なし</div>
            {/if}
          </div>
        </div>

      {:else if activeTab === "sql"}
        <SqlHandlerView {route} />

      {:else if activeTab === "flow"}
        <FlowChartView {route} />
      {/if}
    </div>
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
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    box-shadow: 0 1px 3px rgba(15, 23, 42, 0.04);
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

  .req-textarea {
    min-height: 220px;
    width: 100%;
    box-sizing: border-box;
    padding: 12px 14px;
    border-radius: 10px;
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-bg-soft, #f8fafc);
    color: var(--pg-text, #0f172a);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12.5px;
    line-height: 1.55;
    resize: vertical;
  }
  .req-textarea:focus {
    outline: none;
    border-color: #3b82f6;
  }

  .req-form-tree {
    display: flex;
    flex-direction: column;
  }

  .req-param-list,
  .req-headers {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .req-param-row {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    align-items: center;
    gap: 10px;
  }
  .req-param-k {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
  }
  .req-param-in {
    padding: 1px 6px;
    border-radius: 5px;
    font-size: 10px;
    font-weight: 700;
    background: var(--pg-panel, #f1f5f9);
    color: var(--pg-muted, #64748b);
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
  .req-input.ctx-filled {
    background: var(--pg-green-bg);
    border-color: var(--pg-green-border);
  }

  .req-header-row {
    display: grid;
    grid-template-columns: 20px 1fr 1.5fr auto;
    gap: 8px;
    align-items: center;
  }

  .req-input {
    height: 32px;
    padding: 0 10px;
    border-radius: 8px;
    border: 1px solid var(--pg-border, #cbd5e1);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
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
</style>
