<script>
  import BodyFormNode from "./BodyFormNode.svelte";

  let {
    schema = null,
    value = {},
    requiredKeys = [],
    depth = 0,
    pathPrefix = "",
    fillHints = {},
    onChange,
  } = $props();

  let expandedMap = $state({});

  let fields = $derived.by(() => {
    const props = schema?.properties && typeof schema.properties === "object" ? schema.properties : {};
    const valObj = value && typeof value === "object" && !Array.isArray(value) ? value : {};
    const keys = [];
    for (const k of Object.keys(props)) keys.push(k);
    for (const k of Object.keys(valObj)) {
      if (!keys.includes(k)) keys.push(k);
    }
    const reqSet = new Set(Array.isArray(requiredKeys) ? requiredKeys : []);

    return keys.map((key) => {
      const pSchema = props[key] || {};
      const val = valObj[key];
      let kind = pSchema.type;
      if (!kind) {
        if (pSchema.properties && typeof pSchema.properties === "object") kind = "object";
        else if (Array.isArray(val)) kind = "array";
        else if (val && typeof val === "object") kind = "object";
        else if (typeof val === "boolean") kind = "boolean";
        else if (typeof val === "number") kind = "number";
        else kind = "string";
      }
      if (kind === "object" || (pSchema.properties && typeof pSchema.properties === "object")) {
        const subProps = pSchema.properties || {};
        const subVal = val && typeof val === "object" && !Array.isArray(val) ? val : {};
        const childKeys = new Set([...Object.keys(subProps), ...Object.keys(subVal)]);
        return {
          key,
          kind: "object",
          required: reqSet.has(key),
          schema: pSchema,
          value: subVal,
          count: childKeys.size,
          desc: pSchema.description || "",
        };
      }
      return {
        key,
        kind,
        required: reqSet.has(key),
        schema: pSchema,
        value: val,
        desc: pSchema.description || "",
      };
    });
  });

  function isObjExpanded(key, count) {
    if (key in expandedMap) return Boolean(expandedMap[key]);
    // Expand smaller objects by default, collapse very large ones (like wayTo {18})
    return count <= 14;
  }

  function toggleObj(key, count) {
    expandedMap = { ...expandedMap, [key]: !isObjExpanded(key, count) };
  }

  function updateField(key, nextVal) {
    const base = value && typeof value === "object" && !Array.isArray(value) ? { ...value } : {};
    base[key] = nextVal;
    onChange?.(base);
  }

  function handleNumberInput(key, raw) {
    if (raw === "") {
      updateField(key, "");
      return;
    }
    const n = Number(raw);
    updateField(key, Number.isFinite(n) ? n : raw);
  }

  function handleArrayInput(key, raw) {
    try {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) {
        updateField(key, parsed);
        return;
      }
    } catch {
      // keep raw string while editing
    }
    updateField(key, raw);
  }

  function typeLabel(kind) {
    if (kind === "boolean") return "bool";
    if (kind === "number" || kind === "integer") return "num";
    if (kind === "array") return "arr";
    return "str";
  }

  function typeTone(kind) {
    if (kind === "boolean") return "bool";
    if (kind === "number" || kind === "integer") return "num";
    if (kind === "array") return "arr";
    return "str";
  }
</script>

<div class="bf-list" style:--depth={depth}>
  {#each fields as f (f.key)}
    {@const curPath = pathPrefix ? `${pathPrefix}.${f.key}` : f.key}
    {@const ctxSource = fillHints?.[curPath] || ""}
    {#if f.kind === "object"}
      {@const open = isObjExpanded(f.key, f.count)}
      <div class="bf-obj-card" class:open>
        <button
          type="button"
          class="bf-obj-head"
          onclick={() => toggleObj(f.key, f.count)}
        >
          <span class="bf-caret">{open ? "▾" : "▸"}</span>
          <span class="bf-obj-name">{f.key}</span>
          {#if f.required}<span class="bf-star">*</span>{/if}
          <span class="bf-obj-count">{`{${f.count}}`}</span>
          {#if f.desc}
            <span class="bf-obj-desc">{f.desc}</span>
          {/if}
        </button>

        {#if open}
          <div class="bf-obj-body">
            <BodyFormNode
              schema={f.schema}
              value={f.value}
              requiredKeys={f.schema?.required || []}
              depth={depth + 1}
              pathPrefix={curPath}
              {fillHints}
              onChange={(nextObj) => updateField(f.key, nextObj)}
            />
          </div>
        {/if}
      </div>
    {:else}
      <div class="bf-row" class:from-ctx={Boolean(ctxSource)}>
        <div class="bf-label" title={ctxSource || f.desc || f.key}>
          <span class="bf-key">{f.key}</span>
          {#if f.required}<span class="bf-star">*</span>{/if}
          {#if ctxSource}
            <span class="bf-ctx-badge" title={ctxSource}>ctx</span>
          {/if}
        </div>

        <span class="bf-type {typeTone(f.kind)}">{typeLabel(f.kind)}</span>

        <div class="bf-control">
          {#if f.kind === "boolean"}
            <input
              type="checkbox"
              class="bf-check"
              checked={Boolean(f.value)}
              onchange={(e) => updateField(f.key, e.currentTarget.checked)}
            />
          {:else if f.kind === "number" || f.kind === "integer"}
            <input
              type="text"
              inputmode="decimal"
              class="bf-input num"
              class:ctx-filled={Boolean(ctxSource)}
              placeholder="0"
              value={f.value !== undefined && f.value !== null ? String(f.value) : ""}
              oninput={(e) => handleNumberInput(f.key, e.currentTarget.value)}
            />
          {:else if f.kind === "array"}
            <input
              type="text"
              class="bf-input arr"
              class:ctx-filled={Boolean(ctxSource)}
              placeholder="[]"
              value={Array.isArray(f.value) ? JSON.stringify(f.value) : String(f.value ?? "")}
              onchange={(e) => handleArrayInput(f.key, e.currentTarget.value)}
            />
          {:else}
            <input
              type="text"
              class="bf-input str"
              class:ctx-filled={Boolean(ctxSource)}
              placeholder={f.desc || ""}
              value={f.value !== undefined && f.value !== null ? String(f.value) : ""}
              oninput={(e) => updateField(f.key, e.currentTarget.value)}
            />
          {/if}
        </div>
      </div>
    {/if}
  {/each}
</div>

<style>
  .bf-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .bf-row {
    display: grid;
    grid-template-columns: minmax(170px, 230px) 48px minmax(0, 1fr);
    align-items: center;
    gap: 12px;
    min-height: 30px;
  }

  .bf-label {
    display: flex;
    align-items: center;
    gap: 3px;
    min-width: 0;
  }

  .bf-key {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--pg-text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .bf-star {
    color: #ef4444;
    font-weight: 700;
    font-size: 12px;
  }

  .bf-ctx-badge {
    display: inline-flex;
    align-items: center;
    padding: 1px 6px;
    margin-left: 4px;
    border-radius: 999px;
    background: var(--pg-green-bg);
    border: 1px solid var(--pg-green-border);
    color: var(--pg-green-fg);
    font-size: 10px;
    font-weight: 800;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    flex-shrink: 0;
  }

  .bf-input.ctx-filled {
    background: var(--pg-green-bg);
    border-color: var(--pg-green-border);
  }

  .bf-type {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 21px;
    padding: 0 7px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 700;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    letter-spacing: 0.01em;
  }

  .bf-type.bool {
    background: var(--pg-purple-bg);
    color: var(--pg-purple-fg);
  }

  .bf-type.num {
    background: var(--pg-amber-bg);
    color: var(--pg-amber-fg);
  }

  .bf-type.str {
    background: var(--pg-green-bg);
    color: var(--pg-green-fg);
  }

  .bf-type.arr {
    background: var(--pg-blue-bg);
    color: var(--pg-blue-fg);
  }

  .bf-control {
    display: flex;
    align-items: center;
    min-width: 0;
  }

  .bf-check {
    width: 15px;
    height: 15px;
    accent-color: #3b82f6;
    cursor: pointer;
    margin: 0;
  }

  .bf-input {
    height: 30px;
    padding: 0 11px;
    border-radius: 8px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text);
    font-size: 12.5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    transition: border-color 0.12s ease, box-shadow 0.12s ease;
  }

  .bf-input:focus {
    outline: none;
    border-color: #3b82f6;
    box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.16);
  }

  .bf-input.num {
    width: 112px;
  }

  .bf-input.str {
    width: 100%;
    max-width: 440px;
  }

  .bf-input.arr {
    width: 100%;
    max-width: 440px;
  }

  /* Nested object card */
  .bf-obj-card {
    border: 1px solid var(--pg-blue-border);
    border-radius: 10px;
    background: var(--pg-solid);
    overflow: hidden;
  }

  .bf-obj-card.open {
    border-color: var(--pg-accent-border);
    border-left: 3px solid #3b82f6;
  }

  .bf-obj-head {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border: none;
    background: var(--pg-accent-soft);
    cursor: pointer;
    text-align: left;
    transition: background 0.12s ease;
  }

  .bf-obj-head:hover {
    background: var(--pg-accent-soft-2);
  }

  .bf-caret {
    color: var(--pg-accent-fg);
    font-size: 11px;
    width: 10px;
    text-align: center;
  }

  .bf-obj-name {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--pg-blue-fg);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }

  .bf-obj-count {
    font-size: 11px;
    font-weight: 700;
    color: var(--pg-accent-fg);
    background: var(--pg-blue-bg);
    padding: 1px 7px;
    border-radius: 6px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }

  .bf-obj-desc {
    font-size: 11px;
    color: var(--pg-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .bf-obj-body {
    padding: 12px 16px;
    background: var(--pg-solid);
  }
</style>
