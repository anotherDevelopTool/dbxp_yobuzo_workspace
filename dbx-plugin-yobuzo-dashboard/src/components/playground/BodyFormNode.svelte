<script>
  import BodyFormNode from "./BodyFormNode.svelte";
  import HistoryInput from "./HistoryInput.svelte";
  import { buildExampleFromSchema } from "../../lib/playground/contextEngine.js";

  let {
    store = null,
    schema = null,
    value = {},
    requiredKeys = [],
    depth = 0,
    pathPrefix = "",
    fillHints = {},
    expandSignal = 0,
    collapseSignal = 0,
    onChange,
  } = $props();

  let expandedMap = $state({});
  let arrJsonMode = $state({});
  let arrJsonDraft = $state({});
  let arrJsonError = $state({});
  let openCtxPickerPath = $state("");

  function pickCandidateValue(field, candVal) {
    if (field.kind === "number" || field.kind === "integer") {
      const n = Number(candVal);
      updateField(field.key, Number.isFinite(n) ? n : candVal);
    } else if (field.kind === "boolean") {
      updateField(field.key, candVal === true || String(candVal).toLowerCase() === "true");
    } else {
      updateField(field.key, String(candVal ?? ""));
    }
    openCtxPickerPath = "";
  }

  $effect(() => {
    if (expandSignal > 0) {
      const next = {};
      for (const f of fields) {
        if (f.kind === "object" || f.kind === "array") next[f.key] = true;
      }
      expandedMap = next;
    }
  });

  $effect(() => {
    if (collapseSignal > 0) {
      const next = {};
      for (const f of fields) {
        if (f.kind === "object" || f.kind === "array") next[f.key] = false;
      }
      expandedMap = next;
    }
  });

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
      if (kind === "array") {
        const arrVal = Array.isArray(val) ? val : [];
        return {
          key,
          kind: "array",
          required: reqSet.has(key),
          schema: pSchema,
          value: arrVal,
          count: arrVal.length,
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
    return count <= 14;
  }

  function isArrExpanded(key, count) {
    if (key in expandedMap) return Boolean(expandedMap[key]);
    return count > 0 || depth === 0;
  }

  function toggleCard(key, currentOpen) {
    expandedMap = { ...expandedMap, [key]: !currentOpen };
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

  // Array helpers (Option A)
  function defaultArrItem(field, forceKind = "") {
    if (forceKind === "object") return {};
    if (forceKind === "string") return "";
    if (field.schema?.items) {
      const ex = buildExampleFromSchema(field.schema.items);
      if (ex !== null && ex !== undefined) return ex;
    }
    if (field.value.length > 0) {
      const first = field.value[0];
      if (first && typeof first === "object" && !Array.isArray(first)) {
        const clone = {};
        for (const k of Object.keys(first)) {
          const v = first[k];
          clone[k] = typeof v === "number" ? 0 : typeof v === "boolean" ? false : "";
        }
        return clone;
      }
      if (typeof first === "number") return 0;
      if (typeof first === "boolean") return false;
      return "";
    }
    return {};
  }

  function addArrItem(field, forceKind = "") {
    const nextItem = defaultArrItem(field, forceKind);
    const nextArr = [...field.value, nextItem];
    updateField(field.key, nextArr);
    expandedMap = { ...expandedMap, [field.key]: true };
    if (arrJsonMode[field.key]) {
      arrJsonDraft = { ...arrJsonDraft, [field.key]: JSON.stringify(nextArr, null, 2) };
      arrJsonError = { ...arrJsonError, [field.key]: "" };
    }
  }

  function updateArrItem(field, idx, nextItem) {
    const nextArr = field.value.map((it, i) => (i === idx ? nextItem : it));
    updateField(field.key, nextArr);
  }

  function removeArrItem(field, idx) {
    const nextArr = field.value.filter((_, i) => i !== idx);
    updateField(field.key, nextArr);
  }

  function toggleArrJson(field, e) {
    e?.stopPropagation?.();
    const on = !arrJsonMode[field.key];
    arrJsonMode = { ...arrJsonMode, [field.key]: on };
    if (on) {
      expandedMap = { ...expandedMap, [field.key]: true };
      arrJsonDraft = { ...arrJsonDraft, [field.key]: JSON.stringify(field.value, null, 2) };
      arrJsonError = { ...arrJsonError, [field.key]: "" };
    }
  }

  function handleArrJsonInput(field, raw) {
    arrJsonDraft = { ...arrJsonDraft, [field.key]: raw };
    try {
      const parsed = JSON.parse(raw);
      if (!Array.isArray(parsed)) {
        arrJsonError = { ...arrJsonError, [field.key]: "JSON 配列 ([...]) を入力してください" };
        return;
      }
      arrJsonError = { ...arrJsonError, [field.key]: "" };
      updateField(field.key, parsed);
    } catch (err) {
      arrJsonError = { ...arrJsonError, [field.key]: String(err?.message || err) };
    }
  }

  function normalizeHint(raw) {
    if (!raw) return null;
    if (typeof raw === "string") {
      return { source: raw, score: 1, matchType: "exact", pct: 100 };
    }
    const score = Number.isFinite(raw.score) ? raw.score : 1;
    const matchType = raw.matchType || (score < 1 ? "fuzzy" : "exact");
    const candidates = Array.isArray(raw.candidates) ? raw.candidates : [];
    return {
      source: raw.source || "",
      score,
      matchType,
      pct: Math.round(score * 100),
      candidates,
    };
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
    {@const ctxHint = normalizeHint(fillHints?.[curPath])}
    {@const ctxSource = ctxHint?.source || ""}
    {@const isFuzzy = Boolean(ctxHint && ctxHint.matchType !== "exact")}

    {#if f.kind === "object"}
      {@const open = isObjExpanded(f.key, f.count)}
      <div class="bf-obj-card" class:open>
        <button
          type="button"
          class="bf-obj-head"
          onclick={() => toggleCard(f.key, open)}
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
              {store}
              schema={f.schema}
              value={f.value}
              requiredKeys={f.schema?.required || []}
              depth={depth + 1}
              pathPrefix={curPath}
              {fillHints}
              {expandSignal}
              {collapseSignal}
              onChange={(nextObj) => updateField(f.key, nextObj)}
            />
          </div>
        {/if}
      </div>

    {:else if f.kind === "array"}
      {@const open = isArrExpanded(f.key, f.count)}
      {@const jsonOn = Boolean(arrJsonMode[f.key])}
      <div class="bf-arr-card" class:open>
        <div class="bf-arr-head">
          <button
            type="button"
            class="bf-arr-head-left"
            onclick={() => toggleCard(f.key, open)}
          >
            <span class="bf-caret">{open ? "▾" : "▸"}</span>
            <span class="bf-arr-name">{f.key}</span>
            {#if f.required}<span class="bf-star">*</span>{/if}
            <span class="bf-type arr">arr</span>
            <span class="bf-arr-count">{f.count} 件</span>
            {#if f.desc}
              <span class="bf-obj-desc">{f.desc}</span>
            {/if}
          </button>

          <div class="bf-arr-actions">
            <button
              type="button"
              class="bf-arr-btn"
              class:active={jsonOn}
              onclick={(e) => toggleArrJson(f, e)}
              title="配列 JSON を直接編集"
            >
              JSON
            </button>
            <button
              type="button"
              class="bf-arr-btn primary"
              onclick={() => addArrItem(f)}
            >
              + 追加
            </button>
          </div>
        </div>

        {#if open}
          <div class="bf-arr-body">
            {#if jsonOn}
              <div class="bf-arr-json-wrap">
                <textarea
                  class="bf-arr-textarea"
                  placeholder={'[{ ... }]'}
                  value={arrJsonDraft[f.key] ?? JSON.stringify(f.value, null, 2)}
                  oninput={(e) => handleArrJsonInput(f, e.currentTarget.value)}
                  spellcheck="false"
                ></textarea>
                {#if arrJsonError[f.key]}
                  <div class="bf-arr-err">⚠ {arrJsonError[f.key]}</div>
                {/if}
              </div>
            {:else if f.value.length === 0}
              <div class="bf-arr-empty">
                <span>配列は空です（[]）</span>
                <div class="bf-arr-empty-btns">
                  <button type="button" class="bf-arr-btn" onclick={() => addArrItem(f, "object")}>
                    + オブジェクト &#123;&#125;
                  </button>
                  <button type="button" class="bf-arr-btn" onclick={() => addArrItem(f, "string")}>
                    + 値 &quot;&quot;
                  </button>
                </div>
              </div>
            {:else}
              <div class="bf-arr-items">
                {#each f.value as item, idx (idx)}
                  {@const isObjItem = item && typeof item === "object" && !Array.isArray(item)}
                  {#if isObjItem}
                    <div class="bf-arr-item-card">
                      <div class="bf-arr-item-head">
                        <span class="bf-arr-idx">#{idx}</span>
                        <button
                          type="button"
                          class="bf-arr-del"
                          onclick={() => removeArrItem(f, idx)}
                        >
                          削除
                        </button>
                      </div>
                      <div class="bf-arr-item-body">
                        {#if Object.keys(item).length === 0 && !f.schema?.items?.properties}
                          <div class="bf-arr-hint">
                            サブ項目が未定義です。右上の <code>JSON</code> でキーを入力するとフォーム展開されます。
                          </div>
                        {:else}
                          <BodyFormNode
                            {store}
                            schema={f.schema?.items || null}
                            value={item}
                            requiredKeys={f.schema?.items?.required || []}
                            depth={depth + 1}
                            pathPrefix={`${curPath}[${idx}]`}
                            {fillHints}
                            {expandSignal}
                            {collapseSignal}
                            onChange={(nextObj) => updateArrItem(f, idx, nextObj)}
                          />
                        {/if}
                      </div>
                    </div>
                  {:else}
                    <div class="bf-arr-prim-row">
                      <span class="bf-arr-idx">#{idx}</span>
                      {#if typeof item === "boolean"}
                        <label class="bf-bool-pill" class:on={item}>
                          <input
                            type="checkbox"
                            class="bf-check"
                            checked={item}
                            onchange={(e) => updateArrItem(f, idx, e.currentTarget.checked)}
                          />
                          <span>{item ? "true" : "false"}</span>
                        </label>
                      {:else if typeof item === "number"}
                        <input
                          type="text"
                          inputmode="decimal"
                          class="bf-input num"
                          value={String(item)}
                          oninput={(e) => {
                            const raw = e.currentTarget.value;
                            const n = Number(raw);
                            updateArrItem(f, idx, raw === "" ? "" : Number.isFinite(n) ? n : raw);
                          }}
                        />
                      {:else}
                        <input
                          type="text"
                          class="bf-input str"
                          value={item !== null && item !== undefined ? String(item) : ""}
                          oninput={(e) => updateArrItem(f, idx, e.currentTarget.value)}
                        />
                      {/if}
                      <button
                        type="button"
                        class="bf-arr-del"
                        onclick={() => removeArrItem(f, idx)}
                      >
                        削除
                      </button>
                    </div>
                  {/if}
                {/each}
              </div>
            {/if}
          </div>
        {/if}
      </div>

    {:else}
      <div class="bf-row" class:from-ctx={Boolean(ctxSource) && !isFuzzy} class:from-fuzzy={isFuzzy}>
        <div class="bf-label" title={ctxSource || f.desc || f.key}>
          <span class="bf-key">{f.key}</span>
          {#if f.required}<span class="bf-star">*</span>{/if}
        </div>

        <span class="bf-type {typeTone(f.kind)}">{typeLabel(f.kind)}</span>

        <div class="bf-control">
          {#if f.kind === "boolean"}
            <label class="bf-bool-pill" class:on={Boolean(f.value)}>
              <input
                type="checkbox"
                class="bf-check"
                checked={Boolean(f.value)}
                onchange={(e) => updateField(f.key, e.currentTarget.checked)}
              />
              <span>{f.value ? "true" : "false"}</span>
            </label>
          {:else if f.kind === "number" || f.kind === "integer"}
            <HistoryInput
              {store}
              fieldKey={f.key}
              variant="form"
              className="num"
              inputmode="decimal"
              ctxFilled={Boolean(ctxSource)}
              placeholder="0"
              value={f.value !== undefined && f.value !== null ? String(f.value) : ""}
              onInput={(v) => handleNumberInput(f.key, v)}
            />
          {:else}
            <HistoryInput
              {store}
              fieldKey={f.key}
              variant="form"
              className="str"
              ctxFilled={Boolean(ctxSource)}
              placeholder={f.desc || ""}
              value={f.value !== undefined && f.value !== null ? String(f.value) : ""}
              onInput={(v) => updateField(f.key, v)}
            />
          {/if}

          {#if ctxHint}
            {#if ctxHint.candidates.length > 1}
              <div class="bf-ctx-wrap">
                <button
                  type="button"
                  class="bf-ctx-badge is-multi"
                  class:fuzzy={isFuzzy}
                  title={`${ctxSource} (点击从 ${ctxHint.candidates.length} 个同名值中选择)`}
                  onclick={() => (openCtxPickerPath = openCtxPickerPath === curPath ? "" : curPath)}
                >
                  {isFuzzy ? `~${ctxHint.pct}%` : "ctx"} · {ctxHint.candidates.length} ▾
                </button>
                {#if openCtxPickerPath === curPath}
                  <div class="bf-ctx-picker">
                    <div class="bf-ctx-picker-head">选择 Context 值 ({ctxHint.candidates.length})</div>
                    {#each ctxHint.candidates as cand, ci (cand.id || ci)}
                      <button
                        type="button"
                        class="bf-ctx-opt"
                        class:active={String(f.value ?? "") === String(cand.value ?? "")}
                        onclick={() => pickCandidateValue(f, cand.value)}
                      >
                        <span class="bf-ctx-opt-val">{String(cand.value)}</span>
                        <span class="bf-ctx-opt-meta">
                          {ci === 0 ? "#1 首选" : `#${ci + 1}`}{cand.source ? ` · ${cand.source}` : ""}
                        </span>
                      </button>
                    {/each}
                  </div>
                {/if}
              </div>
            {:else}
              <span class="bf-ctx-badge" class:fuzzy={isFuzzy} title={ctxSource}>
                {isFuzzy ? `~${ctxHint.pct}%` : "ctx"}
              </span>
            {/if}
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
    gap: 0;
  }

  .bf-row {
    display: grid;
    grid-template-columns: minmax(145px, 210px) 42px minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    padding: 3px 6px;
    border-radius: 0;
    border: none;
    border-bottom: 1px solid var(--pg-border);
    transition: background 0.1s ease;
  }
  .bf-row:last-child {
    border-bottom: none;
  }
  .bf-row:hover {
    background: var(--pg-hover);
  }
  .bf-row.from-ctx {
    background: var(--pg-green-bg);
  }
  .bf-row.from-fuzzy {
    background: var(--pg-amber-bg);
  }

  .bf-label {
    display: flex;
    align-items: center;
    gap: 3px;
    min-width: 0;
  }

  .bf-key {
    font-size: 11.5px;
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
    font-size: 11.5px;
    flex-shrink: 0;
  }

  .bf-type {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 18px;
    padding: 0 5px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 700;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    letter-spacing: 0.01em;
    flex-shrink: 0;
  }
  .bf-type.bool { background: var(--pg-purple-bg); color: var(--pg-purple-fg); }
  .bf-type.num { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .bf-type.str { background: var(--pg-green-bg); color: var(--pg-green-fg); }
  .bf-type.arr { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }

  .bf-control {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .bf-bool-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 24px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
    user-select: none;
    transition: all 0.1s ease;
  }
  .bf-bool-pill.on {
    background: var(--pg-purple-bg);
    border-color: var(--pg-purple-border);
    color: var(--pg-purple-fg);
  }

  .bf-check {
    width: 13px;
    height: 13px;
    accent-color: #7c3aed;
    cursor: pointer;
    margin: 0;
  }

  .bf-input {
    height: 25px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text);
    font-size: 11.5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    transition: border-color 0.1s ease, box-shadow 0.1s ease;
  }
  .bf-input:focus {
    outline: none;
    border-color: #3b82f6;
    background: var(--pg-solid);
    box-shadow: 0 0 0 2px rgba(59, 130, 246, 0.14);
  }
  .bf-input.num { width: 108px; }
  .bf-input.str {
    flex: 1;
    min-width: 0;
    max-width: 480px;
  }
  .bf-input.ctx-filled {
    background: var(--pg-solid);
    border-color: var(--pg-green-border);
  }

  .bf-ctx-badge {
    display: inline-flex;
    align-items: center;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--pg-solid);
    border: 1px solid var(--pg-green-border);
    color: var(--pg-green-fg);
    font-size: 9.5px;
    font-weight: 800;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    flex-shrink: 0;
  }
  .bf-ctx-badge.fuzzy {
    border-color: var(--pg-amber-border);
    color: var(--pg-amber-fg);
  }
  .bf-ctx-wrap {
    position: relative;
    flex-shrink: 0;
  }
  button.bf-ctx-badge.is-multi {
    cursor: pointer;
    font-family: inherit;
  }
  button.bf-ctx-badge.is-multi:hover {
    filter: brightness(1.08);
  }
  .bf-ctx-picker {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 40;
    min-width: 220px;
    max-width: 320px;
    background: var(--pg-solid);
    border: 1px solid var(--pg-border);
    border-radius: 8px;
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.25);
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .bf-ctx-picker-head {
    font-size: 10px;
    font-weight: 700;
    color: var(--pg-muted);
    padding: 3px 6px;
  }
  .bf-ctx-opt {
    border: none;
    background: transparent;
    color: var(--pg-text);
    text-align: left;
    padding: 5px 7px;
    border-radius: 5px;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .bf-ctx-opt:hover,
  .bf-ctx-opt.active {
    background: rgba(59, 130, 246, 0.14);
  }
  .bf-ctx-opt-val {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bf-ctx-opt-meta {
    font-size: 9.5px;
    color: var(--pg-muted);
  }

  /* Nested object card (compact, matching SchemaTableNode) */
  .bf-obj-card {
    margin: 3px 0;
    border: 1px solid var(--pg-border);
    border-radius: 6px;
    background: var(--pg-solid);
    overflow: hidden;
  }
  .bf-obj-card.open {
    border-color: var(--pg-accent-border);
    border-left: 2px solid #3b82f6;
  }

  .bf-obj-head {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border: none;
    background: var(--pg-accent-soft);
    cursor: pointer;
    text-align: left;
    transition: background 0.1s ease;
  }
  .bf-obj-head:hover {
    background: var(--pg-accent-soft-2);
  }

  /* Array card (compact) */
  .bf-arr-card {
    margin: 3px 0;
    border: 1px solid var(--pg-border);
    border-radius: 6px;
    background: var(--pg-solid);
    overflow: hidden;
  }
  .bf-arr-card.open {
    border-color: var(--pg-indigo-border);
    border-left: 2px solid #6366f1;
  }

  .bf-arr-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 4px 8px;
    background: var(--pg-indigo-bg);
  }
  .bf-arr-head-left {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 7px;
    border: none;
    background: transparent;
    padding: 0;
    cursor: pointer;
    text-align: left;
  }
  .bf-arr-name {
    font-size: 12px;
    font-weight: 700;
    color: var(--pg-indigo-fg);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .bf-arr-count {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--pg-indigo-fg);
    background: var(--pg-solid);
    border: 1px solid var(--pg-indigo-border);
    padding: 1px 6px;
    border-radius: 999px;
    flex-shrink: 0;
  }
  .bf-arr-actions {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }
  .bf-arr-btn {
    padding: 2px 8px;
    border-radius: 6px;
    border: 1px solid var(--pg-border);
    background: var(--pg-solid);
    color: var(--pg-text-soft);
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
  }
  .bf-arr-btn:hover {
    border-color: var(--pg-accent-border);
    color: var(--pg-accent-fg);
  }
  .bf-arr-btn.active {
    background: var(--pg-accent-soft);
    border-color: var(--pg-accent-border);
    color: var(--pg-accent-fg);
  }
  .bf-arr-btn.primary {
    background: #4f46e5;
    border-color: #4f46e5;
    color: #ffffff;
  }
  .bf-arr-btn.primary:hover {
    background: #4338ca;
    color: #ffffff;
  }

  .bf-arr-body {
    padding: 4px 6px;
    background: var(--pg-solid);
  }
  .bf-arr-empty {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px;
    padding: 4px 7px;
    border-radius: 6px;
    background: var(--pg-bg-soft);
    border: 1px dashed var(--pg-border);
    font-size: 11px;
    color: var(--pg-muted);
  }
  .bf-arr-empty-btns {
    display: flex;
    gap: 5px;
  }

  .bf-arr-items {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .bf-arr-item-card {
    border: 1px solid var(--pg-border);
    border-radius: 6px;
    background: var(--pg-bg-soft);
    overflow: hidden;
  }
  .bf-arr-item-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 3px 7px;
    background: var(--pg-panel);
    border-bottom: 1px solid var(--pg-border);
  }
  .bf-arr-item-body {
    padding: 4px 6px;
    background: var(--pg-solid);
  }
  .bf-arr-prim-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .bf-arr-idx {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11px;
    font-weight: 800;
    color: var(--pg-indigo-fg);
    min-width: 24px;
  }
  .bf-arr-del {
    padding: 2px 7px;
    border-radius: 6px;
    border: 1px solid var(--pg-red-border);
    background: var(--pg-red-bg);
    color: var(--pg-red-fg);
    font-size: 10.5px;
    font-weight: 700;
    cursor: pointer;
    flex-shrink: 0;
  }
  .bf-arr-hint {
    font-size: 11.5px;
    color: var(--pg-muted);
  }
  .bf-arr-hint code {
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--pg-panel);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    color: var(--pg-text);
  }
  .bf-arr-json-wrap {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .bf-arr-textarea {
    width: 100%;
    min-height: 110px;
    box-sizing: border-box;
    padding: 9px 11px;
    border-radius: 8px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
    line-height: 1.5;
    resize: vertical;
  }
  .bf-arr-textarea:focus {
    outline: none;
    border-color: #6366f1;
  }
  .bf-arr-err {
    font-size: 11px;
    color: var(--pg-red-fg);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }

  .bf-caret {
    color: var(--pg-accent-fg);
    font-size: 10.5px;
    width: 10px;
    text-align: center;
    flex-shrink: 0;
  }
  .bf-obj-name {
    font-size: 12px;
    font-weight: 700;
    color: var(--pg-blue-fg);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .bf-obj-count {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--pg-accent-fg);
    background: var(--pg-blue-bg);
    padding: 1px 6px;
    border-radius: 5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    flex-shrink: 0;
  }
  .bf-obj-desc {
    font-size: 11px;
    color: var(--pg-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bf-obj-body {
    padding: 3px 6px;
    background: var(--pg-bg-soft);
  }
</style>
