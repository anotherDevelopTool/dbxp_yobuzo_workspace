const SECTION_META = {
  version: { label: "版本", desc: "配置格式版本", accent: "#64748b" },
  settings: { label: "基础设置", desc: "CLI 路径、轮询间隔、主题", accent: "#3b82f6" },
  layout: { label: "布局定制", desc: "网格列数、间距与面板顺序", accent: "#8b5cf6" },
  presets: { label: "预设配置", desc: "AWS / SSM / Salesforce 预设", accent: "#10b981" },
  monitorBoards: { label: "监控看板", desc: "各环境 CloudWatch 面板组件", accent: "#f59e0b" },
  playground: { label: "API Playground", desc: "目录脚本与项目根目录路径", accent: "#06b6d4" },
};

export function getSectionMeta(name) {
  return (
    SECTION_META[name] || {
      label: name,
      desc: "自定义配置段",
      accent: "#64748b",
    }
  );
}

export function escapeHtml(str) {
  return String(str)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

/**
 * Split YAML text into top-level sections with 1-based line numbers.
 */
export function parseYamlSections(yaml) {
  const lines = String(yaml || "").split(/\r?\n/);
  const sections = [];
  let current = null;

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const m = /^([A-Za-z_][A-Za-z0-9_-]*):(?:\s*(.*))?$/.exec(line);
    if (m) {
      if (current) {
        current.endLine = i; // 1-based previous line
        sections.push(current);
      }
      const name = m[1];
      const inlineVal = (m[2] ?? "").trim();
      current = {
        name,
        meta: getSectionMeta(name),
        startLine: i + 1,
        endLine: i + 1,
        inlineVal,
        lines: [],
      };
    } else if (current) {
      current.lines.push({ lineNumber: i + 1, text: line });
    }
  }
  if (current) {
    current.endLine = lines.length;
    sections.push(current);
  }

  return sections.map((sec) => {
    // trim trailing blank lines from lineCount display
    let lastNonEmpty = sec.endLine;
    for (let k = sec.lines.length - 1; k >= 0; k--) {
      if (sec.lines[k].text.trim() !== "") {
        lastNonEmpty = sec.lines[k].lineNumber;
        break;
      }
      lastNonEmpty = sec.lines[k].lineNumber - 1;
    }
    const itemCount = sec.lines.filter((l) => /^\s*-\s+/.test(l.text)).length;
    const keyCount = sec.lines.filter((l) => /^\s+[A-Za-z0-9_.-]+:/.test(l.text)).length;
    return {
      ...sec,
      lineCount: Math.max(1, lastNonEmpty - sec.startLine + 1),
      itemCount,
      keyCount,
    };
  });
}

function classifyScalar(raw) {
  const s = raw.trim();
  if (!s) return "empty";
  if (s === "null" || s === "~") return "null";
  if (/^(true|false)$/i.test(s)) return "boolean";
  if (/^-?\d+(\.\d+)?$/.test(s)) return "number";
  if ((s.startsWith("'") && s.endsWith("'")) || (s.startsWith('"') && s.endsWith('"'))) {
    return "string";
  }
  if (s === "[]" || s === "{}") return "empty-coll";
  return "string";
}

function highlightScalarHtml(val) {
  if (!val) return "";
  // preserve leading spaces
  const leadMatch = /^(\s*)(.*)$/.exec(val);
  const lead = leadMatch[1];
  const rest = leadMatch[2];
  if (!rest) return escapeHtml(val);

  // trailing inline comment (only when preceded by whitespace and not inside quotes)
  let mainPart = rest;
  let commentPart = "";
  let inSingle = false;
  let inDouble = false;
  for (let i = 0; i < rest.length; i++) {
    const ch = rest[i];
    if (ch === "'" && !inDouble) inSingle = !inSingle;
    else if (ch === '"' && !inSingle && rest[i - 1] !== "\\") inDouble = !inDouble;
    else if (ch === "#" && !inSingle && !inDouble && i > 0 && /\s/.test(rest[i - 1])) {
      mainPart = rest.slice(0, i).replace(/\s+$/, "");
      commentPart = rest.slice(i);
      break;
    }
  }

  const trimmed = mainPart.trim();
  const kind = classifyScalar(trimmed);
  let cls = "yk-str";
  if (kind === "number") cls = "yk-num";
  else if (kind === "boolean") cls = "yk-bool";
  else if (kind === "null") cls = "yk-null";
  else if (kind === "empty-coll") cls = "yk-punct";

  let html = escapeHtml(lead);
  if (mainPart) {
    html += `<span class="${cls}">${escapeHtml(mainPart)}</span>`;
  }
  if (commentPart) {
    html += ` <span class="yk-comment">${escapeHtml(commentPart)}</span>`;
  }
  return html;
}

/**
 * Highlight a single YAML line as safe HTML.
 */
export function highlightYamlLine(line) {
  if (!line) return " ";
  const trimmed = line.trim();
  if (!trimmed) return escapeHtml(line);

  // pure comment line
  const commentOnly = /^(\s*)(#.*)$/.exec(line);
  if (commentOnly) {
    return `${escapeHtml(commentOnly[1])}<span class="yk-comment">${escapeHtml(commentOnly[2])}</span>`;
  }

  // list item with key: value
  const listKv = /^(\s*)(-)(\s+)([A-Za-z0-9_./-]+)(:)(.*)$/.exec(line);
  if (listKv) {
    return (
      escapeHtml(listKv[1]) +
      `<span class="yk-dash">${listKv[2]}</span>` +
      escapeHtml(listKv[3]) +
      `<span class="yk-key">${escapeHtml(listKv[4])}</span>` +
      `<span class="yk-punct">${listKv[5]}</span>` +
      highlightScalarHtml(listKv[6])
    );
  }

  // list item plain scalar
  const listScalar = /^(\s*)(-)(\s+)(.*)$/.exec(line);
  if (listScalar) {
    return (
      escapeHtml(listScalar[1]) +
      `<span class="yk-dash">${listScalar[2]}</span>` +
      escapeHtml(listScalar[3]) +
      highlightScalarHtml(listScalar[4])
    );
  }

  // top-level or nested key: value
  const kv = /^(\s*)([A-Za-z0-9_./-]+|['"][^'"]+['"])(:)(.*)$/.exec(line);
  if (kv) {
    const isTop = kv[1].length === 0;
    const keyCls = isTop ? "yk-key-top" : "yk-key";
    return (
      escapeHtml(kv[1]) +
      `<span class="${keyCls}">${escapeHtml(kv[2])}</span>` +
      `<span class="yk-punct">${kv[3]}</span>` +
      highlightScalarHtml(kv[4])
    );
  }

  return escapeHtml(line);
}

/**
 * Lightweight static checks for common YAML mistakes.
 */
export function checkYamlIssues(yaml) {
  const lines = String(yaml || "").split(/\r?\n/);
  const issues = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (!line.trim() || line.trim().startsWith("#")) continue;
    if (/^\t+/.test(line) || /^ +\t/.test(line)) {
      issues.push({
        line: i + 1,
        level: "error",
        message: "检测到 Tab 缩进，YAML 必须使用空格缩进",
      });
    }
    const lead = /^ */.exec(line)[0].length;
    if (lead % 2 === 1 && !/^\s*-/.test(line)) {
      issues.push({
        line: i + 1,
        level: "warn",
        message: `缩进为奇数个空格 (${lead})，请确认层级对齐`,
      });
    }
  }
  return issues.slice(0, 10);
}

/**
 * Parse a section's lines into visual display tokens for structured view.
 */
export function parseVisualLines(sec) {
  const out = [];
  for (const item of sec.lines) {
    const raw = item.text;
    const trimmed = raw.trim();
    if (!trimmed) continue;
    const indent = /^ */.exec(raw)[0].length;

    if (trimmed.startsWith("#")) {
      out.push({ lineNumber: item.lineNumber, indent, kind: "comment", text: trimmed });
      continue;
    }

    const listKv = /^-\s+([A-Za-z0-9_./-]+):(?:\s*(.*))?$/.exec(trimmed);
    if (listKv) {
      const val = (listKv[2] ?? "").trim();
      out.push({
        lineNumber: item.lineNumber,
        indent,
        kind: "list-kv",
        key: listKv[1],
        value: val,
        valueType: classifyScalar(val),
        isItemStart: true,
      });
      continue;
    }

    const listVal = /^-\s+(.*)$/.exec(trimmed);
    if (listVal) {
      const val = listVal[1].trim();
      out.push({
        lineNumber: item.lineNumber,
        indent,
        kind: "list-val",
        value: val,
        valueType: classifyScalar(val),
        isItemStart: true,
      });
      continue;
    }

    const kv = /^([A-Za-z0-9_./-]+|['"][^'"]+['"]):(?:\s*(.*))?$/.exec(trimmed);
    if (kv) {
      const val = (kv[2] ?? "").trim();
      out.push({
        lineNumber: item.lineNumber,
        indent,
        kind: val === "" ? "group" : "kv",
        key: kv[1],
        value: val,
        valueType: classifyScalar(val),
      });
      continue;
    }

    out.push({ lineNumber: item.lineNumber, indent, kind: "text", text: trimmed });
  }
  return out;
}

function unquoteYaml(s) {
  const t = String(s ?? "").trim();
  if ((t.startsWith("'") && t.endsWith("'")) || (t.startsWith('"') && t.endsWith('"'))) {
    return t.slice(1, -1);
  }
  return t;
}

function formatYamlScalar(value, isString = false) {
  if (typeof value === "boolean") return value ? "true" : "false";
  if (typeof value === "number") return String(value);
  const s = String(value ?? "");
  if (!isString) return s;
  if (s === "") return "''";
  if (/[:#[\]{}&*!|>'"%@`]|^\s|\s$|^(true|false|null|~|-?\d+(\.\d+)?)$/i.test(s)) {
    return `'${s.replace(/'/g, "''")}'`;
  }
  return s;
}

function findTopSectionRange(lines, sectionName) {
  let start = -1;
  let end = lines.length;
  for (let i = 0; i < lines.length; i++) {
    if (new RegExp(`^${sectionName}:\\s*$`).test(lines[i])) {
      start = i;
      continue;
    }
    if (start !== -1 && /^[A-Za-z_][A-Za-z0-9_-]*:/.test(lines[i])) {
      end = i;
      break;
    }
  }
  return start === -1 ? null : { start, end };
}

/**
 * Extract typed `settings` values from raw YAML for the visual form.
 */
export function extractSettings(yaml) {
  const lines = String(yaml || "").split(/\r?\n/);
  const range = findTopSectionRange(lines, "settings");
  if (!range) return null;
  const result = {};
  for (let i = range.start + 1; i < range.end; i++) {
    const m = /^  ([A-Za-z0-9_]+):(?:\s*(.*))?$/.exec(lines[i]);
    if (m) {
      const k = m[1];
      const v = unquoteYaml(m[2] ?? "");
      result[k] = k === "awsPollIntervalSec" ? Number(v) || 0 : v;
    }
  }
  return result;
}

/**
 * Update a single key inside `settings:` preserving all comments & other sections.
 */
export function patchSettingsKey(yaml, key, value) {
  const lines = String(yaml || "").split(/\r?\n/);
  const range = findTopSectionRange(lines, "settings");
  if (!range) return yaml;
  const isNum = key === "awsPollIntervalSec";
  const formatted = formatYamlScalar(isNum ? Number(value) || 0 : value, !isNum);
  const re = new RegExp(`^(\\s+${key}:).*$`);
  for (let i = range.start + 1; i < range.end; i++) {
    if (re.test(lines[i])) {
      lines[i] = `  ${key}: ${formatted}`;
      return lines.join("\n");
    }
  }
  return yaml;
}

/**
 * Extract `layout` (`columns`, `gap`, `sections[]`) from raw YAML.
 */
export function extractLayout(yaml) {
  const lines = String(yaml || "").split(/\r?\n/);
  const range = findTopSectionRange(lines, "layout");
  if (!range) return null;
  const layout = { columns: 12, gap: 16, sections: [] };
  let inSections = false;
  let current = null;

  for (let i = range.start + 1; i < range.end; i++) {
    const line = lines[i];
    if (/^  sections:\s*$/.test(line)) {
      inSections = true;
      continue;
    }
    if (!inSections) {
      const m = /^  ([A-Za-z0-9_]+):\s*(.*)$/.exec(line);
      if (m && (m[1] === "columns" || m[1] === "gap")) {
        layout[m[1]] = Number(unquoteYaml(m[2])) || 0;
      }
      continue;
    }
    const startItem = /^  -\s+([A-Za-z0-9_]+):\s*(.*)$/.exec(line);
    if (startItem) {
      if (current) layout.sections.push(current);
      current = { _startLine: i + 1 };
      const k = startItem[1];
      const v = unquoteYaml(startItem[2]);
      current[k] = k === "colSpan" ? Number(v) || 12 : k === "visible" || k === "collapsed" ? v === "true" : v;
      continue;
    }
    if (current) {
      const kv = /^    ([A-Za-z0-9_]+):\s*(.*)$/.exec(line);
      if (kv) {
        const k = kv[1];
        const v = unquoteYaml(kv[2]);
        current[k] = k === "colSpan" ? Number(v) || 12 : k === "visible" || k === "collapsed" ? v === "true" : v;
      }
    }
  }
  if (current) layout.sections.push(current);
  return layout;
}

/**
 * Patch `layout.columns` or `layout.gap`.
 */
export function patchLayoutScalar(yaml, key, value) {
  const lines = String(yaml || "").split(/\r?\n/);
  const range = findTopSectionRange(lines, "layout");
  if (!range) return yaml;
  const num = Math.max(0, Math.round(Number(value) || 0));
  const re = new RegExp(`^  ${key}:.*$`);
  for (let i = range.start + 1; i < range.end; i++) {
    if (re.test(lines[i])) {
      lines[i] = `  ${key}: ${num}`;
      return lines.join("\n");
    }
  }
  return yaml;
}

/**
 * Patch a field (`title`, `colSpan`, `visible`, `collapsed`) inside `layout.sections[index]`.
 */
export function patchLayoutSectionField(yaml, sectionIndex, field, value) {
  const lines = String(yaml || "").split(/\r?\n/);
  const range = findTopSectionRange(lines, "layout");
  if (!range) return yaml;

  let inSections = false;
  let idx = -1;
  let itemStart = -1;
  let itemEnd = range.end;

  for (let i = range.start + 1; i < range.end; i++) {
    if (/^  sections:\s*$/.test(lines[i])) {
      inSections = true;
      continue;
    }
    if (!inSections) continue;
    if (/^  -\s+/.test(lines[i])) {
      idx++;
      if (idx === sectionIndex) {
        itemStart = i;
      } else if (idx === sectionIndex + 1 && itemStart !== -1) {
        itemEnd = i;
        break;
      }
    }
  }

  if (itemStart === -1) return yaml;
  const isBool = field === "visible" || field === "collapsed";
  const isNum = field === "colSpan";
  const formatted = isBool
    ? value ? "true" : "false"
    : isNum
      ? String(Math.max(1, Math.min(12, Math.round(Number(value) || 1))))
      : formatYamlScalar(value, true);

  const firstLineRe = new RegExp(`^(  -\\s+${field}:).*$`);
  if (firstLineRe.test(lines[itemStart])) {
    lines[itemStart] = `  - ${field}: ${formatted}`;
    return lines.join("\n");
  }
  const fieldRe = new RegExp(`^(    ${field}:).*$`);
  for (let i = itemStart + 1; i < itemEnd; i++) {
    if (fieldRe.test(lines[i])) {
      lines[i] = `    ${field}: ${formatted}`;
      return lines.join("\n");
    }
  }
  // Insert missing field right before itemEnd
  lines.splice(itemEnd, 0, `    ${field}: ${formatted}`);
  return lines.join("\n");
}
