<script>
  import { tick } from "svelte";
  import { renderMarkdown } from "../markdown.js";
  import { extractChatChoices } from "../chatChoices.js";
  import { t } from "../i18n.svelte.js";

  let {
    session = null,
    sending = false,
    docked = false,
    onSend,
    onStop,
    onSuggestUi,
    onClose,
  } = $props();

  let inputText = $state("");
  let scrollEl = $state(null);
  let stickToBottom = $state(true);
  let manualOpen = $state(false);
  let multiMode = $state(false);
  let selectedIds = $state([]);
  let questionAnswers = $state({}); // { [qKey]: string[] }
  let questionOthers = $state({}); // { [qKey]: string }
  let aiSuggested = $state(null); // { options: [...], allowSelectAll: bool } | null

  function stripChoicesBlock(text) {
    return String(text || "")
      .replace(/```(?:choices|options)\s*[\s\S]*?```/gi, "")
      .trim();
  }

  function toggleQuestionOption(q, opt) {
    const cur = Array.isArray(questionAnswers[q.key]) ? questionAnswers[q.key] : [];
    if (q.multi) {
      const next = cur.includes(opt.value)
        ? cur.filter((v) => v !== opt.value)
        : [...cur, opt.value];
      questionAnswers = { ...questionAnswers, [q.key]: next };
    } else {
      questionAnswers = { ...questionAnswers, [q.key]: [opt.value] };
      questionOthers = { ...questionOthers, [q.key]: "" };
    }
  }

  async function submitQuestions() {
    if (sending || extracted.kind !== "questions") return;
    const lines = [];
    for (const q of extracted.questions || []) {
      const picks = Array.isArray(questionAnswers[q.key]) ? questionAnswers[q.key] : [];
      const other = String(questionOthers[q.key] || "").trim();
      const all = [...picks, ...(other ? [other] : [])];
      if (all.length > 0) {
        lines.push(`${q.key}: ${all.join(", ")}`);
      }
    }
    if (lines.length === 0) return;
    questionAnswers = {};
    questionOthers = {};
    await onSend?.(session.sessionId, lines.join("\n"));
  }

  let hasQuestionInput = $derived.by(() => {
    if (extracted.kind !== "questions") return false;
    return (extracted.questions || []).some((q) => {
      const picks = Array.isArray(questionAnswers[q.key]) ? questionAnswers[q.key] : [];
      const other = String(questionOthers[q.key] || "").trim();
      return picks.length > 0 || other.length > 0;
    });
  });
  let suggesting = $state(false);
  let suggestErr = $state("");
  let prevSessionId = "";
  let prevMsgCount = 0;
  let prevLastLen = 0;
  let expandedGroups = $state({});

  function toggleGroup(gid) {
    expandedGroups = { ...expandedGroups, [gid]: !expandedGroups[gid] };
  }

  function isCollapsibleStep(msg) {
    if (!msg) return false;
    if (msg.role === "tool") return true;
    if (msg.role === "system" && String(msg.text || "").startsWith("💭 ")) return true;
    return false;
  }

  function parseToolRow(text) {
    const raw = String(text || "").trim();
    const m = raw.match(/^(🔧|✓|⚠|💭)\s*(.+)$/);
    const icon = m ? m[1] : "•";
    const body = m ? m[2].trim() : raw;
    const firstSpace = body.indexOf(" ");
    const name = firstSpace > 0 ? body.slice(0, firstSpace) : body;
    return { icon, name, body, raw };
  }

  function buildStepGroup(rawItems, firstId) {
    const paired = [];
    for (const msg of rawItems) {
      const info = parseToolRow(msg.text);
      const prev = paired[paired.length - 1];
      // Merge active "🔧 foo" immediately followed by done/err "✓ foo" / "⚠ foo"
      if (
        prev &&
        prev.icon === "🔧" &&
        (info.icon === "✓" || info.icon === "⚠") &&
        prev.name === info.name
      ) {
        paired[paired.length - 1] = {
          id: msg.id,
          icon: info.icon,
          name: info.name,
          text: info.body.length >= prev.text.length ? info.body : prev.text,
          isError: info.icon === "⚠",
          isThink: false,
        };
      } else {
        paired.push({
          id: msg.id,
          icon: info.icon,
          name: info.name,
          text: info.body,
          isError: info.icon === "⚠",
          isThink: info.icon === "💭",
        });
      }
    }

    const counts = new Map();
    let thinkCount = 0;
    let errCount = 0;
    for (const item of paired) {
      if (item.isError) errCount += 1;
      if (item.isThink) {
        thinkCount += 1;
      } else {
        counts.set(item.name, (counts.get(item.name) || 0) + 1);
      }
    }

    const parts = [];
    if (thinkCount > 0) parts.push(`思考 ×${thinkCount}`);
    for (const [name, cnt] of counts.entries()) {
      parts.push(cnt > 1 ? `${name} ×${cnt}` : name);
    }
    const summaryText = parts.slice(0, 4).join(" · ") + (parts.length > 4 ? ` +${parts.length - 4}` : "");
    const activeLast = paired.length > 0 && paired[paired.length - 1].icon === "🔧";

    return {
      kind: "step_group",
      id: `grp-${firstId}`,
      items: paired,
      stepCount: paired.length,
      summary: summaryText,
      hasError: errCount > 0,
      errCount,
      firstError: paired.find((it) => it.isError)?.text || "",
      isActive: activeLast,
    };
  }

  let groupedItems = $derived.by(() => {
    const out = [];
    let buf = [];
    const flush = () => {
      if (buf.length === 0) return;
      out.push(buildStepGroup(buf, buf[0].id));
      buf = [];
    };
    for (const msg of messages) {
      if (isCollapsibleStep(msg)) {
        buf.push(msg);
      } else {
        flush();
        out.push({ kind: "msg", id: msg.id, msg });
      }
    }
    flush();
    return out;
  });

  let messages = $derived(session?.messages || []);
  let status = $derived(session?.status || "running");
  let isActive = $derived(status === "running" || status === "waiting_input");
  let lastMsgLen = $derived(messages.length > 0 ? (messages[messages.length - 1]?.text?.length || 0) : 0);

  let lastAssistantMsg = $derived.by(() => {
    for (let i = messages.length - 1; i >= 0; i -= 1) {
      if (messages[i]?.role === "assistant" && messages[i]?.text?.trim()) {
        return messages[i];
      }
    }
    return null;
  });

  let extracted = $derived.by(() => {
    if (aiSuggested?.options?.length > 0) {
      return aiSuggested;
    }
    if (status === "running" || !lastAssistantMsg) {
      return { kind: "none", options: [], allowSelectAll: false };
    }
    return extractChatChoices(lastAssistantMsg.text);
  });

  let hasOptions = $derived(extracted.options.length > 0);
  let showTextarea = $derived(manualOpen || (!hasOptions && status !== "completed"));
  let quickFallbackChips = $derived([
    { id: "qk-continue", label: t("agyQuickContinue"), value: t("agyQuickContinue"), tone: "primary" },
    { id: "qk-confirm", label: t("agyQuickConfirm"), value: t("agyQuickConfirm"), tone: "primary" },
    { id: "qk-detail", label: t("agyQuickDetail"), value: t("agyQuickDetail"), tone: "default" },
    { id: "qk-cancel", label: t("agyQuickCancel"), value: t("agyQuickCancel"), tone: "danger" },
  ]);

  let prevAssistantId = "";
  $effect(() => {
    const aid = lastAssistantMsg?.id || "";
    if (aid !== prevAssistantId) {
      prevAssistantId = aid;
      selectedIds = [];
      multiMode = false;
      manualOpen = false;
      questionAnswers = {};
      questionOthers = {};
      aiSuggested = null;
      suggestErr = "";
    }
  });

  async function askAgyForChoices() {
    if (!onSuggestUi || suggesting || !lastAssistantMsg?.text) return;
    suggesting = true;
    suggestErr = "";
    try {
      const res = await onSuggestUi({
        mode: "chat",
        context: lastAssistantMsg.text,
      });
      const opts = res?.suggestion?.options;
      if (Array.isArray(opts) && opts.length > 0) {
        aiSuggested = {
          kind: "json",
          allowSelectAll: Boolean(res?.suggestion?.multi ?? (opts.length >= 2)),
          options: opts
            .map((o, idx) => {
              const label = String(o?.label ?? o?.value ?? "").trim();
              const value = String(o?.value ?? label).trim();
              if (!label) return null;
              return {
                id: `ai-${idx}`,
                label,
                detail: o?.detail ? String(o.detail).trim() : "",
                value,
                tone: o?.tone || "default",
              };
            })
            .filter(Boolean),
        };
      }
    } catch (e) {
      suggestErr = t("agySuggestFailed", { err: String(e?.message || e) });
    } finally {
      suggesting = false;
    }
  }

  function handleScroll() {
    if (!scrollEl) return;
    const distanceFromBottom = scrollEl.scrollHeight - scrollEl.scrollTop - scrollEl.clientHeight;
    stickToBottom = distanceFromBottom <= 60;
  }

  function scrollToBottom() {
    stickToBottom = true;
    if (scrollEl) {
      scrollEl.scrollTop = scrollEl.scrollHeight;
    }
  }

  $effect(() => {
    const sid = session?.sessionId || "";
    const count = messages.length;
    const chars = lastMsgLen;

    const sessionChanged = sid !== prevSessionId;
    const contentChanged = count !== prevMsgCount || chars !== prevLastLen;

    prevSessionId = sid;
    prevMsgCount = count;
    prevLastLen = chars;

    if (sessionChanged) {
      stickToBottom = true;
      expandedGroups = {};
      tick().then(scrollToBottom);
    } else if (contentChanged && stickToBottom) {
      tick().then(() => {
        if (scrollEl && stickToBottom) {
          scrollEl.scrollTop = scrollEl.scrollHeight;
        }
      });
    }
  });

  async function submit() {
    const txt = inputText.trim();
    if (!txt || sending) return;
    inputText = "";
    manualOpen = false;
    await onSend?.(session.sessionId, txt);
  }

  async function sendQuick(text) {
    if (!text || sending) return;
    selectedIds = [];
    multiMode = false;
    await onSend?.(session.sessionId, text);
  }

  function handleOptionClick(opt) {
    if (sending) return;
    if (multiMode) {
      if (selectedIds.includes(opt.id)) {
        selectedIds = selectedIds.filter((id) => id !== opt.id);
      } else {
        selectedIds = [...selectedIds, opt.id];
      }
      return;
    }
    sendQuick(opt.value);
  }

  async function sendSelectedOptions() {
    if (sending || selectedIds.length === 0) return;
    const picked = extracted.options.filter((o) => selectedIds.includes(o.id));
    if (picked.length === 0) return;
    const text =
      picked.length === 1
        ? picked[0].value
        : `选择以下全部选项：\n${picked.map((p) => `- ${p.label}`).join("\n")}`;
    await sendQuick(text);
  }

  async function selectAllAndSend() {
    if (sending || extracted.options.length === 0) return;
    const labels = extracted.options.map((o) => o.label).join("、");
    await sendQuick(`全部选择（共 ${extracted.options.length} 项）：${labels}`);
  }

  function handleKeydown(e) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      submit();
    }
  }

  function statusLabel(st) {
    switch (st) {
      case "running":
        return t("agyStatusRunning");
      case "waiting_input":
        return t("agyStatusWaiting");
      case "completed":
        return t("agyStatusCompleted");
      case "stopped":
        return t("agyStatusStopped");
      case "failed":
        return t("agyStatusFailed");
      default:
        return st;
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onClose?.();
  }}
/>

{#snippet chatMessages()}
  {#each groupedItems as entry (entry.id)}
    {#if entry.kind === "step_group"}
      {@const open = Boolean(expandedGroups[entry.id])}
      <div class="step-group" class:has-error={entry.hasError} class:open>
        <button
          type="button"
          class="step-group-toggle"
          onclick={() => toggleGroup(entry.id)}
          aria-expanded={open}
        >
          <span class="step-chevron" class:open>›</span>
          <span class="step-label">
            {#if entry.isActive && status === "running"}
              <span class="step-dot"></span>
              正在执行：{entry.items[entry.items.length - 1]?.name}
            {:else}
              已执行 {entry.stepCount} 个步骤
            {/if}
            {#if entry.hasError}
              <span class="step-err-badge">⚠ {entry.errCount}</span>
            {/if}
          </span>
          {#if entry.summary}
            <span class="step-summary">{entry.summary}</span>
          {/if}
        </button>
        {#if entry.hasError && !open && entry.firstError}
          <div class="step-err-preview">⚠ {entry.firstError}</div>
        {/if}
        {#if open}
          <div class="step-group-body">
            {#each entry.items as item (item.id)}
              <div class="step-row" class:is-err={item.isError} class:is-think={item.isThink}>
                <span class="step-icon">{item.icon}</span>
                <span class="step-text">{item.text}</span>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {:else if entry.msg.role === "system"}
      <div class="msg-row system">
        <span class="role-badge system">⚙ {t("agyRoleSystem")}</span>
        <div class="msg-system">{entry.msg.text}</div>
      </div>
    {:else if entry.msg.role === "user"}
      <div class="msg-row user">
        <div class="msg-col user">
          <div class="msg-meta user">
            <span class="role-badge user">👤 {t("agyRoleUser")}</span>
          </div>
          <div class="bubble user">
            <pre class="user-pre">{entry.msg.text}</pre>
          </div>
        </div>
      </div>
    {:else}
      <div class="msg-row assistant">
        <div class="msg-col assistant">
          <div class="msg-meta assistant">
            <span class="role-badge ai">🤖 {t("agyRoleAi")}</span>
          </div>
          <div class="bubble assistant md-preview">
            {@html renderMarkdown(stripChoicesBlock(entry.msg.text) || entry.msg.text)}
          </div>
        </div>
      </div>
    {/if}
  {:else}
    <div class="empty-hint">{t("agyEmptyChat")}</div>
  {/each}
{/snippet}

{#if docked}
  <div class="chat-shell is-docked">
    <header class="chat-head">
      <div class="head-left">
        <div class="head-icon" class:waiting={status === "waiting_input"}>
          <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>
        </div>
        <div class="head-meta">
          <strong class="head-title">{session?.workflowName || "Antigravity"}</strong>
          <div class="head-sub">
            <code>{session?.sessionId}</code>
            <span class="st-pill {status}">{statusLabel(status)}</span>
          </div>
        </div>
      </div>
      <div class="head-right">
        {#if isActive}
          <button type="button" class="btn danger sm" onclick={() => onStop?.(session.sessionId)}>
            {t("agyStopBtn")}
          </button>
        {/if}
        <button type="button" class="close-btn" onclick={onClose} title="Esc">×</button>
      </div>
    </header>

    <div class="chat-body-wrap">
      <div class="chat-body" bind:this={scrollEl} onscroll={handleScroll}>
      {@render chatMessages()}

      {#if status === "running"}
        <div class="typing-hint">
          <span class="pulse-dot"></span>
          {t("agyThinking")}
        </div>
      {/if}
      </div>
      {#if !stickToBottom}
        <button type="button" class="scroll-bottom-btn" onclick={scrollToBottom}>
          ↓ {t("agyScrollBottom")}
        </button>
      {/if}
    </div>

    <footer class="chat-foot">
      {#if status === "waiting_input"}
        <div class="wait-banner">{t("agyWaitBanner")}</div>
      {/if}

      {#if extracted.kind === "questions" && status !== "running"}
        <div class="ide-q-card">
          {#each extracted.questions || [] as q (q.key)}
            {@const picks = Array.isArray(questionAnswers[q.key]) ? questionAnswers[q.key] : []}
            <div class="ide-q-block">
              <div class="ide-q-title">
                <span class="ide-q-mark">?</span>
                <span>{q.title}</span>
              </div>
              <div class="ide-q-list">
                {#each q.options as opt, idx (opt.id)}
                  {@const checked = picks.includes(opt.value)}
                  <button
                    type="button"
                    class="ide-q-row"
                    class:checked
                    class:primary={opt.tone === "primary"}
                    class:danger={opt.tone === "danger"}
                    disabled={sending}
                    onclick={() => toggleQuestionOption(q, opt)}
                  >
                    <span class="ide-q-num">{idx + 1}</span>
                    <span class="ide-q-text">
                      <span class="ide-q-label">{opt.label}</span>
                      {#if opt.detail}
                        <span class="ide-q-detail">{opt.detail}</span>
                      {/if}
                    </span>
                    {#if checked}
                      <span class="ide-q-check">✓</span>
                    {/if}
                  </button>
                {/each}
                {#if q.allowOther}
                  <div class="ide-q-row ide-q-other" class:checked={Boolean((questionOthers[q.key] || "").trim())}>
                    <span class="ide-q-num">{(q.options || []).length + 1}</span>
                    <input
                      type="text"
                      class="ide-q-other-input"
                      placeholder="其他（手动输入自定义内容）"
                      value={questionOthers[q.key] || ""}
                      oninput={(e) => {
                        const v = e.currentTarget.value;
                        questionOthers = { ...questionOthers, [q.key]: v };
                        if (v.trim() && !q.multi) {
                          questionAnswers = { ...questionAnswers, [q.key]: [] };
                        }
                      }}
                      onkeydown={(e) => {
                        if (e.key === "Enter" && !e.shiftKey) {
                          e.preventDefault();
                          submitQuestions();
                        }
                      }}
                      disabled={sending}
                    />
                  </div>
                {/if}
              </div>
            </div>
          {/each}
          <div class="ide-q-foot">
            <button
              type="button"
              class="btn sm"
              disabled={sending}
              onclick={() => sendQuick("跳过当前选择，按默认或取消继续")}
            >
              跳过
            </button>
            <button
              type="button"
              class="btn primary sm"
              disabled={sending || !hasQuestionInput}
              onclick={submitQuestions}
            >
              提交 ↵
            </button>
          </div>
        </div>
      {:else if hasOptions && status !== "running"}
        <div class="choices-dock">
          <div class="choices-head">
            <span class="choices-title">
              {t("agyChoiceHeader")}
              {#if extracted.kind === "table"}
                <span class="choice-kind-badge">Table · {extracted.options.length}</span>
              {:else if extracted.kind === "list"}
                <span class="choice-kind-badge">List · {extracted.options.length}</span>
              {/if}
            </span>
            <div class="choices-tools">
              {#if extracted.options.length >= 2}
                <button
                  type="button"
                  class="choice-mini-btn"
                  class:active={multiMode}
                  onclick={() => {
                    multiMode = !multiMode;
                    if (!multiMode) selectedIds = [];
                  }}
                >
                  {multiMode ? t("agyChoiceMultiOn") : t("agyChoiceMultiOff")}
                </button>
              {/if}
              {#if extracted.allowSelectAll}
                <button
                  type="button"
                  class="choice-mini-btn primary"
                  disabled={sending}
                  onclick={selectAllAndSend}
                >
                  {t("agyChoiceSelectAll")}
                </button>
              {/if}
              <button
                type="button"
                class="choice-mini-btn"
                onclick={() => (manualOpen = !manualOpen)}
              >
                {manualOpen ? `⌨ ${t("agyChoiceHideManual")}` : `⌨ ${t("agyChoiceManualToggle")}`}
              </button>
            </div>
          </div>

          <div class="choices-grid" class:is-confirm={extracted.kind === "confirm"}>
            {#each extracted.options as opt (opt.id)}
              {@const picked = selectedIds.includes(opt.id)}
              <button
                type="button"
                class="choice-card"
                class:primary={opt.tone === "primary"}
                class:danger={opt.tone === "danger"}
                class:selected={picked}
                disabled={sending}
                onclick={() => handleOptionClick(opt)}
              >
                <span class="choice-label">{opt.label}</span>
                {#if opt.detail}
                  <span class="choice-detail">{opt.detail}</span>
                {/if}
              </button>
            {/each}
          </div>

          {#if multiMode && selectedIds.length > 0}
            <div class="choices-submit-row">
              <button
                type="button"
                class="btn primary sm"
                disabled={sending}
                onclick={sendSelectedOptions}
              >
                {t("agyChoiceSendSelected", { count: selectedIds.length })}
              </button>
            </div>
          {/if}
        </div>
      {:else if status !== "running"}
        <div class="quick-chips-row">
          {#each quickFallbackChips as chip (chip.id)}
            <button
              type="button"
              class="quick-chip"
              class:primary={chip.tone === "primary"}
              class:danger={chip.tone === "danger"}
              disabled={sending}
              onclick={() => sendQuick(chip.value)}
            >
              {chip.label}
            </button>
          {/each}
          {#if onSuggestUi && lastAssistantMsg}
            <button
              type="button"
              class="quick-chip suggest-chip"
              disabled={suggesting || sending}
              onclick={askAgyForChoices}
            >
              {suggesting ? t("agySuggestLoading") : t("agySuggestBtn")}
            </button>
          {/if}
          {#if !showTextarea}
            <button type="button" class="quick-chip" onclick={() => (manualOpen = true)}>
              ⌨ {t("agyChoiceManualToggle")}
            </button>
          {/if}
        </div>
        {#if suggestErr}
          <div class="suggest-err">{suggestErr}</div>
        {/if}
      {/if}

      {#if showTextarea}
        <div class="input-row">
          <textarea
            rows="2"
            placeholder={t("agyInputPlaceholder")}
            bind:value={inputText}
            onkeydown={handleKeydown}
            disabled={sending}
          ></textarea>
          <button type="button" class="btn primary send-btn" disabled={sending || !inputText.trim()} onclick={submit}>
            {t("agySendBtn")}
          </button>
        </div>
      {/if}
    </footer>
  </div>
{:else}
<div class="modal-backdrop" onclick={onClose} role="dialog" aria-modal="true" tabindex="-1">
  <div class="chat-shell" onclick={(e) => e.stopPropagation()} role="presentation">
    <header class="chat-head">
      <div class="head-left">
        <div class="head-icon" class:waiting={status === "waiting_input"}>
          <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>
        </div>
        <div class="head-meta">
          <strong class="head-title">{session?.workflowName || "Antigravity"}</strong>
          <div class="head-sub">
            <code>{session?.sessionId}</code>
            <span class="st-pill {status}">{statusLabel(status)}</span>
          </div>
        </div>
      </div>
      <div class="head-right">
        {#if isActive}
          <button type="button" class="btn danger sm" onclick={() => onStop?.(session.sessionId)}>
            {t("agyStopBtn")}
          </button>
        {/if}
        <button type="button" class="close-btn" onclick={onClose} title="Esc">×</button>
      </div>
    </header>

    <div class="chat-body-wrap">
      <div class="chat-body" bind:this={scrollEl} onscroll={handleScroll}>
      {@render chatMessages()}

      {#if status === "running"}
        <div class="typing-hint">
          <span class="pulse-dot"></span>
          {t("agyThinking")}
        </div>
      {/if}
      </div>
      {#if !stickToBottom}
        <button type="button" class="scroll-bottom-btn" onclick={scrollToBottom}>
          ↓ {t("agyScrollBottom")}
        </button>
      {/if}
    </div>

    <footer class="chat-foot">
      {#if status === "waiting_input"}
        <div class="wait-banner">{t("agyWaitBanner")}</div>
      {/if}

      {#if extracted.kind === "questions" && status !== "running"}
        <div class="ide-q-card">
          {#each extracted.questions || [] as q (q.key)}
            {@const picks = Array.isArray(questionAnswers[q.key]) ? questionAnswers[q.key] : []}
            <div class="ide-q-block">
              <div class="ide-q-title">
                <span class="ide-q-mark">?</span>
                <span>{q.title}</span>
              </div>
              <div class="ide-q-list">
                {#each q.options as opt, idx (opt.id)}
                  {@const checked = picks.includes(opt.value)}
                  <button
                    type="button"
                    class="ide-q-row"
                    class:checked
                    class:primary={opt.tone === "primary"}
                    class:danger={opt.tone === "danger"}
                    disabled={sending}
                    onclick={() => toggleQuestionOption(q, opt)}
                  >
                    <span class="ide-q-num">{idx + 1}</span>
                    <span class="ide-q-text">
                      <span class="ide-q-label">{opt.label}</span>
                      {#if opt.detail}
                        <span class="ide-q-detail">{opt.detail}</span>
                      {/if}
                    </span>
                    {#if checked}
                      <span class="ide-q-check">✓</span>
                    {/if}
                  </button>
                {/each}
                {#if q.allowOther}
                  <div class="ide-q-row ide-q-other" class:checked={Boolean((questionOthers[q.key] || "").trim())}>
                    <span class="ide-q-num">{(q.options || []).length + 1}</span>
                    <input
                      type="text"
                      class="ide-q-other-input"
                      placeholder="其他（手动输入自定义内容）"
                      value={questionOthers[q.key] || ""}
                      oninput={(e) => {
                        const v = e.currentTarget.value;
                        questionOthers = { ...questionOthers, [q.key]: v };
                        if (v.trim() && !q.multi) {
                          questionAnswers = { ...questionAnswers, [q.key]: [] };
                        }
                      }}
                      onkeydown={(e) => {
                        if (e.key === "Enter" && !e.shiftKey) {
                          e.preventDefault();
                          submitQuestions();
                        }
                      }}
                      disabled={sending}
                    />
                  </div>
                {/if}
              </div>
            </div>
          {/each}
          <div class="ide-q-foot">
            <button
              type="button"
              class="btn sm"
              disabled={sending}
              onclick={() => sendQuick("跳过当前选择，按默认或取消继续")}
            >
              跳过
            </button>
            <button
              type="button"
              class="btn primary sm"
              disabled={sending || !hasQuestionInput}
              onclick={submitQuestions}
            >
              提交 ↵
            </button>
          </div>
        </div>
      {:else if hasOptions && status !== "running"}
        <div class="choices-dock">
          <div class="choices-head">
            <span class="choices-title">
              {t("agyChoiceHeader")}
              {#if extracted.kind === "table"}
                <span class="choice-kind-badge">Table · {extracted.options.length}</span>
              {:else if extracted.kind === "list"}
                <span class="choice-kind-badge">List · {extracted.options.length}</span>
              {/if}
            </span>
            <div class="choices-tools">
              {#if extracted.options.length >= 2}
                <button
                  type="button"
                  class="choice-mini-btn"
                  class:active={multiMode}
                  onclick={() => {
                    multiMode = !multiMode;
                    if (!multiMode) selectedIds = [];
                  }}
                >
                  {multiMode ? t("agyChoiceMultiOn") : t("agyChoiceMultiOff")}
                </button>
              {/if}
              {#if extracted.allowSelectAll}
                <button
                  type="button"
                  class="choice-mini-btn primary"
                  disabled={sending}
                  onclick={selectAllAndSend}
                >
                  {t("agyChoiceSelectAll")}
                </button>
              {/if}
              <button
                type="button"
                class="choice-mini-btn"
                onclick={() => (manualOpen = !manualOpen)}
              >
                {manualOpen ? `⌨ ${t("agyChoiceHideManual")}` : `⌨ ${t("agyChoiceManualToggle")}`}
              </button>
            </div>
          </div>

          <div class="choices-grid" class:is-confirm={extracted.kind === "confirm"}>
            {#each extracted.options as opt (opt.id)}
              {@const picked = selectedIds.includes(opt.id)}
              <button
                type="button"
                class="choice-card"
                class:primary={opt.tone === "primary"}
                class:danger={opt.tone === "danger"}
                class:selected={picked}
                disabled={sending}
                onclick={() => handleOptionClick(opt)}
              >
                <span class="choice-label">{opt.label}</span>
                {#if opt.detail}
                  <span class="choice-detail">{opt.detail}</span>
                {/if}
              </button>
            {/each}
          </div>

          {#if multiMode && selectedIds.length > 0}
            <div class="choices-submit-row">
              <button
                type="button"
                class="btn primary sm"
                disabled={sending}
                onclick={sendSelectedOptions}
              >
                {t("agyChoiceSendSelected", { count: selectedIds.length })}
              </button>
            </div>
          {/if}
        </div>
      {:else if status !== "running"}
        <div class="quick-chips-row">
          {#each quickFallbackChips as chip (chip.id)}
            <button
              type="button"
              class="quick-chip"
              class:primary={chip.tone === "primary"}
              class:danger={chip.tone === "danger"}
              disabled={sending}
              onclick={() => sendQuick(chip.value)}
            >
              {chip.label}
            </button>
          {/each}
          {#if onSuggestUi && lastAssistantMsg}
            <button
              type="button"
              class="quick-chip suggest-chip"
              disabled={suggesting || sending}
              onclick={askAgyForChoices}
            >
              {suggesting ? t("agySuggestLoading") : t("agySuggestBtn")}
            </button>
          {/if}
          {#if !showTextarea}
            <button type="button" class="quick-chip" onclick={() => (manualOpen = true)}>
              ⌨ {t("agyChoiceManualToggle")}
            </button>
          {/if}
        </div>
        {#if suggestErr}
          <div class="suggest-err">{suggestErr}</div>
        {/if}
      {/if}

      {#if showTextarea}
        <div class="input-row">
          <textarea
            rows="2"
            placeholder={t("agyInputPlaceholder")}
            bind:value={inputText}
            onkeydown={handleKeydown}
            disabled={sending}
          ></textarea>
          <button type="button" class="btn primary send-btn" disabled={sending || !inputText.trim()} onclick={submit}>
            {t("agySendBtn")}
          </button>
        </div>
      {/if}
    </footer>
  </div>
</div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 235;
    background: transparent;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 18px;
  }
  .chat-shell {
    width: min(820px, 92vw);
    height: min(740px, 88vh);
    background: var(--wf-glass-modal, rgba(20, 25, 36, 0.72));
    backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    -webkit-backdrop-filter: var(--wf-glass-blur, blur(24px) saturate(185%));
    color: var(--wf-text, #e5e7eb);
    border: 1px solid var(--wf-glass-border-strong, rgba(255, 255, 255, 0.24));
    border-radius: var(--wf-radius-modal, 22px);
    box-shadow: var(--wf-glass-shadow, 0 24px 64px rgba(0, 0, 0, 0.5)), var(--wf-glass-specular, inset 0 1px 0 rgba(255, 255, 255, 0.25));
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .chat-shell.is-docked {
    width: 100%;
    height: 100%;
    border: none;
    border-radius: 0;
    box-shadow: none;
    background: transparent;
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
  .chat-shell.is-docked .bubble {
    max-width: 92%;
  }
  .chat-shell.is-docked .choices-grid {
    grid-template-columns: 1fr;
    max-height: 190px;
  }
  .chat-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 11px 16px;
    border-bottom: 1px solid var(--wf-border);
    gap: 10px;
  }
  .head-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .head-icon {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    background: rgba(59, 130, 246, 0.16);
    color: #60a5fa;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .head-icon.waiting {
    background: rgba(245, 158, 11, 0.2);
    color: #f59e0b;
  }
  .head-meta {
    min-width: 0;
  }
  .head-title {
    font-size: 14px;
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .head-sub {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--wf-muted);
    margin-top: 2px;
  }
  .st-pill {
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    background: var(--wf-active-tab);
  }
  .st-pill.running {
    background: rgba(59, 130, 246, 0.2);
    color: #60a5fa;
  }
  .st-pill.completed {
    background: rgba(16, 185, 129, 0.2);
    color: #34d399;
  }
  .st-pill.waiting_input {
    background: rgba(245, 158, 11, 0.22);
    color: #fbbf24;
  }
  .st-pill.failed {
    background: rgba(239, 68, 68, 0.2);
    color: #f87171;
  }
  .st-pill.stopped {
    color: var(--wf-muted);
  }
  .head-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .close-btn {
    background: transparent;
    border: 1px solid var(--wf-border);
    color: var(--wf-muted);
    width: 28px;
    height: 28px;
    border-radius: 7px;
    cursor: pointer;
    font-size: 16px;
    line-height: 1;
  }
  .chat-body-wrap {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .chat-body {
    flex: 1;
    overflow-y: auto;
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: transparent;
  }
  .scroll-bottom-btn {
    position: absolute;
    right: 18px;
    bottom: 12px;
    z-index: 10;
    padding: 6px 13px;
    border-radius: 999px;
    border: 1px solid var(--wf-glass-border-strong, rgba(255, 255, 255, 0.26));
    background: var(--wf-glass-modal, rgba(24, 29, 41, 0.78));
    backdrop-filter: var(--wf-glass-blur-sm, blur(14px) saturate(165%));
    -webkit-backdrop-filter: var(--wf-glass-blur-sm, blur(14px) saturate(165%));
    color: var(--wf-text);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    box-shadow: var(--wf-glass-shadow-sm, 0 6px 18px rgba(0, 0, 0, 0.32)), var(--wf-glass-specular, inset 0 1px 0 rgba(255, 255, 255, 0.22));
  }
  .scroll-bottom-btn:hover {
    background: var(--wf-glass-card-hover, rgba(255, 255, 255, 0.14));
  }
  .msg-row {
    display: flex;
  }
  .msg-row.user {
    justify-content: flex-end;
  }
  .msg-row.assistant {
    justify-content: flex-start;
  }
  .msg-row.system {
    justify-content: center;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .msg-col {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-width: 82%;
    min-width: 0;
  }
  .msg-col.user {
    align-items: flex-end;
  }
  .msg-col.assistant {
    align-items: flex-start;
  }
  .msg-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 2px;
  }
  .role-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    font-weight: 700;
    padding: 1px 7px;
    border-radius: 999px;
    letter-spacing: 0.02em;
    user-select: none;
  }
  .role-badge.user {
    background: rgba(59, 130, 246, 0.18);
    color: #60a5fa;
    border: 1px solid rgba(59, 130, 246, 0.35);
  }
  .role-badge.ai {
    background: rgba(16, 185, 129, 0.16);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.35);
  }
  .role-badge.system {
    background: rgba(148, 163, 184, 0.16);
    color: var(--wf-muted);
    border: 1px solid var(--wf-border-strong);
  }
  .bubble {
    max-width: 100%;
    border-radius: 12px;
    padding: 9px 13px;
    font-size: 12.5px;
    line-height: 1.55;
  }
  .bubble.user {
    background: rgba(37, 99, 235, 0.22);
    border: 1px solid rgba(59, 130, 246, 0.45);
    color: var(--wf-text);
  }
  .user-pre {
    margin: 0;
    font-family: inherit;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .bubble.assistant {
    background: var(--wf-glass-card);
    border: 1px solid var(--wf-glass-border);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.14);
    color: var(--wf-text);
  }
  .msg-tool {
    align-self: flex-start;
    font-size: 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    color: #a78bfa;
    background: rgba(167, 139, 250, 0.1);
    border: 1px solid rgba(167, 139, 250, 0.25);
    padding: 2px 8px;
    border-radius: 6px;
  }
  .step-group {
    align-self: flex-start;
    max-width: 100%;
    min-width: 0;
  }
  .step-group-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    padding: 4px 10px;
    border-radius: 8px;
    border: 1px solid var(--wf-border);
    background: var(--wf-glass-card, var(--wf-panel));
    color: var(--wf-text-muted);
    font-size: 11.5px;
    cursor: pointer;
    text-align: left;
    transition: background 0.12s ease, border-color 0.12s ease, color 0.12s ease;
  }
  .step-group-toggle:hover {
    background: var(--wf-active-tab);
    border-color: var(--wf-border-strong);
    color: var(--wf-text);
  }
  .step-group.has-error .step-group-toggle {
    border-color: rgba(245, 158, 11, 0.45);
  }
  .step-chevron {
    display: inline-block;
    font-size: 13px;
    line-height: 1;
    transition: transform 0.14s ease;
    color: var(--wf-muted);
    flex-shrink: 0;
  }
  .step-chevron.open {
    transform: rotate(90deg);
  }
  .step-label {
    font-weight: 600;
    color: var(--wf-text-muted);
    white-space: nowrap;
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .step-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #3b82f6;
    animation: pulse 1.2s infinite ease-in-out;
  }
  .step-summary {
    color: var(--wf-muted);
    font-size: 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .step-group-body {
    margin: 5px 0 2px 10px;
    padding: 4px 0 4px 10px;
    border-left: 1.5px solid var(--wf-border-strong);
    display: flex;
    flex-direction: column;
    gap: 3px;
    max-height: 240px;
    overflow-y: auto;
  }
  .step-row {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    font-size: 11px;
    line-height: 1.4;
    color: var(--wf-text-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }
  .step-row.is-err {
    color: #f59e0b;
  }
  .step-row.is-think {
    font-family: inherit;
    font-style: italic;
    color: var(--wf-muted);
  }
  .step-icon {
    flex-shrink: 0;
    width: 14px;
    text-align: center;
  }
  .step-text {
    word-break: break-word;
  }
  .step-err-badge {
    font-size: 10px;
    font-weight: 700;
    padding: 0 5px;
    border-radius: 999px;
    background: rgba(245, 158, 11, 0.22);
    color: #f59e0b;
  }
  .step-err-preview {
    margin-top: 4px;
    padding: 5px 9px;
    border-radius: 7px;
    border: 1px solid rgba(245, 158, 11, 0.45);
    background: rgba(245, 158, 11, 0.1);
    color: #f59e0b;
    font-size: 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    word-break: break-word;
    line-height: 1.4;
  }
  .msg-system {
    align-self: center;
    font-size: 11px;
    color: var(--wf-muted);
    background: var(--wf-panel);
    border: 1px solid var(--wf-border);
    padding: 3px 10px;
    border-radius: 999px;
    max-width: 90%;
    word-break: break-word;
  }
  .md-preview :global(p) {
    margin: 4px 0;
  }
  .md-preview :global(h1),
  .md-preview :global(h2),
  .md-preview :global(h3) {
    margin: 8px 0 4px;
    font-size: 13.5px;
  }
  .md-preview :global(pre) {
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    border-radius: 6px;
    padding: 8px;
    overflow-x: auto;
    margin: 6px 0;
  }
  .md-preview :global(code) {
    background: var(--wf-bg);
    border: 1px solid var(--wf-border);
    padding: 1px 4px;
    border-radius: 4px;
    font-size: 11.5px;
  }
  .md-preview :global(.md-table-wrap) {
    overflow-x: auto;
    margin: 6px 0;
  }
  .md-preview :global(table) {
    border-collapse: collapse;
    font-size: 12px;
    width: 100%;
  }
  .md-preview :global(th),
  .md-preview :global(td) {
    border: 1px solid var(--wf-border-strong);
    padding: 4px 8px;
  }
  .typing-hint {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 11.5px;
    color: var(--wf-muted);
  }
  .pulse-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #3b82f6;
    animation: pulse 1.2s infinite ease-in-out;
  }
  @keyframes pulse {
    0%, 100% { opacity: 0.35; transform: scale(0.9); }
    50% { opacity: 1; transform: scale(1.15); }
  }
  .chat-foot {
    padding: 10px 14px;
    border-top: 1px solid var(--wf-border);
    background: var(--wf-panel);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .wait-banner {
    font-size: 11.5px;
    font-weight: 600;
    color: #f59e0b;
  }
  .ide-q-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 13px 10px;
    border-radius: var(--wf-radius-card, 14px);
    background: var(--wf-glass-card, var(--wf-card));
    border: 1px solid var(--wf-glass-border-strong, var(--wf-border-strong));
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.18);
  }
  .ide-q-block {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .ide-q-title {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--wf-text);
    line-height: 1.4;
  }
  .ide-q-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 17px;
    height: 17px;
    margin-top: 1px;
    border-radius: 50%;
    border: 1px solid rgba(96, 165, 250, 0.65);
    color: #60a5fa;
    font-size: 11px;
    font-weight: 700;
    flex-shrink: 0;
  }
  .ide-q-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 220px;
    overflow-y: auto;
  }
  .ide-q-row {
    width: 100%;
    text-align: left;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 7px 10px;
    border-radius: 9px;
    border: 1px solid var(--wf-border);
    background: var(--wf-bg);
    color: var(--wf-text);
    cursor: pointer;
    font-size: 12px;
    transition: border-color 0.12s ease, background 0.12s ease;
  }
  .ide-q-row:hover:not(:disabled) {
    border-color: rgba(59, 130, 246, 0.55);
    background: rgba(59, 130, 246, 0.08);
  }
  .ide-q-row.checked {
    border-color: #3b82f6;
    background: rgba(59, 130, 246, 0.18);
  }
  .ide-q-row.danger.checked {
    border-color: #ef4444;
    background: rgba(239, 68, 68, 0.16);
  }
  .ide-q-num {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 19px;
    height: 19px;
    border-radius: 5px;
    border: 1px solid var(--wf-border-strong);
    color: var(--wf-muted);
    font-size: 10.5px;
    font-weight: 600;
    flex-shrink: 0;
  }
  .ide-q-row.checked .ide-q-num {
    border-color: #3b82f6;
    background: #2563eb;
    color: #fff;
  }
  .ide-q-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }
  .ide-q-label {
    font-weight: 500;
    line-height: 1.3;
    word-break: break-word;
  }
  .ide-q-detail {
    font-size: 10.5px;
    color: var(--wf-muted);
    line-height: 1.25;
  }
  .ide-q-check {
    color: #60a5fa;
    font-weight: 700;
    font-size: 13px;
    flex-shrink: 0;
  }
  .ide-q-other {
    cursor: text;
    padding: 5px 10px;
  }
  .ide-q-other-input {
    flex: 1;
    border: none;
    background: transparent;
    color: var(--wf-text);
    font-size: 12px;
    outline: none;
    padding: 2px 0;
  }
  .ide-q-foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding-top: 4px;
    border-top: 1px solid var(--wf-border);
  }
  .choices-dock {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 10px;
    border-radius: var(--wf-radius-card, 12px);
    background: var(--wf-glass-card, var(--wf-card));
    border: 1px solid var(--wf-glass-border, var(--wf-border-strong));
  }
  .choices-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .choices-title {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--wf-text-muted);
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .choice-kind-badge {
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 999px;
    background: rgba(59, 130, 246, 0.16);
    color: #60a5fa;
  }
  .choices-tools {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
  }
  .choice-mini-btn {
    border: 1px solid var(--wf-border-strong);
    background: transparent;
    color: var(--wf-text-muted);
    border-radius: 999px;
    padding: 2px 9px;
    font-size: 10.5px;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease, color 0.14s ease;
  }
  .choice-mini-btn:hover {
    background: var(--wf-active-tab);
    color: var(--wf-text);
  }
  .choice-mini-btn.active {
    background: rgba(59, 130, 246, 0.18);
    border-color: rgba(59, 130, 246, 0.6);
    color: #60a5fa;
  }
  .choice-mini-btn.primary {
    background: rgba(16, 185, 129, 0.16);
    border-color: rgba(16, 185, 129, 0.45);
    color: #34d399;
    font-weight: 600;
  }
  .choice-mini-btn.primary:hover {
    background: #059669;
    color: #fff;
  }
  .choices-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(185px, 1fr));
    gap: 6px;
    max-height: 170px;
    overflow-y: auto;
    padding-right: 2px;
  }
  .choices-grid.is-confirm {
    display: flex;
    flex-wrap: wrap;
  }
  .choice-card {
    text-align: left;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 11px;
    border-radius: var(--wf-radius-card, 10px);
    border: 1px solid var(--wf-border-strong);
    background: var(--wf-bg);
    color: var(--wf-text);
    cursor: pointer;
    transition: border-color 0.14s ease, background 0.14s ease, transform 0.1s ease;
  }
  .choice-card:hover:not(:disabled) {
    border-color: #3b82f6;
    background: rgba(59, 130, 246, 0.12);
    transform: translateY(-1px);
  }
  .choice-card.primary {
    border-color: rgba(16, 185, 129, 0.55);
    background: rgba(16, 185, 129, 0.14);
  }
  .choice-card.primary:hover:not(:disabled) {
    background: rgba(16, 185, 129, 0.24);
    border-color: #10b981;
  }
  .choice-card.danger {
    border-color: rgba(239, 68, 68, 0.5);
    background: rgba(239, 68, 68, 0.1);
  }
  .choice-card.danger:hover:not(:disabled) {
    background: rgba(239, 68, 68, 0.2);
    border-color: #ef4444;
  }
  .choice-card.selected {
    border-color: #3b82f6;
    background: rgba(59, 130, 246, 0.22);
    box-shadow: 0 0 0 1px rgba(59, 130, 246, 0.45);
  }
  .choice-card:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .choice-label {
    font-size: 12px;
    font-weight: 600;
    line-height: 1.3;
    word-break: break-word;
  }
  .choice-detail {
    font-size: 10.5px;
    color: var(--wf-muted);
    line-height: 1.25;
    word-break: break-word;
  }
  .choices-submit-row {
    display: flex;
    justify-content: flex-end;
  }
  .quick-chips-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .quick-chip {
    border: 1px solid var(--wf-border-strong);
    background: var(--wf-glass-card, var(--wf-card));
    color: var(--wf-text);
    border-radius: 999px;
    padding: 4px 12px;
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }
  .quick-chip:hover:not(:disabled) {
    background: var(--wf-active-tab);
    border-color: #3b82f6;
  }
  .quick-chip.primary {
    border-color: rgba(16, 185, 129, 0.45);
    color: #34d399;
  }
  .quick-chip.danger {
    border-color: rgba(239, 68, 68, 0.4);
    color: #f87171;
  }
  .quick-chip.suggest-chip {
    border-color: rgba(139, 92, 246, 0.5);
    background: rgba(139, 92, 246, 0.14);
    color: #c4b5fd;
  }
  .quick-chip.suggest-chip:hover:not(:disabled) {
    background: rgba(139, 92, 246, 0.24);
    border-color: #a78bfa;
  }
  .suggest-err {
    font-size: 11px;
    color: #f87171;
  }
  .input-row {
    display: flex;
    gap: 8px;
    align-items: flex-end;
  }
  .input-row textarea {
    flex: 1;
    resize: none;
    background: var(--wf-bg);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 8px;
    padding: 7px 10px;
    font-size: 12.5px;
    font-family: inherit;
    outline: none;
  }
  .input-row textarea:focus {
    border-color: #3b82f6;
  }
  .send-btn {
    height: 44px;
    padding: 0 18px;
  }
  .btn {
    background: var(--wf-active-tab);
    color: var(--wf-text);
    border: 1px solid var(--wf-border-strong);
    border-radius: 7px;
    padding: 5px 12px;
    font-size: 12px;
    cursor: pointer;
  }
  .btn.sm {
    padding: 4px 10px;
    font-size: 11.5px;
  }
  .btn.primary {
    background: #2563eb;
    border-color: #2563eb;
    color: #fff;
  }
  .btn.danger {
    background: #dc2626;
    border-color: #dc2626;
    color: #fff;
  }
  .btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
  .empty-hint {
    color: var(--wf-muted);
    font-size: 12px;
    text-align: center;
    margin-top: 24px;
  }
</style>
