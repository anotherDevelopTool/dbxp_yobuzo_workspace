/**
 * Extract mouse-clickable choice cards or IDE-style multi-question forms
 * from the latest assistant Markdown message so users can interact by
 * clicking instead of typing whenever possible.
 *
 * Returns: {
 *   kind: "questions" | "json" | "table" | "list" | "confirm" | "none",
 *   questions?: Array<{
 *     key: string,
 *     title: string,
 *     multi: boolean,
 *     allowOther: boolean,
 *     options: Array<{ id: string, label: string, detail?: string, value: string, tone?: "primary" | "danger" | "default" }>
 *   }>,
 *   options: Array<{ id: string, label: string, detail?: string, value: string, tone?: "primary" | "danger" | "default" }>,
 *   allowSelectAll: boolean,
 * }
 */
export function extractChatChoices(markdownText) {
  const text = String(markdownText || "").trim();
  if (!text) return { kind: "none", options: [], allowSelectAll: false };

  // 1. Explicit ```choices or ```options JSON block
  const jsonBlockMatch = text.match(/```(?:choices|options)\s*([\s\S]*?)```/i);
  if (jsonBlockMatch) {
    try {
      const parsed = JSON.parse(jsonBlockMatch[1].trim());
      // 1a. Multi-question IDE-style form: { questions: [...] }
      if (parsed && Array.isArray(parsed.questions) && parsed.questions.length > 0) {
        const questions = parsed.questions
          .map((q, qIdx) => {
            const rawOpts = Array.isArray(q?.options) ? q.options : [];
            const options = rawOpts
              .slice(0, 24)
              .map((item, idx) => normalizeOption(item, `q${qIdx}-${idx}`))
              .filter(Boolean);
            const title = String(q?.title || q?.question || q?.label || q?.key || `问题 ${qIdx + 1}`).trim();
            if (!title && options.length === 0) return null;
            return {
              key: String(q?.key || `q${qIdx + 1}`).trim(),
              title,
              multi: Boolean(q?.multi),
              allowOther: q?.allowOther !== false,
              options,
            };
          })
          .filter(Boolean);
        if (questions.length > 0) {
          return { kind: "questions", questions, options: [], allowSelectAll: false };
        }
      }

      // 1b. Flat single-question options array: [...] or { options: [...] }
      const arr = Array.isArray(parsed) ? parsed : Array.isArray(parsed?.options) ? parsed.options : [];
      const opts = arr
        .slice(0, 24)
        .map((item, idx) => normalizeOption(item, `json-${idx}`))
        .filter(Boolean);
      if (opts.length >= 1) {
        return {
          kind: "json",
          options: opts,
          allowSelectAll: opts.length >= 2 && Boolean(parsed?.multi ?? true),
        };
      }
    } catch {
      // fall through to heuristic parsers
    }
  }

  const lines = text.split(/\r?\n/);

  // 2. Last Markdown table with 2..30 data rows
  const tableResult = extractLastTable(lines);
  if (tableResult) return tableResult;

  // 3. Last numbered / lettered / checkbox option list with 2..20 items
  const listResult = extractLastOptionList(lines);
  if (listResult) return listResult;

  // 4. Yes/No confirmation prompt heuristic
  if (looksLikeConfirmation(text)) {
    return {
      kind: "confirm",
      options: [
        { id: "cf-yes", label: "确认继续", value: "确认，请继续执行", tone: "primary" },
        { id: "cf-detail", label: "先查看详情", value: "请先展示更多详细信息供我确认", tone: "default" },
        { id: "cf-no", label: "取消", value: "取消，终止当前操作", tone: "danger" },
      ],
      allowSelectAll: false,
    };
  }

  return { kind: "none", options: [], allowSelectAll: false };
}

function normalizeOption(item, id) {
  if (typeof item === "string") {
    const clean = item.trim();
    return clean ? { id, label: clean, value: clean, tone: detectTone(clean) } : null;
  }
  if (item && typeof item === "object") {
    const label = String(item.label || item.title || item.name || item.value || "").trim();
    const value = String(item.value || label).trim();
    const detail = item.detail || item.description || item.desc || "";
    if (!label) return null;
    return {
      id,
      label,
      detail: detail ? String(detail).trim() : "",
      value,
      tone: item.tone || detectTone(label),
    };
  }
  return null;
}

function cleanMd(s) {
  return String(s || "")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .replace(/\*([^*]+)\*/g, "$1")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .trim();
}

function detectTone(label) {
  const low = String(label || "").toLowerCase();
  if (/取消|终止|拒绝|删除|cancel|abort|stop|no\b|reject/.test(low)) return "danger";
  if (/确认|发送|继续|全部|执行|同意|重试|ok\b|yes\b|confirm|send|proceed|retry|all\b/.test(low)) return "primary";
  return "default";
}

function splitTableRow(line) {
  return line
    .trim()
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((c) => cleanMd(c));
}

function isSeparatorRow(line) {
  const t = line.trim();
  return t.includes("|") && /^\|?[\s:\-|]+\|?$/.test(t) && t.includes("---");
}

function extractLastTable(lines) {
  let i = lines.length - 1;
  while (i >= 2) {
    if (!lines[i].trim().startsWith("|") && !lines[i].includes("|")) {
      i -= 1;
      continue;
    }
    const end = i;
    while (i >= 0 && lines[i].includes("|")) {
      i -= 1;
    }
    const start = i + 1;
    const block = lines.slice(start, end + 1);
    if (block.length < 3 || !isSeparatorRow(block[1])) continue;

    const headers = splitTableRow(block[0]);
    const rows = block
      .slice(2)
      .filter((r) => !isSeparatorRow(r))
      .map((r) => splitTableRow(r))
      .filter((cells) => cells.some((c) => c.length > 0));

    if (rows.length >= 2 && rows.length <= 30) {
      const options = rows.map((cells, idx) => {
        const nonEmpty = cells.filter(Boolean);
        const firstIsIdx = /^(?:#?\d+|[A-Z])$/i.test(nonEmpty[0] || "");
        const primary = firstIsIdx && nonEmpty.length > 1 ? nonEmpty[1] : nonEmpty[0] || `${idx + 1}`;
        const badge = firstIsIdx ? `${nonEmpty[0]}. ` : `${idx + 1}. `;
        const rest = cells
          .filter((c) => c && c !== primary && !(firstIsIdx && c === nonEmpty[0]))
          .slice(0, 2)
          .join(" · ");
        const summaryHeader = headers[firstIsIdx ? 1 : 0] || "";
        const value = summaryHeader ? `选择 ${badge}${primary}` : `${badge}${primary}`;
        return {
          id: `tbl-${idx}`,
          label: `${badge}${primary}`,
          detail: rest.length > 64 ? `${rest.slice(0, 62)}…` : rest,
          value: rest ? `${value} (${rest.slice(0, 40)})` : value,
          tone: "default",
        };
      });
      return { kind: "table", options, allowSelectAll: true };
    }
  }
  return null;
}

function extractLastOptionList(lines) {
  let i = lines.length - 1;
  const optionRe = /^\s*(?:[-*]\s+\[\s*[xX ]?\s*\]|(\d+)[.)、]|([A-Da-d])[.)、])\s+(.+)$/;

  while (i >= 0) {
    if (!optionRe.test(lines[i])) {
      i -= 1;
      continue;
    }
    const items = [];
    while (i >= 0) {
      const line = lines[i];
      if (!line.trim()) {
        break;
      }
      const m = line.match(optionRe);
      if (!m) break;
      const prefix = m[1] ? `${m[1]}. ` : m[2] ? `${m[2].toUpperCase()}. ` : "";
      const rawBody = cleanMd(m[3]);
      if (rawBody.length > 0 && rawBody.length <= 120) {
        const sep = rawBody.match(/^([^:：—\-]{2,36})[:：—]\s*(.{2,})$/);
        const label = sep ? `${prefix}${sep[1].trim()}` : `${prefix}${rawBody}`;
        const detail = sep ? sep[2].trim() : "";
        items.unshift({
          label: label.length > 52 ? `${label.slice(0, 50)}…` : label,
          detail: detail.length > 64 ? `${detail.slice(0, 62)}…` : detail,
          value: prefix ? `选择 ${prefix}${sep ? sep[1].trim() : rawBody}` : rawBody,
          tone: detectTone(label),
        });
      }
      i -= 1;
    }
    if (items.length >= 2 && items.length <= 20) {
      return {
        kind: "list",
        options: items.map((it, idx) => ({ ...it, id: `lst-${idx}` })),
        allowSelectAll: items.length >= 2,
      };
    }
  }
  return null;
}

function looksLikeConfirmation(text) {
  const tail = text.slice(-260).toLowerCase();
  const hasQuestion = /[?？]|是否|要不要|请问|请确认|确认吗|继续吗|proceed|confirm/.test(tail);
  const hasAction = /确认|发送|执行|继续|删除|覆盖|推送|提交|proceed|confirm|continue|send|apply|delete|y\/n/.test(tail);
  return hasQuestion && hasAction;
}
