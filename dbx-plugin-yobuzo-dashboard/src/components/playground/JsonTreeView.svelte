<script>
  import Self from "./JsonTreeView.svelte";

  let {
    value = null,
    keyName = "",
    pathPrefix = "",
    depth = 0,
    expandSignal = 0,
    collapseSignal = 0,
    onPickValue,
  } = $props();

  let curPath = $derived(
    keyName !== "" ? (pathPrefix ? `${pathPrefix}.${keyName}` : keyName) : pathPrefix,
  );

  let open = $state(depth < 2);

  $effect(() => {
    if (expandSignal > 0) open = true;
  });

  $effect(() => {
    if (collapseSignal > 0) open = depth < 1;
  });

  let isArray = $derived(Array.isArray(value));
  let isObject = $derived(value !== null && typeof value === "object" && !isArray);
  let entries = $derived(
    isArray
      ? value.map((v, i) => [String(i), v])
      : isObject
        ? Object.entries(value)
        : [],
  );
  let valueType = $derived(value === null ? "null" : typeof value);
</script>

{#if isArray || isObject}
  <div class="jt-node">
    <button type="button" class="jt-toggle" onclick={() => (open = !open)}>
      <span class="jt-chev" class:open>›</span>
      {#if keyName !== ""}
        <span class="jt-key">"{keyName}"</span><span class="jt-punc">: </span>
      {/if}
      <span class="jt-punc">{isArray ? "[" : "{"}</span>
      {#if !open}
        <span class="jt-meta">{entries.length} {isArray ? "items" : "keys"}</span>
        <span class="jt-punc">{isArray ? "]" : "}"}</span>
      {/if}
    </button>
    {#if open}
      <div class="jt-children">
        {#each entries as [k, v], i (k)}
          <div class="jt-row">
            <Self
              value={v}
              keyName={isArray ? "" : k}
              pathPrefix={curPath}
              depth={depth + 1}
              {expandSignal}
              {collapseSignal}
              {onPickValue}
            />
          </div>
        {/each}
      </div>
      <div class="jt-close"><span class="jt-punc">{isArray ? "]" : "}"}</span></div>
    {/if}
  </div>
{:else}
  <div class="jt-leaf">
    {#if keyName !== ""}
      <span class="jt-key">"{keyName}"</span><span class="jt-punc">: </span>
    {/if}
    {#if valueType === "string"}
      <span class="jt-str">"{value}"</span>
    {:else if valueType === "number"}
      <span class="jt-num">{value}</span>
    {:else if valueType === "boolean"}
      <span class="jt-bool">{String(value)}</span>
    {:else}
      <span class="jt-null">null</span>
    {/if}
    {#if onPickValue && keyName && value !== null && value !== ""}
      <button
        type="button"
        class="jt-pick"
        title={`コンテキスト変数へ追加: ${curPath}`}
        onclick={() => onPickValue?.(curPath || keyName, value)}
      >
        +Ctx
      </button>
    {/if}
  </div>
{/if}

<style>
  .jt-node,
  .jt-leaf {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
    line-height: 1.5;
  }
  .jt-toggle {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    background: transparent;
    border: none;
    padding: 0;
    color: inherit;
    font: inherit;
    cursor: pointer;
    text-align: left;
  }
  .jt-toggle:hover {
    opacity: 0.85;
  }
  .jt-chev {
    display: inline-block;
    width: 12px;
    color: var(--text-muted, #94a3b8);
    transition: transform 0.12s ease;
  }
  .jt-chev.open {
    transform: rotate(90deg);
  }
  .jt-children {
    padding-left: 16px;
    border-left: 1px dashed rgba(148, 163, 184, 0.25);
    margin-left: 5px;
  }
  .jt-close {
    padding-left: 14px;
  }
  .jt-key {
    color: var(--pg-jt-key, #0284c7);
  }
  .jt-str {
    color: var(--pg-jt-str, #059669);
    word-break: break-all;
  }
  .jt-num {
    color: var(--pg-jt-num, #d97706);
  }
  .jt-bool {
    color: var(--pg-jt-bool, #7c3aed);
    font-weight: 600;
  }
  .jt-null {
    color: #94a3b8;
    font-style: italic;
  }
  .jt-punc {
    color: var(--text-muted, #94a3b8);
  }
  .jt-meta {
    color: var(--text-muted, #94a3b8);
    font-size: 11px;
    margin: 0 4px;
  }
  .jt-pick {
    margin-left: 6px;
    font-size: 10px;
    padding: 0 5px;
    border-radius: 4px;
    border: 1px solid rgba(59, 130, 246, 0.4);
    background: rgba(59, 130, 246, 0.12);
    color: #60a5fa;
    cursor: pointer;
    opacity: 0;
    transition: opacity 0.12s ease;
  }
  .jt-leaf:hover .jt-pick {
    opacity: 1;
  }
</style>
