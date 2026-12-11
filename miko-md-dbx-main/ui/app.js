/* MIKO.MD 笔记 —— 工作台应用逻辑
 * 沙箱没有网络 / localStorage / 剪贴板 / 原生弹窗，跨边界只走 window.dbxPlugin；
 * DOM 一律 createElement + textContent，唯一允许的 HTML 注入点是 MikoMarkdown.render()。 */
(function () {
  "use strict";

  /* ── 文案字典：所有可见字符串都在这里 ── */
  const I18N = {
    zh: {
      searchPlaceholder: "搜索笔记标题或内容…", searchHint: "↑↓ 选择 · Enter 打开 · Esc 关闭", searchEmptyHint: "输入关键字搜索笔记标题或内容",
      nameMatch: "文件名", newNote: "新建笔记", newFolder: "新建文件夹", importMd: "导入 .md", importFolder: "导入文件夹",
      resizePane: "拖动调整目录栏宽度", collapsePane: "收起目录栏", expandPane: "展开目录栏",
      backup: "备份", restore: "恢复", openFs: "文件浏览器", refresh: "刷新", more: "更多", exportNote: "导出", treeTitle: "目录", outline: "大纲", outlineTitle: "大纲", outlineEmpty: "当前笔记没有标题", resultsTitle: "搜索结果", clearSearch: "清除", closeTab: "关闭标签",
      viewEdit: "实时", viewSplit: "分屏", viewPreview: "阅读", treeEmpty: "笔记库还是空的", listEmpty: "从左边目录树选一篇笔记",
      movedTo: "已移动到 {dir}", moveSelf: "不能移动到它自己或它的子目录", moveSameDir: "已经在这个目录里了", noResults: "没有匹配的内容",
      statusSaved: "已保存", statusUnsaved: "未保存", statusSaving: "保存中…", statusFailed: "保存失败", autoSave: "自动保存", words: "字",
      backToList: "返回列表", back: "返回", copy: "复制", copied: "已复制到剪贴板", cancel: "取消", ok: "确定",
      tbPara: "正文", tbBold: "粗体", tbItalic: "斜体", tbCode: "行内代码", tbCodeBlock: "代码块", tbLink: "链接", tbUl: "无序列表", tbTask: "任务列表",
      tbQuote: "引用", tbHr: "分隔线", tbImage: "图片", tbH1: "一级标题", tbH2: "二级标题", dropHint: "松开导入：图片插入到光标处，Markdown 导入笔记库，文件夹保留目录结构",
      noContextTitle: "请从连接列表打开 MIKO.MD 笔记库", noContextHint: "connectionId: （未提供）\nworkbench: miko.md.notes.workbench",
      noContextBody: "这个工作台需要插件连接上下文才能读写笔记。在 DBX 的连接列表里选择一条 MIKO.MD 笔记连接，再打开它的工作台。",
      emptyTitle: "笔记库是空的", emptyBody: "新建第一篇笔记，或者把已有的 .md 文件拖进来。", generateFirst: "新建第一篇笔记",
      deleteTitle: "删除", deletePermanent: "永久删除（不进 .trash）", renameTitle: "重命名", renameLabel: "新名称",
      newFolderTitle: "新建文件夹", newFolderLabel: "文件夹名称", newNoteTitle: "新建笔记", newNoteLabel: "笔记标题",
      deleteNoteBody: "笔记“{name}”将被删除。", deleteDirBody: "文件夹“{name}”及其内容将被删除。",
      menuOpen: "打开", menuRename: "重命名", menuDelete: "删除", menuExport: "导出为文件", menuCopyPath: "复制路径", menuReveal: "打开所在文件夹",
      menuNewNote: "在这里新建笔记", menuNewFolder: "在这里新建文件夹", menuCollapse: "折叠", menuExpand: "展开",
      conflictTitle: "磁盘上的文件已变化", conflictSaveTitle: "保存冲突：文件已被外部修改", conflictDeleted: "这篇笔记已从磁盘上删除或重命名。",
      conflictReload: "重新加载", conflictKeep: "保留我的修改", importFolderTitle: "导入文件夹", importFolderLabel: "文件夹绝对路径",
      importFolderHint: "桌面端也可以直接把文件夹拖进来。", importing: "正在导入…", exportDone: "已导出 {name}",
      backupRunning: "正在备份…", backupDone: "备份完成：{name}", restoreTitle: "恢复备份", restoreRunning: "正在恢复…",
      restoreBody: "把 zip 里的笔记恢复到笔记库。建议先做一次备份。", overwriteLabel: "覆盖同名文件",
      restoreDone: "恢复完成：{restored} 个，跳过 {skipped} 个", cancelled: "已取消", importDone: "已导入 {n} 个文件",
      importSkipped: "跳过 {n} 个（不是 Markdown）", noNote: "先打开一篇笔记", saveFirst: "临时打开的文件先保存成笔记，再放图片", imageInserted: "已插入图片 {name}", imagePathLabel: "图片相对路径",
      fileTooLarge: "文件太大，单条消息放不下（上限约 5 MB）：{name}",
      fsEmpty: "这个目录是空的", fsNewDir: "新建文件夹", fsNewDirTitle: "新建文件夹", fsNewDirLabel: "文件夹名称",
      fsUp: "上一级", fsBack: "返回", fsRefresh: "刷新", fsSort: "排序", fsSortName: "按名称", fsSortTime: "按修改时间", fsSortSize: "按大小",
      fsRename: "重命名", fsCopy: "复制", fsCut: "剪切", fsDelete: "删除", fsPaste: "粘贴", fsPasteHere: "粘贴到此处", fsNewFile: "新建笔记",
      fsCopied: "已复制", fsCutDone: "已剪切", fsPasted: "已粘贴", fsMoved: "已移动", fsRenamed: "已重命名", fsDeleted: "已删除", fsDirCopiedSkip: "文件夹暂不支持复制，已跳过",
      fsDeleteBody: "删除“{name}”？", fsDeletePermanent: "永久删除（不进回收站）",
      errors: { VAULT_NOT_FOUND: "笔记库目录不存在", VAULT_NOT_DIR: "笔记库路径不是目录", PATH_INVALID: "路径不合法",
        PATH_OUTSIDE_VAULT: "路径超出笔记库范围", NOT_FOUND: "找不到文件", ALREADY_EXISTS: "同名文件已存在",
        CONFLICT: "文件已被外部修改", NOT_A_NOTE: "不是 Markdown 笔记", NOT_A_DIR: "不是目录", IO_ERROR: "读写失败",
        ZIP_INVALID: "不是有效的 zip 备份", SESSION_MISSING: "连接未打开", HANDLE_MISSING: "句柄已失效",
        PAYLOAD_TOO_LARGE: "文件太大", UNSUPPORTED: "当前环境不支持这个操作", TIMEOUT: "操作超时", UNKNOWN: "未知错误" }
    },
    en: {
      searchPlaceholder: "Search titles or content…", searchHint: "↑↓ Navigate · Enter Open · Esc Close", searchEmptyHint: "Type to search note titles or content",
      nameMatch: "Filename", newNote: "New note", newFolder: "New folder", importMd: "Import .md", importFolder: "Import folder",
      resizePane: "Drag to resize the folder pane", collapsePane: "Collapse folder pane", expandPane: "Expand folder pane",
      backup: "Backup", restore: "Restore", openFs: "File browser", refresh: "Refresh", more: "More", exportNote: "Export", treeTitle: "Folders", outline: "Outline", outlineTitle: "Outline", outlineEmpty: "No headings in this note", resultsTitle: "Results", clearSearch: "Clear", closeTab: "Close tab",
      viewEdit: "Live (WYSIWYG)", viewSplit: "Split", viewPreview: "Reading", treeEmpty: "The vault is empty", listEmpty: "Pick a note from the folder tree",
      movedTo: "Moved to {dir}", moveSelf: "Cannot move a folder into itself", moveSameDir: "Already in this folder", noResults: "No matches",
      statusSaved: "Saved", statusUnsaved: "Unsaved", statusSaving: "Saving…", statusFailed: "Save failed", autoSave: "Auto save", words: "words",
      backToList: "Back to list", back: "Back", copy: "Copy", copied: "Copied to clipboard", cancel: "Cancel", ok: "OK",
      tbPara: "Text", tbBold: "Bold", tbItalic: "Italic", tbCode: "Inline code", tbCodeBlock: "Code block", tbLink: "Link", tbUl: "Bullet list", tbTask: "Task list",
      tbQuote: "Quote", tbHr: "Divider", tbImage: "Image", tbH1: "Heading 1", tbH2: "Heading 2", dropHint: "Drop to import: images go to the caret, Markdown into the vault, folders keep their structure",
      noContextTitle: "Open a MIKO.MD vault from the connection list", noContextHint: "connectionId: (missing)\nworkbench: miko.md.notes.workbench",
      noContextBody: "This workbench needs a plugin connection to read and write notes. Pick a MIKO.MD connection in DBX, then open its workbench.",
      emptyTitle: "The vault is empty", emptyBody: "Write the first note, or drop your existing .md files here.", generateFirst: "Create the first note",
      deleteTitle: "Delete", deletePermanent: "Delete permanently (skip .trash)", renameTitle: "Rename", renameLabel: "New name",
      newFolderTitle: "New folder", newFolderLabel: "Folder name", newNoteTitle: "New note", newNoteLabel: "Note title",
      deleteNoteBody: "The note “{name}” will be deleted.", deleteDirBody: "The folder “{name}” and its contents will be deleted.",
      menuOpen: "Open", menuRename: "Rename", menuDelete: "Delete", menuExport: "Export as file", menuCopyPath: "Copy path", menuReveal: "Open containing folder",
      menuNewNote: "New note here", menuNewFolder: "New folder here", menuCollapse: "Collapse", menuExpand: "Expand",
      conflictTitle: "The file changed on disk", conflictSaveTitle: "Save conflict: file changed on disk", conflictDeleted: "This note was deleted or renamed on disk.",
      conflictReload: "Reload", conflictKeep: "Keep my changes", importFolderTitle: "Import folder", importFolderLabel: "Absolute folder path",
      importFolderHint: "On desktop you can also drag the folder in.", importing: "Importing…", exportDone: "Exported {name}",
      backupRunning: "Backing up…", backupDone: "Backup finished: {name}", restoreTitle: "Restore backup", restoreRunning: "Restoring…",
      restoreBody: "Restore the notes inside the zip into the vault. A fresh backup first is a good idea.", overwriteLabel: "Overwrite files with the same name",
      restoreDone: "Restored {restored}, skipped {skipped}", cancelled: "Cancelled", importDone: "Imported {n} file(s)",
      importSkipped: "Skipped {n} file(s) (not Markdown)", noNote: "Open a note first", saveFirst: "Save the temporarily opened file as a note before dropping images", imageInserted: "Inserted image {name}", imagePathLabel: "Image relative path",
      fileTooLarge: "File too large for one message (about 5 MB max): {name}",
      fsEmpty: "This folder is empty", fsNewDir: "New folder", fsNewDirTitle: "New folder", fsNewDirLabel: "Folder name",
      fsUp: "Up", fsBack: "Back", fsRefresh: "Refresh", fsSort: "Sort", fsSortName: "By name", fsSortTime: "By modified time", fsSortSize: "By size",
      fsRename: "Rename", fsCopy: "Copy", fsCut: "Cut", fsDelete: "Delete", fsPaste: "Paste", fsPasteHere: "Paste here", fsNewFile: "New note",
      fsCopied: "Copied", fsCutDone: "Cut", fsPasted: "Pasted", fsMoved: "Moved", fsRenamed: "Renamed", fsDeleted: "Deleted", fsDirCopiedSkip: "Folder copy not supported yet, skipped",
      fsDeleteBody: "Delete “{name}”?", fsDeletePermanent: "Delete permanently (skip trash)",
      errors: { VAULT_NOT_FOUND: "The vault folder does not exist", VAULT_NOT_DIR: "The vault path is not a folder", PATH_INVALID: "Invalid path",
        PATH_OUTSIDE_VAULT: "Path escapes the vault", NOT_FOUND: "File not found", ALREADY_EXISTS: "A file with that name already exists",
        CONFLICT: "The file changed on disk", NOT_A_NOTE: "Not a Markdown note", NOT_A_DIR: "Not a folder", IO_ERROR: "Read/write failed",
        ZIP_INVALID: "Not a valid zip backup", SESSION_MISSING: "Connection is not open", HANDLE_MISSING: "Handle is gone",
        PAYLOAD_TOO_LARGE: "Payload too large", UNSUPPORTED: "Not supported in this environment", TIMEOUT: "Timed out", UNKNOWN: "Unknown error" }
    }
  };

  /* ── 状态 ── */
  const T_NORMAL = 30000, T_LONG = 300000, VIEW_KEY = "miko.md.notes.view.";
  const LAST_KEY = "miko.md.notes.last.";
  // 外部变化轮询：AI 助手（MCP 工具）或别的进程直接改盘时，sidecar → UI 没有推送通道，
  // 只能靠 UI 定期对比磁盘快照。只在文档可见时轮询，后台标签降到慢速，省电也省 RPC。
  const POLL_MS = 2000, POLL_HIDDEN_MS = 10000;
  // 目录栏宽度边界：拖手柄时夹在这个区间，避免拖没或占满整屏
  const TREE_W_MIN = 180, TREE_W_MAX = 480, TREE_W_DEFAULT = 268;
  const LAYOUT_KEY = "miko.md.notes.layout.";
  // 单条 JSON-RPC 消息 ≤8 MiB，base64 有 4/3 膨胀，超过 5 MiB 的文件预先拒绝而不是等传输失败
  const MAX_UPLOAD = 5 * 1024 * 1024;
  const SAVE_LABEL = { saved: "statusSaved", unsaved: "statusUnsaved", saving: "statusSaving", failed: "statusFailed" };
  const S = {
    locale: "zh", connectionId: null, booted: false, vault: null, stats: null, tree: [], collapsed: new Set(), currentDir: "", entries: [],
    note: { path: "", name: "", modifiedAt: 0, dirty: false }, tabs: [], hits: null, searchTimer: null, viewMode: "split", autoSave: true,
    searchModalHits: [], searchModalActive: 0, searchModalTimer: null, searchModalSeq: 0,
    saveState: "saved", saveTimer: null, savingHandle: null, previewTimer: null, cursor: new Map(), bannerAction: null,
    pane: "tree", previewToken: 0, liveToken: 0, liveRendering: false, liveComposing: false, liveRange: null, assets: new Map(), dragDepth: 0, lastError: "", drag: null, pd: null, dropHint: null, fileHint: null,
    moveTarget: "", suppressClickUntil: 0, menuAnchor: null, menuOpenedAt: 0,
    // 树内联编辑：mode "new" 在目录顶部插一条输入行，"rename" 原地把名字换成输入框
    inlineEdit: null,   // { mode, kind, dir, name, inputEl, done }
    // 目录栏宽度与折叠态（按连接持久化，键 LAYOUT_KEY + connectionId）
    treeW: 268, treeCollapsed: false, outlineOpen: false, outlineActiveLine: 0, outlineCollapsed: new Set(),
    // 外部变化轮询（AI 助手经 MCP 改盘、或别的进程改文件时，把变化同步进界面）
    pollTimer: null, pollBusy: false, extFp: "", lastDiskMtime: 0
  };
  const dom = {};
  const lang = () => I18N[S.locale] || I18N.zh;

  function t(key, vars) {
    let s = lang()[key] == null ? String(key) : lang()[key];
    if (vars) for (const k in vars) s = s.split("{" + k + "}").join(String(vars[k]));
    return s;
  }

  /* ── 平台访问：能力位先探测，不靠试调用 ── */
  const plugin = () => window.dbxPlugin || null;
  const caps = () => (plugin() && plugin().capabilities) || {};
  const ft = () => { const p = plugin(); return p && p.fileTransfer ? p.fileTransfer : null; };
  const canFT = (sub) => { const c = caps().fileTransfer; return !!(ft() && c) && (typeof c === "boolean" ? c : !!c[sub]); };
  const canStorage = () => !!(plugin() && plugin().storage && caps().storage);

  function errInfo(e) {
    const raw = (e && (e.message || (e.error && e.error.message))) || String(e == null ? "" : e);
    const m = /^\s*([A-Z][A-Z0-9_]+)\s*:\s*/.exec(raw);
    let code = m ? m[1] : "";
    if (!code && /timeout|timed out/i.test(raw)) code = "TIMEOUT";
    // 宿主（含 mock 宿主）未实现某个 Host API 时不会带错误码，按文案识别为不支持
    if (!code && /unsupported|not supported/i.test(raw)) code = "UNSUPPORTED";
    const table = lang().errors, known = table[code];
    if (!known) return { code: code || "UNKNOWN", raw, message: raw || table.UNKNOWN };
    const detail = m ? raw.slice(m[0].length) : "";
    return { code, raw, message: detail ? known + " — " + detail : known };
  }
  function reportError(info) { S.lastError = info.message; renderStatus(); toast(info.message, "error"); }

  // 所有 RPC 的唯一入口：自动补 connectionId、统一超时、统一错误上报
  async function call(method, params, opts) {
    const o = opts || {}, p = Object.assign({}, params);
    if (S.connectionId && p.connectionId === undefined) p.connectionId = S.connectionId;
    const api = plugin();
    if (!api) throw errInfo(new Error("UNSUPPORTED: dbxPlugin unavailable"));
    try { return (await api.invoke(method, p, { timeoutMs: o.timeoutMs || T_NORMAL })) || {}; }
    catch (e) { const info = errInfo(e); if (!o.silent) reportError(info); throw info; }
  }

  /* ── DOM 小工具 ── */
  const $ = (id) => document.getElementById(id);
  const on = (id, ev, fn) => { const n = $(id); if (n) n.addEventListener(ev, fn); };

  function el(tag, props, kids) {
    const n = document.createElement(tag);
    if (props) for (const k in props) {
      const v = props[k];
      if (v == null || v === false) continue;
      if (k === "text") n.textContent = v;
      else if (k === "class") n.className = v;
      else if (k === "dataset") Object.assign(n.dataset, v);
      else if (k === "value") n.value = v;
      else if (k === "checked") n.checked = !!v;
      else if (k.slice(0, 2) === "on" && typeof v === "function") n.addEventListener(k.slice(2).toLowerCase(), v);
      else n.setAttribute(k, v === true ? "" : v);
    }
    if (kids) (Array.isArray(kids) ? kids : [kids]).forEach((c) => {
      if (c != null && c !== false) n.appendChild(typeof c === "string" ? document.createTextNode(c) : c);
    });
    return n;
  }

  function toast(message, kind) {
    const node = el("div", { class: "toast" + (kind ? " is-" + kind : ""), text: message });
    node.addEventListener("click", () => node.remove());
    dom.toasts.appendChild(node);
    while (dom.toasts.children.length > 4) dom.toasts.firstChild.remove();
    setTimeout(() => node.remove(), kind === "error" ? 8000 : 4000);
  }

  /* ── 自制对话框：沙箱里没有 alert / confirm / prompt ── */
  const closeModal = () => { dom.modalRoot.hidden = true; dom.modalRoot.textContent = ""; };

  function showDialog(opts) {
    return new Promise((resolve) => {
      let inputEl = null, checkEl = null;
      const card = el("div", { class: "modal-card", role: "dialog", "aria-modal": "true" }, [el("h2", { class: "modal-title", text: opts.title || "" })]);
      if (opts.message) card.appendChild(el("p", { class: "modal-msg", text: opts.message }));
      if (opts.input) {
        card.appendChild(el("label", { class: "modal-label", text: opts.input.label || "" }));
        inputEl = el("input", { class: "modal-input", type: "text", value: opts.input.value || "", spellcheck: "false" });
        card.appendChild(inputEl);
      }
      if (opts.checkbox) {
        checkEl = el("input", { type: "checkbox", checked: !!opts.checkbox.checked });
        card.appendChild(el("label", { class: "modal-check" }, [checkEl, el("span", { text: opts.checkbox.label || "" })]));
      }
      const cancelBtn = el("button", { class: "btn", type: "button", text: t("cancel") });
      const okBtn = el("button", { class: "btn " + (opts.danger ? "btn-danger" : "btn-primary"), type: "button", text: opts.okText || t("ok") });
      card.appendChild(el("div", { class: "modal-actions" }, [cancelBtn, okBtn]));
      dom.modalRoot.textContent = "";
      dom.modalRoot.appendChild(el("div", { class: "modal-backdrop" }, card));
      dom.modalRoot.hidden = false;

      const finish = (ok) => {
        document.removeEventListener("keydown", onKey, true);
        closeModal();
        resolve({ ok: !!ok, value: inputEl ? inputEl.value.trim() : "", checked: checkEl ? checkEl.checked : false });
      };
      function onKey(e) {
        if (e.key === "Escape") { e.stopPropagation(); finish(false); }
        else if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); finish(true); }
      }
      document.addEventListener("keydown", onKey, true);
      cancelBtn.addEventListener("click", () => finish(false));
      okBtn.addEventListener("click", () => finish(true));
      if (inputEl) { inputEl.focus(); inputEl.select(); } else okBtn.focus();
    });
  }

  const askText = async (title, label, value) => {
    const r = await showDialog({ title, input: { label, value: value || "" } });
    return r.ok ? r.value : null;
  };
  async function askConfirm(title, message, opts) {
    const o = opts || {};
    const r = await showDialog({ title, message, checkbox: o.checkbox, danger: o.danger, okText: o.okText });
    return r.ok ? r : null;
  }

  // 长任务进度卡片：取消信号交给调用方决定收尾（backupEnd / restoreAbort）
  function showProgress(title, onCancel) {
    let cancelled = false;
    const fill = el("div", { class: "bar-fill" }), label = el("p", { class: "progress-label", text: "" });
    const btn = el("button", { class: "btn", type: "button", text: t("cancel") });
    const card = el("div", { class: "modal-card" }, [
      el("h2", { class: "modal-title", text: title }), el("div", { class: "bar" }, fill), label, el("div", { class: "modal-actions" }, btn)
    ]);
    dom.modalRoot.textContent = "";
    dom.modalRoot.appendChild(el("div", { class: "modal-backdrop" }, card));
    dom.modalRoot.hidden = false;
    btn.addEventListener("click", () => { cancelled = true; btn.disabled = true; if (onCancel) onCancel(); });
    return {
      get cancelled() { return cancelled; },
      set(pct, text) {
        if (typeof pct === "number") fill.style.width = Math.max(0, Math.min(100, pct)) + "%"; else fill.classList.add("is-indeterminate");
        if (text != null) label.textContent = text;
      },
      close: closeModal
    };
  }

  /* ── 自制右键菜单 ── */
  // 菜单锚点按钮（如「更多」）在菜单开着时的 mousedown 不能被当成"关掉菜单"，
  // 否则再点一次按钮会先关后开，看着像点不动——交给 click 的开关逻辑处理。
  // 右键同理：contextmenu 之前会先来一次 button=2 的 mousedown，刚开好的菜单会被
  // menuOut 立刻关掉，表现为右键菜单闪一下就没了。用时间戳挡掉这次 mousedown。
  function menuOut(e) {
    if (S.menuAnchor && S.menuAnchor.contains(e.target)) return;
    if (e.button === 2 && Date.now() - (S.menuOpenedAt || 0) < 400) return;
    if (!dom.menuRoot.contains(e.target)) hideMenu();
  }
  function menuKeys(e) { if (e.key === "Escape") { e.stopPropagation(); hideMenu(); } }
  const hideMenu = () => {
    if (S.menuAnchor) { S.menuAnchor.setAttribute("aria-expanded", "false"); S.menuAnchor = null; }
    dom.menuRoot.hidden = true; dom.menuRoot.textContent = "";
    window.removeEventListener("mousedown", menuOut, true);
    document.removeEventListener("keydown", menuKeys, true);
  };

  function showMenu(x, y, items, anchor) {
    hideMenu();
    S.menuOpenedAt = Date.now();
    const list = el("div", { class: "menu", role: "menu" });
    items.forEach((it) => {
      if (it.sep) return list.appendChild(el("div", { class: "menu-sep" }));
      const b = el("button", {
        class: "menu-item" + (it.danger ? " is-danger" : "") + (it.icon ? " has-icon" : ""),
        type: "button", role: "menuitem", dataset: it.act ? { act: it.act } : null
      });
      const ico = it.icon ? svgIcon(it.icon, "menu-ico") : null;
      if (ico) b.appendChild(ico);
      b.appendChild(el("span", { class: "menu-label", text: it.label }));
      b.addEventListener("click", () => { hideMenu(); it.action(); });
      list.appendChild(b);
    });
    dom.menuRoot.appendChild(list);
    dom.menuRoot.hidden = false;
    S.menuAnchor = anchor || null;
    if (S.menuAnchor) S.menuAnchor.setAttribute("aria-expanded", "true");
    const r = list.getBoundingClientRect();
    list.style.left = Math.max(4, Math.min(x, window.innerWidth - r.width - 6)) + "px";
    list.style.top = Math.max(4, Math.min(y, window.innerHeight - r.height - 6)) + "px";
    setTimeout(() => {
      window.addEventListener("mousedown", menuOut, true);
      document.addEventListener("keydown", menuKeys, true);
    }, 0);
  }

  // 目录树上方的「更多」：导入 / 备份 / 恢复 / 打开所在文件夹
  function openMoreMenu(anchor) {
    if (!dom.menuRoot.hidden) { hideMenu(); return; }   // 再点一次收起
    const r = anchor.getBoundingClientRect();
    showMenu(r.left, r.bottom + 4, [
      { label: t("importMd"), icon: "importFile", act: "import-md", action: actionImportMd },
      { label: t("importFolder"), icon: "importFolder", act: "import-folder", action: actionImportFolder },
      { sep: true },
      { label: t("backup"), icon: "archive", act: "backup", action: actionBackup },
      { label: t("restore"), icon: "archiveUp", act: "restore", action: actionRestore },
      { sep: true },
      { label: t("openFs"), icon: "openExternal", act: "open-fs", action: actionOpenFs }
    ], anchor);
  }

  /* ── 路径 / 编码 / 计数 ── */
  const dirname = (p) => { const i = (p || "").lastIndexOf("/"); return i < 0 ? "" : p.slice(0, i); };

  function resolveRel(baseDir, rel) {
    const parts = baseDir ? baseDir.split("/") : [];
    rel.split("/").forEach((seg) => {
      if (!seg || seg === ".") return;
      if (seg === "..") { parts.pop(); return; }
      parts.push(seg);
    });
    return parts.join("/");
  }

  function bytesToBase64(bytes) {
    let s = "";
    for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
    return btoa(s);
  }
  function base64ToBytes(b64) {
    const bin = atob(b64 || ""), out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }
  function concatBytes(list) {
    let len = 0, off = 0;
    list.forEach((b) => { len += b.length; });
    const out = new Uint8Array(len);
    list.forEach((b) => { out.set(b, off); off += b.length; });
    return out;
  }
  function fmtBytes(n) {
    if (!n) return "0 B";
    if (n < 1024) return n + " B";
    return n < 1048576 ? (n / 1024).toFixed(1) + " KB" : (n / 1048576).toFixed(1) + " MB";
  }
  // 中日韩按字、拉丁按词，混排两种都要计入
  function countWords(text) {
    const s = String(text || ""), cjkRe = /[\u3400-\u9fff\u3040-\u30ff\uac00-\ud7af]/g;
    return (s.match(cjkRe) || []).length + (s.replace(cjkRe, " ").match(/[A-Za-z0-9_-]+/g) || []).length;
  }

  /* ── 渲染：静态文案 / 状态栏 / 顶栏 ── */
  function applyStaticI18n() {
    document.querySelectorAll("[data-i18n]").forEach((n) => { n.textContent = t(n.dataset.i18n); });
    document.querySelectorAll("[data-i18n-ph]").forEach((n) => { n.setAttribute("placeholder", t(n.dataset.i18nPh)); });
    // 图标按钮没有可见文字：title 给鼠标，aria-label 给读屏
    document.querySelectorAll("[data-i18n-title]").forEach((n) => {
      const label = t(n.dataset.i18nTitle);
      n.setAttribute("title", label);
      if (!n.textContent.trim()) n.setAttribute("aria-label", label);
    });
    renderTreeTools();
    renderMdToolbar();
    dom.nocTitle.textContent = t("noContextTitle");
    dom.nocBody.textContent = t("noContextBody");
    dom.nocHint.textContent = t("noContextHint");
    renderStatus(); renderViewButtons(); renderDocTitle();
  }
  const setSaveState = (next) => { S.saveState = next; renderStatus(); updateTabStates(); };

  function renderStatus() {
    if (!dom.statusPath) return;
    dom.statusPath.textContent = "/" + (S.note.path || S.currentDir);
    dom.statusWords.textContent = countWords(dom.editor.value) + " " + lang().words;
    dom.statusSave.textContent = t(SAVE_LABEL[S.saveState] || "statusSaved");
    dom.statusSave.className = "st-save" + (S.saveState === "failed" ? " is-error" : S.saveState === "unsaved" ? " is-dirty" : "");
    dom.statusMsg.textContent = S.lastError || "";
    dom.statusMsg.classList.toggle("is-error", !!S.lastError);
  }

  function renderViewButtons() {
    dom.viewButtons.forEach((b) => { b.checked = b.value === S.viewMode; });
    dom.editorBody.dataset.view = S.viewMode;
    positionViewSlider();
  }

  // 三个标签宽度可能因中英文不同而不等，滑块位置按当前标签实测
  function positionViewSlider() {
    const group = dom.viewSwitch;
    if (!group) return;
    const active = dom.viewButtons.find((b) => b.checked);
    const label = active && group.querySelector('label[for="' + active.id + '"]');
    if (!label) return;
    group.style.setProperty("--slider-left", label.offsetLeft + "px");
    group.style.setProperty("--slider-width", label.offsetWidth + "px");
  }

  function renderDocTitle() {
    if (!dom.docTitle) return;
    const has = !!S.note.path, empty = !S.stats || !S.stats.notes;
    dom.docTitle.textContent = S.note.path;
    dom.editor.disabled = !has; dom.placeholder.hidden = has; dom.exportBtn.disabled = !has;
    renderTabs();
    if (has) { if (S.outlineOpen && !S.hits) { renderTree(); renderTopbar(); } return; }
    if (S.outlineOpen && !S.hits) { renderTree(); renderTopbar(); }
    dom.phTitle.textContent = empty ? t("emptyTitle") : t("listEmpty");
    dom.phBody.textContent = empty ? t("emptyBody") : "";
    $("ph-import").hidden = !empty;
  }

  function renderTopbar() {
    if (!dom.vaultName) return;
    if (S.vault) dom.vaultName.textContent = S.vault.name || "MIKO.MD";
    const st = S.stats;
    dom.vaultStats.textContent = st ? st.notes + " · " + st.folders + " · " + fmtBytes(st.bytes) : "";
    if (S.hits) dom.treeCount.textContent = String(S.hits.length);
    else if (S.outlineOpen) dom.treeCount.textContent = String(S.note.path ? extractHeadings(dom.editor.value).length : 0);
    else dom.treeCount.textContent = String(st ? st.notes : 0);
  }

  function extractHeadings(md) {
    const lines = String(md || "").replace(/\r\n?/g, "\n").split("\n");
    const out = [];
    let fence = "";
    for (let i = 0; i < lines.length; i++) {
      const raw = lines[i];
      const fMatch = /^\s*(`{3,}|~{3,})/.exec(raw);
      if (fMatch) {
        if (!fence) fence = fMatch[1].charAt(0);
        else if (fMatch[1].charAt(0) === fence) fence = "";
        continue;
      }
      if (fence) continue;
      const m = /^(#{1,6})\s+(.+?)\s*#*\s*$/.exec(raw);
      if (!m) continue;
      const text = m[2]
        .replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1")
        .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
        .replace(/[`*_~]/g, "")
        .trim();
      if (!text) continue;
      out.push({ level: m[1].length, text, line: i + 1, index: out.length });
    }
    return out;
  }

  function jumpToHeading(h) {
    if (!h) return;
    S.outlineActiveLine = h.line;
    if (dom.tree) {
      dom.tree.querySelectorAll(".outline-row").forEach((r) => {
        r.classList.toggle("is-current", Number(r.dataset.line) === h.line);
      });
    }
    const sel = "h1,h2,h3,h4,h5,h6";
    if (S.viewMode === "preview") {
      const target = dom.preview && dom.preview.querySelectorAll(sel)[h.index];
      if (target && target.scrollIntoView) target.scrollIntoView({ behavior: "smooth", block: "start" });
      return;
    }
    if (S.viewMode === "edit") {
      const target = dom.wysiwyg && dom.wysiwyg.querySelectorAll(sel)[h.index];
      if (target) {
        if (target.scrollIntoView) target.scrollIntoView({ behavior: "smooth", block: "start" });
        try {
          const range = document.createRange();
          range.selectNodeContents(target);
          range.collapse(true);
          const s = window.getSelection();
          if (s) { s.removeAllRanges(); s.addRange(range); }
          dom.wysiwyg.focus();
        } catch (e) { /* ignore */ }
      }
      return;
    }
    revealLine(h.line);
    const target = dom.preview && dom.preview.querySelectorAll(sel)[h.index];
    if (target && target.scrollIntoView) target.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  function buildOutlineTree(headings) {
    const roots = [], stack = [];
    headings.forEach((h) => {
      const node = {
        level: h.level, text: h.text, line: h.line, index: h.index,
        key: (S.note.path || "") + ":" + h.line + ":" + h.index,
        children: []
      };
      while (stack.length && stack[stack.length - 1].level >= node.level) stack.pop();
      if (stack.length) stack[stack.length - 1].children.push(node);
      else roots.push(node);
      stack.push(node);
    });
    return roots;
  }

  function outlineNode(node) {
    const hasKids = node.children && node.children.length > 0;
    const collapsed = hasKids && S.outlineCollapsed.has(node.key);
    const twisty = hasKids ? chevron(!collapsed) : el("span", { class: "twisty" });
    if (hasKids) {
      twisty.addEventListener("click", (e) => {
        e.stopPropagation();
        if (S.outlineCollapsed.has(node.key)) S.outlineCollapsed.delete(node.key);
        else S.outlineCollapsed.add(node.key);
        renderTree();
      });
    }
    const row = el("div", {
      class: "outline-row"
        + (S.outlineActiveLine === node.line ? " is-current" : "")
        + (node.level === 1 ? " is-h1" : "")
        + (hasKids ? " is-branch" : ""),
      dataset: { line: String(node.line), level: String(node.level) },
      title: node.text
    }, [
      twisty,
      el("span", { class: "outline-lvl", text: "H" + node.level }),
      el("span", { class: "label", text: node.text })
    ]);
    row.addEventListener("click", () => jumpToHeading(node));

    const wrap = el("div", {}, row);
    if (hasKids && !collapsed) {
      const kids = el("div", { class: "tree-kids" });
      node.children.forEach((c) => kids.appendChild(outlineNode(c)));
      wrap.appendChild(kids);
    }
    return wrap;
  }

  function renderOutline() {
    if (!dom.tree) return;
    if (dom.paneTitle) dom.paneTitle.textContent = t("outlineTitle");
    if (!S.note.path) {
      dom.tree.appendChild(el("div", { class: "empty-hint", text: t("noNote") }));
      return;
    }
    const headings = extractHeadings(dom.editor ? dom.editor.value : "");
    if (!headings.length) {
      dom.tree.appendChild(el("div", { class: "empty-hint", text: t("outlineEmpty") }));
      return;
    }
    const frag = document.createDocumentFragment();
    buildOutlineTree(headings).forEach((n) => frag.appendChild(outlineNode(n)));
    dom.tree.appendChild(frag);
  }

  function toggleOutline() {
    S.outlineOpen = !S.outlineOpen;
    if (S.outlineOpen && S.hits) {
      S.hits = null;
      if (dom.search) dom.search.value = "";
    }
    if (dom.btnOutline) dom.btnOutline.setAttribute("aria-pressed", S.outlineOpen ? "true" : "false");
    renderTree();
    renderTopbar();
  }

  /* ── 渲染：目录树 ── */
  function renderTree() {
    if (!dom.tree) return;
    dom.tree.textContent = "";
    if (S.hits) { if (dom.paneTitle) dom.paneTitle.textContent = t("resultsTitle"); return renderHits(); }
    if (S.outlineOpen) return renderOutline();
    if (dom.paneTitle) dom.paneTitle.textContent = t("treeTitle");
    if (!S.tree.length && !(S.inlineEdit && S.inlineEdit.mode === "new" && !S.inlineEdit.dir)) {
      if (!S.tree.length) return dom.tree.appendChild(el("div", { class: "empty-hint", text: t("treeEmpty") }));
    }
    const frag = document.createDocumentFragment();
    // 新建：在目标目录的子项最前面插一条输入行；目标就是根时插在整个树最前面
    if (S.inlineEdit && S.inlineEdit.mode === "new") {
      const ed = S.inlineEdit;
      const parent = ed.dir ? findTreeNode(ed.dir) : null;
      if (!ed.dir || parent) {
        const inputRow = treeNewRow(ed);
        if (!ed.dir) frag.appendChild(inputRow);
        else insertNewRowInto(parent, inputRow);
      }
    }
    S.tree.forEach((n) => frag.appendChild(treeNode(n)));
    dom.tree.appendChild(frag);
    if (S.inlineEdit) {
      const input = dom.tree.querySelector(".tree-inline-input");
      if (input) { input.focus(); input.select(); }
    }
  }

  function findTreeNode(dir, list) {
    for (const n of list || S.tree) {
      if (n.path === dir) return n;
      if (n.children) { const hit = findTreeNode(dir, n.children); if (hit) return hit; }
    }
    return null;
  }

  // 把输入行塞进目标目录的 kids 容器最前面；目录还没渲染出 kids（空目录）就先造一个
  function insertNewRowInto(parent, inputRow) {
    const rowEl = dom.tree.querySelector('.tree-row[data-path="' + cssEscape(parent.path) + '"]');
    if (!rowEl) return;
    const wrap = rowEl.parentElement;
    let kids = wrap.querySelector(":scope > .tree-kids");
    if (!kids || kids.classList.contains("empty-hint")) {
      kids = el("div", { class: "tree-kids" });
      wrap.appendChild(kids);
    }
    kids.insertBefore(inputRow, kids.firstChild);
  }

  function cssEscape(s) {
    return (window.CSS && CSS.escape) ? CSS.escape(s) : String(s).replace(/["\\]/g, "\\$&");
  }

  function treeNewRow(ed) {
    const isDir = ed.kind === "dir";
    const row = el("div", {
      class: "tree-row is-editing" + (isDir ? " is-dir" : " is-muted"),
      dataset: { path: "\u0000new", kind: isDir ? "dir" : "file" }
    }, [
      el("span", { class: "twisty" }),
      lineIcon(isDir ? "dir" : "note"),
      treeInlineInput(isDir ? "dir" : "file", ed.initial, ed.commit, ed.cancel)
    ]);
    return el("div", {}, row);
  }

  // DBX 风格折角箭头：12px 线描 chevron，展开时旋转 90°
  const SVG_NS = "http://www.w3.org/2000/svg";
  function chevron(open) {
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 16 16");
    svg.setAttribute("class", "twisty" + (open ? " is-open" : ""));
    svg.setAttribute("aria-hidden", "true");
    const path = document.createElementNS(SVG_NS, "path");
    path.setAttribute("d", "M6 3.75 10.25 8 6 12.25");
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", "currentColor");
    path.setAttribute("stroke-width", "1.7");
    path.setAttribute("stroke-linecap", "round");
    path.setAttribute("stroke-linejoin", "round");
    svg.appendChild(path);
    return svg;
  }

  function lineIcon(kind) {
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 16 16");
    svg.setAttribute("class", "ico");
    svg.setAttribute("aria-hidden", "true");
    const d = kind === "dir"
      ? "M2 4.5A1.5 1.5 0 0 1 3.5 3h2.6l1.2 1.6h5.2A1.5 1.5 0 0 1 14 6.1v5.4A1.5 1.5 0 0 1 12.5 13h-9A1.5 1.5 0 0 1 2 11.5v-7Z"
      : "M4 2.5h5l3 3v8a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1v-10a1 1 0 0 1 1-1Zm5 .5v3h3";
    const path = document.createElementNS(SVG_NS, "path");
    path.setAttribute("d", d);
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", "currentColor");
    path.setAttribute("stroke-width", "1.3");
    path.setAttribute("stroke-linecap", "round");
    path.setAttribute("stroke-linejoin", "round");
    svg.appendChild(path);
    return svg;
  }

  // 圆形折叠按钮专用箭头：和树行的 twisty 完全解耦（twisty.is-open 有 rotate(90deg)，
  // 会把按钮箭头转成朝下）。展开朝左（点它收起），折叠朝右（点它展开），旋转写内联不被 CSS 盖。
  function paneChevron(collapsed) {
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 16 16");
    svg.setAttribute("class", "pane-chevron");
    svg.setAttribute("aria-hidden", "true");
    const path = document.createElementNS(SVG_NS, "path");
    path.setAttribute("d", "M10 3.75 5.75 8 10 12.25");
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", "currentColor");
    path.setAttribute("stroke-width", "1.7");
    path.setAttribute("stroke-linecap", "round");
    path.setAttribute("stroke-linejoin", "round");
    svg.appendChild(path);
    svg.style.transform = collapsed ? "rotate(180deg)" : "none";
    return svg;
  }

  /* ── 工具条 / 菜单图标：24 栅格线描，stroke 用 currentColor，跟文字同色 ── */
  const ICONS = {
    // 新建笔记：纸 + 加号
    noteAdd: {
      paths: ["M14 2.5H6.5A2.5 2.5 0 0 0 4 5v14a2.5 2.5 0 0 0 2.5 2.5h11A2.5 2.5 0 0 0 20 19V8.5z", "M14 2.5v6h6"],
      lines: [[12, 11.5, 12, 17.5], [9, 14.5, 15, 14.5]]
    },
    // 新建文件夹：文件夹 + 加号
    folderAdd: {
      paths: ["M3 7.5a2 2 0 0 1 2-2h4.6l2 2.6h7.4a2 2 0 0 1 2 2v9.4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"],
      lines: [[12, 11.6, 12, 17.4], [8.9, 14.5, 15.1, 14.5]]
    },
    // 大纲：三级标题列表
    outline: {
      dots: [[5, 6.5], [5, 12], [5, 17.5]],
      lines: [[8.5, 6.5, 19.5, 6.5], [8.5, 12, 17, 12], [8.5, 17.5, 19.5, 17.5]]
    },
    // 刷新：单向回环箭头
    refresh: {
      paths: ["M20.49 15a9 9 0 1 1-2.12-9.36L23 10"],
      polys: ["23 4 23 10 17 10"]
    },
    // 更多：三点
    more: { dots: [[5, 12], [12, 12], [19, 12]] },
    // 收起目录栏：面板 + 左箭头（把内容推向左边收起）
    panelCollapse: {
      paths: ["M3 4.5h18v15H3z", "M9.5 4.5v15"],
      polys: ["15 9.5 12 12 15 14.5"]
    },
    // 展开目录栏：面板 + 右箭头
    panelExpand: {
      paths: ["M3 4.5h18v15H3z", "M9.5 4.5v15"],
      polys: ["12 9.5 15 12 12 14.5"]
    },
    // 导入 .md：纸 + 下箭头
    importFile: {
      paths: ["M14 2.5H6.5A2.5 2.5 0 0 0 4 5v14a2.5 2.5 0 0 0 2.5 2.5h11A2.5 2.5 0 0 0 20 19V8.5z", "M14 2.5v6h6"],
      lines: [[12, 10.8, 12, 16.6]],
      polys: ["9.4 13.9 12 16.5 14.6 13.9"]
    },
    // 导入文件夹：文件夹 + 下箭头
    importFolder: {
      paths: ["M3 7.5a2 2 0 0 1 2-2h4.6l2 2.6h7.4a2 2 0 0 1 2 2v9.4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"],
      lines: [[12, 10.4, 12, 16.2]],
      polys: ["9.4 13.5 12 16.1 14.6 13.5"]
    },
    // 备份：封箱（顶部箱盖 + 中间横线）
    archive: {
      paths: ["M20.5 8.2v11.3a1.5 1.5 0 0 1-1.5 1.5H5a1.5 1.5 0 0 1-1.5-1.5V8.2", "M2.5 3.5h19v4.7h-19z"],
      lines: [[9.2, 12.4, 14.8, 12.4]]
    },
    // 恢复：封箱 + 上箭头
    archiveUp: {
      paths: ["M20.5 8.2v11.3a1.5 1.5 0 0 1-1.5 1.5H5a1.5 1.5 0 0 1-1.5-1.5V8.2", "M2.5 3.5h19v4.7h-19z"],
      polys: ["9.2 15.6 12 12.4 14.8 15.6"]
    },
    // 打开所在文件夹：外链（宿主文件浏览器）
    openExternal: {
      paths: ["M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"],
      polys: ["15 3 21 3 21 9"],
      lines: [[10.5, 13.5, 21, 3]]
    },

    /* ── Markdown 工具栏：24 栅格线描，与目录工具同风格 ── */
    // 一级标题：H + 1
    h1: {
      paths: ["M4 6v12", "M12 6v12", "M4 12h8", "M17 10l2-1.5V18"]
    },
    // 二级标题：H + 2
    h2: {
      paths: ["M4 6v12", "M12 6v12", "M4 12h8", "M21 18h-4c0-2.2 4-2.4 4-5 0-1.6-1.6-2.6-4-1.4"]
    },
    // 正文：三行文字
    p: { lines: [[4, 7, 20, 7], [4, 12, 20, 12], [4, 17, 14, 17]] },
    // 粗体：两层 B
    bold: {
      paths: ["M7 5h6.2a3.5 3.5 0 0 1 0 7H7z", "M7 12h7a3.5 3.5 0 0 1 0 7H7z"]
    },
    // 斜体：倾斜的 I
    italic: { lines: [[19, 4, 14, 4], [10, 20, 5, 20], [15, 4, 9, 20]] },
    // 行内代码：尖括号
    code: { polys: ["16 18 22 12 16 6", "8 6 2 12 8 18"] },
    // 代码块：方框 + 尖括号
    codeblock: {
      paths: ["M4 5.5A1.5 1.5 0 0 1 5.5 4h13A1.5 1.5 0 0 1 20 5.5v13a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18.5z"],
      polys: ["10 9.5 8 12 10 14.5", "14 9.5 16 12 14 14.5"]
    },
    // 链接：锁链
    link: {
      paths: ["M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71",
        "M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"]
    },
    // 无序列表：圆点 + 文字
    ul: {
      dots: [[6, 7, 1.4], [6, 12, 1.4], [6, 17, 1.4]],
      lines: [[10.5, 7, 20, 7], [10.5, 12, 20, 12], [10.5, 17, 20, 17]]
    },
    // 任务列表：方框 + 对勾
    task: {
      paths: ["M21 11.5V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11.5"],
      polys: ["9 11.5 12 14.5 21.5 5"]
    },
    // 引用：竖线 + 文字
    quote: {
      paths: ["M5 4v16"],
      lines: [[9, 8, 20, 8], [9, 12, 20, 12], [9, 16, 17, 16]]
    },
    // 分隔线：一条横线 + 两端点
    hr: {
      lines: [[4, 12, 20, 12]],
      dots: [[4, 12, 1.2], [20, 12, 1.2]]
    },
    // 图片：相框 + 山 + 太阳
    image: {
      paths: ["M5 4h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z",
        "M9 9.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0-3.2 0"],
      polys: ["6 18 11 13 15 17 17.5 14.5 21 18"]
    },
    // 关闭标签：叉号
    close: { lines: [[6, 6, 18, 18], [18, 6, 6, 18]] },
    // 导出：托盘 + 向上箭头
    exportIcon: {
      paths: ["M12 3v11"],
      polys: ["8 7 12 3 16 7", "4 14v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4"]
    },

    /* ── 文件浏览器工具条 / 右键菜单 ── */
    // 返回上一级：左箭头
    arrowBack: { polys: ["15 5 8 12 15 19"] },
    // 上一级目录：上箭头 + 顶横线
    arrowUp: { lines: [[12, 20, 12, 5]], polys: ["6 11 12 5 18 11"] },
    // 排序：三条长短不一的横线
    sort: { lines: [[4, 7, 20, 7], [4, 12, 14, 12], [4, 17, 8, 17]] },
    // 复制：两层纸
    copy: {
      paths: ["M9 9h10v12H9z", "M5 15V3h10"]
    },
    // 剪切：剪刀（两个环 + 交叉刃）
    cut: {
      circles: [[6, 6, 2.4], [6, 18, 2.4]],
      lines: [[8, 7.5, 20, 19], [8, 16.5, 20, 5]]
    },
    // 粘贴：剪贴板 + 纸
    paste: {
      paths: ["M9 4h6v3H9z", "M15 5h3a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h3"]
    },
    // 删除：垃圾桶
    trash: {
      lines: [[4, 7, 20, 7], [9.5, 7, 9.5, 4.5], [14.5, 7, 14.5, 4.5]],
      paths: ["M6.5 7l1 13h9l1-13"]
    },
    // 重命名：铅笔
    pencil: {
      paths: ["M4 20h4L20 8l-4-4L4 16z"], lines: [[14.5, 5.5, 18.5, 9.5]]
    }
  };

  function svgIcon(name, cls) {
    const spec = ICONS[name];
    if (!spec) return null;
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("class", cls || "ico");
    svg.setAttribute("aria-hidden", "true");
    svg.setAttribute("focusable", "false");
    svg.setAttribute("fill", "none");
    svg.setAttribute("stroke", "currentColor");
    svg.setAttribute("stroke-width", "1.7");
    svg.setAttribute("stroke-linecap", "round");
    svg.setAttribute("stroke-linejoin", "round");
    (spec.paths || []).forEach((d) => {
      const p = document.createElementNS(SVG_NS, "path");
      p.setAttribute("d", d);
      svg.appendChild(p);
    });
    (spec.polys || []).forEach((points) => {
      const p = document.createElementNS(SVG_NS, "polyline");
      p.setAttribute("points", points);
      svg.appendChild(p);
    });
    (spec.lines || []).forEach((g) => {
      const l = document.createElementNS(SVG_NS, "line");
      l.setAttribute("x1", g[0]); l.setAttribute("y1", g[1]); l.setAttribute("x2", g[2]); l.setAttribute("y2", g[3]);
      svg.appendChild(l);
    });
    (spec.dots || []).forEach((g) => {
      const c = document.createElementNS(SVG_NS, "circle");
      c.setAttribute("cx", g[0]); c.setAttribute("cy", g[1]); c.setAttribute("r", g[2] == null ? 1.5 : g[2]);
      c.setAttribute("fill", "currentColor"); c.setAttribute("stroke", "none");
      svg.appendChild(c);
    });
    // circles：描边圆（剪刀的两个环），区别于实心 dots
    (spec.circles || []).forEach((g) => {
      const c = document.createElementNS(SVG_NS, "circle");
      c.setAttribute("cx", g[0]); c.setAttribute("cy", g[1]); c.setAttribute("r", g[2] == null ? 2 : g[2]);
      c.setAttribute("fill", "none");
      svg.appendChild(c);
    });
    return svg;
  }

  // 目录树上方的图标条：新建笔记 / 新建文件夹 ······ 刷新 / 更多
  // （收起/展开改成压在边框上的圆形 pane-toggle，不在这个工具条里）
  const TREE_ACTS = [["btn-new-note", "noteAdd"], ["btn-new-folder", "folderAdd"], ["btn-outline", "outline"], ["btn-refresh", "refresh"], ["btn-more", "more"]];

  function renderTreeTools() {
    TREE_ACTS.forEach((pair) => {
      const btn = $(pair[0]);
      if (!btn) return;
      btn.textContent = "";
      const svg = svgIcon(pair[1], "tree-act-ico");
      if (svg) btn.appendChild(svg);
    });
  }

  // 编辑器工具栏：按钮只显示图标，文字进 title / aria-label
  const MD_ACTS = ["h1", "h2", "p", "bold", "italic", "code", "codeblock", "link", "ul", "task", "quote", "hr", "image"];
  // 工具栏里没有 data-md 的独立动作按钮（导出）
  const TB_ICONS = [["btn-export", "exportIcon"]];

  function renderMdToolbar() {
    MD_ACTS.forEach((action) => {
      const btn = document.querySelector('#md-toolbar [data-md="' + action + '"]');
      if (!btn) return;
      btn.textContent = "";
      const svg = svgIcon(action, "tb-ico");
      if (svg) btn.appendChild(svg);
    });
    TB_ICONS.forEach((pair) => {
      const btn = $(pair[0]);
      if (!btn) return;
      btn.textContent = "";
      const svg = svgIcon(pair[1], "tb-ico");
      if (svg) btn.appendChild(svg);
    });
  }

  /* ── 多标签页 ───────────────────────────────────────── */
  function renderTabs() {
    const root = dom.docTabs;
    if (!root) return;
    root.textContent = "";
    S.tabs.forEach((tab) => {
      const active = tab === S.note;
      const node = el("div", {
        class: "doc-tab" + (active ? " is-active" : "") + (tab.dirty ? " is-dirty" : ""),
        role: "tab", "aria-selected": active ? "true" : "false",
        title: tab.path, dataset: { path: tab.path }
      });
      node.appendChild(el("span", { class: "doc-tab-label", text: tab.name || tab.path.split("/").pop() || tab.path }));
      const close = el("button", { class: "doc-tab-close", type: "button", title: t("closeTab"), "aria-label": t("closeTab") });
      const ico = svgIcon("close", "doc-tab-close-ico");
      if (ico) close.appendChild(ico);
      close.addEventListener("click", (e) => { e.stopPropagation(); closeTab(tab); });
      node.appendChild(close);
      node.addEventListener("click", () => switchTab(tab));
      node.addEventListener("auxclick", (e) => { if (e.button === 1) { e.preventDefault(); closeTab(tab); } });
      root.appendChild(node);
    });
  }

  // 打字/保存时只切换类名，不整块重建标签，避免抢焦点
  function updateTabStates() {
    const root = dom.docTabs;
    if (!root) return;
    Array.from(root.children).forEach((node) => {
      const tab = S.tabs.find((tb) => tb.path === node.dataset.path);
      if (!tab) return;
      node.classList.toggle("is-active", tab === S.note);
      node.classList.toggle("is-dirty", !!tab.dirty);
      node.setAttribute("aria-selected", tab === S.note ? "true" : "false");
    });
  }

  // 树内联编辑状态：新建 / 重命名都直接在树上改，不再弹对话框。
  // "new" 由 renderTree 在目标目录插一条输入行；"rename" 原地把该行的名字换成输入框。
  function treeEditMatches(node) {
    const ed = S.inlineEdit;
    return !!(ed && ed.mode === "rename" && node.path === ed.path);
  }

  function treeInlineInput(kind, initial, commit, cancel) {
    const input = el("input", { class: "tree-inline-input", type: "text", value: initial, spellcheck: "false" });
    input.setAttribute("aria-label", kind === "dir" ? t("newFolderLabel") : t("newNoteLabel"));
    let settled = false;
    const finish = async (save) => {
      if (settled) return;
      settled = true;
      const value = input.value;
      S.inlineEdit = null;
      if (save) await commit(value);
      else { if (cancel) cancel(); renderTree(); }
    };
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") { e.preventDefault(); e.stopPropagation(); finish(true); }
      else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); finish(false); }
      else if (e.key === "ArrowDown" || e.key === "ArrowUp") e.stopPropagation();   // 别让树的键盘导航抢焦点
    });
    input.addEventListener("blur", () => finish(true));
    input.addEventListener("click", (e) => e.stopPropagation());
    input.addEventListener("contextmenu", (e) => e.stopPropagation());
    return input;
  }

  function treeNode(node) {
    const isDir = node.kind === "dir", collapsed = isDir && S.collapsed.has(node.path);
    const editing = treeEditMatches(node);
    const label = editing
      ? treeInlineInput(isDir ? "dir" : "file", S.inlineEdit.initial, S.inlineEdit.commit, S.inlineEdit.cancel)
      : el("span", { class: "label", text: node.name });
    const row = el("div", {
      class: "tree-row" + (node.path === S.note.path ? " is-current" : "")
        + (node.kind === "file" ? " is-muted" : "") + (isDir ? " is-dir" : "") + (isDir && !collapsed ? " is-open" : "")
        + (editing ? " is-editing" : ""),
      dataset: { path: node.path, kind: node.kind }
    }, [
      isDir ? chevron(!collapsed) : el("span", { class: "twisty" }),
      lineIcon(isDir ? "dir" : "note"),
      label,
      isDir && node.noteCount ? el("span", { class: "node-count", text: String(node.noteCount) }) : null
    ]);
    row.addEventListener("click", () => {
      if (Date.now() < (S.suppressClickUntil || 0)) return;   // 刚拖完，别顺手把笔记打开
      onTreeActivate(node);
    });
    row.addEventListener("contextmenu", (e) => { e.preventDefault(); openContextMenu(e.clientX, e.clientY, node); });

    // 拖拽移动走 pointer 事件（见 bindTreeDrag）：沙箱 iframe 里的 HTML5 DnD 在 WebKit 上不可靠
    const wrap = el("div", {}, row);
    if (isDir && !collapsed && node.children && node.children.length) {
      const kids = el("div", { class: "tree-kids" });
      node.children.forEach((c) => kids.appendChild(treeNode(c)));
      wrap.appendChild(kids);
    } else if (isDir && !collapsed && node.truncated) wrap.appendChild(el("div", { class: "tree-kids empty-hint", text: "…" }));
    return wrap;
  }

  function clearDropHints() {
    if (!dom.tree) return;
    dom.tree.querySelectorAll(".is-drop-hover, .is-drop-child, .is-drop-sibling, .is-drop-before, .is-drop-after, .is-drop-invalid")
      .forEach((n) => n.classList.remove("is-drop-hover", "is-drop-child", "is-drop-sibling", "is-drop-before", "is-drop-after", "is-drop-invalid"));
    dom.tree.classList.remove("is-drop-root");
  }

  // 不能把文件夹拖进自己或自己的子孙；不能落到它当前所在的目录
  function canDropInto(drag, targetDir) {
    if (!drag || !drag.path) return false;
    if (drag.kind === "dir" && (targetDir === drag.path || targetDir.indexOf(drag.path + "/") === 0)) return false;
    if (dirname(drag.path) === targetDir) return false;
    return true;
  }

  function dropRejectReason(drag, targetDir) {
    if (drag.kind === "dir" && (targetDir === drag.path || targetDir.indexOf(drag.path + "/") === 0)) return t("moveSelf");
    return t("moveSameDir");
  }

  function rowFromEvent(e) {
    const raw = e.target;
    const node = raw && raw.nodeType === 3 ? raw.parentElement : raw;
    return node && node.closest ? node.closest(".tree-row") : null;
  }

  // 指针在目标行内的垂直位置决定三档：上/下 1/3 = 同级（放父目录）、中间 1/3 = 放进这个文件夹。
  // 不在任何行上 = 根目录。这段几何计算与"拖的是什么"无关，树内移动和外部文件拖放共用。
  function resolveDropTarget(rowEl, clientY) {
    if (!rowEl) return { row: null, targetDir: "", mode: "root" };
    const path = rowEl.dataset.path || "";
    const kind = rowEl.dataset.kind || "";
    const rect = rowEl.getBoundingClientRect ? rowEl.getBoundingClientRect() : { top: 0, height: 0 };
    const h = rect.height || 0;
    // 没有布局信息（测试环境）时按"放进这个文件夹"处理
    const ratio = h > 0 ? (clientY - rect.top) / h : 0.5;
    if (kind === "dir" && ratio > 0.3 && ratio < 0.7) return { row: rowEl, targetDir: path, mode: "child" };
    return { row: rowEl, targetDir: dirname(path), mode: ratio < 0.5 ? "sibling-before" : "sibling-after" };
  }

  // 树内移动用：在几何落点上再判一次合法性
  function hintFor(rowEl, clientY) {
    const drag = S.drag;
    if (!drag) return null;
    const t0 = resolveDropTarget(rowEl, clientY);
    const valid = canDropInto(drag, t0.targetDir);
    return { row: t0.row, targetDir: t0.targetDir, mode: t0.mode, valid, reason: valid ? "" : dropRejectReason(drag, t0.targetDir) };
  }

  function paintDropHint(hint) {
    clearDropHints();
    if (!hint) return;
    if (!hint.row) { dom.tree.classList.add("is-drop-root"); return; }
    hint.row.classList.add("is-drop-hover");
    if (hint.mode === "child") hint.row.classList.add("is-drop-child");
    else {
      hint.row.classList.add("is-drop-sibling");
      hint.row.classList.add(hint.mode === "sibling-before" ? "is-drop-before" : "is-drop-after");
    }
    if (!hint.valid) hint.row.classList.add("is-drop-invalid");
  }

  async function moveNode(drag, targetDir) {
    if (!canDropInto(drag, targetDir)) {
      const self = drag.kind === "dir" && (targetDir === drag.path || targetDir.indexOf(drag.path + "/") === 0);
      toast(self ? t("moveSelf") : t("moveSameDir"), "error");
      return;
    }
    try {
      const res = await call("notes/move", { path: drag.path, targetDir });
      const movedPath = res.path || joinRelPath(targetDir, drag.path.split("/").pop());
      // 所有受影响的标签都跟着换路径（包括文件夹里的笔记），编辑内容不动
      const activeMoved = S.note.path === drag.path || S.note.path.indexOf(drag.path + "/") === 0;
      S.tabs.forEach((tab) => {
        if (tab.path !== drag.path && tab.path.indexOf(drag.path + "/") !== 0) return;
        const nextPath = movedPath + tab.path.slice(drag.path.length);
        const cursor = S.cursor.get(tab.path);
        if (cursor) { S.cursor.delete(tab.path); S.cursor.set(nextPath, cursor); }
        tab.path = nextPath;
      });
      S.currentDir = activeMoved ? dirname(S.note.path) : targetDir;
      S.collapsed.delete(targetDir);
      await refreshTree();
      renderTopbar(); renderStatus(); renderDocTitle();
      toast(t("movedTo", { dir: targetDir || "/" }), "ok");
    } catch (e) {
      reportError(errInfo(e));
      await refreshTree();
    }
  }

  function joinRelPath(dir, name) {
    return dir ? dir + "/" + name : name;
  }

  function onTreeActivate(node) {
    if (node.kind === "dir") {
      // 只有树，没有二级列表：点文件夹就是把它的子项展开/收起，同时把它作为新笔记的落点
      if (S.collapsed.has(node.path)) S.collapsed.delete(node.path); else S.collapsed.add(node.path);
      S.currentDir = node.path;
      if (S.hits) S.hits = null;
    if (S.outlineOpen) {
      S.outlineOpen = false;
      if (dom.btnOutline) dom.btnOutline.setAttribute("aria-pressed", "false");
    }
      renderTree(); renderTopbar();
      return;
    }
    if (node.kind === "file") return toast(t("errors").NOT_A_NOTE, "error");
    openNote(node.path);
  }

  /* ── 渲染：搜索命中（直接占用目录树位置，不再有二级列表） ── */
  function renderHits() {
    const frag = document.createDocumentFragment();
    const head = el("div", { class: "tree-tools hits-head" }, [
      el("span", { class: "hits-title", text: t("resultsTitle") + " · " + S.hits.length }),
      el("button", { class: "btn btn-small", type: "button", text: t("clearSearch"), onclick: () => clearSearch() }),
    ]);
    frag.appendChild(head);
    if (!S.hits.length) { frag.appendChild(el("div", { class: "empty-hint", text: t("noResults") })); dom.tree.appendChild(frag); return; }
    S.hits.forEach((hit) => {
      const row = el("div", { class: "hit-row" + (hit.path === S.note.path ? " is-current" : ""), dataset: { path: hit.path } }, [
        el("div", { class: "row-top" }, [
          el("span", { class: "label", text: hit.title || hit.name }),
          el("span", { class: "row-meta", text: hit.line > 0 ? "L" + hit.line : t("nameMatch") }),
        ]),
        el("div", { class: "row-snippet", text: hit.snippet || hit.text || "" }),
      ]);
      row.addEventListener("click", () => { openNote(hit.path, { line: hit.line }); });
      frag.appendChild(row);
    });
    dom.tree.appendChild(frag);
  }

  function clearSearch() {
    S.hits = null;
    if (dom.search) dom.search.value = "";
    renderTree(); renderTopbar();
  }

  async function refreshAll() {
    if (!S.connectionId) return;
    S.assets.clear();
    try {
      const info = await call("notes/info", {});
      S.vault = info.vault || null; S.stats = info.stats || null;
    } catch (e) { /* call 已提示 */ }
    await refreshTree();
    renderTopbar(); renderDocTitle();
    await syncCurrentWithDisk();
  }

  // 笔记树只呈现笔记与文件夹。图片、附件、_assets 目录交给 mdnotes:// 文件浏览器，
  // 否则每个附件都变成树上的一行噪音。
  function isAssetsPath(rel) {
    const assets = (S.vault && S.vault.assetsDir) || "";
    return !!assets && (rel === assets || String(rel).startsWith(assets + "/"));
  }
  function pruneTree(nodes) {
    const out = [];
    (nodes || []).forEach((n) => {
      if (n.kind === "file") return;
      if (n.kind === "dir") {
        if (isAssetsPath(n.path)) return;
        out.push(Object.assign({}, n, { children: pruneTree(n.children) }));
        return;
      }
      out.push(n);
    });
    return out;
  }
  function pruneEntries(entries) {
    return (entries || []).filter((e) => e.kind !== "file" && !isAssetsPath(e.path));
  }

  async function refreshTree() {
    try { S.tree = pruneTree((await call("notes/tree", { dir: "", depth: 6 }, { silent: true })).nodes); }
    catch (e) { S.tree = []; reportError(errInfo(e)); }
    S.extFp = treeFingerprint(S.tree);   // 用户主动刷新也算基线，别让轮询重复刷
    renderTree();
  }

  async function diskModifiedAt(path) {
    try {
      const res = await call("notes/list", { dir: dirname(path) }, { silent: true });
      const found = (res.entries || []).find((x) => x.path === path);
      return found ? found.modifiedAt : null;
    } catch (e) { return null; }
  }

  // 刷新时对齐磁盘：本地干净就静默重载，有未保存改动才打断用户
  async function syncCurrentWithDisk() {
    if (!S.note.path) return;
    if (S.note.ephemeral) return;            // 临时打开的外部文件不在库里，没有"磁盘状态"可对齐
    const disk = await diskModifiedAt(S.note.path);
    if (disk == null) return showBanner("deleted");
    if (disk === S.note.modifiedAt) return;
    if (S.note.dirty) return showBanner("conflict");
    await reloadCurrent(true);
  }

  /* ── 外部变化轮询：AI 助手经 MCP 改盘，sidecar 不主动推 UI，只能轮询对齐 ── */
  // 指纹 = 树里每个节点的 path+kind+mtime+子节点数。AI 新建/删除/改名/改内容都会改变它，
  // 比轮询整个树的深度克隆再逐字段 diff 便宜，也不用碰渲染。
  function treeFingerprint(nodes) {
    const out = [];
    (function walk(list, depth) {
      for (const n of list || []) {
        out.push(`${depth}:${n.path}:${n.kind}:${n.modifiedAt || 0}:${(n.children || []).length}`);
        if (n.children) walk(n.children, depth + 1);
      }
    })(nodes, 0);
    return out.join("|");
  }

  // 这个 tick 里真正要做的：有变化才重拉，绝不无条件重绘。
  // 正在编辑 / 拖拽 / 菜单 / 搜索时跳过，别在用户操作中途换内容。
  async function pollExternalChanges() {
    if (S.pollBusy) return;
    if (!S.connectionId) return;
    if (document.hidden) return;
    if (S.drag || S.dragDepth) return;
    if (S.menuAnchor) return;
    if (S.searchModalHits && S.searchModalHits.length) return;
    if (S.savingHandle) return;
    S.pollBusy = true;
    try {
      const res = await call("notes/tree", { dir: "", depth: 6 }, { silent: true });
      const fp = treeFingerprint(res.nodes);
      const treeChanged = fp !== S.extFp;
      if (treeChanged) {
        S.extFp = fp;
        S.tree = pruneTree(res.nodes);
        renderTree();
      }
      // 当前打开的笔记被外部改了：本地干净就静默重载，有未保存改动只提示不覆盖
      await syncCurrentWithDisk();
    } catch (e) { /* 静默：轮询失败不该弹错误打断用户，下一次 tick 再试 */ }
    finally { S.pollBusy = false; }
  }

  function startPolling() {
    stopPolling();
    S.pollTimer = setInterval(() => {
      // 页面在后台时降到慢速，回到前台立刻查一次
      if (document.hidden) return;
      pollExternalChanges();
    }, POLL_MS);
  }
  function stopPolling() {
    if (S.pollTimer) { clearInterval(S.pollTimer); S.pollTimer = null; }
  }

  function showBanner(kind) {
    const d = lang();
    S.bannerAction = kind;
    dom.banner.hidden = false;
    dom.bannerText.textContent = kind === "deleted" ? d.conflictDeleted : kind === "save" ? d.conflictSaveTitle : d.conflictTitle;
    dom.bannerPrimary.textContent = kind === "deleted" ? d.refresh : d.conflictReload;
    dom.bannerSecondary.textContent = kind === "deleted" ? d.menuCopyPath : d.conflictKeep;
  }
  const hideBanner = () => { S.bannerAction = null; dom.banner.hidden = true; };

  /* ── 渲染：预览 ── */
  const schedulePreview = () => { clearTimeout(S.previewTimer); S.previewTimer = setTimeout(() => { renderPreview(); }, 120); };

  async function renderPreview() {
    if (!dom.preview) return;
    const token = ++S.previewToken, text = dom.editor.value;
    const html = window.MikoMarkdown ? window.MikoMarkdown.render(text) : "";
    dom.preview.textContent = "";
    dom.preview.classList.toggle("is-empty", !text.trim());
    dom.preview.dataset.empty = t("emptyBody");
    // 唯一允许的 HTML 注入点：内容已在渲染器内部整体转义
    if (html) dom.preview.innerHTML = html;
    if (token !== S.previewToken) return;
    normalizeLinks();
    if (S.outlineOpen && !S.hits) { renderTree(); renderTopbar(); }
    await hydrateImages(token);
  }

  function normalizeLinksIn(root, preserve) {
    const canOpen = !!(caps().openUrl && typeof plugin().openUrl === "function");
    root.querySelectorAll("a[data-external]").forEach((a) => {
      if (canOpen) return a.classList.add("is-external");
      if (preserve) return a.classList.add("md-link-plain");
      a.replaceWith(el("span", { class: "md-link-plain", text: a.textContent }));
    });
  }

  function normalizeLinks() { normalizeLinksIn(dom.preview, false); }

  // 空段落/空标题必须放一个 <br> 才有行高，否则回车后的新行会“消失”。
  const LIVE_BLOCKS = "p,div,section,article,li,h1,h2,h3,h4,h5,h6,blockquote,td,th";
  function ensureLiveBlocks(root) {
    if (!root) return;
    root.querySelectorAll(LIVE_BLOCKS).forEach((elm) => {
      if (elm.textContent.trim()) return;
      if (elm.querySelector("img,br,hr,pre,table,video,audio")) return;
      const hasBlockChild = Array.from(elm.children).some((c) => /^(P|DIV|UL|OL|LI|BLOCKQUOTE|PRE|TABLE|H[1-6])$/.test(c.tagName));
      if (!hasBlockChild) elm.appendChild(document.createElement("br"));
    });
  }

  // 图片先用 data-rel 占位，插进 DOM 后再换 data: URL；并发 4，失败留占位框。
  // data-rel 始终保留，实时模式回写 Markdown 时还要靠它。
  async function hydrateImagesIn(container, token, tokenNow) {
    const imgs = Array.from(container.querySelectorAll("img[data-rel]"));
    if (!imgs.length) return;
    const baseDir = dirname(S.note.path);
    let idx = 0;
    const worker = async () => {
      while (idx < imgs.length) {
        const img = imgs[idx++];
        if (token !== tokenNow()) return;
        const rel = img.getAttribute("data-rel") || "";
        const target = rel.charAt(0) === "/" ? rel.slice(1) : resolveRel(baseDir, rel);
        if (S.assets.has(target)) { img.src = S.assets.get(target); continue; }
        try {
          const res = await call("notes/readAsset", { path: target, maxBytes: 4194304 }, { silent: true });
          if (!res.dataBase64) throw new Error("IO_ERROR: empty image");
          const url = "data:" + (res.contentType || "application/octet-stream") + ";base64," + res.dataBase64;
          S.assets.set(target, url);
          img.src = url;
        } catch (e) {
          img.classList.add("is-missing"); img.title = errInfo(e).message;
        }
      }
    };
    await Promise.all([worker(), worker(), worker(), worker()]);
  }

  const hydrateImages = (token) => hydrateImagesIn(dom.preview, token, () => S.previewToken);

  /* ── 实时（所见即所得）编辑：渲染结果 ↔ Markdown 双向同步 ── */
  function mdEscapeText(value) {
    // 实时模式里用户直接敲的就是 Markdown：除反斜杠外不再转义，
    // 这样边打 *、`、[ 等语法字符就能立刻成形；反斜杠仍保留为字面量。
    return String(value == null ? "" : value)
      .replace(/\u00a0/g, " ")
      .replace(/\\/g, "\\\\");
  }

  // 只去块尾空白，保留行首空格——直接编辑时用户敲的空格不能被吃掉。
  const trimBlock = (value) => String(value == null ? "" : value).replace(/[ \t\n]+$/, "");

  function inlineToMarkdown(node) {
    let out = "";
    node.childNodes.forEach((child) => {
      if (child.nodeType === 3) { out += mdEscapeText(child.nodeValue); return; }
      if (child.nodeType !== 1) return;
      const tag = child.tagName.toLowerCase();
      if (tag === "br") { out += "  \n"; return; }
      if (tag === "img") {
        const rel = child.getAttribute("data-rel") || child.getAttribute("src") || "";
        if (rel && !/^data:/i.test(rel)) out += "![" + (child.getAttribute("alt") || "") + "](" + rel + ")";
        return;
      }
      if (tag === "a") {
        const href = child.getAttribute("data-external") || child.getAttribute("data-note") || child.getAttribute("href") || "";
        const label = inlineToMarkdown(child) || mdEscapeText(href);
        out += href && !/^javascript:/i.test(href) ? "[" + label + "](" + href + ")" : label;
        return;
      }
      if (tag === "strong" || tag === "b") { out += "**" + inlineToMarkdown(child) + "**"; return; }
      if (tag === "em" || tag === "i") { out += "*" + inlineToMarkdown(child) + "*"; return; }
      if (tag === "del" || tag === "s" || tag === "strike") { out += "~~" + inlineToMarkdown(child) + "~~"; return; }
      if (tag === "code") { out += "`" + child.textContent.replace(/`/g, "") + "`"; return; }
      if (child.classList && child.classList.contains("md-task-box")) return;
      out += inlineToMarkdown(child);
    });
    return out;
  }

  function tableToMarkdown(table) {
    const rows = Array.from((table && table.rows) || []);
    if (!rows.length) return "";
    const cell = (c) => inlineToMarkdown(c).replace(/\|/g, "\\|").trim();
    const head = Array.from(rows[0].cells).map(cell);
    const sep = Array.from(rows[0].cells).map((c) => {
      const a = (c.style && c.style.textAlign) || "";
      return a === "center" ? ":---:" : a === "right" ? "---:" : a === "left" ? ":---" : "---";
    });
    const lines = ["| " + head.join(" | ") + " |", "| " + sep.join(" | ") + " |"];
    rows.slice(1).forEach((row) => lines.push("| " + Array.from(row.cells).map(cell).join(" | ") + " |"));
    return lines.join("\n");
  }

  function listToMarkdown(list, indent) {
    const ordered = list.tagName.toLowerCase() === "ol";
    const out = [];
    let n = 1;
    Array.from(list.children).forEach((li) => {
      if (li.tagName.toLowerCase() !== "li") return;
      const taskBox = li.querySelector(":scope > .md-task > .md-task-box") || li.querySelector(":scope > .md-task-box");
      const clone = li.cloneNode(true);
      clone.querySelectorAll(":scope > ul, :scope > ol").forEach((sub) => sub.remove());
      clone.querySelectorAll(".md-task-box").forEach((box) => box.remove());
      const content = trimBlock(inlineToMarkdown(clone));
      const task = taskBox ? (taskBox.classList.contains("is-done") ? "[x] " : "[ ] ") : "";
      out.push(indent + (ordered ? (n++) + ". " : "- ") + task + content);
      Array.from(li.children).forEach((sub) => {
        if (sub.tagName === "UL" || sub.tagName === "OL") out.push(listToMarkdown(sub, indent + "  "));
      });
    });
    return out.join("\n");
  }

  const BLOCK_TAGS = /^(P|DIV|SECTION|ARTICLE|H[1-6]|UL|OL|BLOCKQUOTE|PRE|HR|TABLE)$/;
  const hasBlockChildren = (node) => Array.from(node.children || []).some((c) => BLOCK_TAGS.test(c.tagName));

  function blockToMarkdown(node) {
    if (node.nodeType === 3) return trimBlock(mdEscapeText(node.nodeValue));
    if (node.nodeType !== 1) return "";
    const tag = node.tagName.toLowerCase();
    if (/^h[1-6]$/.test(tag)) {
      const text = trimBlock(inlineToMarkdown(node));
      return text ? "#".repeat(Number(tag.charAt(1))) + " " + text : "";
    }
    if (tag === "hr") return "---";
    if (tag === "pre") {
      const code = node.querySelector("code");
      const lang = node.querySelector(".md-code-lang");
      const body = (code ? code.textContent : node.textContent).replace(/\n$/, "");
      return "```" + (lang ? lang.textContent.trim() : "") + "\n" + body + "\n```";
    }
    if (tag === "ul" || tag === "ol") return listToMarkdown(node, "");
    if (tag === "blockquote") {
      const inner = blocksToMarkdown(node);
      return inner ? inner.split("\n").map((line) => (line ? "> " + line : ">")).join("\n") : "";
    }
    if (tag === "table") return tableToMarkdown(node);
    if (tag === "div" && node.classList && node.classList.contains("md-table-wrap")) return tableToMarkdown(node.querySelector("table"));
    if (tag === "div" || tag === "section" || tag === "article") {
      return hasBlockChildren(node) ? blocksToMarkdown(node) : trimBlock(inlineToMarkdown(node));
    }
    if (tag === "p") return trimBlock(inlineToMarkdown(node));
    return trimBlock(inlineToMarkdown(node));
  }

  function blocksToMarkdown(root) {
    const out = [];
    root.childNodes.forEach((child) => {
      const md = blockToMarkdown(child);
      // 空元素块（用户按出来的空行）也要保留，靠空字符串占一个块位
      if (md || (child.nodeType === 1 && BLOCK_TAGS.test(child.tagName))) out.push(md);
    });
    return out.join("\n\n");
  }

  function domToMarkdown(root) {
    const md = blocksToMarkdown(root);
    return md ? md + "\n" : "";
  }

  function renderLiveHtml(md) {
    const html = window.MikoMarkdown ? window.MikoMarkdown.render(md, { keepSpaces: true, keepEmpty: true }) : "";
    // 实时区用 pre-wrap 保留空格；块之间的换行只是拼接产物，去掉避免显示成空行
    return html ? html.replace(/>\n</g, "><") : "";
  }

  async function renderLive() {
    if (!dom.wysiwyg) return;
    const token = ++S.liveToken, text = dom.editor.value;
    const html = renderLiveHtml(text);
    S.liveRendering = true;
    // 与预览同源：渲染器内部已整体转义，这是允许的 HTML 注入点
    dom.wysiwyg.innerHTML = html;
    S.liveRendering = false;
    dom.wysiwyg.classList.toggle("is-empty", !text.trim());
    dom.wysiwyg.dataset.empty = t("emptyBody");
    if (token !== S.liveToken) return;
    normalizeLinksIn(dom.wysiwyg, true);
    ensureLiveBlocks(dom.wysiwyg);
    hydrateImagesIn(dom.wysiwyg, token, () => S.liveToken);
  }

  function syncFromLive() {
    if (S.liveRendering || !dom.wysiwyg || !dom.editor) return false;
    const md = domToMarkdown(dom.wysiwyg);
    dom.wysiwyg.classList.toggle("is-empty", !md.trim());
    if (md === dom.editor.value) return false;
    dom.editor.value = md;
    markDirty();
    return true;
  }

  function onLiveInput(e) {
    if (S.liveRendering || S.liveComposing || (e && e.isComposing)) return;
    commitLiveEdit();
    renderStatus();
  }

  // 输入时先插入光标标记 → 序列化成 Markdown → 重新渲染 → 按标记把光标放回去。
  // 这样边打字边能看到标题/列表/粗体等语法即时成形。
  const LIVE_MARK = "\uE000";

  function markLiveCaret() {
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount) return false;
    const r = sel.getRangeAt(0);
    if (!dom.wysiwyg.contains(r.startContainer)) return false;
    const at = r.cloneRange();
    at.collapse(true);
    at.insertNode(document.createTextNode(LIVE_MARK));
    return true;
  }

  function restoreLiveCaret() {
    const walker = document.createTreeWalker(dom.wysiwyg, NodeFilter.SHOW_TEXT);
    let node;
    while ((node = walker.nextNode())) {
      const i = node.nodeValue.indexOf(LIVE_MARK);
      if (i < 0) continue;
      node.nodeValue = node.nodeValue.slice(0, i) + node.nodeValue.slice(i + 1);
      const range = document.createRange();
      range.setStart(node, i);
      range.collapse(true);
      const sel = window.getSelection();
      sel.removeAllRanges(); sel.addRange(range);
      S.liveRange = range.cloneRange();
      return true;
    }
    const end = document.createRange();
    end.selectNodeContents(dom.wysiwyg); end.collapse(false);
    const sel = window.getSelection();
    sel.removeAllRanges(); sel.addRange(end);
    return false;
  }

  function commitLiveEdit() {
    if (!dom.wysiwyg || !dom.editor) return false;
    if (S.viewMode !== "edit") return syncFromLive();
    markLiveCaret();
    const mdWithMark = domToMarkdown(dom.wysiwyg);
    const hasMark = mdWithMark.indexOf(LIVE_MARK) >= 0;
    const md = mdWithMark.split(LIVE_MARK).join("");
    const html = renderLiveHtml(mdWithMark);
    S.liveRendering = true;
    dom.wysiwyg.innerHTML = html;
    S.liveRendering = false;
    if (hasMark) restoreLiveCaret();
    ensureLiveBlocks(dom.wysiwyg);
    dom.wysiwyg.classList.toggle("is-empty", !md.trim());
    dom.wysiwyg.dataset.empty = t("emptyBody");
    normalizeLinksIn(dom.wysiwyg, true);
    hydrateImagesIn(dom.wysiwyg, ++S.liveToken, () => S.liveToken);
    if (dom.editor.value !== md) { dom.editor.value = md; markDirty(); }
    if (S.outlineOpen && !S.hits) { renderTree(); renderTopbar(); }
    return true;
  }

  function insertLivePlainText(text) {
    if (!dom.wysiwyg) return;
    const sel = window.getSelection();
    const range = sel && sel.rangeCount && dom.wysiwyg.contains(sel.getRangeAt(0).startContainer) ? sel.getRangeAt(0) : null;
    const frag = document.createDocumentFragment();
    String(text == null ? "" : text).replace(/\r\n?/g, "\n").split("\n").forEach((line, i) => {
      if (i) frag.appendChild(document.createElement("br"));
      if (line) frag.appendChild(document.createTextNode(line));
    });
    const last = frag.lastChild;
    if (range) {
      range.deleteContents();
      range.insertNode(frag);
      if (last) { range.setStartAfter(last); range.collapse(true); sel.removeAllRanges(); sel.addRange(range); }
    } else {
      dom.wysiwyg.appendChild(frag);
      dom.wysiwyg.focus();
      const next = document.createRange();
      next.selectNodeContents(dom.wysiwyg); next.collapse(false);
      sel.removeAllRanges(); sel.addRange(next);
    }
    dom.wysiwyg.focus();
    commitLiveEdit();
  }

  function insertLiveMarkdown(markdown) {
    if (!dom.wysiwyg) return;
    const html = renderLiveHtml(markdown);
    const box = document.createElement("div");
    box.innerHTML = html;
    let nodes = Array.from(box.childNodes);
    // 单段落里的图片/行内内容拆出来，避免把 <p> 塞进正在编辑的段落后形成嵌套块
    if (nodes.length === 1 && nodes[0].nodeType === 1 && nodes[0].tagName === "P") nodes = Array.from(nodes[0].childNodes);
    const sel = window.getSelection();
    const range = sel && sel.rangeCount ? sel.getRangeAt(0) : null;
    if (!range || !dom.wysiwyg.contains(range.startContainer)) {
      nodes.forEach((n) => dom.wysiwyg.appendChild(n));
    } else {
      range.deleteContents();
      const frag = document.createDocumentFragment();
      nodes.forEach((n) => frag.appendChild(n));
      const last = frag.lastChild;
      range.insertNode(frag);
      if (last) { range.setStartAfter(last); range.collapse(true); sel.removeAllRanges(); sel.addRange(range); }
    }
    dom.wysiwyg.focus();
    commitLiveEdit();
  }

  function wrapLiveInline(tagName) {
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount) return;
    const range = sel.getRangeAt(0);
    if (range.collapsed) return;
    const wrap = document.createElement(tagName);
    try { range.surroundContents(wrap); }
    catch (e) { wrap.appendChild(range.extractContents()); range.insertNode(wrap); }
    const next = document.createRange();
    next.selectNodeContents(wrap);
    sel.removeAllRanges(); sel.addRange(next);
  }

  function toggleLiveTask() {
    const sel = window.getSelection();
    const at = sel && sel.anchorNode;
    const host = at ? (at.nodeType === 1 ? at : at.parentElement) : null;
    let li = host && host.closest ? host.closest("li") : null;
    if (!li) {
      try { document.execCommand("insertUnorderedList"); } catch (e) { /* ignore */ }
      const sel2 = window.getSelection(), at2 = sel2 && sel2.anchorNode;
      const host2 = at2 ? (at2.nodeType === 1 ? at2 : at2.parentElement) : null;
      li = host2 && host2.closest ? host2.closest("li") : null;
    }
    if (!li) return;
    const task = li.querySelector(":scope > .md-task");
    if (task) {
      const box = task.querySelector(".md-task-box");
      if (box) box.classList.toggle("is-done");
    } else {
      const span = document.createElement("span");
      span.className = "md-task";
      const box = document.createElement("span");
      box.className = "md-task-box";
      span.appendChild(box);
      Array.from(li.childNodes).forEach((child) => {
        if (child.nodeType === 1 && (child.tagName === "UL" || child.tagName === "OL")) return;
        span.appendChild(child);
      });
      li.insertBefore(span, li.firstChild);
      li.classList.add("md-task-item");
    }
  }

  function saveLiveRange() {
    if (S.viewMode !== "edit" || !dom.wysiwyg) return;
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount) return;
    const r = sel.getRangeAt(0);
    if (dom.wysiwyg.contains(r.startContainer)) S.liveRange = r.cloneRange();
  }

  function restoreLiveRange() {
    const r = S.liveRange;
    if (!r || !dom.wysiwyg || !dom.wysiwyg.contains(r.startContainer)) return false;
    const sel = window.getSelection();
    sel.removeAllRanges(); sel.addRange(r);
    return true;
  }

  async function applyLiveToolbar(action) {
    if (!dom.wysiwyg || !S.note.path) return;
    dom.wysiwyg.focus();
    restoreLiveRange();
    const exec = (cmd, value) => { try { return document.execCommand(cmd, false, value == null ? undefined : value); } catch (e) { return false; } };
    switch (action) {
      case "h1": exec("formatBlock", "<h1>"); break;
      case "h2": exec("formatBlock", "<h2>"); break;
      case "p": exec("formatBlock", "<p>"); break;
      case "bold": exec("bold"); break;
      case "italic": exec("italic"); break;
      case "code": wrapLiveInline("code"); break;
      case "codeblock": exec("formatBlock", "<pre>"); break;
      case "link": {
        const url = await askText(t("tbLink"), t("tbLink"), "https://");
        if (url) { dom.wysiwyg.focus(); restoreLiveRange(); exec("createLink", url); }
        break;
      }
      case "ul": exec("insertUnorderedList"); break;
      case "task": toggleLiveTask(); break;
      case "quote": exec("formatBlock", "<blockquote>"); break;
      case "hr": exec("insertHorizontalRule"); break;
      case "image": {
        const path = await askText(t("tbImage"), t("imagePathLabel"), "");
        if (path) { dom.wysiwyg.focus(); restoreLiveRange(); insertLiveMarkdown("![](" + path + ")"); }
        return;
      }
      default: return;
    }
    saveLiveRange();
    syncFromLive();
  }

  function onLiveKeydown(e) {
    const meta = e.metaKey || e.ctrlKey, key = String(e.key || "");
    if (meta && !e.shiftKey && (key === "s" || key === "S")) { e.preventDefault(); syncFromLive(); flushAllTabs(); return; }
    if (meta && !e.shiftKey && (key === "b" || key === "B")) { e.preventDefault(); try { document.execCommand("bold"); } catch (err) { /* ignore */ } syncFromLive(); return; }
    if (meta && !e.shiftKey && (key === "i" || key === "I")) { e.preventDefault(); try { document.execCommand("italic"); } catch (err) { /* ignore */ } syncFromLive(); }
  }

  function onLiveClick(e) {
    const box = e.target.closest && e.target.closest(".md-task-box");
    if (box) { e.preventDefault(); box.classList.toggle("is-done"); syncFromLive(); return; }
    const a = e.target.closest && e.target.closest("a");
    if (!a) return;
    e.preventDefault();
    if (!(e.metaKey || e.ctrlKey)) return;
    const note = a.getAttribute("data-note");
    if (note) {
      const clean = note.replace(/[#?].*$/, "");
      openNote(clean.charAt(0) === "/" ? clean.slice(1) : resolveRel(dirname(S.note.path), clean));
      return;
    }
    const external = a.getAttribute("data-external") || a.getAttribute("href") || "";
    const api = plugin();
    if (external && api && caps().openUrl && typeof api.openUrl === "function") {
      try { api.openUrl(external); } catch (err) { /* ignore */ }
    }
  }

  /* ── 刷新 ── */

  /* ── 笔记读写 ── */
  // S.note 始终指向当前激活的标签对象；S.tabs 保存所有打开的标签
  const blankNote = () => ({ path: "", name: "", modifiedAt: 0, dirty: false, content: "" });

  function rememberCursor() {
    if (!S.note.path || !dom.editor) return;
    S.cursor.set(S.note.path, { start: dom.editor.selectionStart, end: dom.editor.selectionEnd, scroll: dom.editor.scrollTop });
  }

  // 切走标签前把编辑器内容存回标签，后台标签靠它落盘
  function syncActiveTab() {
    if (!S.note.path || !dom.editor) return;
    S.note.content = dom.editor.value;
    rememberCursor();
  }

  function restoreCursor(path) {
    const pos = S.cursor.get(path);
    if (!pos) { dom.editor.scrollTop = 0; return; }
    try { dom.editor.setSelectionRange(pos.start, pos.end); } catch (e) { /* 内容变短时忽略 */ }
    dom.editor.scrollTop = pos.scroll || 0;
  }

  function activateTab(tab, opts) {
    S.note = tab;
    dom.editor.value = tab.content || "";
    S.currentDir = dirname(tab.path);
    hideBanner(); S.lastError = ""; setSaveState(tab.dirty ? "unsaved" : "saved");
    setTitleSafe(tab.name);
    expandAncestors(tab.path);
    rememberLast(tab.path);
    renderDocTitle(); renderTree(); renderPreview(); renderLive(); restoreCursor(tab.path); renderStatus();
    if (opts && opts.line) revealLine(opts.line);
  }

  async function switchTab(tab) {
    if (!tab || tab === S.note) return;
    await flushSave();
    syncActiveTab();
    activateTab(tab);
  }

  async function openNote(path, opts) {
    if (!path) return;
    if (path === S.note.path) { if (opts && opts.line) revealLine(opts.line); return; }
    await flushSave();
    syncActiveTab();
    const opened = S.tabs.find((tab) => tab.path === path);
    if (opened) { activateTab(opened, opts); return; }
    try {
      const data = await call("notes/read", { path });
      const tab = { path: data.path, name: data.name, modifiedAt: data.modifiedAt, dirty: false, content: data.content || "" };
      S.tabs.push(tab);
      activateTab(tab, opts);
    } catch (e) { if (e && e.code === "NOT_A_NOTE") toast(t("errors").NOT_A_NOTE, "error"); }
  }

  // 外部文件临时打开：内容直接进标签页，不写进笔记库（不落盘、不进树）。
  // 标签页打 ephemeral 标记，保存时要先落盘才知道路径。
  function openEphemeral(name, content) {
    const tempPath = "\u0000ext/" + name + ":" + Date.now();   // 不会与真实库路径冲突
    flushSave();
    syncActiveTab();
    const tab = {
      path: tempPath, name, modifiedAt: 0, dirty: false,
      content: String(content || ""), ephemeral: true, extName: name
    };
    S.tabs.push(tab);
    activateTab(tab, null);
    renderTree();
    return tab;
  }

  async function reloadCurrent(silent) {
    if (!S.note.path) return;
    try {
      const data = await call("notes/read", { path: S.note.path }, { silent: !!silent });
      S.note.modifiedAt = data.modifiedAt; S.note.name = data.name; S.note.dirty = false;
      S.note.content = data.content || "";
      dom.editor.value = S.note.content;
      hideBanner(); setSaveState("saved"); renderPreview(); renderLive();
    } catch (e) { if (!silent) reportError(errInfo(e)); }
  }

  // 保留本地修改：把磁盘 modifiedAt 当新基线，下一次写入即为覆盖
  async function keepMine() {
    const disk = await diskModifiedAt(S.note.path);
    if (disk != null) S.note.modifiedAt = disk;
    hideBanner();
    await saveNote(true);
  }

  function scheduleSave() {
    if (!S.autoSave) return;
    clearTimeout(S.saveTimer);
    S.saveTimer = setTimeout(() => { saveNote(false); }, 800);
  }
  const markDirty = () => { if (!S.note.path) return; S.note.dirty = true; setSaveState("unsaved"); scheduleSave(); };

  async function saveNote(force) {
    if (!S.note.path) return true;
    if (S.savingHandle) return S.savingHandle;
    if (!S.note.dirty && !force) return true;
    // 临时打开的外部文件不在库里，直接写会失败：先把它落成笔记，拿到真实路径再正常保存
    if (S.note.ephemeral) return commitEphemeral();
    const path = S.note.path, content = dom.editor.value, expected = S.note.modifiedAt;
    setSaveState("saving");
    S.savingHandle = (async () => {
      try {
        const res = await call("notes/write", { path, content, expectedModifiedAt: expected });
        if (S.note.path === path) {
          S.note.modifiedAt = res.modifiedAt;
          S.note.content = content;
          if (dom.editor.value === content) { S.note.dirty = false; setSaveState("saved"); }
          else { setSaveState("unsaved"); scheduleSave(); }
          setTitleSafe(S.note.name);
        }
        return true;
      } catch (e) {
        if (S.note.path === path) setSaveState("failed");
        if (e && e.code === "CONFLICT") showBanner("save");
        return false;
      } finally { S.savingHandle = null; }
    })();
    return S.savingHandle;
  }

  // 把"临时打开的外部文件"落成真笔记：导入到库里，标签页换成真实路径
  async function commitEphemeral() {
    const tab = S.note;
    if (!tab || !tab.ephemeral) return true;
    const content = dom.editor.value;
    setSaveState("saving");
    try {
      const bytes = new TextEncoder().encode(content);
      const res = await call("notes/importFile", {
        name: tab.extName || tab.name || "未命名.md",
        relativePath: tab.extName || tab.name || "未命名.md",
        targetDir: "",
        dataBase64: bytesToBase64(bytes)
      }, { timeoutMs: T_LONG });
      tab.path = res.path;
      tab.name = res.name || tab.name;
      tab.modifiedAt = res.modifiedAt || 0;
      tab.content = content;
      tab.dirty = false;
      tab.ephemeral = false;
      delete tab.extName;
      setSaveState("saved");
      await refreshTree();
      toast(t("importDone", { n: 1 }), "ok");
      return true;
    } catch (e) {
      setSaveState("failed");
      reportError(errInfo(e));
      return false;
    }
  }

  async function flushSave() {
    clearTimeout(S.saveTimer);
    S.saveTimer = null;
    if (S.savingHandle) await S.savingHandle;
    if (S.note.dirty) await saveNote(true);
  }

  // 切换连接 / 关闭标签前把所有脏标签落盘（后台标签用切走时缓存的内容）
  async function flushAllTabs() {
    clearTimeout(S.saveTimer);
    S.saveTimer = null;
    if (S.savingHandle) await S.savingHandle;
    const active = S.note;
    // 临时打开的外部文件不在这里落盘：切标签/关标签不该把"只是看看"的文件悄悄写进库。
    // 真要留下，走显式保存（Ctrl+S / 自动保存）→ saveNote 里的 commitEphemeral 分支。
    if (active && active.dirty && !active.ephemeral) await saveNote(true);
    for (const tab of S.tabs) {
      if (tab === active || !tab.dirty || !tab.path || tab.ephemeral) continue;
      try {
        const res = await call("notes/write", { path: tab.path, content: tab.content, expectedModifiedAt: tab.modifiedAt });
        tab.modifiedAt = res.modifiedAt;
        tab.dirty = false;
      } catch (e) { /* 保留脏状态，下次再试 */ }
    }
    renderTabs();
  }

  function clearEditor() {
    S.note = blankNote();
    dom.editor.value = ""; dom.preview.textContent = ""; if (dom.wysiwyg) dom.wysiwyg.textContent = ""; S.lastError = "";
    hideBanner(); setSaveState("saved"); setTitleSafe(null); renderDocTitle(); renderTree(); renderStatus();
  }

  // 移除若干标签；若激活标签被移除则切到相邻标签，没有则清空编辑器
  function removeTabs(list) {
    const set = new Set(list);
    if (!set.size) return;
    const activeIdx = S.tabs.indexOf(S.note);
    S.tabs = S.tabs.filter((tab) => !set.has(tab));
    list.forEach((tab) => S.cursor.delete(tab.path));
    if (set.has(S.note)) {
      const next = S.tabs[Math.min(activeIdx, S.tabs.length - 1)];
      if (next) activateTab(next); else clearEditor();
    } else renderTabs();
  }

  function closeNote() { removeTabs([S.note]); }

  async function closeTab(tab) {
    if (!tab) return;
    await flushAllTabs();
    removeTabs([tab]);
  }

  function closeAllTabs() {
    S.tabs = [];
    S.cursor.clear();
    clearEditor();
  }

  function setTitleSafe(title) {
    const api = plugin();
    if (!api || typeof api.setTitle !== "function") return;
    try { api.setTitle(title || null); } catch (e) { /* 标题失败不影响编辑 */ }
  }

  function revealLine(lineNo) {
    const lines = dom.editor.value.split("\n");
    const n = Math.max(1, Math.min(lineNo || 1, lines.length));
    let pos = 0;
    for (let i = 0; i < n - 1; i++) pos += lines[i].length + 1;
    dom.editor.focus();
    try { dom.editor.setSelectionRange(pos, pos + (lines[n - 1] || "").length); } catch (e) { /* ignore */ }
    dom.editor.scrollTop = Math.max(0, (n - 3) * (parseFloat(getComputedStyle(dom.editor).lineHeight) || 20));
    if (S.viewMode === "edit") setViewMode("split");
  }

  /* ── 编辑器操作 ── */
  function insertText(text, replStart, replEnd, selStart, selEnd) {
    const ta = dom.editor;
    const s = replStart == null ? ta.selectionStart : replStart, e = replEnd == null ? ta.selectionEnd : replEnd;
    if (typeof ta.setRangeText === "function") ta.setRangeText(text, s, e, "end");
    else ta.value = ta.value.slice(0, s) + text + ta.value.slice(e);
    if (selStart != null) { try { ta.setSelectionRange(selStart, selEnd == null ? selStart : selEnd); } catch (err) { /* ignore */ } }
    ta.focus();
    markDirty(); schedulePreview(); renderStatus();
  }

  function wrapSel(before, after, placeholder) {
    const ta = dom.editor, s = ta.selectionStart, e = ta.selectionEnd;
    const sel = ta.value.slice(s, e) || placeholder || "";
    insertText(before + sel + after, s, e, s + before.length, s + before.length + sel.length);
  }

  function transformLines(fn) {
    const ta = dom.editor;
    const start = ta.value.lastIndexOf("\n", ta.selectionStart - 1) + 1;
    let end = ta.value.indexOf("\n", ta.selectionEnd);
    if (end < 0) end = ta.value.length;
    const out = ta.value.slice(start, end).split("\n").map(fn).join("\n");
    insertText(out, start, end, start, start + out.length);
  }

  const TOOLBAR = {
    h1: () => transformLines((l) => "# " + l.replace(/^#{1,6}\s+/, "")),
    h2: () => transformLines((l) => "## " + l.replace(/^#{1,6}\s+/, "")),
    p: () => transformLines((l) => l.replace(/^#{1,6}\s+/, "")),
    bold: () => wrapSel("**", "**", "bold"), italic: () => wrapSel("*", "*", "italic"),
    code: () => wrapSel("`", "`", "code"), codeblock: () => wrapSel("```\n", "\n```", "code"),
    link: () => wrapSel("[", "](https://)", "text"), ul: () => transformLines((l) => "- " + l),
    task: () => transformLines((l) => "- [ ] " + l), quote: () => transformLines((l) => "> " + l),
    hr: () => insertText("\n\n---\n\n"),
    image: async () => { const p = await askText(t("tbImage"), t("imagePathLabel"), ""); if (p) insertText("![](" + p + ")"); }
  };

  /* ── 新建 / 重命名 / 删除 ── */
  // 新建 / 重命名都在树上原地改：beginTreeEdit 插入（新建）或激活（重命名）一条输入行，
  // commit 回调拿到用户敲的名字再去走 RPC。取消（Esc / 空名）直接收起输入行，不落盘。
  function beginTreeEdit(opts) {
    const { mode, kind, dir = "", path = null, initial = "" } = opts;
    S.inlineEdit = { mode, kind, dir, path, initial, commit: opts.commit };
    if (mode === "new" && kind === "dir" && dir) S.collapsed.delete(dir);   // 要插进去的目录得是展开的
    if (mode === "rename" && kind === "dir" && path) S.collapsed.delete(path);
    if (S.hits) S.hits = null;
    if (S.outlineOpen) {
      S.outlineOpen = false;
      if (dom.btnOutline) dom.btnOutline.setAttribute("aria-pressed", "false");
    }
    renderTree();
    const input = dom.tree.querySelector(".tree-inline-input");
    if (input) { input.focus(); input.select(); }
  }

  async function actionNewNote(dir) {
    const target = dir == null ? S.currentDir : dir;
    beginTreeEdit({
      mode: "new", kind: "file", dir: target, initial: "",
      commit: async (name) => {
        await flushSave();
        try {
          const res = await call("notes/create", { dir: target, title: name || undefined });
          await refreshTree(); await openNote(res.path);
          dom.editor.focus();
        } catch (e) { /* 已提示 */ }
      }
    });
  }

  async function actionNewFolder(dir) {
    const target = dir == null ? S.currentDir : dir;
    beginTreeEdit({
      mode: "new", kind: "dir", dir: target, initial: "",
      commit: async (name) => {
        if (!name) return;
        try {
          await call("notes/mkdir", { dir: target, name });
          await refreshTree();
        } catch (e) { /* 已提示 */ }
      }
    });
  }

  async function actionRename(node) {
    beginTreeEdit({
      mode: "rename", kind: node.kind === "dir" ? "dir" : "file", dir: dirname(node.path), path: node.path, initial: node.name,
      commit: async (next) => {
        if (!next || next === node.name) { renderTree(); return; }
        await flushAllTabs();
        try {
          const res = await call("notes/rename", { path: node.path, newName: next });
          const tab = S.tabs.find((tb) => tb.path === node.path);
          await refreshTree();
          if (!tab) return;
          const oldPath = tab.path;
          tab.path = res.path; tab.name = res.name || next;
          const cursor = S.cursor.get(oldPath);
          if (cursor) { S.cursor.delete(oldPath); S.cursor.set(res.path, cursor); }
          if (tab === S.note) {
            setTitleSafe(tab.name); rememberLast(tab.path); renderDocTitle(); renderStatus();
          } else renderTabs();
        } catch (e) { /* 已提示 */ }
      }
    });
  }

  async function actionDelete(node) {
    const isDir = node.kind === "dir";
    const r = await askConfirm(t("deleteTitle"),
      isDir ? t("deleteDirBody", { name: node.name }) : t("deleteNoteBody", { name: node.name }),
      { checkbox: { label: t("deletePermanent") }, danger: true });
    if (!r) return;
    try {
      const res = await call("notes/delete", { path: node.path, permanent: !!r.checked });
      const affected = S.tabs.filter((tab) => tab.path === node.path || tab.path.indexOf(node.path + "/") === 0);
      removeTabs(affected);
      await refreshTree();
      if (res.trashedTo) toast(".trash → " + res.trashedTo, "ok");
    } catch (e) { /* 已提示 */ }
  }

  /* ── 导出 / 存盘 ── */
  async function actionExport() {
    if (!S.note.path) return toast(t("noNote"), "error");
    try {
      const res = await call("notes/exportNote", { path: S.note.path }, { timeoutMs: T_LONG });
      const name = res.name || S.note.name || "note.md";
      await saveBytesToDisk(name, base64ToBytes(res.dataBase64), res.contentType || "text/markdown; charset=utf-8");
      toast(t("exportDone", { name }), "ok");
    } catch (e) { /* 已提示 */ }
  }

  async function saveBytesToDisk(name, bytes, contentType) {
    const api = ft();
    if (api && canFT("beginSave")) {
      const target = await api.beginSave({ name, contentType, size: bytes.length });
      if (!target) return false;
      const chunk = target.chunkBytes || 1048576;
      for (let off = 0; off < bytes.length; off += chunk) await api.write(target.handleId, off, bytes.subarray(off, Math.min(off + chunk, bytes.length)));
      await api.finish(target.handleId);
      return true;
    }
    downloadBlob(name, bytes, contentType);
    return true;
  }

  function downloadBlob(name, bytes, contentType) {
    const url = URL.createObjectURL(new Blob([bytes], { type: contentType || "application/octet-stream" }));
    const a = el("a", { href: url, download: name });
    document.body.appendChild(a);
    a.click();
    a.remove();
    // 立刻 revoke 会被某些 WebView 当成取消下载，延后释放
    setTimeout(() => URL.revokeObjectURL(url), 4000);
  }

  /* ── 文件读取：句柄 / File 两条路径 ── */
  async function readHandleBytes(handleId) {
    const chunks = [];
    let offset = 0;
    for (;;) {
      const r = await ft().read(handleId, offset, 262144);
      const bytes = base64ToBytes(r && r.dataBase64);
      if (bytes.length) chunks.push(bytes);
      offset += (r && r.length) || bytes.length;
      if (!r || r.eof || !bytes.length) break;
    }
    return concatBytes(chunks);
  }

  const fileBytes = async (file) => new Uint8Array(await file.arrayBuffer());
  const isMarkdownName = (name) => /\.(md|markdown)$/i.test(name || "");
  const isImageName = (name, ct) => (ct && /^image\//i.test(ct)) || /\.(png|jpe?g|gif|webp|svg|bmp|avif)$/i.test(name || "");

  function pickFilesViaInput(input) {
    return new Promise((resolve) => {
      input.value = "";
      const once = () => { input.removeEventListener("change", once); resolve(Array.from(input.files || [])); };
      input.addEventListener("change", once);
      input.click();
    });
  }

  async function pickHandles(multiple, accept) {
    const api = ft();
    if (!api || !canFT("pick")) return null;
    const picked = await api.pick({ multiple: !!multiple, accept: accept || undefined });
    return Array.isArray(picked) ? picked : (picked && picked.files) || [];
  }
  async function cancelHandle(handleId) {
    if (handleId && ft() && typeof ft().cancel === "function") { try { await ft().cancel(handleId); } catch (e) { /* ignore */ } }
  }

  /* ── 导入 ── */
  async function importItems(items, targetDir) {
    if (!items.length) return;
    const dir = String(targetDir || "");
    const prog = showProgress(t("importing"), null), opened = [];
    let imported = 0, skipped = 0;
    try {
      for (let i = 0; i < items.length; i++) {
        if (prog.cancelled) break;
        prog.set(Math.round((i / items.length) * 100), i + 1 + " / " + items.length);
        const it = items[i];
        if (it.bytes.length > MAX_UPLOAD) { skipped++; continue; }
        try {
          // targetDir 非空时导入到那个目录下（后端 joinRel 拼相对路径）
          const res = await call("notes/importFile", {
            name: it.name, relativePath: it.relativePath || "", targetDir: dir, dataBase64: bytesToBase64(it.bytes)
          }, { timeoutMs: T_LONG });
          imported++;
          if (isMarkdownName(res.path)) opened.push(res.path);
        } catch (e) { skipped++; }
      }
    } finally { prog.close(); }
    await refreshTree();
    if (imported) toast(t("importDone", { n: imported }), "ok");
    if (skipped) toast(t("importSkipped", { n: skipped }), "error");
    if (opened.length) await openNote(opened[0]);
  }

  async function actionImportMd() {
    try {
      const handles = await pickHandles(true, ".md,.markdown");
      if (handles === null) {
        const items = [];
        for (const f of await pickFilesViaInput(dom.fileInput)) {
          if (isMarkdownName(f.name)) items.push({ name: f.name, relativePath: f.webkitRelativePath || "", bytes: await fileBytes(f) });
        }
        return importItems(items);
      }
      if (!handles.length) return;
      const prog = showProgress(t("importing"), null), items = [];
      try {
        for (let i = 0; i < handles.length; i++) {
          const h = handles[i];
          if (!isMarkdownName(h.name)) continue;
          prog.set(Math.round((i / handles.length) * 100), h.name);
          items.push({ name: h.name, relativePath: h.relativePath || "", bytes: await readHandleBytes(h.handleId) });
          await cancelHandle(h.handleId);
        }
      } finally { prog.close(); }
      await importItems(items);
    } catch (e) { reportError(errInfo(e)); }
  }

  async function actionImportFolder() {
    const r = await showDialog({
      title: t("importFolderTitle"), message: t("importFolderHint"), input: { label: t("importFolderLabel"), value: "" }
    });
    if (!r.ok || !r.value) return;
    try {
      const res = await call("notes/importFolder", { sourcePath: r.value }, { timeoutMs: T_LONG });
      await refreshTree();
      toast(t("importDone", { n: res.imported || 0 }), "ok");
    } catch (e) { /* 已提示 */ }
  }

  /* ── 备份 ── */
  async function actionBackup() {
    let handle = null, prog = null, target = null, cancelled = false;
    const api = ft();
    try {
      const begin = await call("notes/backupBegin", { includeTrash: false }, { timeoutMs: T_LONG });
      handle = begin.handle;
      const total = begin.size || 0;
      prog = showProgress(t("backupRunning"), () => { cancelled = true; });
      if (api && canFT("beginSave")) target = await api.beginSave({ name: begin.name, contentType: "application/zip", size: total });
      const chunks = [];
      let offset = 0;
      for (let guard = 0; guard < 100000; guard++) {
        if (cancelled) break;
        const r = await call("notes/backupRead", { handle, offset, length: 1048576 }, { timeoutMs: T_LONG });
        const bytes = base64ToBytes(r.dataBase64);
        if (target) { if (bytes.length) await api.write(target.handleId, offset, bytes); } else if (bytes.length) chunks.push(bytes);
        offset += bytes.length;
        prog.set(total ? Math.min(100, Math.round((offset / total) * 100)) : null, fmtBytes(offset) + " / " + fmtBytes(total));
        if (r.eof || !bytes.length) break;
      }
      // 成功或取消都要清掉后端临时 zip
      await call("notes/backupEnd", { handle }, { silent: true });
      handle = null;
      prog.close(); prog = null;
      if (cancelled) {
        if (target) await api.cancel(target.handleId);
        return toast(t("cancelled"), "error");
      }
      if (target) await api.finish(target.handleId);
      else if (chunks.length) downloadBlob(begin.name, concatBytes(chunks), "application/zip");
      else return;
      toast(t("backupDone", { name: begin.name }), "ok");
    } catch (e) {
      if (prog) prog.close();
      if (handle) await call("notes/backupEnd", { handle }, { silent: true }).catch(() => {});
      reportError(errInfo(e));
    }
  }

  /* ── 恢复 ── */
  async function actionRestore() {
    try {
      let bytes = null, name = "backup.zip";
      const handles = await pickHandles(false, ".zip,application/zip");
      if (handles === null) {
        const files = await pickFilesViaInput(dom.zipInput);
        if (!files.length) return;
        name = files[0].name; bytes = await fileBytes(files[0]);
      } else {
        if (!handles.length) return;
        name = handles[0].name || name;
        bytes = await readHandleBytes(handles[0].handleId);
        await cancelHandle(handles[0].handleId);
      }
      if (!bytes || !bytes.length) return;
      const choice = await askConfirm(t("restoreTitle"), t("restoreBody"), { checkbox: { label: t("overwriteLabel"), checked: false } });
      if (!choice) return;
      const begin = await call("notes/restoreBegin", {}, { timeoutMs: T_LONG });
      const handle = begin.handle, prog = showProgress(t("restoreRunning"), null);
      try {
        for (let off = 0; off < bytes.length; off += 1048576) {
          if (prog.cancelled) break;
          const part = bytes.subarray(off, Math.min(off + 1048576, bytes.length));
          await call("notes/restoreChunk", { handle, dataBase64: bytesToBase64(part) }, { timeoutMs: T_LONG });
          prog.set(Math.round(((off + part.length) / bytes.length) * 100), name);
        }
        if (prog.cancelled) {
          prog.close();
          await call("notes/restoreAbort", { handle }, { silent: true });
          return toast(t("cancelled"), "error");
        }
        const res = await call("notes/restoreCommit", { handle, overwrite: !!choice.checked }, { timeoutMs: T_LONG });
        prog.close();
        toast(t("restoreDone", { restored: res.restored || 0, skipped: res.skipped || 0 }), "ok");
        await refreshAll();
      } catch (e) {
        prog.close();
        await call("notes/restoreAbort", { handle }, { silent: true }).catch(() => {});
        throw e;
      }
    } catch (e) { reportError(errInfo(e)); }
  }

  /* ── 文件浏览器 ── */
  // 直接走 sidecar 的 filesystem/* 协议（见 dev/SPEC.md §6），不再依赖宿主的
  // dbxPlugin.openFilesystem——调试宿主没实现那个入口，以前点开只会弹「不支持」。
  // 协议本身和宿主文件管理器是同一条 RPC 通道，所以任何宿主里都能用。
  const FS_PROVIDER = "miko.md.notes.fs";
  let fsBrowseDir = "";      // 当前浏览的库内相对目录（"" = 根）
  let fsHistory = [];        // 返回键的历史栈：每项是离开前的目录
  let fsSort = "name";       // name | time | size
  let fsClipboard = null;    // { mode: "copy"|"cut", dir, name, kind }
  let fsEntries = [];        // 当前目录排好序的条目，供 fsUniqueName 查重
  let fsEditingName = null;  // 正在内联重命名的条目名（替换那一行的名字为输入框）
  let fsInserting = false;   // 正在新建文件夹（列表顶部插一条输入行）

  const fsEntryURI = (rel) => "mdnotes://vault/" + encodeURI(rel);
  const fsJoinDir = (dir, name) => (dir ? dir + "/" : "") + name;
  const fsParentDir = (rel) => { const i = rel.lastIndexOf("/"); return i < 0 ? "" : rel.slice(0, i); };

  async function fsListDir(rel) {
    const res = await call("filesystem/list", { providerId: FS_PROVIDER, uri: fsEntryURI(rel) });
    return res.entries || [];
  }

  function fsFormatSize(bytes) {
    const n = Number(bytes || 0);
    if (n < 1024) return n + " B";
    if (n < 1048576) return (n / 1024).toFixed(1) + " KB";
    return (n / 1048576).toFixed(1) + " MB";
  }
  function fsFormatTime(ms) {
    const n = Number(ms || 0);
    if (!n) return "";
    try { return new Date(n).toLocaleString(); } catch (e) { return ""; }
  }

  // 碰到同名目标时自动加序号：a.md → a(2).md。查重针对当前浏览目录 fsEntries（粘贴目标
  // 就是它），纯装饰不覆盖已有文件；超出一百个重名就退化成 (copy) 后缀。
  function fsUniqueName(name) {
    const dot = name.lastIndexOf(".");
    const stem = dot > 0 ? name.slice(0, dot) : name;
    const ext = dot > 0 ? name.slice(dot) : "";
    for (let i = 2; i < 1000; i++) {
      if (!fsEntries.some((e) => e.name === stem + "(" + i + ")" + ext)) return stem + "(" + i + ")" + ext;
    }
    return stem + "(copy)" + ext;
  }

  function closeFsBrowser() {
    dom.modalRoot.hidden = true;
    dom.modalRoot.textContent = "";
    fsClipboard = null;
    fsEditingName = null;
    fsInserting = false;
    document.removeEventListener("keydown", fsBrowseKeys, true);
  }

  function fsBrowseKeys(e) {
    // 这个监听器挂在 document 捕获阶段，会早于内联输入框自己的 keydown 处理。
    // 输入框里按 Esc 只是「取消这次重命名/新建」，不该把整个文件浏览器关掉；
    // 同理在输入框里按 Backspace 是删字符，不该当成「返回上级」。交给输入框自己处理。
    const target = e.target;
    const inInlineInput = target && target.classList && target.classList.contains("fs-inline-input");
    if (inInlineInput) return;
    if (e.key === "Escape") { e.stopPropagation(); if (dom.menuRoot.hidden === false) hideMenu(); else closeFsBrowser(); }
    else if ((e.key === "Backspace") && dom.modalRoot.hidden === false) { e.preventDefault(); fsGoUp(); }
  }

  async function fsGoUp() {
    if (!fsBrowseDir) return;
    fsHistory.push(fsBrowseDir);
    fsBrowseDir = fsParentDir(fsBrowseDir);
    await renderFsBrowser();
  }

  async function fsGoBack() {
    if (!fsHistory.length) return;
    fsBrowseDir = fsHistory.pop();
    await renderFsBrowser();
  }

  function fsSortEntries(entries) {
    const dirFirst = (a, b) => ((a.kind === "directory" ? 0 : 1) - (b.kind === "directory" ? 0 : 1));
    const loc = S.locale === "zh" ? "zh" : "en";
    entries.sort((a, b) => {
      const d = dirFirst(a, b);
      if (d) return d;
      if (fsSort === "time") return (Number(b.modifiedAt || 0)) - (Number(a.modifiedAt || 0));
      if (fsSort === "size") return (Number(b.size || 0)) - (Number(a.size || 0));
      return String(a.name || "").localeCompare(String(b.name || ""), loc);
    });
    return entries;
  }

  function fsSortLabel() {
    return fsSort === "time" ? t("fsSortTime") : fsSort === "size" ? t("fsSortSize") : t("fsSortName");
  }

  // 说明：协议条目只带 modifiedAt（见 fsEntry），没有创建时间字段（Go 的 FileInfo 不暴露），
  // 所以「按时间」就是按修改时间排；再加一个按大小，覆盖「创建时间」的常见意图。

  function openFsSortMenu(anchor) {
    const r = anchor.getBoundingClientRect();
    const item = (key, label) => ({
      label: (fsSort === key ? "● " : "○ ") + label,
      action: async () => { fsSort = key; await renderFsBrowser(); }
    });
    showMenu(r.left, r.bottom + 4, [
      item("name", t("fsSortName")),
      item("time", t("fsSortTime")),
      item("size", t("fsSortSize"))
    ], anchor);
  }

  async function renderFsBrowser() {
    const d = lang();
    const list = dom.modalRoot.querySelector(".fs-list");
    const crumb = dom.modalRoot.querySelector(".fs-crumb");
    const backBtn = dom.modalRoot.querySelector("[data-fs='back']");
    const upBtn = dom.modalRoot.querySelector("[data-fs='up']");
    const sortBtn = dom.modalRoot.querySelector("[data-fs='sort']");
    const pasteBtn = dom.modalRoot.querySelector("[data-fs='paste']");
    if (!list || !crumb) return;
    list.textContent = "";
    crumb.textContent = "";
    crumb.appendChild(el("div", { class: "fs-crumb-path", text: "/" + (fsBrowseDir || "") }));
    if (backBtn) backBtn.disabled = !fsHistory.length;
    if (upBtn) upBtn.disabled = !fsBrowseDir;
    if (sortBtn) sortBtn.title = d.fsSort + "：" + fsSortLabel();
    if (pasteBtn) pasteBtn.disabled = !fsClipboard;
    const loading = el("div", { class: "fs-empty", text: "…" });
    list.appendChild(loading);
    let entries;
    try { entries = await fsListDir(fsBrowseDir); }
    catch (e) {
      list.textContent = "";
      list.appendChild(el("div", { class: "fs-empty is-error", text: (e && e.message) || t("errors").UNKNOWN }));
      return;
    }
    fsEntries = fsSortEntries(entries);
    list.textContent = "";
    // 新建文件夹：在列表顶部插一条输入行，Enter 落盘 / Esc 取消
    if (fsInserting) list.insertBefore(fsNewRow(), list.firstChild);
    if (!fsEntries.length) {
      if (!fsInserting) list.appendChild(el("div", { class: "fs-empty", text: d.fsEmpty }));
      return;
    }
    fsEntries.forEach((entry) => list.appendChild(fsRenderRow(entry)));
  }

  // 新建文件夹的输入行：不落盘，取消即消失
  function fsNewRow() {
    const row = el("div", { class: "fs-row is-dir is-editing" });
    row.appendChild(el("span", { class: "fs-ico", text: "▸" }));
    row.appendChild(fsInlineInput("", async (name) => {
      try {
        await call("filesystem/createDirectory", { providerId: FS_PROVIDER, uri: fsEntryURI(fsJoinDir(fsBrowseDir, name)) });
        toast(t("ok"), "ok");
      } catch (e) { /* call 已提示 */ }
      await renderFsBrowser();
    }));
    return row;
  }

  function fsInsertNewRow() {
    fsInserting = true;
    renderFsBrowser().then(() => {
      const input = dom.modalRoot.querySelector(".fs-inline-input");
      if (input) { input.focus(); input.select(); }
    });
  }

  // 文件浏览器内联输入：Enter 提交 / Esc 取消 / 失焦提交，跟树上的行为一致。
  function fsInlineInput(initial, commit, cancel) {
    const input = el("input", { class: "fs-inline-input", type: "text", value: initial, spellcheck: "false" });
    input.setAttribute("aria-label", t("renameLabel"));
    let settled = false;
    const finish = async (save) => {
      if (settled) return;
      settled = true;
      const value = input.value.trim();
      fsEditingName = null;
      if (save && value && value !== initial) await commit(value);
      else { if (cancel) cancel(); renderFsBrowser(); }
    };
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") { e.preventDefault(); e.stopPropagation(); finish(true); }
      else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); finish(false); }
    });
    input.addEventListener("blur", () => finish(true));
    input.addEventListener("click", (e) => e.stopPropagation());
    input.addEventListener("contextmenu", (e) => e.stopPropagation());
    return input;
  }

  function fsRenderRow(entry) {
    const isDir = entry.kind === "directory";
    const rel = entry.uri ? decodeURIComponent(String(entry.uri).replace(/^mdnotes:\/\/vault\//, "")) : fsJoinDir(fsBrowseDir, entry.name || "");
    const row = el("div", { class: "fs-row" + (isDir ? " is-dir" : "") });
    row.appendChild(el("span", { class: "fs-ico", text: isDir ? "▸" : "·" }));
    if (fsEditingName != null && entry.name === fsEditingName) {
      row.classList.add("is-editing");
      row.appendChild(fsInlineInput(entry.name, async (next) => {
        try {
          await call("filesystem/rename", {
            providerId: FS_PROVIDER,
            sourceUri: fsEntryURI(rel),
            targetUri: fsEntryURI(fsJoinDir(fsParentDir(rel), next))
          });
          toast(t("fsRenamed"), "ok");
        } catch (e) { /* call 已提示 */ }
        await renderFsBrowser();
      }));
    } else {
      row.appendChild(el("span", { class: "fs-name", text: entry.name || "" }));
    }
    row.appendChild(el("span", { class: "fs-meta", text: isDir ? "" : fsFormatSize(entry.size) }));
    row.appendChild(el("span", { class: "fs-meta", text: fsFormatTime(entry.modifiedAt) }));
    // 先把落点算成字符串闭包住：点击后 renderFsBrowser() 会把整份列表重建，
    // 到时候再读 this/entry 的 DOM 引用就是已脱挂的旧行了。
    const targetDir = isDir ? rel.replace(/\/$/, "") : null;
    row.addEventListener("click", () => {
      if (isDir) {
        fsHistory.push(fsBrowseDir);
        fsBrowseDir = targetDir;
        fsInserting = false;
        fsEditingName = null;
        renderFsBrowser();
      } else if (isMarkdownName(entry.name || "")) {
        closeFsBrowser();
        openNote(rel);
      }
    });
    row.addEventListener("contextmenu", (e) => {
      e.preventDefault(); e.stopPropagation();
      fsRowMenu(e.clientX, e.clientY, { name: entry.name || "", kind: isDir ? "directory" : "file", rel });
    });
    return row;
  }

  // 单条目右键菜单：重命名 / 复制 / 剪切 / 删除
  function fsRowMenu(x, y, ent) {
    const items = [];
    if (ent.kind === "file" && isMarkdownName(ent.name)) {
      items.push({ label: t("menuOpen"), icon: "openExternal", action: () => { closeFsBrowser(); openNote(ent.rel); } });
    }
    items.push({ label: t("fsRename"), icon: "pencil", action: () => fsRenameEntry(ent) });
    items.push({ sep: true });
    items.push({ label: t("fsCopy"), icon: "copy", action: () => fsCopyEntry(ent) });
    items.push({ label: t("fsCut"), icon: "cut", action: () => fsCutEntry(ent) });
    items.push({ sep: true });
    items.push({ label: t("fsDelete"), icon: "trash", danger: true, action: () => fsDeleteEntry(ent) });
    showMenu(x, y, items, null);
  }

  // 空白处 / 目录上的右键菜单：粘贴 / 新建文件夹 / 刷新 / 排序
  function fsBlankMenu(x, y) {
    const items = [];
    if (fsClipboard) items.push({ label: t("fsPasteHere"), icon: "paste", action: () => fsPasteInto(fsBrowseDir) });
    items.push({ label: t("fsNewDir"), icon: "folderAdd", action: fsNewDirPrompt });
    items.push({ label: t("fsSortName"), icon: "sort", action: () => { fsSort = "name"; renderFsBrowser(); } });
    items.push({ label: t("fsRefresh"), icon: "refresh", action: () => renderFsBrowser() });
    showMenu(x, y, items, null);
  }

  // 新建文件夹也在列表里原地改：插一条输入行，Enter 落盘 / Esc 取消。
  function fsNewDirPrompt() {
    fsEditingName = null;
    fsInsertNewRow();
  }

  async function fsRenameEntry(ent) {
    fsEditingName = ent.name;
    await renderFsBrowser();
    const input = dom.modalRoot.querySelector(".fs-inline-input");
    if (input) { input.focus(); input.select(); }
  }

  async function fsCopyEntry(ent) {
    if (ent.kind === "directory") { toast(t("fsDirCopiedSkip"), "error"); return; }
    fsClipboard = { mode: "copy", dir: fsBrowseDir, name: ent.name, kind: ent.kind };
    renderFsBrowser();
    toast(t("fsCopied"), "ok");
  }

  async function fsCutEntry(ent) {
    fsClipboard = { mode: "cut", dir: fsBrowseDir, name: ent.name, kind: ent.kind, rel: ent.rel };
    renderFsBrowser();
    toast(t("fsCutDone"), "ok");
  }

  async function fsDeleteEntry(ent) {
    const r = await askConfirm(t("deleteTitle"), t("fsDeleteBody", { name: ent.name }), { danger: true });
    if (!r) return;
    try {
      await call("filesystem/delete", {
        providerId: FS_PROVIDER, uri: fsEntryURI(ent.rel),
        recursive: ent.kind === "directory"
      });
      toast(t("fsDeleted"), "ok");
      await renderFsBrowser();
    } catch (e) { /* call 已提示 */ }
  }

  // 粘贴到 targetDir：copy 走 read+write（限 4 MiB 内联），cut 走 rename（支持目录整体移动）
  async function fsPasteInto(targetDir) {
    const clip = fsClipboard;
    if (!clip) return;
    let destName = clip.name;
    if (clip.mode === "copy") {
      try {
        const src = await call("filesystem/read", {
          providerId: FS_PROVIDER, uri: fsEntryURI(fsJoinDir(clip.dir, clip.name)), maxBytes: 4 * 1024 * 1024
        });
        let dataBase64 = src.dataBase64 || "";
        try {
          await call("filesystem/write", {
            providerId: FS_PROVIDER, uri: fsEntryURI(fsJoinDir(targetDir, destName)),
            dataBase64, create: true, overwrite: false
          });
        } catch (e) {
          if (e && e.code === "ALREADY_EXISTS") {
            destName = fsUniqueName(destName);
            await call("filesystem/write", {
              providerId: FS_PROVIDER, uri: fsEntryURI(fsJoinDir(targetDir, destName)),
              dataBase64, create: true, overwrite: false
            });
          } else throw e;
        }
        toast(t("fsPasted"), "ok");
      } catch (e) { /* call 已提示（含文件过大） */ }
    } else {
      // cut：目标就是当前目录且同名 → 没动作
      if (clip.dir === targetDir) { fsClipboard = null; renderFsBrowser(); return; }
      const target = fsJoinDir(targetDir, destName);
      try {
        await call("filesystem/rename", {
          providerId: FS_PROVIDER,
          sourceUri: fsEntryURI(clip.rel),
          targetUri: fsEntryURI(target)
        });
        toast(t("fsMoved"), "ok");
      } catch (e) {
        if (e && e.code === "ALREADY_EXISTS") {
          destName = fsUniqueName(destName);
          try {
            await call("filesystem/rename", {
              providerId: FS_PROVIDER,
              sourceUri: fsEntryURI(clip.rel),
              targetUri: fsEntryURI(fsJoinDir(targetDir, destName))
            });
            toast(t("fsMoved"), "ok");
          } catch (e2) { /* call 已提示 */ }
        }
      }
      fsClipboard = null;
    }
    await renderFsBrowser();
  }

  async function actionOpenFs() {
    if (!plugin()) return toast(t("errors").UNSUPPORTED, "error");
    fsBrowseDir = "";
    fsHistory = [];
    fsClipboard = null;
    const d = lang();
    const card = el("div", { class: "modal-card fs-card", role: "dialog", "aria-modal": "true" });
    const head = el("div", { class: "fs-head" });
    const title = el("h2", { class: "modal-title", text: t("openFs") });
    const crumb = el("div", { class: "fs-crumb" });
    head.appendChild(title);
    head.appendChild(crumb);
    const toolbar = el("div", { class: "fs-toolbar", role: "toolbar" });
    const mkBtn = (key, icon, label) => {
      const b = el("button", { class: "fs-act", type: "button", dataset: { fs: key }, "aria-label": label });
      b.title = label;
      const svg = svgIcon(icon, "fs-act-ico");
      if (svg) b.appendChild(svg);
      return b;
    };
    const backBtn = mkBtn("back", "arrowBack", d.fsBack);
    const upBtn = mkBtn("up", "arrowUp", d.fsUp);
    const refreshBtn = mkBtn("refresh", "refresh", d.fsRefresh);
    const sortBtn = mkBtn("sort", "sort", d.fsSort);
    const pasteBtn = mkBtn("paste", "paste", d.fsPaste);
    toolbar.appendChild(backBtn);
    toolbar.appendChild(upBtn);
    toolbar.appendChild(refreshBtn);
    const grow = el("span", { class: "grow" });
    toolbar.appendChild(grow);
    toolbar.appendChild(sortBtn);
    toolbar.appendChild(pasteBtn);
    const list = el("div", { class: "fs-list scroll" });
    const actions = el("div", { class: "modal-actions" });
    const newDirBtn = el("button", { class: "btn", type: "button", text: d.fsNewDir });
    const closeBtn = el("button", { class: "btn btn-primary", type: "button", text: t("cancel") });
    actions.appendChild(newDirBtn);
    actions.appendChild(closeBtn);
    card.appendChild(head);
    card.appendChild(toolbar);
    card.appendChild(list);
    card.appendChild(actions);
    dom.modalRoot.textContent = "";
    dom.modalRoot.appendChild(el("div", { class: "modal-backdrop" }, card));
    dom.modalRoot.hidden = false;
    closeBtn.addEventListener("click", closeFsBrowser);
    newDirBtn.addEventListener("click", fsNewDirPrompt);
    backBtn.addEventListener("click", fsGoBack);
    upBtn.addEventListener("click", fsGoUp);
    refreshBtn.addEventListener("click", () => renderFsBrowser());
    sortBtn.addEventListener("click", () => openFsSortMenu(sortBtn));
    pasteBtn.addEventListener("click", () => fsPasteInto(fsBrowseDir));
    // 空白处右键 → 粘贴 / 新建 / 刷新
    list.addEventListener("contextmenu", (e) => {
      if (e.target.closest(".fs-row")) return;   // 行有自己的菜单
      e.preventDefault();
      fsBlankMenu(e.clientX, e.clientY);
    });
    document.addEventListener("keydown", fsBrowseKeys, true);
    await renderFsBrowser();
  }

  // 打开所在文件夹：优先后端直接在系统文件管理器里定位（能选中文件），
  // 后端做不了时退回内置文件浏览器（走 filesystem/* 协议）打开库根。
  async function actionRevealInFolder(path) {
    const p = String(path || "");
    if (!p) { toast(t("errors").PATH_INVALID, "error"); return; }
    try {
      await call("notes/revealInFolder", { path: p });
      return;
    } catch (e) {
      const info = errInfo(e);
      const fallback = info.code === "UNSUPPORTED" || info.code === "NOT_FOUND" || info.code === "METHOD_NOT_FOUND";
      // 只有后端明确说做不了才退到内置浏览器；其余错误照常报出来
      if (!fallback) { reportError(info); return; }
    }
    await actionOpenFs();
  }

  function insertMarkdown(markdown) {
    if (S.viewMode === "edit" && dom.wysiwyg) insertLiveMarkdown(markdown);
    else insertText(markdown);
  }

  async function onLivePaste(e) {
    if (!e.clipboardData) return;
    const images = Array.from(e.clipboardData.items || []).filter((it) => it.kind === "file" && String(it.type || "").indexOf("image/") === 0);
    if (!images.length) {
      e.preventDefault();
      insertLivePlainText(e.clipboardData.getData("text/plain"));
      return;
    }
    e.preventDefault();
    for (const item of images) {
      const file = item.getAsFile();
      if (!file) continue;
      if (file.size > MAX_UPLOAD) { toast(t("fileTooLarge", { name: file.name || "image" }), "error"); continue; }
      try {
        const res = await call("notes/saveImage", {
          notePath: S.note.path, name: file.name || "", dataBase64: bytesToBase64(await fileBytes(file)), mimeType: file.type || ""
        }, { timeoutMs: T_LONG });
        insertLiveMarkdown(res.markdown);
        toast(t("imageInserted", { name: res.name }), "ok");
        refreshTree();
      } catch (err) { /* 已提示 */ }
    }
  }

  async function onPaste(e) {
    if (!e.clipboardData) return;
    const images = Array.from(e.clipboardData.items || []).filter((it) => it.kind === "file" && String(it.type || "").indexOf("image/") === 0);
    if (!images.length) return; // 纯文本粘贴保持浏览器默认行为
    e.preventDefault();
    for (const item of images) {
      const file = item.getAsFile();
      if (!file) continue;
      if (file.size > MAX_UPLOAD) { toast(t("fileTooLarge", { name: file.name || "image" }), "error"); continue; }
      try {
        const res = await call("notes/saveImage", {
          notePath: S.note.path, name: file.name || "", dataBase64: bytesToBase64(await fileBytes(file)), mimeType: file.type || ""
        }, { timeoutMs: T_LONG });
        insertMarkdown(res.markdown);
        toast(t("imageInserted", { name: res.name }), "ok");
        refreshTree();
      } catch (err) { /* 已提示 */ }
    }
  }

  /* ── 拖放 ── */
  const setDropActive = (active) => { dom.dropOverlay.hidden = !active; dom.shell.classList.toggle("is-dropping", !!active); };
  const classifyDrop = (name, ct) => (isImageName(name, ct) ? "image" : isMarkdownName(name) ? "note" : "skip");

  // targetDir: 落到目录树的哪个目录（"", 即根目录）；mode: "vault" 导入进库 / "open" 只临时打开
  async function handleDropFiles(files, targetDir, mode) {
    const list = Array.from(files || []);
    if (!list.length) return;
    const dir = String(targetDir || "");
    const justOpen = mode === "open";
    const images = [], notes = [];
    let skipped = 0;
    const prog = showProgress(t("importing"), null);
    try {
      for (let i = 0; i < list.length; i++) {
        const f = list[i], kind = classifyDrop(f.name, f.contentType);
        if (kind === "skip") { skipped++; continue; }
        prog.set(Math.round((i / list.length) * 100), f.name || "");
        let bytes;
        try { bytes = f.handleId ? await readHandleBytes(f.handleId) : await fileBytes(f); }
        catch (e) { skipped++; continue; }
        // relativePath 含 "/" 说明来自文件夹：逐文件导入即可保留目录结构
        if (kind === "image") images.push({ name: f.name, bytes, mime: f.contentType || "" });
        else notes.push({ name: f.name, relativePath: f.relativePath || "", bytes });
        await cancelHandle(f.handleId);
      }
      prog.close();
      // 拖到编辑器 = 临时打开：只把内容读进标签页，不写库、不进树
      if (justOpen) {
        const md = notes.shift();
        if (!md) { if (skipped) toast(t("importSkipped", { n: skipped }), "error"); return; }
        openEphemeral(md.name, new TextDecoder().decode(md.bytes));
        if (skipped) toast(t("importSkipped", { n: skipped }), "error");
        return;
      }
      let inserted = 0;
      for (const img of images) {
        if (!S.note.path) { toast(t("noNote"), "error"); break; }
        if (S.note.ephemeral) { toast(t("saveFirst"), "error"); break; }
        if (img.bytes.length > MAX_UPLOAD) { toast(t("fileTooLarge", { name: img.name }), "error"); continue; }
        try {
          const res = await call("notes/saveImage", {
            notePath: S.note.path, name: img.name, dataBase64: bytesToBase64(img.bytes), mimeType: img.mime
          }, { timeoutMs: T_LONG });
          insertMarkdown(res.markdown + "\n");
          inserted++;
        } catch (e) { /* 已提示 */ }
      }
      if (notes.length) await importItems(notes, dir);
      else if (inserted) await refreshTree();
      if (skipped) toast(t("importSkipped", { n: skipped }), "error");
    } catch (e) { prog.close(); reportError(errInfo(e)); }
  }

  function bindDrop() {
    // 树内拖拽移动必须无条件绑定：早期实现里这里被 fileTransfer 分支 return 掉了，
    // 有宿主 onDrop 时目录树就再也拖不动。两件事互不相干，都要绑。
    bindTreeDrag();
    bindExternalFileDrop();
  }

  // 外部文件拖放：落到目录树某行 = 导进那个目录；落到编辑器 = 临时打开（不移动、不入库）
  function bindExternalFileDrop() {
    let hint = null;
    const setHint = (next) => {
      if (next === hint) return;
      hint = next;
      clearDropHints();
      if (!hint) return;
      if (!hint.row) { dom.tree.classList.add("is-drop-root"); return; }
      hint.row.classList.add("is-drop-hover");
      if (hint.mode === "child") hint.row.classList.add("is-drop-child");
      else {
        hint.row.classList.add("is-drop-sibling");
        hint.row.classList.add(hint.mode === "sibling-before" ? "is-drop-before" : "is-drop-after");
      }
    };
    const overTree = (x, y) => {
      const el0 = document.elementFromPoint ? document.elementFromPoint(x, y) : null;
      if (!el0) return null;
      const row = el0.closest ? el0.closest(".tree-row") : null;
      if (row) return resolveDropTarget(row, y);
      return el0.closest && el0.closest(".pane-tree") ? { row: null, targetDir: "", mode: "root" } : null;
    };

    const api = ft();
    const hostHandles = api && canFT("drop") && typeof api.onDrop === "function";
    if (hostHandles) {
      // 宿主把文件交给我们时，用最后一次悬停判定出的落点决定"进哪个目录 / 只是打开"
      api.onDrop(async (files) => {
        const h = S.fileHint;
        setDropActive(false); setHint(null); S.fileHint = null;
        if (!h) { await handleDropFiles(files, "", "open"); return; }
        if (h.mode === "editor") { await handleDropFiles(files, "", "open"); return; }
        await handleDropFiles(files, h.targetDir || "", "vault");
      });
      if (typeof api.onDragState === "function") api.onDragState((a) => setDropActive(!!a));
    }

    const zone = dom.shell;
    zone.addEventListener("dragenter", (e) => {
      if (S.drag) return;                      // 树内拖拽，不掺和
      e.preventDefault(); S.dragDepth++; setDropActive(true);
    });
    zone.addEventListener("dragover", (e) => {
      if (S.drag) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
      const main = dom.shell.querySelector(".pane-main");
      const el0 = document.elementFromPoint ? document.elementFromPoint(e.clientX, e.clientY) : null;
      // 悬停判定：目录树里按行算落点；编辑器区就是"临时打开"
      if (el0 && main && main.contains(el0)) {
        S.fileHint = { mode: "editor", targetDir: "" };
        setHint(null);
      } else {
        S.fileHint = overTree(e.clientX, e.clientY);
        setHint(S.fileHint && S.fileHint.mode !== "editor" ? S.fileHint : null);
      }
    });
    zone.addEventListener("dragleave", (e) => {
      if (S.drag) return;
      e.preventDefault();
      S.dragDepth = Math.max(0, S.dragDepth - 1);
      if (!S.dragDepth) { setDropActive(false); setHint(null); S.fileHint = null; }
    });
    zone.addEventListener("drop", async (e) => {
      if (S.drag) return;                      // 树内拖动移动，不当文件导入
      e.preventDefault();
      S.dragDepth = 0; setDropActive(false);
      const h = S.fileHint;
      setHint(null); S.fileHint = null;
      const files = e.dataTransfer ? Array.from(e.dataTransfer.files || []) : [];
      if (!files.length) return;
      if (!h || h.mode === "editor") { await handleDropFiles(files, "", "open"); return; }
      await handleDropFiles(files, h.targetDir || "", "vault");
    });
  }

  // 树内拖拽移动：用 pointer 事件自己实现，不走 HTML5 DnD。
  // 沙箱 iframe（Tauri/WKWebView）里 dataTransfer 常常收不到 dragover/drop，
  // 自己算落点反而稳定，也能自由画拖影与插入条。
  function bindTreeDrag() {
    const DIST = 4;          // 超过这个位移才算拖拽，避免误吃点击
    const EDGE = 26;         // 距离树上下边缘多少像素开始自动滚动
    const SPEED = 10;
    const ghost = el("div", { class: "drag-ghost", hidden: true });
    document.body.appendChild(ghost);
    let autoScroll = 0, hoverExpand = 0, hoverPath = "";

    const stopAutoScroll = () => { if (autoScroll) { cancelAnimationFrame(autoScroll); autoScroll = 0; } };

    function trackAutoScroll(y) {
      const rect = dom.tree.getBoundingClientRect();
      const up = y - rect.top < EDGE, down = rect.bottom - y < EDGE;
      if (!up && !down) { stopAutoScroll(); return; }
      if (autoScroll) return;
      const step = () => {
        if (!S.pd || !S.pd.active) { stopAutoScroll(); return; }
        dom.tree.scrollTop += up ? -SPEED : SPEED;
        autoScroll = requestAnimationFrame(step);
      };
      autoScroll = requestAnimationFrame(step);
    }

    // 悬停折叠的文件夹 600ms 自动展开，方便往里丢
    function considerExpand(hint) {
      if (!hint || !hint.row || hint.mode !== "child") { hoverPath = ""; return; }
      const p = hint.row.dataset.path || "";
      if (p === hoverPath) return;
      hoverPath = p;
      clearTimeout(hoverExpand);
      hoverExpand = setTimeout(() => {
        if (!S.pd || !S.pd.active) return;
        if (S.collapsed.delete(p)) renderTree();
        hoverPath = "";
      }, 600);
    }

    function endDrag(cancel) {
      const pd = S.pd;
      if (!pd || !pd.active) { S.pd = null; return; }   // 没拖动过：不捕获、不抑制 click
      const hint = S.dropHint;
      pd.rowEl && pd.rowEl.classList.remove("is-dragging");
      ghost.hidden = true;
      document.body.classList.remove("is-tree-dragging");
      clearDropHints();
      stopAutoScroll();
      clearTimeout(hoverExpand);
      hoverPath = "";
      try { dom.tree.releasePointerCapture(pd.pointerId); } catch (err) { /* 已释放 */ }
      S.pd = null;
      S.dropHint = null;
      const drag = S.drag;
      S.drag = null;
      S.suppressClickUntil = Date.now() + 350;
      if (cancel || !drag) return;
      if (!hint) return;
      if (!hint.valid) { toast(hint.reason || t("moveSameDir"), "error"); return; }
      moveNode(drag, hint.targetDir);
    }

    // 任何原生拖拽都关掉：它会抢走 pointer 事件，导致"松手才进入拖拽态"
    dom.tree.addEventListener("dragstart", (e) => e.preventDefault());

    dom.tree.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || (e.buttons & 1) === 0) return;   // 只认左键按下
      if (e.isPrimary === false) return;                     // 多指触控时只用主指针
      const rowEl = e.target && e.target.closest ? e.target.closest(".tree-row") : null;
      if (!rowEl) return;
      S.pd = {
        rowEl, path: rowEl.dataset.path || "", kind: rowEl.dataset.kind || "",
        x0: e.clientX, y0: e.clientY, active: false, pointerId: e.pointerId,
      };
      // 注意：这里**不能** setPointerCapture。一旦捕获，click 事件的目标会变成捕获元素（#tree），
      // 行上的点击处理器收不到，表现为"点文件夹不展开、点笔记打不开"。等真正进入拖拽再捕获。
    });

    window.addEventListener("pointermove", (e) => {
      const pd = S.pd;
      const pressed = (e.buttons & 1) === 1;
      if (pd && !pd.active && !pressed) { S.pd = null; return; }   // 松手后的移动不算拖拽
      if (!pd || pd.active) {
        if (pd && pd.active) {
          ghost.style.transform = "translate(" + (e.clientX + 14) + "px," + (e.clientY + 10) + "px)";
          const rowEl = document.elementFromPoint
            ? (function (n) { return n && n.closest ? n.closest(".tree-row") : null; })(document.elementFromPoint(e.clientX, e.clientY))
            : null;
          const hint = hintFor(rowEl, e.clientY);
          S.dropHint = hint;
          paintDropHint(hint);
          considerExpand(hint);
          trackAutoScroll(e.clientY);
        }
        return;
      }
      if (Math.abs(e.clientX - pd.x0) < DIST && Math.abs(e.clientY - pd.y0) < DIST) return;
      // 越过阈值：正式开始拖拽（此时才捕获指针，不影响普通点击）
      pd.active = true;
      try { dom.tree.setPointerCapture(pd.pointerId); } catch (err) { /* 老宿主不支持就算了 */ }
      S.drag = { path: pd.path, kind: pd.kind };
      pd.rowEl.classList.add("is-dragging");
      document.body.classList.add("is-tree-dragging");
      ghost.textContent = (pd.rowEl.querySelector(".label") || {}).textContent || pd.path;
      ghost.hidden = false;
      ghost.style.transform = "translate(" + (e.clientX + 14) + "px," + (e.clientY + 10) + "px)";
    });

    window.addEventListener("pointerup", () => endDrag(false));
    // 指针移出 iframe（宿主区域）时收不到 pointerup，失焦就当作取消，避免卡在拖拽态
    window.addEventListener("blur", () => endDrag(true));
    window.addEventListener("pointercancel", () => endDrag(true));
    window.addEventListener("keydown", (e) => { if (e.key === "Escape" && S.pd && S.pd.active) endDrag(true); });
  }

  /* ── 视图模式 / 面板 / 搜索 ── */  /* ── 视图模式 / 面板 / 搜索 ── */
  async function loadViewMode() {
    S.viewMode = "split";
    if (!canStorage()) return;
    try {
      const v = await plugin().storage.get(VIEW_KEY + S.connectionId);
      if (v === "edit" || v === "preview" || v === "split") S.viewMode = v;
    } catch (e) { /* 存储不可用就当默认分屏 */ }
  }

  function setViewMode(mode) {
    const prev = S.viewMode;
    S.viewMode = mode;
    if (prev === "edit" && mode !== "edit") { syncFromLive(); renderPreview(); }
    renderViewButtons();
    if (mode === "edit") renderLive();
    if (canStorage()) { try { plugin().storage.set(VIEW_KEY + S.connectionId, mode); } catch (e) { /* ignore */ } }
  }

  function rememberLast(path) {
    if (!canStorage()) return;
    // 临时打开的外部文件没有库内路径，别记进去（下次启动恢复不出来）
    if (!path || path.charAt(0) === "\u0000") return;
    try { plugin().storage.set(LAST_KEY + S.connectionId, path || ""); } catch (e) { /* 存储不可用就不记 */ }
  }

  /* ── 目录栏宽度 / 折叠 ─────────────────────────────── */
  // 把宽度写进 CSS 变量；折叠时 grid 第一列收成 0（不留窄边），变量保留，展开即还原。
  // 圆形折叠按钮压在边框上、垂直居中，靠 --pane-edge 跟着边框走，箭头随折叠态翻转。
  function applyTreeLayout() {
    const ws = document.querySelector(".workspace");
    if (ws) ws.style.setProperty("--tree-w", S.treeW + "px");
    if (dom.shell) dom.shell.dataset.collapsed = S.treeCollapsed ? "1" : "0";
    const btn = $("pane-toggle");
    if (btn) {
      btn.setAttribute("aria-expanded", S.treeCollapsed ? "false" : "true");
      const label = t(S.treeCollapsed ? "expandPane" : "collapsePane");
      btn.setAttribute("title", label);
      btn.setAttribute("aria-label", label);
      // 专用 paneChevron（不是树行的 twisty，那玩意 is-open 会 rotate(90deg) 转朝下）：
      // 展开朝左（点它收起），折叠 rotate(180deg) 朝右（点它展开），旋转写内联不被 CSS 盖。
      btn.textContent = "";
      btn.appendChild(paneChevron(S.treeCollapsed));
    }
  }

  function setTreeCollapsed(collapsed) {
    S.treeCollapsed = !!collapsed;
    applyTreeLayout();
    saveTreeLayout();
  }
  const toggleTreeCollapsed = () => setTreeCollapsed(!S.treeCollapsed);

  function saveTreeLayout() {
    if (!canStorage()) return;
    try { plugin().storage.set(LAYOUT_KEY + S.connectionId, { treeW: S.treeW, collapsed: S.treeCollapsed }); } catch (e) { /* ignore */ }
  }

  async function loadTreeLayout() {
    S.treeW = TREE_W_DEFAULT; S.treeCollapsed = false;
    if (canStorage()) {
      try {
        const v = await plugin().storage.get(LAYOUT_KEY + S.connectionId);
        if (v && typeof v === "object") {
          if (Number.isFinite(v.treeW)) S.treeW = clampTreeW(v.treeW);
          S.treeCollapsed = !!v.collapsed;
        }
      } catch (e) { /* 存储不可用就用默认宽度 */ }
    }
    applyTreeLayout();
  }

  function clampTreeW(w) {
    const ws = document.querySelector(".workspace");
    const max = ws ? Math.max(TREE_W_MIN, Math.floor(ws.clientWidth * 0.5)) : TREE_W_MAX;
    return Math.max(TREE_W_MIN, Math.min(TREE_W_MAX, Math.round(w), max));
  }

  // 拖手柄改宽度：pointer capture 保证移出按钮也继续跟踪，松手才落盘
  function bindTreeResize() {
    const handle = $("pane-resize");
    if (!handle) return;
    let dragging = false;
    handle.addEventListener("pointerdown", (e) => {
      if (S.treeCollapsed) return;                 // 折叠态手柄只负责展开，不拖
      dragging = true;
      // setPointerCapture 在少数环境（jsdom、个别沙箱）不存在或抛错；缺了只是移出
      // 手柄就跟丢，不该让整个拖拽失效，所以单独兜住。
      try { handle.setPointerCapture(e.pointerId); } catch (err) { /* 无捕获也能拖 */ }
      handle.classList.add("is-dragging");
      const ws = document.querySelector(".workspace");
      if (ws) ws.classList.add("is-resizing");
      e.preventDefault();
    });
    handle.addEventListener("pointermove", (e) => {
      if (!dragging) return;
      const ws = document.querySelector(".workspace");
      if (!ws) return;
      const left = ws.getBoundingClientRect().left;
      S.treeW = clampTreeW(e.clientX - left);
      applyTreeLayout();
    });
    const endDrag = (e) => {
      if (!dragging) return;
      dragging = false;
      handle.classList.remove("is-dragging");
      const ws = document.querySelector(".workspace");
      if (ws) ws.classList.remove("is-resizing");
      try { handle.releasePointerCapture(e.pointerId); } catch (err) { /* 已释放 */ }
      saveTreeLayout();
    };
    handle.addEventListener("pointerup", endDrag);
    handle.addEventListener("pointercancel", endDrag);
  }

  // 回到上次打开的笔记；路径已不存在（被删/改名）就当没这回事
  async function restoreLastNote() {
    if (!canStorage() || S.note.path) return;
    let last = "";
    try { last = (await plugin().storage.get(LAST_KEY + S.connectionId)) || ""; } catch (e) { return; }
    if (!last) return;
    const findNote = (nodes) => (nodes || []).some((n) => (n.path === last && n.kind === "note")
      || (n.kind === "dir" && findNote(n.children)));
    if (!findNote(S.tree)) return;
    await openNote(last);
  }

  // 打开一篇笔记时把它的父目录都展开，否则树上看不到当前位置
  function expandAncestors(path) {
    const parts = String(path || "").split("/").slice(0, -1);
    let changed = false;
    for (let i = 1; i <= parts.length; i++) {
      const dir = parts.slice(0, i).join("/");
      if (S.collapsed.delete(dir)) changed = true;
    }
    if (changed) renderTree();
  }

  function onSearchInput() {
    clearTimeout(S.searchTimer);
    const q = dom.search.value.trim();
    S.searchTimer = setTimeout(async () => {
      if (!q) { S.hits = null; renderTree(); renderTopbar(); return; }
      try { S.hits = (await call("notes/search", { query: q, limit: 50 }, { silent: true })).hits || []; }
      catch (e) { S.hits = []; }
      renderTree(); renderTopbar();
    }, 280);
  }

  /* ── 全局搜索模态框（Ctrl/⌘ + K） ── */
  function renderSearchModalResults() {
    const box = dom.searchModalResults;
    if (!box) return;
    box.textContent = "";
    const q = dom.searchModalInput ? dom.searchModalInput.value.trim() : "";
    if (!q) { box.appendChild(el("div", { class: "empty-hint", text: t("searchEmptyHint") })); return; }
    if (!S.searchModalHits.length) { box.appendChild(el("div", { class: "empty-hint", text: t("noResults") })); return; }
    S.searchModalHits.forEach((hit, i) => {
      const meta = hit.line > 0 ? "L" + hit.line : t("nameMatch");
      const snippet = hit.snippet || hit.text || "";
      const kids = [
        el("span", { class: "search-result-head" }, [
          el("span", { class: "search-result-title", text: hit.title || hit.name }),
          el("span", { class: "search-result-meta", text: meta }),
        ]),
        el("span", { class: "search-result-path", text: hit.path }),
      ];
      if (snippet && snippet !== hit.path) kids.push(el("span", { class: "search-result-snippet", text: snippet }));
      const btn = el("button", {
        class: "search-result" + (i === S.searchModalActive ? " is-active" : ""),
        type: "button", dataset: { index: String(i) },
      }, kids);
      btn.addEventListener("click", () => activateSearchModalHit(hit));
      box.appendChild(btn);
    });
  }

  function setSearchModalActive(next) {
    if (!S.searchModalHits.length) return;
    S.searchModalActive = Math.max(0, Math.min(S.searchModalHits.length - 1, next));
    renderSearchModalResults();
    const active = dom.searchModalResults.querySelector(".search-result.is-active");
    if (active && active.scrollIntoView) active.scrollIntoView({ block: "nearest" });
  }

  async function runSearchModal(query) {
    const q = String(query || "").trim();
    const seq = ++S.searchModalSeq;
    if (!q) { S.searchModalHits = []; S.searchModalActive = 0; renderSearchModalResults(); return; }
    let hits = [];
    try { hits = (await call("notes/search", { query: q, limit: 50 }, { silent: true })).hits || []; }
    catch (e) { hits = []; }
    if (seq !== S.searchModalSeq) return;
    S.searchModalHits = hits; S.searchModalActive = 0;
    renderSearchModalResults();
  }

  function onSearchModalInput() {
    clearTimeout(S.searchModalTimer);
    const q = dom.searchModalInput.value.trim();
    if (!q) { S.searchModalHits = []; S.searchModalActive = 0; renderSearchModalResults(); return; }
    S.searchModalTimer = setTimeout(() => { runSearchModal(q); }, 180);
  }

  function openSearchModal() {
    if (!S.connectionId || !dom.searchModal) return;
    hideMenu();
    dom.searchModal.hidden = false;
    const seed = dom.search ? dom.search.value.trim() : "";
    if (!dom.searchModalInput.value && seed) dom.searchModalInput.value = seed;
    const q = dom.searchModalInput.value.trim();
    if (q) runSearchModal(q); else { S.searchModalHits = []; S.searchModalActive = 0; renderSearchModalResults(); }
    setTimeout(() => { dom.searchModalInput.focus(); dom.searchModalInput.select(); }, 0);
  }

  function closeSearchModal() {
    if (!dom.searchModal || dom.searchModal.hidden) return;
    clearTimeout(S.searchModalTimer);
    S.searchModalSeq++;
    dom.searchModal.hidden = true;
    if (dom.searchModalInput) dom.searchModalInput.value = "";
    S.searchModalHits = []; S.searchModalActive = 0;
    if (dom.searchModalResults) dom.searchModalResults.textContent = "";
  }

  async function activateSearchModalHit(hit) {
    const target = hit || S.searchModalHits[S.searchModalActive];
    if (!target) return;
    closeSearchModal();
    await openNote(target.path, { line: target.line || 0 });
  }

  function onSearchModalKeydown(e) {
    if (e.key === "ArrowDown") { e.preventDefault(); setSearchModalActive(S.searchModalActive + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setSearchModalActive(S.searchModalActive - 1); }
    else if (e.key === "Enter") { if (S.searchModalHits.length) { e.preventDefault(); activateSearchModalHit(); } }
    else if (e.key === "Escape") { e.stopPropagation(); closeSearchModal(); }
  }

  // 手动刷新：本地有未保存改动且磁盘已变时先弹提示条，避免静默覆盖别人的修改
  async function manualRefresh() {
    clearTimeout(S.saveTimer);
    if (S.note.path && S.note.dirty) {
      const disk = await diskModifiedAt(S.note.path);
      if (disk != null && disk !== S.note.modifiedAt) return showBanner("conflict");
    }
    await flushSave();
    await refreshAll();
  }

  /* ── 环境：主题 / 语言 ── */
  function applyTheme(theme) {
    const root = document.documentElement, appearance = theme && theme.appearance;
    const prefersDark = !!(window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
    root.dataset.dbxTheme = appearance === "dark" || (appearance === "system" && prefersDark) ? "dark" : "light";
    if (theme && theme.tokens) for (const key in theme.tokens) {
      const v = theme.tokens[key];
      if (typeof v === "string" && v) root.style.setProperty(key, v);
    }
    if (theme && theme.editor && theme.editor.fontFamily) root.style.setProperty("--font-mono", theme.editor.fontFamily);
  }

  function applyLocale(next) {
    S.locale = String(next || "").toLowerCase().indexOf("zh") === 0 ? "zh" : "en";
    document.documentElement.lang = S.locale;
    applyStaticI18n(); renderTree(); renderTopbar();
  }

  function onEnv(ev) {
    const d = (ev && ev.detail) || {};
    if (d.theme) applyTheme(d.theme);
    if (d.locale) applyLocale(d.locale);
  }

  /* ── 右键菜单 ── */
  function openContextMenu(x, y, node) {
    const d = lang(), isDir = node.kind === "dir", isRoot = !node.path;
    const items = [{ label: isDir ? d.menuNewNote : d.menuOpen, action: () => (isDir ? actionNewNote(node.path) : openNote(node.path)) }];
    items.push(isDir ? { label: d.menuNewFolder, action: () => actionNewFolder(node.path) }
      : { label: d.menuExport, action: () => actionExportFor(node.path) });
    if (!isRoot) items.push({ sep: true }, { label: d.menuRename, action: () => actionRename(node) },
      { label: d.menuDelete, danger: true, action: () => actionDelete(node) }, { sep: true });
    items.push({ label: d.menuCopyPath, action: () => copyText(node.path || "/") });
    // 文件/文件夹都能定位；根目录就是库本身，走「文件浏览器」
    items.push({
      label: d.menuReveal, icon: "openExternal",
      action: () => (isRoot ? actionOpenFs() : actionRevealInFolder(node.path))
    });
    if (isDir && !isRoot) items.push({
      label: S.collapsed.has(node.path) ? d.menuExpand : d.menuCollapse,
      action: () => {
        if (S.collapsed.has(node.path)) S.collapsed.delete(node.path); else S.collapsed.add(node.path);
        renderTree();
      }
    });
    showMenu(x, y, items);
  }

  async function actionExportFor(path) {
    if (S.note.path !== path) await openNote(path);
    await actionExport();
  }

  async function copyText(text) {
    const api = plugin();
    if (!api || typeof api.copy !== "function") return;
    try { await api.copy(text); toast(t("copied"), "ok"); } catch (e) { reportError(errInfo(e)); }
  }

  /* ── 上下文 / 启动 ── */
  async function init(ctx) {
    const conn = ctx && ctx.connectionId ? String(ctx.connectionId) : null;
    if (S.booted && conn === S.connectionId) return;
    S.booted = true;
    // 切连接前先落盘，用旧 connectionId 写回原笔记库
    if (S.tabs.length) { await flushAllTabs(); closeAllTabs(); }
    S.connectionId = conn; S.currentDir = ""; S.hits = null; S.tree = []; S.collapsed = new Set();
    if (dom.search) dom.search.value = "";
    closeSearchModal();
    renderTree();
    if (!conn) return showNoContext();
    dom.noc.hidden = true; dom.shell.hidden = false; dom.boot.hidden = true;
    await loadViewMode();
    await loadTreeLayout();
    bindTreeResize();
    renderViewButtons();
    await refreshAll();
    await restoreLastNote();
    renderStatus();
    // 连接就绪后开始盯磁盘：AI 助手 / 外部编辑器改了文件能自动反映到界面
    S.extFp = treeFingerprint(S.tree);
    startPolling();
  }

  function showNoContext() {
    dom.boot.hidden = true; dom.shell.hidden = true; dom.noc.hidden = false;
    dom.nocTitle.textContent = t("noContextTitle");
    dom.nocBody.textContent = t("noContextBody");
    dom.nocHint.textContent = t("noContextHint");
  }

  /* ── 事件 ── */
  function cacheDom() {
    const ids = ("shell boot nocontext noc-title noc-body noc-hint editor wysiwyg preview editor-body placeholder " +
      "ph-title ph-body tree tree-count vault-name vault-stats doc-title doc-tabs status-path " +
      "status-words status-save status-msg search search-modal search-modal-input search-modal-results banner banner-text banner-primary banner-secondary toasts " +
      "modal-root menu-root drop-overlay file-input zip-input btn-export auto-save").split(" ");
    ids.forEach((id) => { dom[id.replace(/-([a-z])/g, (_, c) => c.toUpperCase())] = $(id); });
    dom.noc = dom.nocontext; dom.exportBtn = dom.btnExport; dom.autoSaveInput = dom.autoSave;
    dom.btnNewNote = $("btn-new-note"); dom.btnNewFolder = $("btn-new-folder");
    dom.btnOutline = $("btn-outline");
    dom.paneTitle = document.querySelector(".pane-head .pane-title");
    dom.btnMore = $("btn-more");
    dom.viewSwitch = document.querySelector(".view-switch");
    dom.viewButtons = Array.from(document.querySelectorAll(".view-switch input[type=radio]"));
  }

  function onEditorKeydown(e) {
    const meta = e.metaKey || e.ctrlKey, key = String(e.key || "");
    if (meta && !e.shiftKey && (key === "s" || key === "S")) { e.preventDefault(); flushAllTabs(); return; }
    if (meta && !e.shiftKey && (key === "b" || key === "B")) { e.preventDefault(); TOOLBAR.bold(); return; }
    if (meta && !e.shiftKey && (key === "i" || key === "I")) { e.preventDefault(); TOOLBAR.italic(); return; }
    if (key !== "Tab") return;
    e.preventDefault();
    if (!e.shiftKey) { insertText("  "); return; }
    const ta = dom.editor, s = ta.selectionStart, lineStart = ta.value.lastIndexOf("\n", s - 1) + 1;
    const head = ta.value.slice(lineStart, s);
    if (head.charAt(0) !== " ") return;
    const cut = head.charAt(1) === " " ? 2 : 1, caret = Math.max(lineStart, s - cut);
    insertText("", lineStart, lineStart + cut, caret, caret);
  }

  function bindEvents() {
    cacheDom();
    on("btn-new-note", "click", () => actionNewNote());
    on("btn-new-folder", "click", () => actionNewFolder());
    on("btn-outline", "click", toggleOutline);
    on("btn-refresh", "click", manualRefresh);
    on("pane-toggle", "click", toggleTreeCollapsed);
    on("btn-more", "click", () => openMoreMenu(dom.btnMore));
    on("btn-export", "click", actionExport);
    on("ph-create", "click", () => actionNewNote(""));
    on("ph-import", "click", actionImportMd);
    on("noc-copy", "click", () => copyText(S.connectionId || "miko.md.notes.workbench"));
    on("md-toolbar", "click", (e) => {
      const btn = e.target.closest("[data-md]");
      if (!btn) return;
      const action = btn.dataset.md;
      if (S.viewMode === "edit") { applyLiveToolbar(action); return; }
      const fn = TOOLBAR[action];
      if (fn) fn();
    });
    document.getElementById("md-toolbar").addEventListener("mousedown", (e) => {
      if (S.viewMode === "edit" && e.target.closest("[data-md]")) { saveLiveRange(); e.preventDefault(); }
    });
    dom.viewButtons.forEach((b) => b.addEventListener("change", () => setViewMode(b.value)));
    window.addEventListener("resize", positionViewSlider);
    dom.search.addEventListener("input", onSearchInput);
    dom.searchModalInput.addEventListener("input", onSearchModalInput);
    dom.searchModalInput.addEventListener("keydown", onSearchModalKeydown);
    dom.searchModal.addEventListener("click", (e) => {
      if (e.target === dom.searchModal || e.target.classList.contains("search-modal-backdrop")) closeSearchModal();
    });
    // Ctrl/⌘ + K 全局唤起搜索框；对话框打开时不抢焦点
    document.addEventListener("keydown", (e) => {
      const meta = e.metaKey || e.ctrlKey;
      if (meta && !e.shiftKey && !e.altKey && String(e.key || "").toLowerCase() === "k") {
        if (dom.modalRoot && !dom.modalRoot.hidden) return;
        e.preventDefault(); e.stopPropagation();
        if (!dom.searchModal.hidden) { dom.searchModalInput.focus(); dom.searchModalInput.select(); }
        else openSearchModal();
        return;
      }
      if (e.key === "Escape" && dom.searchModal && !dom.searchModal.hidden) {
        e.stopPropagation(); closeSearchModal();
      }
    }, true);
    dom.autoSaveInput.addEventListener("change", () => {
      S.autoSave = !!dom.autoSaveInput.checked;
      if (S.autoSave && S.note.dirty) scheduleSave();
    });
    dom.editor.addEventListener("input", () => { markDirty(); schedulePreview(); renderStatus(); });
    dom.editor.addEventListener("keydown", onEditorKeydown);
    dom.editor.addEventListener("paste", onPaste);
    dom.editor.addEventListener("scroll", rememberCursor);
    if (dom.wysiwyg) {
      dom.wysiwyg.addEventListener("input", onLiveInput);
      dom.wysiwyg.addEventListener("keydown", onLiveKeydown);
      dom.wysiwyg.addEventListener("click", onLiveClick);
      dom.wysiwyg.addEventListener("paste", onLivePaste);
      dom.wysiwyg.addEventListener("mouseup", saveLiveRange);
      dom.wysiwyg.addEventListener("keyup", saveLiveRange);
      dom.wysiwyg.addEventListener("compositionstart", () => { S.liveComposing = true; });
      dom.wysiwyg.addEventListener("compositionend", () => { S.liveComposing = false; commitLiveEdit(); renderStatus(); });
    }

    dom.preview.addEventListener("click", (e) => {
      const a = e.target.closest("a");
      if (!a) return;
      e.preventDefault();
      const external = a.getAttribute("data-external");
      if (external) {
        const api = plugin();
        if (api && caps().openUrl && typeof api.openUrl === "function") { try { api.openUrl(external); } catch (err) { /* ignore */ } }
        return;
      }
      const note = a.getAttribute("data-note");
      if (!note) return;
      const clean = note.replace(/[#?].*$/, "");
      openNote(clean.charAt(0) === "/" ? clean.slice(1) : resolveRel(dirname(S.note.path), clean));
    });

    dom.bannerPrimary.addEventListener("click", () => {
      if (S.bannerAction === "deleted") { closeNote(); refreshAll(); return; }
      if (S.bannerAction === "save") { keepMine(); return; }
      reloadCurrent(false);
    });
    dom.bannerSecondary.addEventListener("click", () => {
      if (S.bannerAction === "deleted") copyText(S.note.path); else keepMine();
    });
    // 目录树空白处右键 = 在根目录新建
    dom.tree.addEventListener("contextmenu", (e) => {
      if (e.target.closest(".tree-row")) return;
      e.preventDefault();
      openContextMenu(e.clientX, e.clientY, { name: "/", path: "", kind: "dir" });
    });

    window.addEventListener("dbx-plugin-env", onEnv);
    window.addEventListener("pagehide", () => { setTitleSafe(null); stopPolling(); });
    window.addEventListener("beforeunload", () => { setTitleSafe(null); stopPolling(); });
    bindDrop();
  }

  async function boot() {
    bindEvents();
    const api = plugin();
    if (!api) { applyLocale(String(navigator.language || "").toLowerCase().indexOf("zh") === 0 ? "zh" : "en"); return showNoContext(); }
    try { await api.ready; } catch (e) { /* ready 失败也尽量把界面渲染出来 */ }
    applyTheme(api.theme || null);
    applyLocale(api.locale || navigator.language || "zh");
    if (typeof api.onContext === "function") { try { api.onContext((ctx) => { init(ctx); }); } catch (e) { /* ignore */ } }
    await init(api.context || {});
    if (S.connectionId) dom.boot.hidden = true;
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot);
  else boot();
})();
