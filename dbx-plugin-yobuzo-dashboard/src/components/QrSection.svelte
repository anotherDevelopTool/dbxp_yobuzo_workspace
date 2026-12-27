<script>
  import QRCode from "qrcode";
  import { t } from "../lib/i18n.svelte.js";
  import { isProdEnv } from "../lib/env.js";

  const ENV_HOSTS = {
    staging: {
      id: "staging",
      label: "Staging 环境",
      host: "https://user.yobuzo-staging.jp",
    },
    prod: {
      id: "prod",
      label: "Prod 生产环境",
      host: "https://user.yobuzo.jp",
    },
  };

  const QR_TEMPLATES = [
    {
      id: "driver-deeplink",
      name: "1. 司机专属 Deeplink",
      path: "/#/deeplink",
      desc: "携带 driverId 与 siteCd 参数的 DeepLink。",
      params: [
        {
          key: "driverId",
          label: "driverId",
          defaultValue: "d303d6af-1a0e-4f27-8b0d-a3a42570A001f",
        },
        {
          key: "siteCd",
          label: "siteCd",
          defaultValue: "caretaxi",
        },
      ],
    },
    {
      id: "channel-deeplink",
      name: "2. 渠道推广 Deeplink",
      path: "/#/deeplink",
      desc: "仅携带渠道标识 siteCd 的 DeepLink。",
      params: [
        {
          key: "siteCd",
          label: "siteCd",
          defaultValue: "facebook",
        },
      ],
    },
    {
      id: "order-driverlink",
      name: "3. 订单 DriverLink",
      path: "/link/driverlink",
      desc: "订单关联链接，携带 orderId 与 openExternalBrowser 参数。",
      params: [
        {
          key: "orderId",
          label: "orderId",
          defaultValue: "f2ce62ee-9966-454d-a0dc-f9d856d3186c",
        },
        {
          key: "openExternalBrowser",
          label: "openExternalBrowser",
          defaultValue: "1",
        },
      ],
    },
  ];

  let { onCopyText, onNotify } = $props();

  let activeEnv = $state("staging");
  let activeTemplateId = $state(QR_TEMPLATES[0].id);

  function buildInitialParamState() {
    const state = {};
    for (const envKey of Object.keys(ENV_HOSTS)) {
      state[envKey] = {};
      for (const tpl of QR_TEMPLATES) {
        state[envKey][tpl.id] = {};
        for (const p of tpl.params) {
          state[envKey][tpl.id][p.key] = p.defaultValue;
        }
      }
    }
    return state;
  }

  let paramValues = $state(buildInitialParamState());
  let customUrlOverride = $state("");
  let qrSize = $state(260);
  let qrLevel = $state("M");
  let qrDataUrl = $state("");
  let qrError = $state("");

  let activeTpl = $derived(
    QR_TEMPLATES.find((t) => t.id === activeTemplateId) || QR_TEMPLATES[0]
  );

  function composeUrl(envKey, tpl, valuesMap) {
    const base = ENV_HOSTS[envKey]?.host || ENV_HOSTS.staging.host;
    const vals = valuesMap?.[envKey]?.[tpl.id] || {};
    const qs = tpl.params
      .map((p) => {
        const v = vals[p.key] ?? "";
        return `${encodeURIComponent(p.key)}=${encodeURIComponent(v)}`;
      })
      .join("&");
    return qs ? `${base}${tpl.path}?${qs}` : `${base}${tpl.path}`;
  }

  let generatedUrl = $derived(composeUrl(activeEnv, activeTpl, paramValues));
  let effectiveUrl = $derived(
    customUrlOverride.trim() ? customUrlOverride.trim() : generatedUrl
  );

  $effect(() => {
    const target = effectiveUrl;
    const width = Number(qrSize) || 260;
    const errorCorrectionLevel = qrLevel || "M";
    if (!target) {
      qrDataUrl = "";
      qrError = "";
      return;
    }
    QRCode.toDataURL(target, {
      width,
      margin: 2,
      errorCorrectionLevel,
    })
      .then((url) => {
        qrDataUrl = url;
        qrError = "";
      })
      .catch((err) => {
        qrDataUrl = "";
        qrError = err?.message || String(err);
      });
  });

  function selectEnv(envKey) {
    activeEnv = envKey;
    customUrlOverride = "";
  }

  function selectTemplate(tplId) {
    activeTemplateId = tplId;
    customUrlOverride = "";
  }

  function updateParam(key, value) {
    customUrlOverride = "";
    paramValues = {
      ...paramValues,
      [activeEnv]: {
        ...paramValues[activeEnv],
        [activeTpl.id]: {
          ...paramValues[activeEnv][activeTpl.id],
          [key]: value,
        },
      },
    };
  }

  function resetCurrentTemplate() {
    customUrlOverride = "";
    const resetObj = {};
    for (const p of activeTpl.params) {
      resetObj[p.key] = p.defaultValue;
    }
    paramValues = {
      ...paramValues,
      [activeEnv]: {
        ...paramValues[activeEnv],
        [activeTpl.id]: resetObj,
      },
    };
  }

  function downloadPng() {
    if (!qrDataUrl) return;
    const a = document.createElement("a");
    a.href = qrDataUrl;
    a.download = `qr-${activeEnv}-${activeTpl.id}.png`;
    a.click();
  }

  async function copyPng() {
    if (!qrDataUrl) return;
    try {
      const res = await fetch(qrDataUrl);
      const blob = await res.blob();
      await navigator.clipboard.write([
        new ClipboardItem({ [blob.type || "image/png"]: blob }),
      ]);
      onNotify?.("已复制二维码图片到剪贴板", "success");
    } catch {
      onNotify?.("当前环境不支持直接复制图片，请点击「下载 PNG」", "warn");
    }
  }
</script>

<div class="qr-body">
  <div class="qr-env-bar">
    <div class="env-switch">
      {#each Object.values(ENV_HOSTS) as env (env.id)}
        {@const envIsProd = isProdEnv(env.id, env.label, env.host)}
        <button
          type="button"
          class="env-pill"
          class:active={activeEnv === env.id}
          class:is-prod-pill={envIsProd}
          onclick={() => selectEnv(env.id)}
        >
          {#if envIsProd}
            <span class="badge-prod">PROD</span>
          {/if}
          <span>{env.label}</span>
          <code>{env.host.replace("https://", "")}</code>
        </button>
      {/each}
    </div>
    <button
      type="button"
      class="btn btn-ghost btn-sm btn-icon-sq"
      onclick={resetCurrentTemplate}
      title={t("qrResetParams")}
      aria-label={t("qrResetParams")}
    >
      <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
        <path d="M3 3v5h5" />
      </svg>
    </button>
  </div>

  <div class="tpl-grid">
    {#each QR_TEMPLATES as tpl (tpl.id)}
      {@const previewUrl = composeUrl(activeEnv, tpl, paramValues)}
      <button
        type="button"
        class="tpl-card"
        class:active={activeTemplateId === tpl.id}
        onclick={() => selectTemplate(tpl.id)}
      >
        <div class="tpl-title">{tpl.name}</div>
        <div class="tpl-desc">{tpl.desc}</div>
        <div class="tpl-url"><code>{previewUrl}</code></div>
      </button>
    {/each}
  </div>

  <div class="qr-main">
    <div class="subcard">
      <div class="subcard-head">
        <strong>参数定制（{ENV_HOSTS[activeEnv].label} · {activeTpl.name}）</strong>
      </div>

      <div class="param-list">
        {#each activeTpl.params as param (param.key)}
          <label class="field">
            <span><code>{param.label}</code></span>
            <input
              type="text"
              value={paramValues[activeEnv]?.[activeTpl.id]?.[param.key] ?? ""}
              oninput={(e) => updateParam(param.key, e.currentTarget.value)}
            />
          </label>
        {/each}

        <label class="field">
          <span>最终生成 URL（可直接手动微调覆盖）</span>
          <textarea
            rows="3"
            value={effectiveUrl}
            oninput={(e) => (customUrlOverride = e.currentTarget.value)}
          ></textarea>
        </label>

        <div class="qr-opts">
          <label class="field">
            <span>尺寸 (px)</span>
            <select bind:value={qrSize}>
              <option value={200}>200 × 200</option>
              <option value={260}>260 × 260</option>
              <option value={340}>340 × 340</option>
              <option value={420}>420 × 420</option>
            </select>
          </label>
          <label class="field">
            <span>容错等级</span>
            <select bind:value={qrLevel}>
              <option value="L">L (7%)</option>
              <option value="M">M (15%)</option>
              <option value="Q">Q (25%)</option>
              <option value="H">H (30%)</option>
            </select>
          </label>
        </div>
      </div>

      <div class="qr-actions">
        <button
          type="button"
          class="btn btn-primary btn-sm btn-icon-sq"
          onclick={() => onCopyText?.(effectiveUrl)}
          title={t("qrCopyUrl")}
          aria-label={t("qrCopyUrl")}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="9" y="9" width="13" height="13" rx="2" />
            <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
          </svg>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-sm btn-icon-sq"
          onclick={copyPng}
          disabled={!qrDataUrl}
          title={t("qrCopyPng")}
          aria-label={t("qrCopyPng")}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="3" width="18" height="18" rx="2" />
            <circle cx="8.5" cy="8.5" r="1.5" />
            <polyline points="21 15 16 10 5 21" />
          </svg>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-sm btn-icon-sq"
          onclick={downloadPng}
          disabled={!qrDataUrl}
          title={t("qrDownloadPng")}
          aria-label={t("qrDownloadPng")}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
            <polyline points="7 10 12 15 17 10" />
            <line x1="12" y1="15" x2="12" y2="3" />
          </svg>
        </button>
      </div>
    </div>

    <div class="subcard qr-preview-card" class:is-prod-preview={isProdEnv(activeEnv)}>
      <div class="subcard-head">
        <strong>{t("qrPreview")}</strong>
        <span class={isProdEnv(activeEnv) ? "badge-prod" : "badge badge-info"}>{activeEnv.toUpperCase()}</span>
      </div>
      {#if qrError}
        <div class="err-box">{qrError}</div>
      {:else if qrDataUrl}
        <div class="qr-img-wrap">
          <img src={qrDataUrl} alt={effectiveUrl} class="qr-img" />
        </div>
        <div class="qr-caption"><code>{effectiveUrl}</code></div>
      {:else}
        <div class="muted-text">请输入有效内容生成二维码</div>
      {/if}
    </div>
  </div>
</div>

<style>
  .env-pill.is-prod-pill {
    border-color: rgba(239, 68, 68, 0.55);
  }
  .env-pill.is-prod-pill.active {
    background: rgba(239, 68, 68, 0.14);
    border-color: var(--err);
  }
  .qr-preview-card.is-prod-preview {
    border-color: rgba(239, 68, 68, 0.65);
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
  .qr-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .qr-env-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .env-switch {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .env-pill {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--card);
    color: var(--text);
    font-size: 12.5px;
    cursor: pointer;
  }
  .env-pill code {
    font-size: 11px;
    color: var(--muted);
  }
  .env-pill.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, var(--card));
    font-weight: 600;
  }
  .tpl-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  @media (max-width: 960px) {
    .tpl-grid {
      grid-template-columns: 1fr;
    }
  }
  .tpl-card {
    text-align: left;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--card);
    color: var(--text);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .tpl-card:hover {
    border-color: color-mix(in srgb, var(--accent) 60%, var(--border));
  }
  .tpl-card.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, var(--card));
  }
  .tpl-title {
    font-size: 12.5px;
    font-weight: 600;
  }
  .tpl-desc {
    font-size: 11.5px;
    color: var(--muted);
  }
  .tpl-url {
    font-size: 11px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .qr-main {
    display: grid;
    grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
    gap: 12px;
  }
  @media (max-width: 960px) {
    .qr-main {
      grid-template-columns: 1fr;
    }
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
  }
  .param-list {
    display: flex;
    flex-direction: column;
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
  .field textarea,
  .field select {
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
  .qr-opts {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .qr-actions {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .qr-preview-card {
    align-items: stretch;
  }
  .qr-img-wrap {
    display: flex;
    justify-content: center;
    align-items: center;
    padding: 14px;
    border-radius: 8px;
    background: #ffffff;
    border: 1px solid var(--border);
  }
  .qr-img {
    display: block;
    max-width: 100%;
    height: auto;
    image-rendering: pixelated;
  }
  .qr-caption {
    font-size: 11.5px;
    color: var(--muted);
    word-break: break-all;
    text-align: center;
  }
  .err-box {
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid color-mix(in srgb, var(--err) 45%, transparent);
    background: color-mix(in srgb, var(--err) 12%, transparent);
    color: var(--err);
    font-size: 12px;
  }
</style>
