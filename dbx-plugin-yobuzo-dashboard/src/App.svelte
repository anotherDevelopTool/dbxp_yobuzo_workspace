<script>
  import { onDestroy, onMount } from "svelte";
  import { syncHostLocale, t } from "./lib/i18n.svelte.js";
  import { isProdEnv } from "./lib/env.js";
  import ServiceBrandIcon from "./components/ServiceBrandIcon.svelte";
  import AwsSsoSection from "./components/AwsSsoSection.svelte";
  import AwsMonitorPage from "./components/monitor/AwsMonitorPage.svelte";
  import ApiPlaygroundPage from "./components/playground/ApiPlaygroundPage.svelte";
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
    presets: { awsProfiles: [], ssmTunnels: [], ssmTargets: [], ssmRemoteHosts: [], salesforce: {} },
  });

  let awsProfiles = $state([]);
  let selectedProfile = $state("");
  let awsLoading = $state(false);
  let verifyingMap = $state({});
  let monitorSessions = $state([]);
  let activeMonitorProfile = $state("");

  let ssmTunnels = $state([]);
  let ssmBusyMap = $state({});
  let ssmProxies = $state([]);
  let proxyBusy = $state(false);

  let sfOrgs = $state([]);
  let sfLoading = $state(false);
  let sfBusyTarget = $state("");

  let firebaseEnvs = $state([]);
  let firebaseLoading = $state(false);
  let firebaseSource = $state("connection");
  let firebasePreset = $state({});
  let playgroundMounted = $state(false);
  let playgroundCatalogRoutes = $state(null);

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
      firebaseSource = res.source || "connection";
      firebasePreset = res.preset || {};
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

  async function handleFirebaseSendPhoneCode({ webApiKey, phoneNumber }) {
    try {
      return await invoke("dashboard/firebase/phone/send-code", { webApiKey, phoneNumber });
    } catch (err) {
      return { success: false, error: errMsg(err), logs: [] };
    }
  }

  async function handleFirebaseSignInPhone({ webApiKey, sessionInfo, code }) {
    try {
      return await invoke("dashboard/firebase/phone/sign-in", { webApiKey, sessionInfo, code });
    } catch (err) {
      return { success: false, error: errMsg(err), logs: [] };
    }
  }

  async function handleFirebaseFetchIdToken({ webApiKey, phoneNumber, code }) {
    try {
      return await invoke("dashboard/firebase/phone/fetch-id-token", { webApiKey, phoneNumber, code });
    } catch (err) {
      return { success: false, error: errMsg(err), logs: [] };
    }
  }

  async function handlePushIdTokenToPlayground(idToken, scope = "YOBUZO_PLUS") {
    try {
      const res = await invoke("dashboard/playground/state/get");
      const st = res?.state && typeof res.state === "object" ? res.state : {};
      const ctxMap = st.contextListByApp && typeof st.contextListByApp === "object" ? { ...st.contextListByApp } : {};
      const list = Array.isArray(ctxMap[scope]) ? [...ctxMap[scope]] : [];
      const idx = list.findIndex((it) => it?.key === "idToken");
      const entry = {
        id: idx >= 0 ? list[idx].id : `cx-fb-idtoken-${Date.now().toString(36)}`,
        key: "idToken",
        value: idToken,
        source: "Firebase Phone Auth",
      };
      if (idx >= 0) list[idx] = entry;
      else list.unshift(entry);
      ctxMap[scope] = list;
      st.contextListByApp = ctxMap;
      await invoke("dashboard/playground/state/save", { state: st });
      showToast(`已写入 Playground (${scope}) 的 idToken，切换至 API 调试即可直接使用`, "success");
    } catch (err) {
      showToast(`写入 Playground 失败: ${errMsg(err)}`, "error");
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

  async function handleAwsAddProfile(params) {
    try {
      await invoke("dashboard/aws/profile/add", params);
      showToast(`已添加 AWS SSO Profile: ${params.name}`, "success");
      await Promise.all([loadAwsProfiles(), loadSsmTunnels()]);
      return true;
    } catch (err) {
      showToast(`添加 Profile 失败: ${errMsg(err)}`, "error");
      return false;
    }
  }

  async function handleAwsUpdateProfile(params) {
    try {
      const res = await invoke("dashboard/aws/profile/update", params);
      if (res?.sessionShared) {
        showToast(
          `已更新 ${params.name}（SSO Session 为多 Profile 共享，Start URL / SSO Region 未覆盖）`,
          "info"
        );
      } else {
        showToast(`已更新 AWS SSO Profile: ${params.name}`, "success");
      }
      await Promise.all([loadConfig(), loadAwsProfiles(), loadSsmTunnels()]);
      return true;
    } catch (err) {
      showToast(`更新 Profile 失败: ${errMsg(err)}`, "error");
      return false;
    }
  }

  async function handleAwsDeleteProfile(profile) {
    try {
      await invoke("dashboard/aws/profile/delete", { profile });
      showToast(`已删除 AWS SSO Profile: ${profile}`, "success");
      if (selectedProfile === profile) selectedProfile = "";
      await Promise.all([loadAwsProfiles(), loadSsmTunnels()]);
    } catch (err) {
      showToast(`删除 Profile 失败: ${errMsg(err)}`, "error");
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
      const org = res.org || null;
      if (org) {
        sfOrgs = sfOrgs.map((item) => {
          const itemTarget = item.alias || item.username;
          const matches =
            itemTarget === target ||
            item.username === org.username ||
            (org.id && item.orgId === org.id);
          if (!matches) return item;
          return {
            ...item,
            connectedStatus: org.connectedStatus || item.connectedStatus,
            instanceUrl: org.instanceUrl || item.instanceUrl,
            orgId: org.id || item.orgId,
            apiVersion: org.apiVersion || item.apiVersion,
          };
        });
      }
      return org;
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
  let unlistenLocale = null;

  const DOCK_STORAGE_KEY = "yobuzo_dock_v1";
  let dockEl = $state(null);
  let dockOrientation = $state("vertical");
  let dockPos = $state({ x: 8, y: 8 });
  let dockDragging = $state(false);
  let dockDragOffset = { x: 0, y: 0 };

  function clampDockToViewport() {
    const dockW = dockEl?.offsetWidth || (dockOrientation === "vertical" ? 44 : 280);
    const dockH = dockEl?.offsetHeight || (dockOrientation === "vertical" ? 240 : 38);
    const maxX = Math.max(4, window.innerWidth - dockW - 4);
    const maxY = Math.max(4, window.innerHeight - dockH - 4);
    const nextX = Math.round(Math.max(4, Math.min(maxX, dockPos.x)));
    const nextY = Math.round(Math.max(4, Math.min(maxY, dockPos.y)));
    if (nextX !== dockPos.x || nextY !== dockPos.y) {
      dockPos = { x: nextX, y: nextY };
    }
  }

  function saveDockPrefs() {
    try {
      localStorage.setItem(
        DOCK_STORAGE_KEY,
        JSON.stringify({ x: dockPos.x, y: dockPos.y, orientation: dockOrientation })
      );
    } catch {}
  }

  function loadDockPrefs() {
    try {
      const raw = localStorage.getItem(DOCK_STORAGE_KEY);
      if (!raw) return;
      const parsed = JSON.parse(raw);
      if (parsed.orientation === "horizontal" || parsed.orientation === "vertical") {
        dockOrientation = parsed.orientation;
      }
      if (typeof parsed.x === "number" && typeof parsed.y === "number") {
        dockPos = { x: parsed.x, y: parsed.y };
        clampDockToViewport();
      }
    } catch {}
  }

  function toggleDockOrientation() {
    dockOrientation = dockOrientation === "vertical" ? "horizontal" : "vertical";
    requestAnimationFrame(() => {
      clampDockToViewport();
      saveDockPrefs();
    });
  }

  function startDockDrag(e) {
    if (e.button !== 0) return;
    e.preventDefault();
    dockDragging = true;
    dockDragOffset = {
      x: e.clientX - dockPos.x,
      y: e.clientY - dockPos.y,
    };
    window.addEventListener("pointermove", onDockPointerMove);
    window.addEventListener("pointerup", onDockPointerUp);
  }

  function onDockPointerMove(e) {
    if (!dockDragging) return;
    const dockW = dockEl?.offsetWidth || (dockOrientation === "vertical" ? 44 : 280);
    const dockH = dockEl?.offsetHeight || (dockOrientation === "vertical" ? 240 : 38);
    const maxX = Math.max(4, window.innerWidth - dockW - 4);
    const maxY = Math.max(4, window.innerHeight - dockH - 4);
    dockPos = {
      x: Math.round(Math.max(4, Math.min(maxX, e.clientX - dockDragOffset.x))),
      y: Math.round(Math.max(4, Math.min(maxY, e.clientY - dockDragOffset.y))),
    };
  }

  function onDockPointerUp() {
    if (!dockDragging) return;
    dockDragging = false;
    window.removeEventListener("pointermove", onDockPointerMove);
    window.removeEventListener("pointerup", onDockPointerUp);
    saveDockPrefs();
  }

  let awsLoaded = false;
  let sfLoaded = false;
  let firebaseLoaded = false;

  async function handleOpenAwsMonitor(profile) {
    if (!profile || profile.status !== "valid" || profile.loggingIn) {
      showToast("error", "请先完成该 AWS Profile 的 SSO 认证");
      return;
    }
    verifyingMap = { ...verifyingMap, [profile.name]: true };
    try {
      const res = await invoke("dashboard/aws/verify", { profile: profile.name });
      if (!res?.valid) {
        showToast("error", `认证校验未通过，禁止跳转: ${res?.error || "Token 已失效"}`);
        await loadAwsProfiles();
        return;
      }
      const nextSession = {
        profile: profile.name,
        region: profile.region || "ap-northeast-1",
        accountId: res.account || profile.ssoAccountId || "",
        roleName: profile.ssoRoleName || "",
        arn: res.arn || "",
      };
      const existingIdx = monitorSessions.findIndex((m) => m.profile === profile.name);
      if (existingIdx >= 0) {
        monitorSessions = monitorSessions.map((m, idx) => (idx === existingIdx ? nextSession : m));
        activeMonitorProfile = profile.name;
        activePage = "aws_monitor";
        updateHostTitle();
        showToast("info", `已切换到监控 Dashboard: ${profile.name}`);
      } else {
        monitorSessions = [...monitorSessions, nextSession];
        activeMonitorProfile = profile.name;
        activePage = "aws_monitor";
        updateHostTitle();
        showToast("success", `已绑定 ${profile.name} (${nextSession.region})，打开监控 Tab`);
      }
    } catch (err) {
      showToast("error", `STS 认证校验失败: ${errMsg(err)}`);
    } finally {
      const next = { ...verifyingMap };
      delete next[profile.name];
      verifyingMap = next;
    }
  }

  function openMonitorTab(profileName) {
    activeMonitorProfile = profileName;
    activePage = "aws_monitor";
    updateHostTitle();
  }

  function closeMonitorTab(profileName, event) {
    event?.stopPropagation?.();
    const idx = monitorSessions.findIndex((m) => m.profile === profileName);
    if (idx < 0) return;
    const nextList = monitorSessions.filter((m) => m.profile !== profileName);
    monitorSessions = nextList;
    if (activeMonitorProfile === profileName) {
      if (nextList.length > 0) {
        const nextTab = nextList[Math.min(idx, nextList.length - 1)];
        activeMonitorProfile = nextTab.profile;
      } else {
        activeMonitorProfile = "";
        if (activePage === "aws_monitor") {
          activePage = "aws";
        }
      }
      updateHostTitle();
    }
  }

  async function switchPage(next) {
    if (next === activePage) return;
    activePage = next;
    if (next === "playground") playgroundMounted = true;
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

  function sectionTitle(section) {
    if (section.type === "aws_sso") return t("sectionAwsSso");
    if (section.type === "ssm_tunnels") return t("sectionSsmTunnels");
    if (section.type === "sf_orgs") return t("sectionSfOrgs");
    if (section.type === "firebase_envs") return t("sectionFirebase");
    if (section.type === "qr_generator") return t("sectionQr");
    return section.title;
  }

  function sectionIcon(section) {
    if (section.type === "aws_sso") return "aws_sso";
    if (section.type === "ssm_tunnels") return "ssm";
    if (section.type === "sf_orgs") return "salesforce";
    if (section.type === "firebase_envs") return "firebase";
    if (section.type === "qr_generator") return "qr";
    return "aws_monitor";
  }

  onMount(async () => {
    loadDockPrefs();
    window.addEventListener("resize", clampDockToViewport);
    requestAnimationFrame(clampDockToViewport);
    unlistenLocale = syncHostLocale();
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
    window.removeEventListener("pointermove", onDockPointerMove);
    window.removeEventListener("pointerup", onDockPointerUp);
    window.removeEventListener("resize", clampDockToViewport);
    if (typeof unlistenEvents === "function") unlistenEvents();
    if (typeof unlistenLocale === "function") unlistenLocale();
  });
</script>

<div
  class="app-shell"
  class:is-monitor-full={activePage === "aws_monitor"}
  class:is-playground-full={activePage === "playground"}
>
  <nav
    bind:this={dockEl}
    class="floating-dock"
    class:is-vertical={dockOrientation === "vertical"}
    class:is-horizontal={dockOrientation === "horizontal"}
    class:is-dragging={dockDragging}
    style="left: {dockPos.x}px; top: {dockPos.y}px;"
    aria-label="Navigation"
  >
    <div
      class="dock-grip"
      role="button"
      tabindex="0"
      onpointerdown={startDockDrag}
      title={t("dockDrag")}
      aria-label={t("dockDrag")}
    >
      <svg viewBox="0 0 24 24" width="11" height="11" fill="currentColor" aria-hidden="true">
        <circle cx="8" cy="6" r="1.6" />
        <circle cx="16" cy="6" r="1.6" />
        <circle cx="8" cy="12" r="1.6" />
        <circle cx="16" cy="12" r="1.6" />
        <circle cx="8" cy="18" r="1.6" />
        <circle cx="16" cy="18" r="1.6" />
      </svg>
    </div>

    <button
      type="button"
      class="dock-orient-btn"
      onclick={toggleDockOrientation}
      title={t("dockSwitchOrient")}
      aria-label={t("dockSwitchOrient")}
    >
      <svg viewBox="0 0 24 24" width="11" height="11" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        {#if dockOrientation === "vertical"}
          <polyline points="7 16 3 12 7 8" />
          <polyline points="17 8 21 12 17 16" />
          <line x1="3" y1="12" x2="21" y2="12" />
        {:else}
          <polyline points="8 7 12 3 16 7" />
          <polyline points="16 17 12 21 8 17" />
          <line x1="12" y1="3" x2="12" y2="21" />
        {/if}
      </svg>
    </button>

    <div class="dock-sep"></div>

    <div class="area-tabs-left">
      <button
        type="button"
        class="area-tab area-tab-icon"
        class:active={activePage === "aws"}
        onclick={() => switchPage("aws")}
        title={t("navAws")}
        aria-label={t("navAws")}
      >
        <ServiceBrandIcon type="aws_sso" size={16} />
        {#if awsProfiles.length > 0}
          <span class="area-badge">
            {awsProfiles.filter((p) => p.status === "valid").length}/{awsProfiles.length}
          </span>
        {/if}
        {#if ssmProxies.length > 0}
          <span class="area-badge area-badge-ok">{ssmProxies.length}</span>
        {/if}
      </button>
      {#each monitorSessions as ms (ms.profile)}
        {@const monIsProd = isProdEnv(ms.profile)}
        {@const isMonActive = activePage === "aws_monitor" && activeMonitorProfile === ms.profile}
        <div
          class="area-tab area-tab-icon area-tab-monitor"
          class:active={isMonActive}
          onclick={() => openMonitorTab(ms.profile)}
          onkeydown={(e) => e.key === "Enter" && openMonitorTab(ms.profile)}
          role="button"
          tabindex="0"
          title={`${t("navAwsMonitor")} · ${ms.profile}`}
          aria-label={`${t("navAwsMonitor")} ${ms.profile}`}
        >
          <ServiceBrandIcon type="aws_monitor" size={16} />
          <span class="mon-dock-dot" class:is-prod={monIsProd}></span>
          <span class="area-badge {monIsProd ? 'area-badge-prod' : 'area-badge-ok'}">{ms.profile}</span>
          <button
            type="button"
            class="area-tab-close"
            title={`关闭 ${ms.profile}`}
            aria-label={`关闭 ${ms.profile}`}
            onclick={(e) => closeMonitorTab(ms.profile, e)}
          >×</button>
        </div>
      {/each}
      <button
        type="button"
        class="area-tab area-tab-icon"
        class:active={activePage === "sf"}
        onclick={() => switchPage("sf")}
        title={t("navSf")}
        aria-label={t("navSf")}
      >
        <ServiceBrandIcon type="salesforce" size={16} />
        {#if sfOrgs.length > 0}
          <span class="area-badge">{sfOrgs.length}</span>
        {/if}
      </button>
      <button
        type="button"
        class="area-tab area-tab-icon"
        class:active={activePage === "firebase"}
        onclick={() => switchPage("firebase")}
        title={t("navFirebase")}
        aria-label={t("navFirebase")}
      >
        <ServiceBrandIcon type="firebase" size={16} />
        {#if firebaseEnvs.length > 0}
          <span class="area-badge">{firebaseEnvs.length}</span>
        {/if}
      </button>
      <button
        type="button"
        class="area-tab area-tab-icon"
        class:active={activePage === "qr"}
        onclick={() => switchPage("qr")}
        title={t("navQr")}
        aria-label={t("navQr")}
      >
        <ServiceBrandIcon type="qr" size={16} />
        <span class="area-badge">6</span>
      </button>
      <button
        type="button"
        class="area-tab area-tab-icon"
        class:active={activePage === "playground"}
        onclick={() => switchPage("playground")}
        title="API Playground"
        aria-label="API Playground"
      >
        <ServiceBrandIcon type="api_playground" size={16} />
        <span class="area-badge">API</span>
      </button>
    </div>

    <div class="dock-sep"></div>

    <div class="area-nav-actions">
      <button
        class="btn btn-ghost btn-sm btn-icon"
        onclick={reloadAll}
        title={configPath ? `${t("reloadConfig")} (${configPath})` : t("reloadConfig")}
        aria-label={t("reloadConfig")}
      >
        <ServiceBrandIcon type="reload" size={13} />
      </button>
      <button
        class="btn btn-primary btn-sm btn-icon"
        onclick={() => (configModalOpen = true)}
        title={t("editYaml")}
        aria-label={t("editYaml")}
      >
        <ServiceBrandIcon type="yaml" size={13} />
      </button>
    </div>
  </nav>

  {#if toast}
    <div class="toast toast-{toast.type}">{toast.message}</div>
  {/if}

  {#each monitorSessions as ms (ms.profile)}
    <div
      class="monitor-full-wrap"
      style="display: {activePage === 'aws_monitor' && activeMonitorProfile === ms.profile ? 'block' : 'none'}"
    >
      <AwsMonitorPage
        session={ms}
        profileStatus={awsProfiles.find((p) => p.name === ms.profile) || null}
        {ssmTunnels}
        apiCatalogRoutes={playgroundCatalogRoutes}
        {invoke}
        onBackToSso={() => switchPage("aws")}
        onCopyText={copyText}
        onNotify={showToast}
      />
    </div>
  {/each}

  {#if playgroundMounted || activePage === "playground"}
    <div
      class="playground-full-wrap"
      style="display: {activePage === 'playground' ? 'block' : 'none'}"
    >
      <ApiPlaygroundPage
        invokeFn={invoke}
        {ssmTunnels}
        onCatalogUpdated={(nextRoutes) => {
          playgroundCatalogRoutes = nextRoutes;
        }}
        onNotify={(msg, kind) => showToast(msg, kind)}
      />
    </div>
  {/if}

  {#if activePage !== "aws_monitor" && activePage !== "playground"}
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
            <ServiceBrandIcon type={sectionIcon(section)} size={16} />
            <h2>{sectionTitle(section)}</h2>
          </div>
          <button
            class="btn btn-ghost btn-sm btn-icon"
            onclick={() => toggleCollapse(section.id)}
            title={collapsedMap[section.id] ? t("expand") : t("collapse")}
            aria-label={collapsedMap[section.id] ? t("expand") : t("collapse")}
          >
            <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              {#if collapsedMap[section.id]}
                <polyline points="9 6 15 12 9 18" />
              {:else}
                <polyline points="6 9 12 15 18 9" />
              {/if}
            </svg>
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
              onOpenMonitor={handleOpenAwsMonitor}
              onAddProfile={handleAwsAddProfile}
              onUpdateProfile={handleAwsUpdateProfile}
              onDeleteProfile={handleAwsDeleteProfile}
            />
          {:else if section.type === "ssm_tunnels"}
            <SsmTunnelSection
              tunnels={ssmTunnels}
              {awsProfiles}
              {selectedProfile}
              ssmTargetOptions={config.presets?.ssmTargets || []}
              ssmRemoteHostOptions={config.presets?.ssmRemoteHosts || []}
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
              source={firebaseSource}
              preset={firebasePreset}
              onRefreshEnvs={loadFirebaseEnvs}
              onFetchToken={handleFirebaseFetchToken}
              onSendFcm={handleFirebaseSend}
              onSendPhoneCode={handleFirebaseSendPhoneCode}
              onSignInPhone={handleFirebaseSignInPhone}
              onFetchIdToken={handleFirebaseFetchIdToken}
              onPushIdToken={handlePushIdTokenToPlayground}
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
  {/if}

  <ConfigModal
    open={configModalOpen}
    {configPath}
    {rawYaml}
    {config}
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
    padding: 10px 14px 18px;
    width: 100%;
    max-width: none;
    min-height: 100vh;
    box-sizing: border-box;
    margin: 0;
  }

  .app-shell.is-monitor-full {
    padding-right: 10px;
    padding-bottom: 10px;
  }

  .app-shell.is-playground-full {
    padding: 8px 10px;
    height: 100vh;
    overflow: hidden;
  }

  .playground-full-wrap {
    width: 100%;
    height: 100%;
  }

  .monitor-full-wrap {
    width: 100%;
    min-height: calc(100vh - 22px);
  }

  .floating-dock {
    position: fixed;
    z-index: 60;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px;
    border-radius: 10px;
    max-height: calc(100vh - 8px);
    max-width: calc(100vw - 8px);
    overflow: auto;
    scrollbar-width: none;
    background: color-mix(in srgb, var(--panel) 45%, transparent);
    backdrop-filter: blur(2px);
    border: 1px solid color-mix(in srgb, var(--border) 55%, transparent);
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.08);
    opacity: 0.28;
    transition:
      opacity 0.18s ease,
      background 0.18s ease,
      backdrop-filter 0.18s ease,
      border-color 0.18s ease,
      box-shadow 0.18s ease;
    user-select: none;
  }

  .floating-dock:hover,
  .floating-dock:focus-within {
    opacity: 1;
    background: color-mix(in srgb, var(--panel) 94%, transparent);
    backdrop-filter: blur(10px);
    border-color: var(--border);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.24);
  }

  .floating-dock::-webkit-scrollbar {
    display: none;
  }

  .floating-dock.is-dragging {
    opacity: 0.94;
    background: color-mix(in srgb, var(--panel) 94%, transparent);
    backdrop-filter: blur(10px);
    border-color: var(--border);
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.36);
  }

  .floating-dock.is-vertical {
    flex-direction: column;
    align-items: center;
    width: 42px;
  }

  .floating-dock.is-horizontal {
    flex-direction: row;
    flex-wrap: nowrap;
  }

  .dock-grip {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 12px;
    flex-shrink: 0;
    border-radius: 4px;
    color: var(--muted);
    cursor: grab;
  }

  .dock-grip:active {
    cursor: grabbing;
  }

  .dock-grip:hover {
    color: var(--text);
    background: rgba(148, 163, 184, 0.14);
  }

  .dock-orient-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 18px;
    flex-shrink: 0;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--card);
    color: var(--muted);
    cursor: pointer;
    padding: 0;
  }

  .dock-orient-btn:hover {
    color: var(--text);
    border-color: var(--accent);
  }

  .dock-sep {
    background: var(--border);
    flex-shrink: 0;
  }

  .floating-dock.is-vertical .dock-sep {
    width: 24px;
    height: 1px;
  }

  .floating-dock.is-horizontal .dock-sep {
    width: 1px;
    height: 20px;
  }

  .area-tabs-left {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .floating-dock.is-vertical .area-tabs-left,
  .floating-dock.is-vertical .area-nav-actions {
    flex-direction: column;
  }

  .area-nav-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .area-tab {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    padding: 4px 6px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--card);
    color: var(--muted);
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    flex-shrink: 0;
    transition: border-color 0.12s ease, background 0.12s ease, color 0.12s ease;
  }

  .floating-dock.is-vertical .area-tab {
    width: 32px;
    height: 28px;
    padding: 2px;
  }

  .floating-dock.is-vertical .area-badge {
    position: absolute;
    top: -4px;
    right: -4px;
    font-size: 8.5px;
    line-height: 1.1;
    padding: 1px 3px;
    max-width: 26px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }

  .floating-dock.is-vertical .area-tab .area-badge-ok:nth-of-type(2) {
    top: auto;
    bottom: -3px;
  }

  .floating-dock.is-vertical .btn-icon {
    width: 28px;
    height: 24px;
    padding: 2px;
  }

  .btn-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 4px 6px;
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

  .area-badge-prod {
    color: #fff !important;
    background: var(--err) !important;
    border-color: var(--err) !important;
    font-weight: 700;
  }

  .area-tab-monitor {
    padding-right: 4px;
    gap: 5px;
    cursor: pointer;
  }

  .floating-dock.is-vertical .area-tab-monitor {
    width: 32px;
    height: 28px;
    padding: 2px;
  }

  .floating-dock.is-vertical .area-tab-monitor .area-badge {
    display: none;
  }

  .mon-dock-dot {
    display: none;
  }

  .floating-dock.is-vertical .mon-dock-dot {
    display: block;
    position: absolute;
    bottom: 2px;
    right: 2px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
    border: 1px solid var(--panel);
    pointer-events: none;
  }

  .floating-dock.is-vertical .mon-dock-dot.is-prod {
    background: var(--err);
  }

  .floating-dock.is-vertical .area-tab-monitor .area-tab-close {
    position: absolute;
    top: -4px;
    right: -4px;
    width: 13px;
    height: 13px;
    font-size: 10px;
    background: var(--panel);
    border: 1px solid var(--border);
    opacity: 0;
    transition: opacity 0.12s ease;
  }

  .floating-dock.is-vertical .area-tab-monitor:hover .area-tab-close {
    opacity: 1;
  }

  .area-tab-close {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 15px;
    height: 15px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--muted);
    font-size: 12px;
    line-height: 1;
    cursor: pointer;
    flex-shrink: 0;
  }

  .area-tab-close:hover {
    background: rgba(239, 68, 68, 0.2);
    color: var(--err);
  }

  .dashboard-grid {
    display: grid;
    grid-template-columns: repeat(var(--grid-cols, 12), minmax(0, 1fr));
    gap: 10px;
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
    border-radius: 8px;
    overflow: hidden;
  }

  .panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }

  .panel-title-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .panel-header h2 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }

  .panel-type {
    font-size: 11px;
    color: var(--muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  :global(.module-body) {
    padding: 9px 12px;
    display: flex;
    flex-direction: column;
    gap: 7px;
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
    padding: 7px 10px;
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 8px;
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
    gap: 2px;
  }

  :global(.item-title-row) {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
  }

  :global(.item-title) {
    font-weight: 600;
    font-size: 12.5px;
  }

  :global(.item-sub) {
    color: var(--muted);
    font-size: 11.5px;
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

  :global(.badge-prod) {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.04em;
    background: var(--err);
    color: #ffffff;
  }

  :global(.item-card.is-prod-card) {
    border-color: rgba(239, 68, 68, 0.65);
    border-left: 4px solid var(--err);
    background: rgba(239, 68, 68, 0.06);
  }

  :global(tr.is-prod-row) {
    background: rgba(239, 68, 68, 0.06);
  }

  :global(tr.is-prod-row td:first-child) {
    border-left: 4px solid var(--err);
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

  :global(.btn-icon-sq) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 5px 7px;
    min-width: 28px;
    min-height: 28px;
  }

  :global(.spin) {
    animation: globalSpin 0.9s linear infinite;
  }

  @keyframes globalSpin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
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
