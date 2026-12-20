<script>
  import NodeIcon from "./NodeIcon.svelte";
  import CodeEditor from "./CodeEditor.svelte";

  let {
    node,
    nodes = [],
    edges = [],
    inputSchema = {},
    availableTools = [],
    onClose,
    onUpdateNode,
  } = $props();

  let centerTab = $state("parameters"); // "parameters" | "settings"
  let inputView = $state("schema"); // "schema" | "table" | "json"
  let outputView = $state("table"); // "schema" | "table" | "json"
  let editingMock = $state(false);
  let mockText = $state("");
  let activeOutBranch = $state(0);
  let copiedHint = $state("");

  let nodeType = $derived(node?.data?.nodeType || "mcp_tool");
  let config = $derived(node?.data?.config || {});
  let settings = $derived(
    node?.data?.settings || {
      alwaysOutputData: false,
      executeOnce: false,
      retryOnFail: false,
      onError: "stopWorkflow",
      notes: "",
      displayNoteInFlow: false,
    },
  );
  let toolMeta = $derived(
    node?.data?.tool
      ? availableTools.find((t) => t.name === node.data.tool) || null
      : null,
  );

  // Upstream nodes connected to this node
  let upstreamNodes = $derived.by(() => {
    const srcIds = edges.filter((e) => e.target === node.id).map((e) => e.source);
    return nodes.filter((n) => srcIds.includes(n.id));
  });

  let inputDataObj = $derived.by(() => {
    const out = {};
    for (const up of upstreamNodes) {
      out[up.id] = up.data?.mockOutput ?? up.data?.lastOutput ?? {
        _note: `${up.data?.label || up.id} 尚未产生输出（可在该节点右侧 OUTPUT 设置 Mock Data）`,
      };
    }
    return out;
  });

  let outBranches = $derived.by(() => {
    if (nodeType === "if" || nodeType === "condition") return ["True Branch", "False Branch"];
    if (nodeType === "switch") {
      const cases = Array.isArray(config.cases) && config.cases.length > 0 ? config.cases : ["case 1", "case 2"];
      return [...cases, "fallback"];
    }
    if (nodeType === "human_confirm") {
      return Array.isArray(config.options) && config.options.length > 0 ? config.options : ["确认", "取消"];
    }
    return null;
  });

  let currentOutput = $derived(node?.data?.lastOutput ?? node?.data?.mockOutput ?? null);

  function ensureSettings() {
    if (!node.data.settings) {
      node.data.settings = {
        alwaysOutputData: false,
        executeOnce: false,
        retryOnFail: false,
        onError: "stopWorkflow",
        notes: "",
        displayNoteInFlow: false,
      };
    }
  }

  function ensureConditions() {
    if (!Array.isArray(config.conditions) || config.conditions.length === 0) {
      node.data.config.conditions = [
        { left: config.expression || "", op: "exists", right: "" },
      ];
    }
  }

  function syncIfExpression() {
    const conds = node.data.config.conditions || [];
    node.data.config.expression = conds
      .map((c) => (c.op === "exists" || c.op === "notExists" || c.op === "isEmpty" ? `${c.left} ${c.op}` : `${c.left} ${c.op} ${c.right}`))
      .join(" && ");
  }

  function addCondition() {
    ensureConditions();
    node.data.config.conditions = [
      ...node.data.config.conditions,
      { left: "", op: "equals", right: "" },
    ];
    syncIfExpression();
    onUpdateNode?.(node);
  }

  function removeCondition(idx) {
    node.data.config.conditions = node.data.config.conditions.filter((_, i) => i !== idx);
    syncIfExpression();
    onUpdateNode?.(node);
  }

  function executeStepPreview() {
    let result;
    if (nodeType === "code" && (config.language || "javascript") === "javascript") {
      try {
        const items = Object.values(inputDataObj);
        const fn = new Function("items", "_items", config.code || "return items;");
        result = fn(items, items);
      } catch (e) {
        result = { error: String(e) };
      }
    } else if (nodeType === "if" || nodeType === "condition") {
      const conds = config.conditions || [];
      result = {
        branch: "true",
        evaluated: conds.length > 0 ? conds : config.expression || "",
        inputItems: Object.keys(inputDataObj).length || 1,
      };
    } else if (nodeType === "set") {
      try {
        result = JSON.parse(config.fieldsJson || "{}");
      } catch {
        result = { raw: config.fieldsJson || "" };
      }
    } else {
      result = {
        nodeId: node.id,
        type: nodeType,
        tool: node.data.tool || undefined,
        previewConfig: config,
      };
    }
    node.data.lastOutput = result;
    onUpdateNode?.(node);
  }

  function openMockEditor() {
    mockText = JSON.stringify(currentOutput ?? { sample: "value" }, null, 2);
    editingMock = true;
  }

  function saveMockData() {
    try {
      node.data.mockOutput = JSON.parse(mockText || "{}");
      editingMock = false;
      onUpdateNode?.(node);
    } catch {
      alert("Mock Data 必须是合法的 JSON");
    }
  }

  function copyExpr(expr) {
    navigator.clipboard?.writeText(expr).catch(() => {});
    copiedHint = expr;
    setTimeout(() => {
      if (copiedHint === expr) copiedHint = "";
    }, 1800);
  }

  $effect(() => {
    ensureSettings();
    if (nodeType === "if" || nodeType === "condition") {
      ensureConditions();
    }
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onClose?.();
  }}
/>

<div class="modal-backdrop" onclick={onClose} role="dialog" aria-modal="true">
  <div class="modal-shell" onclick={(e) => e.stopPropagation()}>
    <!-- Header -->
    <header class="modal-head">
      <div class="head-left">
        <div class="head-icon">
          <NodeIcon {nodeType} tool={node?.data?.tool || ""} size={22} />
        </div>
        <input
          class="title-input"
          type="text"
          bind:value={node.data.label}
          oninput={() => onUpdateNode?.(node)}
        />
        <span class="type-pill">{nodeType}</span>
      </div>
      <div class="head-right">
        {#if copiedHint}
          <span class="copy-toast">已复制 {copiedHint}</span>
        {/if}
        <button class="close-btn" onclick={onClose} title="关闭 (Esc)">×</button>
      </div>
    </header>

    <!-- 3-Column Body -->
    <div class="modal-body">
      <!-- LEFT: INPUT -->
      <section class="col col-side">
        <div class="col-head">
          <span class="col-title">INPUT</span>
          <div class="seg">
            <button class:active={inputView === "schema"} onclick={() => (inputView = "schema")}>Schema</button>
            <button class:active={inputView === "table"} onclick={() => (inputView = "table")}>Table</button>
            <button class:active={inputView === "json"} onclick={() => (inputView = "json")}>JSON</button>
          </div>
        </div>

        <div class="col-scroll">
          {#if upstreamNodes.length === 0}
            <div class="empty-hint">暂无上游连接节点</div>
          {:else if inputView === "json"}
            <pre class="code-box">{JSON.stringify(inputDataObj, null, 2)}</pre>
          {:else if inputView === "table"}
            {#each upstreamNodes as up}
              <div class="up-group">
                <div class="up-title">{up.data?.label || up.id} (<code>{up.id}</code>)</div>
                <table class="kv-table">
                  <tbody>
                    {#each Object.entries(inputDataObj[up.id] || {}) as [k, v]}
                      <tr onclick={() => copyExpr(`{{${up.id}.${k}}}`)} title="点击复制变量表达式">
                        <td class="k">{k}</td>
                        <td class="v">{typeof v === "object" ? JSON.stringify(v) : String(v)}</td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
            {/each}
          {:else}
            {#each upstreamNodes as up}
              <details open class="tree-grp">
                <summary class="tree-sum">
                  <span>{up.data?.label || up.id}</span>
                  <code>{up.id}</code>
                </summary>
                <div class="tree-fields">
                  {#each Object.entries(inputDataObj[up.id] || {}) as [k, v]}
                    <button class="field-chip" onclick={() => copyExpr(`{{${up.id}.${k}}}`)}>
                      <span class="ftype">{typeof v}</span>
                      <span class="fname">{k}</span>
                    </button>
                  {/each}
                </div>
              </details>
            {/each}
          {/if}

          <details open class="tree-grp" style="margin-top: 10px;">
            <summary class="tree-sum">
              <span>Variables and context</span>
              <code>inputs</code>
            </summary>
            <div class="tree-fields">
              {#each Object.keys(inputSchema || {}) as key}
                <button class="field-chip" onclick={() => copyExpr(`{{inputs.${key}}}`)}>
                  <span class="ftype">input</span>
                  <span class="fname">{key}</span>
                </button>
              {/each}
              {#if Object.keys(inputSchema || {}).length === 0}
                <div class="empty-hint">未定义工作流入参（可在工作流设置中添加）</div>
              {/if}
            </div>
          </details>
        </div>
      </section>

      <!-- CENTER: Parameters / Settings -->
      <section class="col col-center">
        <div class="col-head center-head">
          <div class="center-tabs">
            <button class:active={centerTab === "parameters"} onclick={() => (centerTab = "parameters")}>
              Parameters
            </button>
            <button class:active={centerTab === "settings"} onclick={() => (centerTab = "settings")}>
              Settings
            </button>
          </div>
          <button class="exec-btn" onclick={executeStepPreview}>
            ▶ Execute step
          </button>
        </div>

        <div class="col-scroll center-scroll">
          {#if centerTab === "parameters"}
            {#if nodeType === "if" || nodeType === "condition"}
              <div class="param-block">
                <div class="param-label">Conditions</div>
                {#each node.data.config.conditions || [] as cond, idx}
                  <div class="cond-row">
                    <input
                      type="text"
                      placeholder={"value1 / {{n1.field}}"}
                      bind:value={cond.left}
                      oninput={() => { syncIfExpression(); onUpdateNode?.(node); }}
                    />
                    <select
                      bind:value={cond.op}
                      onchange={() => { syncIfExpression(); onUpdateNode?.(node); }}
                    >
                      <option value="exists">exists</option>
                      <option value="notExists">does not exist</option>
                      <option value="equals">is equal to</option>
                      <option value="notEquals">is not equal to</option>
                      <option value="contains">contains</option>
                      <option value="gt">&gt;</option>
                      <option value="lt">&lt;</option>
                      <option value="isEmpty">is empty</option>
                    </select>
                    {#if cond.op !== "exists" && cond.op !== "notExists" && cond.op !== "isEmpty"}
                      <input
                        type="text"
                        placeholder="value2"
                        bind:value={cond.right}
                        oninput={() => { syncIfExpression(); onUpdateNode?.(node); }}
                      />
                    {/if}
                    <button class="icon-del" onclick={() => removeCondition(idx)} title="删除条件">×</button>
                  </div>
                {/each}
                <button class="add-cond-btn" onclick={addCondition}>+ Add condition</button>
              </div>

              <label class="toggle-row">
                <input type="checkbox" bind:checked={node.data.config.convertTypes} onchange={() => onUpdateNode?.(node)} />
                <span>Convert types where required</span>
              </label>

              <div class="sub-divider">Options</div>
              <label class="toggle-row">
                <input type="checkbox" bind:checked={node.data.config.ignoreCase} onchange={() => onUpdateNode?.(node)} />
                <span>Ignore Case</span>
              </label>

            {:else if nodeType === "code"}
              <label class="param-field">
                <span>Mode</span>
                <select bind:value={node.data.config.mode} onchange={() => onUpdateNode?.(node)}>
                  <option value="runOnceForAllItems">Run Once for All Items</option>
                  <option value="runOnceForEachItem">Run Once for Each Item</option>
                </select>
              </label>

              <label class="param-field">
                <span>Language</span>
                <select bind:value={node.data.config.language} onchange={() => onUpdateNode?.(node)}>
                  <option value="javascript">JavaScript</option>
                  <option value="python">Python</option>
                </select>
              </label>

              <div class="param-field">
                <span>{(node.data.config.language || "javascript") === "python" ? "Python" : "JavaScript"}</span>
                <CodeEditor
                  language={node.data.config.language || "javascript"}
                  rows={11}
                  bind:value={node.data.config.code}
                  oninput={() => onUpdateNode?.(node)}
                />
              </div>

              <div class="warn-callout">
                JavaScript 可直接点击右上角 <strong>Execute step</strong> 在本地沙箱试跑；Python 脚本将作为工作流指令交由执行端处理。
              </div>

            {:else if nodeType === "human_confirm"}
              <label class="param-field">
                <span>确认提示语（支持 {"{{nodeId.field}}"} 变量）</span>
                <textarea rows="4" bind:value={node.data.config.prompt} oninput={() => onUpdateNode?.(node)}></textarea>
              </label>
              <label class="param-field">
                <span>分支选项（逗号分隔，实时同步节点端口）</span>
                <input
                  type="text"
                  value={(node.data.config.options || []).join(", ")}
                  onchange={(e) => {
                    node.data.config.options = e.currentTarget.value.split(",").map((s) => s.trim()).filter(Boolean);
                    onUpdateNode?.(node);
                  }}
                />
              </label>

            {:else if nodeType === "switch"}
              <label class="param-field">
                <span>匹配表达式</span>
                <input type="text" class="mono" bind:value={node.data.config.expression} oninput={() => onUpdateNode?.(node)} />
              </label>
              <label class="param-field">
                <span>分支 Cases（逗号分隔）</span>
                <input
                  type="text"
                  value={(node.data.config.cases || []).join(", ")}
                  onchange={(e) => {
                    node.data.config.cases = e.currentTarget.value.split(",").map((s) => s.trim()).filter(Boolean);
                    onUpdateNode?.(node);
                  }}
                />
              </label>

            {:else if nodeType === "set"}
              <label class="param-field">
                <span>Fields (JSON)</span>
                <textarea rows="10" class="code-editor" bind:value={node.data.config.fieldsJson} oninput={() => onUpdateNode?.(node)}></textarea>
              </label>

            {:else if nodeType === "http_request"}
              <label class="param-field">
                <span>Method</span>
                <select bind:value={node.data.config.method} onchange={() => onUpdateNode?.(node)}>
                  <option value="GET">GET</option>
                  <option value="POST">POST</option>
                  <option value="PUT">PUT</option>
                  <option value="DELETE">DELETE</option>
                </select>
              </label>
              <label class="param-field">
                <span>URL</span>
                <input type="text" class="mono" bind:value={node.data.config.url} oninput={() => onUpdateNode?.(node)} />
              </label>
              <label class="param-field">
                <span>Headers (JSON)</span>
                <textarea rows="4" class="code-editor" bind:value={node.data.config.headersJson} oninput={() => onUpdateNode?.(node)}></textarea>
              </label>
              <label class="param-field">
                <span>Body</span>
                <textarea rows="5" class="code-editor" bind:value={node.data.config.bodyText} oninput={() => onUpdateNode?.(node)}></textarea>
              </label>

            {:else if nodeType === "wait"}
              <label class="param-field">
                <span>等待秒数</span>
                <input type="number" min="1" bind:value={node.data.config.seconds} oninput={() => onUpdateNode?.(node)} />
              </label>

            {:else if nodeType === "mcp_tool"}
              <div class="info-card">
                <div><strong>MCP Tool:</strong> <code>{node.data.tool}</code></div>
                {#if toolMeta}
                  <div class="muted">{toolMeta.description}</div>
                {/if}
              </div>
              {#if toolMeta?.inputSchema?.properties}
                {#each Object.entries(toolMeta.inputSchema.properties) as [key, prop]}
                  {#if key.toLowerCase().includes("sql")}
                    <div class="param-field">
                      <span>{key} <small>({prop.type || "sql"})</small></span>
                      <CodeEditor
                        language="sql"
                        rows={11}
                        placeholder={prop.description || "SELECT ..."}
                        value={node.data.config[key] ?? ""}
                        oninput={(val) => {
                          node.data.config[key] = val;
                          onUpdateNode?.(node);
                        }}
                      />
                    </div>
                  {:else}
                    <label class="param-field">
                      <span>{key} <small>({prop.type || "any"})</small></span>
                      <input
                        type="text"
                        placeholder={prop.description || "留空由 AI 自动补全"}
                        value={node.data.config[key] ?? ""}
                        oninput={(e) => {
                          node.data.config[key] = e.currentTarget.value;
                          onUpdateNode?.(node);
                        }}
                      />
                    </label>
                  {/if}
                {/each}
              {/if}

            {:else}
              <label class="param-field">
                <span>执行说明 / 指令</span>
                <textarea rows="6" bind:value={node.data.config.instruction} oninput={() => onUpdateNode?.(node)}></textarea>
              </label>
            {/if}
          {:else}
            <!-- SETTINGS TAB (matches n8n screenshots) -->
            <label class="toggle-row">
              <input type="checkbox" bind:checked={node.data.settings.alwaysOutputData} onchange={() => onUpdateNode?.(node)} />
              <span>Always Output Data</span>
            </label>
            <label class="toggle-row">
              <input type="checkbox" bind:checked={node.data.settings.executeOnce} onchange={() => onUpdateNode?.(node)} />
              <span>Execute Once</span>
            </label>
            <label class="toggle-row">
              <input type="checkbox" bind:checked={node.data.settings.retryOnFail} onchange={() => onUpdateNode?.(node)} />
              <span>Retry On Fail</span>
            </label>

            <label class="param-field">
              <span>On Error</span>
              <select bind:value={node.data.settings.onError} onchange={() => onUpdateNode?.(node)}>
                <option value="stopWorkflow">Stop Workflow (Halt execution and fail workflow)</option>
                <option value="continue">Continue (Pass error message as regular output)</option>
                <option value="continueErrorOutput">Continue (using error output)</option>
              </select>
            </label>

            <label class="param-field">
              <span>Notes</span>
              <textarea rows="4" bind:value={node.data.settings.notes} oninput={() => onUpdateNode?.(node)}></textarea>
            </label>

            <label class="toggle-row">
              <input type="checkbox" bind:checked={node.data.settings.displayNoteInFlow} onchange={() => onUpdateNode?.(node)} />
              <span>Display Note in Flow?</span>
            </label>

            <div class="ver-footer">{nodeType} node version 1 (Latest)</div>
          {/if}
        </div>
      </section>

      <!-- RIGHT: OUTPUT -->
      <section class="col col-side">
        <div class="col-head">
          <span class="col-title">OUTPUT</span>
          <div class="out-right">
            <div class="seg">
              <button class:active={outputView === "schema"} onclick={() => (outputView = "schema")}>Schema</button>
              <button class:active={outputView === "table"} onclick={() => (outputView = "table")}>Table</button>
              <button class:active={outputView === "json"} onclick={() => (outputView = "json")}>JSON</button>
            </div>
            <button class="pencil-btn" onclick={openMockEditor} title="编辑 Mock Data">✎</button>
          </div>
        </div>

        {#if outBranches}
          <div class="branch-tabs">
            {#each outBranches as b, i}
              <button class:active={activeOutBranch === i} onclick={() => (activeOutBranch = i)}>
                {b}
              </button>
            {/each}
          </div>
        {/if}

        <div class="col-scroll">
          {#if editingMock}
            <div class="mock-box">
              <div class="param-label">编辑 Mock Output (JSON)</div>
              <textarea rows="12" class="code-editor" bind:value={mockText}></textarea>
              <div class="mock-actions">
                <button class="btn-sm" onclick={() => (editingMock = false)}>取消</button>
                <button class="btn-sm primary" onclick={saveMockData}>保存 Mock Data</button>
              </div>
            </div>
          {:else if currentOutput == null}
            <div class="empty-out">
              <div class="muted">No output data</div>
              <button class="btn-sm" onclick={executeStepPreview}>Execute step</button>
              <button class="link-btn" onclick={openMockEditor}>or set mock data</button>
            </div>
          {:else if outputView === "json"}
            <pre class="code-box">{JSON.stringify(currentOutput, null, 2)}</pre>
          {:else if outputView === "table" && typeof currentOutput === "object" && !Array.isArray(currentOutput)}
            <table class="kv-table">
              <tbody>
                {#each Object.entries(currentOutput) as [k, v]}
                  <tr>
                    <td class="k">{k}</td>
                    <td class="v">{typeof v === "object" ? JSON.stringify(v) : String(v)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else}
            <pre class="code-box">{JSON.stringify(currentOutput, null, 2)}</pre>
          {/if}
        </div>
      </section>
    </div>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 200;
    background: var(--wf-glass-backdrop, rgba(4, 7, 14, 0.42));
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .modal-shell {
    width: 94vw;
    height: 88vh;
    background: var(--wf-glass-modal, rgba(20, 25, 36, 0.74));
    backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    -webkit-backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    color: var(--wf-text, #e5e7eb);
    border: 1px solid var(--wf-glass-border-strong, rgba(255, 255, 255, 0.24));
    border-radius: var(--wf-radius-modal, 22px);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: var(--wf-glass-shadow, 0 24px 60px rgba(0, 0, 0, 0.45)), var(--wf-glass-specular, inset 0 1px 0 rgba(255, 255, 255, 0.25));
  }
  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    border-bottom: 1px solid var(--wf-glass-border);
    background: transparent;
  }
  .head-left {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .head-icon {
    display: flex;
    align-items: center;
  }
  .title-input {
    font-size: 15px;
    font-weight: 600;
    background: transparent;
    border: 1px solid transparent;
    color: var(--wf-text);
    padding: 3px 6px;
    border-radius: 6px;
  }
  .title-input:hover, .title-input:focus {
    border-color: var(--wf-border-strong);
    background: var(--wf-card);
  }
  .type-pill {
    font-size: 11px;
    color: var(--wf-muted);
    background: var(--wf-active-tab);
    padding: 2px 8px;
    border-radius: 999px;
  }
  .head-right {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .copy-toast {
    font-size: 11px;
    color: #10b981;
  }
  .close-btn {
    background: transparent;
    border: 1px solid var(--wf-border);
    color: var(--wf-muted);
    width: 28px;
    height: 28px;
    border-radius: 6px;
    font-size: 17px;
    cursor: pointer;
  }
  .modal-body {
    flex: 1;
    display: grid;
    grid-template-columns: 1fr 1.35fr 1fr;
    min-height: 0;
  }
  .col {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--wf-border);
  }
  .col:last-child {
    border-right: none;
  }
  .col-side {
    background: rgba(255, 255, 255, 0.02);
  }
  .col-center {
    background: transparent;
  }
  .col-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-bottom: 1px solid var(--wf-border);
    gap: 8px;
  }
  .col-title {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--wf-muted);
  }
  .seg {
    display: flex;
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    border-radius: 6px;
    padding: 2px;
  }
  .seg button {
    background: transparent;
    border: none;
    color: var(--wf-muted);
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 4px;
    cursor: pointer;
  }
  .seg button.active {
    background: var(--wf-card);
    color: var(--wf-text);
    font-weight: 600;
  }
  .center-tabs {
    display: flex;
    gap: 14px;
  }
  .center-tabs button {
    background: transparent;
    border: none;
    border-bottom: 2px solid transparent;
    color: var(--wf-muted);
    font-size: 13px;
    font-weight: 600;
    padding: 4px 2px;
    cursor: pointer;
  }
  .center-tabs button.active {
    color: var(--wf-text);
    border-bottom-color: var(--wf-text);
  }
  .exec-btn {
    background: #1f2937;
    color: #fff;
    border: 1px solid #374151;
    border-radius: 7px;
    padding: 5px 12px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .exec-btn:hover {
    background: #111827;
  }
  .col-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .tree-grp {
    border: 1px solid var(--wf-glass-border);
    border-radius: 14px;
    padding: 9px 11px;
    background: var(--wf-glass-card);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12);
  }
  .tree-sum {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .tree-fields {
    margin-top: 8px;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .field-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    color: var(--wf-text);
    border-radius: 6px;
    padding: 3px 7px;
    font-size: 11px;
    cursor: pointer;
  }
  .field-chip:hover {
    border-color: #3b82f6;
  }
  .ftype {
    color: var(--wf-muted);
    font-size: 10px;
  }
  .param-block, .param-field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12px;
  }
  .param-label {
    font-weight: 600;
    font-size: 12px;
  }
  .cond-row {
    display: grid;
    grid-template-columns: 1fr 120px 1fr 24px;
    gap: 6px;
    align-items: center;
  }
  .icon-del {
    background: transparent;
    border: none;
    color: var(--wf-muted);
    cursor: pointer;
    font-size: 15px;
  }
  .add-cond-btn {
    align-self: flex-start;
    background: var(--wf-card);
    border: 1px solid var(--wf-border-strong);
    color: var(--wf-text);
    border-radius: 6px;
    padding: 5px 10px;
    font-size: 12px;
    cursor: pointer;
  }
  .sub-divider {
    font-size: 12px;
    font-weight: 600;
    padding-top: 8px;
    border-top: 1px solid var(--wf-border);
  }
  .toggle-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    cursor: pointer;
  }
  .code-editor {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 12px;
    line-height: 1.45;
  }
  .warn-callout {
    background: rgba(245, 158, 11, 0.12);
    border: 1px solid rgba(245, 158, 11, 0.45);
    border-radius: 8px;
    padding: 8px 10px;
    font-size: 11.5px;
    line-height: 1.45;
  }
  .info-card {
    background: var(--wf-glass-card);
    border: 1px solid var(--wf-glass-border);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12);
    border-radius: 14px;
    padding: 10px 11px;
    font-size: 12px;
  }
  .ver-footer {
    margin-top: 8px;
    padding-top: 10px;
    border-top: 1px solid var(--wf-border);
    font-size: 11px;
    color: var(--wf-muted);
  }
  .out-right {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .pencil-btn {
    background: transparent;
    border: 1px solid var(--wf-border);
    color: var(--wf-muted);
    border-radius: 6px;
    padding: 3px 7px;
    cursor: pointer;
    font-size: 12px;
  }
  .branch-tabs {
    display: flex;
    gap: 10px;
    padding: 6px 14px 0;
    border-bottom: 1px solid var(--wf-border);
  }
  .branch-tabs button {
    background: transparent;
    border: none;
    border-bottom: 2px solid transparent;
    color: var(--wf-muted);
    font-size: 12px;
    padding: 5px 2px;
    cursor: pointer;
  }
  .branch-tabs button.active {
    color: var(--wf-text);
    border-bottom-color: var(--wf-text);
    font-weight: 600;
  }
  .empty-out {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
  }
  .empty-hint, .muted {
    font-size: 11.5px;
    color: var(--wf-muted);
  }
  .btn-sm {
    background: var(--wf-card);
    border: 1px solid var(--wf-border-strong);
    color: var(--wf-text);
    border-radius: 6px;
    padding: 5px 10px;
    font-size: 12px;
    cursor: pointer;
  }
  .btn-sm.primary {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
  .link-btn {
    background: transparent;
    border: none;
    color: #3b82f6;
    font-size: 12px;
    cursor: pointer;
  }
  .mock-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .mock-actions {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
  .code-box {
    margin: 0;
    padding: 10px;
    border-radius: 8px;
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    font-size: 11.5px;
    overflow-x: auto;
  }
  .kv-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 11.5px;
  }
  .kv-table td {
    border-bottom: 1px solid var(--wf-border);
    padding: 5px 6px;
    vertical-align: top;
  }
  .kv-table td.k {
    font-weight: 600;
    width: 38%;
    color: var(--wf-muted);
  }
  .up-title {
    font-size: 11.5px;
    font-weight: 600;
    margin-bottom: 4px;
  }
  input, select, textarea {
    background: var(--wf-card);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 12px;
  }
</style>
