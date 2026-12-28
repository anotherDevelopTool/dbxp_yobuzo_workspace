const POD_PALETTE = [
  { fg: "#0ea5e9", bg: "rgba(14, 165, 233, 0.16)", border: "rgba(14, 165, 233, 0.5)" },
  { fg: "#10b981", bg: "rgba(16, 185, 129, 0.16)", border: "rgba(16, 185, 129, 0.5)" },
  { fg: "#8b5cf6", bg: "rgba(139, 92, 246, 0.16)", border: "rgba(139, 92, 246, 0.5)" },
  { fg: "#f59e0b", bg: "rgba(245, 158, 11, 0.18)", border: "rgba(245, 158, 11, 0.55)" },
  { fg: "#ec4899", bg: "rgba(236, 72, 153, 0.16)", border: "rgba(236, 72, 153, 0.5)" },
  { fg: "#14b8a6", bg: "rgba(20, 184, 166, 0.16)", border: "rgba(20, 184, 166, 0.5)" },
  { fg: "#f97316", bg: "rgba(249, 115, 22, 0.16)", border: "rgba(249, 115, 22, 0.5)" },
  { fg: "#6366f1", bg: "rgba(99, 102, 241, 0.16)", border: "rgba(99, 102, 241, 0.5)" },
];

export function extractPodIpFromMessage(msg) {
  if (!msg) return { podIp: "", body: "" };
  const s = String(msg);
  const m = s.match(/^\s*\[(\d{1,3}(?:\.\d{1,3}){3})\]\s*/);
  if (m) {
    return { podIp: m[1], body: s.slice(m[0].length) };
  }
  return { podIp: "", body: s };
}

export function shortStreamId(streamName) {
  if (!streamName) return "";
  const parts = String(streamName).split("/");
  const last = parts[parts.length - 1] || "";
  return last.length > 8 ? last.slice(-8) : last;
}

export function podTagStyle(podId) {
  const s = String(podId || "");
  let hash = 0;
  for (let i = 0; i < s.length; i++) {
    hash = (hash * 31 + s.charCodeAt(i)) >>> 0;
  }
  const c = POD_PALETTE[hash % POD_PALETTE.length];
  return `--pod-fg:${c.fg};--pod-bg:${c.bg};--pod-border:${c.border};`;
}
