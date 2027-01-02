<script>
  import JsonObjectFormNode from "./JsonObjectFormNode.svelte";

  let {
    name = "",
    value = null,
    depth = 0,
    expandSignal = 0,
    collapseSignal = 0,
    removable = false,
    accent = "",
    onChange,
    onRemove,
  } = $props();

  let open = $state(depth < 1);
  let adding = $state(false);
  let newKey = $state("");
  let newType = $state("string");
  let rawJsonStrMode = $state(false);

  $effect(() => {
    if (expandSignal > 0) open = true;
  });

  $effect(() => {
    if (collapseSignal > 0 && depth > 0) open = false;
  });

  let parsedJsonStr = $derived.by(() => {
    if (typeof value !== "string") return null;
    const t = value.trim();
    if (!((t.startsWith("{") && t.endsWith("}")) || (t.startsWith("[") && t.endsWith("]")))) {
      return null;
    }
    try {
      const p = JSON.parse(t);
      return p && typeof p === "object" ? p : null;
    } catch {
      return null;
    }
  });

  let isJsonStr = $derived(parsedJsonStr !== null);
  let isArr = $derived(Array.isArray(value));
  let isObj = $derived(value !== null && typeof value === "object" && !isArr);
  let isContainer = $derived(isArr || isObj);
  let isBool = $derived(typeof value === "boolean");
  let isNum = $derived(typeof value === "number");
  let isStr = $derived(typeof value === "string");
  let isNull = $derived(value === null || value === undefined);
  let isLongStr = $derived(isStr && !isJsonStr && (value.includes("\n") || value.length > 90));

  let childCount = $derived(isArr ? value.length : isObj ? Object.keys(value).length : 0);

  let typeLabel = $derived(
    isArr ? `array [${childCount}]` :
    isObj ? `object {${childCount}}` :
    isBool ? "boolean" :
    isNum ? "number" :
    isNull ? "null" : "string"
  );

  function setChild(kOrIdx, nextChildVal) {
    if (isArr) {
      const next = [...value];
      next[kOrIdx] = nextChildVal;
      onChange?.(next);
    } else if (isObj) {
      onChange?.({ ...value, [kOrIdx]: nextChildVal });
    }
  }

  function removeChild(kOrIdx) {
    if (isArr) {
      const next = value.filter((_, i) => i !== kOrIdx);
      onChange?.(next);
    } else if (isObj) {
      const next = { ...value };
      delete next[kOrIdx];
      onChange?.(next);
    }
  }

  function defaultForType(t) {
    if (t === "number") return 0;
    if (t === "boolean") return false;
    if (t === "object") return {};
    if (t === "array") return [];
    if (t === "null") return null;
    return "";
  }

  function submitAdd() {
    const val = defaultForType(newType);
    if (isArr) {
      onChange?.([...value, val]);
      open = true;
      adding = false;
      return;
    }
    const k = newKey.trim();
    if (!k) return;
    if (Object.prototype.hasOwnProperty.call(value, k)) return;
    onChange?.({ ...value, [k]: val });
    newKey = "";
    adding = false;
    open = true;
  }

  function handleNumInput(e) {
    const raw = e.currentTarget.value;
    if (raw === "" || raw === "-") {
      onChange?.(0);
      return;
    }
    const n = Number(raw);
    if (Number.isFinite(n)) onChange?.(n);
  }
</script>

{#if isContainer}
  <div
    class="jfn-group"
    class:root-card={depth === 0}
    style={accent ? `--jfn-accent: ${accent};` : ""}
  >
    <div class="jfn-group-head">
      <button type="button" class="jfn-caret-btn" onclick={() => (open = !open)}>
        <span class="jfn-caret">{open ? "▾" : "▸"}</span>
        {#if name !== ""}
          <span class="jfn-key" class:root-key={depth === 0}>{name}</span>
        {/if}
        <span class="jfn-type" class:arr={isArr}>{typeLabel}</span>
      </button>

      <div class="jfn-head-actions">
        <button
          type="button"
          class="jfn-mini-btn"
          title={isArr ? "追加元素" : "追加字段"}
          onclick={(e) => {
            e.stopPropagation();
            if (isArr) {
              adding = !adding;
              open = true;
            } else {
              adding = !adding;
              open = true;
            }
          }}
        >
          + 追加
        </button>
        {#if removable}
          <button type="button" class="jfn-mini-btn danger" title="删除" onclick={() => onRemove?.()}>×</button>
        {/if}
      </div>
    </div>

    {#if adding}
      <div class="jfn-add-row">
        {#if !isArr}
          <input
            type="text"
            class="jfn-add-input"
            placeholder="字段名..."
            bind:value={newKey}
            onkeydown={(e) => { if (e.key === "Enter") submitAdd(); if (e.key === "Escape") adding = false; }}
          />
        {/if}
        <select class="jfn-add-sel" bind:value={newType}>
          <option value="string">string</option>
          <option value="number">number</option>
          <option value="boolean">boolean</option>
          <option value="object">object</option>
          <option value="array">array</option>
          <option value="null">null</option>
        </select>
        <button type="button" class="jfn-mini-btn ok" onclick={submitAdd}>确定</button>
        <button type="button" class="jfn-mini-btn" onclick={() => (adding = false)}>取消</button>
      </div>
    {/if}

    {#if open}
      <div class="jfn-children">
        {#if childCount === 0}
          <div class="jfn-empty">{isArr ? "空数组 []" : "空对象 {}"}</div>
        {:else if isArr}
          {#each value as item, idx (idx)}
            <JsonObjectFormNode
              name={`[${idx}]`}
              value={item}
              depth={depth + 1}
              {expandSignal}
              {collapseSignal}
              removable={true}
              onChange={(nv) => setChild(idx, nv)}
              onRemove={() => removeChild(idx)}
            />
          {/each}
        {:else}
          {#each Object.entries(value) as [k, v] (k)}
            <JsonObjectFormNode
              name={k}
              value={v}
              depth={depth + 1}
              {expandSignal}
              {collapseSignal}
              removable={true}
              onChange={(nv) => setChild(k, nv)}
              onRemove={() => removeChild(k)}
            />
          {/each}
        {/if}
      </div>
    {/if}
  </div>
{:else if isJsonStr && !rawJsonStrMode}
  <div class="jfn-group json-str-card" style="--jfn-accent: #f59e0b;">
    <div class="jfn-group-head">
      <button type="button" class="jfn-caret-btn" onclick={() => (open = !open)}>
        <span class="jfn-caret">{open ? "▾" : "▸"}</span>
        <span class="jfn-key">{name}</span>
        <span class="jfn-type json-str">JSON 展开</span>
      </button>
      <div class="jfn-head-actions">
        <button
          type="button"
          class="jfn-mini-btn"
          title="切换为原始 JSON 字符串编辑"
          onclick={() => (rawJsonStrMode = true)}
        >
          原文
        </button>
        {#if removable}
          <button type="button" class="jfn-mini-btn danger" title="删除" onclick={() => onRemove?.()}>×</button>
        {/if}
      </div>
    </div>
    {#if open}
      <div class="jfn-children">
        <JsonObjectFormNode
          name=""
          value={parsedJsonStr}
          depth={depth + 1}
          {expandSignal}
          {collapseSignal}
          onChange={(nv) => onChange?.(JSON.stringify(nv, null, 2))}
        />
      </div>
    {/if}
  </div>
{:else}
  <div class="jfn-leaf" class:multiline={isLongStr || (isJsonStr && rawJsonStrMode)}>
    <div class="jfn-leaf-k">
      <span class="jfn-key" title={String(name)}>{name}</span>
      <span class="jfn-tbadge">{isJsonStr ? "json" : isBool ? "bool" : isNum ? "num" : isNull ? "null" : "str"}</span>
      {#if isJsonStr && rawJsonStrMode}
        <button type="button" class="jfn-mini-btn" onclick={() => (rawJsonStrMode = false)}>表单</button>
      {/if}
    </div>

    <div class="jfn-leaf-v">
      {#if isBool}
        <label class="jfn-bool">
          <input type="checkbox" checked={value} onchange={(e) => onChange?.(e.currentTarget.checked)} />
          <span>{value ? "true" : "false"}</span>
        </label>
      {:else if isNum}
        <input type="number" class="jfn-input" value={value} oninput={handleNumInput} />
      {:else if isNull}
        <div class="jfn-null-row">
          <span class="jfn-null-pill">null</span>
          <button type="button" class="jfn-mini-btn" onclick={() => onChange?.("")}>转为文本</button>
        </div>
      {:else if isLongStr || (isJsonStr && rawJsonStrMode)}
        <textarea
          class="jfn-textarea"
          value={value}
          oninput={(e) => onChange?.(e.currentTarget.value)}
          spellcheck="false"
        ></textarea>
      {:else}
        <input
          type="text"
          class="jfn-input"
          value={value}
          oninput={(e) => onChange?.(e.currentTarget.value)}
          spellcheck="false"
        />
      {/if}
    </div>

    {#if removable}
      <button type="button" class="jfn-mini-btn danger jfn-del" title="删除字段" onclick={() => onRemove?.()}>×</button>
    {/if}
  </div>
{/if}

<style>
  .jfn-group {
    border-left: 2px solid var(--jfn-accent, var(--pg-border, rgba(148, 163, 184, 0.35)));
    padding-left: 8px;
    margin: 2px 0;
  }
  .jfn-group.root-card {
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.14));
    border-left: 3px solid var(--jfn-accent, #3b82f6);
    border-radius: 8px;
    padding: 6px 8px;
    margin-bottom: 8px;
    background: var(--pg-solid, #ffffff);
  }

  .jfn-group-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    min-height: 24px;
  }
  .jfn-caret-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: transparent;
    padding: 2px 4px;
    border-radius: 4px;
    cursor: pointer;
    color: var(--pg-text, #0f172a);
    min-width: 0;
  }
  .jfn-caret-btn:hover {
    background: var(--pg-hover, #f1f5f9);
  }
  .jfn-caret {
    font-size: 10px;
    color: var(--pg-muted, #64748b);
    width: 10px;
    flex-shrink: 0;
  }
  .jfn-key {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--pg-text, #0f172a);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .jfn-key.root-key {
    font-size: 12.5px;
    font-weight: 700;
  }
  .jfn-type {
    font-size: 10px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    color: var(--pg-muted, #64748b);
    background: var(--pg-panel, #f1f5f9);
    border-radius: 4px;
    padding: 1px 5px;
    flex-shrink: 0;
  }
  .jfn-type.arr {
    color: #7c3aed;
    background: rgba(124, 58, 237, 0.1);
  }
  .jfn-type.json-str {
    color: #d97706;
    background: rgba(245, 158, 11, 0.14);
  }
  .jfn-group.json-str-card {
    background: rgba(245, 158, 11, 0.03);
    border-radius: 6px;
    padding: 4px 6px 4px 8px;
  }

  .jfn-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex-shrink: 0;
  }
  .jfn-mini-btn {
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.14));
    background: transparent;
    color: var(--pg-text-soft, #475569);
    font-size: 10.5px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 4px;
    cursor: pointer;
    height: 20px;
    line-height: 1;
  }
  .jfn-mini-btn:hover {
    background: var(--pg-hover, #f1f5f9);
    color: var(--pg-text, #0f172a);
  }
  .jfn-mini-btn.ok {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
  .jfn-mini-btn.danger {
    border-color: transparent;
    color: var(--pg-muted, #94a3b8);
    padding: 1px 4px;
  }
  .jfn-mini-btn.danger:hover {
    color: #dc2626;
    background: rgba(220, 38, 38, 0.1);
  }

  .jfn-add-row {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 4px 0 4px 16px;
    flex-wrap: wrap;
  }
  .jfn-add-input,
  .jfn-add-sel {
    height: 24px;
    padding: 0 6px;
    font-size: 11px;
    border-radius: 5px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.2));
    background: var(--pg-solid, #fff);
    color: var(--pg-text, #0f172a);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .jfn-children {
    margin-top: 3px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .jfn-empty {
    font-size: 11px;
    color: var(--pg-muted, #94a3b8);
    padding: 3px 6px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .jfn-leaf {
    display: grid;
    grid-template-columns: minmax(120px, 190px) minmax(0, 1fr) auto;
    align-items: center;
    gap: 6px;
    padding: 2px 4px;
    border-radius: 5px;
  }
  .jfn-leaf.multiline {
    align-items: start;
  }
  .jfn-leaf:hover {
    background: var(--pg-hover, rgba(15, 23, 42, 0.03));
  }
  .jfn-leaf-k {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    overflow: hidden;
  }
  .jfn-tbadge {
    font-size: 9.5px;
    color: var(--pg-muted, #94a3b8);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    flex-shrink: 0;
  }
  .jfn-leaf-v {
    min-width: 0;
  }
  .jfn-input {
    width: 100%;
    height: 24px;
    padding: 0 7px;
    border-radius: 5px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.16));
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
  }
  .jfn-input:focus,
  .jfn-textarea:focus {
    outline: none;
    border-color: #3b82f6;
  }
  .jfn-textarea {
    width: 100%;
    min-height: 54px;
    padding: 4px 7px;
    border-radius: 5px;
    border: 1px solid var(--pg-border, rgba(15, 23, 42, 0.16));
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
    resize: vertical;
  }
  .jfn-bool {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    color: var(--pg-text, #0f172a);
    cursor: pointer;
  }
  .jfn-null-row {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .jfn-null-pill {
    font-size: 10.5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    color: var(--pg-muted, #64748b);
    background: var(--pg-panel, #f1f5f9);
    border-radius: 4px;
    padding: 2px 6px;
  }
  .jfn-del {
    opacity: 0.45;
  }
  .jfn-leaf:hover .jfn-del {
    opacity: 1;
  }
</style>
