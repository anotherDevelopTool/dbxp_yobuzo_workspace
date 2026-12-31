<script>
  import DynamicFieldsForm from "./DynamicFieldsForm.svelte";

  let {
    data = {},
    title = "",
    onChange,
  } = $props();

  let newKey = $state("");

  const entries = $derived(Object.entries(data && typeof data === "object" && !Array.isArray(data) ? data : {}));

  function updateKey(key, val) {
    onChange?.({ ...data, [key]: val });
  }

  function removeKey(key) {
    const next = { ...data };
    delete next[key];
    onChange?.(next);
  }

  function addKey() {
    const k = newKey.trim();
    if (!k || k in (data || {})) return;
    onChange?.({ ...data, [k]: "" });
    newKey = "";
  }

  function inferInputType(key, val) {
    if (typeof val === "boolean") return "boolean";
    if (typeof val === "number") return "number";
    if (val && typeof val === "object" && !Array.isArray(val)) return "object";
    if (Array.isArray(val)) return "array";
    return "string";
  }

  const ENUM_OPTIONS = {
    mode: ["filter", "insights"],
    timeMode: ["relative", "absolute"],
    color: ["amber", "blue", "green", "red", "purple", "slate", "cyan"],
    theme: ["auto", "dark", "light"],
  };
</script>

<div class="df-box">
  {#if title}
    <div class="df-title">{title}</div>
  {/if}

  <div class="df-grid">
    {#each entries as [k, v] (k)}
      {@const kind = inferInputType(k, v)}
      {#if kind === "object"}
        <div class="df-nested">
          <div class="df-nested-head">
            <code class="df-key">{k}</code>
            <button type="button" class="df-del-btn" onclick={() => removeKey(k)} title="删除字段">×</button>
          </div>
          <DynamicFieldsForm data={v} onChange={(next) => updateKey(k, next)} />
        </div>
      {:else if kind === "boolean"}
        <div class="df-row">
          <code class="df-key">{k}</code>
          <label class="df-toggle">
            <input
              type="checkbox"
              checked={v}
              onchange={(e) => updateKey(k, e.currentTarget.checked)}
            />
            <span>{v ? "true" : "false"}</span>
          </label>
          <button type="button" class="df-del-btn" onclick={() => removeKey(k)} title="删除字段">×</button>
        </div>
      {:else if kind === "number"}
        <div class="df-row">
          <code class="df-key">{k}</code>
          <input
            class="input df-input"
            type="number"
            step="any"
            value={v}
            oninput={(e) => {
              const raw = e.currentTarget.value;
              updateKey(k, raw === "" ? 0 : Number(raw));
            }}
          />
          <button type="button" class="df-del-btn" onclick={() => removeKey(k)} title="删除字段">×</button>
        </div>
      {:else if kind === "array"}
        <div class="df-row">
          <code class="df-key">{k}</code>
          <input
            class="input df-input"
            value={v.join(", ")}
            placeholder="逗号分隔多项"
            oninput={(e) =>
              updateKey(
                k,
                e.currentTarget.value
                  .split(",")
                  .map((s) => s.trim())
                  .filter(Boolean)
              )}
          />
          <button type="button" class="df-del-btn" onclick={() => removeKey(k)} title="删除字段">×</button>
        </div>
      {:else if ENUM_OPTIONS[k]}
        <div class="df-row">
          <code class="df-key">{k}</code>
          <select
            class="input df-input"
            value={v ?? ""}
            onchange={(e) => updateKey(k, e.currentTarget.value)}
          >
            {#each ENUM_OPTIONS[k] as opt}
              <option value={opt}>{opt}</option>
            {/each}
          </select>
          <button type="button" class="df-del-btn" onclick={() => removeKey(k)} title="删除字段">×</button>
        </div>
      {:else}
        <div class="df-row">
          <code class="df-key">{k}</code>
          <input
            class="input df-input"
            value={v ?? ""}
            oninput={(e) => updateKey(k, e.currentTarget.value)}
          />
          <button type="button" class="df-del-btn" onclick={() => removeKey(k)} title="删除字段">×</button>
        </div>
      {/if}
    {/each}
  </div>

  <div class="df-add">
    <input
      class="input df-add-input"
      bind:value={newKey}
      placeholder="添加参数键名..."
      onkeydown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          addKey();
        }
      }}
    />
    <button type="button" class="btn btn-ghost btn-sm" onclick={addKey} disabled={!newKey.trim()}>
      + 添加字段
    </button>
  </div>
</div>

<style>
  .df-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .df-title {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--muted);
  }

  .df-grid {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .df-row {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr) 24px;
    align-items: center;
    gap: 8px;
  }

  .df-key {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
    color: var(--ym-key, #93c5fd);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .df-input {
    font-size: 12px;
    padding: 4px 8px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .df-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    cursor: pointer;
  }

  .df-nested {
    border: 1px solid var(--border);
    border-left: 2px solid var(--ym-dash, #38bdf8);
    border-radius: 6px;
    padding: 8px 10px;
    background: var(--ym-surface-2, rgba(148, 163, 184, 0.06));
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .df-nested-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .df-del-btn {
    border: none;
    background: transparent;
    color: var(--muted);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
    padding: 2px 4px;
    border-radius: 4px;
  }

  .df-del-btn:hover {
    color: #ef4444;
    background: rgba(239, 68, 68, 0.1);
  }

  .df-add {
    display: flex;
    gap: 6px;
    align-items: center;
    margin-top: 2px;
  }

  .df-add-input {
    max-width: 220px;
    font-size: 11.5px;
    padding: 3px 7px;
  }
</style>
