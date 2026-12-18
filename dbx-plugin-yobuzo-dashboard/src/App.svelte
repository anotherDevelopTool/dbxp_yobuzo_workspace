<script>
  import { onDestroy, onMount } from "svelte";
  import AwsSsoSection from "./components/AwsSsoSection.svelte";
  import ConfigModal from "./components/ConfigModal.svelte";
  import FirebaseSection from "./components/FirebaseSection.svelte";
  import QrSection from "./components/QrSection.svelte";
  import SfOrgsSection from "./components/SfOrgsSection.svelte";
  import SsmTunnelSection from "./components/SsmTunnelSection.svelte";

  let activePage = $state("aws");
  let connectionId = $state("");
  let connectionScope = $state(null);
  let configPath = $state("");
  let rawYaml = $state("");
  let config = $state({
    version: 1,
    settings: { awsPollIntervalSec: 60 },
    layout: { columns: 12, gap: 16, sections: [] },
    presets: { awsProfiles: [], ssmTunnels: [], salesforce: {} },
  });

  let awsProfiles = $state([]);
  let selectedProfile = $state("");
  let awsLoading = $state(false);
  let verifyingMap = $state({});

  let ssmTunnels = $state([]);
  let ssmBusyMap = $state({});
  let ssmProxies = $state([]);
  let proxyBusy = $state(false);

  let sfOrgs = $state([]);
  let sfLoading = $state(false);
  let sfBusyTarget = $state("");

  let firebaseEnvs = $state([]);
  let firebaseLoading = $state(false);

  let configModalOpen = $state(false);
  let configSaving = $state(false);
  let collapsedMap = $state({});
  let toast = $state(null);
  let toastTimer = 0;
  let pollTimer = 0;

  function showToast(message, type = "info") {
    clearTimeout(toastTimer);
    toast = { message, type };
    toastTimer = setTimeout(() => {
      toast = null;
    }, 4000);
  }

  function errMsg(err) {
    if (!err) return "未知错误";
    if (typeof err === "string") return err;
    return err.message || JSON.stringify(err);
  }

  async function invoke(method, params = {}) {
    const plainParams = JSON.parse(JSON.stringify(params ?? {}));
    return window.dbxPlugin.invoke(method, plainParams);
  }

  async function loadConfig() {
    const res = await invoke("dashboard/config/get");
    configPath = res.path || "";
    rawYaml = res.rawYaml || "";
    config = res.config || config;
    const nextCollapsed = { ...collapsedMap };
    for (const sec of config.layout?.sections || []) {
      if (nextCollapsed[sec.id] === undefined) {
        nextCollapsed[sec.id] = Boolean(sec.collapsed);
      }
    }
    collapsedMap = nextCollapsed;
  }

  async function loadScope() {
    if (!connectionId) {
      connectionScope = null;
      return;
    }
    try {
      const res = await invoke("dashboard/connection/scope", { connectionId });
      connectionScope = res.scope || null;
    } catch {
      connectionScope = null;
    }
  }

  function updateHostTitle() {
    if (typeof window.dbxPlugin?.setTitle !== "function") return;
    if (activePage === "firebase") {
      const base = connectionScope?.name || "Firebase 推送";
      if (firebaseEnvs.length > 0) {
        window.dbxPlugin.setTitle(`${base} (${firebaseEnvs.length})`).catch(() => {});
      }
    } else if (activePage === "sf") {
      const base = connectionScope?.name || "Salesforce 组织";
      const okCount = sfOrgs.filter(
        (o) => (o.connectedStatus || "").toLowerCase() === "connected"
      ).length;
      if (sfOrgs.length > 0) {
        window.dbxPlugin.setTitle(`${base} (${okCount}/${sfOrgs.length})`).catch(() => {});
      }
    } else {
      const base = connectionScope?.name || "AWS 环境";
      const okCount = awsProfiles.filter((p) => p.status === "valid").length;
      if (awsProfiles.length > 0) {
        window.dbxPlugin.setTitle(`${base} (${okCount}/${awsProfiles.length})`).catch(() => {});
      }
    }
  }

  async function loadAwsProfiles() {
    awsLoading = true;
    try {
      const res = await invoke("dashboard/aws/profiles", { connectionId });
      awsProfiles = res.profiles || [];
      if (
        awsProfiles.length > 0 &&
        (!selectedProfile || !awsProfiles.some((p) => p.name === selectedProfile))
      ) {
        selectedProfile = awsProfiles[0].name;
      }
      updateHostTitle();
    } catch (err) {
      showToast(`加载 AWS Profile 失败: ${errMsg(err)}`, "error");
    } finally {
      awsLoading = false;
    }
  }

  async function loadSsmTunnels() {
    try {
      const res = await invoke("dashboard/ssm/list", { connectionId });
      ssmTunnels = res.tunnels || [];
    } catch (err) {
      showToast(`加载 SSM 隧道失败: ${errMsg(err)}`, "error");
    }
  }

  async function loadProxies() {
    try {
      const res = await invoke("dashboard/proxy/list");
      ssmProxies = res.proxies || [];
    } catch {
      // Ignore silent poll errors
    }
  }

  async function handleProxyStart({ proxyPort, tunnel }) {
    proxyBusy = true;
    try {
      await invoke("dashboard/proxy/start", { proxyPort: Number(proxyPort), tunnel });
      showToast(`按需代理已开启，正在监听 127.0.0.1:${proxyPort} 等待 MySQL 连接`, "success");
      await Promise.all([loadProxies(), loadSsmTunnels()]);
    } catch (err) {
      showToast(`开启代理失败: ${errMsg(err)}`, "error");
    } finally {
      proxyBusy = false;
    }
  }

  async function handleProxyStop(proxyPort) {
    proxyBusy = true;
    try {
      await invoke("dashboard/proxy/stop", { proxyPort: Number(proxyPort) });
      showToast(`已停止代理端口 ${proxyPort}`, "success");
      await Promise.all([loadProxies(), loadSsmTunnels()]);
    } catch (err) {
      showToast(`停止代理失败: ${errMsg(err)}`, "error");
    } finally {
      proxyBusy = false;
    }
  }

  async function loadSfOrgs(skipConnectionStatus = true) {
    sfLoading = true;
    try {
      const res = await invoke("dashboard/sf/orgs", {
        skipConnectionStatus,
        connectionId,
      });
      sfOrgs = res.orgs || [];
      updateHostTitle();
    } catch (err) {
      showToast(`加载 Salesforce 组织失败: ${errMsg(err)}`, "error");
    } finally {
      sfLoading = false;
    }
  }

  async function loadFirebaseEnvs() {
    firebaseLoading = true;
    try {
      const res = await invoke("dashboard/firebase/envs", { connectionId });
      firebaseEnvs = res.envs || [];
      updateHostTitle();
    } catch (err) {
      showToast(`加载 Firebase 环境失败: ${errMsg(err)}`, "error");
    } finally {
      firebaseLoading = false;
    }
  }

  async function handleFirebaseFetchToken(env) {
    try {
      return await invoke("dashboard/firebase/token", {
        connectionId,
        credentialPath: env.credentialPath,
        envName: env.envName,
      });
    } catch (err) {
      return {
        success: false,
        error: errMsg(err),
        logs: [{ timestamp: new Date().toTimeString().slice(0, 8), level: "ERROR", message: errMsg(err) }],
      };
    }
  }

  async function handleFirebaseSend({ env, accessToken, url, payload }) {
    try {
      return await invoke("dashboard/firebase/send", {
        connectionId,
        credentialPath: env.credentialPath,
        envName: env.envName,
        accessToken,
        url,
        payload,
      });
    } catch (err) {
      return {
        success: false,
        error: errMsg(err),
        logs: [{ timestamp: new Date().toTimeString().slice(0, 8), level: "ERROR", message: errMsg(err) }],
      };
    }
  }

  async function reloadAll() {
    try {
      await loadConfig();
      if (activePage === "firebase") {
        await loadFirebaseEnvs();
      } else if (activePage === "sf") {
        await loadSfOrgs(true);
      } else {
        await Promise.all([loadAwsProfiles(), loadSsmTunnels()]);
      }
      showToast("已重新加载配置与状态", "success");
    } catch (err) {
      showToast(`重载失败: ${errMsg(err)}`, "error");
    }
  }

  async function handleAwsLogin(profile) {
    try {
      await invoke("dashboard/aws/login", { profile });
      showToast(`已启动 ${profile} 的浏览器 SSO 登录`, "info");
      await loadAwsProfiles();
    } catch (err) {
      showToast(`AWS SSO 登录失败: ${errMsg(err)}`, "error");
    }
  }

  async function handleAwsLogout(profile) {
    try {
      await invoke("dashboard/aws/logout", { profile });
      showToast(`已强制失效 ${profile} 的 SSO 登录态`, "success");
      await loadAwsProfiles();
    } catch (err) {
      showToast(`强制失效失败: ${errMsg(err)}`, "error");
    }
  }

  async function handleAwsVerify(profile) {
    verifyingMap = { ...verifyingMap, [profile]: true };
    try {
      const res = await invoke("dashboard/aws/verify", { profile });
      if (res.valid) {
        const arn = res.identity?.Arn || "";
        showToast(`${profile} 凭证有效 (${arn})`, "success");
      } else {
        showToast(`${profile} 已过期或无效: ${res.error}`, "error");
      }
      await loadAwsProfiles();
    } catch (err) {
      showToast(`STS 校验失败: ${errMsg(err)}`, "error");
    } finally {
      verifyingMap = { ...verifyingMap, [profile]: false };
    }
  }

  async function handleSsmStart(params) {
    ssmBusyMap = { ...ssmBusyMap, [params.id]: true };
    try {
      await invoke("dashboard/ssm/start", params);
      showToast(`正在建立端口转发 127.0.0.1:${params.localPort}...`, "info");
      await loadSsmTunnels();
    } catch (err) {
      showToast(`启动转发失败: ${errMsg(err)}`, "error");
    } finally {
      ssmBusyMap = { ...ssmBusyMap, [params.id]: false };
    }
  }

  async function handleSsmStop(id) {
    ssmBusyMap = { ...ssmBusyMap, [id]: true };
    try {
      await invoke("dashboard/ssm/stop", { id });
      showToast(`已停止转发 ${id}`, "success");
      await loadSsmTunnels();
    } catch (err) {
      showToast(`停止失败: ${errMsg(err)}`, "error");
    } finally {
      ssmBusyMap = { ...ssmBusyMap, [id]: false };
    }
  }

  async function handleSsmDelete(id) {
    ssmBusyMap = { ...ssmBusyMap, [id]: true };
    try {
      const res = await invoke("dashboard/ssm/delete", { id });
      configPath = res.path || configPath;
      rawYaml = res.rawYaml || rawYaml;
      config = res.config || config;
      await loadSsmTunnels();
      showToast(`已删除转发卡片 ${id}`, "success");
    } catch (err) {
      showToast(`删除失败: ${errMsg(err)}`, "error");
    } finally {
      ssmBusyMap = { ...ssmBusyMap, [id]: false };
    }
  }

  async function handleSsmSavePreset(preset) {
    try {
      const res = await invoke("dashboard/ssm/save-preset", preset);
      configPath = res.path || configPath;
      rawYaml = res.rawYaml || rawYaml;
      config = res.config || config;
      await loadSsmTunnels();
      showToast(`已将 ${preset.label} 保存到 YAML 配置文件`, "success");
    } catch (err) {
      showToast(`保存预设失败: ${errMsg(err)}`, "error");
    }
  }

  async function handleSfOpen(target, path = "") {
    sfBusyTarget = target;
    try {
      await invoke("dashboard/sf/open", { target, path });
      showToast(`已在浏览器打开 ${target}`, "success");
    } catch (err) {
      showToast(`打开组织失败: ${errMsg(err)}`, "error");
    } finally {
      sfBusyTarget = "";
    }
  }

  async function handleSfRefreshToken(target) {
    sfBusyTarget = target;
    try {
      const res = await invoke("dashboard/sf/refresh", { target });
      if (res.refreshed) {
        showToast(`${target} Token 已刷新 (${res.org?.connectedStatus || "Connected"})`, "success");
        await loadSfOrgs(false);
      } else if (res.needsRelogin) {
        showToast(`${target} Refresh Token 已失效，请点击「重登」重新浏览器授权`, "error");
      } else {
        showToast(`${target} 刷新失败: ${res.error || "未知错误"}`, "error");
      }
    } catch (err) {
      showToast(`刷新 Token 失败: ${errMsg(err)}`, "error");
    } finally {
      sfBusyTarget = "";
    }
  }

  async function handleSfDisplayOrg(target) {
    try {
      const res = await invoke("dashboard/sf/display", { target, verbose: true });
      if (!res.refreshed) {
        showToast(`获取详情失败: ${res.error || ""}`, "error");
        return null;
      }
      return res.org || null;
    } catch (err) {
      showToast(`获取详情失败: ${errMsg(err)}`, "error");
      return null;
    }
  }

  async function handleSfSetAlias(alias, username) {
    try {
      await invoke("dashboard/sf/alias/set", { alias, username });
      showToast(`已设置别名 ${alias} -> ${username}`, "success");
      await loadSfOrgs(true);
    } catch (err) {
      showToast(`设置别名失败: ${errMsg(err)}`, "error");
    }
  }

  async function handleSfSetDefault(target) {
    sfBusyTarget = target;
    try {
      await invoke("dashboard/sf/set-default", { target });
      showToast(`已将 ${target} 设为默认组织`, "success");
      await loadSfOrgs(true);
    } catch (err) {
      showToast(`设置默认失败: ${errMsg(err)}`, "error");
    } finally {
      sfBusyTarget = "";
    }
  }

  async function handleSfSetDefaultDevHub(target) {
    sfBusyTarget = target;
    try {
      await invoke("dashboard/sf/set-default-devhub", { target });
      showToast(`已将 ${target} 设为默认 DevHub`, "success");
      await loadSfOrgs(true);
    } catch (err) {
      showToast(`设置 DevHub 失败: ${errMsg(err)}`, "error");
    } finally {
      sfBusyTarget = "";
    }
  }

  async function handleSfLoginWeb(
    alias,
    instanceUrl,
    setDefault = false,
    setDefaultDevHub = false
  ) {
    try {
      await invoke("dashboard/sf/login", {
        alias,
        instanceUrl,
        setDefault,
        setDefaultDevHub,
      });
      showToast("已拉起 Salesforce Web OAuth 登录", "info");
    } catch (err) {
      showToast(`Salesforce 登录失败: ${errMsg(err)}`, "error");
    }
  }

  async function handleSfLogout(target) {
    sfBusyTarget = target;
    try {
      await invoke("dashboard/sf/logout", { target });
      showToast(`已登出 ${target}`, "success");
      await loadSfOrgs(true);
    } catch (err) {
      showToast(`登出失败: ${errMsg(err)}`, "error");
    } finally {
      sfBusyTarget = "";
    }
  }

  async function handleSfDeleteScratch(target) {
    sfBusyTarget = target;
    try {
      await invoke("dashboard/sf/delete-scratch", { target });
      showToast(`已删除 Scratch Org ${target}`, "success");
      await loadSfOrgs(true);
    } catch (err) {
      showToast(`删除 Scratch 失败: ${errMsg(err)}`, "error");
    } finally {
      sfBusyTarget = "";
    }
  }

  async function handleSaveYaml(nextYaml) {
    configSaving = true;
    try {
      const res = await invoke("dashboard/config/save", { rawYaml: nextYaml });
      configPath = res.path || configPath;
      rawYaml = res.rawYaml || nextYaml;
      config = res.config || config;
      configModalOpen = false;
      await Promise.all([loadAwsProfiles(), loadSsmTunnels()]);
      showToast("YAML 配置已保存并应用", "success");
    } catch (err) {
      showToast(`保存失败: ${errMsg(err)}`, "error");
    } finally {
      configSaving = false;
    }
  }

  async function handleSetPath(nextPath) {
    configSaving = true;
    try {
      const res = await invoke("dashboard/config/set-path", { path: nextPath });
      configPath = res.path || "";
      rawYaml = res.rawYaml || "";
      config = res.config || config;
      await Promise.all([loadAwsProfiles(), loadSsmTunnels()]);
      showToast("已切换外部配置文件", "success");
    } catch (err) {
      showToast(`切换路径失败: ${errMsg(err)}`, "error");
    } finally {
      configSaving = false;
    }
  }

  async function copyText(text) {
    try {
      await navigator.clipboard.writeText(text);
      showToast(`已复制: ${text}`, "success");
    } catch {
      showToast(`复制失败，请手动复制: ${text}`, "error");
    }
  }

  function toggleCollapse(id) {
    collapsedMap = { ...collapsedMap, [id]: !collapsedMap[id] };
  }

  let visibleSections = $derived.by(() => {
    if (activePage === "qr") {
      return [
        {
          id: "qr-generator",
          title: "Deeplink / DriverLink 二维码生成器",
          type: "qr_generator",
          colSpan: config.layout?.columns || 12,
          collapsed: false,
          visible: true,
        },
      ];
    }
    if (activePage === "firebase") {
      return [
        {
          id: "firebase-envs",
          title: "Firebase Messaging 多环境 Token & FCM v1 调用",
          type: "firebase_envs",
          colSpan: config.layout?.columns || 12,
          collapsed: false,
          visible: true,
        },
      ];
    }
    const allowedTypes =
      activePage === "sf" ? ["sf_orgs"] : ["aws_sso", "ssm_tunnels"];
    const configured = (config.layout?.sections || []).filter(
      (s) => s.visible !== false && allowedTypes.includes(s.type)
    );
    if (configured.length > 0) {
      return configured;
    }
    if (activePage === "sf") {
      return [
        {
          id: "sf-orgs",
          title: "Salesforce 组织管理 (sf)",
          type: "sf_orgs",
          colSpan: config.layout?.columns || 12,
          collapsed: false,
          visible: true,
        },
      ];
    }
    return [
      {
        id: "aws-sso",
        title: "AWS SSO 认证管理",
        type: "aws_sso",
        colSpan: 5,
        collapsed: false,
        visible: true,
      },
      {
        id: "ssm-tunnels",
        title: "数据库端口转发 (SSM)",
        type: "ssm_tunnels",
        colSpan: 7,
        collapsed: false,
        visible: true,
      },
    ];
  });

  let unlistenEvents = null;

  let awsLoaded = false;
  let sfLoaded = false;
  let firebaseLoaded = false;

  async function switchPage(next) {
    if (next === activePage) return;
    activePage = next;
    updateHostTitle();
    if (next === "aws" && !awsLoaded) {
      awsLoaded = true;
      await Promise.all([loadAwsProfiles(), loadSsmTunnels(), loadProxies()]);
    } else if (next === "sf" && !sfLoaded) {
      sfLoaded = true;
      await loadSfOrgs(true);
    } else if (next === "firebase" && !firebaseLoaded) {
      firebaseLoaded = true;
      await loadFirebaseEnvs();
    }
  }

  function resolveActivePage() {
    const cid = window.dbxPlugin?.contributionId || "";
    const ctx = window.dbxPlugin?.context || {};
    const pageParam = new URLSearchParams(window.location.search).get("page");
    if (
      cid === "io.dbx.yobuzo-dashboard.qr" ||
      (!cid && pageParam === "qr")
    ) {
      return "qr";
    }
    if (
      cid === "io.dbx.yobuzo-dashboard.firebase" ||
      ctx?.databaseType === "yobuzo-firebase" ||
      ctx?.connection?.plugin_connection_type === "yobuzo-firebase" ||
      (!cid && pageParam === "firebase")
    ) {
      return "firebase";
    }
    if (
      cid === "io.dbx.yobuzo-dashboard.sf" ||
      ctx?.databaseType === "yobuzo-sf" ||
      ctx?.connection?.plugin_connection_type === "yobuzo-sf" ||
      (!cid && pageParam === "sf")
    ) {
      return "sf";
    }
    return "aws";
  }

  onMount(async () => {
    if (typeof window.dbxPlugin?.ready === "function") {
      try {
        await window.dbxPlugin.ready();
      } catch {
        // Ignore
      }
    } else if (window.dbxPlugin?.ready && typeof window.dbxPlugin.ready.then === "function") {
      try {
        await window.dbxPlugin.ready;
      } catch {
        // Ignore
      }
    }
    activePage = resolveActivePage();
    connectionId = window.dbxPlugin?.context?.connectionId || "";

    if (typeof window.dbxPlugin?.onInit === "function") {
      window.dbxPlugin.onInit(() => {
        const next = resolveActivePage();
        const nextConn = window.dbxPlugin?.context?.connectionId || "";
        if (next !== activePage || nextConn !== connectionId) {
          activePage = next;
          connectionId = nextConn;
          loadScope().then(() => {
            if (next === "firebase") loadFirebaseEnvs();
            else if (next === "sf") loadSfOrgs(true);
            else Promise.all([loadAwsProfiles(), loadSsmTunnels(), loadProxies()]);
          });
        }
      });
    }

    try {
      await loadScope();
      await loadConfig();
      if (activePage === "firebase") {
        firebaseLoaded = true;
        await loadFirebaseEnvs();
      } else if (activePage === "sf") {
        sfLoaded = true;
        await loadSfOrgs(true);
      } else {
        awsLoaded = true;
        await Promise.all([loadAwsProfiles(), loadSsmTunnels(), loadProxies()]);
      }
      // Preload lightweight Firebase env list in background so badge count is visible
      if (activePage !== "firebase") {
        loadFirebaseEnvs().then(() => { firebaseLoaded = true; }).catch(() => {});
      }
    } catch (err) {
      showToast(`初始化失败: ${errMsg(err)}`, "error");
    }

    if (typeof window.dbxPlugin?.onEvent === "function") {
      unlistenEvents = window.dbxPlugin.onEvent((eventName, payload) => {
        if (eventName === "dashboard/aws-login") {
          loadAwsProfiles();
          if (payload?.status === "completed") {
            showToast(`${payload.profile} SSO 登录成功`, "success");
          } else if (payload?.status === "failed") {
            showToast(`${payload.profile} SSO 登录失败: ${payload.error || ""}`, "error");
          }
        } else if (eventName === "dashboard/ssm-status") {
          loadSsmTunnels();
          if (payload?.status === "connected") {
            showToast(`隧道 ${payload.id} 已就绪`, "success");
          } else if (payload?.status === "error") {
            showToast(`隧道 ${payload.id} 异常: ${payload.error || ""}`, "error");
          }
        } else if (eventName === "dashboard/sf-login") {
          if (payload?.success) {
            showToast("Salesforce 组织登录成功", "success");
            loadSfOrgs(true);
          } else if (payload?.error) {
            showToast(`Salesforce 登录失败: ${payload.error}`, "error");
          }
        }
      });
    }

    // Fast polling while login/tunnel startup is active, otherwise gentle refresh
    pollTimer = setInterval(() => {
      const anyLoggingIn = awsProfiles.some((p) => p.loggingIn);
      const anyTunnelActive = ssmTunnels.some(
        (t) => t.status === "starting" || t.status === "connected"
      );
      if (anyLoggingIn) loadAwsProfiles();
      if (anyTunnelActive) loadSsmTunnels();
      if (ssmProxies.length > 0) loadProxies();
    }, 2500);
  });

  onDestroy(() => {
    clearInterval(pollTimer);
    clearTimeout(toastTimer);
    if (typeof unlistenEvents === "function") unlistenEvents();
  });
</script>

<div class="app-shell">
  <header class="topbar">
    <div class="topbar-left">
      <h1>
        {#if connectionScope?.name}
          {connectionScope.name}
        {:else}
          {activePage === "firebase"
            ? "Firebase 推送环境管理"
            : activePage === "sf"
              ? "Salesforce 组织管理"
              : "AWS 环境管理 (SSO & SSM)"}
        {/if}
      </h1>
      {#if activePage === "aws" && connectionScope?.awsAccountId}
        <span class="badge badge-info">Account: {connectionScope.awsAccountId}</span>
      {/if}
      {#if activePage === "aws" && connectionScope?.awsProfileFilter}
        <span class="tag">Filter: {connectionScope.awsProfileFilter}</span>
      {/if}
      {#if activePage === "sf" && connectionScope}
        <span class="badge badge-info">
          {[
            connectionScope.includeProduction ? "Org" : null,
            connectionScope.includeSandbox ? "Sandbox" : null,
            connectionScope.includeScratch ? "Scratch" : null,
            connectionScope.includeDevHub ? "DevHub" : null,
          ]
            .filter(Boolean)
            .join(" · ") || "未启用类型"}
        </span>
      {/if}
      {#if configPath}
        <span class="config-pill" title={configPath}>
          配置: {configPath.split(/[\\/]/).pop()}
        </span>
      {/if}
    </div>
    <div class="topbar-right">
      <button class="btn btn-ghost" onclick={reloadAll}>重载配置</button>
      <button class="btn btn-primary" onclick={() => (configModalOpen = true)}>
        编辑 YAML / Layout
      </button>
    </div>
  </header>

  <nav class="area-nav" aria-label="功能区切换">
    <button
      type="button"
      class="area-tab"
      class:active={activePage === "aws"}
      onclick={() => switchPage("aws")}
    >
      <span>AWS 环境 (SSO & SSM)</span>
      {#if awsProfiles.length > 0}
        <span class="area-badge">
          {awsProfiles.filter((p) => p.status === "valid").length}/{awsProfiles.length}
        </span>
      {/if}
      {#if ssmProxies.length > 0}
        <span class="area-badge area-badge-ok">代理 {ssmProxies.length}</span>
      {/if}
    </button>
    <button
      type="button"
      class="area-tab"
      class:active={activePage === "sf"}
      onclick={() => switchPage("sf")}
    >
      <span>Salesforce 组织</span>
      {#if sfOrgs.length > 0}
        <span class="area-badge">{sfOrgs.length}</span>
      {/if}
    </button>
    <button
      type="button"
      class="area-tab"
      class:active={activePage === "firebase"}
      onclick={() => switchPage("firebase")}
    >
      <span>Firebase 推送</span>
      {#if firebaseEnvs.length > 0}
        <span class="area-badge">{firebaseEnvs.length}</span>
      {/if}
    </button>
    <button
      type="button"
      class="area-tab"
      class:active={activePage === "qr"}
      onclick={() => switchPage("qr")}
    >
      <span>QR 生成</span>
      <span class="area-badge">6</span>
    </button>
  </nav>

  {#if toast}
    <div class="toast toast-{toast.type}">{toast.message}</div>
  {/if}

  <main
    class="dashboard-grid"
    style="--grid-cols: {config.layout?.columns || 12}; --grid-gap: {config.layout?.gap || 16}px;"
  >
    {#each visibleSections as section (section.id)}
      <section
        class="panel"
        style="grid-column: span {Math.min(section.colSpan || 12, config.layout?.columns || 12)};"
      >
        <div class="panel-header">
          <div class="panel-title-wrap">
            <h2>{section.title}</h2>
            <span class="panel-type">{section.type}</span>
          </div>
          <button
            class="btn btn-ghost btn-sm"
            onclick={() => toggleCollapse(section.id)}
          >
            {collapsedMap[section.id] ? "展开" : "折叠"}
          </button>
        </div>

        {#if !collapsedMap[section.id]}
          {#if section.type === "aws_sso"}
            <AwsSsoSection
              profiles={awsProfiles}
              loading={awsLoading}
              {verifyingMap}
              {selectedProfile}
              onSelectProfile={(name) => (selectedProfile = name)}
              onRefresh={loadAwsProfiles}
              onLogin={handleAwsLogin}
              onLogout={handleAwsLogout}
              onVerify={handleAwsVerify}
            />
          {:else if section.type === "ssm_tunnels"}
            <SsmTunnelSection
              tunnels={ssmTunnels}
              {awsProfiles}
              {selectedProfile}
              busyMap={ssmBusyMap}
              proxies={ssmProxies}
              {proxyBusy}
              onStart={handleSsmStart}
              onStop={handleSsmStop}
              onDelete={handleSsmDelete}
              onSavePreset={handleSsmSavePreset}
              onCopyText={copyText}
              onAwsLogin={handleAwsLogin}
              onProxyStart={handleProxyStart}
              onProxyStop={handleProxyStop}
            />
          {:else if section.type === "qr_generator"}
            <QrSection onCopyText={copyText} onNotify={showToast} />
          {:else if section.type === "firebase_envs"}
            <FirebaseSection
              envs={firebaseEnvs}
              loading={firebaseLoading}
              onRefreshEnvs={loadFirebaseEnvs}
              onFetchToken={handleFirebaseFetchToken}
              onSendFcm={handleFirebaseSend}
              onCopyText={copyText}
            />
          {:else if section.type === "sf_orgs"}
            <SfOrgsSection
              orgs={sfOrgs}
              sfPreset={config.presets?.salesforce || {}}
              {connectionScope}
              loading={sfLoading}
              busyTarget={sfBusyTarget}
              onRefresh={loadSfOrgs}
              onOpen={handleSfOpen}
              onRefreshToken={handleSfRefreshToken}
              onDisplayOrg={handleSfDisplayOrg}
              onSetAlias={handleSfSetAlias}
              onSetDefault={handleSfSetDefault}
              onSetDefaultDevHub={handleSfSetDefaultDevHub}
              onLoginWeb={handleSfLoginWeb}
              onLogout={handleSfLogout}
              onDeleteScratch={handleSfDeleteScratch}
              onCopyText={copyText}
            />
          {:else}
            <div class="empty-state">未知模块类型: <code>{section.type}</code></div>
          {/if}
        {/if}
      </section>
    {/each}
  </main>

  <ConfigModal
    open={configModalOpen}
    {configPath}
    {rawYaml}
    saving={configSaving}
    onClose={() => (configModalOpen = false)}
    onSaveYaml={handleSaveYaml}
    onSetPath={handleSetPath}
  />
</div>

<style>
  :global(:root) {
    color-scheme: light dark;
    --bg: #0f1117;
    --panel: #171b24;
    --card: #1d222d;
    --border: #2a3140;
    --text: #e6ebf5;
    --muted: #8f9bb3;
    --accent: #3b82f6;
    --accent-hover: #2563eb;
    --ok: #10b981;
    --warn: #f59e0b;
    --err: #ef4444;
  }

  @media (prefers-color-scheme: light) {
    :global(:root) {
      --bg: #f4f6f9;
      --panel: #ffffff;
      --card: #f8fafc;
      --border: #e2e8f0;
      --text: #0f172a;
      --muted: #64748b;
    }
  }

  :global(body) {
    margin: 0;
    background: var(--bg);
    color: var(--text);
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    font-size: 13px;
    line-height: 1.45;
  }

  .app-shell {
    padding: 16px 20px 32px;
    max-width: 1600px;
    margin: 0 auto;
  }

  .topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
    flex-wrap: wrap;
  }

  .area-nav {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 14px;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
  }

  .area-tab {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 7px 14px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--panel);
    color: var(--muted);
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    transition: border-color 0.12s ease, background 0.12s ease, color 0.12s ease;
  }

  .area-tab:hover {
    color: var(--text);
    border-color: color-mix(in srgb, var(--accent) 50%, var(--border));
  }

  .area-tab.active {
    color: var(--text);
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, var(--panel));
    font-weight: 600;
  }

  .area-badge {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--card);
    border: 1px solid var(--border);
    color: var(--muted);
  }

  .area-tab.active .area-badge {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  }

  .area-badge-ok {
    color: var(--ok) !important;
    border-color: color-mix(in srgb, var(--ok) 45%, transparent) !important;
  }

  .topbar-left {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .topbar h1 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
  }

  .topbar-right {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }

  .config-pill {
    font-size: 12px;
    color: var(--muted);
    background: var(--panel);
    border: 1px solid var(--border);
    padding: 3px 8px;
    border-radius: 999px;
  }

  .dashboard-grid {
    display: grid;
    grid-template-columns: repeat(var(--grid-cols, 12), minmax(0, 1fr));
    gap: var(--grid-gap, 16px);
    align-items: start;
  }

  @media (max-width: 960px) {
    .dashboard-grid {
      grid-template-columns: 1fr;
    }
    .panel {
      grid-column: span 1 !important;
    }
  }

  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    overflow: hidden;
  }

  .panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 14px;
    border-bottom: 1px solid var(--border);
  }

  .panel-title-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .panel-header h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  .panel-type {
    font-size: 11px;
    color: var(--muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  :global(.module-body) {
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  :global(.toolbar) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  :global(.toolbar-wrap) {
    flex-wrap: wrap;
  }

  :global(.toolbar-left),
  :global(.toolbar-right) {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  :global(.search-input) {
    min-width: 180px;
    flex: 1;
  }

  :global(.select-sm) {
    width: auto;
  }

  :global(.input) {
    background: var(--card);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 12px;
    outline: none;
    box-sizing: border-box;
    width: 100%;
  }

  :global(.input:focus) {
    border-color: var(--accent);
  }

  :global(.btn) {
    border: 1px solid var(--border);
    background: var(--card);
    color: var(--text);
    border-radius: 6px;
    padding: 6px 12px;
    font-size: 12px;
    cursor: pointer;
    white-space: nowrap;
  }

  :global(.btn:disabled) {
    opacity: 0.55;
    cursor: not-allowed;
  }

  :global(.btn-sm) {
    padding: 4px 8px;
    font-size: 12px;
  }

  :global(.btn-primary) {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }

  :global(.btn-primary:hover:not(:disabled)) {
    background: var(--accent-hover);
  }

  :global(.btn-danger) {
    background: rgba(239, 68, 68, 0.16);
    border-color: rgba(239, 68, 68, 0.45);
    color: #f87171;
  }

  :global(.btn-ghost:hover:not(:disabled)) {
    border-color: var(--muted);
  }

  :global(.list-stack) {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  :global(.item-card) {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 10px 12px;
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    flex-wrap: wrap;
    transition: border-color 0.15s ease, background-color 0.15s ease, box-shadow 0.15s ease;
  }

  :global(.item-card.is-active) {
    border-color: rgba(16, 185, 129, 0.55);
    background: rgba(16, 185, 129, 0.08);
  }

  :global(.item-card.is-starting) {
    border-color: rgba(245, 158, 11, 0.55);
    background: rgba(245, 158, 11, 0.08);
  }

  :global(.item-card.is-selected) {
    border-color: var(--accent);
    background: rgba(59, 130, 246, 0.09);
    box-shadow: 0 0 0 1px var(--accent);
  }

  :global(.item-main) {
    flex: 1;
    min-width: 220px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  :global(.item-title-row) {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  :global(.item-title) {
    font-weight: 600;
    font-size: 13px;
  }

  :global(.item-sub) {
    color: var(--muted);
    font-size: 12px;
    word-break: break-all;
  }

  :global(.mono-sub) {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11.5px;
  }

  :global(.item-actions),
  :global(.row-actions) {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  :global(.badge) {
    display: inline-flex;
    align-items: center;
    padding: 2px 7px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 500;
  }

  :global(.badge-ok) {
    background: rgba(16, 185, 129, 0.15);
    color: #34d399;
  }

  :global(.badge-warn) {
    background: rgba(245, 158, 11, 0.15);
    color: #fbbf24;
  }

  :global(.badge-err) {
    background: rgba(239, 68, 68, 0.16);
    color: #f87171;
  }

  :global(.badge-info) {
    background: rgba(59, 130, 246, 0.18);
    color: #60a5fa;
  }

  :global(.badge-muted) {
    background: rgba(148, 163, 184, 0.14);
    color: var(--muted);
  }

  :global(.tag) {
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px solid var(--border);
    color: var(--muted);
  }

  :global(.tag-mono) {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  :global(.auth-hint) {
    display: flex;
    gap: 10px;
    font-size: 12px;
    color: #fbbf24;
  }

  :global(.auth-hint a) {
    color: #60a5fa;
  }

  :global(.error-inline) {
    color: #f87171;
    font-size: 12px;
    white-space: pre-wrap;
  }

  :global(.param-form) {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  :global(.form-grid) {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: 8px;
  }

  :global(.field) {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    color: var(--muted);
  }

  :global(.field-wide) {
    grid-column: span 2;
  }

  :global(.prereq-banner) {
    padding: 7px 10px;
    border-radius: 6px;
    border: 1px dashed var(--border);
    background: var(--card);
    color: var(--muted);
    font-size: 12px;
  }

  :global(.form-actions) {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
    align-items: center;
    flex-wrap: wrap;
  }

  :global(.log-box) {
    margin: 4px 0 0;
    padding: 8px 10px;
    width: 100%;
    flex-basis: 100%;
    box-sizing: border-box;
    background: #0b0d12;
    color: #cbd5e1;
    border-radius: 6px;
    font-size: 11px;
    max-height: 180px;
    overflow: auto;
    white-space: pre-wrap;
    word-break: break-all;
  }

  :global(.sf-table-wrap) {
    overflow-x: auto;
  }

  :global(.sf-table) {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  :global(.sf-table th),
  :global(.sf-table td) {
    text-align: left;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
    vertical-align: middle;
  }

  :global(.sf-table th) {
    color: var(--muted);
    font-weight: 500;
  }

  :global(.sf-table tbody tr) {
    transition: background-color 0.15s ease;
  }

  :global(.sf-table tbody tr.is-active) {
    background: rgba(16, 185, 129, 0.08);
  }

  :global(.sf-table tbody tr.is-active td:first-child) {
    box-shadow: inset 3px 0 0 var(--ok);
  }

  :global(.sf-table tbody tr.is-selected) {
    background: rgba(59, 130, 246, 0.1);
  }

  :global(.sf-table tbody tr.is-selected td:first-child) {
    box-shadow: inset 3px 0 0 var(--accent);
  }

  :global(.check-inline) {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--muted);
    cursor: pointer;
    user-select: none;
  }

  :global(.quick-select) {
    width: auto;
    padding: 4px 6px;
  }

  :global(.detail-grid) {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 6px 12px;
  }

  :global(.detail-wide) {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  :global(.sf-name) {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  :global(.sf-sub) {
    color: var(--muted);
    font-size: 11.5px;
  }

  :global(.empty-state) {
    padding: 18px;
    text-align: center;
    color: var(--muted);
  }

  :global(.muted-text) {
    color: var(--muted);
    font-size: 12px;
  }

  .toast {
    position: fixed;
    right: 20px;
    bottom: 20px;
    z-index: 60;
    padding: 10px 14px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--panel);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
    max-width: 420px;
    font-size: 12.5px;
  }

  .toast-success {
    border-color: rgba(16, 185, 129, 0.5);
    color: #34d399;
  }

  .toast-error {
    border-color: rgba(239, 68, 68, 0.5);
    color: #f87171;
  }

  :global(.modal-backdrop) {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.6);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 50;
    padding: 20px;
  }

  :global(.modal-card) {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    width: min(860px, 100%);
    max-height: 90vh;
    display: flex;
    flex-direction: column;
  }

  :global(.modal-header),
  :global(.modal-footer) {
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  :global(.modal-footer) {
    border-bottom: none;
    border-top: 1px solid var(--border);
    justify-content: flex-end;
  }

  :global(.modal-header h3) {
    margin: 0;
    font-size: 15px;
  }

  :global(.modal-body) {
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    overflow: auto;
  }

  :global(.path-input-group) {
    display: flex;
    gap: 8px;
  }

  :global(.yaml-editor) {
    width: 100%;
    min-height: 360px;
    background: #0b0d12;
    color: #e2e8f0;
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 10px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 12px;
    line-height: 1.5;
    box-sizing: border-box;
    resize: vertical;
  }
</style>
