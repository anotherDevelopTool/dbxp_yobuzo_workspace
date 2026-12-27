<script>
  import { t } from "../../lib/i18n.svelte.js";
  import AwsServiceIcon from "./AwsServiceIcon.svelte";

  let {
    catalog = { ecs: [], rds: [], ec2: [], logGroups: [], errors: {} },
    loading = false,
    onRefresh,
    onAddResource,
    onCollapse,
  } = $props();

  let filter = $state("");

  let q = $derived(filter.trim().toLowerCase());
  let ecsList = $derived(
    (catalog.ecs || []).filter(
      (s) =>
        !q ||
        s.serviceName.toLowerCase().includes(q) ||
        s.cluster.toLowerCase().includes(q)
    )
  );
  let rdsList = $derived(
    (catalog.rds || []).filter(
      (d) =>
        !q ||
        d.identifier.toLowerCase().includes(q) ||
        (d.engine || "").toLowerCase().includes(q)
    )
  );
  let ec2List = $derived(
    (catalog.ec2 || []).filter(
      (e) =>
        !q ||
        e.name.toLowerCase().includes(q) ||
        e.instanceId.toLowerCase().includes(q)
    )
  );
  let logList = $derived(
    (catalog.logGroups || []).filter(
      (g) => !q || g.name.toLowerCase().includes(q)
    )
  );

  function startDrag(event, payload) {
    event.dataTransfer.effectAllowed = "copy";
    event.dataTransfer.setData("application/x-yobuzo-widget", JSON.stringify(payload));
  }
</script>

<aside class="mon-catalog">
  <div class="mon-catalog-head">
    <div class="mon-catalog-title">{t("catalogTitle")}</div>
    <div class="mon-catalog-head-actions">
      <button
        type="button"
        class="btn btn-ghost btn-xs icon-btn"
        onclick={onRefresh}
        disabled={loading}
        title={loading ? t("scanning") : t("rescan")}
        aria-label={loading ? t("scanning") : t("rescan")}
      >
        <svg class:spin={loading} viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M21 12a9 9 0 1 1-2.64-6.36" />
          <path d="M21 3v6h-6" />
        </svg>
      </button>
      {#if onCollapse}
        <button
          type="button"
          class="btn btn-ghost btn-xs icon-btn"
          onclick={onCollapse}
          title={t("catalogCollapse")}
          aria-label={t("catalogCollapse")}
        >
          <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="4" width="18" height="16" rx="2" />
            <line x1="9" y1="4" x2="9" y2="20" />
            <polyline points="15 9 12 12 15 15" />
          </svg>
        </button>
      {/if}
    </div>
  </div>

  <input
    class="input mon-search"
    type="text"
    placeholder={t("catalogFilterPlaceholder")}
    bind:value={filter}
  />

  <div class="mon-catalog-scroll">
    <!-- Custom templates -->
    <div class="mon-cat-group">
      <div class="mon-cat-label">{t("customWidgets")}</div>

      <div
        class="mon-drag-item is-custom"
        draggable="true"
        ondragstart={(e) => startDrag(e, { template: "jvm_prometheus" })}
        role="button"
        tabindex="0"
        onclick={() => onAddResource?.({ template: "jvm_prometheus" })}
        onkeydown={(e) => e.key === "Enter" && onAddResource?.({ template: "jvm_prometheus" })}
      >
        <AwsServiceIcon type="jvm" size={20} />
        <div class="mon-drag-main">
          <span class="mon-drag-name">{t("jvmTitle")}</span>
          <span class="mon-drag-sub">{t("jvmSub")}</span>
        </div>
        <span class="mon-drag-plus">+</span>
      </div>

      <div
        class="mon-drag-item is-custom"
        draggable="true"
        ondragstart={(e) => startDrag(e, { template: "cloudwatch_logs", logGroup: "" })}
        role="button"
        tabindex="0"
        onclick={() => onAddResource?.({ template: "cloudwatch_logs", logGroup: "" })}
        onkeydown={(e) => e.key === "Enter" && onAddResource?.({ template: "cloudwatch_logs", logGroup: "" })}
      >
        <AwsServiceIcon type="logs" size={20} />
        <div class="mon-drag-main">
          <span class="mon-drag-name">{t("logsTitle")}</span>
          <span class="mon-drag-sub">{t("logsSub")}</span>
        </div>
        <span class="mon-drag-plus">+</span>
      </div>

      <div
        class="mon-drag-item is-custom"
        draggable="true"
        ondragstart={(e) => startDrag(e, { template: "api_latency", logGroup: "" })}
        role="button"
        tabindex="0"
        onclick={() => onAddResource?.({ template: "api_latency", logGroup: "" })}
        onkeydown={(e) => e.key === "Enter" && onAddResource?.({ template: "api_latency", logGroup: "" })}
      >
        <AwsServiceIcon type="api_latency" size={20} />
        <div class="mon-drag-main">
          <span class="mon-drag-name">{t("apiLatencyTitle")}</span>
          <span class="mon-drag-sub">{t("apiLatencySub")}</span>
        </div>
        <span class="mon-drag-plus">+</span>
      </div>

      <div
        class="mon-drag-item is-custom"
        draggable="true"
        ondragstart={(e) => startDrag(e, { template: "lambda_overview" })}
        role="button"
        tabindex="0"
        onclick={() => onAddResource?.({ template: "lambda_overview" })}
        onkeydown={(e) => e.key === "Enter" && onAddResource?.({ template: "lambda_overview" })}
      >
        <AwsServiceIcon type="lambda" size={20} />
        <div class="mon-drag-main">
          <span class="mon-drag-name">{t("lambdaTitle")}</span>
          <span class="mon-drag-sub">{t("lambdaSub")}</span>
        </div>
        <span class="mon-drag-plus">+</span>
      </div>

      <div
        class="mon-drag-item is-custom"
        draggable="true"
        ondragstart={(e) => startDrag(e, { template: "rds_internal" })}
        role="button"
        tabindex="0"
        onclick={() => onAddResource?.({ template: "rds_internal" })}
        onkeydown={(e) => e.key === "Enter" && onAddResource?.({ template: "rds_internal" })}
      >
        <AwsServiceIcon type="rds" size={20} />
        <div class="mon-drag-main">
          <span class="mon-drag-name">{t("rdsIntTitle")}</span>
          <span class="mon-drag-sub">{t("rdsIntSub")}</span>
        </div>
        <span class="mon-drag-plus">+</span>
      </div>
    </div>

    <!-- ECS -->
    <div class="mon-cat-group">
      <div class="mon-cat-label">
        <AwsServiceIcon type="ecs" size={14} />
        <span>Amazon ECS ({ecsList.length})</span>
      </div>
      {#if catalog.errors?.ecs}
        <div class="mon-cat-err">{catalog.errors.ecs}</div>
      {:else if ecsList.length === 0}
        <div class="mon-cat-empty">{loading ? t("scanning") : t("noEcs")}</div>
      {:else}
        {#each ecsList as svc (svc.serviceArn || svc.cluster + "/" + svc.serviceName)}
          <div
            class="mon-drag-item"
            draggable="true"
            ondragstart={(e) => startDrag(e, { template: "ecs_service", item: svc })}
            role="button"
            tabindex="0"
            onclick={() => onAddResource?.({ template: "ecs_service", item: svc })}
            onkeydown={(e) => e.key === "Enter" && onAddResource?.({ template: "ecs_service", item: svc })}
          >
            <AwsServiceIcon type="ecs" size={18} />
            <div class="mon-drag-main">
              <span class="mon-drag-name">{svc.serviceName}</span>
              <span class="mon-drag-sub">{svc.cluster} · {svc.runningCount}/{svc.desiredCount} · {svc.launchType}</span>
            </div>
            <span class="mon-drag-plus">+</span>
          </div>
        {/each}
      {/if}
    </div>

    <!-- RDS -->
    <div class="mon-cat-group">
      <div class="mon-cat-label">
        <AwsServiceIcon type="rds" size={14} />
        <span>Amazon RDS ({rdsList.length})</span>
      </div>
      {#if catalog.errors?.rds}
        <div class="mon-cat-err">{catalog.errors.rds}</div>
      {:else if rdsList.length === 0}
        <div class="mon-cat-empty">{loading ? t("scanning") : t("noRds")}</div>
      {:else}
        {#each rdsList as db (db.identifier)}
          <div
            class="mon-drag-item"
            draggable="true"
            ondragstart={(e) => startDrag(e, { template: "rds_instance", item: db })}
            role="button"
            tabindex="0"
            onclick={() => onAddResource?.({ template: "rds_instance", item: db })}
            onkeydown={(e) => e.key === "Enter" && onAddResource?.({ template: "rds_instance", item: db })}
          >
            <AwsServiceIcon type="rds" size={18} />
            <div class="mon-drag-main">
              <span class="mon-drag-name">{db.identifier}</span>
              <span class="mon-drag-sub">{db.instanceClass} · {db.engine} {db.engineVersion}</span>
            </div>
            <span class="mon-drag-plus">+</span>
          </div>
        {/each}
      {/if}
    </div>

    <!-- EC2 -->
    <div class="mon-cat-group">
      <div class="mon-cat-label">
        <AwsServiceIcon type="ec2" size={14} />
        <span>Amazon EC2 ({ec2List.length})</span>
      </div>
      {#if catalog.errors?.ec2}
        <div class="mon-cat-err">{catalog.errors.ec2}</div>
      {:else if ec2List.length === 0}
        <div class="mon-cat-empty">{loading ? t("scanning") : t("noEc2")}</div>
      {:else}
        {#each ec2List as inst (inst.instanceId)}
          <div
            class="mon-drag-item"
            draggable="true"
            ondragstart={(e) => startDrag(e, { template: "ec2_instance", item: inst })}
            role="button"
            tabindex="0"
            onclick={() => onAddResource?.({ template: "ec2_instance", item: inst })}
            onkeydown={(e) => e.key === "Enter" && onAddResource?.({ template: "ec2_instance", item: inst })}
          >
            <AwsServiceIcon type="ec2" size={18} />
            <div class="mon-drag-main">
              <span class="mon-drag-name">{inst.name}</span>
              <span class="mon-drag-sub">{inst.instanceId} · {inst.instanceType} · {inst.privateIp || inst.state}</span>
            </div>
            <span class="mon-drag-plus">+</span>
          </div>
        {/each}
      {/if}
    </div>

    <!-- CloudWatch Log Groups -->
    <div class="mon-cat-group">
      <div class="mon-cat-label">
        <AwsServiceIcon type="logs" size={14} />
        <span>CloudWatch Logs ({logList.length})</span>
      </div>
      {#if catalog.errors?.logGroups}
        <div class="mon-cat-err">{catalog.errors.logGroups}</div>
      {:else if logList.length === 0}
        <div class="mon-cat-empty">{loading ? t("scanning") : t("noLogs")}</div>
      {:else}
        {#each logList as lg (lg.name)}
          <div
            class="mon-drag-item"
            draggable="true"
            ondragstart={(e) => startDrag(e, { template: "cloudwatch_logs", logGroup: lg.name })}
            role="button"
            tabindex="0"
            onclick={() => onAddResource?.({ template: "cloudwatch_logs", logGroup: lg.name })}
            onkeydown={(e) => e.key === "Enter" && onAddResource?.({ template: "cloudwatch_logs", logGroup: lg.name })}
          >
            <AwsServiceIcon type={lg.name.startsWith("/aws/lambda/") ? "lambda" : "logs"} size={18} />
            <div class="mon-drag-main">
              <span class="mon-drag-name mono-text">{lg.name}</span>
              <span class="mon-drag-sub">
                {lg.retentionDays ? t("retentionDays", { days: lg.retentionDays }) : t("retentionForever")}
              </span>
            </div>
            <span class="mon-drag-plus">+</span>
          </div>
        {/each}
      {/if}
    </div>
  </div>
</aside>

<style>
  .mon-catalog {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--panel);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px;
    min-width: 0;
    position: sticky;
    top: 10px;
    max-height: calc(100vh - 115px);
  }
  .mon-catalog-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .mon-catalog-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 4px 6px;
  }
  .spin {
    animation: catSpin 0.9s linear infinite;
  }
  @keyframes catSpin {
    to { transform: rotate(360deg); }
  }
  .mon-catalog-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }
  .mon-search {
    width: 100%;
    font-size: 12px;
  }
  .mon-catalog-scroll {
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-right: 2px;
  }
  .mon-cat-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .mon-cat-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
  }
  .mon-cat-empty {
    font-size: 12px;
    color: var(--muted);
    padding: 4px 6px;
  }
  .mon-cat-err {
    font-size: 11px;
    color: var(--err);
    padding: 4px 6px;
    word-break: break-word;
  }
  .mon-drag-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 9px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--card);
    color: var(--text);
    cursor: grab;
    transition: border-color 0.15s, background 0.15s;
  }
  .mon-drag-item:hover {
    border-color: var(--accent);
    background: rgba(59, 130, 246, 0.1);
  }
  .mon-drag-item.is-custom {
    border-style: dashed;
  }
  .mon-drag-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .mon-drag-name {
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mon-drag-name.mono-text {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 11px;
  }
  .mon-drag-sub {
    font-size: 11px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mon-drag-plus {
    flex-shrink: 0;
    width: 20px;
    height: 20px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 14px;
    font-weight: 600;
    color: var(--accent);
    background: rgba(59, 130, 246, 0.14);
  }
</style>
