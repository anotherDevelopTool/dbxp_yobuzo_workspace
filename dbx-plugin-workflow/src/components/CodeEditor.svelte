<script>
  let {
    value = $bindable(""),
    language = "javascript",
    rows = 11,
    placeholder = "",
    oninput,
  } = $props();

  let preEl = $state(null);
  let gutterEl = $state(null);

  const JS_KW = new Set([
    "const", "let", "var", "function", "return", "if", "else", "for", "while",
    "of", "in", "break", "continue", "switch", "case", "default", "try",
    "catch", "finally", "throw", "async", "await", "new", "typeof", "true",
    "false", "null", "undefined", "import", "export", "from",
  ]);
  const PY_KW = new Set([
    "def", "return", "for", "in", "if", "elif", "else", "while", "break",
    "continue", "import", "from", "as", "try", "except", "finally", "raise",
    "with", "pass", "lambda", "yield", "True", "False", "None", "and", "or",
    "not", "is", "print", "len", "range",
  ]);
  const SQL_KW = new Set([
    "select", "from", "where", "and", "or", "not", "in", "is", "null",
    "insert", "into", "values", "update", "set", "delete", "create", "alter",
    "drop", "table", "join", "left", "right", "inner", "outer", "on", "as",
    "group", "by", "order", "having", "limit", "offset", "asc", "desc",
    "distinct", "like", "between", "union", "all", "case", "when", "then",
    "else", "end", "show", "describe", "explain", "with", "count", "sum",
    "avg", "min", "max",
  ]);

  function escHtml(s) {
    return s
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;");
  }

  function highlight(src, lang) {
    const text = src || "";
    const l = (lang || "javascript").toLowerCase();
    const isSql = l === "sql";
    const isPy = l === "python";
    const kwSet = isSql ? SQL_KW : isPy ? PY_KW : JS_KW;

    const pattern = isSql
      ? /(\{\{[^}]*\}\}|--[^\n]*|\/\*[\s\S]*?\*\/|'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|\b\d+(?:\.\d+)?\b|\b[A-Za-z_][A-Za-z0-9_]*\b)/g
      : isPy
        ? /(\{\{[^}]*\}\}|#[^\n]*|'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|\b\d+(?:\.\d+)?\b|\b[A-Za-z_][A-Za-z0-9_]*\b)/g
        : /(\{\{[^}]*\}\}|\/\/[^\n]*|\/\*[\s\S]*?\*\/|`(?:\\.|[^`\\])*`|'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|\b\d+(?:\.\d+)?\b|\b[A-Za-z_$][A-Za-z0-9_$]*\b)/g;

    let out = "";
    let last = 0;
    for (const m of text.matchAll(pattern)) {
      const idx = m.index ?? 0;
      if (idx > last) {
        out += escHtml(text.slice(last, idx));
      }
      const tok = m[0];
      if (tok.startsWith("{{")) {
        out += `<span class="tok-tpl">${escHtml(tok)}</span>`;
      } else if (
        tok.startsWith("//") ||
        tok.startsWith("/*") ||
        tok.startsWith("--") ||
        (isPy && tok.startsWith("#"))
      ) {
        out += `<span class="tok-com">${escHtml(tok)}</span>`;
      } else if (tok.startsWith("'") || tok.startsWith('"') || tok.startsWith("`")) {
        out += `<span class="tok-str">${escHtml(tok)}</span>`;
      } else if (/^\d/.test(tok)) {
        out += `<span class="tok-num">${escHtml(tok)}</span>`;
      } else {
        const key = isSql ? tok.toLowerCase() : tok;
        if (kwSet.has(key)) {
          out += `<span class="tok-kw">${escHtml(tok)}</span>`;
        } else {
          out += escHtml(tok);
        }
      }
      last = idx + tok.length;
    }
    if (last < text.length) {
      out += escHtml(text.slice(last));
    }
    if (text.endsWith("\n") || text.length === 0) {
      out += "\n";
    }
    return out;
  }

  let highlighted = $derived(highlight(value, language));
  let lineCount = $derived(Math.max(1, (value || "").split("\n").length));
  let minHeightPx = $derived(Math.max(140, rows * 20 + 16));

  function syncScroll(e) {
    const ta = e.currentTarget;
    if (preEl) {
      preEl.scrollTop = ta.scrollTop;
      preEl.scrollLeft = ta.scrollLeft;
    }
    if (gutterEl) {
      gutterEl.scrollTop = ta.scrollTop;
    }
  }

  function handleKeydown(e) {
    if (e.key === "Tab") {
      e.preventDefault();
      const ta = e.currentTarget;
      const start = ta.selectionStart;
      const end = ta.selectionEnd;
      value = value.slice(0, start) + "  " + value.slice(end);
      oninput?.(value);
      requestAnimationFrame(() => {
        ta.selectionStart = ta.selectionEnd = start + 2;
      });
    }
  }
</script>

<div class="ce-wrap" style:min-height="{minHeightPx}px">
  <div class="ce-gutter" bind:this={gutterEl} aria-hidden="true">
    {#each Array(lineCount) as _, i}
      <div>{i + 1}</div>
    {/each}
  </div>
  <div class="ce-stage">
    <pre class="ce-pre" bind:this={preEl} aria-hidden="true">{@html highlighted}</pre>
    <textarea
      class="ce-ta"
      spellcheck="false"
      autocomplete="off"
      autocapitalize="off"
      {placeholder}
      bind:value
      onscroll={syncScroll}
      onkeydown={handleKeydown}
      oninput={() => oninput?.(value)}
    ></textarea>
  </div>
</div>

<style>
  .ce-wrap {
    display: flex;
    border: 1px solid var(--wf-border-strong, #374151);
    border-radius: 8px;
    background: var(--wf-bg, #11141a);
    overflow: hidden;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12px;
    line-height: 20px;
  }
  .ce-gutter {
    width: 34px;
    padding: 8px 4px;
    text-align: right;
    color: var(--wf-muted, #64748b);
    background: var(--wf-panel, #151921);
    border-right: 1px solid var(--wf-border, #2a303c);
    user-select: none;
    overflow: hidden;
    flex-shrink: 0;
  }
  .ce-stage {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .ce-pre,
  .ce-ta {
    margin: 0;
    padding: 8px 10px;
    font-family: inherit;
    font-size: inherit;
    line-height: inherit;
    tab-size: 2;
    white-space: pre;
    overflow: auto;
    box-sizing: border-box;
    width: 100%;
    height: 100%;
  }
  .ce-pre {
    position: absolute;
    inset: 0;
    pointer-events: none;
    color: var(--wf-text, #e5e7eb);
  }
  .ce-ta {
    position: relative;
    resize: vertical;
    background: transparent;
    color: transparent;
    caret-color: var(--wf-text, #e5e7eb);
    border: none;
    outline: none;
    min-height: 100%;
  }
  .ce-ta::placeholder {
    color: var(--wf-muted, #64748b);
  }
  :global(.tok-kw) {
    color: #c084fc;
    font-weight: 600;
  }
  :global(.tok-str) {
    color: #34d399;
  }
  :global(.tok-num) {
    color: #f59e0b;
  }
  :global(.tok-com) {
    color: #6b7280;
    font-style: italic;
  }
  :global(.tok-tpl) {
    color: #38bdf8;
    font-weight: 600;
  }
  @media (prefers-color-scheme: light) {
    :global(.tok-kw) { color: #7c3aed; }
    :global(.tok-str) { color: #059669; }
    :global(.tok-num) { color: #d97706; }
    :global(.tok-com) { color: #94a3b8; }
    :global(.tok-tpl) { color: #0284c7; }
  }
</style>
