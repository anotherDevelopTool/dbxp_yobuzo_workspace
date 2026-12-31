<script>
  import SchemaTableNode from "./SchemaTableNode.svelte";

  let {
    schema = null,
    depth = 0,
    expandSignal = 0,
    collapseSignal = 0,
  } = $props();

  let expandedMap = $state({});

  $effect(() => {
    if (expandSignal > 0) {
      const next = {};
      for (const f of fields) {
        if (f.hasChildren) next[f.key] = true;
      }
      expandedMap = next;
    }
  });

  $effect(() => {
    if (collapseSignal > 0) {
      const next = {};
      for (const f of fields) {
        if (f.hasChildren) next[f.key] = false;
      }
      expandedMap = next;
    }
  });

  let effectiveProps = $derived.by(() => {
    if (!schema || typeof schema !== "object") return {};
    if (schema.properties && typeof schema.properties === "object") return schema.properties;
    if (schema.items?.properties && typeof schema.items.properties === "object") return schema.items.properties;
    return {};
  });

  let requiredSet = $derived.by(() => {
    const req = Array.isArray(schema?.required)
      ? schema.required
      : Array.isArray(schema?.items?.required)
        ? schema.items.required
        : [];
    return new Set(req);
  });

  let fields = $derived.by(() => {
    return Object.entries(effectiveProps).map(([key, prop]) => {
      const p = prop && typeof prop === "object" ? prop : {};
      const isObj = Boolean(p.properties && typeof p.properties === "object");
      const isArrObj = p.type === "array" && Boolean(p.items?.properties && typeof p.items.properties === "object");
      const childSchema = isObj ? p : isArrObj ? p.items : null;
      const childCount = childSchema ? Object.keys(childSchema.properties || {}).length : 0;
      const rawType = p.type || (isObj ? "object" : p.items ? "array" : "any");
      let typeText = rawType;
      let tone = "str";
      if (rawType === "boolean") {
        typeText = "bool";
        tone = "bool";
      } else if (rawType === "integer") {
        typeText = "int";
        tone = "num";
      } else if (rawType === "number") {
        typeText = "num";
        tone = "num";
      } else if (rawType === "string") {
        typeText = p.format ? `str:${p.format}` : "str";
        tone = "str";
      } else if (rawType === "array") {
        const itType = p.items?.type || (isArrObj ? "obj" : "");
        typeText = itType ? `arr<${itType}>` : "arr";
        tone = "arr";
      } else if (rawType === "object") {
        typeText = "obj";
        tone = "obj";
      }

      return {
        key,
        required: requiredSet.has(key),
        typeText,
        tone,
        desc: p.description || "",
        example: p.example !== undefined ? p.example : p.default !== undefined ? p.default : undefined,
        enumVals: Array.isArray(p.enum) ? p.enum : [],
        hasChildren: childCount > 0,
        childSchema,
        childCount,
        isArrObj,
      };
    });
  });

  function isOpen(f) {
    if (f.key in expandedMap) return Boolean(expandedMap[f.key]);
    return depth === 0 && f.childCount <= 8;
  }

  function toggle(f) {
    expandedMap = { ...expandedMap, [f.key]: !isOpen(f) };
  }
</script>

{#if fields.length === 0}
  <div class="st-empty">
    {#if schema?.type}
      <span class="st-type str">{schema.type}</span>
      {#if schema.description}
        <span class="st-desc">{schema.description}</span>
      {/if}
    {:else}
      <span>プロパティ定義なし</span>
    {/if}
  </div>
{:else}
  <div class="st-list">
    {#each fields as f (f.key)}
      {@const open = f.hasChildren && isOpen(f)}
      <div class="st-item" class:nested={depth > 0}>
        {#if f.hasChildren}
          <button type="button" class="st-row clickable" onclick={() => toggle(f)}>
            <span class="st-name-col">
              <span class="st-caret">{open ? "▾" : "▸"}</span>
              <span class="st-key">{f.key}</span>
              {#if f.required}<span class="st-star">*</span>{/if}
              <span class="st-count">{f.isArrObj ? `[{${f.childCount}}]` : `{${f.childCount}}`}</span>
            </span>
            <span class="st-type {f.tone}">{f.typeText}</span>
            <span class="st-meta-col">
              {#if f.desc}<span class="st-desc">{f.desc}</span>{/if}
            </span>
          </button>

          {#if open}
            <div class="st-children">
              <SchemaTableNode
                schema={f.childSchema}
                depth={depth + 1}
                {expandSignal}
                {collapseSignal}
              />
            </div>
          {/if}
        {:else}
          <div class="st-row">
            <span class="st-name-col">
              <span class="st-spacer"></span>
              <span class="st-key">{f.key}</span>
              {#if f.required}<span class="st-star">*</span>{/if}
            </span>
            <span class="st-type {f.tone}">{f.typeText}</span>
            <span class="st-meta-col">
              {#if f.desc}<span class="st-desc">{f.desc}</span>{/if}
              {#if f.enumVals.length > 0}
                <span class="st-enum-wrap">
                  {#each f.enumVals.slice(0, 6) as ev}
                    <span class="st-enum">{String(ev)}</span>
                  {/each}
                  {#if f.enumVals.length > 6}
                    <span class="st-enum">+{f.enumVals.length - 6}</span>
                  {/if}
                </span>
              {/if}
              {#if f.example !== undefined && f.example !== "" && typeof f.example !== "object"}
                <span class="st-ex">例: <code>{String(f.example)}</code></span>
              {/if}
            </span>
          </div>
        {/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .st-list {
    display: flex;
    flex-direction: column;
  }

  .st-item {
    border-bottom: 1px solid var(--pg-border);
  }
  .st-item:last-child {
    border-bottom: none;
  }

  .st-row {
    width: 100%;
    display: grid;
    grid-template-columns: minmax(140px, 1.15fr) auto minmax(0, 1.2fr);
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border: none;
    background: transparent;
    color: var(--pg-text);
    text-align: left;
    font-size: 12px;
    transition: background 0.1s ease;
  }
  .st-row.clickable {
    cursor: pointer;
  }
  .st-row:hover {
    background: var(--pg-hover);
  }

  .st-name-col {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .st-caret {
    width: 11px;
    font-size: 10px;
    color: var(--pg-accent-fg);
    flex-shrink: 0;
  }
  .st-spacer {
    width: 11px;
    flex-shrink: 0;
  }
  .st-key {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-weight: 600;
    font-size: 12px;
    color: var(--pg-text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .st-star {
    color: #ef4444;
    font-weight: 700;
  }
  .st-count {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 10px;
    font-weight: 700;
    padding: 0 5px;
    border-radius: 5px;
    background: var(--pg-accent-soft);
    color: var(--pg-accent-fg);
    flex-shrink: 0;
  }

  .st-type {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 1px 6px;
    border-radius: 5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 10.5px;
    font-weight: 700;
    white-space: nowrap;
  }
  .st-type.str { background: var(--pg-green-bg); color: var(--pg-green-fg); }
  .st-type.num { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .st-type.bool { background: var(--pg-purple-bg); color: var(--pg-purple-fg); }
  .st-type.arr { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }
  .st-type.obj { background: var(--pg-sky-bg); color: var(--pg-sky-fg); }

  .st-meta-col {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
    min-width: 0;
  }
  .st-desc {
    font-size: 11.5px;
    color: var(--pg-muted);
    word-break: break-word;
  }
  .st-enum-wrap {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 3px;
  }
  .st-enum {
    padding: 0 5px;
    border-radius: 4px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 10px;
    background: var(--pg-panel);
    color: var(--pg-text-soft);
    border: 1px solid var(--pg-border);
  }
  .st-ex {
    font-size: 10.5px;
    color: var(--pg-muted);
  }
  .st-ex code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    color: var(--pg-text-soft);
  }

  .st-children {
    margin: 0 0 6px 14px;
    padding-left: 8px;
    border-left: 2px solid var(--pg-accent-border);
    background: var(--pg-bg-soft);
    border-radius: 0 6px 6px 0;
  }

  .st-empty {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 8px;
    font-size: 12px;
    color: var(--pg-muted);
  }
</style>
