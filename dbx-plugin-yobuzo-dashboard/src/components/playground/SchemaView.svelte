<script>
  import JsonTreeView from "./JsonTreeView.svelte";
  import SchemaTableNode from "./SchemaTableNode.svelte";

  let {
    reqSchema = null,
    respSchema = null,
    schemaSource = null,
  } = $props();

  let mode = $state("table"); // "table" | "json"
  let expandSignal = $state(0);
  let collapseSignal = $state(0);

  let reqSrc = $derived(schemaSource?.request || "");
  let respSrc = $derived(schemaSource?.response || "");
</script>

<div class="sv-wrap">
  <div class="sv-toolbar">
    <div class="sv-seg">
      <button type="button" class:active={mode === "table"} onclick={() => (mode = "table")}>
        テーブル
      </button>
      <button type="button" class:active={mode === "json"} onclick={() => (mode = "json")}>
        JSON Schema
      </button>
    </div>

    <div class="sv-actions">
      <button type="button" class="sv-btn" onclick={() => (expandSignal += 1)}>すべて展開</button>
      <button type="button" class="sv-btn" onclick={() => (collapseSignal += 1)}>すべて折畳</button>
    </div>
  </div>

  <div class="sv-grid">
    <!-- Request Schema Card -->
    <div class="sv-card accent-blue">
      <div class="sv-card-head">
        <strong>Request Schema</strong>
        {#if reqSrc}
          <span class="sv-src-pill">{reqSrc}</span>
        {/if}
      </div>
      <div class="sv-card-body">
        {#if !reqSchema}
          <div class="sv-empty">Request Schema なし</div>
        {:else if mode === "table"}
          <SchemaTableNode schema={reqSchema} {expandSignal} {collapseSignal} />
        {:else}
          <div class="sv-json-wrap">
            <JsonTreeView value={reqSchema} {expandSignal} {collapseSignal} />
          </div>
        {/if}
      </div>
    </div>

    <!-- Response Schema Card -->
    <div class="sv-card accent-green">
      <div class="sv-card-head">
        <strong>Response Schema (200)</strong>
        {#if respSrc}
          <span class="sv-src-pill green">{respSrc}</span>
        {/if}
      </div>
      <div class="sv-card-body">
        {#if !respSchema}
          <div class="sv-empty">Response Schema なし</div>
        {:else if mode === "table"}
          <SchemaTableNode schema={respSchema} {expandSignal} {collapseSignal} />
        {:else}
          <div class="sv-json-wrap">
            <JsonTreeView value={respSchema} {expandSignal} {collapseSignal} />
          </div>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .sv-wrap {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .sv-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .sv-seg {
    display: inline-flex;
    align-items: center;
    padding: 2px;
    border: 1px solid var(--pg-border);
    border-radius: 9px;
    background: var(--pg-panel);
    gap: 2px;
  }
  .sv-seg button {
    padding: 4px 11px;
    font-size: 11.5px;
    font-weight: 600;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--pg-muted);
    cursor: pointer;
  }
  .sv-seg button.active {
    background: var(--pg-solid);
    color: var(--pg-accent-fg);
    box-shadow: 0 1px 2px rgba(15, 23, 42, 0.12);
  }

  .sv-actions {
    display: flex;
    gap: 6px;
  }

  .sv-btn {
    padding: 4px 10px;
    border-radius: 7px;
    border: 1px solid var(--pg-border);
    background: var(--pg-solid);
    color: var(--pg-text-soft);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .sv-btn:hover {
    border-color: var(--pg-accent-border);
    color: var(--pg-accent-fg);
  }

  .sv-grid {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 12px;
    align-items: stretch;
  }

  .sv-card {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-radius: 10px;
    border: 1px solid var(--pg-border);
    border-left-width: 3px;
    background: var(--pg-solid);
    overflow: hidden;
    box-shadow: var(--pg-shadow-card);
  }
  .sv-card.accent-blue { border-left-color: #3b82f6; }
  .sv-card.accent-green { border-left-color: #10b981; }

  .sv-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 9px 13px;
    border-bottom: 1px solid var(--pg-border);
    font-size: 12.5px;
    color: var(--pg-text);
  }

  .sv-src-pill {
    padding: 1px 7px;
    border-radius: 999px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 10px;
    font-weight: 700;
    background: var(--pg-blue-bg);
    color: var(--pg-blue-fg);
  }
  .sv-src-pill.green {
    background: var(--pg-green-bg);
    color: var(--pg-green-fg);
  }

  .sv-card-body {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 6px 8px;
  }

  .sv-json-wrap {
    padding: 6px 8px;
  }

  .sv-empty {
    padding: 18px 10px;
    text-align: center;
    font-size: 12px;
    color: var(--pg-muted);
  }
</style>
