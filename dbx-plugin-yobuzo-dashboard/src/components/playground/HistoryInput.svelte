<script>
  let {
    store = null,
    fieldKey = "",
    value = "",
    placeholder = "",
    inputmode = undefined,
    className = "",
    variant = "form", // "form" | "table"
    ctxFilled = false,
    onInput,
    onChange,
  } = $props();

  let open = $state(false);
  let activeIdx = $state(-1);

  let allItems = $derived(store?.getFieldHistory ? store.getFieldHistory(fieldKey) : []);
  let filteredItems = $derived.by(() => {
    const q = String(value ?? "").trim().toLowerCase();
    if (!q) return allItems;
    // If exact match is already selected, still show all options so user can switch
    const exactOnly = allItems.length > 0 && allItems.some((it) => it.toLowerCase() === q);
    if (exactOnly) return allItems;
    return allItems.filter((it) => it.toLowerCase().includes(q));
  });

  function handleFocus() {
    if (allItems.length > 0) {
      open = true;
      activeIdx = -1;
    }
  }

  function handleBlur() {
    // Record manually entered value on blur
    if (store?.recordFieldValue && fieldKey && String(value ?? "").trim() !== "") {
      store.recordFieldValue(fieldKey, value);
    }
    setTimeout(() => {
      open = false;
      activeIdx = -1;
    }, 120);
  }

  function handleKeydown(e) {
    if (!open && e.key === "ArrowDown" && allItems.length > 0) {
      e.preventDefault();
      open = true;
      activeIdx = 0;
      return;
    }
    if (!open) return;
    if (e.key === "Escape") {
      open = false;
      activeIdx = -1;
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      if (filteredItems.length > 0) {
        activeIdx = (activeIdx + 1) % filteredItems.length;
      }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (filteredItems.length > 0) {
        activeIdx = activeIdx <= 0 ? filteredItems.length - 1 : activeIdx - 1;
      }
    } else if (e.key === "Enter" && activeIdx >= 0 && filteredItems[activeIdx] !== undefined) {
      e.preventDefault();
      pickItem(filteredItems[activeIdx]);
    }
  }

  function pickItem(item) {
    onInput?.(item);
    onChange?.(item);
    open = false;
    activeIdx = -1;
  }

  function removeItem(e, item) {
    e.preventDefault();
    e.stopPropagation();
    store?.removeFieldHistoryValue?.(fieldKey, item);
  }

  function clearAll(e) {
    e.preventDefault();
    e.stopPropagation();
    store?.clearFieldHistory?.(fieldKey);
    open = false;
  }
</script>

<div class="hi-wrap {variant} {className}">
  <input
    type="text"
    {inputmode}
    class="hi-input {variant}"
    class:has-toggle={allItems.length > 0}
    class:ctx-filled={ctxFilled}
    {placeholder}
    {value}
    autocomplete="off"
    onfocus={handleFocus}
    onblur={handleBlur}
    onkeydown={handleKeydown}
    oninput={(e) => {
      onInput?.(e.currentTarget.value);
      if (allItems.length > 0) open = true;
    }}
  />

  {#if allItems.length > 0}
    <button
      type="button"
      class="hi-toggle"
      tabindex="-1"
      title="入力履歴から選択"
      onmousedown={(e) => {
        e.preventDefault();
        open = !open;
      }}
    >
      ▾
    </button>
  {/if}

  {#if open && filteredItems.length > 0}
    <div class="hi-menu" role="listbox">
      {#each filteredItems as item, i (item)}
        <div
          class="hi-item"
          class:active={i === activeIdx}
          class:current={String(value ?? "") === item}
          role="option"
          aria-selected={i === activeIdx}
          tabindex="-1"
          onmousedown={(e) => {
            e.preventDefault();
            pickItem(item);
          }}
        >
          <span class="hi-val" title={item}>{item}</span>
          <button
            type="button"
            class="hi-del"
            title="この履歴を削除"
            onmousedown={(e) => removeItem(e, item)}
          >
            ×
          </button>
        </div>
      {/each}

      {#if allItems.length > 1}
        <div class="hi-foot">
          <span class="hi-cnt">履歴 {allItems.length} 件</span>
          <button type="button" class="hi-clear" onmousedown={clearAll}>クリア</button>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .hi-wrap {
    position: relative;
    display: flex;
    align-items: center;
    min-width: 0;
  }
  .hi-wrap.form.str {
    flex: 1;
    max-width: 480px;
  }
  .hi-wrap.form.num {
    width: 108px;
  }
  .hi-wrap.table {
    flex: 1;
    width: 100%;
  }

  .hi-input {
    width: 100%;
    box-sizing: border-box;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11.5px;
    color: var(--pg-text);
    transition: border-color 0.1s ease, box-shadow 0.1s ease, background 0.1s ease;
  }
  .hi-input.has-toggle {
    padding-right: 22px;
  }

  .hi-input.form {
    height: 25px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
  }
  .hi-input.form:focus {
    outline: none;
    border-color: #3b82f6;
    background: var(--pg-solid);
    box-shadow: 0 0 0 2px rgba(59, 130, 246, 0.14);
  }
  .hi-input.form.ctx-filled {
    background: var(--pg-solid);
    border-color: var(--pg-green-border);
  }

  .hi-input.table {
    height: 25px;
    padding: 0 7px;
    border-radius: 5px;
    border: 1px solid transparent;
    background: transparent;
  }
  .hi-input.table:hover {
    border-color: var(--pg-border);
    background: var(--pg-bg-soft);
  }
  .hi-input.table:focus {
    outline: none;
    border-color: #3b82f6;
    background: var(--pg-solid);
  }

  .hi-toggle {
    position: absolute;
    right: 3px;
    top: 50%;
    transform: translateY(-50%);
    width: 18px;
    height: 18px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--pg-muted);
    font-size: 10px;
    line-height: 1;
    cursor: pointer;
    padding: 0;
  }
  .hi-toggle:hover {
    background: var(--pg-panel);
    color: var(--pg-accent-fg);
  }

  .hi-menu {
    position: absolute;
    left: 0;
    right: 0;
    top: calc(100% + 3px);
    z-index: 120;
    min-width: 180px;
    max-height: 220px;
    overflow-y: auto;
    border-radius: 8px;
    border: 1px solid var(--pg-accent-border);
    background: var(--pg-solid);
    box-shadow: var(--pg-shadow-pop);
    padding: 4px 0;
  }

  .hi-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 4px 8px;
    cursor: pointer;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11.5px;
    color: var(--pg-text);
  }
  .hi-item:hover,
  .hi-item.active {
    background: var(--pg-accent-soft);
    color: var(--pg-accent-fg);
  }
  .hi-item.current .hi-val {
    font-weight: 700;
  }

  .hi-val {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hi-del {
    width: 18px;
    height: 18px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--pg-muted);
    font-size: 13px;
    line-height: 1;
    cursor: pointer;
    opacity: 0;
    flex-shrink: 0;
  }
  .hi-item:hover .hi-del,
  .hi-item.active .hi-del {
    opacity: 1;
  }
  .hi-del:hover {
    background: var(--pg-red-bg);
    color: var(--pg-red-fg);
  }

  .hi-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 8px 2px;
    margin-top: 2px;
    border-top: 1px solid var(--pg-border);
    font-size: 10px;
    color: var(--pg-muted);
  }
  .hi-clear {
    border: none;
    background: transparent;
    color: var(--pg-red-fg);
    font-size: 10px;
    font-weight: 700;
    cursor: pointer;
    padding: 1px 4px;
  }
</style>
