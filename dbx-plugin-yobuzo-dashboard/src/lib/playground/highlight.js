function escapeHtml(str) {
  return String(str || "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

const SQL_KEYWORDS = new Set([
  "SELECT", "FROM", "WHERE", "AND", "OR", "NOT", "IN", "IS", "NULL", "AS",
  "JOIN", "LEFT", "RIGHT", "INNER", "OUTER", "ON", "GROUP", "BY", "ORDER",
  "ASC", "DESC", "LIMIT", "OFFSET", "INSERT", "INTO", "VALUES", "UPDATE",
  "SET", "DELETE", "WITH", "UNION", "ALL", "DISTINCT", "CASE", "WHEN",
  "THEN", "ELSE", "END", "HAVING", "EXISTS", "BETWEEN", "LIKE", "COUNT",
  "SUM", "AVG", "MIN", "MAX", "COALESCE", "NOW", "DATE_ADD", "STR_TO_DATE",
]);

export function highlightSql(sql) {
  const src = String(sql || "");
  if (!src) return "";
  const tokenRe = /(--[^\n]*|'[^']*'|\b\d+(?:\.\d+)?\b|\b[A-Za-z_][A-Za-z0-9_]*\b)/g;
  let out = "";
  let last = 0;
  let m;
  while ((m = tokenRe.exec(src)) !== null) {
    if (m.index > last) {
      out += escapeHtml(src.slice(last, m.index));
    }
    const tok = m[0];
    if (tok.startsWith("--")) {
      out += `<span class="sql-cmt">${escapeHtml(tok)}</span>`;
    } else if (tok.startsWith("'")) {
      out += `<span class="sql-str">${escapeHtml(tok)}</span>`;
    } else if (/^\d/.test(tok)) {
      out += `<span class="sql-num">${escapeHtml(tok)}</span>`;
    } else if (SQL_KEYWORDS.has(tok.toUpperCase())) {
      out += `<span class="sql-kw">${escapeHtml(tok)}</span>`;
    } else {
      out += escapeHtml(tok);
    }
    last = m.index + tok.length;
  }
  if (last < src.length) {
    out += escapeHtml(src.slice(last));
  }
  return out;
}

export function formatBytes(bytes) {
  const n = Number(bytes || 0);
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}
