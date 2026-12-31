<script>
  import { highlightSql } from "../../lib/playground/highlight.js";

  let { route = null } = $props();

  let collapsedMap = $state({});
  let copiedKey = $state("");

  let actions = $derived(Array.isArray(route?.actions) ? route.actions : []);
  let lambdas = $derived(Array.isArray(route?.lambdaSummaries) ? route.lambdaSummaries : []);
  let sfCalls = $derived(Array.isArray(route?.salesforceCalls) ? route.salesforceCalls : []);
  let totalSqlCount = $derived(
    actions.reduce((acc, a) => acc + (Array.isArray(a?.sqls) ? a.sqls.length : 0), 0) +
      sfCalls.reduce((acc, sf) => acc + (Array.isArray(sf?.soqls) ? sf.soqls.length : 0), 0),
  );
  let groupedAwsOps = $derived.by(() => {
    const map = {};
    for (const ao of route?.awsOps || []) {
      if (!ao?.service) continue;
      (map[ao.service] = map[ao.service] || []).push(ao);
    }
    return Object.entries(map);
  });

  // Reset collapse state when switching routes: collapse extra cards when content is dense
  $effect(() => {
    const id = route?.id;
    if (id === undefined) return;
    const next = {};
    const many = actions.length > 2;
    actions.forEach((a, i) => {
      if (many && i >= 1) next[`act:${i}`] = true;
    });
    collapsedMap = next;
  });

  function isCollapsed(key) {
    return Boolean(collapsedMap[key]);
  }

  function toggleCard(key) {
    collapsedMap = { ...collapsedMap, [key]: !collapsedMap[key] };
  }

  function expandAll() {
    collapsedMap = {};
  }

  function collapseAll() {
    const next = {};
    actions.forEach((_, i) => (next[`act:${i}`] = true));
    lambdas.forEach((_, i) => (next[`lm:${i}`] = true));
    sfCalls.forEach((_, i) => (next[`sf:${i}`] = true));
    if (groupedAwsOps.length > 0) next["aws"] = true;
    collapsedMap = next;
  }

  function actionTables(a) {
    return [...new Set((a?.sqls || []).flatMap((s) => s.tables || []))];
  }

  function shortLabel(pathStr) {
    if (!pathStr) return "";
    const paren = String(pathStr).match(/\(([^)]+)\)/);
    if (paren) return paren[1];
    return String(pathStr).split("/").pop() || pathStr;
  }

  async function copySql(text, key) {
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      copiedKey = key;
      setTimeout(() => {
        if (copiedKey === key) copiedKey = "";
      }, 1400);
    } catch {
      // ignore clipboard errors
    }
  }
</script>

{#if route}
  <div class="sh-wrap">
    <!-- Compact Overview Strip -->
    <div class="sh-overview">
      <div class="sh-ov-left">
        {#if route.mutatesData}
          <span class="mut-badge write">更新 {(route.mutationOps || []).join("/") || "WRITE"}</span>
        {:else}
          <span class="mut-badge read">参照のみ</span>
        {/if}

        <div class="sh-stat-chips">
          {#if actions.length > 0}
            <span class="sh-chip">Actions <b>{actions.length}</b></span>
          {/if}
          {#if totalSqlCount > 0}
            <span class="sh-chip">SQL/SOQL <b>{totalSqlCount}</b></span>
          {/if}
          {#if lambdas.length > 0}
            <span class="sh-chip amber">Lambda <b>{lambdas.length}</b></span>
          {/if}
          {#if sfCalls.length > 0}
            <span class="sh-chip sky">SF <b>{sfCalls.length}</b></span>
          {/if}
          {#if groupedAwsOps.length > 0}
            <span class="sh-chip orange">AWS <b>{groupedAwsOps.length}</b></span>
          {/if}
          {#if route.sendsEmail || route.sendsPush}
            <span class="sh-chip purple">通知</span>
          {/if}
        </div>
      </div>

      {#if actions.length + lambdas.length + sfCalls.length + (groupedAwsOps.length > 0 ? 1 : 0) > 1}
        <div class="sh-ov-actions">
          <button type="button" class="sh-mini-btn" onclick={expandAll}>すべて展開</button>
          <button type="button" class="sh-mini-btn" onclick={collapseAll}>すべて折畳</button>
        </div>
      {/if}
    </div>

    <!-- Mutation Tables & Notification Pills (only when present) -->
    {#if (route.mutationTables || []).length > 0 || route.sendsEmail || route.sendsPush}
      <div class="sh-meta-strip">
        {#if (route.mutationTables || []).length > 0}
          <div class="sh-meta-group">
            <span class="sh-meta-lbl">更新テーブル</span>
            <div class="sql-pills">
              {#each route.mutationTables as t (t)}
                <span class="tbl-pill write">{t}</span>
              {/each}
            </div>
          </div>
        {/if}
        {#if route.sendsEmail || route.sendsPush}
          <div class="sh-meta-group">
            <span class="sh-meta-lbl">通知副作用</span>
            <div class="sql-pills">
              {#each route.emailCalls || [] as c}
                <span class="notify-pill email">✉ {shortLabel(c)}</span>
              {/each}
              {#each route.pushCalls || [] as c}
                <span class="notify-pill push">🔔 {shortLabel(c)}</span>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {/if}

    <!-- Handler Card -->
    {#if route.handler}
      <div class="sh-card accent-blue">
        <div class="sh-card-head static">
          <div class="sh-head-left">
            <span class="sh-kind blue">HANDLER</span>
            <strong class="sh-title">{shortLabel(route.handler)}</strong>
          </div>
        </div>
        <div class="sh-path-sub">{route.handler}</div>
      </div>
    {/if}

    <!-- Action Cards (Collapsible) -->
    {#if actions.length > 0}
      <div class="sh-sec-label">Actions ({actions.length})</div>
      {#each actions as a, idx (a.action)}
        {@const key = `act:${idx}`}
        {@const closed = isCollapsed(key)}
        {@const tables = actionTables(a)}
        {@const sqls = Array.isArray(a.sqls) ? a.sqls : []}
        <div class="sh-card accent-slate" class:closed>
          <button type="button" class="sh-card-head" onclick={() => toggleCard(key)}>
            <span class="sh-head-left">
              <span class="sh-caret">{closed ? "▸" : "▾"}</span>
              <span class="sh-kind slate">ACTION</span>
              <strong class="sh-title">{shortLabel(a.action)}</strong>
            </span>
            <span class="sh-head-right">
              {#if tables.length > 0}
                <span class="sh-count-tag">{tables.length} tables</span>
              {/if}
              <span class="sh-count-tag">{sqls.length} SQL</span>
            </span>
          </button>

          {#if !closed}
            <div class="sh-card-body">
              <div class="sh-path-sub">{a.action}</div>

              {#if tables.length > 0}
                <div class="sql-pills">
                  {#each tables as t (t)}
                    <span class="tbl-pill">{t}</span>
                  {/each}
                </div>
              {/if}

              {#if sqls.length > 0}
                <div class="sh-stmt-list">
                  {#each sqls as s, si}
                    {@const st = String(s.type || "SQL").toUpperCase()}
                    {@const rawSql = s.preview || s.sql || ""}
                    {@const cKey = `${key}:sql:${si}`}
                    <div class="sh-stmt-box">
                      <div class="sh-stmt-bar">
                        <div class="sh-stmt-meta">
                          <span class="sql-type-badge st-{st}">{st}</span>
                          {#each s.tables || [] as tbl}
                            <span class="sh-stmt-tbl">{tbl}</span>
                          {/each}
                        </div>
                        <button
                          type="button"
                          class="sh-copy-btn"
                          onclick={() => copySql(rawSql, cKey)}
                        >
                          {copiedKey === cKey ? "済" : "コピー"}
                        </button>
                      </div>
                      <pre class="sh-sql-pre">{@html highlightSql(rawSql)}</pre>
                    </div>
                  {/each}
                </div>
              {:else}
                <div class="sh-empty-sub">直接 SQL 文は検出されませんでした</div>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    {/if}

    <!-- AWS Resource Ops -->
    {#if groupedAwsOps.length > 0}
      {@const closed = isCollapsed("aws")}
      <div class="sh-sec-label">AWS リソース操作 ({groupedAwsOps.length})</div>
      <div class="sh-card accent-orange" class:closed>
        <button type="button" class="sh-card-head" onclick={() => toggleCard("aws")}>
          <span class="sh-head-left">
            <span class="sh-caret">{closed ? "▸" : "▾"}</span>
            <span class="sh-kind orange">AWS</span>
            <strong class="sh-title">SDK リソース操作（読取 / 書込）</strong>
          </span>
          <span class="sh-count-tag">{groupedAwsOps.length} services</span>
        </button>

        {#if !closed}
          <div class="sh-card-body">
            <div class="sh-aws-grid">
              {#each groupedAwsOps as [svc, items]}
                <div class="sh-aws-row">
                  <span class="lambda-svc-pill">{svc}</span>
                  <div class="sh-aws-ops">
                    {#each items as it}
                      <span class="sh-aws-op-item">
                        <span class="crud-pill c-{it.op}">{it.op}</span>
                        <code>{it.method}</code>
                      </span>
                    {/each}
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {/if}

    <!-- Lambda Summaries -->
    {#if lambdas.length > 0}
      <div class="sh-sec-label">Lambda 連携 ({lambdas.length})</div>
      {#each lambdas as lm, idx (lm.name)}
        {@const key = `lm:${idx}`}
        {@const closed = isCollapsed(key)}
        <div class="sh-card accent-amber" class:closed>
          <button type="button" class="sh-card-head" onclick={() => toggleCard(key)}>
            <span class="sh-head-left">
              <span class="sh-caret">{closed ? "▸" : "▾"}</span>
              <span class="sh-kind amber">LAMBDA</span>
              <strong class="sh-title">{lm.name}</strong>
            </span>
            <span class="sh-head-right">
              {#if lm.mutatesData}
                <span class="mut-badge write sm">更新</span>
              {:else}
                <span class="mut-badge read sm">参照</span>
              {/if}
              {#if lm.sendsEmail}<span class="mut-badge email sm">Mail</span>{/if}
              {#if lm.sendsPush}<span class="mut-badge push sm">Push</span>{/if}
            </span>
          </button>

          {#if !closed}
            <div class="sh-card-body">
              {#if lm.summary}<div class="sh-desc">{lm.summary}</div>{/if}
              {#if lm.file}<div class="sh-path-sub">{lm.file}</div>{/if}
              {#if (lm.services || []).length > 0 || (lm.tables || []).length > 0}
                <div class="sql-pills">
                  {#each lm.services || [] as s}<span class="lambda-svc-pill">{s}</span>{/each}
                  {#each lm.tables || [] as t}<span class="tbl-pill">{t}</span>{/each}
                </div>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    {/if}

    <!-- Salesforce Calls -->
    {#if sfCalls.length > 0}
      <div class="sh-sec-label">Salesforce 連携 ({sfCalls.length})</div>
      {#each sfCalls as sf, idx}
        {@const key = `sf:${idx}`}
        {@const closed = isCollapsed(key)}
        <div class="sh-card accent-sky" class:closed>
          <button type="button" class="sh-card-head" onclick={() => toggleCard(key)}>
            <span class="sh-head-left">
              <span class="sh-caret">{closed ? "▸" : "▾"}</span>
              <span class="sh-kind sky">SF</span>
              <strong class="sh-title">{sf.apexMethod || sf.endpoint?.split("/").pop() || "Salesforce API"}</strong>
            </span>
            <span class="sh-head-right">
              <span class="sh-count-tag">{sf.httpMethod || "API"}</span>
              {#if (sf.soqls || []).length > 0}
                <span class="sh-count-tag">{sf.soqls.length} SOQL</span>
              {/if}
            </span>
          </button>

          {#if !closed}
            <div class="sh-card-body">
              <div class="sf-chain">
                <span class="sf-node">OpenAPI / Gateway</span>
                {#if sf.lambdaFile}
                  <span class="sf-arrow">→</span>
                  <span class="sf-node">{sf.lambdaFile.split("/").slice(-2).join("/")}</span>
                {/if}
                <span class="sf-arrow">→</span>
                <span class="sf-node">Salesforce {sf.httpMethod || "API"}</span>
              </div>

              {#if sf.endpoint}<div class="sh-path-sub">Endpoint: {sf.endpoint}</div>{/if}
              {#if sf.apexClass}<div class="sh-path-sub">Apex: {sf.apexClass}#{sf.apexMethod || ""}</div>{/if}

              {#if (sf.mutatedObjects || []).length > 0}
                <div class="sql-pills">
                  {#each sf.mutatedObjects as o}<span class="sf-obj-pill write">{o}</span>{/each}
                </div>
              {/if}

              {#if (sf.soqls || []).length > 0}
                <div class="sh-stmt-list">
                  {#each sf.soqls as q, qi}
                    {@const rawSoql = q.query || ""}
                    {@const cKey = `${key}:soql:${qi}`}
                    <div class="sh-stmt-box">
                      <div class="sh-stmt-bar">
                        <div class="sh-stmt-meta">
                          <span class="sql-type-badge st-SOQL">SOQL</span>
                          <span class="sf-obj-pill">{q.object}</span>
                        </div>
                        <button
                          type="button"
                          class="sh-copy-btn"
                          onclick={() => copySql(rawSoql, cKey)}
                        >
                          {copiedKey === cKey ? "済" : "コピー"}
                        </button>
                      </div>
                      <pre class="sh-sql-pre">{@html highlightSql(rawSoql)}</pre>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    {/if}
  </div>
{/if}

<style>
  .sh-wrap {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  /* Compact Overview Strip */
  .sh-overview {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding: 9px 12px;
    border-radius: 10px;
    border: 1px solid var(--pg-border);
    background: var(--pg-solid);
  }

  .sh-ov-left {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .sh-stat-chips {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
  }

  .sh-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
    background: var(--pg-panel);
    color: var(--pg-text-soft);
    border: 1px solid var(--pg-border);
  }
  .sh-chip b {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    color: var(--pg-text);
  }
  .sh-chip.amber { background: var(--pg-amber-bg); color: var(--pg-amber-fg); border-color: var(--pg-amber-border); }
  .sh-chip.orange { background: var(--pg-orange-bg); color: var(--pg-orange-fg); border-color: var(--pg-orange-border); }
  .sh-chip.sky { background: var(--pg-sky-bg); color: var(--pg-sky-fg); border-color: var(--pg-sky-border); }
  .sh-chip.purple { background: var(--pg-purple-bg); color: var(--pg-purple-fg); border-color: var(--pg-purple-border); }

  .sh-ov-actions {
    display: flex;
    gap: 5px;
  }

  .sh-mini-btn {
    padding: 3px 9px;
    border-radius: 7px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    color: var(--pg-text-soft);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .sh-mini-btn:hover {
    border-color: var(--pg-accent-border);
    color: var(--pg-accent-fg);
  }

  /* Secondary compact metadata strip */
  .sh-meta-strip {
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 9px 12px;
    border-radius: 10px;
    border: 1px solid var(--pg-border);
    background: var(--pg-solid);
  }
  .sh-meta-group {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .sh-meta-lbl {
    font-size: 11px;
    font-weight: 700;
    color: var(--pg-muted);
    min-width: 72px;
  }

  .sh-sec-label {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.03em;
    color: var(--pg-muted);
    padding: 4px 2px 0;
  }

  /* Unified left-accent collapsible cards */
  .sh-card {
    border-radius: 10px;
    border: 1px solid var(--pg-border);
    border-left-width: 3px;
    background: var(--pg-solid);
    color: var(--pg-text);
    overflow: hidden;
    box-shadow: var(--pg-shadow-card);
  }
  .sh-card.accent-blue { border-left-color: #3b82f6; padding: 10px 13px; display: flex; flex-direction: column; gap: 5px; }
  .sh-card.accent-slate { border-left-color: #64748b; }
  .sh-card.accent-orange { border-left-color: #f97316; }
  .sh-card.accent-amber { border-left-color: #f59e0b; }
  .sh-card.accent-sky { border-left-color: #0ea5e9; }

  .sh-card-head {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 9px 13px;
    border: none;
    background: transparent;
    color: inherit;
    cursor: pointer;
    text-align: left;
    transition: background 0.12s ease;
  }
  .sh-card-head:hover {
    background: var(--pg-hover);
  }
  .sh-card-head.static {
    padding: 0;
    cursor: default;
  }
  .sh-card-head.static:hover {
    background: transparent;
  }

  .sh-head-left {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }
  .sh-head-right {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }
  .sh-caret {
    font-size: 10px;
    color: var(--pg-muted);
    width: 10px;
    text-align: center;
  }

  .sh-kind {
    padding: 1px 6px;
    border-radius: 5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.03em;
    flex-shrink: 0;
  }
  .sh-kind.blue { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }
  .sh-kind.slate { background: var(--pg-panel); color: var(--pg-text-soft); }
  .sh-kind.orange { background: var(--pg-orange-bg); color: var(--pg-orange-fg); }
  .sh-kind.amber { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .sh-kind.sky { background: var(--pg-sky-bg); color: var(--pg-sky-fg); }

  .sh-title {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--pg-text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sh-count-tag {
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    background: var(--pg-panel);
    color: var(--pg-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }

  .sh-card-body {
    padding: 0 13px 12px;
    border-top: 1px solid var(--pg-border);
    padding-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .sh-path-sub {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11px;
    color: var(--pg-muted);
    word-break: break-all;
  }

  .sh-desc {
    font-size: 12px;
    color: var(--pg-text-soft);
    line-height: 1.5;
  }

  .sh-empty-sub {
    font-size: 11.5px;
    color: var(--pg-muted);
  }

  .sql-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .tbl-pill {
    padding: 2px 7px;
    border-radius: 6px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11px;
    font-weight: 600;
    background: var(--pg-panel);
    border: 1px solid var(--pg-border);
    color: var(--pg-text-soft);
  }
  .tbl-pill.write {
    background: var(--pg-orange-bg);
    border-color: var(--pg-orange-border);
    color: var(--pg-orange-fg);
  }

  .mut-badge {
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 700;
  }
  .mut-badge.sm { padding: 1px 6px; font-size: 10px; }
  .mut-badge.write { background: var(--pg-orange-bg); color: var(--pg-orange-fg); border: 1px solid var(--pg-orange-border); }
  .mut-badge.read { background: var(--pg-green-bg); color: var(--pg-green-fg); border: 1px solid var(--pg-green-border); }
  .mut-badge.email { background: var(--pg-blue-bg); color: var(--pg-blue-fg); border: 1px solid var(--pg-blue-border); }
  .mut-badge.push { background: var(--pg-purple-bg); color: var(--pg-purple-fg); border: 1px solid var(--pg-purple-border); }

  .notify-pill {
    padding: 2px 8px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .notify-pill.email { background: var(--pg-blue-bg); color: var(--pg-blue-fg); border: 1px solid var(--pg-blue-border); }
  .notify-pill.push { background: var(--pg-purple-bg); color: var(--pg-purple-fg); border: 1px solid var(--pg-purple-border); }

  /* Inset SQL/SOQL statement boxes */
  .sh-stmt-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .sh-stmt-box {
    border-radius: 8px;
    border: 1px solid var(--pg-border);
    background: var(--pg-bg-soft);
    overflow: hidden;
  }

  .sh-stmt-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 10px;
    border-bottom: 1px solid var(--pg-border);
    background: var(--pg-panel);
  }

  .sh-stmt-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    min-width: 0;
  }

  .sh-stmt-tbl {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 10.5px;
    font-weight: 600;
    color: var(--pg-muted);
  }

  .sh-copy-btn {
    padding: 2px 7px;
    border-radius: 5px;
    border: 1px solid var(--pg-border);
    background: var(--pg-solid);
    color: var(--pg-text-soft);
    font-size: 10.5px;
    font-weight: 600;
    cursor: pointer;
    flex-shrink: 0;
  }
  .sh-copy-btn:hover {
    border-color: var(--pg-accent-border);
    color: var(--pg-accent-fg);
  }

  .sh-sql-pre {
    margin: 0;
    padding: 9px 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11.5px;
    line-height: 1.55;
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 220px;
    overflow: auto;
    color: var(--pg-text);
  }

  .sh-sql-pre :global(.sql-kw) { color: var(--pg-sql-kw); font-weight: 700; }
  .sh-sql-pre :global(.sql-str) { color: var(--pg-sql-str); }
  .sh-sql-pre :global(.sql-num) { color: var(--pg-sql-num); }
  .sh-sql-pre :global(.sql-cmt) { color: var(--pg-muted); font-style: italic; }

  .sql-type-badge {
    display: inline-block;
    padding: 1px 6px;
    border-radius: 4px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 9.5px;
    font-weight: 800;
    background: var(--pg-blue-bg);
    color: var(--pg-blue-fg);
  }
  .sql-type-badge.st-SELECT,
  .sql-type-badge.st-SOQL { background: var(--pg-green-bg); color: var(--pg-green-fg); }
  .sql-type-badge.st-INSERT { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }
  .sql-type-badge.st-UPDATE { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .sql-type-badge.st-DELETE { background: var(--pg-red-bg); color: var(--pg-red-fg); }

  /* AWS Ops grid */
  .sh-aws-grid {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .sh-aws-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .sh-aws-ops {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .sh-aws-op-item {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--pg-bg-soft);
    border: 1px solid var(--pg-border);
    font-size: 11px;
  }
  .lambda-svc-pill {
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--pg-orange-bg);
    color: var(--pg-orange-fg);
    border: 1px solid var(--pg-orange-border);
    font-size: 11px;
    font-weight: 700;
  }
  .crud-pill {
    padding: 1px 5px;
    border-radius: 4px;
    font-size: 9.5px;
    font-weight: 800;
    background: var(--pg-green-bg);
    color: var(--pg-green-fg);
  }
  .crud-pill.c-C { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }
  .crud-pill.c-U { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .crud-pill.c-D { background: var(--pg-red-bg); color: var(--pg-red-fg); }

  .sf-chain {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-size: 11.5px;
  }
  .sf-arrow {
    color: var(--pg-muted);
    font-weight: 700;
  }
  .sf-node {
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--pg-sky-bg);
    color: var(--pg-sky-fg);
    border: 1px solid var(--pg-sky-border);
    font-weight: 700;
  }
  .sf-obj-pill {
    padding: 1px 7px;
    border-radius: 6px;
    background: var(--pg-sky-bg);
    color: var(--pg-sky-fg);
    font-size: 10.5px;
    font-weight: 700;
  }
  .sf-obj-pill.write {
    background: var(--pg-orange-bg);
    color: var(--pg-orange-fg);
  }
</style>
