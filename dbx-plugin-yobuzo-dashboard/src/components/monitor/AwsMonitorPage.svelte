<script>
  import { onDestroy } from "svelte";
  import { t } from "../../lib/i18n.svelte.js";
  import { isProdEnv } from "../../lib/env.js";
  import { createApiCatalogMatcher, defaultLookupApiMeta } from "../../lib/apiCatalog.js";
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
    apiCatalogRoutes = null,
    invoke,
    onBackToSso,
    onCopyText,
    onNotify,
  } = $props();

  let catalog = $state({ ecs: [], rds: [], ec2: [], logGroups: [], errors: {} });
  let lookupApiMeta = $state(defaultLookupApiMeta);

  $effect(() => {
    if (Array.isArray(apiCatalogRoutes) && apiCatalogRoutes.length > 0) {
      lookupApiMeta = createApiCatalogMatcher(apiCatalogRoutes);
    }
  });
  let catalogLoading = $state(false);
  let widgets = $state([]);
  let resizingWidgetId = $state("");
  let resizingLabel = $state("");
  let gridEl = $state(null);

  const SPAN_PRESETS = [60, 30, 20, 15, 12, 10];

  function normalizeSpan(raw) {
    const n = Number(raw);
    if (!Number.isFinite(n) || n <= 0) return 30;
    // Migrate legacy 12-column spans (1..12) seamlessly to 60-column grid
    if (n <= 12) return n * 5;
    return Math.min(60, Math.max(10, Math.round(n)));
  }

  function spanLabel(span) {
    const s = normalizeSpan(span);
    if (s === 60) return "1/1";
    if (s === 30) return "1/2";
    if (s === 20) return "1/3";
    if (s === 15) return "1/4";
    if (s === 12) return "1/5";
    if (s === 10) return "1/6";
    return `${Math.round((s / 60) * 100)}%`;
  }

  function snapToGridSpan(rawSpan) {
    const clamped = Math.min(60, Math.max(10, rawSpan));
    for (const preset of SPAN_PRESETS) {
      if (Math.abs(clamped - preset) <= 2.2) return preset;
    }
    return Math.min(60, Math.max(10, Math.round(clamped / 5) * 5));
  }

  function startWidgetResize(widget, event) {
    event.preventDefault();
    event.stopPropagation();
    if (!gridEl) return;
    const gridWidth = gridEl.getBoundingClientRect().width;
    if (gridWidth <= 0) return;
    const startX = event.clientX;
    const startSpan = normalizeSpan(widget.colSpan);
    resizingWidgetId = widget.id;
    resizingLabel = `${spanLabel(startSpan)} (${Math.round((startSpan / 60) * 100)}%)`;

    const onMove = (e) => {
      const dx = e.clientX - startX;
      const deltaCols = (dx / gridWidth) * 60;
      const nextSpan = snapToGridSpan(startSpan + deltaCols);
      resizingLabel = `${spanLabel(nextSpan)} (${Math.round((nextSpan / 60) * 100)}%)`;
      widgets = widgets.map((w) => (w.id === widget.id ? { ...w, colSpan: nextSpan } : w));
    };

    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      resizingWidgetId = "";
      resizingLabel = "";
      saveBoard(true);
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  }
  let timeMode = $state("relative");
  let hours = $state(24);
  let rangeMinutes = $state(1440);
  let rangeStartTime = $state("");
  let rangeEndTime = $state("");
  let tzOffset = $state(8);
  let showBand = $state(true);
  let autoRefreshMin = $state(5);
  let rdsAutoRefreshTick = $state(0);
  let lastAutoRefreshAt = $state("");
  let saving = $state(false);

  function autoRefreshStorageKey(profile) {
    return `yobuzo_mon_autorefresh_${profile || "default"}`;
  }

  function loadAutoRefreshPref(profile) {
    try {
      const raw = localStorage.getItem(autoRefreshStorageKey(profile));
      if (raw !== null) {
        const n = Number(raw);
        if ([0, 1, 3, 5, 10, 30].includes(n)) {
          autoRefreshMin = n;
          return;
        }
      }
    } catch {
      // ignore storage errors
    }
    autoRefreshMin = 5;
  }

  function handleAutoRefreshChange(e) {
    const n = Number(e.currentTarget.value);
    autoRefreshMin = [0, 1, 3, 5, 10, 30].includes(n) ? n : 5;
    try {
      localStorage.setItem(autoRefreshStorageKey(session?.profile), String(autoRefreshMin));
    } catch {
      // ignore storage errors
    }
  }

  function refreshNonLogWidgets() {
    if (!session?.profile || !isProfileStillValid || authExpiredMsg) return;
    if (!widgets.length) return;
    const metricTargets = widgets.filter(
      (w) => w.kind === "cloudwatch_metric" && !loadingMap[w.id]
    );
    if (metricTargets.length > 0) {
      fetchMetricWidgets(metricTargets);
    }
    for (const w of widgets) {
      if (w.kind === "jvm_prometheus" && w.config?.url && !loadingMap[w.id]) {
        fetchJvmWidget(w);
      }
    }
    if (widgets.some((w) => w.kind === "rds_internal" && w.config?.connectionId && !loadingMap[w.id])) {
      rdsAutoRefreshTick += 1;
    }
    lastAutoRefreshAt = new Date().toLocaleTimeString([], { hour12: false });
  }

  $effect(() => {
    const mins = autoRefreshMin;
    const prof = session?.profile;
    if (!prof || mins <= 0) return;
    const timer = setInterval(() => {
      refreshNonLogWidgets();
    }, mins * 60_000);
    return () => clearInterval(timer);
  });
  let dragOverCanvas = $state(false);
  let draggingWidgetId = $state("");
  let dragOverWidgetId = $state("");
  let dragOverSide = $state(""); // "before" | "after" | ""
  let dragActive = $state(false);
  let dragGhostX = $state(0);
  let dragGhostY = $state(0);
  let dragGhostTitle = $state("");
  let dragStartX = 0;
  let dragStartY = 0;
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
    cleanupWidgetDragListeners();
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
    const cleanCell = (v) => String(v ?? "-").replace(/\|/g, "\\|").replace(/\s+/g, " ").trim() || "-";
    const fmtRange = (cfg, fallbackMin) => {
      if (cfg?.timeMode === "absolute" && cfg?.startTime && cfg?.endTime) {
        return `${cfg.startTime} ~ ${cfg.endTime}`;
      }
      return `最近 ${cfg?.minutes || fallbackMin}m`;
    };

    const lines = [];
    lines.push(`# AWS 监控快照（供 Agent 分析）`);
    lines.push("");
    lines.push(`- **Profile**: \`${session.profile}\`（只读查询模式）`);
    lines.push(`- **Region**: \`${session.region}\`${session.accountId ? ` · **Account**: \`${session.accountId}\`` : ""}`);
    lines.push(`- **时间窗口**: 最近 ${hours}h (UTC${tzOffset >= 0 ? `+${tzOffset}` : tzOffset}) · **导出时间**: ${new Date().toISOString()}`);
    lines.push(`- **Widget 数量**: ${widgets.length}`);
    lines.push("");

    const metricWidgets = widgets.filter((w) => w.kind === "cloudwatch_metric");
    if (metricWidgets.length > 0) {
      lines.push("## 1. CloudWatch 指标汇总");
      lines.push("| 组件 | Namespace / Metric | 平均值 | 最新值 | 最小值 | 最大值 | 采样点 | 峰值时间 |");
      lines.push("| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: |");
      for (const w of metricWidgets) {
        const d = metricDataMap[w.id];
        const unit = w.config?.unit ?? d?.unit ?? "";
        const label = w.subtitle ? `${w.title} (${w.subtitle})` : w.title;
        if (!d) {
          lines.push(`| ${cleanCell(label)} | \`${w.config?.namespace} / ${w.config?.metricName}\` | - | - | - | - | 未拉取 | - |`);
        } else if (d.ok === false) {
          lines.push(`| ${cleanCell(label)} | \`${w.config?.namespace} / ${w.config?.metricName}\` | 错误 | ${cleanCell(d.error || "失败")} | - | - | 0 | - |`);
        } else if (d.summary) {
          const s = d.summary;
          let peakTs = "-";
          if (Array.isArray(d.points) && d.points.length > 0) {
            const peakPt = d.points.reduce((best, p) => (p.max > best.max ? p : best), d.points[0]);
            peakTs = peakPt.ts || "-";
          }
          lines.push(`| ${cleanCell(label)} | \`${w.config?.namespace} / ${w.config?.metricName}\` | ${s.avg}${unit} | ${s.latest}${unit} | ${s.min}${unit} | ${s.max}${unit} | ${d.count} | ${peakTs} |`);
        } else {
          lines.push(`| ${cleanCell(label)} | \`${w.config?.namespace} / ${w.config?.metricName}\` | 无数据 | - | - | - | 0 | - |`);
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
          const heapPct = m.heapMax > 0 ? ((m.heapUsed / m.heapMax) * 100).toFixed(1) : "0.0";
          const osFreePct = m.osTotal > 0 ? ((m.osFree / m.osTotal) * 100).toFixed(1) : "0.0";
          lines.push(`- **JVM**: OpenJDK ${d.info?.version || "-"} · Uptime ${d.uptimeHours}h · 抓取耗时 ${d.scrapeDurationMs}ms`);
          lines.push(`- **Heap**: Used ${m.heapUsed} / Max ${m.heapMax} MiB (${heapPct}%, Committed ${m.heapCommitted} MiB) · Old Gen ${m.oldUsed} / ${m.oldMax} MiB (GC后 ${m.oldAfterGc} MiB)`);
          lines.push(`- **Non-Heap & Buffers**: Non-Heap ${m.nonheapUsed} MiB (Metaspace ${m.metaspaceUsed} / ${m.metaspaceCommitted} MiB) · Direct ${m.directUsed} MiB · Mapped ${m.mappedUsed} MiB · Process RSS ${m.rss} MiB`);
          lines.push(`- **OS 内存**: Free ${m.osFree} / Total ${m.osTotal} MiB (${osFreePct}%) · Swap ${m.swapTotal} MiB`);
          lines.push(`- **G1GC**: Young ${d.gc.youngCount} 次 (均值 ${d.gc.youngAvgMs}ms, 累计 ${d.gc.youngSumS}s) · Full GC ${d.gc.oldCount} 次`);
          lines.push(`- **线程 & FD**: 当前 ${d.threads.current} (峰值 ${d.threads.peak}, 死锁 ${d.threads.deadlocked}, RUNNABLE ${d.threads.states?.RUNNABLE ?? 0}, BLOCKED ${d.threads.states?.BLOCKED ?? 0}) · FD ${d.fds.open}/${d.fds.max} · LoadAvg ${d.cpu.loadAvg}`);
        }
        lines.push("");
      }
    }

    const logsWidgets = widgets.filter((w) => w.kind === "cloudwatch_logs");
    if (logsWidgets.length > 0) {
      lines.push("## 3. CloudWatch Logs 检索结果");
      for (const w of logsWidgets) {
        const d = logsDataMap[w.id];
        lines.push(`### ${w.config?.logGroup || w.title} (${w.config?.mode || "filter"} · ${fmtRange(w.config, 60)})`);
        if (w.config?.pattern) lines.push(`- 检索条件: \`${w.config.pattern}\``);
        if (!d) {
          lines.push("- 状态: 尚未执行检索");
        } else if (d.error) {
          lines.push(`- 错误: ${d.error}`);
        } else {
          const evs = (d.events || []).slice(0, 20);
          lines.push(`- 状态: ${d.status || "-"} · 命中 ${d.count} 条（此处附带最新 ${evs.length} 条）:`);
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
        const filterNotes = [];
        if (w.config?.pathFilter) filterNotes.push(`路径过滤 \`${w.config.pathFilter}\``);
        if (w.config?.excludeHealthCheck) filterNotes.push("已排除健康检查");
        if (w.config?.onlyMyIp) filterNotes.push("仅看本机公网 IP");
        lines.push(`### ${w.config?.logGroup || w.title} (${fmtRange(w.config, 10)})`);
        if (filterNotes.length > 0) lines.push(`- 过滤条件: ${filterNotes.join(" · ")}`);
        if (!d) {
          lines.push("- 状态: 尚未执行统计");
        } else if (d.error) {
          lines.push(`- 错误: ${d.error}`);
        } else {
          const ov = d.overall || {};
          const uniqueIps = ov.uniqueIps ?? d.ipCatalog?.length ?? 0;
          lines.push(`- **总计**: ${ov.totalCalls ?? 0} 次 · 平均 ${ov.avgMs ?? 0} ms · P95 ${ov.p95Ms ?? 0} ms · 最小/最大 ${ov.minMs ?? 0}/${ov.maxMs ?? 0} ms · 唯一来源 IP ${uniqueIps}`);
          if ((d.byApi || []).length > 0) {
            lines.push("| API | 概要 | 次数 | 均值 | P95 | 最小/最大 | 来源 IP |");
            lines.push("| :--- | :--- | :---: | :---: | :---: | :---: | :--- |");
            for (const r of d.byApi) {
              const meta = lookupApiMeta?.(r.method, r.path);
              const summary = meta?.summary ? cleanCell(meta.summary) : "-";
              lines.push(`| \`${r.method} ${r.path}\` | ${summary} | ${r.count} | ${r.avgMs} ms | ${r.p95Ms} ms | ${r.minMs}/${r.maxMs} ms | ${(r.ips || []).join(", ")} |`);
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
        lines.push(`### ${w.config?.logGroupPrefix || "/aws/lambda/"}* (${fmtRange(w.config, 60)})`);
        if (w.config?.nameFilter) lines.push(`- 名称过滤: \`${w.config.nameFilter}\``);
        if (!d) {
          lines.push("- 状态: 尚未执行扫描");
        } else if (d.error) {
          lines.push(`- 错误: ${d.error}`);
        } else {
          const s = d.summary || {};
          lines.push(`- **汇总**: 发现 ${d.totalDiscovered ?? d.scannedFunctions} 个 / 扫描 ${d.scannedFunctions} 个函数（活跃 ${s.activeFunctions ?? 0}）${d.functionsTruncated ? " **[已截断]**" : ""} · 总调用 ${s.totalInvocations ?? 0}（冷启动 ${s.totalColdStarts ?? 0}）· 异常 ${s.totalErrors ?? 0} · 限流 ${s.totalThrottles ?? 0} · 峰值内存占比 ${(s.peakMemoryPct ?? 0).toFixed(1)}%`);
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
          if (d.queriedAt) lines.push(`- **采集时间**: ${d.queriedAt}`);
          lines.push(`- **Buffer Pool**: 命中率 **${d.hitRatio}%** · 请求 ${d.readRequests ?? 0} · 物理读盘 ${d.physReads ?? 0} · 脏页 ${d.dirtyPages ?? 0} · WaitFree ${d.bufferWaitFree ?? 0}`);
          lines.push(`- **扫描 & 临时表**: 全表扫描读行 ${d.fullScanRows ?? 0} · 索引键读 ${d.indexKeyReads ?? 0} · 磁盘临时表 ${d.tmpDiskTables ?? 0}`);
          lines.push(`- **连接 & 行锁**: Threads Connected ${d.threadsConnected ?? 0} / Running ${d.threadsRunning ?? 0} · 行锁等待 ${d.rowLockWaits ?? 0} 次 (均耗时 ${d.rowLockAvgMs ?? 0} ms)`);
          if (d.sysNote) lines.push(`- **提示**: ${d.sysNote}`);

          const fullScans = d.fullScans || [];
          if (fullScans.length > 0) {
            lines.push(`#### 全表扫描 SQL (${fullScans.length})`);
            lines.push("| DB | Exec | Examined/Sent | SQL |");
            lines.push("| :--- | :---: | :---: | :--- |");
            for (const row of fullScans) {
              lines.push(`| ${cleanCell(row.db)} | ${row.exec_count ?? 0} | ${row.rows_examined_avg ?? 0}/${row.rows_sent_avg ?? 0} | \`${cleanCell(row.query_sample)}\` |`);
            }
          }

          const topSqls = d.topSqls || [];
          if (topSqls.length > 0) {
            lines.push(`#### Top SQL (${topSqls.length})`);
            lines.push("| DB | Exec | Total | Avg | Exam/Sent | TmpDisk | SQL |");
            lines.push("| :--- | :---: | :---: | :---: | :---: | :---: | :--- |");
            for (const row of topSqls) {
              lines.push(`| ${cleanCell(row.db)} | ${row.exec_count ?? 0} | ${cleanCell(row.total_latency)} | ${cleanCell(row.avg_latency)} | ${row.rows_examined_avg ?? 0}/${row.rows_sent_avg ?? 0} | ${row.tmp_disk_tables ?? 0} | \`${cleanCell(row.query_sample)}\` |`);
            }
          }

          const lockWaits = d.lockWaits || [];
          if (lockWaits.length > 0) {
            lines.push(`#### 锁等待 (${lockWaits.length})`);
            lines.push("| Wait PID | Block PID | Age | Waiting SQL | Blocking SQL |");
            lines.push("| :---: | :---: | :---: | :--- | :--- |");
            for (const lw of lockWaits) {
              lines.push(`| ${lw.waiting_pid} | ${lw.blocking_pid} | ${cleanCell(lw.wait_age)} | \`${cleanCell(lw.waiting_query)}\` | \`${cleanCell(lw.blocking_query)}\` |`);
            }
          }

          const activeTrx = d.activeTrx || [];
          if (activeTrx.length > 0) {
            lines.push(`#### 活跃事务 (${activeTrx.length})`);
            lines.push("| PID | State | Duration | RowsLock/Mod | Query |");
            lines.push("| :---: | :---: | :---: | :---: | :--- |");
            for (const trx of activeTrx) {
              lines.push(`| ${trx.pid} | ${cleanCell(trx.trx_state)} | ${trx.duration_sec ?? 0}s | ${trx.trx_rows_locked ?? 0}/${trx.trx_rows_modified ?? 0} | \`${cleanCell(trx.trx_query)}\` |`);
            }
          }

          const largeTables = d.largeTables || [];
          if (largeTables.length > 0) {
            lines.push(`#### 大表与碎片空间 (${largeTables.length})`);
            lines.push("| DB | Table | Engine | Rows | Data (MB) | Index (MB) | Free (MB) |");
            lines.push("| :--- | :--- | :---: | :---: | :---: | :---: | :---: |");
            for (const tbl of largeTables) {
              lines.push(`| ${cleanCell(tbl.db)} | ${cleanCell(tbl.tbl)} | ${cleanCell(tbl.engine)} | ${tbl.approx_rows ?? 0} | ${tbl.data_mb ?? 0} | ${tbl.idx_mb ?? 0} | ${tbl.free_mb ?? 0} |`);
            }
          }

          const unusedIndexes = d.unusedIndexes || [];
          if (unusedIndexes.length > 0) {
            lines.push(`#### 未使用索引 (${unusedIndexes.length})`);
            lines.push("| Schema | Table | Index |");
            lines.push("| :--- | :--- | :--- |");
            for (const ix of unusedIndexes) {
              lines.push(`| ${cleanCell(ix.object_schema)} | ${cleanCell(ix.object_name)} | \`${cleanCell(ix.index_name)}\` |`);
            }
          }

          const redundantIndexes = d.redundantIndexes || [];
          if (redundantIndexes.length > 0) {
            lines.push(`#### 冗余索引 (${redundantIndexes.length})`);
            lines.push("| Schema | Table | Redundant Index (Cols) | Dominant Index (Cols) |");
            lines.push("| :--- | :--- | :--- | :--- |");
            for (const r of redundantIndexes) {
              lines.push(`| ${cleanCell(r.table_schema)} | ${cleanCell(r.table_name)} | \`${cleanCell(r.redundant_index_name)}\` (${cleanCell(r.redundant_index_columns)}) | \`${cleanCell(r.dominant_index_name)}\` (${cleanCell(r.dominant_index_columns)}) |`);
            }
          }

          const processList = d.processList || [];
          if (processList.length > 0) {
            const activeProcs = processList.filter((p) => p.command !== "Sleep");
            const sampleProcs = (activeProcs.length > 0 ? activeProcs : processList).slice(0, 30);
            lines.push(`#### 连接进程 (总 ${processList.length} / 非 Sleep ${activeProcs.length}，附带前 ${sampleProcs.length} 条)`);
            lines.push("| ID | User | Host | DB | Cmd | Time | State | Info |");
            lines.push("| :---: | :--- | :--- | :--- | :---: | :---: | :--- | :--- |");
            for (const p of sampleProcs) {
              lines.push(`| ${p.id} | ${cleanCell(p.user)} | ${cleanCell(p.host)} | ${cleanCell(p.db)} | ${cleanCell(p.command)} | ${p.time_sec ?? 0}s | ${cleanCell(p.state)} | \`${cleanCell(p.info_sample)}\` |`);
            }
          }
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
      const catRes = await invoke("dashboard/monitor/api-catalog");
      if (catRes?.source === "external" && Array.isArray(catRes.routes) && catRes.routes.length > 0) {
        lookupApiMeta = createApiCatalogMatcher(catRes.routes);
      } else {
        lookupApiMeta = defaultLookupApiMeta;
        if (catRes?.error) {
          onNotify?.("warn", catRes.error);
        }
      }
    } catch {
      lookupApiMeta = defaultLookupApiMeta;
    }
    try {
      const res = await invoke("dashboard/monitor/board/get", {
        profile: session.profile,
      });
      const board = res?.board || {};
      hours = board.hours || 24;
      rangeMinutes = hours * 60;
      widgets = (Array.isArray(board.widgets) ? board.widgets : []).map((w) => ({
        ...w,
        colSpan: normalizeSpan(w.colSpan),
      }));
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
          colSpan: 30,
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
          colSpan: 30,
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
          colSpan: 30,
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
          colSpan: 30,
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
        colSpan: 30,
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
        colSpan: 60,
        config: { url: "" },
      });
    } else if (payload.template === "cloudwatch_logs") {
      const lg = payload.logGroup || "";
      created.push({
        id: genId("logs"),
        kind: "cloudwatch_logs",
        title: lg ? `Logs · ${lg}` : t("logsTitle"),
        subtitle: "Filter · 60m",
        colSpan: 60,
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
        colSpan: 60,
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
        colSpan: 60,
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
        colSpan: 60,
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

  function cleanupWidgetDragListeners() {
    window.removeEventListener("pointermove", onWidgetDragMove);
    window.removeEventListener("pointerup", onWidgetDragUp);
    window.removeEventListener("pointercancel", cancelWidgetDrag);
    window.removeEventListener("keydown", onWidgetDragKeydown);
  }

  function resetWidgetDragState() {
    draggingWidgetId = "";
    dragOverWidgetId = "";
    dragOverSide = "";
    dragActive = false;
    dragGhostTitle = "";
  }

  function cancelWidgetDrag() {
    cleanupWidgetDragListeners();
    resetWidgetDragState();
  }

  function onWidgetDragKeydown(event) {
    if (event.key === "Escape") {
      cancelWidgetDrag();
    }
  }

  function handleWidgetHandlePointerDown(widget, event) {
    if (event.button !== 0 || resizingWidgetId) return;
    const handle = event.target?.closest?.(".mon-drag-handle");
    if (!handle) return;
    event.preventDefault();
    event.stopPropagation();
    draggingWidgetId = widget.id;
    dragGhostTitle = widget.title || widget.kind;
    dragStartX = event.clientX;
    dragStartY = event.clientY;
    dragGhostX = event.clientX;
    dragGhostY = event.clientY;
    dragActive = false;
    dragOverWidgetId = "";
    dragOverSide = "";
    window.addEventListener("pointermove", onWidgetDragMove);
    window.addEventListener("pointerup", onWidgetDragUp);
    window.addEventListener("pointercancel", cancelWidgetDrag);
    window.addEventListener("keydown", onWidgetDragKeydown);
  }

  function onWidgetDragMove(event) {
    if (!draggingWidgetId) return;
    const dist = Math.hypot(event.clientX - dragStartX, event.clientY - dragStartY);
    if (!dragActive && dist < 4) return;
    dragActive = true;
    dragGhostX = event.clientX;
    dragGhostY = event.clientY;

    if (!gridEl) return;
    const cells = gridEl.querySelectorAll(".mon-cell[data-widget-id]");
    let hitId = "";
    let hitSide = "";
    for (const cell of cells) {
      const rect = cell.getBoundingClientRect();
      if (
        event.clientX >= rect.left &&
        event.clientX <= rect.right &&
        event.clientY >= rect.top &&
        event.clientY <= rect.bottom
      ) {
        const id = cell.getAttribute("data-widget-id") || "";
        if (id && id !== draggingWidgetId) {
          hitId = id;
          hitSide = event.clientX < rect.left + rect.width / 2 ? "before" : "after";
        }
        break;
      }
    }
    dragOverWidgetId = hitId;
    dragOverSide = hitSide;
  }

  function onWidgetDragUp() {
    cleanupWidgetDragListeners();
    if (
      dragActive &&
      draggingWidgetId &&
      dragOverWidgetId &&
      draggingWidgetId !== dragOverWidgetId
    ) {
      const fromIdx = widgets.findIndex((w) => w.id === draggingWidgetId);
      if (fromIdx >= 0) {
        const copy = [...widgets];
        const [moved] = copy.splice(fromIdx, 1);
        let insertIdx = copy.findIndex((w) => w.id === dragOverWidgetId);
        if (insertIdx >= 0) {
          if (dragOverSide === "after") insertIdx += 1;
          copy.splice(insertIdx, 0, moved);
          widgets = copy;
          saveBoard(true);
        }
      }
    }
    resetWidgetDragState();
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
      const cur = normalizeSpan(w.colSpan);
      const idx = SPAN_PRESETS.indexOf(cur);
      const next = idx >= 0 ? SPAN_PRESETS[(idx + 1) % SPAN_PRESETS.length] : 30;
      return { ...w, colSpan: next };
    });
    saveBoard(true);
  }

  function applyGridColumns(span) {
    const normalized = normalizeSpan(span);
    widgets = widgets.map((w) => ({ ...w, colSpan: normalized }));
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
      loadAutoRefreshPref(session.profile);
      discover();
      loadBoard();
    }
  });
</script>

<div class="mon-page" class:is-prod-page={isProdSession} class:is-reordering={dragActive}>
  <!-- Auth Context & Global Toolbar -->
  <div class="mon-topbar">
    <div class="mon-auth-bar">
      <button type="button" class="btn btn-ghost btn-sm" onclick={onBackToSso}>
        {t("backToSso")}
      </button>
      <div class="mon-auth-badge" class:is-prod={isProdSession} class:is-expired={!isProfileStillValid || Boolean(authExpiredMsg)}>
        <span class="mon-dot"></span>
        {#if isProdSession}
          <span class="badge-prod" title={t("prodMonitorBanner")} aria-label={t("prodMonitorBanner")}>{t("prodEnvBadge")}</span>
        {/if}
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

      <label
        class="mon-autorefresh-wrap"
        class:is-on={autoRefreshMin > 0}
        title={`自动刷新非日志类 Widget（CloudWatch 指标 / JVM / RDS）${lastAutoRefreshAt ? `\n上次自动刷新: ${lastAutoRefreshAt}` : ""}`}
      >
        <span class="mon-ar-dot"></span>
        <select
          class="input mon-ctrl-select mon-ar-select"
          value={autoRefreshMin}
          onchange={handleAutoRefreshChange}
          aria-label="Auto refresh interval for non-log widgets"
        >
          <option value={0}>Auto: Off</option>
          <option value={1}>Auto: 1m</option>
          <option value={3}>Auto: 3m</option>
          <option value={5}>Auto: 5m</option>
          <option value={10}>Auto: 10m</option>
          <option value={30}>Auto: 30m</option>
        </select>
      </label>

      <div class="mon-toolbar-icons">
        <button
          type="button"
          class="btn btn-ghost btn-sm mon-icon-btn"
          onclick={() => applyGridColumns(12)}
          title="5 Cols (1/5)"
          aria-label="5 Cols"
          disabled={widgets.length === 0}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="2" y="4" width="2.6" height="16" rx="0.7" />
            <rect x="6.35" y="4" width="2.6" height="16" rx="0.7" />
            <rect x="10.7" y="4" width="2.6" height="16" rx="0.7" />
            <rect x="15.05" y="4" width="2.6" height="16" rx="0.7" />
            <rect x="19.4" y="4" width="2.6" height="16" rx="0.7" />
          </svg>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-sm mon-icon-btn"
          onclick={() => applyGridColumns(15)}
          title="4 Cols (1/4)"
          aria-label="4 Cols"
          disabled={widgets.length === 0}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="2.5" y="4" width="3.5" height="16" rx="0.8" />
            <rect x="7.7" y="4" width="3.5" height="16" rx="0.8" />
            <rect x="12.9" y="4" width="3.5" height="16" rx="0.8" />
            <rect x="18" y="4" width="3.5" height="16" rx="0.8" />
          </svg>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-sm mon-icon-btn"
          onclick={() => applyGridColumns(20)}
          title={t("gridCols3")}
          aria-label={t("gridCols3")}
          disabled={widgets.length === 0}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="4" width="4.5" height="16" rx="1" />
            <rect x="9.75" y="4" width="4.5" height="16" rx="1" />
            <rect x="16.5" y="4" width="4.5" height="16" rx="1" />
          </svg>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-sm mon-icon-btn"
          onclick={() => applyGridColumns(30)}
          title={t("gridCols2")}
          aria-label={t("gridCols2")}
          disabled={widgets.length === 0}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="4" width="8" height="16" rx="1" />
            <rect x="13" y="4" width="8" height="16" rx="1" />
          </svg>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-sm mon-icon-btn"
          onclick={refreshAllWidgets}
          title={t("refreshAll")}
          aria-label={t("refreshAll")}
        >
          <svg class:mon-spin={loadingCount > 0} viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M21 12a9 9 0 1 1-2.64-6.36" />
            <path d="M21 3v6h-6" />
          </svg>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-sm mon-icon-btn"
          onclick={handleCopyAgentMarkdown}
          title={t("copyAgentMd")}
          aria-label={t("copyAgentMd")}
          disabled={widgets.length === 0}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
            <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
          </svg>
        </button>
        <button
          type="button"
          class="btn btn-primary btn-sm mon-icon-btn"
          onclick={() => saveBoard(false)}
          title={saving ? t("saving") : t("saveBoard")}
          aria-label={saving ? t("saving") : t("saveBoard")}
          disabled={saving}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z" />
            <polyline points="17 21 17 13 7 13 7 21" />
            <polyline points="7 3 7 8 15 8" />
          </svg>
        </button>
      </div>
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
        <div class="mon-grid" bind:this={gridEl}>
          {#each widgets as w (w.id)}
            {@const cellSpan = normalizeSpan(w.colSpan)}
            <div
              class="mon-cell"
              data-widget-id={w.id}
              class:is-third={cellSpan <= 20}
              class:is-compact={cellSpan <= 15}
              class:is-resizing={resizingWidgetId === w.id}
              class:is-dragging={dragActive && draggingWidgetId === w.id}
              class:is-drop-before={dragActive && dragOverWidgetId === w.id && dragOverSide === "before"}
              class:is-drop-after={dragActive && dragOverWidgetId === w.id && dragOverSide === "after"}
              style="--col-span: {cellSpan};"
              onpointerdown={(e) => handleWidgetHandlePointerDown(w, e)}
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
                  {lookupApiMeta}
                  onFetchPublicIp={() => invoke("dashboard/monitor/public-ip")}
                  onQueryLogs={(params) =>
                    invoke("dashboard/monitor/logs", {
                      profile: session.profile,
                      region: session.region,
                      ...params,
                    })
                  }
                  onCopyText={onCopyText}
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
                  {tzOffset}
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
                  autoRefreshTick={rdsAutoRefreshTick}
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
              {#if resizingWidgetId === w.id}
                <div class="mon-resize-badge">{resizingLabel}</div>
              {/if}
              <button
                type="button"
                class="mon-resize-handle"
                title={`拖动调整宽度 (${spanLabel(cellSpan)})`}
                aria-label="Resize widget width"
                onpointerdown={(e) => startWidgetResize(w, e)}
                ondragstart={(e) => e.preventDefault()}
              ></button>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  {#if dragActive && draggingWidgetId}
    <div
      class="mon-drag-ghost"
      style="left: {dragGhostX + 14}px; top: {dragGhostY + 12}px;"
    >
      <span class="mon-drag-ghost-ico">⋮⋮</span>
      <span class="mon-drag-ghost-title">{dragGhostTitle}</span>
    </div>
  {/if}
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
  .mon-autorefresh-wrap {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 0 2px 0 7px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--card);
  }
  .mon-autorefresh-wrap.is-on {
    border-color: color-mix(in srgb, var(--ok) 45%, var(--border));
  }
  .mon-ar-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--muted);
    flex-shrink: 0;
  }
  .mon-autorefresh-wrap.is-on .mon-ar-dot {
    background: var(--ok);
  }
  .mon-ar-select {
    border: none !important;
    background: transparent !important;
    padding: 3px 4px !important;
    font-size: 11.5px;
  }
  .mon-toolbar-icons {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .mon-icon-btn {
    width: 28px;
    height: 28px;
    padding: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .mon-spin {
    animation: monSpin 0.9s linear infinite;
  }
  @keyframes monSpin {
    to {
      transform: rotate(360deg);
    }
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
    grid-template-columns: repeat(60, minmax(0, 1fr));
    gap: 10px;
  }
  .mon-cell {
    position: relative;
    min-width: 0;
    grid-column: span var(--col-span, 30);
  }
  .mon-cell.is-resizing {
    z-index: 20;
    outline: 2px solid var(--accent);
    border-radius: 10px;
  }
  .mon-page.is-reordering,
  .mon-page.is-reordering * {
    user-select: none !important;
    cursor: grabbing !important;
  }
  .mon-cell :global(.mon-drag-handle) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 2px 4px;
    border-radius: 5px;
    cursor: grab;
    transition: background 0.14s ease, color 0.14s ease;
  }
  .mon-cell :global(.mon-drag-handle:hover) {
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--accent) !important;
  }
  .mon-cell.is-dragging {
    opacity: 0.38;
    outline: 2px dashed var(--accent);
    outline-offset: -2px;
    border-radius: 10px;
    transform: scale(0.985);
    transition: opacity 0.12s ease, transform 0.12s ease;
  }
  .mon-cell.is-drop-before,
  .mon-cell.is-drop-after {
    outline: 1.5px solid color-mix(in srgb, var(--accent) 55%, transparent);
    border-radius: 10px;
  }
  .mon-cell.is-drop-before::before,
  .mon-cell.is-drop-after::after {
    content: "";
    position: absolute;
    top: 0;
    bottom: 0;
    width: 4px;
    border-radius: 999px;
    background: var(--accent);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 25%, transparent),
      0 0 12px color-mix(in srgb, var(--accent) 65%, transparent);
    z-index: 30;
    pointer-events: none;
  }
  .mon-cell.is-drop-before::before {
    left: -7px;
  }
  .mon-cell.is-drop-after::after {
    right: -7px;
  }
  .mon-drag-ghost {
    position: fixed;
    z-index: 9999;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 300px;
    padding: 6px 10px;
    border-radius: 8px;
    background: var(--panel-strong, var(--panel));
    border: 1.5px solid var(--accent);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.32);
    color: var(--text);
    font-size: 12px;
    font-weight: 600;
    pointer-events: none;
    white-space: nowrap;
  }
  .mon-drag-ghost-ico {
    color: var(--accent);
    font-size: 13px;
    line-height: 1;
  }
  .mon-drag-ghost-title {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mon-cell.is-compact :global(.mon-widget) {
    padding: 8px;
    gap: 6px;
  }
  .mon-cell.is-compact :global(.mon-widget-title) {
    font-size: 11.5px;
  }
  .mon-cell.is-compact :global(.mon-widget-sub) {
    font-size: 10px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mon-resize-handle {
    position: absolute;
    right: 2px;
    bottom: 2px;
    width: 14px;
    height: 14px;
    padding: 0;
    border: none;
    background: transparent;
    cursor: ew-resize;
    opacity: 0.35;
    border-right: 2px solid var(--muted);
    border-bottom: 2px solid var(--muted);
    border-bottom-right-radius: 6px;
    transition: opacity 0.15s ease, border-color 0.15s ease;
    z-index: 10;
  }
  .mon-cell:hover .mon-resize-handle,
  .mon-cell.is-resizing .mon-resize-handle {
    opacity: 1;
    border-color: var(--accent);
  }
  .mon-resize-badge {
    position: absolute;
    right: 18px;
    bottom: 6px;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-size: 10.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
    z-index: 25;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.25);
  }
  @media (max-width: 1279px) {
    .mon-cell.is-third {
      grid-column: span 30;
    }
  }
  @media (max-width: 900px) {
    .mon-grid {
      grid-template-columns: 1fr;
    }
    .mon-cell,
    .mon-cell.is-third,
    .mon-cell.is-compact {
      grid-column: span 1 !important;
    }
    .mon-resize-handle {
      display: none;
    }
  }
</style>
