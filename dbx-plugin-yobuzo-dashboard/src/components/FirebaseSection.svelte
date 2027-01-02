<script>
  const PLACEHOLDER_TOKENS = new Set([
    "",
    "$deviceToken",
    "$driverDeviceToken",
    "fbQPiXRCRJa1er_W37M4cj:APA91bGCCrDvb5DJW97y227hFPGtj7vWpADPR5PCZFd8zXz0JPNqW4GGLUfZHsbAsAsx3QMZQxSohJShNU9l_5ZNWeY_wFIzjfxLMcYPCENvXE2g8RLuRYw",
  ]);

  const FCM_TEMPLATES = [
    // ── 预约 App (yobuzo-app) ──
    {
      id: "user-reserve",
      app: "yobuzo-app",
      appLabel: "预约 App",
      kind: "popup",
      name: "1. 预约/订单状态通知",
      keyHint: "data.reserve_id",
      desc: "检测到 reserve_id != null 时自动更新预约 ID 并跳转至「预约详情页」。",
      payload: {
        message: {
          token: "$deviceToken",
          notification: {
            title: "よぶぞーからのお知らせ",
            body: "予約状況が更新されました",
          },
          data: {
            reserve_id: "123456",
          },
          apns: {
            headers: {
              "apns-priority": "5",
            },
          },
        },
      },
    },
    {
      id: "user-grant-stamp",
      app: "yobuzo-app",
      appLabel: "预约 App",
      kind: "popup",
      name: "2. 印花（Stamp）发放通知",
      keyHint: "grantStampNotification",
      desc: "检测到 notificationType == grantStampNotification 时跳转至「印花页」。",
      payload: {
        message: {
          token: "$deviceToken",
          notification: {
            title: "前月ご利用分スタンプをお届けしました",
            body: "楽天ポイントギフトと交換できる「よぶぞースタンプ」をお届けしました。詳細はこちら",
          },
          data: {
            notificationType: "grantStampNotification",
          },
          apns: {
            headers: {
              "apns-priority": "5",
            },
          },
        },
      },
    },
    {
      id: "user-article",
      app: "yobuzo-app",
      appLabel: "预约 App",
      kind: "popup",
      name: "3. 公告/文章通知 (article)",
      keyHint: "notificationType=article",
      desc: "附带 articleName 与 articleUrl；当前 App 版本点击后因 reserve_id == null 回到首页。",
      payload: {
        message: {
          token: "$deviceToken",
          notification: {
            title: "お知らせがあります",
            body: "【テスト】プッシュ通知動作確認",
          },
          data: {
            notificationType: "article",
            articleName: "【テスト】プッシュ通知動作確認",
            articleUrl: "https://yobuzo.jp/news/1380/",
          },
          apns: {
            headers: {
              "apns-priority": "5",
            },
          },
        },
      },
    },
    {
      id: "user-plain",
      app: "yobuzo-app",
      appLabel: "预约 App",
      kind: "popup",
      name: "4. 普通纯提醒通知",
      keyHint: "无 data",
      desc: "不传 data（或无 reserve_id / 特殊 notificationType），点击仅回首页。",
      payload: {
        message: {
          token: "$deviceToken",
          notification: {
            title: "お知らせ",
            body: "キャンペーン実施中です",
          },
          apns: {
            headers: {
              "apns-priority": "5",
            },
          },
        },
      },
    },

    // ── 司机端 App (yobuzo-plus / yobuzo-dev) · 带弹窗 ──
    {
      id: "driver-auth-code",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "popup",
      name: "1. 登录验证码 (appSendAuthCode)",
      keyHint: "driverPhone + authCode",
      desc: "带弹窗通知，向司机端下发登录验证码。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          notification: {
            title: "よぶぞー",
            body: "認証コードを送ります。",
          },
          data: {
            driverPhone: "09012345678",
            authCode: "123456",
          },
        },
      },
    },
    {
      id: "driver-push-order",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "popup",
      name: "2. 指定司机派单 (pushOrder)",
      keyHint: "action=push-order",
      desc: "支持自定义铃声（APNS aiff / Android channel_id）；静默模式可移除 notification/apns/android。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          notification: {
            title: "よぶぞー",
            body: "新しい予約が入りました",
          },
          data: {
            action: "push-order",
            click_action: "FLUTTER_NOTIFICATION_CLICK",
            orderId: "10001",
            channelId: "order_sound_1",
          },
          apns: {
            payload: {
              aps: {
                sound: "sound/order_sound_1.aiff",
              },
            },
          },
          android: {
            notification: {
              channel_id: "order_sound_1",
            },
          },
        },
      },
    },
    {
      id: "driver-share-order",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "popup",
      name: "3. 共享订单推送 (pushOrderToSharedDriver)",
      keyHint: "action=push-share-order",
      desc: "共享/分享订单推送，含 newShareOrderReceived 与自定义铃声。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          notification: {
            title: "よぶぞー",
            body: "共有予約が入りました",
          },
          data: {
            action: "push-share-order",
            click_action: "FLUTTER_NOTIFICATION_CLICK",
            notificationType: "newShareOrderReceived",
            orderId: "10002",
            channelId: "order_sound_1",
          },
          apns: {
            payload: {
              aps: {
                sound: "sound/order_sound_1.aiff",
              },
            },
          },
          android: {
            notification: {
              channel_id: "order_sound_1",
            },
          },
        },
      },
    },
    {
      id: "driver-cancel-by-id",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "popup",
      name: "4. 接单后用户取消 (cancelOrderByDriverId)",
      keyHint: "action=cancel-order-by-driverId",
      desc: "接单后用户取消订单，附带 driverId / orderId / cancelReason / driverStatus。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          notification: {
            title: "よぶぞー",
            body: "現在の注文はキャンセルされました",
          },
          data: {
            action: "cancel-order-by-driverId",
            click_action: "FLUTTER_NOTIFICATION_CLICK",
            driverId: "2001",
            orderId: "10001",
            cancelReason: "ユーザー都合によるキャンセル",
            driverStatus: "1",
          },
        },
      },
    },
    {
      id: "driver-article",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "popup",
      name: "5. 运营/文章公告 (pushArticleToDrivers)",
      keyHint: "notificationType=article",
      desc: "向司机端推送运营后台或文章公告。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          notification: {
            title: "お知らせがあります",
            body: "【テスト】ドライバー向けお知らせ",
          },
          data: {
            notificationType: "article",
            articleName: "【テスト】ドライバー向けお知らせ",
            articleUrl: "https://example.com/article",
          },
        },
      },
    },
    {
      id: "driver-manual-match",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "popup",
      name: "6. 手动配车 (adminMatchOrderDriver)",
      keyHint: "action=admin_match_order_driver",
      desc: "手动配车推送（注：FirebasePushProxy 中当前已注释停用）。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          notification: {
            title: "よぶぞー",
            body: "新しい予約があります",
          },
          data: {
            action: "admin_match_order_driver",
            click_action: "FLUTTER_NOTIFICATION_CLICK",
            orderId: "10003",
          },
        },
      },
    },

    // ── 司机端 App (yobuzo-plus / yobuzo-dev) · 静默数据消息 ──
    {
      id: "driver-silent-cancel",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "silent",
      name: "7. 订单取消·静默 (cancelOrder)",
      keyHint: "action=cancel-order",
      desc: "静默数据消息（仅 data，无 notification，不弹窗）。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          data: {
            action: "cancel-order",
            orderId: "10001",
          },
        },
      },
    },
    {
      id: "driver-silent-booked",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "silent",
      name: "8. 已被他人预定·静默 (appBookedOrder)",
      keyHint: "action=booked-order",
      desc: "静默数据消息：通知所有司机该订单已被其他司机预定。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          data: {
            action: "booked-order",
            orderId: "10001",
          },
        },
      },
    },
    {
      id: "driver-silent-cancel-appoint",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "silent",
      name: "9. 司机取消预约成功·静默 (appUpdateAppointOrderDriver)",
      keyHint: "action=cancel-appoint-order",
      desc: "静默数据消息：司机取消预约订单成功通知。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          data: {
            action: "cancel-appoint-order",
            driverId: "2001",
            orderId: "10001",
            orderStatus: "CANCEL",
          },
        },
      },
    },
    {
      id: "driver-silent-web-update",
      app: "yobuzo-dev",
      appLabel: "司机端 Plus",
      kind: "silent",
      name: "10. Web 更新订单状态·静默 (webUpdateOrder)",
      keyHint: "action=user-order-confirm/cancel",
      desc: "静默数据消息：action 可为 user-order-confirm 或 user-order-cancel。",
      payload: {
        message: {
          token: "$driverDeviceToken",
          data: {
            action: "user-order-confirm",
            driverId: "2001",
            orderId: "10001",
          },
        },
      },
    },
  ];

  import { t } from "../lib/i18n.svelte.js";
  import { isProdEnv } from "../lib/env.js";

  let {
    envs = [],
    loading = false,
    source = "connection",
    preset = {},
    onRefreshEnvs,
    onFetchToken,
    onSendFcm,
    onSendPhoneCode,
    onSignInPhone,
    onFetchIdToken,
    onPushIdToken,
    onCopyText,
  } = $props();

  let fbMainTab = $state("fcm"); // "fcm" | "phone"
  let webApiKey = $state("");
  let testPhone = $state("");
  let testCode = $state("");
  let phoneSessionInfo = $state("");
  let phoneIdToken = $state("");
  let phoneMeta = $state(null);
  let phoneBusy = $state(false);
  let phoneError = $state("");
  let phoneLogs = $state([]);

  $effect(() => {
    if (!webApiKey && preset?.webApiKey) webApiKey = preset.webApiKey;
    if (!testPhone && preset?.testPhone) testPhone = preset.testPhone;
    if (!testCode && preset?.testCode) testCode = preset.testCode;
  });

  async function runOneClickPhoneIdToken() {
    if (!onFetchIdToken) return;
    phoneBusy = true;
    phoneError = "";
    phoneLogs = [];
    try {
      const res = await onFetchIdToken({ webApiKey, phoneNumber: testPhone, code: testCode });
      phoneLogs = Array.isArray(res?.logs) ? res.logs : [];
      if (res?.sessionInfo) phoneSessionInfo = res.sessionInfo;
      if (res?.success && res?.idToken) {
        phoneIdToken = res.idToken;
        phoneMeta = {
          phoneNumber: res.phoneNumber || testPhone,
          localId: res.localId || "",
          expiresIn: res.expiresIn || "3600",
        };
      } else {
        phoneError = res?.error || "获取 idToken 失败";
      }
    } finally {
      phoneBusy = false;
    }
  }

  async function runStep1SendCode() {
    if (!onSendPhoneCode) return;
    phoneBusy = true;
    phoneError = "";
    try {
      const res = await onSendPhoneCode({ webApiKey, phoneNumber: testPhone });
      phoneLogs = [...phoneLogs, ...(Array.isArray(res?.logs) ? res.logs : [])];
      if (res?.success && res?.sessionInfo) {
        phoneSessionInfo = res.sessionInfo;
      } else {
        phoneError = res?.error || "Step 1 发送失败";
      }
    } finally {
      phoneBusy = false;
    }
  }

  async function runStep2SignIn() {
    if (!onSignInPhone) return;
    phoneBusy = true;
    phoneError = "";
    try {
      const res = await onSignInPhone({ webApiKey, sessionInfo: phoneSessionInfo, code: testCode });
      phoneLogs = [...phoneLogs, ...(Array.isArray(res?.logs) ? res.logs : [])];
      if (res?.success && res?.idToken) {
        phoneIdToken = res.idToken;
        phoneMeta = {
          phoneNumber: res.phoneNumber || testPhone,
          localId: res.localId || "",
          expiresIn: res.expiresIn || "3600",
        };
      } else {
        phoneError = res?.error || "Step 2 登录失败";
      }
    } finally {
      phoneBusy = false;
    }
  }

  let activeEnvId = $state("");
  let tokenStateMap = $state({});
  let logsMap = $state({});
  let urlMap = $state({});
  let payloadTextMap = $state({});
  let deviceTokenMap = $state({});
  let selectedTemplateMap = $state({});
  let sendStateMap = $state({});
  let showTokenMap = $state({});

  function appForEnv(env) {
    const pid = (env?.projectId || "").toLowerCase();
    const name = (env?.envName || "").toLowerCase();
    if (
      pid === "yobuzo-dev" ||
      pid.includes("dev") ||
      name.includes("driver") ||
      name.includes("plus") ||
      name.includes("dev")
    ) {
      return "yobuzo-dev";
    }
    return "yobuzo-app";
  }

  function templatesForEnv(env) {
    const app = appForEnv(env);
    return FCM_TEMPLATES.filter((t) => t.app === app);
  }

  function defaultTemplateForEnv(env) {
    const list = templatesForEnv(env);
    if (appForEnv(env) === "yobuzo-dev") {
      return list.find((t) => t.id === "driver-push-order") || list[0];
    }
    return list[0];
  }

  $effect(() => {
    if (envs.length > 0 && (!activeEnvId || !envs.some((e) => e.id === activeEnvId))) {
      activeEnvId = envs[0].id;
    }
    const nextUrls = { ...urlMap };
    const nextPayloads = { ...payloadTextMap };
    const nextSelected = { ...selectedTemplateMap };
    const nextTokens = { ...deviceTokenMap };
    let changed = false;

    for (const env of envs) {
      if (nextUrls[env.id] === undefined) {
        const pid = env.projectId || appForEnv(env);
        nextUrls[env.id] = `https://fcm.googleapis.com/v1/projects/${pid}/messages:send`;
        changed = true;
      }
      if (nextSelected[env.id] === undefined) {
        const defTpl = defaultTemplateForEnv(env);
        nextSelected[env.id] = defTpl.id;
        nextPayloads[env.id] = JSON.stringify(defTpl.payload, null, 2);
        nextTokens[env.id] = defTpl.payload.message.token || "";
        changed = true;
      }
    }
    if (changed) {
      urlMap = nextUrls;
      payloadTextMap = nextPayloads;
      selectedTemplateMap = nextSelected;
      deviceTokenMap = nextTokens;
    }
  });

  let activeEnv = $derived(envs.find((e) => e.id === activeEnvId) || envs[0] || null);
  let activeTokenState = $derived(activeEnv ? tokenStateMap[activeEnv.id] || {} : {});
  let activeLogs = $derived(activeEnv ? logsMap[activeEnv.id] || [] : []);
  let activeSendState = $derived(activeEnv ? sendStateMap[activeEnv.id] || {} : {});

  function appendLogs(envId, entries) {
    if (!entries || entries.length === 0) return;
    const prev = logsMap[envId] || [];
    logsMap = { ...logsMap, [envId]: [...prev, ...entries] };
  }

  function clearLogs(envId) {
    logsMap = { ...logsMap, [envId]: [] };
  }

  async function fetchTokenForEnv(env) {
    if (!env?.valid) return;
    tokenStateMap = {
      ...tokenStateMap,
      [env.id]: {
        ...(tokenStateMap[env.id] || {}),
        loading: true,
        error: "",
      },
    };
    const res = await onFetchToken(env);
    if (res?.logs) {
      appendLogs(env.id, res.logs);
    }
    if (res?.success) {
      tokenStateMap = {
        ...tokenStateMap,
        [env.id]: {
          loading: false,
          accessToken: res.accessToken || "",
          expiresAt: res.expiresAt || 0,
          expiresIn: res.expiresIn || 0,
          durationMs: res.durationMs || 0,
          error: "",
        },
      };
    } else {
      tokenStateMap = {
        ...tokenStateMap,
        [env.id]: {
          ...(tokenStateMap[env.id] || {}),
          loading: false,
          error: res?.error || "获取 Token 失败",
        },
      };
    }
  }

  async function fetchAllTokens() {
    for (const env of envs) {
      if (env.valid) {
        await fetchTokenForEnv(env);
      }
    }
  }

  function parsePayloadSafe(envId) {
    try {
      return JSON.parse(payloadTextMap[envId] || "{}");
    } catch {
      return null;
    }
  }

  function applyTemplate(envId, tpl) {
    const envToken = deviceTokenMap[envId] || "";
    const nextPayload = structuredClone(tpl.payload);
    if (envToken && !PLACEHOLDER_TOKENS.has(envToken)) {
      nextPayload.message.token = envToken;
    } else {
      deviceTokenMap = { ...deviceTokenMap, [envId]: nextPayload.message.token || "" };
    }
    selectedTemplateMap = { ...selectedTemplateMap, [envId]: tpl.id };
    payloadTextMap = {
      ...payloadTextMap,
      [envId]: JSON.stringify(nextPayload, null, 2),
    };
  }

  function updateQuickField(envId, field, value) {
    const parsed = parsePayloadSafe(envId) || { message: {} };
    if (!parsed.message || typeof parsed.message !== "object") parsed.message = {};
    if (field === "token") {
      parsed.message.token = value;
      deviceTokenMap = { ...deviceTokenMap, [envId]: value };
    } else if (field === "title" || field === "body") {
      if (!parsed.message.notification || typeof parsed.message.notification !== "object") {
        parsed.message.notification = {};
      }
      parsed.message.notification[field] = value;
    }
    payloadTextMap = {
      ...payloadTextMap,
      [envId]: JSON.stringify(parsed, null, 2),
    };
  }

  function updateRawPayload(envId, rawText) {
    payloadTextMap = { ...payloadTextMap, [envId]: rawText };
    try {
      const parsed = JSON.parse(rawText);
      if (typeof parsed?.message?.token === "string") {
        deviceTokenMap = { ...deviceTokenMap, [envId]: parsed.message.token };
      }
    } catch {
      // Ignore while user is typing invalid JSON
    }
  }

  function formatJson(envId) {
    const parsed = parsePayloadSafe(envId);
    if (!parsed) return;
    payloadTextMap = {
      ...payloadTextMap,
      [envId]: JSON.stringify(parsed, null, 2),
    };
  }

  async function handleSend(env) {
    const parsed = parsePayloadSafe(env.id);
    if (!parsed) {
      sendStateMap = {
        ...sendStateMap,
        [env.id]: {
          loading: false,
          error: "Request JSON 格式无效，请检查语法",
        },
      };
      return;
    }

    sendStateMap = {
      ...sendStateMap,
      [env.id]: { loading: true, error: "", response: null },
    };

    const currentToken = tokenStateMap[env.id]?.accessToken || "";
    const res = await onSendFcm({
      env,
      accessToken: currentToken,
      url: urlMap[env.id] || "",
      payload: parsed,
    });

    if (res?.logs) {
      appendLogs(env.id, res.logs);
    }
    if (res?.accessToken && res.accessToken !== currentToken) {
      tokenStateMap = {
        ...tokenStateMap,
        [env.id]: {
          loading: false,
          accessToken: res.accessToken,
          expiresAt: res.expiresAt || 0,
          error: "",
        },
      };
    }

    sendStateMap = {
      ...sendStateMap,
      [env.id]: {
        loading: false,
        success: Boolean(res?.success),
        status: res?.status || 0,
        durationMs: res?.durationMs || 0,
        responseBody: res?.responseBody,
        error: res?.error || "",
      },
    };
  }

  function formatExpiry(expiresAt) {
    if (!expiresAt) return "";
    const diff = expiresAt - Math.floor(Date.now() / 1000);
    if (diff <= 0) return "已过期";
    const mins = Math.floor(diff / 60);
    const secs = diff % 60;
    return `剩余 ${mins}m ${secs}s`;
  }
</script>

<div class="section-body">
  <div class="fb-main-tabs" role="tablist" aria-label="Firebase 功能切换">
    <button
      type="button"
      role="tab"
      aria-selected={fbMainTab === "fcm"}
      class="fb-main-tab"
      class:active={fbMainTab === "fcm"}
      onclick={() => (fbMainTab = "fcm")}
    >
      FCM 推送消息 ({envs.length})
    </button>
    <button
      type="button"
      role="tab"
      aria-selected={fbMainTab === "phone"}
      class="fb-main-tab"
      class:active={fbMainTab === "phone"}
      onclick={() => (fbMainTab = "phone")}
    >
      手机测试号换取 idToken
    </button>
  </div>

  {#if fbMainTab === "phone"}
    <!-- Firebase Identity Toolkit Phone Auth -> idToken Helper -->
    <div class="fb-phone-card">
      <div class="fb-phone-head">
        <strong>📱 手机测试号换取 <code>idToken</code>（Identity Toolkit REST API）</strong>
        <span class="fb-phone-sub">供 <code>POST /api/v1/app/common/login</code> 使用，需在 Firebase Console 绑定测试手机号</span>
      </div>

      <div class="fb-phone-body">
        <div class="fb-phone-grid">
          <label class="fb-pf fb-pf-wide">
            <span>Firebase Web API Key</span>
            <input class="input" bind:value={webApiKey} placeholder="AIzaSy...（也可在 dashboard.yaml 的 presets.firebase.webApiKey 中配置）" />
          </label>
          <label class="fb-pf">
            <span>测试手机号 (E.164)</span>
            <input class="input" bind:value={testPhone} placeholder="+819012345678" />
          </label>
          <label class="fb-pf">
            <span>固定验证码</span>
            <input class="input" bind:value={testCode} placeholder="123456" />
          </label>
        </div>

        <div class="fb-phone-actions">
          <button
            type="button"
            class="btn btn-primary btn-sm"
            disabled={phoneBusy || !webApiKey.trim() || !testPhone.trim() || !testCode.trim()}
            onclick={runOneClickPhoneIdToken}
          >
            {phoneBusy ? "请求中..." : "一键换取 idToken"}
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-sm"
            disabled={phoneBusy || !webApiKey.trim() || !testPhone.trim()}
            onclick={runStep1SendCode}
          >
            1. 发送验证码 (sendVerificationCode)
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-sm"
            disabled={phoneBusy || !phoneSessionInfo.trim() || !testCode.trim()}
            onclick={runStep2SignIn}
          >
            2. 换取 idToken (signInWithPhoneNumber)
          </button>
        </div>

        {#if phoneError}
          <div class="fb-phone-err">⚠ {phoneError}</div>
        {/if}

        {#if phoneSessionInfo}
          <div class="fb-phone-kv">
            <span class="fb-kv-label">sessionInfo</span>
            <code class="fb-kv-val">{phoneSessionInfo}</code>
          </div>
        {/if}

        {#if phoneIdToken}
          <div class="fb-idtoken-box">
            <div class="fb-idtoken-head">
              <span class="badge-ok">✓ 已获取 idToken</span>
              {#if phoneMeta}
                <span class="hint">{phoneMeta.phoneNumber} · 有效 {phoneMeta.expiresIn}s · uid: {phoneMeta.localId}</span>
              {/if}
              <div class="fb-idtoken-btns">
                <button type="button" class="btn btn-ghost btn-sm" onclick={() => onCopyText?.(phoneIdToken, "idToken")}>
                  复制 idToken
                </button>
                {#if onPushIdToken}
                  <button type="button" class="btn btn-primary btn-sm" onclick={() => onPushIdToken(phoneIdToken, "YOBUZO_PLUS")}>
                    写入 Playground (YOBUZO_PLUS)
                  </button>
                {/if}
              </div>
            </div>
            <textarea class="fb-idtoken-ta" readonly rows="3" value={phoneIdToken}></textarea>
          </div>
        {/if}

        {#if phoneLogs.length > 0}
          <pre class="fb-phone-logs">{phoneLogs.map((l) => `[${l.timestamp}] [${l.level}] ${l.message}`).join("\n")}</pre>
        {/if}
      </div>
    </div>
  {:else}
  <div class="toolbar-row">
    <span class="hint">
      共 {envs.length} 个环境（来源：<strong>{source === "yaml" ? "dashboard.yaml (presets.firebase.credentialsPath)" : "Connection 兜底"}</strong>）
    </span>
    <div class="toolbar-actions">
      <button
        class="btn btn-primary btn-sm fb-icon-label"
        onclick={fetchAllTokens}
        disabled={loading || envs.length === 0}
        title={t("fbFetchAllTokens")}
      >
        <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="m21 2-2 2m-7.61 7.61a5.5 5.5 0 1 1-7.778 7.778 5.5 5.5 0 0 1 7.777-7.777zm0 0L15.5 7.5m0 0 3 3L22 7l-3-3m-3.5 3.5L19 4" />
        </svg>
        <span>{t("fbFetchAllTokens")}</span>
      </button>
      <button
        class="btn btn-ghost btn-sm fb-icon-label"
        onclick={onRefreshEnvs}
        disabled={loading}
        title={t("fbRefreshEnvs")}
      >
        <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M21 12a9 9 0 1 1-2.64-6.36" />
          <path d="M21 3v6h-6" />
        </svg>
        <span>{t("fbRefreshEnvs")}</span>
      </button>
    </div>
  </div>

  {#if envs.length === 0}
    <div class="empty-state">
      未配置 Firebase 证书文件。请在左侧连接的「编辑连接」中填写 <code>firebase_credentials</code>
      （支持多个文件用 <code>;</code> 或换行分隔，例如 <code>staging=C:\keys\staging.json; prod=C:\keys\prod.json</code>）。
    </div>
  {:else}
    <div class="env-tabs" role="tablist">
      {#each envs as env (env.id)}
        {@const ts = tokenStateMap[env.id] || {}}
        {@const envIsProd = isProdEnv(env.envName, env.projectId)}
        <button
          class="env-tab"
          class:active={activeEnv?.id === env.id}
          class:is-prod-tab={envIsProd}
          onclick={() => (activeEnvId = env.id)}
          role="tab"
          aria-selected={activeEnv?.id === env.id}
        >
          <span
            class="dot"
            class:dot-ok={Boolean(ts.accessToken)}
            class:dot-err={!env.valid || Boolean(ts.error)}
          ></span>
          {#if envIsProd}
            <span class="badge-prod">{t("prodEnvBadge")}</span>
          {/if}
          <span>{env.envName}</span>
          {#if env.projectId}
            <span class="env-pid">{env.projectId}</span>
          {/if}
        </button>
      {/each}
    </div>

    {#if activeEnv}
      {@const activeIsProd = isProdEnv(activeEnv.envName, activeEnv.projectId)}
      {@const quickParsed = parsePayloadSafe(activeEnv.id)}
      {@const envApp = appForEnv(activeEnv)}
      {@const visibleTemplates = templatesForEnv(activeEnv)}
      {@const selectedTplId = selectedTemplateMap[activeEnv.id] || ""}
      {@const selectedTpl = visibleTemplates.find((t) => t.id === selectedTplId) || visibleTemplates[0] || null}

      <div class="env-detail" class:is-prod-detail={activeIsProd}>
        {#if activeIsProd}
          <div class="fb-prod-warn" role="alert">
            <span class="badge-prod">{t("prodEnvBadge")}</span>
            <span>{t("prodFirebaseWarn")}</span>
          </div>
        {/if}
        <div class="subcard fb-card-env" class:has-token={Boolean(activeTokenState.accessToken)}>
          <div class="subcard-head">
            <div class="fb-env-title">
              <strong>{activeEnv.envName}</strong>
              {#if activeEnv.projectId}
                <span class="tag">Project: {activeEnv.projectId}</span>
              {/if}
              {#if activeEnv.clientEmail}
                <span class="muted-small">{activeEnv.clientEmail}</span>
              {/if}
            </div>
            <div class="subcard-actions">
              <button
                class="btn btn-primary btn-sm fb-icon-label"
                onclick={() => fetchTokenForEnv(activeEnv)}
                disabled={!activeEnv.valid || activeTokenState.loading}
              >
                <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="m21 2-2 2m-7.61 7.61a5.5 5.5 0 1 1-7.778 7.778 5.5 5.5 0 0 1 7.777-7.777zm0 0L15.5 7.5m0 0 3 3L22 7l-3-3m-3.5 3.5L19 4" />
                </svg>
                <span>{activeTokenState.accessToken ? t("fbRefreshToken") : t("fbFetchToken")}</span>
              </button>
              {#if activeTokenState.accessToken}
                <button
                  class="btn btn-ghost btn-sm fb-icon-label"
                  onclick={() => onCopyText(activeTokenState.accessToken)}
                >
                  <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <rect x="9" y="9" width="13" height="13" rx="2" />
                    <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
                  </svg>
                  <span>{t("fbCopyToken")}</span>
                </button>
              {/if}
            </div>
          </div>

          <div class="cred-path" title={activeEnv.credentialPath}>
            证书路径: <code>{activeEnv.credentialPath}</code>
          </div>

          {#if !activeEnv.valid}
            <div class="err-box">{activeEnv.error}</div>
          {:else if activeTokenState.error}
            <div class="err-box">{activeTokenState.error}</div>
          {:else if activeTokenState.accessToken}
            <div class="token-box">
              <div class="token-meta">
                <span class="badge-ok">Access Token 已就绪</span>
                {#if activeTokenState.expiresAt}
                  <span class="muted-small">{formatExpiry(activeTokenState.expiresAt)}</span>
                {/if}
                <button
                  class="link-btn"
                  onclick={() =>
                    (showTokenMap = {
                      ...showTokenMap,
                      [activeEnv.id]: !showTokenMap[activeEnv.id],
                    })}
                >
                  {showTokenMap[activeEnv.id] ? "隐藏" : "展开完整 Token"}
                </button>
              </div>
              <pre class="token-pre" class:collapsed={!showTokenMap[activeEnv.id]}>{activeTokenState.accessToken}</pre>
            </div>
          {:else}
            <div class="muted-small">尚未获取 Token，点击右上角「获取 Token」或直接发送 FCM 时自动获取。</div>
          {/if}
        </div>

        <div class="subcard fb-card-tpl">
          <div class="subcard-head">
            <div class="tpl-head-left">
              <strong>推送消息模板一览（{envApp === "yobuzo-dev" ? "司机端 Plus · yobuzo-dev" : "预约 App · yobuzo-app"}，共 {visibleTemplates.length} 种）</strong>
            </div>
          </div>

          <div class="tpl-grid">
            {#each visibleTemplates as tpl (tpl.id)}
              <button
                type="button"
                class="tpl-card"
                class:active={selectedTpl?.id === tpl.id}
                onclick={() => applyTemplate(activeEnv.id, tpl)}
              >
                <div class="tpl-top">
                  <span class="tpl-name">{tpl.name}</span>
                  <span class="tpl-badges">
                    <span class="tpl-kind" class:silent={tpl.kind === "silent"}>
                      {tpl.kind === "silent" ? "静默" : "弹窗"}
                    </span>
                  </span>
                </div>
                <div class="tpl-key"><code>{tpl.keyHint}</code></div>
              </button>
            {/each}
          </div>

          {#if selectedTpl}
            <div class="tpl-desc">
              <strong>当前模板说明：</strong>{selectedTpl.desc}
            </div>
          {/if}
        </div>

        <div class="two-col">
          <div class="subcard fb-card-send">
            <div class="subcard-head">
              <strong>FCM v1 (messages:send)</strong>
              <button
                class="btn btn-ghost btn-sm fb-icon-label"
                onclick={() => formatJson(activeEnv.id)}
              >
                <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M8 5a2 2 0 0 0-2 2v3a2 2 0 0 1-2 2 2 2 0 0 1 2 2v3a2 2 0 0 0 2 2" />
                  <path d="M16 5a2 2 0 0 1 2 2v3a2 2 0 0 0 2 2 2 2 0 0 0-2 2v3a2 2 0 0 1-2 2" />
                </svg>
                <span>{t("fbFormatJson")}</span>
              </button>
            </div>

            <div class="form-grid">
              <label class="field">
                <span>API Endpoint URL</span>
                <input
                  type="text"
                  value={urlMap[activeEnv.id] || ""}
                  oninput={(e) => (urlMap = { ...urlMap, [activeEnv.id]: e.currentTarget.value })}
                />
              </label>

              <label class="field">
                <span>Device Token — {activeEnv.envName} (<code>message.token</code>)</span>
                <input
                  type="text"
                  value={deviceTokenMap[activeEnv.id] ?? quickParsed?.message?.token ?? ""}
                  oninput={(e) => updateQuickField(activeEnv.id, "token", e.currentTarget.value)}
                />
              </label>

              {#if quickParsed?.message?.notification}
                <div class="field-row">
                  <label class="field">
                    <span>通知标题 (<code>notification.title</code>)</span>
                    <input
                      type="text"
                      value={quickParsed?.message?.notification?.title || ""}
                      oninput={(e) => updateQuickField(activeEnv.id, "title", e.currentTarget.value)}
                    />
                  </label>
                  <label class="field">
                    <span>通知正文 (<code>notification.body</code>)</span>
                    <input
                      type="text"
                      value={quickParsed?.message?.notification?.body || ""}
                      oninput={(e) => updateQuickField(activeEnv.id, "body", e.currentTarget.value)}
                    />
                  </label>
                </div>
              {:else}
                <div class="silent-note">当前为静默数据消息（仅 <code>data</code> 节点，无 <code>notification</code> 弹窗）。</div>
              {/if}

              <label class="field">
                <span>Request JSON Body</span>
                <textarea
                  rows="13"
                  value={payloadTextMap[activeEnv.id] || ""}
                  oninput={(e) => updateRawPayload(activeEnv.id, e.currentTarget.value)}
                ></textarea>
              </label>
            </div>

            <div class="send-bar">
              <button
                class="btn btn-primary fb-icon-label fb-send-btn"
                onclick={() => handleSend(activeEnv)}
                disabled={!activeEnv.valid || activeSendState.loading}
              >
                <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <line x1="22" y1="2" x2="11" y2="13" />
                  <polygon points="22 2 15 22 11 13 2 9 22 2" />
                </svg>
                <span>{activeSendState.loading ? t("fbSending") : t("fbSend")}</span>
              </button>
              {#if activeSendState.status}
                <span class={activeSendState.success ? "badge-ok" : "badge-err"}>
                  HTTP {activeSendState.status} · {activeSendState.durationMs}ms
                </span>
              {/if}
            </div>

            {#if activeSendState.error && !activeSendState.responseBody}
              <div class="err-box">{activeSendState.error}</div>
            {/if}
            {#if activeSendState.responseBody !== undefined && activeSendState.responseBody !== null}
              <div class="resp-box">
                <div class="muted-small">Response Body:</div>
                <pre class="resp-pre">{typeof activeSendState.responseBody === "string"
                    ? activeSendState.responseBody
                    : JSON.stringify(activeSendState.responseBody, null, 2)}</pre>
              </div>
            {/if}
          </div>

          <div class="subcard log-card fb-card-log">
            <div class="subcard-head">
              <strong>Logs ({activeLogs.length})</strong>
              <button
                class="btn btn-ghost btn-sm fb-icon-label"
                onclick={() => clearLogs(activeEnv.id)}
              >
                <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <polyline points="3 6 5 6 21 6" />
                  <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
                </svg>
                <span>{t("fbClearLogs")}</span>
              </button>
            </div>
            <div class="log-list">
              {#if activeLogs.length === 0}
                <div class="muted-small">暂无执行日志。获取 Token 或调用 FCM API 后将在此实时记录过程。</div>
              {:else}
                {#each activeLogs as entry, idx (idx)}
                  <div class="log-line log-{entry.level.toLowerCase()}">
                    <span class="log-ts">[{entry.timestamp}]</span>
                    <span class="log-lvl">[{entry.level}]</span>
                    <span class="log-msg">{entry.message}</span>
                  </div>
                {/each}
              {/if}
            </div>
          </div>
        </div>
      </div>
    {/if}
  {/if}
  {/if}
</div>

<style>
  .env-tab.is-prod-tab {
    border-color: rgba(239, 68, 68, 0.55);
  }
  .env-tab.is-prod-tab.active {
    background: rgba(239, 68, 68, 0.14);
    border-color: var(--err);
  }
  .fb-prod-warn {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    border-radius: 8px;
    background: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.55);
    color: var(--err);
    font-size: 12px;
    font-weight: 600;
  }
  .env-detail.is-prod-detail > .subcard:first-of-type {
    border-color: rgba(239, 68, 68, 0.55);
    border-left: 4px solid var(--err);
  }
  .btn-icon-sq {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 5px 7px;
    min-width: 28px;
    min-height: 28px;
  }
  .section-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .toolbar-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .toolbar-actions {
    display: flex;
    gap: 8px;
  }
  .hint, .muted-small {
    font-size: 12px;
    color: var(--muted);
  }
  .env-tabs {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    border-bottom: 1px solid var(--border);
    padding-bottom: 8px;
  }
  .env-tab {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--card);
    color: var(--text);
    font-size: 12.5px;
    cursor: pointer;
  }
  .env-tab.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, var(--card));
    font-weight: 600;
  }
  .env-pid {
    font-size: 11px;
    color: var(--muted);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muted);
  }
  .dot-ok { background: var(--ok); }
  .dot-err { background: var(--err); }
  .env-detail {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .subcard {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .subcard-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .subcard-actions {
    display: flex;
    gap: 8px;
  }
  .cred-path {
    font-size: 12px;
    color: var(--muted);
    word-break: break-all;
  }
  .token-box {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .token-meta {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .token-pre {
    margin: 0;
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--bg);
    font-family: ui-monospace, Consolas, monospace;
    font-size: 11.5px;
    word-break: break-all;
    white-space: pre-wrap;
  }
  .token-pre.collapsed {
    max-height: 44px;
    overflow: hidden;
  }
  .link-btn {
    background: none;
    border: none;
    color: var(--accent);
    cursor: pointer;
    font-size: 12px;
    padding: 0;
  }
  .tpl-head-left {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .tpl-filters {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .filter-pill {
    padding: 3px 10px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--muted);
    font-size: 11.5px;
    cursor: pointer;
  }
  .filter-pill.active {
    border-color: var(--accent);
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, var(--bg));
    font-weight: 600;
  }
  .tpl-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 8px;
  }
  .tpl-card {
    text-align: left;
    padding: 8px 10px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 4px;
    transition: border-color 0.12s ease, background 0.12s ease;
  }
  .tpl-card:hover {
    border-color: color-mix(in srgb, var(--accent) 60%, var(--border));
  }
  .tpl-card.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, var(--bg));
  }
  .tpl-top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 6px;
  }
  .tpl-name {
    font-size: 12px;
    font-weight: 600;
    line-height: 1.3;
  }
  .tpl-badges {
    display: inline-flex;
    gap: 4px;
    flex-shrink: 0;
  }
  .tpl-app, .tpl-kind {
    font-size: 10px;
    padding: 1px 5px;
    border-radius: 4px;
    border: 1px solid var(--border);
    color: var(--muted);
  }
  .tpl-kind.silent {
    color: var(--warn);
    border-color: color-mix(in srgb, var(--warn) 45%, transparent);
  }
  .tpl-key {
    font-size: 11px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tpl-desc {
    font-size: 12px;
    color: var(--muted);
    padding: 6px 10px;
    border-radius: 6px;
    background: var(--bg);
    border: 1px solid var(--border);
  }
  .warn-inline {
    color: var(--warn);
  }
  .silent-note {
    font-size: 12px;
    color: var(--warn);
    padding: 6px 10px;
    border-radius: 6px;
    border: 1px solid color-mix(in srgb, var(--warn) 35%, transparent);
    background: color-mix(in srgb, var(--warn) 8%, transparent);
  }
  .two-col {
    display: grid;
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
    gap: 12px;
  }
  @media (max-width: 960px) {
    .two-col {
      grid-template-columns: 1fr;
    }
  }
  .form-grid {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .field-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
    color: var(--muted);
  }
  .field input,
  .field textarea {
    width: 100%;
    box-sizing: border-box;
    padding: 7px 9px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    font-size: 12px;
    font-family: ui-monospace, Consolas, monospace;
  }
  .send-bar {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .resp-box {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .resp-pre {
    margin: 0;
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--bg);
    font-family: ui-monospace, Consolas, monospace;
    font-size: 11.5px;
    max-height: 220px;
    overflow: auto;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .log-card {
    min-height: 300px;
  }
  .log-list {
    flex: 1;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 8px 10px;
    font-family: ui-monospace, Consolas, monospace;
    font-size: 11.5px;
    max-height: 460px;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .log-line {
    line-height: 1.45;
    word-break: break-word;
  }
  .log-ts { color: var(--muted); }
  .log-lvl { font-weight: 600; margin: 0 4px; }
  .log-ok .log-lvl { color: var(--ok); }
  .log-error .log-lvl, .log-error .log-msg { color: var(--err); }
  .log-info .log-lvl { color: var(--accent); }
  .err-box {
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid color-mix(in srgb, var(--err) 45%, transparent);
    background: color-mix(in srgb, var(--err) 12%, transparent);
    color: var(--err);
    font-size: 12px;
    word-break: break-word;
  }
  .badge-ok {
    font-size: 11.5px;
    padding: 2px 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--ok) 18%, transparent);
    color: var(--ok);
    font-weight: 600;
  }
  .badge-err {
    font-size: 11.5px;
    padding: 2px 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--err) 18%, transparent);
    color: var(--err);
    font-weight: 600;
  }
  .tag {
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--accent);
    margin-left: 6px;
  }
  .fb-card-env {
    border-left: 3px solid #3b82f6;
    box-shadow: 0 2px 10px rgba(15, 23, 42, 0.05);
  }
  .fb-card-env.has-token {
    border-left-color: #10b981;
  }
  .fb-card-tpl {
    border-left: 3px solid #8b5cf6;
    box-shadow: 0 2px 10px rgba(15, 23, 42, 0.05);
  }
  .fb-card-send {
    border-left: 3px solid #0ea5e9;
    box-shadow: 0 2px 10px rgba(15, 23, 42, 0.05);
  }
  .fb-card-log {
    border-left: 3px solid #64748b;
    box-shadow: 0 2px 10px rgba(15, 23, 42, 0.05);
  }
  .fb-env-title {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .fb-icon-label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .fb-send-btn {
    padding: 6px 14px;
    font-weight: 600;
  }
  .fb-main-tabs {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px;
    border-radius: 8px;
    background: var(--bg);
    border: 1px solid var(--border);
    align-self: flex-start;
  }
  .fb-main-tab {
    border: none;
    background: transparent;
    color: var(--muted);
    font-size: 12.5px;
    font-weight: 600;
    padding: 5px 14px;
    border-radius: 6px;
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
  }
  .fb-main-tab:hover {
    color: var(--text);
  }
  .fb-main-tab.active {
    background: var(--accent);
    color: #ffffff;
  }
  .fb-phone-card {
    border: 1px solid var(--border);
    border-left: 3px solid #3b82f6;
    border-radius: 8px;
    background: var(--card);
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .fb-phone-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .fb-phone-toggle {
    border: none;
    background: transparent;
    color: var(--text);
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    cursor: pointer;
    padding: 0;
  }
  .fb-phone-sub {
    font-size: 11px;
    color: var(--muted);
  }
  .fb-phone-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 4px;
    border-top: 1px dashed var(--border);
  }
  .fb-phone-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px 12px;
  }
  .fb-pf {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11.5px;
    color: var(--muted);
  }
  .fb-pf-wide {
    grid-column: 1 / -1;
  }
  .fb-phone-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .fb-phone-err {
    font-size: 12px;
    color: var(--err);
    padding: 6px 8px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--err) 12%, transparent);
  }
  .fb-phone-kv {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11.5px;
  }
  .fb-kv-label {
    color: var(--muted);
    flex-shrink: 0;
  }
  .fb-kv-val {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .fb-idtoken-box {
    border: 1px solid color-mix(in srgb, var(--ok) 40%, transparent);
    border-radius: 6px;
    padding: 8px;
    background: color-mix(in srgb, var(--ok) 6%, transparent);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .fb-idtoken-head {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .fb-idtoken-btns {
    margin-left: auto;
    display: flex;
    gap: 6px;
  }
  .fb-idtoken-ta {
    width: 100%;
    box-sizing: border-box;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 5px;
    padding: 6px;
    resize: vertical;
  }
  .fb-phone-logs {
    margin: 0;
    padding: 6px 8px;
    border-radius: 6px;
    background: var(--bg);
    border: 1px solid var(--border);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    max-height: 110px;
    overflow: auto;
    white-space: pre-wrap;
  }
</style>
