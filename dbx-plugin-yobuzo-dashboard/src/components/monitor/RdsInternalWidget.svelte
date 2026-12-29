<script>
  import { onMount } from "svelte";
  import { t } from "../../lib/i18n.svelte.js";
  import AwsServiceIcon from "./AwsServiceIcon.svelte";

  let {
    widget,
    data = null,
    loading = false,
    autoRefreshTick = 0,
    onSetData,
    onSetLoading,
    onUpdateConfig,
    onToggleWidth,
    onRemove,
  } = $props();

  let connections = $state([]);
  let hostSupported = $state(true);
  let draftConnId = $state("");
  let activeTab = $state("fullscan");
  let initialized = $state(false);
  let lastRefreshTick = $state(0);

  $effect(() => {
    if (autoRefreshTick > 0 && autoRefreshTick !== lastRefreshTick) {
      lastRefreshTick = autoRefreshTick;
      if (draftConnId && !loading && hostSupported) {
        runInspect();
      }
    }
  });

  $effect(() => {
    if (!initialized) {
      initialized = true;
      draftConnId = widget.config?.connectionId || "";
    }
  });

  let displayTitle = $derived(
    widget.config?.connectionName
      ? `${t("rdsIntTitle")} · ${widget.config.connectionName}`
      : t("rdsIntTitle")
  );

  let payloadSizeKb = $derived(
    data ? (new TextEncoder().encode(JSON.stringify(data)).length / 1024).toFixed(1) : null
  );

  async function loadHostConnections() {
    const api = typeof window !== "undefined" ? window.dbxPlugin : null;
    if (!api || (typeof api.getConnections !== "function" && typeof api.listConnections !== "function")) {
      hostSupported = false;
      connections = [];
      return;
    }
    try {
      const list =
        typeof api.getConnections === "function"
          ? await api.getConnections()
          : await api.listConnections({ all: true });
      const arr = Array.isArray(list) ? list : list?.connections || [];
      connections = arr.filter((c) => {
        const dt = String(c.databaseType || c.dbType || "").toLowerCase();
        return !dt || dt.includes("mysql") || dt.includes("mariadb") || dt.includes("aurora");
      });
      hostSupported = true;
      if (!draftConnId && connections.length > 0) {
        const connectedOne = connections.find((c) => c.connected || c.status === "connected");
        draftConnId = (connectedOne || connections[0]).id;
      }
    } catch {
      hostSupported = false;
      connections = [];
    }
  }

  onMount(() => {
    loadHostConnections();
  });

  function rowsToObjects(res) {
    const cols = (res?.columns || []).map((c) => c.name || c);
    return (res?.rows || []).map((row) => {
      const obj = {};
      cols.forEach((col, i) => {
        obj[col] = row[i];
      });
      return obj;
    });
  }

  async function runInspect() {
    const api = typeof window !== "undefined" ? window.dbxPlugin : null;
    if (!api || typeof api.queryData !== "function") {
      hostSupported = false;
      onSetData?.({ error: t("rdsIntDevHint") });
      return;
    }
    if (!draftConnId) return;

    const connObj = connections.find((c) => c.id === draftConnId);
    const nextCfg = {
      ...widget,
      title: connObj ? `${t("rdsIntTitle")} · ${connObj.name}` : t("rdsIntTitle"),
      subtitle: connObj ? `${connObj.host || ""}:${connObj.port || 3306}` : draftConnId,
      config: {
        connectionId: draftConnId,
        connectionName: connObj?.name || draftConnId,
      },
    };
    onUpdateConfig?.(nextCfg);
    onSetLoading?.(true);

    try {
      const statusRes = await api.queryData({
        connectionId: draftConnId,
        sql: "SHOW GLOBAL STATUS WHERE Variable_name IN ('Innodb_buffer_pool_read_requests','Innodb_buffer_pool_reads','Handler_read_rnd_next','Handler_read_key','Threads_connected','Threads_running','Innodb_row_lock_waits','Innodb_row_lock_time_avg','Innodb_buffer_pool_pages_dirty','Innodb_buffer_pool_wait_free','Created_tmp_disk_tables')",
        maxRows: 50,
      });

      const statusMap = {};
      for (const r of rowsToObjects(statusRes)) {
        const k = r.Variable_name ?? r.VARIABLE_NAME;
        const v = Number(r.Value ?? r.VALUE ?? 0);
        if (k) statusMap[k] = v;
      }

      const reqs = statusMap.Innodb_buffer_pool_read_requests || 0;
      const reads = statusMap.Innodb_buffer_pool_reads || 0;
      const hitRatio = reqs > 0 ? Math.max(0, ((reqs - reads) / reqs) * 100) : 100;

      let fullScans = [];
      let unusedIndexes = [];
      let topSqls = [];
      let lockWaits = [];
      let activeTrx = [];
      let largeTables = [];
      let redundantIndexes = [];
      let processList = [];
      const notes = [];

      const safeQuery = async (sql, maxRows) => {
        try {
          const res = await api.queryData({ connectionId: draftConnId, sql, maxRows });
          return rowsToObjects(res);
        } catch (e) {
          notes.push(String(e?.message || e));
          return [];
        }
      };

      const [fsRes, uiRes, tsRes, lwRes, trxRes, tblRes, redRes, procRes] = await Promise.all([
        safeQuery(
          "SELECT db, LEFT(query, 180) AS query_sample, exec_count, rows_examined_avg, rows_sent_avg FROM sys.statements_with_full_table_scans WHERE db NOT IN ('mysql','sys','performance_schema','information_schema') ORDER BY exec_count DESC LIMIT 15",
          15
        ),
        safeQuery(
          "SELECT object_schema, object_name, index_name FROM sys.schema_unused_indexes WHERE object_schema NOT IN ('mysql','sys','performance_schema','information_schema') LIMIT 30",
          30
        ),
        safeQuery(
          "SELECT db, LEFT(query, 180) AS query_sample, exec_count, total_latency, avg_latency, rows_examined_avg, rows_sent_avg, tmp_disk_tables FROM sys.statement_analysis WHERE db NOT IN ('mysql','sys','performance_schema','information_schema') ORDER BY exec_count DESC LIMIT 20",
          20
        ),
        safeQuery(
          "SELECT waiting_pid, blocking_pid, wait_age, LEFT(waiting_query, 120) AS waiting_query, LEFT(blocking_query, 120) AS blocking_query FROM sys.innodb_lock_waits LIMIT 20",
          20
        ),
        safeQuery(
          "SELECT trx_id, trx_state, trx_mysql_thread_id AS pid, TIMESTAMPDIFF(SECOND, trx_started, NOW()) AS duration_sec, trx_rows_locked, trx_rows_modified, LEFT(trx_query, 150) AS trx_query FROM information_schema.innodb_trx ORDER BY trx_started ASC LIMIT 20",
          20
        ),
        safeQuery(
          "SELECT TABLE_SCHEMA AS db, TABLE_NAME AS tbl, ENGINE AS engine, TABLE_ROWS AS approx_rows, ROUND(DATA_LENGTH / 1048576, 1) AS data_mb, ROUND(INDEX_LENGTH / 1048576, 1) AS idx_mb, ROUND(DATA_FREE / 1048576, 1) AS free_mb FROM information_schema.TABLES WHERE TABLE_SCHEMA NOT IN ('mysql','sys','performance_schema','information_schema') AND TABLE_TYPE = 'BASE TABLE' ORDER BY (DATA_LENGTH + INDEX_LENGTH) DESC LIMIT 25",
          25
        ),
        safeQuery(
          "SELECT table_schema, table_name, redundant_index_name, redundant_index_columns, dominant_index_name, dominant_index_columns FROM sys.schema_redundant_indexes WHERE table_schema NOT IN ('mysql','sys','performance_schema','information_schema') LIMIT 30",
          30
        ),
        safeQuery(
          "SELECT ID AS id, USER AS user, HOST AS host, DB AS db, COMMAND AS command, TIME AS time_sec, STATE AS state, LEFT(INFO, 180) AS info_sample FROM information_schema.PROCESSLIST ORDER BY (COMMAND != 'Sleep') DESC, TIME DESC LIMIT 100",
          100
        ),
      ]);

      fullScans = fsRes;
      unusedIndexes = uiRes;
      topSqls = tsRes;
      lockWaits = lwRes;
      activeTrx = trxRes;
      largeTables = tblRes;
      redundantIndexes = redRes;
      processList = procRes;

      onSetData?.({
        connectionId: draftConnId,
        connectionName: connObj?.name || draftConnId,
        hitRatio: Number(hitRatio.toFixed(2)),
        physReads: reads,
        readRequests: reqs,
        fullScanRows: statusMap.Handler_read_rnd_next || 0,
        indexKeyReads: statusMap.Handler_read_key || 0,
        threadsConnected: statusMap.Threads_connected || 0,
        threadsRunning: statusMap.Threads_running || 0,
        rowLockWaits: statusMap.Innodb_row_lock_waits || 0,
        rowLockAvgMs: statusMap.Innodb_row_lock_time_avg || 0,
        dirtyPages: statusMap.Innodb_buffer_pool_pages_dirty || 0,
        bufferWaitFree: statusMap.Innodb_buffer_pool_wait_free || 0,
        tmpDiskTables: statusMap.Created_tmp_disk_tables || 0,
        fullScans,
        unusedIndexes,
        topSqls,
        lockWaits,
        activeTrx,
        largeTables,
        redundantIndexes,
        processList,
        sysNote: notes[0] || "",
        queriedAt: new Date().toISOString(),
      });
    } catch (err) {
      onSetData?.({ error: err?.message || String(err) });
    } finally {
      onSetLoading?.(false);
    }
  }
</script>

<div class="mon-widget">
  <div class="mon-widget-head">
    <div class="mon-widget-title-wrap">
      <span class="mon-drag-handle">⋮⋮</span>
      <AwsServiceIcon type="rds" size={18} />
      <div class="min-w-0">
        <div class="mon-widget-title">{displayTitle}</div>
        {#if widget.subtitle}
          <div class="mon-widget-sub">{widget.subtitle}</div>
        {/if}
      </div>
    </div>
    <div class="mon-widget-actions">
      <button type="button" class="btn btn-ghost btn-xs" onclick={onToggleWidth}>
        {(widget.colSpan || 30) === 60 ? "1/1" : (widget.colSpan || 30) === 30 ? "1/2" : (widget.colSpan || 30) === 20 ? "1/3" : (widget.colSpan || 30) === 15 ? "1/4" : (widget.colSpan || 30) === 12 ? "1/5" : (widget.colSpan || 30) === 10 ? "1/6" : `${Math.round(((widget.colSpan || 30) / 60) * 100)}%`}
      </button>
      <button type="button" class="btn btn-ghost btn-xs mon-del" onclick={onRemove}>✕</button>
    </div>
  </div>

  <div class="rds-controls">
    <select class="input rds-conn-select" bind:value={draftConnId} disabled={!hostSupported}>
      <option value="">{t("rdsIntSelectConn")}</option>
      {#each connections as c (c.id)}
        <option value={c.id}>
          {c.name} ({c.databaseType || c.dbType || "db"} · {c.connected || c.status === "connected" ? "●" : "○"})
        </option>
      {/each}
    </select>
    <button type="button" class="btn btn-ghost btn-xs" onclick={loadHostConnections} title={t("rdsIntReloadConns")}>
      {t("rdsIntReloadConns")}
    </button>
    <button
      type="button"
      class="btn btn-primary btn-xs"
      onclick={runInspect}
      disabled={loading || !draftConnId || !hostSupported}
    >
      {loading ? t("rdsIntRunning") : t("rdsIntRunBtn")}
    </button>
  </div>

  {#if !hostSupported}
    <div class="rds-dev-hint">{t("rdsIntDevHint")}</div>
  {/if}

  {#if loading}
    <div class="mon-progress-line"><div class="mon-progress-fill"></div></div>
  {/if}

  {#if data?.error}
    <div class="mon-err-box">{data.error}</div>
  {:else if data}
    <div class="rds-kpis">
      <div class="rds-kpi" class:is-warn={data.hitRatio < 98}>
        <span class="rds-kpi-label">{t("rdsIntHitRatio")}</span>
        <strong class="rds-kpi-val">{data.hitRatio}%</strong>
      </div>
      <div class="rds-kpi" class:is-warn={(data.threadsRunning || 0) >= 16}>
        <span class="rds-kpi-label">{t("rdsIntThreads")}</span>
        <strong class="rds-kpi-val">{data.threadsRunning ?? 0} / {data.threadsConnected ?? 0}</strong>
      </div>
      <div class="rds-kpi">
        <span class="rds-kpi-label">{t("rdsIntPhysReads")}</span>
        <strong class="rds-kpi-val">{Number(data.physReads).toLocaleString()}</strong>
      </div>
      <div class="rds-kpi" class:is-warn={(data.rowLockWaits || 0) > 0 && (data.rowLockAvgMs || 0) > 100}>
        <span class="rds-kpi-label">{t("rdsIntRowLocks")}</span>
        <strong class="rds-kpi-val">{Number(data.rowLockWaits || 0).toLocaleString()} ({data.rowLockAvgMs || 0}ms)</strong>
      </div>
      <div class="rds-kpi" class:is-warn={(data.bufferWaitFree || 0) > 0}>
        <span class="rds-kpi-label">{t("rdsIntDirtyPages")}</span>
        <strong class="rds-kpi-val">{Number(data.dirtyPages || 0).toLocaleString()}</strong>
      </div>
      <div class="rds-kpi" class:is-warn={(data.unusedIndexes || []).length > 0}>
        <span class="rds-kpi-label">{t("rdsIntUnusedIdxCount")}</span>
        <strong class="rds-kpi-val">{(data.unusedIndexes || []).length}</strong>
      </div>
    </div>

    <div class="rds-tabs">
      <button type="button" class="rds-tab" class:active={activeTab === "fullscan"} onclick={() => (activeTab = "fullscan")}>
        {t("rdsIntTabFullScan")} ({(data.fullScans || []).length})
      </button>
      <button type="button" class="rds-tab" class:active={activeTab === "topsql"} onclick={() => (activeTab = "topsql")}>
        {t("rdsIntTabTopSql")} ({(data.topSqls || []).length})
      </button>
      <button type="button" class="rds-tab" class:active={activeTab === "locks"} onclick={() => (activeTab = "locks")}>
        {t("rdsIntTabLocks")} ({(data.lockWaits || []).length + (data.activeTrx || []).length})
      </button>
      <button type="button" class="rds-tab" class:active={activeTab === "tables"} onclick={() => (activeTab = "tables")}>
        {t("rdsIntTabTables")} ({(data.largeTables || []).length})
      </button>
      <button type="button" class="rds-tab" class:active={activeTab === "unused"} onclick={() => (activeTab = "unused")}>
        {t("rdsIntTabUnusedIdx")} ({(data.unusedIndexes || []).length})
      </button>
      <button type="button" class="rds-tab" class:active={activeTab === "redundant"} onclick={() => (activeTab = "redundant")}>
        {t("rdsIntTabRedundant")} ({(data.redundantIndexes || []).length})
      </button>
      <button type="button" class="rds-tab" class:active={activeTab === "conns"} onclick={() => (activeTab = "conns")}>
        {t("rdsIntTabConns")} ({(data.processList || []).length})
      </button>
      {#if payloadSizeKb}
        <span class="rds-cap-tag">{payloadSizeKb} KB</span>
      {/if}
    </div>

    {#if data.sysNote}
      <div class="rds-dev-hint">{data.sysNote}</div>
    {/if}

    {#if activeTab === "fullscan"}
      {#if (data.fullScans || []).length === 0}
        <div class="mon-empty-box">{t("rdsIntNoFullScan")}</div>
      {:else}
        <div class="rds-table-wrap">
          <table class="rds-table">
            <thead>
              <tr>
                <th>DB</th>
                <th>SQL</th>
                <th class="num">Exec</th>
                <th class="num">Examined / Sent</th>
              </tr>
            </thead>
            <tbody>
              {#each data.fullScans as row}
                <tr>
                  <td class="mono">{row.db || "-"}</td>
                  <td class="mono sql-cell" title={row.query_sample}>{row.query_sample}</td>
                  <td class="num"><strong>{row.exec_count}</strong></td>
                  <td class="num">{row.rows_examined_avg} / {row.rows_sent_avg}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {:else if activeTab === "topsql"}
      {#if (data.topSqls || []).length === 0}
        <div class="mon-empty-box">{t("rdsIntNoTopSql")}</div>
      {:else}
        <div class="rds-table-wrap">
          <table class="rds-table">
            <thead>
              <tr>
                <th>DB</th>
                <th>SQL</th>
                <th class="num">Exec</th>
                <th class="num">Total</th>
                <th class="num">Avg</th>
                <th class="num">Exam / Sent</th>
                <th class="num">TmpDisk</th>
              </tr>
            </thead>
            <tbody>
              {#each data.topSqls as row}
                <tr>
                  <td class="mono">{row.db || "-"}</td>
                  <td class="mono sql-cell" title={row.query_sample}>{row.query_sample}</td>
                  <td class="num"><strong>{row.exec_count}</strong></td>
                  <td class="num">{row.total_latency}</td>
                  <td class="num">{row.avg_latency}</td>
                  <td class="num">{row.rows_examined_avg} / {row.rows_sent_avg}</td>
                  <td class="num">{row.tmp_disk_tables ?? 0}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {:else if activeTab === "locks"}
      {#if (data.lockWaits || []).length === 0 && (data.activeTrx || []).length === 0}
        <div class="mon-empty-box">{t("rdsIntNoLocks")}</div>
      {:else}
        {#if (data.lockWaits || []).length > 0}
          <div class="rds-sub-title is-warn-text">{t("rdsIntLockWaitsTitle")}</div>
          <div class="rds-table-wrap">
            <table class="rds-table">
              <thead>
                <tr>
                  <th>Wait PID</th>
                  <th>Block PID</th>
                  <th>Age</th>
                  <th>Waiting SQL</th>
                  <th>Blocking SQL</th>
                </tr>
              </thead>
              <tbody>
                {#each data.lockWaits as lw}
                  <tr>
                    <td class="mono">{lw.waiting_pid}</td>
                    <td class="mono"><strong>{lw.blocking_pid}</strong></td>
                    <td class="mono">{lw.wait_age}</td>
                    <td class="mono sql-cell" title={lw.waiting_query}>{lw.waiting_query || "-"}</td>
                    <td class="mono sql-cell" title={lw.blocking_query}>{lw.blocking_query || "-"}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
        {#if (data.activeTrx || []).length > 0}
          <div class="rds-sub-title">{t("rdsIntActiveTrxTitle")}</div>
          <div class="rds-table-wrap">
            <table class="rds-table">
              <thead>
                <tr>
                  <th>PID</th>
                  <th>State</th>
                  <th class="num">Duration</th>
                  <th class="num">RowsLock / Mod</th>
                  <th>Query</th>
                </tr>
              </thead>
              <tbody>
                {#each data.activeTrx as trx}
                  <tr>
                    <td class="mono">{trx.pid}</td>
                    <td class="mono">{trx.trx_state}</td>
                    <td class="num"><strong>{trx.duration_sec}s</strong></td>
                    <td class="num">{trx.trx_rows_locked} / {trx.trx_rows_modified}</td>
                    <td class="mono sql-cell" title={trx.trx_query}>{trx.trx_query || "-"}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      {/if}
    {:else if activeTab === "tables"}
      {#if (data.largeTables || []).length === 0}
        <div class="mon-empty-box">{t("rdsIntNoTables")}</div>
      {:else}
        <div class="rds-table-wrap">
          <table class="rds-table">
            <thead>
              <tr>
                <th>DB</th>
                <th>Table</th>
                <th class="num">Rows</th>
                <th class="num">Data (MB)</th>
                <th class="num">Index (MB)</th>
                <th class="num">Free (MB)</th>
              </tr>
            </thead>
            <tbody>
              {#each data.largeTables as tbl}
                <tr>
                  <td class="mono">{tbl.db}</td>
                  <td class="mono"><strong>{tbl.tbl}</strong></td>
                  <td class="num">{Number(tbl.approx_rows || 0).toLocaleString()}</td>
                  <td class="num">{tbl.data_mb ?? 0}</td>
                  <td class="num">{tbl.idx_mb ?? 0}</td>
                  <td class="num">{tbl.free_mb ?? 0}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {:else if activeTab === "conns"}
      {#if (data.processList || []).length === 0}
        <div class="mon-empty-box">{t("rdsIntNoConns")}</div>
      {:else}
        <div class="rds-table-wrap">
          <table class="rds-table">
            <thead>
              <tr>
                <th>ID</th>
                <th>User</th>
                <th>Host</th>
                <th>DB</th>
                <th>Cmd</th>
                <th class="num">Time</th>
                <th>State</th>
                <th>SQL</th>
              </tr>
            </thead>
            <tbody>
              {#each data.processList as p}
                <tr>
                  <td class="mono">{p.id}</td>
                  <td class="mono">{p.user}</td>
                  <td class="mono">{p.host}</td>
                  <td class="mono">{p.db || "-"}</td>
                  <td class="mono"><strong>{p.command}</strong></td>
                  <td class="num">{p.time_sec ?? 0}s</td>
                  <td class="mono">{p.state || "-"}</td>
                  <td class="mono sql-cell" title={p.info_sample}>{p.info_sample || "-"}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {:else if activeTab === "redundant"}
      {#if (data.redundantIndexes || []).length === 0}
        <div class="mon-empty-box">{t("rdsIntNoRedundant")}</div>
      {:else}
        <div class="rds-table-wrap">
          <table class="rds-table">
            <thead>
              <tr>
                <th>Schema</th>
                <th>Table</th>
                <th>Redundant</th>
                <th>Dominant</th>
              </tr>
            </thead>
            <tbody>
              {#each data.redundantIndexes as idx}
                <tr>
                  <td class="mono">{idx.table_schema}</td>
                  <td class="mono">{idx.table_name}</td>
                  <td class="mono"><strong>{idx.redundant_index_name}</strong> ({idx.redundant_index_columns})</td>
                  <td class="mono">{idx.dominant_index_name} ({idx.dominant_index_columns})</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {:else}
      {#if (data.unusedIndexes || []).length === 0}
        <div class="mon-empty-box">{t("rdsIntNoUnusedIdx")}</div>
      {:else}
        <div class="rds-table-wrap">
          <table class="rds-table">
            <thead>
              <tr>
                <th>Schema</th>
                <th>Table</th>
                <th>Index</th>
              </tr>
            </thead>
            <tbody>
              {#each data.unusedIndexes as idx}
                <tr>
                  <td class="mono">{idx.object_schema}</td>
                  <td class="mono">{idx.object_name}</td>
                  <td class="mono"><strong>{idx.index_name}</strong></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {/if}
  {:else if hostSupported}
    <div class="mon-empty-box">{t("rdsIntIdle")}</div>
  {/if}
</div>

<style>
  .mon-widget {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: var(--panel);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px;
    min-width: 0;
  }
  .mon-widget-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 8px; }
  .mon-widget-title-wrap { display: flex; align-items: flex-start; gap: 6px; min-width: 0; }
  .mon-drag-handle { cursor: grab; color: var(--muted); user-select: none; }
  .mon-widget-title { font-size: 13px; font-weight: 600; color: var(--text); }
  .mon-widget-sub { font-size: 11px; color: var(--muted); }
  .mon-widget-actions { display: flex; gap: 4px; flex-shrink: 0; }
  .mon-del:hover { color: var(--err); }
  .btn-xs { padding: 4px 10px; font-size: 11px; }
  .rds-controls { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .rds-conn-select { flex: 1 1 220px; font-size: 12px; }
  .rds-dev-hint { padding: 8px 10px; border-radius: 6px; font-size: 11.5px; color: var(--muted); background: var(--card); border: 1px dashed var(--border); }
  .mon-progress-line { height: 2px; border-radius: 999px; background: color-mix(in srgb, var(--border) 55%, transparent); overflow: hidden; }
  .mon-progress-fill { height: 100%; width: 32%; background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--accent) 55%, transparent), transparent); border-radius: 999px; animation: rdsSlide 2.2s linear infinite; }
  @keyframes rdsSlide { from { transform: translateX(-100%); } to { transform: translateX(350%); } }
  .rds-kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(130px, 1fr)); gap: 8px; }
  .rds-kpi { padding: 7px 10px; border-radius: 8px; background: var(--card); border: 1px solid var(--border); display: flex; flex-direction: column; gap: 2px; }
  .rds-kpi.is-warn { border-color: var(--warn); }
  .rds-kpi-label { font-size: 11px; color: var(--muted); }
  .rds-kpi-val { font-size: 14px; font-weight: 600; color: var(--text); font-variant-numeric: tabular-nums; }
  .rds-tabs { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .rds-sub-title { font-size: 11.5px; font-weight: 600; color: var(--muted); margin-top: 2px; }
  .rds-sub-title.is-warn-text { color: var(--warn); }
  .rds-tab { font-size: 11.5px; padding: 3px 9px; border-radius: 999px; border: 1px solid var(--border); background: var(--card); color: var(--muted); cursor: pointer; }
  .rds-tab.active { background: var(--accent); border-color: var(--accent); color: #fff; font-weight: 600; }
  .rds-cap-tag { margin-left: auto; font-size: 11px; padding: 1px 6px; border-radius: 999px; border: 1px solid var(--border); background: var(--card); color: var(--muted); }
  .rds-table-wrap { overflow-x: auto; max-height: 240px; overflow-y: auto; border: 1px solid var(--border); border-radius: 6px; background: var(--card); }
  .rds-table { width: 100%; border-collapse: collapse; font-size: 11.5px; }
  .rds-table th, .rds-table td { padding: 5px 8px; border-bottom: 1px solid var(--border); text-align: left; white-space: nowrap; }
  .rds-table th { font-weight: 600; color: var(--muted); background: var(--panel); position: sticky; top: 0; }
  .rds-table .num { text-align: right; font-variant-numeric: tabular-nums; }
  .rds-table .mono { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 11px; }
  .rds-table .sql-cell { max-width: 360px; overflow: hidden; text-overflow: ellipsis; }
  .mon-empty-box { padding: 18px; text-align: center; font-size: 12px; color: var(--muted); }
  .mon-err-box { padding: 10px; border-radius: 6px; font-size: 12px; color: var(--err); background: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3); word-break: break-word; }
</style>
