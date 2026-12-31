<script>
  import { highlightSql } from "../../lib/playground/highlight.js";

  let { route = null } = $props();

  let groupedAwsOps = $derived.by(() => {
    const map = {};
    for (const ao of route?.awsOps || []) {
      if (!ao?.service) continue;
      (map[ao.service] = map[ao.service] || []).push(ao);
    }
    return Object.entries(map);
  });

  function actionTables(a) {
    return [...new Set((a?.sqls || []).flatMap((s) => s.tables || []))];
  }
</script>

{#if route}
  <div class="sql-stack">
    <!-- 1. データ変更属性 -->
    <div class="sql-card">
      <div class="sql-card-head">
        <strong>データ変更属性</strong>
        {#if route.mutatesData}
          <span class="mut-badge write">更新 ({(route.mutationOps || []).join("/") || "WRITE"})</span>
        {:else}
          <span class="mut-badge read">参照のみ</span>
        {/if}
      </div>
      {#if route.mutatesData}
        <div class="sql-muted">
          検出された更新操作：<code>{(route.mutationOps || []).join(", ")}</code>
        </div>
        {#if (route.mutationTables || []).length > 0}
          <div class="sql-pills">
            {#each route.mutationTables as t (t)}
              <span class="tbl-pill write">{t}</span>
            {/each}
          </div>
        {/if}
      {:else}
        <div class="sql-muted">INSERT / UPDATE / DELETE SQL は検出されませんでした</div>
      {/if}
    </div>

    <!-- 2. 通知副作用 -->
    {#if route.sendsEmail || route.sendsPush}
      <div class="notify-card">
        <strong>通知副作用（メール / APP プッシュ）</strong>
        <div class="sql-pills">
          {#each route.emailCalls || [] as c}
            <span class="notify-pill email">✉ {c}</span>
          {/each}
          {#each route.pushCalls || [] as c}
            <span class="notify-pill push">🔔 {c}</span>
          {/each}
        </div>
      </div>
    {/if}

    <!-- 3. Handler -->
    {#if route.handler}
      <div class="sql-card">
        <strong>Handler</strong>
        <div class="sql-mono">{route.handler}</div>
      </div>
    {/if}

    <!-- 4. Actions & SQL statements -->
    {#each route.actions || [] as a (a.action)}
      {@const tables = actionTables(a)}
      <div class="sql-card">
        <strong>Action</strong>
        <div class="sql-mono">{a.action}</div>
        {#if tables.length > 0}
          <div class="sql-pills">
            {#each tables as t (t)}
              <span class="tbl-pill">{t}</span>
            {/each}
          </div>
        {/if}
        {#each a.sqls || [] as s}
          {@const st = String(s.type || "SQL").toUpperCase()}
          <div class="sql-stmt">
            <span class="sql-type-badge st-{st}">{st}</span>
            <span class="sql-code">{@html highlightSql(s.preview || s.sql || "")}</span>
          </div>
        {/each}
      </div>
    {/each}

    <!-- 5. AWS Ops -->
    {#if groupedAwsOps.length > 0}
      <div class="lambda-card">
        <strong>☁️ AWS リソース操作（読取 / 書込）</strong>
        {#each groupedAwsOps as [svc, items]}
          <div class="aws-row">
            <span class="lambda-svc-pill">AWS: {svc}</span>
            {#each items as it}
              <span class="crud-pill c-{it.op}">{it.op}</span>
              <code class="aws-method">{it.method}</code>
            {/each}
          </div>
        {/each}
      </div>
    {/if}

    <!-- 6. Lambda Summaries -->
    {#each route.lambdaSummaries || [] as lm (lm.name)}
      <div class="lambda-card">
        <div class="sql-card-head">
          <strong>⚡ Lambda 処理概要：{lm.name}</strong>
          {#if lm.mutatesData}
            <span class="mut-badge write">更新 ({(lm.mutationOps || []).join("/")})</span>
          {:else}
            <span class="mut-badge read">参照</span>
          {/if}
          {#if lm.sendsEmail}<span class="mut-badge email">メール送信</span>{/if}
          {#if lm.sendsPush}<span class="mut-badge push">APP通知</span>{/if}
        </div>
        {#if lm.summary}<div class="sql-desc">{lm.summary}</div>{/if}
        {#if lm.file}<div class="sql-mono">{lm.file}</div>{/if}
        {#if (lm.services || []).length > 0}
          <div class="sql-pills">
            {#each lm.services as s}<span class="lambda-svc-pill">{s}</span>{/each}
          </div>
        {/if}
        {#if (lm.tables || []).length > 0}
          <div class="sql-pills">
            {#each lm.tables as t}<span class="tbl-pill">{t}</span>{/each}
          </div>
        {/if}
      </div>
    {/each}

    <!-- 7. Salesforce Calls -->
    {#each route.salesforceCalls || [] as sf}
      <div class="sf-card">
        <strong>☁️ Salesforce API 呼出チェーン</strong>
        <div class="sf-chain">
          <span class="sf-node">OpenAPI / Gateway</span>
          {#if sf.lambdaFile}
            <span>→</span>
            <span class="sf-node">{sf.lambdaFile.split("/").slice(-2).join("/")}</span>
          {/if}
          <span>→</span>
          <span class="sf-node">Salesforce {sf.httpMethod || "API"}</span>
        </div>
        {#if sf.endpoint}<div class="sql-mono">Endpoint: {sf.endpoint}</div>{/if}
        {#if sf.apexClass}<div class="sql-mono">Apex: {sf.apexClass}#{sf.apexMethod || ""}</div>{/if}
        {#if (sf.mutatedObjects || []).length > 0}
          <div class="sql-pills">
            {#each sf.mutatedObjects as o}<span class="sf-obj-pill write">{o}</span>{/each}
          </div>
        {/if}
        {#each sf.soqls || [] as q}
          <div class="sql-stmt">
            <span class="sql-type-badge st-SOQL">SOQL</span>
            <span class="sf-obj-pill">{q.object}</span>
            <span class="sql-code">{@html highlightSql(q.query || "")}</span>
          </div>
        {/each}
      </div>
    {/each}
  </div>
{/if}

<style>
  .sql-stack {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .sql-card,
  .notify-card,
  .lambda-card,
  .sf-card {
    padding: 12px 14px;
    border-radius: 10px;
    border: 1px solid var(--pg-border, #e2e8f0);
    background: var(--pg-solid, #ffffff);
    color: var(--pg-text, #0f172a);
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12.5px;
    box-shadow: 0 1px 2px rgba(15, 23, 42, 0.04);
  }

  .notify-card {
    background: var(--pg-purple-bg);
    border-color: var(--pg-purple-border);
  }

  .lambda-card {
    background: var(--pg-amber-bg);
    border-color: var(--pg-amber-border);
  }

  .sf-card {
    background: var(--pg-sky-bg);
    border-color: var(--pg-sky-border);
  }

  .sql-card-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .sql-muted {
    font-size: 12px;
    color: var(--pg-muted, #64748b);
  }

  .sql-desc {
    font-size: 12px;
    color: var(--pg-text-soft, #334155);
  }

  .sql-mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11.5px;
    color: var(--pg-muted, #64748b);
    word-break: break-all;
  }

  .sql-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .tbl-pill {
    padding: 2px 8px;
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
  .mut-badge.write { background: var(--pg-orange-bg); color: var(--pg-orange-fg); border: 1px solid var(--pg-orange-border); }
  .mut-badge.read { background: var(--pg-green-bg); color: var(--pg-green-fg); border: 1px solid var(--pg-green-border); }
  .mut-badge.email { background: var(--pg-blue-bg); color: var(--pg-blue-fg); border: 1px solid var(--pg-blue-border); }
  .mut-badge.push { background: var(--pg-purple-bg); color: var(--pg-purple-fg); border: 1px solid var(--pg-purple-border); }

  .notify-pill {
    padding: 3px 9px;
    border-radius: 7px;
    font-size: 11.5px;
    font-weight: 600;
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .notify-pill.email { background: var(--pg-blue-bg); color: var(--pg-blue-fg); border: 1px solid var(--pg-blue-border); }
  .notify-pill.push { background: var(--pg-purple-bg); color: var(--pg-purple-fg); border: 1px solid var(--pg-purple-border); }

  .sql-stmt {
    margin-top: 4px;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--pg-bg-soft, #f8fafc);
    border: 1px solid var(--pg-border, #e2e8f0);
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11.5px;
    line-height: 1.55;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .sql-type-badge {
    display: inline-block;
    margin-right: 7px;
    padding: 1px 6px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 800;
    background: var(--pg-blue-bg);
    color: var(--pg-blue-fg);
  }
  .sql-type-badge.st-SELECT,
  .sql-type-badge.st-SOQL { background: var(--pg-green-bg); color: var(--pg-green-fg); }
  .sql-type-badge.st-INSERT { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }
  .sql-type-badge.st-UPDATE { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .sql-type-badge.st-DELETE { background: var(--pg-red-bg); color: var(--pg-red-fg); }

  .sql-code :global(.sql-kw) { color: var(--pg-sql-kw); font-weight: 700; }
  .sql-code :global(.sql-str) { color: var(--pg-sql-str); }
  .sql-code :global(.sql-num) { color: var(--pg-sql-num); }
  .sql-code :global(.sql-cmt) { color: var(--pg-muted); font-style: italic; }

  .aws-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }
  .lambda-svc-pill {
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--pg-orange-bg);
    color: var(--pg-orange-fg);
    font-size: 11px;
    font-weight: 700;
  }
  .crud-pill {
    padding: 1px 6px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 800;
    background: var(--pg-green-bg);
    color: var(--pg-green-fg);
  }
  .crud-pill.c-C { background: var(--pg-blue-bg); color: var(--pg-blue-fg); }
  .crud-pill.c-U { background: var(--pg-amber-bg); color: var(--pg-amber-fg); }
  .crud-pill.c-D { background: var(--pg-red-bg); color: var(--pg-red-fg); }
  .aws-method {
    font-size: 11.5px;
  }

  .sf-chain {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-size: 11.5px;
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
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--pg-sky-bg);
    color: var(--pg-sky-fg);
    font-size: 11px;
    font-weight: 700;
    margin-right: 6px;
  }
  .sf-obj-pill.write {
    background: var(--pg-orange-bg);
    color: var(--pg-orange-fg);
  }
</style>
