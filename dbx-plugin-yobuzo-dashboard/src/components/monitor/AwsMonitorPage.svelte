<script>
  import { onDestroy } from "svelte";
  import { t } from "../../lib/i18n.svelte.js";
  import { isProdEnv } from "../../lib/env.js";
  import ResourceCatalog from "./ResourceCatalog.svelte";
  import MetricChartWidget from "./MetricChartWidget.svelte";
  import JvmWidget from "./JvmWidget.svelte";
  import LogsWidget from "./LogsWidget.svelte";
  import ApiLatencyWidget from "./ApiLatencyWidget.svelte";
  import LambdaOverviewWidget from "./LambdaOverviewWidget.svelte";
  import RdsInternalWidget from "./RdsInternalWidget.svelte";
  import TimeRangePicker from "./TimeRangePicker.svelte";

  let {
    session,
    profileStatus = null,
    ssmTunnels = [],
    invoke,
    onBackToSso,
    onCopyText,
    onNotify,
  } = $props();

  let catalog = $state({ ecs: [], rds: [], ec2: [], logGroups: [], errors: {} });
  let catalogLoading = $state(false);
  let widgets = $state([]);
  let timeMode = $state("relative");
  let hours = $state(24);
  let rangeMinutes = $state(1440);
  let rangeStartTime = $state("");
  let rangeEndTime = $state("");
  let tzOffset = $state(8);
  let showBand = $state(true);
  let saving = $state(false);
  let dragOverCanvas = $state(false);
  let draggingWidgetId = $state("");
  let authExpiredMsg = $state("");
  let loadedSessionKey = $state("");

  const CATALOG_STORAGE_KEY = "yobuzo_catalog_drawer_v1";
  let catalogOpen = $state(true);
  let catalogWidth = $state(270);
  let resizingCatalog = $state(false);
  let resizeStartX = 0;
  let resizeStartWidth = 270;

  try {
    const raw = localStorage.getItem(CATALOG_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (typeof parsed.open === "boolean") catalogOpen = parsed.open;
      if (typeof parsed.width === "number") {
        catalogWidth = Math.max(180, Math.min(520, parsed.width));
      }
    }
  } catch {}

  function saveCatalogDrawerPrefs() {
    try {
      localStorage.setItem(
        CATALOG_STORAGE_KEY,
        JSON.stringify({ open: catalogOpen, width: catalogWidth })
      );
    } catch {}
  }

  function toggleCatalog(next) {
    catalogOpen = next;
    saveCatalogDrawerPrefs();
  }

  function startCatalogResize(e) {
    if (e.button !== 0) return;
    e.preventDefault();
    resizingCatalog = true;
    resizeStartX = e.clientX;
    resizeStartWidth = catalogWidth;
    window.addEventListener("pointermove", onCatalogResizeMove);
    window.addEventListener("pointerup", onCatalogResizeUp);
  }

  function onCatalogResizeMove(e) {
    if (!resizingCatalog) return;
    catalogWidth = Math.round(
      Math.max(180, Math.min(520, resizeStartWidth + (e.clientX - resizeStartX)))
    );
  }

  function onCatalogResizeUp() {
    if (!resizingCatalog) return;
    resizingCatalog = false;
    window.removeEventListener("pointermove", onCatalogResizeMove);
    window.removeEventListener("pointerup", onCatalogResizeUp);
    saveCatalogDrawerPrefs();
  }

  onDestroy(() => {
    window.removeEventListener("pointermove", onCatalogResizeMove);
    window.removeEventListener("pointerup", onCatalogResizeUp);
  });

  // Per-widget live data & loading state
  let metricDataMap = $state({});
  let jvmDataMap = $state({});
  let logsDataMap = $state({});
  let apiLatencyDataMap = $state({});
  let lambdaDataMap = $state({});
  let rdsInternalDataMap = $state({});
  let loadingMap = $state({});

  let isProfileStillValid = $derived(
    !profileStatus || profileStatus.status === "valid"
  );
  let isProdSession = $derived(isProdEnv(session?.profile));

  // Live fetch progress & capacity metrics
  let loadingCount = $derived(Object.keys(loadingMap).length + (catalogLoading ? 1 : 0));
  let totalWidgets = $derived(widgets.length);
  let loadedMetricCount = $derived(
    widgets.filter((w) => w.kind === "cloudwatch_metric" && metricDataMap[w.id]?.ok).length
  );
  let loadedJvmCount = $derived(
    widgets.filter((w) => w.kind === "jvm_prometheus" && jvmDataMap[w.id]?.available).length
  );
  let loadedLogEventCount = $derived(
    widgets.reduce((acc, w) => acc + (w.kind === "cloudwatch_logs" ? (logsDataMap[w.id]?.events?.length || 0) : 0), 0)
  );
  let totalPayloadBytes = $derived.by(() => {
    const enc = new TextEncoder();
    let bytes = 0;
    for (const w of widgets) {
      if (w.kind === "cloudwatch_metric" && metricDataMap[w.id]) {
        bytes += enc.encode(JSON.stringify(metricDataMap[w.id])).length;
      } else if (w.kind === "jvm_prometheus" && jvmDataMap[w.id]) {
        bytes += enc.encode(JSON.stringify(jvmDataMap[w.id])).length;
      } else if (w.kind === "cloudwatch_logs" && logsDataMap[w.id]) {
        bytes += enc.encode(JSON.stringify(logsDataMap[w.id])).length;
      } else if (w.kind === "api_latency" && apiLatencyDataMap[w.id]) {
        bytes += enc.encode(JSON.stringify(apiLatencyDataMap[w.id])).length;
      } else if (w.kind === "lambda_overview" && lambdaDataMap[w.id]) {
        bytes += enc.encode(JSON.stringify(lambdaDataMap[w.id])).length;
      } else if (w.kind === "rds_internal" && rdsInternalDataMap[w.id]) {
        bytes += enc.encode(JSON.stringify(rdsInternalDataMap[w.id])).length;
      }
    }
    return bytes;
  });
  let totalPayloadKb = $derived((totalPayloadBytes / 1024).toFixed(1));
  let capacityWarn = $derived(totalPayloadBytes > 64 * 1024);

  function buildAgentMarkdown() {
    const lines = [];
    lines.push(`# AWS 监控快照（供 Agent 分析）`);
    lines.push("");
    lines.push(`- **Profile**: \`${session.profile}\`（只读查询模式）`);
    lines.push(`- **Region**: \`${session.region}\`${session.accountId ? ` · **Account**: \`${session.accountId}\`` : ""}`);
    lines.push(`- **时间窗口**: 最近 ${hours}h · **导出时间**: ${new Date().toISOString()}`);
    lines.push("");

    const metricWidgets = widgets.filter((w) => w.kind === "cloudwatch_metric");
    if (metricWidgets.length > 0) {
      lines.push("## 1. CloudWatch 指标汇总");
      lines.push("| 组件 | Namespace / Metric | 平均值 | 最新值 | 最小值 | 最大值 | 采样点 |");
      lines.push("| :--- | :--- | :---: | :---: | :---: | :---: | :---: |");
      for (const w of metricWidgets) {
        const d = metricDataMap[w.id];
        const unit = w.config?.unit || "";
        if (!d) {
          lines.push(`| ${w.title} | \`${w.config?.namespace} / ${w.config?.metricName}\` | - | - | - | - | 未拉取 |`);
        } else if (d.ok === false) {
          lines.push(`| ${w.title} | \`${w.config?.namespace} / ${w.config?.metricName}\` | 错误 | ${d.error || "失败"} | - | - | 0 |`);
        } else if (d.summary) {
          const s = d.summary;
          lines.push(`| ${w.title} | \`${w.config?.namespace} / ${w.config?.metricName}\` | ${s.avg}${unit} | ${s.latest}${unit} | ${s.min}${unit} | ${s.max}${unit} | ${d.count} |`);
        } else {
          lines.push(`| ${w.title} | \`${w.config?.namespace} / ${w.config?.metricName}\` | 无数据 | - | - | - | 0 |`);
        }
      }
      lines.push("");
    }

    const jvmWidgets = widgets.filter((w) => w.kind === "jvm_prometheus");
    if (jvmWidgets.length > 0) {
      lines.push("## 2. JVM 实时快照 (Prometheus JMX)");
      for (const w of jvmWidgets) {
        const d = jvmDataMap[w.id];
        lines.push(`### ${w.title} (\`${w.config?.url || "-"}\`)`);
        if (!d || !d.available) {
          lines.push(`- 状态: 不可达 (${d?.error || "未抓取"})`);
        } else {
          const m = d.memoryMib;
          lines.push(`- **JVM**: OpenJDK ${d.info?.version || "-"} · Uptime ${d.uptimeHours}h · 抓取耗时 ${d.scrapeDurationMs}ms`);
          lines.push(`- **Heap**: Used ${m.heapUsed} / Max ${m.heapMax} MiB (Committed ${m.heapCommitted} MiB) · Old Gen ${m.oldUsed} MiB (GC后 ${m.oldAfterGc} MiB)`);
          lines.push(`- **Non-Heap & Buffers**: Non-Heap ${m.nonheapUsed} MiB (Metaspace ${m.metaspaceUsed} MiB) · Direct ${m.directUsed} MiB · Mapped ${m.mappedUsed} MiB · Process RSS ${m.rss} MiB`);
          lines.push(`- **OS 内存**: Free ${m.osFree} / Total ${m.osTotal} MiB · Swap ${m.swapTotal} MiB`);
          lines.push(`- **G1GC**: Young ${d.gc.youngCount} 次 (均值 ${d.gc.youngAvgMs}ms, 累计 ${d.gc.youngSumS}s) · Full GC ${d.gc.oldCount} 次`);
          lines.push(`- **线程 & FD**: 当前 ${d.threads.current} (峰值 ${d.threads.peak}, 死锁 ${d.threads.deadlocked}, BLOCKED ${d.threads.states?.BLOCKED ?? 0}) · FD ${d.fds.open}/${d.fds.max} · LoadAvg ${d.cpu.loadAvg}`);
        }
        lines.push("");
      }
    }

    const logsWidgets = widgets.filter((w) => w.kind === "cloudwatch_logs");
    if (logsWidgets.length > 0) {
      lines.push("## 3. CloudWatch Logs 检索结果");
      for (const w of logsWidgets) {
        const d = logsDataMap[w.id];
        lines.push(`### ${w.config?.logGroup || w.title} (${w.config?.mode || "filter"} · 最近 ${w.config?.minutes || 60}m)`);
        if (w.config?.pattern) lines.push(`- 检索条件: \`${w.config.pattern}\``);
        if (!d) {
          lines.push("- 状态: 尚未执行检索");
        } else if (d.error) {
          lines.push(`- 错误: ${d.error}`);
        } else {
          const evs = (d.events || []).slice(0, 20);
          lines.push(`- 命中 ${d.count} 条（此处附带最新 ${evs.length} 条）:`);
          if (evs.length > 0) {
            lines.push("```text");
            for (const ev of evs) {
              const msg = String(ev.message || "").replace(/\s+/g, " ").slice(0, 300);
              lines.push(`[${ev.timestamp || "-"}] ${msg}`);
            }
            lines.push("```");
          }
        }
        lines.push("");
      }
    }

    const apiWidgets = widgets.filter((w) => w.kind === "api_latency");
    if (apiWidgets.length > 0) {
      lines.push("## 4. API 调用与响应耗时统计");
      for (const w of apiWidgets) {
        const d = apiLatencyDataMap[w.id];
        lines.push(`### ${w.config?.logGroup || w.title} (最近 ${w.config?.minutes || 10}m)`);
        if (!d) {
          lines.push("- 状态: 尚未执行统计");
        } else if (d.error) {
          lines.push(`- 错误: ${d.error}`);
        } else {
          const ov = d.overall || {};
          lines.push(`- **总计**: ${ov.totalCalls ?? 0} 次 · 平均 ${ov.avgMs ?? 0} ms · P95 ${ov.p95Ms ?? 0} ms · 最大 ${ov.maxMs ?? 0} ms`);
          if ((d.byApi || []).length > 0) {
            lines.push("| API | 次数 | 均值 | P95 | 最小/最大 | 来源 IP |");
            lines.push("| :--- | :---: | :---: | :---: | :---: | :--- |");
            for (const r of d.byApi) {
              lines.push(`| \`${r.method} ${r.path}\` | ${r.count} | ${r.avgMs} ms | ${r.p95Ms} ms | ${r.minMs}/${r.maxMs} ms | ${(r.ips || []).join(", ")} |`);
            }
          }
        }
        lines.push("");
      }
    }

    const lambdaWidgets = widgets.filter((w) => w.kind === "lambda_overview");
    if (lambdaWidgets.length > 0) {
      lines.push("## 5. Lambda 全景监控汇总");
      for (const w of lambdaWidgets) {
        const d = lambdaDataMap[w.id];
        lines.push(`### ${w.config?.logGroupPrefix || "/aws/lambda/"}* (最近 ${w.config?.minutes || 60}m)`);
        if (!d) {
          lines.push("- 状态: 尚未执行扫描");
        } else if (d.error) {
          lines.push(`- 错误: ${d.error}`);
        } else {
          const s = d.summary || {};
          lines.push(`- **汇总**: 扫描 ${d.scannedFunctions} 个函数（活跃 ${s.activeFunctions ?? 0}）· 总调用 ${s.totalInvocations ?? 0}（冷启动 ${s.totalColdStarts ?? 0}）· 异常 ${s.totalErrors ?? 0} · 限流 ${s.totalThrottles ?? 0}`);
          const activeRows = (d.functions || []).filter((f) => f.invocations > 0 || f.errors > 0);
          if (activeRows.length > 0) {
            lines.push("| 函数名 | 状态 | 调用 (冷启动) | 异常/限流 | 均值/P95/最大耗时 | 内存峰值/配额 |");
            lines.push("| :--- | :---: | :---: | :---: | :---: | :---: |");
            for (const f of activeRows) {
              lines.push(`| \`${f.functionName}\` | ${f.status} | ${f.invocations} (${f.coldStarts}) | ${f.errors}/${f.throttles} | ${f.avgMs}/${f.p95Ms}/${f.maxMs} ms | ${f.maxMemoryUsedMb}/${f.memorySizeMb} MB (${f.memoryPct}%) |`);
            }
          }
        }
        lines.push("");
      }
    }

    const rdsIntWidgets = widgets.filter((w) => w.kind === "rds_internal");
    if (rdsIntWidgets.length > 0) {
      lines.push("## 6. RDS 内部状态 (via DBX Connection)");
      for (const w of rdsIntWidgets) {
        const d = rdsInternalDataMap[w.id];
        lines.push(`### ${w.config?.connectionName || w.title}`);
        if (!d) {
          lines.push("- 状态: 尚未执行体检");
        } else if (d.error) {
          lines.push(`- 错误: ${d.error}`);
        } else {
          lines.push(`- **Buffer Pool 命中率**: ${d.hitRatio}% · 物理读盘 ${d.physReads} · 全表扫描读行 ${d.fullScanRows} · 未使用索引 ${(d.unusedIndexes || []).length} 个`);
        }
        lines.push("");
      }
    }

    lines.push("---");
    lines.push("请基于以上监控指标与日志快照，帮我分析当前系统的运行健康状况、潜在瓶颈和优先优化建议。");
    return lines.join("\n");
  }

  function handleCopyAgentMarkdown() {
    const md = buildAgentMarkdown();
    const kb = (new TextEncoder().encode(md).length / 1024).toFixed(1);
    if (onCopyText) {
      onCopyText(md, `已复制 Agent 分析 Markdown (${kb} KB)`);
    } else if (navigator.clipboard?.writeText) {
      navigator.clipboard.writeText(md).then(() => {
        onNotify?.("success", `已复制 Agent 分析 Markdown (${kb} KB)`);
      });
    }
  }

  function handleRpcError(err) {
    const msg = typeof err === "string" ? err : err?.message || String(err);
    if (msg.includes("AUTH_EXPIRED") || msg.includes("Token") || msg.includes("expired")) {
      authExpiredMsg = msg.replace(/^AUTH_EXPIRED:\s*/, "");
    }
    return msg;
  }

  function genId(prefix) {
    return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
  }

  async function discover() {
    if (!session?.profile || !session?.region) return;
    catalogLoading = true;
    try {
      const res = await invoke("dashboard/monitor/discover", {
        profile: session.profile,
        region: session.region,
      });
      catalog = res || { ecs: [], rds: [], ec2: [], logGroups: [], errors: {} };
      authExpiredMsg = "";
    } catch (err) {
      onNotify?.("error", `资源扫描失败: ${handleRpcError(err)}`);
    } finally {
      catalogLoading = false;
    }
  }

  async function loadBoard() {
    if (!session?.profile) return;
    try {
      const res = await invoke("dashboard/monitor/board/get", {
        profile: session.profile,
      });
      const board = res?.board || {};
      hours = board.hours || 24;
      rangeMinutes = hours * 60;
      widgets = Array.isArray(board.widgets) ? board.widgets : [];
      if (widgets.length > 0) {
        await refreshAllWidgets();
      }
    } catch (err) {
      onNotify?.("error", `加载监控画布失败: ${handleRpcError(err)}`);
    }
  }

  async function saveBoard(silent = false) {
    if (!session?.profile) return;
    saving = true;
    try {
      await invoke("dashboard/monitor/board/save", {
        profile: session.profile,
        board: {
          region: session.region,
          hours,
          widgets,
        },
      });
      if (!silent) {
        onNotify?.("success", `已保存 ${session.profile} 的监控画布布局`);
      }
    } catch (err) {
      onNotify?.("error", `保存布局失败: ${handleRpcError(err)}`);
    } finally {
      saving = false;
    }
  }

  async function fetchMetricWidgets(targetWidgets) {
    const metricWidgets = targetWidgets.filter((w) => w.kind === "cloudwatch_metric");
    if (!metricWidgets.length) return;
    for (const w of metricWidgets) {
      loadingMap = { ...loadingMap, [w.id]: true };
    }
    try {
      const isAbs = timeMode === "absolute" && rangeStartTime && rangeEndTime;
      const res = await invoke("dashboard/monitor/metrics", {
        profile: session.profile,
        region: session.region,
        hours: Math.max(1, Math.round(rangeMinutes / 60)),
        startTime: isAbs ? rangeStartTime : undefined,
        endTime: isAbs ? rangeEndTime : undefined,
        queries: metricWidgets.map((w) => ({
          id: w.id,
          namespace: w.config.namespace,
          metricName: w.config.metricName,
          dimensions: w.config.dimensions || {},
          scale: w.config.scale ?? 1,
          unit: w.config.unit || "",
        })),
      });
      const map = res?.results || {};
      metricDataMap = { ...metricDataMap, ...map };
      authExpiredMsg = "";
    } catch (err) {
      onNotify?.("error", `拉取 CloudWatch 指标失败: ${handleRpcError(err)}`);
    } finally {
      const next = { ...loadingMap };
      for (const w of metricWidgets) delete next[w.id];
      loadingMap = next;
    }
  }

  async function fetchJvmWidget(w) {
    const url = w.config?.url;
    if (!url) return;
    loadingMap = { ...loadingMap, [w.id]: true };
    try {
      const res = await invoke("dashboard/monitor/jvm", {
        profile: session.profile,
        url,
      });
      jvmDataMap = { ...jvmDataMap, [w.id]: res };
    } catch (err) {
      jvmDataMap = {
        ...jvmDataMap,
        [w.id]: { available: false, url, error: handleRpcError(err) },
      };
    } finally {
      const next = { ...loadingMap };
      delete next[w.id];
      loadingMap = next;
    }
  }

  async function runLogsWidget(w) {
    if (!w.config?.logGroup) return;
    loadingMap = { ...loadingMap, [w.id]: true };
    try {
      const res = await invoke("dashboard/monitor/logs", {
        profile: session.profile,
        region: session.region,
        logGroup: w.config.logGroup,
        mode: w.config.mode || "filter",
        pattern: w.config.pattern || "",
        minutes: w.config.minutes || 60,
        startTime: w.config.timeMode === "absolute" ? w.config.startTime : undefined,
        endTime: w.config.timeMode === "absolute" ? w.config.endTime : undefined,
        limit: w.config.limit || 50,
      });
      logsDataMap = { ...logsDataMap, [w.id]: res };
      authExpiredMsg = "";
    } catch (err) {
      logsDataMap = { ...logsDataMap, [w.id]: { error: handleRpcError(err) } };
    } finally {
      const next = { ...loadingMap };
      delete next[w.id];
      loadingMap = next;
    }
  }

  async function runApiLatencyWidget(w) {
    if (!w.config?.logGroup) return;
    loadingMap = { ...loadingMap, [w.id]: true };
    try {
      const res = await invoke("dashboard/monitor/api-logs", {
        profile: session.profile,
        region: session.region,
        logGroup: w.config.logGroup,
        minutes: w.config.minutes || 10,
        startTime: w.config.timeMode === "absolute" ? w.config.startTime : undefined,
        endTime: w.config.timeMode === "absolute" ? w.config.endTime : undefined,
        pathFilter: w.config.pathFilter || "",
        excludeHealthCheck: Boolean(w.config.excludeHealthCheck),
      });
      apiLatencyDataMap = { ...apiLatencyDataMap, [w.id]: res };
      authExpiredMsg = "";
    } catch (err) {
      apiLatencyDataMap = { ...apiLatencyDataMap, [w.id]: { error: handleRpcError(err) } };
    } finally {
      const next = { ...loadingMap };
      delete next[w.id];
      loadingMap = next;
    }
  }

  async function runLambdaOverviewWidget(w) {
    loadingMap = { ...loadingMap, [w.id]: true };
    try {
      const res = await invoke("dashboard/monitor/lambda-overview", {
        profile: session.profile,
        region: session.region,
        minutes: w.config?.minutes || 60,
        startTime: w.config?.timeMode === "absolute" ? w.config.startTime : undefined,
        endTime: w.config?.timeMode === "absolute" ? w.config.endTime : undefined,
        nameFilter: w.config?.nameFilter || "",
        logGroupPrefix: w.config?.logGroupPrefix || "/aws/lambda/",
      });
      lambdaDataMap = { ...lambdaDataMap, [w.id]: res };
      authExpiredMsg = "";
    } catch (err) {
      lambdaDataMap = { ...lambdaDataMap, [w.id]: { error: handleRpcError(err) } };
    } finally {
      const next = { ...loadingMap };
      delete next[w.id];
      loadingMap = next;
    }
  }

  async function refreshAllWidgets() {
    await fetchMetricWidgets(widgets);
    for (const w of widgets) {
      if (w.kind === "jvm_prometheus" && w.config?.url) {
        fetchJvmWidget(w);
      } else if (w.kind === "api_latency" && w.config?.logGroup) {
        runApiLatencyWidget(w);
      } else if (w.kind === "lambda_overview") {
        runLambdaOverviewWidget(w);
      }
    }
  }

  function addFromPayload(payload) {
    const created = [];
    if (payload.template === "ecs_service" && payload.item) {
      const svc = payload.item;
      const dims = { ClusterName: svc.cluster, ServiceName: svc.serviceName };
      created.push(
        {
          id: genId("ecs-cpu"),
          kind: "cloudwatch_metric",
          title: `ECS · ${svc.serviceName} · CPUUtilization`,
          subtitle: `${svc.cluster}/${svc.serviceName}`,
          colSpan: 6,
          config: {
            namespace: "AWS/ECS",
            metricName: "CPUUtilization",
            dimensions: dims,
            unit: "%",
            scale: 1,
            resourceLabel: `ECS · ${svc.serviceName}`,
          },
        },
        {
          id: genId("ecs-mem"),
          kind: "cloudwatch_metric",
          title: `ECS · ${svc.serviceName} · MemoryUtilization`,
          subtitle: `${svc.cluster}/${svc.serviceName}`,
          colSpan: 6,
          config: {
            namespace: "AWS/ECS",
            metricName: "MemoryUtilization",
            dimensions: dims,
            unit: "%",
            scale: 1,
            resourceLabel: `ECS · ${svc.serviceName}`,
          },
        }
      );
    } else if (payload.template === "rds_instance" && payload.item) {
      const db = payload.item;
      const dims = { DBInstanceIdentifier: db.identifier };
      created.push(
        {
          id: genId("rds-conn"),
          kind: "cloudwatch_metric",
          title: `RDS · ${db.identifier} · DatabaseConnections`,
          subtitle: `${db.instanceClass} · ${db.engine} ${db.engineVersion}`,
          colSpan: 6,
          config: {
            namespace: "AWS/RDS",
            metricName: "DatabaseConnections",
            dimensions: dims,
            unit: "",
            scale: 1,
            resourceLabel: `RDS · ${db.identifier}`,
          },
        },
        {
          id: genId("rds-mem"),
          kind: "cloudwatch_metric",
          title: `RDS · ${db.identifier} · FreeableMemory`,
          subtitle: `${db.instanceClass} · ${db.engine} ${db.engineVersion}`,
          colSpan: 6,
          config: {
            namespace: "AWS/RDS",
            metricName: "FreeableMemory",
            dimensions: dims,
            unit: " MiB",
            scale: 1 / (1024 * 1024),
            resourceLabel: `RDS · ${db.identifier}`,
          },
        }
      );
    } else if (payload.template === "ec2_instance" && payload.item) {
      const inst = payload.item;
      created.push({
        id: genId("ec2-cpu"),
        kind: "cloudwatch_metric",
        title: `EC2 · ${inst.name} · CPUUtilization`,
        subtitle: `${inst.instanceId} (${inst.instanceType})`,
        colSpan: 6,
        config: {
          namespace: "AWS/EC2",
          metricName: "CPUUtilization",
          dimensions: { InstanceId: inst.instanceId },
          unit: "%",
          scale: 1,
          resourceLabel: `EC2 · ${inst.name}`,
        },
      });
    } else if (payload.template === "jvm_prometheus") {
      created.push({
        id: genId("jvm"),
        kind: "jvm_prometheus",
        title: t("jvmTitle"),
        subtitle: "",
        colSpan: 12,
        config: { url: "" },
      });
    } else if (payload.template === "cloudwatch_logs") {
      const lg = payload.logGroup || "";
      created.push({
        id: genId("logs"),
        kind: "cloudwatch_logs",
        title: lg ? `Logs · ${lg}` : t("logsTitle"),
        subtitle: "Filter · 60m",
        colSpan: 12,
        config: {
          logGroup: lg,
          mode: "filter",
          pattern: "",
          minutes: 60,
          limit: 50,
        },
      });
    } else if (payload.template === "api_latency") {
      const detectedEcsLg = (catalog.logGroups || []).find((g) => g.name.startsWith("/ecs/"))?.name || "";
      const lg = payload.logGroup || detectedEcsLg;
      const w = {
        id: genId("api"),
        kind: "api_latency",
        title: lg ? `${t("apiLatencyTitle")} · ${lg}` : t("apiLatencyTitle"),
        subtitle: lg ? "10m" : "",
        colSpan: 12,
        config: {
          logGroup: lg,
          minutes: 10,
          pathFilter: "",
          excludeHealthCheck: false,
        },
      };
      created.push(w);
    } else if (payload.template === "lambda_overview") {
      created.push({
        id: genId("lambda"),
        kind: "lambda_overview",
        title: t("lambdaTitle"),
        subtitle: "/aws/lambda/* · 60m",
        colSpan: 12,
        config: {
          minutes: 60,
          nameFilter: "",
          logGroupPrefix: "/aws/lambda/",
          onlyActive: false,
        },
      });
    } else if (payload.template === "rds_internal") {
      created.push({
        id: genId("rdsint"),
        kind: "rds_internal",
        title: t("rdsIntTitle"),
        subtitle: "",
        colSpan: 12,
        config: {
          connectionId: "",
          connectionName: "",
        },
      });
    }

    if (!created.length) return;
    widgets = [...widgets, ...created];
    fetchMetricWidgets(created);
    for (const w of created) {
      if (w.kind === "api_latency" && w.config?.logGroup) runApiLatencyWidget(w);
      if (w.kind === "lambda_overview") runLambdaOverviewWidget(w);
    }
    saveBoard(true);
  }

  function handleCanvasDrop(event) {
    event.preventDefault();
    dragOverCanvas = false;
    const raw = event.dataTransfer.getData("application/x-yobuzo-widget");
    if (raw) {
      try {
        addFromPayload(JSON.parse(raw));
      } catch {
        // ignore invalid drag data
      }
    }
  }

  function handleWidgetDragStart(id, event) {
    draggingWidgetId = id;
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", id);
  }

  function handleWidgetDrop(targetId, event) {
    event.preventDefault();
    const rawNew = event.dataTransfer.getData("application/x-yobuzo-widget");
    if (rawNew) {
      dragOverCanvas = false;
      try {
        addFromPayload(JSON.parse(rawNew));
      } catch {}
      return;
    }
    if (!draggingWidgetId || draggingWidgetId === targetId) return;
    const fromIdx = widgets.findIndex((w) => w.id === draggingWidgetId);
    const toIdx = widgets.findIndex((w) => w.id === targetId);
    if (fromIdx < 0 || toIdx < 0) return;
    const copy = [...widgets];
    const [moved] = copy.splice(fromIdx, 1);
    copy.splice(toIdx, 0, moved);
    widgets = copy;
    draggingWidgetId = "";
    saveBoard(true);
  }

  function updateWidget(updated) {
    widgets = widgets.map((w) => (w.id === updated.id ? updated : w));
    if (updated.kind === "cloudwatch_metric") {
      fetchMetricWidgets([updated]);
    } else if (updated.kind === "jvm_prometheus") {
      fetchJvmWidget(updated);
    }
    saveBoard(true);
  }

  function toggleWidth(id) {
    widgets = widgets.map((w) => {
      if (w.id !== id) return w;
      const cur = w.colSpan || 6;
      const next = cur >= 12 ? 6 : cur <= 4 ? 12 : 4;
      return { ...w, colSpan: next };
    });
    saveBoard(true);
  }

  function applyGridColumns(span) {
    widgets = widgets.map((w) => ({ ...w, colSpan: span }));
    saveBoard(true);
  }

  function removeWidget(id) {
    widgets = widgets.filter((w) => w.id !== id);
    saveBoard(true);
  }

  $effect(() => {
    const key = session?.profile && session?.region ? `${session.profile}::${session.region}` : "";
    if (key && key !== loadedSessionKey) {
      loadedSessionKey = key;
      authExpiredMsg = "";
      metricDataMap = {};
      jvmDataMap = {};
      logsDataMap = {};
      discover();
      loadBoard();
    }
  });
</script>

<div class="mon-page" class:is-prod-page={isProdSession}>
  {#if isProdSession}
    <div class="mon-prod-banner" role="alert">
      <span class="badge-prod">{t("prodEnvBadge")}</span>
      <span>{t("prodMonitorBanner")}</span>
    </div>
  {/if}

  <!-- Auth Context & Global Toolbar -->
  <div class="mon-topbar">
    <div class="mon-auth-bar">
      <button type="button" class="btn btn-ghost btn-sm" onclick={onBackToSso}>
        {t("backToSso")}
      </button>
      <div class="mon-auth-badge" class:is-prod={isProdSession} class:is-expired={!isProfileStillValid || Boolean(authExpiredMsg)}>
        <span class="mon-dot"></span>
        <strong>{session.profile}</strong>
        <span>·</span>
        <span>{session.region}</span>
        {#if session.accountId}
          <span>· Account {session.accountId}</span>
        {/if}
        {#if profileStatus?.remainingMinutes != null && profileStatus.status === "valid"}
          <span>· {t("remainingTime", { h: Math.floor(profileStatus.remainingMinutes / 60), m: profileStatus.remainingMinutes % 60 })}</span>
        {/if}
      </div>
    </div>

    <div class="mon-global-controls">
      <TimeRangePicker
        mode={timeMode}
        minutes={rangeMinutes}
        startTime={rangeStartTime}
        endTime={rangeEndTime}
        onChange={(r) => {
          timeMode = r.mode;
          rangeMinutes = r.minutes;
          hours = Math.max(1, Math.round(r.minutes / 60));
          rangeStartTime = r.startTime;
          rangeEndTime = r.endTime;
          if (r.mode === "relative" || (r.startTime && r.endTime && Date.parse(r.endTime) > Date.parse(r.startTime))) {
            fetchMetricWidgets(widgets);
            saveBoard(true);
          }
        }}
      />

      <select class="input mon-ctrl-select" bind:value={tzOffset}>
        <option value={8}>UTC+8</option>
        <option value={9}>UTC+9 (JST)</option>
        <option value={0}>UTC</option>
      </select>

      <label class="mon-check">
        <input type="checkbox" bind:checked={showBand} />
        <span>{t("minMax")}</span>
      </label>

      <button type="button" class="btn btn-ghost btn-sm" onclick={() => applyGridColumns(4)} title={t("gridCols3")} disabled={widgets.length === 0}>
        {t("gridCols3")}
      </button>
      <button type="button" class="btn btn-ghost btn-sm" onclick={() => applyGridColumns(6)} title={t("gridCols2")} disabled={widgets.length === 0}>
        {t("gridCols2")}
      </button>
      <button type="button" class="btn btn-ghost btn-sm" onclick={refreshAllWidgets}>
        {t("refreshAll")}
      </button>
      <button type="button" class="btn btn-ghost btn-sm" onclick={handleCopyAgentMarkdown} disabled={widgets.length === 0}>
        {t("copyAgentMd")}
      </button>
      <button type="button" class="btn btn-primary btn-sm" onclick={() => saveBoard(false)} disabled={saving}>
        {saving ? t("saving") : t("saveBoard")}
      </button>
    </div>
  </div>

  <!-- Fetch Progress & Capacity Bar -->
  <div class="mon-status-strip">
    <div class="mon-status-left">
      <span class="mon-ro-badge" title={t("readonlyTooltip")}>{t("readonlyBadge")}</span>
      {#if loadingCount > 0}
        <span class="mon-progress-text">
          {t("fetchingProgress", { loading: loadingCount, totalPart: totalWidgets ? t("totalWidgetsPart", { total: totalWidgets }) : "" })}
        </span>
      {:else}
        <span class="mon-progress-text">
          {t("readySummary", { total: totalWidgets, metrics: loadedMetricCount, jvm: loadedJvmCount, logs: loadedLogEventCount })}
        </span>
      {/if}
    </div>
    <div class="mon-status-right">
      <span class="mon-cap-pill" class:is-warn={capacityWarn}>
        {t("dataCapacity", { kb: totalPayloadKb, warn: capacityWarn ? t("capacityLarge") : "" })}
      </span>
    </div>
  </div>
  {#if loadingCount > 0}
    <div class="mon-global-progress"><div class="mon-global-progress-fill"></div></div>
  {/if}

  {#if !isProfileStillValid || authExpiredMsg}
    <div class="mon-auth-blocked">
      <div>
        <strong>{t("authExpiredTitle", { profile: session.profile })}</strong>
        <p>{authExpiredMsg || t("authExpiredFallback")}</p>
      </div>
      <button type="button" class="btn btn-primary btn-sm" onclick={onBackToSso}>
        {t("reauthBtn")}
      </button>
    </div>
  {/if}

  <div class="mon-workspace" class:is-resizing={resizingCatalog}>
    {#if catalogOpen}
      <div class="mon-catalog-drawer" style="width: {catalogWidth}px;">
        <ResourceCatalog
          {catalog}
          loading={catalogLoading}
          onRefresh={discover}
          onAddResource={addFromPayload}
          onCollapse={() => toggleCatalog(false)}
        />
      </div>
      <div
        class="mon-catalog-splitter"
        class:is-active={resizingCatalog}
        role="separator"
        aria-orientation="vertical"
        tabindex="0"
        title={t("catalogResizeHint")}
        onpointerdown={startCatalogResize}
      >
        <span class="mon-splitter-grip"></span>
      </div>
    {:else}
      <button
        type="button"
        class="mon-catalog-tab-collapsed"
        onclick={() => toggleCatalog(true)}
        title={t("catalogExpand")}
        aria-label={t("catalogExpand")}
      >
        <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <line x1="9" y1="4" x2="9" y2="20" />
          <polyline points="13 9 16 12 13 15" />
        </svg>
      </button>
    {/if}

    <div
      class="mon-canvas"
      class:is-drag-over={dragOverCanvas}
      role="region"
      aria-label="监控画布"
      ondragover={(e) => {
        e.preventDefault();
        dragOverCanvas = true;
      }}
      ondragleave={() => (dragOverCanvas = false)}
      ondrop={handleCanvasDrop}
    >
      {#if widgets.length === 0}
        <div class="mon-canvas-empty">
          <div class="mon-empty-title">{t("canvasEmptyTitle")}</div>
          <p>{t("canvasEmptyDesc")}</p>
          <p class="mon-empty-sub">{t("canvasEmptySub", { profile: session.profile, region: session.region })}</p>
        </div>
      {:else}
        <div class="mon-grid">
          {#each widgets as w (w.id)}
            <div
              class="mon-cell"
              class:is-third={(w.colSpan || 6) <= 4}
              style="--col-span: {Math.min(w.colSpan || 6, 12)};"
              draggable="true"
              ondragstart={(e) => handleWidgetDragStart(w.id, e)}
              ondragover={(e) => e.preventDefault()}
              ondrop={(e) => handleWidgetDrop(w.id, e)}
              role="listitem"
            >
              {#if w.kind === "cloudwatch_metric"}
                <MetricChartWidget
                  widget={w}
                  data={metricDataMap[w.id]}
                  loading={Boolean(loadingMap[w.id])}
                  {tzOffset}
                  {showBand}
                  onRefresh={() => fetchMetricWidgets([w])}
                  onUpdateConfig={updateWidget}
                  onToggleWidth={() => toggleWidth(w.id)}
                  onRemove={() => removeWidget(w.id)}
                />
              {:else if w.kind === "jvm_prometheus"}
                <JvmWidget
                  widget={w}
                  data={jvmDataMap[w.id]}
                  loading={Boolean(loadingMap[w.id])}
                  {ssmTunnels}
                  onRefresh={() => fetchJvmWidget(w)}
                  onUpdateConfig={updateWidget}
                  onToggleWidth={() => toggleWidth(w.id)}
                  onRemove={() => removeWidget(w.id)}
                />
              {:else if w.kind === "cloudwatch_logs"}
                <LogsWidget
                  widget={w}
                  data={logsDataMap[w.id]}
                  loading={Boolean(loadingMap[w.id])}
                  logGroups={catalog.logGroups || []}
                  {tzOffset}
                  onRunQuery={runLogsWidget}
                  onUpdateConfig={updateWidget}
                  onToggleWidth={() => toggleWidth(w.id)}
                  onRemove={() => removeWidget(w.id)}
                />
              {:else if w.kind === "api_latency"}
                <ApiLatencyWidget
                  widget={w}
                  data={apiLatencyDataMap[w.id]}
                  loading={Boolean(loadingMap[w.id])}
                  logGroups={catalog.logGroups || []}
                  {tzOffset}
                  onRunQuery={runApiLatencyWidget}
                  onUpdateConfig={updateWidget}
                  onToggleWidth={() => toggleWidth(w.id)}
                  onRemove={() => removeWidget(w.id)}
                />
              {:else if w.kind === "lambda_overview"}
                <LambdaOverviewWidget
                  widget={w}
                  data={lambdaDataMap[w.id]}
                  loading={Boolean(loadingMap[w.id])}
                  onRunQuery={runLambdaOverviewWidget}
                  onUpdateConfig={updateWidget}
                  onToggleWidth={() => toggleWidth(w.id)}
                  onRemove={() => removeWidget(w.id)}
                />
              {:else if w.kind === "rds_internal"}
                <RdsInternalWidget
                  widget={w}
                  data={rdsInternalDataMap[w.id]}
                  loading={Boolean(loadingMap[w.id])}
                  onSetData={(d) => (rdsInternalDataMap = { ...rdsInternalDataMap, [w.id]: d })}
                  onSetLoading={(v) => {
                    if (v) loadingMap = { ...loadingMap, [w.id]: true };
                    else {
                      const next = { ...loadingMap };
                      delete next[w.id];
                      loadingMap = next;
                    }
                  }}
                  onUpdateConfig={updateWidget}
                  onToggleWidth={() => toggleWidth(w.id)}
                  onRemove={() => removeWidget(w.id)}
                />
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .mon-page {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 100%;
    min-height: calc(100vh - 24px);
    min-width: 0;
    color: var(--text);
  }
  .mon-topbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 10px;
    border-radius: 8px;
    background: var(--panel);
    color: var(--text);
    border: 1px solid var(--border);
  }
  .mon-auth-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .mon-auth-badge {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 12px;
    color: var(--text);
    border: 1px solid rgba(16, 185, 129, 0.45);
    background: rgba(16, 185, 129, 0.1);
  }
  .mon-page.is-prod-page .mon-topbar {
    border-color: rgba(239, 68, 68, 0.65);
    border-left: 4px solid var(--err);
  }
  .mon-prod-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 8px;
    background: rgba(239, 68, 68, 0.14);
    border: 1px solid rgba(239, 68, 68, 0.55);
    color: var(--err);
    font-size: 12px;
    font-weight: 600;
  }
  .mon-auth-badge.is-prod {
    border-color: rgba(239, 68, 68, 0.65);
    background: rgba(239, 68, 68, 0.12);
  }
  .mon-auth-badge.is-prod .mon-dot {
    background: var(--err);
  }
  .mon-auth-badge.is-expired {
    border-color: rgba(239, 68, 68, 0.55);
    background: rgba(239, 68, 68, 0.12);
  }
  .mon-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ok);
  }
  .mon-auth-badge.is-expired .mon-dot {
    background: var(--err);
  }
  .mon-global-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .mon-ctrl-select {
    font-size: 12px;
    width: auto;
    padding: 4px 8px;
  }
  .mon-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--text);
    cursor: pointer;
    user-select: none;
  }
  .mon-status-strip {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 4px 10px;
    border-radius: 6px;
    background: var(--panel);
    border: 1px solid var(--border);
    font-size: 11.5px;
  }
  .mon-status-left, .mon-status-right {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .mon-ro-badge {
    padding: 1px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    color: var(--ok);
    background: rgba(16, 185, 129, 0.12);
    border: 1px solid rgba(16, 185, 129, 0.35);
  }
  .mon-progress-text {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .mon-cap-pill {
    padding: 1px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    color: var(--muted);
    background: var(--card);
    border: 1px solid var(--border);
  }
  .mon-cap-pill.is-warn {
    color: var(--warn);
    border-color: var(--warn);
  }
  .mon-global-progress {
    height: 2px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--border) 55%, transparent);
    overflow: hidden;
  }
  .mon-global-progress-fill {
    height: 100%;
    width: 32%;
    border-radius: 999px;
    background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--accent) 55%, transparent), transparent);
    animation: monGlobalSlide 2.2s linear infinite;
  }
  @keyframes monGlobalSlide {
    from { transform: translateX(-100%); }
    to { transform: translateX(350%); }
  }
  .mon-auth-blocked {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 14px;
    border-radius: 10px;
    border: 1px solid rgba(239, 68, 68, 0.55);
    background: rgba(239, 68, 68, 0.1);
    color: var(--text);
    font-size: 12px;
  }
  .mon-auth-blocked p {
    margin: 4px 0 0;
    color: var(--muted);
  }
  .mon-workspace {
    display: flex;
    align-items: stretch;
    gap: 0;
    flex: 1;
    min-height: calc(100vh - 115px);
  }
  .mon-workspace.is-resizing {
    user-select: none;
    cursor: col-resize;
  }
  .mon-catalog-drawer {
    flex-shrink: 0;
    min-width: 180px;
    max-width: 520px;
  }
  .mon-catalog-splitter {
    width: 10px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: col-resize;
    position: relative;
  }
  .mon-splitter-grip {
    width: 3px;
    height: 44px;
    border-radius: 999px;
    background: var(--border);
    transition: background 0.12s ease, height 0.12s ease;
  }
  .mon-catalog-splitter:hover .mon-splitter-grip,
  .mon-catalog-splitter.is-active .mon-splitter-grip {
    background: var(--accent);
    height: 72px;
  }
  .mon-catalog-tab-collapsed {
    width: 26px;
    flex-shrink: 0;
    margin-right: 8px;
    align-self: flex-start;
    position: sticky;
    top: 10px;
    height: 44px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--panel);
    color: var(--muted);
    cursor: pointer;
    padding: 0;
  }
  .mon-catalog-tab-collapsed:hover {
    color: var(--text);
    border-color: var(--accent);
  }
  @media (max-width: 760px) {
    .mon-workspace {
      flex-direction: column;
      gap: 10px;
    }
    .mon-catalog-drawer {
      width: 100% !important;
      max-width: none;
    }
    .mon-catalog-splitter {
      display: none;
    }
  }
  .mon-canvas {
    flex: 1;
    min-height: calc(100vh - 120px);
    border-radius: 10px;
    border: 2px dashed transparent;
    transition: border-color 0.15s, background 0.15s;
    min-width: 0;
  }
  .mon-canvas.is-drag-over {
    border-color: var(--accent);
    background: rgba(59, 130, 246, 0.08);
  }
  .mon-canvas-empty {
    padding: 56px 24px;
    text-align: center;
    border-radius: 10px;
    border: 1px dashed var(--border);
    background: var(--panel);
    font-size: 13px;
    color: var(--muted);
  }
  .mon-empty-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--text);
    margin-bottom: 6px;
  }
  .mon-empty-sub {
    font-size: 12px;
    margin-top: 8px;
  }
  .mon-grid {
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    gap: 12px;
  }
  .mon-cell {
    min-width: 0;
    grid-column: span var(--col-span, 6);
  }
  @media (max-width: 1279px) {
    .mon-cell.is-third {
      grid-column: span 6;
    }
  }
  @media (max-width: 900px) {
    .mon-grid {
      grid-template-columns: 1fr;
    }
    .mon-cell,
    .mon-cell.is-third {
      grid-column: span 1 !important;
    }
  }
</style>
