<script>
  let { nodeType = "mcp_tool", tool = "", size = 28 } = $props();

  let kind = $derived.by(() => {
    if (nodeType !== "mcp_tool") return nodeType;
    const t = (tool || "").toLowerCase();
    if (t.includes("firebase") || t.includes("fcm")) return "firebase";
    if (t.includes("note")) return "notes";
    if (t.includes("query") || t.includes("table") || t.includes("database") || t.includes("connection")) return "database";
    return "mcp";
  });

  const colorMap = {
    trigger: "#334155",
    if: "#0d9488",
    condition: "#0d9488",
    switch: "#9333ea",
    human_confirm: "#d97706",
    wait: "#64748b",
    code: "#ea580c",
    set: "#4f46e5",
    http_request: "#0284c7",
    agent_task: "#7c3aed",
    database: "#2563eb",
    firebase: "#f59e0b",
    notes: "#10b981",
    mcp: "#3b82f6",
  };

  let stroke = $derived(colorMap[kind] || "#3b82f6");
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke={stroke}
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if kind === "trigger"}
    <path d="M9 9l5 12 1.8-5.2L21 14z" />
    <path d="M7.2 2.2L8 5.1M1 9l2.9-.8M12 2l-1 2.6M4.2 4.2l2 2" />
  {:else if kind === "if" || kind === "condition"}
    <path d="M4 7h7l3 5h6" />
    <path d="M4 17h7l3-5" />
    <polyline points="17 9 20 12 17 15" />
  {:else if kind === "switch"}
    <path d="M4 12h6" />
    <path d="M10 12l4-6h6" />
    <path d="M10 12h10" />
    <path d="M10 12l4 6h6" />
    <circle cx="4" cy="12" r="1.5" fill={stroke} />
  {:else if kind === "human_confirm"}
    <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
    <circle cx="9" cy="7" r="4" />
    <polyline points="16 11 18 13 22 9" />
  {:else if kind === "wait"}
    <path d="M5 22h14" />
    <path d="M5 2h14" />
    <path d="M17 22v-4.172a2 2 0 0 0-.586-1.414L12 12l-4.414 4.414A2 2 0 0 0 7 17.828V22" />
    <path d="M7 2v4.172a2 2 0 0 0 .586 1.414L12 12l4.414-4.414A2 2 0 0 0 17 6.172V2" />
  {:else if kind === "code"}
    <polyline points="8 6 2 12 8 18" />
    <polyline points="16 6 22 12 16 18" />
    <line x1="14" y1="4" x2="10" y2="20" />
  {:else if kind === "set"}
    <path d="M12 20h9" />
    <path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z" />
  {:else if kind === "http_request"}
    <circle cx="12" cy="12" r="10" />
    <line x1="2" y1="12" x2="22" y2="12" />
    <path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" />
  {:else if kind === "agent_task"}
    <path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z" />
    <path d="M19 3v4M21 5h-4M5 17v4M7 19H3" />
  {:else if kind === "database"}
    <ellipse cx="12" cy="5" rx="8" ry="3" />
    <path d="M4 5v14c0 1.66 3.58 3 8 3s8-1.34 8-3V5" />
    <path d="M4 12c0 1.66 3.58 3 8 3s8-1.34 8-3" />
  {:else if kind === "firebase"}
    <path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.07-2.14-.22-4.05 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.15.43-2.29 1-3a2.5 2.5 0 0 0 2.5 2.5z" />
  {:else if kind === "notes"}
    <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
    <polyline points="14 2 14 8 20 8" />
    <line x1="8" y1="13" x2="16" y2="13" />
    <line x1="8" y1="17" x2="13" y2="17" />
  {:else}
    <path d="M12 22v-5" />
    <path d="M9 8V2" />
    <path d="M15 8V2" />
    <path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z" />
  {/if}
</svg>
