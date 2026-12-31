<script>
  import { onMount } from "svelte";

  let {
    locust,
    currentBaseUrl = "",
    onNotify,
  } = $props();

  let leftTab = $state("tasks"); // "tasks" | "script"
  let rightTab = $state("live"); // "live" | "reports"
  let expandedTaskId = $state("");
  let showInstallOpts = $state(false);
  let useSystemPy = $state(false);
  let mirrorUrl = $state("");
  let newScenarioName = $state("");
  let showNewScenario = $state(false);
  let compareIds = $state([]);
  let pyTextareaEl = $state(null);
  let pyGutterEl = $state(null);
  let pyHighlightEl = $state(null);
  let pyCopied = $state(false);

  const PY_KEYWORDS = new Set([
    "import", "from", "def", "class", "if", "elif", "else", "for", "in",
    "try", "except", "with", "as", "pass", "return", "not", "and", "or",
    "is", "True", "False", "None",
  ]);
  const PY_BUILTINS = new Set(["self", "isinstance", "dict", "list", "str", "int", "float", "Exception"]);

  function escPy(s) {
    return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  }

  function highlightPyLine(line) {
    if (!line) return " ";
    let out = "";
    let i = 0;
    const n = line.length;
    while (i < n) {
      const ch = line[i];
      if (ch === "#") {
        out += `<span class="py-comment">${escPy(line.slice(i))}</span>`;
        break;
      }
      if (ch === "@" && (i === 0 || /^\s+$/.test(line.slice(0, i)))) {
        const m = /^@[A-Za-z_][A-Za-z0-9_.]*/.exec(line.slice(i));
        if (m) {
          out += `<span class="py-deco">${escPy(m[0])}</span>`;
          i += m[0].length;
          continue;
        }
      }
      if (
        ch === '"' ||
        ch === "'" ||
        ((ch === "f" || ch === "r") && (line[i + 1] === '"' || line[i + 1] === "'"))
      ) {
        let start = i;
        if (ch === "f" || ch === "r") i++;
        const q = line[i];
        i++;
        while (i < n) {
          if (line[i] === "\\" && i + 1 < n) {
            i += 2;
            continue;
          }
          if (line[i] === q) {
            i++;
            break;
          }
          i++;
        }
        out += `<span class="py-str">${escPy(line.slice(start, i))}</span>`;
        continue;
      }
      if (/[0-9]/.test(ch) && (i === 0 || !/[A-Za-z0-9_]/.test(line[i - 1]))) {
        const m = /^\d+(?:\.\d+)?/.exec(line.slice(i));
        if (m) {
          out += `<span class="py-num">${escPy(m[0])}</span>`;
          i += m[0].length;
          continue;
        }
      }
      if (/[A-Za-z_]/.test(ch)) {
        const m = /^[A-Za-z_][A-Za-z0-9_]*/.exec(line.slice(i));
        if (m) {
          const word = m[0];
          if (PY_KEYWORDS.has(word)) {
            out += `<span class="py-kw">${escPy(word)}</span>`;
          } else if (PY_BUILTINS.has(word)) {
            out += `<span class="py-bi">${escPy(word)}</span>`;
          } else {
            out += escPy(word);
          }
          i += word.length;
          continue;
        }
      }
      out += escPy(ch);
      i++;
    }
    return out;
  }

  const pyLines = $derived(String(locust.effectiveScript || "").split(/\r?\n/));
  const pyHighlightHtml = $derived(
    pyLines.map((ln) => `<div class="py-line">${highlightPyLine(ln)}</div>`).join(""),
  );

  function syncPyScroll() {
    if (!pyTextareaEl) return;
    if (pyGutterEl) pyGutterEl.scrollTop = pyTextareaEl.scrollTop;
    if (pyHighlightEl) {
      pyHighlightEl.scrollTop = pyTextareaEl.scrollTop;
      pyHighlightEl.scrollLeft = pyTextareaEl.scrollLeft;
    }
  }

  async function copyPyScript() {
    try {
      await navigator.clipboard.writeText(locust.effectiveScript || "");
      pyCopied = true;
      setTimeout(() => (pyCopied = false), 1400);
    } catch {
      // ignore
    }
  }

  onMount(() => {
    locust.checkEnv().catch(() => {});
    locust.loadScenarios(currentBaseUrl);
    locust.loadReports();
    locust.refreshRunStatus();
  });

  const sc = $derived(locust.activeScenario);
  const rs = $derived(locust.runStatus);
  const env = $derived(locust.env);
  const summary = $derived(rs.summary || null);
  const timeline = $derived(Array.isArray(rs.timeline) ? rs.timeline : []);

  const isNonLocalHost = $derived.by(() => {
    const h = String(sc?.host || "").toLowerCase();
    if (!h) return false;
    return !h.includes("127.0.0.1") && !h.includes("localhost") && !h.includes("staging");
  });

  const failRatePct = $derived.by(() => {
    if (!summary || !summary.requests) return "0.0%";
    return `${((summary.failures / summary.requests) * 100).toFixed(1)}%`;
  });

  // SVG chart geometry for RPS + P95
  const chartData = $derived.by(() => {
    const pts = timeline;
    const W = 620;
    const H = 170;
    const padL = 38;
    const padR = 42;
    const padT = 14;
    const padB = 22;
    const innerW = W - padL - padR;
    const innerH = H - padT - padB;
    if (pts.length === 0) {
      return { W, H, padL, padR, padT, padB, innerW, innerH, rpsPath: "", p95Path: "", maxRps: 10, maxP95: 100, count: 0 };
    }
    const maxRps = Math.max(1, ...pts.map((p) => Number(p.rps) || 0)) * 1.15;
    const maxP95 = Math.max(10, ...pts.map((p) => Number(p.p95Ms) || 0)) * 1.15;
    const xAt = (i) => (pts.length === 1 ? padL + innerW / 2 : padL + (i / (pts.length - 1)) * innerW);
    const yRps = (v) => padT + innerH - (Math.max(0, v) / maxRps) * innerH;
    const yP95 = (v) => padT + innerH - (Math.max(0, v) / maxP95) * innerH;

    const rpsPath = pts
      .map((p, i) => `${i === 0 ? "M" : "L"}${xAt(i).toFixed(1)},${yRps(p.rps).toFixed(1)}`)
      .join(" ");
    const rpsArea =
      pts.length > 1
        ? `${rpsPath} L${xAt(pts.length - 1).toFixed(1)},${(padT + innerH).toFixed(1)} L${xAt(0).toFixed(1)},${(padT + innerH).toFixed(1)} Z`
        : "";
    const p95Path = pts
      .map((p, i) => `${i === 0 ? "M" : "L"}${xAt(i).toFixed(1)},${yP95(p.p95Ms).toFixed(1)}`)
      .join(" ");

    return { W, H, padL, padR, padT, padB, innerW, innerH, rpsPath, rpsArea, p95Path, maxRps, maxP95, count: pts.length };
  });

  const comparedReports = $derived(
    compareIds.map((id) => locust.reports.find((r) => r.id === id)).filter(Boolean),
  );

  async function handleStart() {
    if (!sc) return;
    if (!sc.tasks || sc.tasks.filter((t) => t.enabled !== false).length === 0) {
      onNotify?.("请先添加至少一个启用的 API 任务", "error");
      return;
    }
    if (isNonLocalHost) {
      const ok = window.confirm(`目标 Host 看起来是非本地/非 Staging 地址：\n${sc.host}\n\n确认要对其发起 ${sc.users} 并发压力测试吗？`);
      if (!ok) return;
    }
    try {
      await locust.startRun();
      rightTab = "live";
      onNotify?.("Locust 压测已启动", "success");
    } catch (err) {
      onNotify?.(`启动失败: ${err?.message || err}`, "error");
    }
  }

  async function handleStop() {
    try {
      await locust.stopRun();
      onNotify?.("已发送停止指令", "info");
    } catch (err) {
      onNotify?.(`停止失败: ${err?.message || err}`, "error");
    }
  }

  async function handleInstall() {
    try {
      await locust.installLocust({ useSystem: useSystemPy, mirrorUrl });
    } catch (err) {
      onNotify?.(`安装启动失败: ${err?.message || err}`, "error");
    }
  }

  function handleCreateScenario() {
    const name = newScenarioName.trim();
    if (!name) return;
    locust.createScenario(name, currentBaseUrl || sc?.host);
    newScenarioName = "";
    showNewScenario = false;
  }

  function toggleCompare(id) {
    if (compareIds.includes(id)) {
      compareIds = compareIds.filter((x) => x !== id);
    } else if (compareIds.length < 2) {
      compareIds = [...compareIds, id];
    } else {
      compareIds = [compareIds[1], id];
    }
  }

  function fmtTime(ms) {
    if (!ms) return "-";
    const d = new Date(ms);
    return d.toLocaleTimeString([], { hour12: false });
  }
</script>

<div class="lw-root">
  <!-- Environment & Scenario Bar -->
  <div class="lw-env-bar">
    <div class="lw-env-left">
      {#if env.locustFound}
        <span class="lw-env-pill ok" title={env.locustCmd}>
          <span class="lw-dot"></span>
          {env.locustVersion || "Locust"} ({env.mode === "venv" ? "插件隔离环境" : "系统环境"})
        </span>
      {:else}
        <span class="lw-env-pill warn">
          <span class="lw-dot"></span>
          {env.pythonFound ? `未安装 Locust (${env.pythonVersion})` : "未检测到 Python / Locust"}
        </span>
        <button
          type="button"
          class="lw-btn primary"
          disabled={locust.installing || !env.pythonFound}
          onclick={handleInstall}
        >
          {locust.installing ? "正在安装..." : "一键安装 Locust"}
        </button>
        <button
          type="button"
          class="lw-btn ghost"
          onclick={() => (showInstallOpts = !showInstallOpts)}
        >
          安装选项
        </button>
      {/if}
      <button
        type="button"
        class="lw-btn ghost"
        disabled={locust.envChecking}
        onclick={() => locust.checkEnv()}
        title="重新检测 Python 与 Locust"
      >
        {locust.envChecking ? "检测中..." : "刷新环境"}
      </button>
    </div>

    <div class="lw-env-right">
      <label class="lw-sc-select-wrap">
        <span>压测场景</span>
        <select
          class="lw-select"
          value={locust.activeScenarioId}
          onchange={(e) => (locust.activeScenarioId = e.currentTarget.value)}
        >
          {#each locust.scenarios as item (item.id)}
            <option value={item.id}>{item.name} ({item.tasks?.length || 0})</option>
          {/each}
        </select>
      </label>

      {#if showNewScenario}
        <input
          class="lw-input lw-sc-input"
          bind:value={newScenarioName}
          placeholder="场景名称..."
          onkeydown={(e) => e.key === "Enter" && handleCreateScenario()}
        />
        <button type="button" class="lw-btn primary" onclick={handleCreateScenario}>确定</button>
        <button type="button" class="lw-btn ghost" onclick={() => (showNewScenario = false)}>取消</button>
      {:else}
        <button type="button" class="lw-btn ghost" onclick={() => (showNewScenario = true)}>+ 新建</button>
        {#if locust.scenarios.length > 1}
          <button
            type="button"
            class="lw-btn ghost danger"
            onclick={() => locust.deleteScenario(locust.activeScenarioId)}
          >
            删除
          </button>
        {/if}
      {/if}
    </div>
  </div>

  {#if showInstallOpts || locust.installing || locust.installLogs.length > 0}
    <div class="lw-install-box">
      <div class="lw-install-opts">
        <label class="lw-check">
          <input type="checkbox" bind:checked={useSystemPy} />
          <span>安装到系统 Python（默认在插件专属 venv 隔离安装）</span>
        </label>
        <input
          class="lw-input lw-mirror-input"
          bind:value={mirrorUrl}
          placeholder="可选 pip 镜像源（如 https://pypi.tuna.tsinghua.edu.cn/simple）"
        />
        <button
          type="button"
          class="lw-btn ghost"
          onclick={() => (mirrorUrl = "https://pypi.tuna.tsinghua.edu.cn/simple")}
        >
          清华源
        </button>
      </div>
      {#if locust.installError}
        <div class="lw-install-err">⚠ {locust.installError}</div>
      {/if}
      {#if locust.installLogs.length > 0}
        <pre class="lw-install-log">{locust.installLogs.slice(-40).join("\n")}</pre>
      {/if}
    </div>
  {/if}

  <!-- Main 2-column Body -->
  <div class="lw-body">
    <!-- Left Column: Params + Tasks / Script -->
    <div class="lw-left">
      <div class="lw-card lw-card-cfg">
        <div class="lw-card-head">
          <strong class="lw-head-title"><span class="lw-accent-dot cfg"></span>压测配置</strong>
          {#if currentBaseUrl && sc?.host !== currentBaseUrl}
            <button
              type="button"
              class="lw-link-btn"
              onclick={() => locust.updateActiveScenario({ host: currentBaseUrl })}
            >
              同步 Playground Host
            </button>
          {/if}
        </div>
        <div class="lw-param-grid">
          <label class="lw-field lw-wide">
            <span>
              目标 Host
              {#if isNonLocalHost}<em class="lw-warn-tag">非本地/Staging</em>{/if}
            </span>
            <input
              class="lw-input lw-mono"
              value={sc?.host ?? ""}
              oninput={(e) => locust.updateActiveScenario({ host: e.currentTarget.value })}
              placeholder="http://127.0.0.1:40000"
            />
          </label>
          <label class="lw-field">
            <span>并发用户 (-u)</span>
            <input
              class="lw-input"
              type="number"
              min="1"
              max="5000"
              value={sc?.users ?? 10}
              oninput={(e) => locust.updateActiveScenario({ users: Number(e.currentTarget.value) || 1 })}
            />
          </label>
          <label class="lw-field">
            <span>每秒启动 (-r)</span>
            <input
              class="lw-input"
              type="number"
              min="1"
              max="1000"
              value={sc?.spawnRate ?? 2}
              oninput={(e) => locust.updateActiveScenario({ spawnRate: Number(e.currentTarget.value) || 1 })}
            />
          </label>
          <label class="lw-field">
            <span>持续时间 (-t)</span>
            <div class="lw-time-row">
              <input
                class="lw-input"
                value={sc?.runTime ?? "30s"}
                oninput={(e) => locust.updateActiveScenario({ runTime: e.currentTarget.value })}
              />
              {#each ["15s", "30s", "1m", "3m"] as preset}
                <button
                  type="button"
                  class="lw-chip"
                  class:active={sc?.runTime === preset}
                  onclick={() => locust.updateActiveScenario({ runTime: preset })}
                >
                  {preset}
                </button>
              {/each}
            </div>
          </label>
          <label class="lw-field">
            <span>思考时间 (秒)</span>
            <div class="lw-wait-row">
              <input
                class="lw-input"
                type="number"
                step="0.1"
                min="0"
                value={sc?.waitMin ?? 0.5}
                oninput={(e) => locust.updateActiveScenario({ waitMin: Number(e.currentTarget.value) || 0 })}
              />
              <span>~</span>
              <input
                class="lw-input"
                type="number"
                step="0.1"
                min="0"
                value={sc?.waitMax ?? 1.5}
                oninput={(e) => locust.updateActiveScenario({ waitMax: Number(e.currentTarget.value) || 0 })}
              />
            </div>
          </label>
        </div>
      </div>

      <!-- Left Sub-Tabs: Task List vs Script Preview -->
      <div class="lw-card lw-card-tasks lw-flex-card">
        <div class="lw-card-head">
          <div class="lw-tabs">
            <button type="button" class:active={leftTab === "tasks"} onclick={() => (leftTab = "tasks")}>
              任务编排 ({sc?.tasks?.length || 0})
            </button>
            <button type="button" class:active={leftTab === "script"} onclick={() => (leftTab = "script")}>
              locustfile.py
            </button>
          </div>
          <div class="lw-head-actions">
            {#if leftTab === "script"}
              <button type="button" class="lw-link-btn" onclick={copyPyScript}>
                {pyCopied ? "已复制" : "复制"}
              </button>
            {/if}
            {#if leftTab === "script" && sc?.useCustomScript}
              <button
                type="button"
                class="lw-link-btn"
                onclick={() => locust.updateActiveScenario({ useCustomScript: false, customScript: "" })}
              >
                恢复自动生成
              </button>
            {/if}
          </div>
        </div>

        {#if leftTab === "tasks"}
          <div class="lw-task-list">
            {#if !sc?.tasks || sc.tasks.length === 0}
              <div class="lw-empty">
                暂无压测任务。<br />
                在「API 调试」中送信成功（<code>2xx</code>）后，点击响应区的 <strong>+ 加入 Locust</strong> 即可自动添加到这里。
              </div>
            {:else}
              {#each sc.tasks as tk, idx (tk.id)}
                <div class="lw-task-card" class:disabled={tk.enabled === false} class:is-login={tk.isSetupLogin}>
                  <div class="lw-task-top">
                    <input
                      type="checkbox"
                      checked={tk.enabled !== false}
                      onchange={(e) => locust.updateTask(tk.id, { enabled: e.currentTarget.checked })}
                      title="启用/禁用此任务"
                    />
                    <span class="lw-method {String(tk.method || 'GET').toLowerCase()}">{tk.method}</span>
                    <span class="lw-path" title={tk.path}>{tk.path}</span>
                    {#if tk.isSetupLogin}
                      <span class="lw-login-tag" title="在压测开始时自动执行一次并提取 Token">on_start 登录</span>
                    {:else}
                      <label class="lw-weight" title="任务权重 @task(weight)">
                        <span>权重</span>
                        <input
                          type="number"
                          min="1"
                          max="100"
                          value={tk.weight ?? 1}
                          oninput={(e) => locust.updateTask(tk.id, { weight: Number(e.currentTarget.value) || 1 })}
                        />
                      </label>
                    {/if}
                    <button
                      type="button"
                      class="lw-mini-btn"
                      disabled={idx === 0}
                      onclick={() => locust.moveTask(idx, -1)}
                      title="上移"
                    >
                      ↑
                    </button>
                    <button
                      type="button"
                      class="lw-mini-btn"
                      disabled={idx === sc.tasks.length - 1}
                      onclick={() => locust.moveTask(idx, 1)}
                      title="下移"
                    >
                      ↓
                    </button>
                    <button
                      type="button"
                      class="lw-mini-btn"
                      onclick={() => (expandedTaskId = expandedTaskId === tk.id ? "" : tk.id)}
                      title="展开详情"
                    >
                      {expandedTaskId === tk.id ? "▾" : "▸"}
                    </button>
                    <button
                      type="button"
                      class="lw-mini-btn danger"
                      onclick={() => locust.removeTask(tk.id)}
                      title="删除任务"
                    >
                      ×
                    </button>
                  </div>

                  {#if expandedTaskId === tk.id}
                    <div class="lw-task-detail">
                      <label class="lw-check">
                        <input
                          type="checkbox"
                          checked={!!tk.isSetupLogin}
                          onchange={(e) => locust.updateTask(tk.id, { isSetupLogin: e.currentTarget.checked })}
                        />
                        <span>设为 <code>on_start</code> 前置登录（自动提取响应 Token 注入其他任务）</span>
                      </label>
                      {#if tk.isSetupLogin}
                        <div class="lw-detail-grid">
                          <label class="lw-field">
                            <span>Token 提取路径</span>
                            <input
                              class="lw-input lw-mono"
                              value={tk.tokenExtractPath ?? "token"}
                              placeholder="token / data.token"
                              oninput={(e) => locust.updateTask(tk.id, { tokenExtractPath: e.currentTarget.value })}
                            />
                          </label>
                          <label class="lw-field">
                            <span>注入 Header 名</span>
                            <input
                              class="lw-input lw-mono"
                              value={tk.tokenHeaderName ?? "Authorization"}
                              oninput={(e) => locust.updateTask(tk.id, { tokenHeaderName: e.currentTarget.value })}
                            />
                          </label>
                        </div>
                      {/if}
                      <label class="lw-field">
                        <span>Body JSON</span>
                        <textarea
                          class="lw-textarea"
                          rows="4"
                          value={typeof tk.body === "string" ? tk.body : JSON.stringify(tk.body ?? "", null, 2)}
                          oninput={(e) => {
                            const raw = e.currentTarget.value;
                            try {
                              locust.updateTask(tk.id, { body: JSON.parse(raw) });
                            } catch {
                              locust.updateTask(tk.id, { body: raw });
                            }
                          }}
                        ></textarea>
                      </label>
                    </div>
                  {/if}
                </div>
              {/each}
            {/if}
          </div>
        {:else}
          <div class="lw-py-shell">
            <div class="lw-py-gutter" bind:this={pyGutterEl} aria-hidden="true">
              {#each pyLines as _, idx}
                <div class="lw-py-ln">{idx + 1}</div>
              {/each}
            </div>
            <div class="lw-py-code">
              <pre class="lw-py-pre" bind:this={pyHighlightEl} aria-hidden="true">{@html pyHighlightHtml}</pre>
              <textarea
                bind:this={pyTextareaEl}
                class="lw-py-textarea"
                spellcheck="false"
                wrap="off"
                value={locust.effectiveScript}
                onscroll={syncPyScroll}
                oninput={(e) =>
                  locust.updateActiveScenario({
                    useCustomScript: true,
                    customScript: e.currentTarget.value,
                  })}
              ></textarea>
            </div>
          </div>
        {/if}
      </div>
    </div>

    <!-- Right Column: Run Controls, KPIs, Live Chart, Table, Reports -->
    <div class="lw-right">
      <div class="lw-run-bar">
        <div class="lw-run-left">
          {#if rs.running}
            <button type="button" class="lw-btn stop" onclick={handleStop}>■ 停止压测</button>
          {:else}
            <button
              type="button"
              class="lw-btn run"
              disabled={!env.locustFound}
              onclick={handleStart}
            >
              ▶ 开始压测 (Headless)
            </button>
          {/if}
          <span class="lw-status-pill {rs.status}">
            {rs.running ? "运行中..." : rs.status === "completed" ? "已完成" : rs.status === "stopped" ? "已停止" : rs.status === "failed" ? "失败" : "就绪"}
          </span>
        </div>

        <div class="lw-tabs">
          <button type="button" class:active={rightTab === "live"} onclick={() => (rightTab = "live")}>
            实时监控
          </button>
          <button type="button" class:active={rightTab === "reports"} onclick={() => (rightTab = "reports")}>
            历史报告 ({locust.reports.length})
          </button>
        </div>
      </div>

      {#if rightTab === "live"}
        <!-- 4 KPI Cards -->
        <div class="lw-kpis">
          <div class="lw-kpi kpi-req">
            <span class="lw-kpi-label">总请求数</span>
            <strong class="lw-kpi-val">{summary?.requests ?? 0}</strong>
            <span class="lw-kpi-sub">并发 {rs.running ? rs.users : (sc?.users ?? 0)}u · {rs.runTime || sc?.runTime || "-"}</span>
          </div>
          <div class="lw-kpi kpi-rps">
            <span class="lw-kpi-label">当前 RPS</span>
            <strong class="lw-kpi-val accent">{(summary?.rps ?? 0).toFixed(1)}</strong>
            <span class="lw-kpi-sub">req/s 吞吐</span>
          </div>
          <div class="lw-kpi" class:kpi-err={(summary?.failures ?? 0) > 0} class:kpi-ok={(summary?.failures ?? 0) === 0}>
            <span class="lw-kpi-label">失败数 / 失败率</span>
            <strong class="lw-kpi-val" class:err={(summary?.failures ?? 0) > 0} class:ok={(summary?.failures ?? 0) === 0}>
              {summary?.failures ?? 0} <small>({failRatePct})</small>
            </strong>
            <span class="lw-kpi-sub">{(summary?.failures ?? 0) === 0 ? "全部请求正常" : "存在失败请求"}</span>
          </div>
          <div class="lw-kpi kpi-lat">
            <span class="lw-kpi-label">P95 / Avg 耗时</span>
            <strong class="lw-kpi-val">
              {Math.round(summary?.p95Ms ?? 0)}ms <small>/ {Math.round(summary?.avgMs ?? 0)}ms</small>
            </strong>
            <span class="lw-kpi-sub">Min {Math.round(summary?.minMs ?? 0)}ms · Max {Math.round(summary?.maxMs ?? 0)}ms</span>
          </div>
        </div>

        <!-- SVG Live Trend Chart -->
        <div class="lw-card">
          <div class="lw-card-head">
            <strong>RPS & P95 响应耗时趋势</strong>
            <div class="lw-legend">
              <span class="lw-leg rps">● RPS (左轴)</span>
              <span class="lw-leg p95">● P95 ms (右轴)</span>
            </div>
          </div>
          {#if chartData.count === 0}
            <div class="lw-chart-empty">启动压测后将每 1~2 秒刷新一次 RPS 与 P95 实时曲线</div>
          {:else}
            <svg class="lw-svg" viewBox="0 0 {chartData.W} {chartData.H}" preserveAspectRatio="none">
              <defs>
                <linearGradient id="lwRpsGrad" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stop-color="#3b82f6" stop-opacity="0.24" />
                  <stop offset="100%" stop-color="#3b82f6" stop-opacity="0.01" />
                </linearGradient>
              </defs>
              {#each [0.25, 0.5, 0.75] as ratio}
                <line
                  x1={chartData.padL}
                  y1={chartData.padT + chartData.innerH * ratio}
                  x2={chartData.W - chartData.padR}
                  y2={chartData.padT + chartData.innerH * ratio}
                  stroke="currentColor"
                  stroke-opacity="0.08"
                  stroke-dasharray="3 3"
                />
              {/each}
              <line x1={chartData.padL} y1={chartData.padT} x2={chartData.padL} y2={chartData.H - chartData.padB} stroke="currentColor" stroke-opacity="0.18" />
              <line x1={chartData.padL} y1={chartData.H - chartData.padB} x2={chartData.W - chartData.padR} y2={chartData.H - chartData.padB} stroke="currentColor" stroke-opacity="0.18" />
              <text x={chartData.padL - 4} y={chartData.padT + 8} text-anchor="end" font-size="9" fill="#3b82f6">{chartData.maxRps.toFixed(0)}</text>
              <text x={chartData.padL - 4} y={chartData.H - chartData.padB} text-anchor="end" font-size="9" fill="currentColor" opacity="0.45">0</text>
              <text x={chartData.W - chartData.padR + 4} y={chartData.padT + 8} text-anchor="start" font-size="9" fill="#f59e0b">{chartData.maxP95.toFixed(0)}ms</text>
              {#if chartData.rpsArea}
                <path d={chartData.rpsArea} fill="url(#lwRpsGrad)" />
              {/if}
              <path d={chartData.rpsPath} fill="none" stroke="#3b82f6" stroke-width="2.2" stroke-linejoin="round" />
              <path d={chartData.p95Path} fill="none" stroke="#f59e0b" stroke-width="1.8" stroke-dasharray="4 2" stroke-linejoin="round" />
            </svg>
          {/if}
        </div>

        <!-- Endpoint Stats Table -->
        <div class="lw-card lw-table-card">
          <div class="lw-card-head">
            <strong>接口明细统计</strong>
          </div>
          <div class="lw-table-wrap">
            <table class="lw-table">
              <thead>
                <tr>
                  <th>接口</th>
                  <th>请求</th>
                  <th>失败</th>
                  <th>RPS</th>
                  <th>Avg</th>
                  <th>P50</th>
                  <th>P95</th>
                  <th>P99</th>
                </tr>
              </thead>
              <tbody>
                {#if !rs.endpointStats || rs.endpointStats.length === 0}
                  <tr><td colspan="8" class="lw-td-empty">暂无统计数据</td></tr>
                {:else}
                  {#each rs.endpointStats as row}
                    {@const cleanName = row.name.replace(new RegExp(`^${row.method}\\s+`, "i"), "")}
                    <tr>
                      <td class="lw-mono">
                        <span class="lw-method {String(row.method || 'GET').toLowerCase()}">{row.method}</span>
                        <span class="lw-ep-path">{cleanName}</span>
                      </td>
                      <td>{row.requests}</td>
                      <td class:err={row.failures > 0}>{row.failures}</td>
                      <td class="accent">{row.rps.toFixed(1)}</td>
                      <td>{Math.round(row.avgMs)}ms</td>
                      <td>{Math.round(row.p50Ms)}ms</td>
                      <td>{Math.round(row.p95Ms)}ms</td>
                      <td>{Math.round(row.p99Ms)}ms</td>
                    </tr>
                  {/each}
                {/if}
              </tbody>
            </table>
          </div>
        </div>

        <!-- Live Logs -->
        <div class="lw-card">
          <div class="lw-card-head">
            <strong>运行日志</strong>
          </div>
          <pre class="lw-run-log">{(rs.logs || []).slice(-60).join("\n") || "等待运行输出..."}</pre>
        </div>
      {:else}
        <!-- Phase 2: Historical Reports & Comparison -->
        {#if comparedReports.length === 2}
          {@const a = comparedReports[0]}
          {@const b = comparedReports[1]}
          <div class="lw-card">
            <div class="lw-card-head">
              <strong>压测报告对比</strong>
              <button type="button" class="lw-link-btn" onclick={() => (compareIds = [])}>清空对比</button>
            </div>
            <table class="lw-table">
              <thead>
                <tr>
                  <th>指标</th>
                  <th>{a.scenarioName} ({fmtTime(a.startedAt)})</th>
                  <th>{b.scenarioName} ({fmtTime(b.startedAt)})</th>
                  <th>差异 (B - A)</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>总请求 / 并发</td>
                  <td>{a.totalRequests} ({a.users}u)</td>
                  <td>{b.totalRequests} ({b.users}u)</td>
                  <td>{b.totalRequests - a.totalRequests >= 0 ? "+" : ""}{b.totalRequests - a.totalRequests}</td>
                </tr>
                <tr>
                  <td>RPS</td>
                  <td>{a.rps.toFixed(1)}</td>
                  <td>{b.rps.toFixed(1)}</td>
                  <td class:ok={b.rps >= a.rps} class:err={b.rps < a.rps}>
                    {b.rps - a.rps >= 0 ? "+" : ""}{(b.rps - a.rps).toFixed(1)}
                  </td>
                </tr>
                <tr>
                  <td>P95 耗时</td>
                  <td>{Math.round(a.p95Ms)}ms</td>
                  <td>{Math.round(b.p95Ms)}ms</td>
                  <td class:ok={b.p95Ms <= a.p95Ms} class:err={b.p95Ms > a.p95Ms}>
                    {b.p95Ms - a.p95Ms >= 0 ? "+" : ""}{Math.round(b.p95Ms - a.p95Ms)}ms
                  </td>
                </tr>
                <tr>
                  <td>失败数</td>
                  <td>{a.totalFailures}</td>
                  <td>{b.totalFailures}</td>
                  <td>{b.totalFailures - a.totalFailures >= 0 ? "+" : ""}{b.totalFailures - a.totalFailures}</td>
                </tr>
              </tbody>
            </table>
          </div>
        {/if}

        <div class="lw-card lw-flex-card">
          <div class="lw-card-head">
            <strong>历史压测记录（勾选任意 2 条可对比）</strong>
          </div>
          <div class="lw-report-list">
            {#if locust.reports.length === 0}
              <div class="lw-empty">暂无历史压测记录</div>
            {:else}
              {#each locust.reports as rep (rep.id)}
                <div class="lw-report-row">
                  <input
                    type="checkbox"
                    checked={compareIds.includes(rep.id)}
                    onchange={() => toggleCompare(rep.id)}
                    title="选择加入对比"
                  />
                  <div class="lw-report-info">
                    <strong>{rep.scenarioName}</strong>
                    <span class="lw-mono">{rep.host} · {rep.users}u / {rep.runTime} · {fmtTime(rep.startedAt)}</span>
                  </div>
                  <div class="lw-report-metrics">
                    <span>{rep.totalRequests} req</span>
                    <span class="accent">{rep.rps.toFixed(1)} RPS</span>
                    <span>P95 {Math.round(rep.p95Ms)}ms</span>
                    <span class:err={rep.totalFailures > 0}>{rep.totalFailures} fail</span>
                  </div>
                  <button
                    type="button"
                    class="lw-mini-btn danger"
                    onclick={() => locust.deleteReport(rep.id)}
                    title="删除报告"
                  >
                    ×
                  </button>
                </div>
              {/each}
            {/if}
          </div>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .lw-root {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    overflow: hidden;
  }

  .lw-env-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    padding: 8px 12px;
    background: var(--pg-surface);
    border: 1px solid var(--pg-border);
    border-radius: 8px;
    flex-shrink: 0;
  }

  .lw-env-left,
  .lw-env-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .lw-env-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    padding: 3px 9px;
    border-radius: 999px;
    border: 1px solid var(--pg-border);
    background: var(--pg-surface-2);
  }

  .lw-env-pill.ok {
    border-color: rgba(16, 185, 129, 0.4);
    color: #10b981;
  }

  .lw-env-pill.warn {
    border-color: rgba(245, 158, 11, 0.4);
    color: #f59e0b;
  }

  .lw-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: currentColor;
  }

  .lw-sc-select-wrap {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--pg-muted);
  }

  .lw-select,
  .lw-input {
    background: var(--pg-bg);
    color: var(--pg-text);
    border: 1px solid var(--pg-border);
    border-radius: 6px;
    padding: 4px 8px;
    font-size: 12px;
    outline: none;
  }

  .lw-sc-input {
    width: 130px;
  }

  .lw-btn {
    border: 1px solid var(--pg-border);
    background: var(--pg-surface-2);
    color: var(--pg-text);
    border-radius: 6px;
    padding: 4px 10px;
    font-size: 12px;
    cursor: pointer;
  }

  .lw-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .lw-btn.primary {
    background: #2563eb;
    border-color: #2563eb;
    color: #ffffff;
  }

  .lw-btn.run {
    background: #10b981;
    border-color: #10b981;
    color: #ffffff;
    font-weight: 600;
  }

  .lw-btn.stop {
    background: #ef4444;
    border-color: #ef4444;
    color: #ffffff;
    font-weight: 600;
  }

  .lw-btn.danger {
    color: #ef4444;
  }

  .lw-install-box {
    background: var(--pg-surface);
    border: 1px solid var(--pg-border);
    border-radius: 8px;
    padding: 8px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex-shrink: 0;
  }

  .lw-install-opts {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .lw-mirror-input {
    flex: 1;
    min-width: 240px;
  }

  .lw-install-err {
    color: #ef4444;
    font-size: 12px;
  }

  .lw-install-log,
  .lw-run-log {
    margin: 0;
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--pg-bg);
    border: 1px solid var(--pg-border);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    line-height: 1.45;
    max-height: 120px;
    overflow: auto;
    white-space: pre-wrap;
  }

  .lw-body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(360px, 42%) minmax(0, 1fr);
    gap: 10px;
  }

  .lw-left,
  .lw-right {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
  }

  .lw-card {
    background: var(--pg-surface);
    border: 1px solid var(--pg-border);
    border-radius: 10px;
    padding: 11px 13px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    box-shadow: 0 2px 8px rgba(15, 23, 42, 0.04);
  }

  .lw-flex-card {
    flex: 1;
    min-height: 180px;
  }

  .lw-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 12.5px;
  }

  .lw-link-btn {
    border: none;
    background: transparent;
    color: #3b82f6;
    font-size: 11.5px;
    cursor: pointer;
    padding: 0;
  }

  .lw-param-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px 10px;
  }

  .lw-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11px;
    color: var(--pg-muted);
  }

  .lw-wide {
    grid-column: 1 / -1;
  }

  .lw-warn-tag {
    font-style: normal;
    margin-left: 6px;
    padding: 0 5px;
    border-radius: 4px;
    background: rgba(245, 158, 11, 0.16);
    color: #f59e0b;
    font-size: 10px;
  }

  .lw-time-row,
  .lw-wait-row {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .lw-time-row .lw-input,
  .lw-wait-row .lw-input {
    width: 58px;
  }

  .lw-chip {
    border: 1px solid var(--pg-border);
    background: var(--pg-surface-2);
    color: var(--pg-muted);
    font-size: 10.5px;
    padding: 2px 6px;
    border-radius: 4px;
    cursor: pointer;
  }

  .lw-chip.active {
    border-color: #3b82f6;
    color: #3b82f6;
  }

  .lw-tabs {
    display: inline-flex;
    gap: 4px;
  }

  .lw-tabs button {
    border: 1px solid var(--pg-border);
    background: var(--pg-surface-2);
    color: var(--pg-muted);
    font-size: 11.5px;
    padding: 3px 9px;
    border-radius: 5px;
    cursor: pointer;
  }

  .lw-tabs button.active {
    background: #2563eb;
    border-color: #2563eb;
    color: #ffffff;
  }

  .lw-task-list {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .lw-task-card {
    border: 1px solid var(--pg-border);
    border-radius: 7px;
    padding: 6px 8px;
    background: var(--pg-bg);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .lw-task-card.disabled {
    opacity: 0.5;
  }

  .lw-task-card.is-login {
    border-left: 3px solid #f59e0b;
  }

  .lw-task-top {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
  }

  .lw-method {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 10px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 4px;
    background: rgba(59, 130, 246, 0.16);
    color: #60a5fa;
  }

  .lw-method.post {
    background: rgba(16, 185, 129, 0.16);
    color: #34d399;
  }

  .lw-method.delete {
    background: rgba(239, 68, 68, 0.16);
    color: #f87171;
  }

  .lw-path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .lw-login-tag {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: 999px;
    background: rgba(245, 158, 11, 0.18);
    color: #f59e0b;
  }

  .lw-weight {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 10.5px;
    color: var(--pg-muted);
  }

  .lw-weight input {
    width: 38px;
    padding: 1px 4px;
    font-size: 11px;
    background: var(--pg-surface);
    color: var(--pg-text);
    border: 1px solid var(--pg-border);
    border-radius: 4px;
  }

  .lw-mini-btn {
    border: 1px solid var(--pg-border);
    background: var(--pg-surface);
    color: var(--pg-text);
    width: 20px;
    height: 20px;
    border-radius: 4px;
    font-size: 11px;
    cursor: pointer;
    padding: 0;
  }

  .lw-mini-btn.danger {
    color: #ef4444;
  }

  .lw-mini-btn:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  .lw-task-detail {
    padding-top: 6px;
    border-top: 1px dashed var(--pg-border);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .lw-detail-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }

  .lw-textarea,
  .lw-script-editor {
    width: 100%;
    box-sizing: border-box;
    background: var(--pg-bg);
    color: var(--pg-text);
    border: 1px solid var(--pg-border);
    border-radius: 6px;
    padding: 8px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
    line-height: 1.45;
    resize: vertical;
  }

  .lw-script-editor {
    flex: 1;
    min-height: 260px;
    resize: none;
  }

  .lw-check {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    cursor: pointer;
  }

  .lw-mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .lw-empty,
  .lw-chart-empty {
    padding: 24px 12px;
    text-align: center;
    color: var(--pg-muted);
    font-size: 12px;
    line-height: 1.6;
  }

  .lw-run-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 12px;
    background: var(--pg-surface);
    border: 1px solid var(--pg-border);
    border-radius: 8px;
  }

  .lw-run-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .lw-status-pill {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--pg-surface-2);
    color: var(--pg-muted);
  }

  .lw-status-pill.running {
    background: rgba(16, 185, 129, 0.16);
    color: #10b981;
  }

  .lw-status-pill.completed {
    background: rgba(59, 130, 246, 0.16);
    color: #60a5fa;
  }

  .lw-status-pill.failed {
    background: rgba(239, 68, 68, 0.16);
    color: #ef4444;
  }

  .lw-kpis {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }

  .lw-kpi {
    background: var(--pg-surface);
    border: 1px solid var(--pg-border);
    border-top: 3px solid var(--pg-border);
    border-radius: 9px;
    padding: 9px 12px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    box-shadow: 0 2px 8px rgba(15, 23, 42, 0.04);
  }

  .lw-kpi.kpi-req {
    border-top-color: #6366f1;
  }

  .lw-kpi.kpi-rps {
    border-top-color: #3b82f6;
  }

  .lw-kpi.kpi-ok {
    border-top-color: #10b981;
  }

  .lw-kpi.kpi-err {
    border-top-color: #ef4444;
    background: rgba(239, 68, 68, 0.04);
  }

  .lw-kpi.kpi-lat {
    border-top-color: #f59e0b;
  }

  .lw-kpi-label {
    font-size: 11px;
    color: var(--pg-muted);
    font-weight: 500;
  }

  .lw-kpi-val {
    font-size: 18px;
    line-height: 1.2;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .lw-kpi-sub {
    font-size: 10.5px;
    color: var(--pg-muted);
  }

  .lw-ep-path {
    margin-left: 6px;
  }

  .lw-kpi-val small {
    font-size: 11px;
    font-weight: 400;
    color: var(--pg-muted);
  }

  .lw-kpi-val.accent,
  .accent {
    color: #3b82f6;
  }

  .lw-kpi-val.err,
  .err {
    color: #ef4444;
  }

  .ok {
    color: #10b981;
  }

  .lw-legend {
    display: flex;
    gap: 10px;
    font-size: 11px;
  }

  .lw-leg.rps {
    color: #3b82f6;
  }

  .lw-leg.p95 {
    color: #f59e0b;
  }

  .lw-svg {
    width: 100%;
    height: 150px;
    display: block;
  }

  .lw-table-wrap {
    overflow: auto;
    max-height: 200px;
  }

  .lw-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 11.5px;
  }

  .lw-table th,
  .lw-table td {
    padding: 5px 8px;
    border-bottom: 1px solid var(--pg-border);
    text-align: left;
  }

  .lw-table th {
    color: var(--pg-muted);
    font-weight: 600;
  }

  .lw-td-empty {
    text-align: center !important;
    color: var(--pg-muted);
    padding: 16px !important;
  }

  .lw-report-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
  }

  .lw-report-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    border: 1px solid var(--pg-border);
    border-radius: 7px;
    background: var(--pg-bg);
    font-size: 11.5px;
  }

  .lw-report-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .lw-report-info span {
    font-size: 10.5px;
    color: var(--pg-muted);
  }

  .lw-report-metrics {
    display: flex;
    align-items: center;
    gap: 10px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
  }

  .lw-card-cfg {
    border-left: 3px solid #3b82f6;
  }

  .lw-card-tasks {
    border-left: 3px solid #8b5cf6;
  }

  .lw-head-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .lw-accent-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .lw-accent-dot.cfg {
    background: #3b82f6;
  }

  .lw-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }

  .lw-py-shell {
    flex: 1;
    min-height: 280px;
    display: flex;
    border: 1px solid var(--pg-border);
    border-radius: 7px;
    overflow: hidden;
    background: #0b0e14;
    color: #e2e8f0;
    --py-kw: #c084fc;
    --py-bi: #38bdf8;
    --py-deco: #fbbf24;
    --py-str: #86efac;
    --py-num: #fb923c;
    --py-comment: #64748b;
  }

  @media (prefers-color-scheme: light) {
    .lw-py-shell {
      background: #f8fafc;
      color: #0f172a;
      --py-kw: #7c3aed;
      --py-bi: #0284c7;
      --py-deco: #b45309;
      --py-str: #15803d;
      --py-num: #c2410c;
      --py-comment: #94a3b8;
    }
  }

  .lw-py-gutter {
    width: 36px;
    flex-shrink: 0;
    padding: 8px 0;
    text-align: right;
    border-right: 1px solid var(--pg-border);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
    line-height: 19px;
    color: var(--py-comment);
    overflow: hidden;
    user-select: none;
  }

  .lw-py-ln {
    padding-right: 6px;
  }

  .lw-py-code {
    flex: 1;
    min-width: 0;
    position: relative;
    overflow: hidden;
  }

  .lw-py-pre,
  .lw-py-textarea {
    position: absolute;
    inset: 0;
    margin: 0;
    padding: 8px 10px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
    line-height: 19px;
    tab-size: 4;
    border: none;
    outline: none;
    box-sizing: border-box;
    white-space: pre;
    overflow: auto;
  }

  .lw-py-pre {
    pointer-events: none;
  }

  .lw-py-textarea {
    background: transparent;
    color: transparent;
    caret-color: currentColor;
    resize: none;
  }

  .lw-py-textarea::selection {
    background: rgba(59, 130, 246, 0.3);
  }

  :global(.py-line) {
    min-height: 19px;
  }
  :global(.py-kw) {
    color: var(--py-kw);
    font-weight: 600;
  }
  :global(.py-bi) {
    color: var(--py-bi);
  }
  :global(.py-deco) {
    color: var(--py-deco);
    font-weight: 600;
  }
  :global(.py-str) {
    color: var(--py-str);
  }
  :global(.py-num) {
    color: var(--py-num);
  }
  :global(.py-comment) {
    color: var(--py-comment);
    font-style: italic;
  }
</style>
