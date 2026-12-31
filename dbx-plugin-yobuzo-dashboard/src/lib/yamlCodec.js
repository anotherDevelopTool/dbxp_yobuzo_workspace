/**
 * Lightweight YAML parser & serializer tailored for `serde_yaml` output
 * used by dashboard.yaml (supports both same-indent and +2 indent lists,
 * nested maps/lists, quoted/unquoted scalars, booleans, numbers, nulls, []/{}).
 */

function parseScalar(raw) {
  const s = raw.trim();
  if (s === "" || s === "null" || s === "~") return null;
  if (s === "true") return true;
  if (s === "false") return false;
  if (s === "[]") return [];
  if (s === "{}") return {};

  // Single-quoted string
  if (s.length >= 2 && s.startsWith("'") && s.endsWith("'")) {
    return s.slice(1, -1).replace(/''/g, "'");
  }

  // Double-quoted string
  if (s.length >= 2 && s.startsWith('"') && s.endsWith('"')) {
    return s
      .slice(1, -1)
      .replace(/\\n/g, "\n")
      .replace(/\\r/g, "\r")
      .replace(/\\t/g, "\t")
      .replace(/\\"/g, '"')
      .replace(/\\\\/g, "\\");
  }

  // Integer / float
  if (/^-?(?:0|[1-9]\d*)(?:\.\d+)?$/.test(s)) {
    const n = Number(s);
    if (Number.isFinite(n)) return n;
  }

  // Strip trailing inline comment (preceded by whitespace)
  const hashIdx = findInlineComment(s);
  if (hashIdx !== -1) {
    return parseScalar(s.slice(0, hashIdx));
  }

  return s;
}

function findInlineComment(str) {
  let inSingle = false;
  let inDouble = false;
  for (let i = 0; i < str.length; i++) {
    const ch = str[i];
    if (ch === "'" && !inDouble) inSingle = !inSingle;
    else if (ch === '"' && !inSingle && str[i - 1] !== "\\") inDouble = !inDouble;
    else if (ch === "#" && !inSingle && !inDouble && i > 0 && /\s/.test(str[i - 1])) {
      return i;
    }
  }
  return -1;
}

function parseKeyToken(rawKey) {
  const k = rawKey.trim();
  if ((k.startsWith("'") && k.endsWith("'")) || (k.startsWith('"') && k.endsWith('"'))) {
    return String(parseScalar(k));
  }
  return k;
}

function splitKeyValue(text) {
  let inSingle = false;
  let inDouble = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (ch === "'" && !inDouble) inSingle = !inSingle;
    else if (ch === '"' && !inSingle && text[i - 1] !== "\\") inDouble = !inDouble;
    else if (ch === ":" && !inSingle && !inDouble) {
      const next = text[i + 1];
      if (next === undefined || next === " " || next === "\t") {
        return {
          key: parseKeyToken(text.slice(0, i)),
          rest: text.slice(i + 1).trim(),
        };
      }
    }
  }
  return null;
}

/**
 * Parse YAML string into JS object. Throws Error with line info on invalid input.
 */
export function parseYaml(input) {
  const rawLines = String(input || "").split(/\r?\n/);
  const tokens = [];

  for (let i = 0; i < rawLines.length; i++) {
    const raw = rawLines[i];
    if (/^\t/.test(raw) || /^ +\t/.test(raw)) {
      throw new Error(`第 ${i + 1} 行检测到 Tab 缩进，请改用空格`);
    }
    const trimmed = raw.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const indent = /^ */.exec(raw)[0].length;
    tokens.push({ line: i + 1, indent, text: trimmed });
  }

  if (tokens.length === 0) return {};

  let idx = 0;

  function parseBlock(minIndent, allowSameIndentList = false) {
    if (idx >= tokens.length) return null;
    const first = tokens[idx];
    const isList = first.text === "-" || first.text.startsWith("- ");
    if (isList && (first.indent >= minIndent || (allowSameIndentList && first.indent === minIndent))) {
      return parseList(first.indent);
    }
    return parseMap(first.indent);
  }

  function parseMap(mapIndent) {
    const obj = {};
    while (idx < tokens.length) {
      const tok = tokens[idx];
      if (tok.indent < mapIndent) break;
      if (tok.indent > mapIndent) break;
      if (tok.text === "-" || tok.text.startsWith("- ")) break;

      const kv = splitKeyValue(tok.text);
      if (!kv) {
        throw new Error(`第 ${tok.line} 行无法解析为键值对: ${tok.text}`);
      }
      idx++;

      if (kv.rest !== "") {
        obj[kv.key] = parseScalar(kv.rest);
      } else if (idx < tokens.length) {
        const next = tokens[idx];
        const nextIsList = next.text === "-" || next.text.startsWith("- ");
        if (next.indent > mapIndent) {
          obj[kv.key] = parseBlock(next.indent, false);
        } else if (next.indent === mapIndent && nextIsList) {
          // serde_yaml emits sequence items at the same indent as the parent key
          obj[kv.key] = parseList(next.indent);
        } else {
          obj[kv.key] = null;
        }
      } else {
        obj[kv.key] = null;
      }
    }
    return obj;
  }

  function parseList(listIndent) {
    const arr = [];
    while (idx < tokens.length) {
      const tok = tokens[idx];
      if (tok.indent !== listIndent) break;
      if (!(tok.text === "-" || tok.text.startsWith("- "))) break;

      const afterDash = tok.text === "-" ? "" : tok.text.slice(2).trim();
      idx++;

      if (afterDash === "") {
        if (idx < tokens.length && tokens[idx].indent > listIndent) {
          arr.push(parseBlock(tokens[idx].indent, false));
        } else {
          arr.push(null);
        }
        continue;
      }

      const kv = splitKeyValue(afterDash);
      if (kv) {
        const item = {};
        if (kv.rest !== "") {
          item[kv.key] = parseScalar(kv.rest);
        } else if (idx < tokens.length && tokens[idx].indent > listIndent) {
          item[kv.key] = parseBlock(tokens[idx].indent, false);
        } else {
          item[kv.key] = null;
        }
        // Parse remaining keys belonging to the same list item object
        const itemKeyIndent = listIndent + 2;
        while (idx < tokens.length) {
          const next = tokens[idx];
          if (next.indent < itemKeyIndent) break;
          if (next.text === "-" || next.text.startsWith("- ")) {
            if (next.indent <= listIndent) break;
          }
          if (next.indent !== itemKeyIndent) break;
          const nkv = splitKeyValue(next.text);
          if (!nkv) break;
          idx++;
          if (nkv.rest !== "") {
            item[nkv.key] = parseScalar(nkv.rest);
          } else if (idx < tokens.length) {
            const sub = tokens[idx];
            const subIsList = sub.text === "-" || sub.text.startsWith("- ");
            if (sub.indent > itemKeyIndent || (sub.indent === itemKeyIndent && subIsList)) {
              item[nkv.key] = parseBlock(sub.indent, true);
            } else {
              item[nkv.key] = null;
            }
          } else {
            item[nkv.key] = null;
          }
        }
        arr.push(item);
      } else {
        arr.push(parseScalar(afterDash));
      }
    }
    return arr;
  }

  return parseBlock(0, true) || {};
}

function formatKey(k) {
  const s = String(k);
  if (/^[A-Za-z0-9_.-]+$/.test(s) && !/^(true|false|null|~|-?\d+(\.\d+)?)$/i.test(s)) {
    return s;
  }
  return `'${s.replace(/'/g, "''")}'`;
}

function formatScalar(val) {
  if (val === null || val === undefined) return "null";
  if (typeof val === "boolean") return val ? "true" : "false";
  if (typeof val === "number") return Number.isFinite(val) ? String(val) : "0";
  const s = String(val);
  if (s === "") return "''";
  // Quote if contains YAML special syntax, leading/trailing spaces, or resembles non-string scalar
  if (
    /^\s|\s$/.test(s) ||
    /[:#[\]{}&*!|>'"%@`]/.test(s) ||
    /\n|\r/.test(s) ||
    /^(true|false|null|~|-?(?:0|[1-9]\d*)(?:\.\d+)?)$/i.test(s)
  ) {
    return `'${s.replace(/'/g, "''")}'`;
  }
  return s;
}

function isPlainObject(v) {
  return v !== null && typeof v === "object" && !Array.isArray(v);
}

/**
 * Serialize a JS config object into clean `serde_yaml`-style YAML.
 */
export function serializeYaml(root) {
  const lines = [];

  function writeValue(value, indent) {
    const pad = " ".repeat(indent);
    if (Array.isArray(value)) {
      if (value.length === 0) return "[]";
      for (const item of value) {
        if (isPlainObject(item)) {
          const entries = Object.entries(item);
          if (entries.length === 0) {
            lines.push(`${pad}- {}`);
            continue;
          }
          const [firstKey, firstVal] = entries[0];
          writeEntry(`${pad}- ${formatKey(firstKey)}:`, firstVal, indent + 2);
          for (let i = 1; i < entries.length; i++) {
            const [k, v] = entries[i];
            writeEntry(`${pad}  ${formatKey(k)}:`, v, indent + 2);
          }
        } else if (Array.isArray(item)) {
          if (item.length === 0) {
            lines.push(`${pad}- []`);
          } else {
            lines.push(`${pad}-`);
            writeValue(item, indent + 2);
          }
        } else {
          lines.push(`${pad}- ${formatScalar(item)}`);
        }
      }
      return null;
    }

    if (isPlainObject(value)) {
      const entries = Object.entries(value);
      if (entries.length === 0) return "{}";
      for (const [k, v] of entries) {
        writeEntry(`${pad}${formatKey(k)}:`, v, indent);
      }
      return null;
    }

    return formatScalar(value);
  }

  function writeEntry(prefix, value, nextIndent) {
    if (Array.isArray(value)) {
      if (value.length === 0) {
        lines.push(`${prefix} []`);
      } else {
        lines.push(prefix);
        writeValue(value, nextIndent);
      }
    } else if (isPlainObject(value)) {
      if (Object.keys(value).length === 0) {
        lines.push(`${prefix} {}`);
      } else {
        lines.push(prefix);
        writeValue(value, nextIndent + 2);
      }
    } else {
      lines.push(`${prefix} ${formatScalar(value)}`);
    }
  }

  if (isPlainObject(root)) {
    writeValue(root, 0);
  }
  return lines.join("\n") + (lines.length ? "\n" : "");
}

export function deepClone(obj) {
  return JSON.parse(JSON.stringify(obj ?? {}));
}
