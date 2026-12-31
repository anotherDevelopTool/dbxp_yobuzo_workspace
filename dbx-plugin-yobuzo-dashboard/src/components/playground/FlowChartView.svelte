<script>
  import { onMount } from "svelte";
  import { APP_META } from "../../lib/playground/icons.js";

  let { route = null } = $props();

  let hoveredNodeId = $state("");
  let lockedNodeId = $state("");
  let activeNodeId = $derived(lockedNodeId || hoveredNodeId);

  $effect(() => {
    // Reset pin when switching API routes
    if (route?.id !== undefined) {
      lockedNodeId = "";
      hoveredNodeId = "";
    }
  });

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
    const colLambdas = [];
    const colSf = [];
    const tableCrud = {};
    const actionToTables = [];
    const lambdaEdges = [];
    const svcNodes = {};
    const lambdaNodeByFile = new Map();

    // 1. Kotlin Actions lane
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
        stroke: "#64748b",
        textColor: d ? "#f1f5f9" : "#0f172a",
        tooltip: a.action || "",
        cruds: [],
      });
    });

    // 2. AWS Lambda lane (from lambdaSummaries AND any salesforceCalls[].lambdaFile)
    (route.lambdaSummaries || []).forEach((lm, idx) => {
      const isInboundCaller = (route.appUsages || []).some((u) => u.app === "YOBUZO_AWS" && u.serviceFile === lm.file);
      if (isInboundCaller) {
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
          lambdaEdges.push({ from: "caller:0", to: `svc:${sKey}`, color: "#ff9900" });
        });
        return;
      }

      const lId = `lm:${idx}`;
      if (lm.file) lambdaNodeByFile.set(lm.file, lId);
      colLambdas.push({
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
          fill: d ? "#2e1a0a" : "#fff7e6",
          stroke: "#ff9900",
          textColor: d ? "#fed7aa" : "#9a3412",
          tooltip: `${lm.name} → ${svc}`,
          cruds: [],
        };
        lambdaEdges.push({ from: lId, to: `svc:${sKey}`, color: "#ff9900" });
      });
      if (lm.sendsPush) lambdaEdges.push({ from: lId, to: "eff:push", color: "#9333ea", dashed: true });
      if (lm.sendsEmail) lambdaEdges.push({ from: lId, to: "eff:email", color: "#3b82f6", dashed: true });
    });

    // 3. Salesforce lane (separated from Lambda!)
    (route.salesforceCalls || []).forEach((sf, idx) => {
      const sId = `sf:${idx}`;
      let fromLambdaId = sf.lambdaFile ? lambdaNodeByFile.get(sf.lambdaFile) : null;

      // Ensure Lambda node exists in Lambda lane when salesforceCalls references a Lambda file
      if (sf.lambdaFile && !fromLambdaId) {
        fromLambdaId = `ljsf:${idx}`;
        lambdaNodeByFile.set(sf.lambdaFile, fromLambdaId);
        const parts = sf.lambdaFile.split("/").filter(Boolean);
        const lamName = parts.length >= 2 ? parts[parts.length - 2] : parts[parts.length - 1];
        const lamSub = parts.length >= 2 ? parts.slice(-2).join("/") : sf.lambdaFile;
        colLambdas.push({
          id: fromLambdaId,
          title: `⚡ ${shortName(lamName, 22)}`,
          sub: shortName(lamSub, 26),
          fill: d ? "#2e1a0a" : "#fff7e6",
          stroke: "#ff9900",
          textColor: d ? "#fed7aa" : "#9a3412",
          tooltip: sf.lambdaFile,
          cruds: [],
        });
        lambdaEdges.push({ from: "handler:0", to: fromLambdaId, color: "#ff9900" });
      }

      const sfLabel = sf.apexMethod
        ? `SF:${sf.apexMethod}`
        : `SF:${String(sf.endpoint || sf.object || "API").split("/").pop()}`;
      const apexSub = sf.apexClass
        ? sf.apexClass.split("/").pop().replace(/\.cls$/i, "")
        : sf.httpMethod || "REST API";
      colSf.push({
        id: sId,
        title: shortName(sfLabel, 26),
        sub: shortName(apexSub, 26),
        fill: d ? "#082f49" : "#e0f2fe",
        stroke: "#0284c7",
        textColor: d ? "#bae6fd" : "#0c4a6e",
        tooltip: `${sf.lambdaFile ? sf.lambdaFile + "\n→ " : ""}${sf.endpoint || sf.object || ""}`,
        cruds: [],
      });

      if (fromLambdaId) {
        lambdaEdges.push({ from: fromLambdaId, to: sId, color: "#0284c7" });
      } else {
        lambdaEdges.push({ from: "handler:0", to: sId, color: "#0284c7" });
      }

      (sf.soqls || []).forEach((q) => {
        if (!q.object) return;
        const key = `SF:${q.object}`;
        (tableCrud[key] = tableCrud[key] || new Set()).add("R");
        actionToTables.push({ fromId: sId, toKey: `tbl:${key}`, crud: "R" });
      });
      (sf.dmlOps || []).forEach((opItem) => {
        if (!opItem.object) return;
        const c = sqlTypeToCrud(opItem.op);
        const key = `SF:${opItem.object}`;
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

    if (!colActions.length && !colLambdas.length && !colSf.length) {
      colActions.push({
        id: "act:none",
        title: "直接 Action なし",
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

    const rawCols = [
      { label: "呼出元", nodes: colCallers, w: 138, always: true },
      { label: "API 入口", nodes: colApi, w: 168, always: true },
      { label: "Handler", nodes: colHandler, w: 170, always: true },
      { label: "Action", nodes: colActions, w: 176, always: colActions.length > 0 },
      { label: "Lambda", nodes: colLambdas, w: 180, always: colLambdas.length > 0 },
      { label: "Salesforce", nodes: colSf, w: 180, always: colSf.length > 0 },
      { label: "データ CRUD / 通知", nodes: colData, w: 186, always: true },
    ];
    const cols = rawCols
      .filter((c) => c.always)
      .map((c, idx) => ({ ...c, label: `${idx + 1}. ${c.label}` }));
    const colGap = 48;
    const nodeH = 44;
    const nodeGap = 12;
    const padX = 16;
    const headerY = 16;
    const nodeStartY = 30;

    // Collect raw edges first so we know how many cross-lane routing channels we need
    const rawEdges = [];
    const pushRawEdge = (from, to, color, dashed = false) => {
      rawEdges.push({ from, to, color, dashed });
    };
    colCallers.forEach((c) => pushRawEdge(c.id, "api:0", "#6366f1"));
    pushRawEdge("api:0", "handler:0", "#2563eb");
    colActions.forEach((a) => {
      if (a.id.startsWith("lm:")) return;
      const color = a.id.startsWith("sf:") ? "#0284c7" : "#475569";
      pushRawEdge("handler:0", a.id, color);
    });
    lambdaEdges.forEach((le) => pushRawEdge(le.from, le.to, le.color, Boolean(le.dashed)));

    const edgeMap = new Map();
    actionToTables.forEach(({ fromId, toKey, crud }) => {
      const k = `${fromId}->${toKey}`;
      const isWrite = crud !== "R";
      const prev = edgeMap.get(k);
      if (!prev || isWrite) edgeMap.set(k, { fromId, toKey, crud });
    });
    edgeMap.forEach(({ fromId, toKey, crud }) => {
      const color = crud === "D" ? "#dc2626" : crud === "U" ? "#ea580c" : crud === "C" ? "#2563eb" : "#16a34a";
      pushRawEdge(fromId, toKey, color);
    });
    if (route.sendsEmail) pushRawEdge("handler:0", "eff:email", "#3b82f6", true);
    if (route.sendsPush) pushRawEdge("handler:0", "eff:push", "#9333ea", true);

    const maxNodes = Math.max(...cols.map((c) => c.nodes.length));
    const stackAreaH = Math.max(168, maxNodes * (nodeH + nodeGap) - nodeGap);

    // Reserve clean top/bottom channels for cross-lane orthogonal detours
    const tempColIdx = {};
    cols.forEach((col, ci) => col.nodes.forEach((n) => (tempColIdx[n.id] = ci)));
    const crossEdgesCount = rawEdges.filter(
      (e) =>
        tempColIdx[e.from] !== undefined &&
        tempColIdx[e.to] !== undefined &&
        tempColIdx[e.to] - tempColIdx[e.from] > 1,
    ).length;
    const laneStep = 10;
    const topChannelCap = Math.ceil(crossEdgesCount / 2);
    const botChannelCap = Math.floor(crossEdgesCount / 2) + (crossEdgesCount > 0 ? 1 : 0);
    const topChannelH = topChannelCap > 0 ? topChannelCap * laneStep + 10 : 0;
    const botChannelH = botChannelCap > 0 ? botChannelCap * laneStep + 14 : 16;

    const topY = nodeStartY + topChannelH;
    const totalH = topY + stackAreaH + botChannelH;
    const totalW = padX * 2 + cols.reduce((s, c) => s + c.w, 0) + colGap * (cols.length - 1);

    const pos = {};
    let curX = padX;
    const colHeaders = [];
    const laneDividers = [];
    cols.forEach((col, ci) => {
      colHeaders.push({ x: curX, y: headerY, text: col.label });
      const stackH = col.nodes.length * nodeH + Math.max(0, col.nodes.length - 1) * nodeGap;
      let curY = topY + Math.max(0, (stackAreaH - stackH) / 2);
      col.nodes.forEach((n) => {
        pos[n.id] = { x: curX, y: curY, w: col.w, h: nodeH, node: n, colIdx: ci };
        curY += nodeH + nodeGap;
      });
      if (ci < cols.length - 1) {
        laneDividers.push(curX + col.w + colGap / 2);
      }
      curX += col.w + colGap;
    });

    // Helper: check if a straight band crosses any intermediate column's node box
    const midYCenter = topY + stackAreaH / 2;
    let topSlot = 0;
    let botSlot = 0;

    function buildRoundedOrthPath(points, r = 7) {
      if (points.length < 2) return "";
      let dStr = `M ${points[0][0]} ${points[0][1]}`;
      for (let i = 1; i < points.length - 1; i++) {
        const [x0, y0] = points[i - 1];
        const [x1, y1] = points[i];
        const [x2, y2] = points[i + 1];
        const len1 = Math.hypot(x1 - x0, y1 - y0);
        const len2 = Math.hypot(x2 - x1, y2 - y1);
        const rad = Math.min(r, len1 / 2, len2 / 2);
        const ax = x1 - ((x1 - x0) / (len1 || 1)) * rad;
        const ay = y1 - ((y1 - y0) / (len1 || 1)) * rad;
        const bx = x1 + ((x2 - x1) / (len2 || 1)) * rad;
        const by = y1 + ((y2 - y1) / (len2 || 1)) * rad;
        dStr += ` L ${ax} ${ay} Q ${x1} ${y1} ${bx} ${by}`;
      }
      const last = points[points.length - 1];
      dStr += ` L ${last[0]} ${last[1]}`;
      return dStr;
    }

    const edges = [];
    rawEdges.forEach((re) => {
      const a = pos[re.from];
      const b = pos[re.to];
      if (!a || !b) return;
      const x1 = a.x + a.w;
      const y1 = a.y + a.h / 2;
      const x2 = b.x;
      const y2 = b.y + b.h / 2;
      const span = b.colIdx - a.colIdx;

      let dPath = "";
      let isCross = false;
      if (span <= 1) {
        const mx = (x1 + x2) / 2;
        dPath = `M ${x1} ${y1} C ${mx} ${y1}, ${mx} ${y2}, ${x2} ${y2}`;
      } else {
        // Cross-lane edge: route cleanly through top or bottom blank bus channel (never behind nodes!)
        isCross = true;
        const avgY = (y1 + y2) / 2;
        const useTop = avgY < midYCenter;
        let busY;
        let exitX;
        let enterX;
        if (useTop) {
          const slot = topSlot++;
          busY = nodeStartY + 6 + slot * laneStep;
          const stubOff = 10 + (slot % 3) * 6;
          exitX = x1 + stubOff;
          enterX = x2 - stubOff;
        } else {
          const slot = botSlot++;
          busY = topY + stackAreaH + 10 + slot * laneStep;
          const stubOff = 10 + (slot % 3) * 6;
          exitX = x1 + stubOff;
          enterX = x2 - stubOff;
        }
        dPath = buildRoundedOrthPath(
          [
            [x1, y1],
            [exitX, y1],
            [exitX, busY],
            [enterX, busY],
            [enterX, y2],
            [x2, y2],
          ],
          7,
        );
      }

      edges.push({
        id: `${re.from}->${re.to}-${edges.length}`,
        from: re.from,
        to: re.to,
        d: dPath,
        color: re.color,
        dashed: Boolean(re.dashed),
        isCross,
      });
    });

    return {
      totalW,
      totalH,
      colHeaders,
      laneDividers,
      nodes: Object.values(pos),
      edges,
    };
  });

  // Compute full upstream + downstream lineage for hover/click highlighting
  let lineage = $derived.by(() => {
    if (!graph || !activeNodeId) return null;
    const nodeIds = new Set([activeNodeId]);
    const edgeIds = new Set();

    // Upstream BFS
    const qUp = [activeNodeId];
    const seenUp = new Set([activeNodeId]);
    while (qUp.length > 0) {
      const cur = qUp.shift();
      for (const e of graph.edges) {
        if (e.to === cur) {
          edgeIds.add(e.id);
          nodeIds.add(e.from);
          if (!seenUp.has(e.from)) {
            seenUp.add(e.from);
            qUp.push(e.from);
          }
        }
      }
    }

    // Downstream BFS
    const qDown = [activeNodeId];
    const seenDown = new Set([activeNodeId]);
    while (qDown.length > 0) {
      const cur = qDown.shift();
      for (const e of graph.edges) {
        if (e.from === cur) {
          edgeIds.add(e.id);
          nodeIds.add(e.to);
          if (!seenDown.has(e.to)) {
            seenDown.add(e.to);
            qDown.push(e.to);
          }
        }
      }
    }

    return { nodeIds, edgeIds };
  });
</script>

<div class="flow-card">
  <div class="flow-legend">
    <span class="leg-item"><span class="leg-pill c">C</span> INSERT</span>
    <span class="leg-item"><span class="leg-pill r">R</span> SELECT/SOQL</span>
    <span class="leg-item"><span class="leg-pill u">U</span> UPDATE</span>
    <span class="leg-item"><span class="leg-pill d">D</span> DELETE</span>
    <span class="leg-hint">ノードをホバー／クリックで上下流をハイライト</span>
    {#if lockedNodeId}
      <button type="button" class="leg-clear" onclick={() => (lockedNodeId = "")}>選択解除</button>
    {/if}
  </div>

  {#if graph}
    <div class="flow-scroll">
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <svg
        class="flow-svg"
        width={graph.totalW}
        height={graph.totalH}
        viewBox={`0 0 ${graph.totalW} ${graph.totalH}`}
        xmlns="http://www.w3.org/2000/svg"
        onclick={() => (lockedNodeId = "")}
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

        {#each graph.laneDividers as dx (dx)}
          <line
            class="flow-lane-divider"
            x1={dx}
            y1={4}
            x2={dx}
            y2={graph.totalH - 4}
          />
        {/each}

        {#each graph.colHeaders as h (h.text)}
          <text class="flow-col-label" x={h.x} y={h.y}>{h.text}</text>
        {/each}

        <!-- Base edge layer -->
        {#each graph.edges as e (e.id)}
          {@const isActive = lineage ? lineage.edgeIds.has(e.id) : false}
          {@const isDimmed = lineage ? !isActive : false}
          {#if !isActive}
            <path
              class="flow-edge"
              class:dimmed={isDimmed}
              d={e.d}
              stroke={e.color}
              stroke-dasharray={e.dashed ? "4 3" : undefined}
              marker-end="url(#pg-flow-arr)"
            />
          {/if}
        {/each}

        <!-- Nodes layer -->
        {#each graph.nodes as item (item.node.id)}
          {@const isSelected = lockedNodeId === item.node.id}
          {@const isActive = lineage ? lineage.nodeIds.has(item.node.id) : false}
          {@const isDimmed = lineage ? !isActive : false}
          <g
            class="flow-node"
            class:dimmed={isDimmed}
            class:highlighted={isActive}
            class:selected={isSelected}
            onmouseenter={() => (hoveredNodeId = item.node.id)}
            onmouseleave={() => {
              if (hoveredNodeId === item.node.id) hoveredNodeId = "";
            }}
            onclick={(ev) => {
              ev.stopPropagation();
              lockedNodeId = lockedNodeId === item.node.id ? "" : item.node.id;
            }}
          >
            <title>{item.node.tooltip || item.node.title}</title>
            <rect
              x={item.x}
              y={item.y}
              width={item.w}
              height={item.h}
              rx="8"
              fill={item.node.fill}
              stroke={item.node.stroke}
              stroke-width={isSelected ? "2.4" : isActive ? "2" : "1.3"}
            />
            <text x={item.x + 9} y={item.y + 18} font-size="11" font-weight="700" fill={item.node.textColor}>
              {item.node.title}
            </text>
            {#if item.node.sub}
              <text x={item.x + 9} y={item.y + 33} font-size="10" fill={isDark ? "#94a3b8" : "#64748b"}>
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

        <!-- Highlighted active edges rendered on TOP so nothing ever hides them -->
        {#if lineage}
          {#each graph.edges as e (e.id)}
            {#if lineage.edgeIds.has(e.id)}
              <path
                class="flow-edge active-edge"
                d={e.d}
                stroke={e.color}
                stroke-dasharray={e.dashed ? "4 3" : undefined}
                marker-end="url(#pg-flow-arr)"
              />
            {/if}
          {/each}
        {/if}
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

  .flow-lane-divider {
    stroke: var(--pg-divider, #cbd5e1);
    stroke-width: 1;
    stroke-dasharray: 4 4;
    opacity: 0.5;
  }

  .leg-hint {
    margin-left: auto;
    font-size: 11px;
    font-weight: 500;
    color: var(--pg-muted);
  }
  .leg-clear {
    padding: 2px 8px;
    border-radius: 6px;
    border: 1px solid var(--pg-accent-border);
    background: var(--pg-accent-soft);
    color: var(--pg-accent-fg);
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
  }

  .flow-edge {
    fill: none;
    stroke-width: 1.6;
    opacity: 0.78;
    transition: opacity 0.14s ease, stroke-width 0.14s ease;
    pointer-events: none;
  }
  .flow-edge.dimmed {
    opacity: 0.12;
  }
  .flow-edge.active-edge {
    stroke-width: 2.5;
    opacity: 1;
  }

  .flow-node {
    cursor: pointer;
    transition: opacity 0.14s ease;
  }
  .flow-node.dimmed {
    opacity: 0.18;
  }
  .flow-node.highlighted,
  .flow-node.selected {
    opacity: 1;
  }
</style>
