<script>
  import { onMount } from "svelte";
  import { APP_META } from "../../lib/playground/icons.js";

  let { route = null } = $props();

  let isDark = $state(
    typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-color-scheme: dark)")?.matches,
  );

  onMount(() => {
    const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!mq) return;
    isDark = mq.matches;
    const onChange = (e) => {
      isDark = e.matches;
    };
    mq.addEventListener?.("change", onChange);
    return () => mq.removeEventListener?.("change", onChange);
  });

  const shortName = (s, max = 26) => {
    const str = String(s || "");
    return str.length > max ? str.slice(0, max - 1) + "…" : str;
  };

  const sqlTypeToCrud = (t) => {
    const u = String(t || "").toUpperCase();
    if (u === "INSERT" || u === "REPLACE") return "C";
    if (u === "UPDATE" || u === "UPSERT" || u === "MERGE") return "U";
    if (u === "DELETE") return "D";
    return "R";
  };

  const CRUD_COLORS = $derived(
    isDark
      ? {
          C: { bg: "#1e3a8a", fg: "#bfdbfe" },
          R: { bg: "#14532d", fg: "#bbf7d0" },
          U: { bg: "#78350f", fg: "#fde68a" },
          D: { bg: "#7f1d1d", fg: "#fecaca" },
        }
      : {
          C: { bg: "#dbeafe", fg: "#1e40af" },
          R: { bg: "#dcfce7", fg: "#166534" },
          U: { bg: "#fef3c7", fg: "#92400e" },
          D: { bg: "#fee2e2", fg: "#991b1b" },
        },
  );

  let graph = $derived.by(() => {
    if (!route) return null;
    const d = isDark;

    const callers = [...new Set((route.appUsages || []).map((u) => u.app).filter(Boolean))].sort();
    const colCallers = (callers.length ? callers : ["(外部/未連携)"]).map((app, i) => ({
      id: `caller:${i}`,
      title: shortName(app, 20),
      sub: APP_META[app]?.label || "未連携フロント",
      fill: d
        ? app === "YOBUZO_AWS" ? "#2e1a0a" : app === "YOBUZO_SF" ? "#082f49" : "#1e1b4b"
        : app === "YOBUZO_AWS" ? "#fff7ed" : app === "YOBUZO_SF" ? "#e0f2fe" : "#eef2ff",
      stroke: app === "YOBUZO_AWS" ? "#fb923c" : app === "YOBUZO_SF" ? "#38bdf8" : "#818cf8",
      textColor: d ? "#f1f5f9" : "#0f172a",
      tooltip: app,
      cruds: [],
    }));

    const colApi = [
      {
        id: "api:0",
        title: `${route.method} ${shortName(route.path, 24)}`,
        sub: shortName(route.operationId, 24),
        fill: d ? "#172554" : "#eff6ff",
        stroke: d ? "#60a5fa" : "#2563eb",
        textColor: d ? "#dbeafe" : "#1e3a8a",
        tooltip: `${route.method} ${route.path}`,
        cruds: [],
      },
    ];

    const handlerShort = route.handler
      ? route.handler.match(/\(([^)]+)\)/)?.[1] || route.handler.split("/").pop()
      : "No Handler";
    const colHandler = [
      {
        id: "handler:0",
        title: shortName(handlerShort, 26),
        sub: route.mutatesData ? `更新 (${(route.mutationOps || []).join("/")})` : "参照のみ",
        fill: d ? (route.mutatesData ? "#2e1a0a" : "#052e16") : route.mutatesData ? "#fff7ed" : "#f0fdf4",
        stroke: route.mutatesData ? "#ea580c" : "#16a34a",
        textColor: d ? "#f1f5f9" : "#0f172a",
        tooltip: route.handler || "Handler なし",
        cruds: [],
      },
    ];

    const colActions = [];
    const tableCrud = {};
    const actionToTables = [];

    (route.actions || []).forEach((a, idx) => {
      const aId = `act:${idx}`;
      const label = a.action?.match(/\(([^)]+)\)/)?.[1] || String(a.action || "").split("/").pop();
      const ops = new Set();
      (a.sqls || []).forEach((s) => {
        const c = sqlTypeToCrud(s.type);
        ops.add(c);
        (s.tables || []).forEach((t) => {
          (tableCrud[t] = tableCrud[t] || new Set()).add(c);
          actionToTables.push({ fromId: aId, toKey: `tbl:${t}`, crud: c });
        });
      });
      colActions.push({
        id: aId,
        title: shortName(label, 26),
        sub: ops.size ? `SQL: ${[...ops].sort().join("/")}` : "直接SQLなし",
        fill: d ? "#1e293b" : "#ffffff",
        stroke: d ? "#64748b" : "#64748b",
        textColor: d ? "#f1f5f9" : "#0f172a",
        tooltip: a.action || "",
        cruds: [],
      });
    });

    (route.salesforceCalls || []).forEach((sf, idx) => {
      const sId = `sf:${idx}`;
      const lambdaShort = sf.lambdaFile ? sf.lambdaFile.split("/").slice(-2).join("/") : "Lambda";
      const sfLabel = sf.apexMethod
        ? `SF:${sf.apexMethod}`
        : `SF:${String(sf.endpoint || sf.object || "API").split("/").pop()}`;
      colActions.push({
        id: sId,
        title: shortName(sfLabel, 26),
        sub: shortName(lambdaShort, 26),
        fill: d ? "#082f49" : "#e0f2fe",
        stroke: "#0284c7",
        textColor: d ? "#bae6fd" : "#0c4a6e",
        tooltip: `${sf.lambdaFile || ""}\n→ ${sf.endpoint || sf.object || ""}`,
        cruds: [],
      });
      (sf.soqls || []).forEach((q) => {
        if (!q.object) return;
        const key = `SF:${q.object}`;
        (tableCrud[key] = tableCrud[key] || new Set()).add("R");
        actionToTables.push({ fromId: sId, toKey: `tbl:${key}`, crud: "R" });
      });
      (sf.dmlOps || []).forEach((d) => {
        if (!d.object) return;
        const c = sqlTypeToCrud(d.op);
        const key = `SF:${d.object}`;
        (tableCrud[key] = tableCrud[key] || new Set()).add(c);
        actionToTables.push({ fromId: sId, toKey: `tbl:${key}`, crud: c });
      });
      (sf.mutatedObjects || []).forEach((o) => {
        const key = `SF:${o}`;
        if (!tableCrud[key]) {
          tableCrud[key] = new Set(["U"]);
          actionToTables.push({ fromId: sId, toKey: `tbl:${key}`, crud: "U" });
        }
      });
    });

    const sfLambdaFiles = new Set((route.salesforceCalls || []).map((sf) => sf.lambdaFile).filter(Boolean));
    const lambdaEdges = [];
    const svcNodes = {};

    (route.lambdaSummaries || []).forEach((lm, idx) => {
      const lId = `lm:${idx}`;
      const isInboundCaller = (route.appUsages || []).some((u) => u.app === "YOBUZO_AWS" && u.serviceFile === lm.file);
      if (sfLambdaFiles.has(lm.file) || isInboundCaller) {
        (lm.services || []).forEach((svc) => {
          if (svc === "Salesforce" || svc === "MySQL") return;
          const sKey = `AWS:${svc}`;
          svcNodes[sKey] = {
            id: `svc:${sKey}`,
            title: `AWS: ${svc}`,
            sub: lm.name,
            fill: d ? "#2e1a0a" : "#fff7e6",
            stroke: "#ff9900",
            textColor: d ? "#fed7aa" : "#9a3412",
            tooltip: `${lm.name} → ${svc}`,
            cruds: [],
          };
          const fromNode = sfLambdaFiles.has(lm.file)
            ? `sf:${(route.salesforceCalls || []).findIndex((sf) => sf.lambdaFile === lm.file)}`
            : "caller:0";
          lambdaEdges.push({ from: fromNode, to: `svc:${sKey}`, color: "#ff9900" });
        });
        return;
      }

      colActions.push({
        id: lId,
        title: `⚡ ${shortName(lm.name, 22)}`,
        sub: shortName((lm.services || []).join(", ") || "Lambda", 26),
        fill: d ? "#2e1a0a" : "#fff7e6",
        stroke: "#ff9900",
        textColor: d ? "#fed7aa" : "#9a3412",
        tooltip: `${lm.file || ""}\n${lm.summary || ""}`,
        cruds: [],
      });
      lambdaEdges.push({ from: "handler:0", to: lId, color: "#ff9900" });

      (lm.tables || []).forEach((t) => {
        const c = (lm.mutationOps || []).length ? sqlTypeToCrud(lm.mutationOps[0]) : "R";
        (tableCrud[t] = tableCrud[t] || new Set()).add(c);
        actionToTables.push({ fromId: lId, toKey: `tbl:${t}`, crud: c });
      });
      (lm.services || []).forEach((svc) => {
        if (svc === "MySQL" || svc === "Salesforce") return;
        const sKey = `AWS:${svc}`;
        svcNodes[sKey] = {
          id: `svc:${sKey}`,
          title: `AWS: ${svc}`,
          sub: lm.name,
          fill: "#fff7e6",
          stroke: "#ff9900",
          textColor: "#9a3412",
          tooltip: `${lm.name} → ${svc}`,
          cruds: [],
        };
        lambdaEdges.push({ from: lId, to: `svc:${sKey}`, color: "#ff9900" });
      });
      if (lm.sendsPush) lambdaEdges.push({ from: lId, to: "eff:push", color: "#9333ea", dashed: true });
      if (lm.sendsEmail) lambdaEdges.push({ from: lId, to: "eff:email", color: "#3b82f6", dashed: true });
    });

    const awsSvcCrud = {};
    (route.awsOps || []).forEach((ao) => {
      if (ao.service === "Lambda") return;
      (awsSvcCrud[ao.service] = awsSvcCrud[ao.service] || new Set()).add(ao.op);
    });
    Object.entries(awsSvcCrud).forEach(([svc, opSet]) => {
      const cruds = [...opSet].sort((a, b) => "CRUD".indexOf(a) - "CRUD".indexOf(b));
      const nodeId = `awsop:${svc}`;
      const hasWrite = cruds.some((c) => c !== "R");
      svcNodes[`AWSOP:${svc}`] = {
        id: nodeId,
        title: `AWS: ${svc}`,
        cruds,
        sub: "",
        fill: d ? (hasWrite ? "#2e1a0a" : "#083344") : hasWrite ? "#fff7e6" : "#ecfeff",
        stroke: hasWrite ? "#ff9900" : "#0891b2",
        textColor: d ? (hasWrite ? "#fed7aa" : "#67e8f9") : hasWrite ? "#9a3412" : "#0e7490",
        tooltip: `AWS ${svc} [${cruds.join(", ")}]`,
      };
      const edgeCrud = cruds.includes("D") ? "D" : cruds.includes("C") ? "C" : cruds.includes("U") ? "U" : "R";
      const edgeColor = edgeCrud === "D" ? "#dc2626" : edgeCrud === "U" ? "#ea580c" : edgeCrud === "C" ? "#2563eb" : "#16a34a";
      lambdaEdges.push({ from: "handler:0", to: nodeId, color: edgeColor });
    });

    if (!colActions.length) {
      colActions.push({
        id: "act:none",
        title: "直接 Action / SF なし",
        sub: "—",
        fill: d ? "#1e293b" : "#f8fafc",
        stroke: d ? "#475569" : "#cbd5e1",
        textColor: d ? "#94a3b8" : "#64748b",
        tooltip: "",
        cruds: [],
      });
    }

    const colData = [];
    Object.keys(tableCrud)
      .sort()
      .forEach((tbl) => {
        const cruds = [...tableCrud[tbl]].sort((a, b) => "CRUD".indexOf(a) - "CRUD".indexOf(b));
        const hasWrite = cruds.some((c) => c !== "R");
        colData.push({
          id: `tbl:${tbl}`,
          title: shortName(tbl, 24),
          cruds,
          sub: "",
          fill: d ? (hasWrite ? "#2e1a0a" : "#052e16") : hasWrite ? "#fff7ed" : "#f0fdf4",
          stroke: hasWrite ? "#f97316" : "#22c55e",
          textColor: d ? "#f1f5f9" : "#0f172a",
          tooltip: `${tbl} [${cruds.join(", ")}]`,
        });
      });

    Object.values(svcNodes).forEach((sn) => colData.push(sn));
    if (route.sendsEmail) {
      colData.push({
        id: "eff:email",
        title: `✉ メール送信 (${route.emailCalls?.length || 1})`,
        sub: shortName((route.emailCalls || [])[0] || "", 24),
        fill: d ? "#172554" : "#eff6ff",
        stroke: "#3b82f6",
        textColor: d ? "#93c5fd" : "#1d4ed8",
        tooltip: (route.emailCalls || []).join("\n"),
        cruds: [],
      });
    }
    if (route.sendsPush) {
      colData.push({
        id: "eff:push",
        title: `🔔 APP 通知 (${route.pushCalls?.length || 1})`,
        sub: shortName((route.pushCalls || [])[0] || "", 24),
        fill: d ? "#2e1065" : "#faf5ff",
        stroke: "#9333ea",
        textColor: d ? "#d8b4fe" : "#6b21a8",
        tooltip: (route.pushCalls || []).join("\n"),
        cruds: [],
      });
    }
    if (!colData.length) {
      colData.push({
        id: "tbl:none",
        title: "直接テーブル/通知なし",
        sub: "",
        fill: d ? "#1e293b" : "#f8fafc",
        stroke: d ? "#475569" : "#cbd5e1",
        textColor: d ? "#94a3b8" : "#64748b",
        tooltip: "",
        cruds: [],
      });
    }

    const cols = [
      { label: "1. 呼出元", nodes: colCallers, w: 138 },
      { label: "2. API 入口", nodes: colApi, w: 168 },
      { label: "3. Handler", nodes: colHandler, w: 170 },
      { label: "4. Action / Lambda / SF", nodes: colActions, w: 180 },
      { label: "5. データ CRUD / 通知", nodes: colData, w: 186 },
    ];
    const colGap = 42;
    const nodeH = 44;
    const nodeGap = 12;
    const padX = 14;
    const topY = 28;

    const maxNodes = Math.max(...cols.map((c) => c.nodes.length));
    const totalH = Math.max(200, topY + maxNodes * (nodeH + nodeGap) + 12);
    const totalW = padX * 2 + cols.reduce((s, c) => s + c.w, 0) + colGap * (cols.length - 1);

    const pos = {};
    let curX = padX;
    const colHeaders = [];
    cols.forEach((col) => {
      colHeaders.push({ x: curX, y: 16, text: col.label });
      const stackH = col.nodes.length * nodeH + Math.max(0, col.nodes.length - 1) * nodeGap;
      let curY = topY + Math.max(0, (totalH - topY - 12 - stackH) / 2);
      col.nodes.forEach((n) => {
        pos[n.id] = { x: curX, y: curY, w: col.w, h: nodeH, node: n };
        curY += nodeH + nodeGap;
      });
      curX += col.w + colGap;
    });

    const edges = [];
    const addEdge = (from, to, color, dashed = false) => {
      if (!pos[from] || !pos[to]) return;
      const a = pos[from];
      const b = pos[to];
      const x1 = a.x + a.w;
      const y1 = a.y + a.h / 2;
      const x2 = b.x;
      const y2 = b.y + b.h / 2;
      const mx = (x1 + x2) / 2;
      edges.push({
        id: `${from}->${to}-${edges.length}`,
        d: `M ${x1} ${y1} C ${mx} ${y1}, ${mx} ${y2}, ${x2} ${y2}`,
        color,
        dashed,
      });
    };

    colCallers.forEach((c) => addEdge(c.id, "api:0", "#6366f1"));
    addEdge("api:0", "handler:0", "#2563eb");
    colActions.forEach((a) => {
      if (a.id.startsWith("lm:")) return;
      const color = a.id.startsWith("sf:") ? "#0284c7" : "#475569";
      addEdge("handler:0", a.id, color);
    });
    lambdaEdges.forEach((le) => addEdge(le.from, le.to, le.color, Boolean(le.dashed)));

    const edgeMap = new Map();
    actionToTables.forEach(({ fromId, toKey, crud }) => {
      const k = `${fromId}->${toKey}`;
      const isWrite = crud !== "R";
      const prev = edgeMap.get(k);
      if (!prev || isWrite) edgeMap.set(k, { fromId, toKey, crud });
    });
    edgeMap.forEach(({ fromId, toKey, crud }) => {
      const color = crud === "D" ? "#dc2626" : crud === "U" ? "#ea580c" : crud === "C" ? "#2563eb" : "#16a34a";
      addEdge(fromId, toKey, color);
    });

    if (route.sendsEmail) addEdge("handler:0", "eff:email", "#3b82f6", true);
    if (route.sendsPush) addEdge("handler:0", "eff:push", "#9333ea", true);

    return {
      totalW,
      totalH,
      colHeaders,
      nodes: Object.values(pos),
      edges,
    };
  });
</script>

<div class="flow-card">
  <div class="flow-legend">
    <span class="leg-item"><span class="leg-pill c">C</span> INSERT</span>
    <span class="leg-item"><span class="leg-pill r">R</span> SELECT/SOQL</span>
    <span class="leg-item"><span class="leg-pill u">U</span> UPDATE</span>
    <span class="leg-item"><span class="leg-pill d">D</span> DELETE</span>
  </div>

  {#if graph}
    <div class="flow-scroll">
      <svg
        class="flow-svg"
        width={graph.totalW}
        height={graph.totalH}
        viewBox={`0 0 ${graph.totalW} ${graph.totalH}`}
        xmlns="http://www.w3.org/2000/svg"
      >
        <defs>
          <marker
            id="pg-flow-arr"
            viewBox="0 0 10 10"
            refX="8"
            refY="5"
            markerWidth="6"
            markerHeight="6"
            orient="auto-start-reverse"
          >
            <path d="M 0 1.5 L 8.5 5 L 0 8.5 z" fill="#64748b" />
          </marker>
        </defs>

        {#each graph.colHeaders as h (h.text)}
          <text class="flow-col-label" x={h.x} y={h.y}>{h.text}</text>
        {/each}

        {#each graph.edges as e (e.id)}
          <path
            class="flow-edge"
            d={e.d}
            stroke={e.color}
            stroke-dasharray={e.dashed ? "4 3" : undefined}
            marker-end="url(#pg-flow-arr)"
          />
        {/each}

        {#each graph.nodes as item (item.node.id)}
          <g class="flow-node">
            <title>{item.node.tooltip || item.node.title}</title>
            <rect
              x={item.x}
              y={item.y}
              width={item.w}
              height={item.h}
              rx="8"
              fill={item.node.fill}
              stroke={item.node.stroke}
              stroke-width="1.3"
            />
            <text x={item.x + 9} y={item.y + 18} font-size="11" font-weight="700" fill={item.node.textColor}>
              {item.node.title}
            </text>
            {#if item.node.sub}
              <text x={item.x + 9} y={item.y + 33} font-size="10" fill="#64748b">
                {item.node.sub}
              </text>
            {/if}
            {#each item.node.cruds || [] as c, idx}
              {@const st = CRUD_COLORS[c] || CRUD_COLORS.R}
              {@const bx = item.x + 8 + idx * 18}
              {@const by = item.y + item.h - 18}
              <rect
                x={bx}
                y={by}
                width="15"
                height="14"
                rx="3"
                fill={st.bg}
                stroke={st.fg}
                stroke-opacity="0.35"
                stroke-width="0.8"
              />
              <text
                x={bx + 7.5}
                y={by + 10.5}
                text-anchor="middle"
                font-size="9"
                font-weight="800"
                fill={st.fg}
                font-family="ui-monospace,monospace"
              >
                {c}
              </text>
            {/each}
          </g>
        {/each}
      </svg>
    </div>
  {/if}
</div>

<style>
  .flow-card {
    background: var(--pg-solid, #ffffff);
    border: 1px solid var(--pg-border, #e2e8f0);
    border-radius: 12px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    box-shadow: 0 1px 3px rgba(15, 23, 42, 0.04);
  }

  .flow-legend {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--pg-muted, #64748b);
    padding-bottom: 8px;
    border-bottom: 1px solid var(--pg-border, #e2e8f0);
  }

  .leg-item {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .leg-pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 18px;
    height: 17px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 800;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .leg-pill.c { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }
  .leg-pill.r { background: var(--pg-green-bg); color: var(--pg-green-fg); }
  .leg-pill.u { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .leg-pill.d { background: var(--pg-red-bg); color: var(--pg-red-fg); }

  .flow-scroll {
    overflow: auto;
    padding: 4px 0;
  }

  .flow-svg {
    display: block;
  }

  .flow-col-label {
    font-size: 11px;
    font-weight: 800;
    fill: var(--pg-muted, #64748b);
  }

  .flow-edge {
    fill: none;
    stroke-width: 1.6;
    opacity: 0.85;
  }

  .flow-node {
    cursor: default;
  }
</style>
