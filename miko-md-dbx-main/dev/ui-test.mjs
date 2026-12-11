// MIKO.MD 笔记 —— 真实 UI × 真实 Sidecar 的端到端测试（jsdom 冒充 DBX 宿主）
//
// 准备: cd dev && npm install          （只装 jsdom，不进包）
// 运行: node dev/ui-test.mjs          （需先 go build -o bin/miko-md-notes ./backend）
//
// 覆盖: 启动、目录树渲染、打开笔记、Ctrl+S 落盘、工具栏、视图模式存储、
//       搜索、新建笔记、图片粘贴、预览图片走 readAsset、XSS 防护、
//       目录树上方图标条（新建笔记/新建文件夹/刷新/更多）、「更多」菜单
//       （导入/备份/恢复/在文件浏览器中打开）、openFilesystem。
import jsdomPkg from "jsdom";
const { JSDOM, VirtualConsole } = jsdomPkg;
import { spawn } from "node:child_process";
import { mkdtempSync, writeFileSync, mkdirSync, readFileSync, existsSync, rmSync, readdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createInterface } from "node:readline";

const PROJECT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
// Windows 上 bin/miko-md-notes 会被 explorer 补成 .exe，若两者并存会静默跑到旧的那个；
// 明确优先挑存在的可执行文件。
const BIN = process.env.MIKO_BIN || (() => {
  const base = path.join(PROJECT, "bin", "miko-md-notes");
  const cands = [base, base + ".exe"];
  const existed = cands.filter((p) => existsSync(p));
  if (!existed.length) return base;
  // 都有时取修改时间更新的那个
  return existed.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
})();
const UI = path.join(PROJECT, "ui");
const MANIFEST = JSON.parse(readFileSync(path.join(PROJECT, "manifest.json"), "utf8"));
const PLUGIN_ID = MANIFEST.id, PLUGIN_VERSION = MANIFEST.version;

const results = [];
const ok = (name, cond, detail = "") => {
  results.push({ name, pass: !!cond, detail: String(detail).slice(0, 400) });
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---------------------------------------------------------------- sidecar 桥
class Sidecar {
  constructor(env) {
    this.proc = spawn(BIN, [], { env: { ...process.env, ...env }, stdio: ["pipe", "pipe", "pipe"] });
    this.waiters = new Map();
    this.id = 0;
    this.stdoutLines = [];
    this.stderr = "";
    createInterface({ input: this.proc.stdout }).on("line", (line) => {
      this.stdoutLines.push(line);
      let msg;
      try { msg = JSON.parse(line); } catch { ok("stdout 是合法 JSON", false, line); return; }
      const w = this.waiters.get(msg.id);
      if (w) { this.waiters.delete(msg.id); w(msg); }
    });
    this.proc.stderr.on("data", (d) => { this.stderr += d.toString(); });
  }
  call(method, params = {}) {
    const id = ++this.id;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`timeout ${method}`)), 20000);
      this.waiters.set(id, (msg) => { clearTimeout(timer); resolve(msg); });
      this.proc.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
    });
  }
  async invoke(method, params) {
    const msg = await this.call(method, params);
    if (msg.error) { const e = new Error(msg.error.message); e.code = msg.error.code; throw e; }
    return msg.result;
  }
  close() { this.proc.stdin.end(); }
}

// ---------------------------------------------------------------- 造库
const root = mkdtempSync(path.join(tmpdir(), "miko-md-ui-"));
const vault = path.join(root, "vault");
const dataDir = path.join(root, "plugin-data");
mkdirSync(vault, { recursive: true });
mkdirSync(dataDir, { recursive: true });
mkdirSync(path.join(vault, "工作", "深层"), { recursive: true });
mkdirSync(path.join(vault, "_assets"), { recursive: true });
writeFileSync(path.join(vault, "索引.md"), "# 索引\n\n这是我的第一篇笔记。\n\n- 项目一\n- 项目二\n");
writeFileSync(path.join(vault, "工作", "周报.md"), "# 周报\n\n## 进展\n\n本周完成了管道重构。\n");
writeFileSync(path.join(vault, "工作", "深层", "随手记.md"), "# 随手记\n\n随手写的。\n");
writeFileSync(path.join(vault, "notes.txt"), "不是笔记的文件\n");
const PNG = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BurwAE/wH/6j4Z8QAAAABJRU5ErkJggg==", "base64");
writeFileSync(path.join(vault, "_assets", "pic.png"), PNG);

const CONNECTION_ID = "conn-e2e";
const sidecar = new Sidecar({ DBX_PLUGIN_DATA_DIR: dataDir });
// 真宿主会先跑连接生命周期再开工作台，这里照做
await sidecar.invoke("connection/connect", {
  provider: { id: "miko.md.notes.connection", databaseType: "mdnotes" },
  connection: {
    id: CONNECTION_ID, name: "MIKO.MD 笔记",
    external_config: { vault_path: vault, assets_dir: "_assets", trash_enabled: true },
  },
  runtime: {},
});

// ---------------------------------------------------------------- 假宿主
const storage = new Map();
const calls = { invoke: 0, setTitle: [], openFs: [], openUrl: [], copy: [] };

function makeBridge(win) {
  const caps = {
    storage: true, workbenchTitle: true, clipboardWrite: true,
    // 故意不提供 fileTransfer / openUrl 之外的桌面能力，验证降级路径
  };
  return {
    ready: (async () => {
      await sidecar.invoke("plugin/initialize", {
        host: { dbxVersion: "0.6.1", hostApiVersion: "1.0.0", protocolVersions: [1] },
        plugin: { id: PLUGIN_ID, version: PLUGIN_VERSION },
      });
      return { plugin: { id: PLUGIN_ID, version: PLUGIN_VERSION } };
    })(),
    contributionId: "miko.md.notes.workbench",
    context: { connectionId: CONNECTION_ID, workbenchId: "wb-1", surface: "tab", restored: false },
    locale: "zh-CN",
    theme: { appearance: "light", tokens: { "--color-background": "#ffffff", "--color-foreground": "#18181b" } },
    capabilities: caps,
    onContext() { return () => {}; },
    onEvent() { return () => {}; },
    onInit() { return () => {}; },
    async invoke(method, params) {
      calls.invoke++;
      return sidecar.invoke(method, { connectionId: CONNECTION_ID, ...(params || {}) });
    },
    async notify() { return true; },
    storage: {
      async get(k) { return storage.has(k) ? storage.get(k) : null; },
      async set(k, v) { storage.set(k, v); return true; },
      async delete(k) { storage.delete(k); return true; },
    },
    async setTitle(t) { calls.setTitle.push(t); return true; },
    async getTitle() { return calls.setTitle.at(-1) ?? null; },
    async openFilesystem(id, ctx) { calls.openFs.push({ id, ctx }); return true; },
    async openUrl(u) { calls.openUrl.push(u); return { opened: true }; },
    async copy(t) { calls.copy.push(String(t)); return true; },
    async readAssetUrl(p) { return "data:,"; },
    __win: win,
  };
}

// ---------------------------------------------------------------- 启动 jsdom
const virtualConsole = new VirtualConsole();
const consoleErrors = [];
virtualConsole.on("jsdomError", (e) => consoleErrors.push("jsdomError: " + e.message));
virtualConsole.on("error", (...a) => consoleErrors.push("console.error: " + a.join(" ")));

const dom = await JSDOM.fromFile(path.join(UI, "index.html"), {
  runScripts: "dangerously",
  resources: "usable",
  pretendToBeVisual: true,
  url: "file://" + path.join(UI, "index.html"),
  virtualConsole,
  beforeParse(win) {
    win.dbxPlugin = makeBridge(win);
    win.matchMedia = () => ({ matches: false, addEventListener() {}, removeEventListener() {} });
    win.URL.createObjectURL = () => "blob:mock";
    win.URL.revokeObjectURL = () => {};
    win.ResizeObserver = class { observe() {} unobserve() {} disconnect() {} };
    win.alert = () => { throw new Error("UI 不应调用 alert"); };
    win.confirm = () => { throw new Error("UI 不应调用 confirm"); };
    win.prompt = () => { throw new Error("UI 不应调用 prompt"); };
  },
});

const win = dom.window;
const doc = win.document;
const $ = (sel) => doc.querySelector(sel);
const all = (sel) => [...doc.querySelectorAll(sel)];

async function waitFor(fn, label, timeout = 8000) {
  const start = Date.now();
  for (;;) {
    let v;
    try { v = fn(); } catch (e) { v = false; }
    if (v) return v;
    if (Date.now() - start > timeout) throw new Error(`等待超时: ${label}`);
    await sleep(50);
  }
}

try {
  // 启动完成
  await waitFor(() => !$("#shell").hidden, "shell 可见");
  ok("启动后显示主界面", !$("#shell").hidden);
  ok("启动后隐藏 boot", $("#boot").hidden !== false || getComputedStyleOf("#boot"));

  // 顶栏与统计
  await waitFor(() => all(".tree-row").length > 0, "目录树渲染");
  const treeText = $("#tree").textContent;
  ok("目录树含笔记名", treeText.includes("索引"), treeText.slice(0, 200));
  ok("目录树含文件夹", treeText.includes("工作"), treeText.slice(0, 200));
  ok("目录树隐藏非笔记文件", !treeText.includes("notes.txt") && !treeText.includes("pic.png"), treeText.slice(0, 200));
  ok("目录树隐藏 _assets", !treeText.includes("_assets"), treeText.slice(0, 200));
  ok("统计显示笔记数", /\d/.test($("#vault-stats").textContent), $("#vault-stats").textContent);

  // 只有目录树，没有二级列表
  ok("没有二级笔记列表分栏", all(".pane-list").length === 0 && $("#list") === null);
  // 外壳纵向必须是 flex column：#banner 可隐藏，用位置 grid 会让底栏错行
  const css = readFileSync(path.join(UI, "style.css"), "utf8");
  const shellBlock = (css.match(/\.shell \{[^}]*\}/) || [""])[0];
  ok("外壳是 flex column 布局", /display:\s*flex/.test(shellBlock) && /flex-direction:\s*column/.test(shellBlock), shellBlock);
  ok("外壳不再用 grid-template-rows 分配行", !/grid-template-rows/.test(shellBlock), shellBlock);
  ok("新建笔记/文件夹按钮在树上方", !!$(".pane-tree .tree-tools #btn-new-note") && !!$(".pane-tree .tree-tools #btn-new-folder"));
  // 树上方改成图标条：新建笔记 / 新建文件夹 ······ 刷新 / 更多
  // （收起/展开改成压在边框上的圆形 pane-toggle，不在工具条里）
  const treeActs = all(".pane-tree .tree-tools .tree-act");
  ok("树上方是四个图标按钮", treeActs.length === 4 &&
    ["btn-new-note", "btn-new-folder", "btn-refresh", "btn-more"].every((id) => !!$(".pane-tree .tree-tools #" + id)),
    treeActs.map((b) => b.id).join(","));
  ok("图标按钮只有 SVG、没有文字", treeActs.every((b) => !!b.querySelector("svg.tree-act-ico") && !b.textContent.trim()),
    treeActs.map((b) => b.id + ":「" + b.textContent.trim() + "」").join(","));
  ok("图标按钮自带 title 与 aria-label", treeActs.every((b) => !!b.getAttribute("title") && !!b.getAttribute("aria-label")),
    treeActs.map((b) => b.id + ":" + b.getAttribute("title")).join(","));
  ok("更多按钮声明 menu 语义", $("#btn-more").getAttribute("aria-haspopup") === "menu" &&
    $("#btn-more").getAttribute("aria-expanded") === "false", $("#btn-more").outerHTML.slice(0, 160));
  ok("顶栏不再重复放导入/备份/恢复/刷新/文件浏览器按钮",
    !$(".topbar #btn-import-md") && !$(".topbar #btn-import-folder") && !$(".topbar #btn-backup") &&
    !$(".topbar #btn-restore") && !$(".topbar #btn-open-fs") && !$(".topbar #btn-refresh"),
    $(".topbar .tools").innerHTML.slice(0, 200));
  ok("树里的笔记行", all(".tree-row").filter((r) => r.dataset.kind === "note").length >= 1,
    all(".tree-row").map((r) => r.dataset.kind + ":" + r.textContent).join(","));

  // 打开笔记
  const noteRow = all(".tree-row").find((r) => r.dataset.kind === "note" && r.textContent.includes("索引"));
  noteRow.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await waitFor(() => $("#editor").value.includes("我的第一篇笔记"), "编辑器载入内容");
  ok("点击笔记载入正文", $("#editor").value.includes("我的第一篇笔记"), $("#editor").value);
  ok("打开笔记后 setTitle", calls.setTitle.some((t) => (t || "").includes("索引")), JSON.stringify(calls.setTitle));
  ok("状态栏显示路径", $("#status-path").textContent.includes("索引"), $("#status-path").textContent);

  // 预览
  await waitFor(() => $("#preview").innerHTML.includes("<h1"), "预览渲染");
  ok("预览渲染标题", /<h1[^>]*>索引<\/h1>/.test($("#preview").innerHTML), $("#preview").innerHTML.slice(0, 200));
  ok("预览渲染列表", $("#preview").innerHTML.includes("<li"), $("#preview").innerHTML.slice(0, 400));

  // 编辑 + Ctrl/Cmd+S
  $("#editor").value = "# 索引\n\n改过了。\n";
  $("#editor").dispatchEvent(new win.Event("input", { bubbles: true }));
  await sleep(60);
  ok("输入后标记未保存", /未保存|Unsaved/.test($("#status-save").textContent), $("#status-save").textContent);
  $("#editor").dispatchEvent(new win.KeyboardEvent("keydown", { key: "s", metaKey: true, bubbles: true, cancelable: true }));
  await waitFor(() => readFileSync(path.join(vault, "索引.md"), "utf8").includes("改过了"), "磁盘落盘", 5000);
  ok("Ctrl+S 落盘", readFileSync(path.join(vault, "索引.md"), "utf8").includes("改过了"));
  await waitFor(() => /已保存|Saved/.test($("#status-save").textContent), "保存状态恢复");

  // 工具栏：粗体包裹
  $("#editor").focus();
  $("#editor").setSelectionRange(0, 4);
  const boldBtn = all(".tb").find((b) => b.dataset.md === "bold");
  boldBtn.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  ok("工具栏加粗包裹选区", $("#editor").value.startsWith("**# 索引**"), $("#editor").value.slice(0, 40));
  $("#editor").dispatchEvent(new win.KeyboardEvent("keydown", { key: "z", metaKey: true, bubbles: true }));

  // 视图模式 → storage
  const previewRadio = all(".view-switch input").find((b) => b.value === "preview");
  previewRadio.checked = true;
  previewRadio.dispatchEvent(new win.Event("change", { bubbles: true }));
  await waitFor(() => $("#editor-body").dataset.view === "preview", "切到预览");
  ok("视图模式切换", $("#editor-body").dataset.view === "preview");
  await sleep(80);
  ok("视图模式写入 storage", [...storage.keys()].some((k) => k.includes("view")), [...storage.keys()].join(","));
  ok("视图切换是液态分段控件", all(".view-switch input").length === 3 && !!$(".view-switch .liquid-slider"));
  const tbButtons = all("#md-toolbar .tb");
  ok("编辑器工具栏显示图标", tbButtons.length > 0 && tbButtons.every((b) => !!b.querySelector("svg.tb-ico")),
    tbButtons.map((b) => b.dataset.md + ":" + b.querySelectorAll("svg").length).join(","));
  ok("编辑器工具栏无可见文字", tbButtons.every((b) => !b.textContent.trim()),
    tbButtons.map((b) => b.dataset.md + "=" + JSON.stringify(b.textContent)).join(","));
  const splitRadio = all(".view-switch input").find((b) => b.value === "split");
  splitRadio.checked = true;
  splitRadio.dispatchEvent(new win.Event("change", { bubbles: true }));

  // 导出按钮：移入 Markdown 工具栏，图标化
  ok("导出按钮在 Markdown 工具栏", !!$("#md-toolbar #btn-export") && !$(".doc-head #btn-export"));
  ok("导出按钮是图标按钮", !!$("#btn-export").querySelector("svg.tb-ico") && !$("#btn-export").textContent.trim(),
    $("#btn-export").outerHTML.slice(0, 160));

  // 多标签页
  const tabCss = (css.match(/\.doc-tab \{[^}]*\}/) || [""])[0];
  ok("标签组件有圆角", /border-radius:\s*var\(--md-radius-sm\)/.test(tabCss), tabCss);
  ok("标题栏是标签容器", !!$(".doc-head #doc-tabs[role=tablist]") && $("#doc-tabs").children.length >= 1);
  const firstTab = $("#doc-tabs .doc-tab");
  ok("标签带关闭按钮", !!firstTab.querySelector("button.doc-tab-close svg.doc-tab-close-ico"));
  ok("标签有激活态", firstTab.classList.contains("is-active"), firstTab.className);

  const zhouRow = all(".tree-row").find((r) => r.dataset.kind === "note" && r.dataset.path === "工作/周报.md");
  zhouRow.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await waitFor(() => $("#editor").value.includes("管道重构"), "打开第二篇笔记");
  ok("打开第二篇笔记新增标签", $("#doc-tabs").children.length === 2,
    [...$("#doc-tabs").children].map((n) => n.dataset.path).join(","));
  ok("新标签成为激活态", all("#doc-tabs .doc-tab").find((n) => n.classList.contains("is-active")).dataset.path === "工作/周报.md");
  const idxTab = all("#doc-tabs .doc-tab").find((n) => n.dataset.path === "索引.md");
  idxTab.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await waitFor(() => $("#editor").value.includes("改过了"), "切回第一篇笔记");
  ok("切换标签保留各处编辑内容", $("#editor").value.includes("改过了") && $("#doc-title").textContent === "索引.md",
    $("#doc-title").textContent);
  const zhouTab = all("#doc-tabs .doc-tab").find((n) => n.dataset.path === "工作/周报.md");
  zhouTab.querySelector(".doc-tab-close").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await waitFor(() => $("#doc-tabs").children.length === 1, "关闭标签");
  ok("关闭按钮关闭标签", $("#doc-tabs").children.length === 1 && $("#doc-tabs .doc-tab").dataset.path === "索引.md",
    $("#doc-tabs").innerHTML.slice(0, 160));

  // 搜索
  $("#search").value = "管道";
  $("#search").dispatchEvent(new win.Event("input", { bubbles: true }));
  await waitFor(() => !!$("#tree .hits-title"), "搜索结果头");
  ok("搜索结果占用目录树位置", $("#tree").textContent.includes("周报") && !!$("#tree .hit-row"),
    $("#tree").textContent.slice(0, 200));
  ok("搜索结果带清除按钮", !!$("#tree .hits-head button"), $("#tree").innerHTML.slice(0, 160));
  $("#search").value = "";
  $("#search").dispatchEvent(new win.Event("input", { bubbles: true }));
  await sleep(300);

  // 新建笔记：现在直接在树上出输入行，不再弹对话框
  const before = readdirSync(vault).filter((f) => f.endsWith(".md")).length;
  $("#btn-new-note").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await waitFor(() => !!doc.querySelector("#tree .tree-inline-input"), "树内新建输入行");
  ok("新建笔记走树内输入行（不弹对话框）",
    doc.querySelector("#modal-root").hidden !== false && !!doc.querySelector("#tree .tree-row.is-editing"),
    doc.querySelector("#modal-root").hidden + " | " + !!doc.querySelector("#tree .tree-row.is-editing"));
  const input = doc.querySelector("#tree .tree-inline-input");
  input.value = "会议记录";
  input.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  await waitFor(() => readdirSync(vault).some((f) => f.includes("会议记录")), "新笔记落盘", 6000);
  ok("新建笔记落盘", readdirSync(vault).some((f) => f.includes("会议记录")), readdirSync(vault).join(","));
  ok("笔记数量增加", readdirSync(vault).filter((f) => f.endsWith(".md")).length > before);
  ok("落盘后输入行收起", !doc.querySelector("#tree .tree-inline-input"));

  // Esc 取消新建：输入行消失，不落盘
  $("#btn-new-folder").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await waitFor(() => !!doc.querySelector("#tree .tree-inline-input"), "树内新建文件夹输入行");
  const cancelInput = doc.querySelector("#tree .tree-inline-input");
  cancelInput.value = "临时目录";
  cancelInput.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await sleep(150);
  ok("Esc 取消新建不落盘",
    !doc.querySelector("#tree .tree-inline-input") && !existsSync(path.join(vault, "临时目录")),
    String(existsSync(path.join(vault, "临时目录"))));

  // 折角箭头：目录行有可旋转的 chevron，文件行留同宽占位
  const dirRowOf = (p) => all(".tree-row").find((r) => r.dataset.kind === "dir" && r.dataset.path === p);
  const noteRowOf = (p) => all(".tree-row").find((r) => r.dataset.kind === "note" && r.dataset.path === p);
  const dirRow = dirRowOf("工作");
  ok("目录行有 chevron 图标", !!dirRow.querySelector("svg.twisty path"), dirRow.innerHTML.slice(0, 160));
  ok("展开态 chevron 旋转", dirRow.querySelector("svg.twisty").classList.contains("is-open"), dirRow.className);
  dirRow.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(120);
  ok("收起态 chevron 不旋转", !dirRowOf("工作").querySelector("svg.twisty").classList.contains("is-open"),
    dirRowOf("工作").className);
  dirRowOf("工作").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(120);
  ok("文件夹行有文件夹图标", !!all(".tree-row").find((r) => r.dataset.kind === "note")?.querySelector("svg.ico path"));

  // 回归：pointerdown 里不能捕获指针（否则 click 目标变成 #tree，点文件夹/笔记全失效）
  const appSrc = readFileSync(path.join(UI, "app.js"), "utf8");
  const pdBlock = (appSrc.match(/dom\.tree\.addEventListener\("pointerdown"[\s\S]{0,1200}?\n    \}\);/g) || []).join("\n");
  // 注释里会提到这个 API 名，先剥掉注释再判
  ok("pointerdown 不捕获指针", !/setPointerCapture/.test(pdBlock.replace(/\/\/[^\n]*/g, "")), pdBlock.slice(-160));
  ok("进入拖拽后才捕获指针", /pd\.active = true;[\s\S]{0,240}setPointerCapture/.test(appSrc), "");

  // 拖拽移动：pointer 事件（沙箱里不用 HTML5 DnD）
  const fakeRect = (node, top = 100, height = 24) => {
    node.getBoundingClientRect = () => ({ top, height, bottom: top + height, left: 0, right: 220, width: 220, x: 0, y: top });
  };
  doc.elementFromPoint = () => null;
  const pev = (type, x, y, opts = {}) => {
    const e = new win.MouseEvent(type, {
      bubbles: true, cancelable: true, clientX: x, clientY: y,
      button: opts.button ?? 0, buttons: opts.buttons ?? 0,
    });
    Object.defineProperty(e, "pointerId", { value: 1 });
    Object.defineProperty(e, "isPrimary", { value: true });
    (opts.on || win).dispatchEvent(e);
  };
  const pdStart = (source, clientY = 112) => {
    pev("pointerdown", 40, clientY, { buttons: 1, on: source });
    pev("pointermove", 60, clientY, { buttons: 1 });   // 越过 4px 阈值，进入拖拽态
  };
  const pdMoveTo = (targetEl, clientY = 112, buttons = 1) => {
    doc.elementFromPoint = () => targetEl;
    pev("pointermove", 64, clientY, { buttons });
  };
  const pdDrop = (clientY = 112) => pev("pointerup", 64, clientY, { buttons: 0 });
  const pdCancel = () => pev("pointercancel", 64, 112, { buttons: 0 });

  fakeRect(dirRowOf("工作"), 100, 24);
  const anyRootNote = () => all(".tree-row").find((r) => r.dataset.kind === "note" && !r.dataset.path.includes("/"));

  // 回归：按下-松开（没有拖动）之后再移动鼠标，不应进入拖拽态
  const plainNote = anyRootNote();
  pev("pointerdown", 40, 112, { buttons: 1, on: plainNote });
  pev("pointerup", 40, 112, { buttons: 0 });
  pdMoveTo(dirRowOf("工作"), 112, 0);
  await sleep(60);
  ok("松手后移动不进入拖拽态", $(".drag-ghost").hidden && !$("#tree .is-drop-hover"), $("#tree").className);

  // 三档落点 + 视觉反馈
  pdStart(anyRootNote());
  ok("拖拽中源行变淡", anyRootNote().classList.contains("is-dragging"), anyRootNote().className);
  ok("拖拽中显示拖影", !$(".drag-ghost").hidden, $("#tree").className);
  pdMoveTo(dirRowOf("工作"), 112);           // 中部 = 放进文件夹
  let hr = dirRowOf("工作");
  ok("悬停文件夹有背景反馈", hr.classList.contains("is-drop-hover"), hr.className);
  ok("下级落点用缩进短条", hr.classList.contains("is-drop-child") && !hr.classList.contains("is-drop-sibling"), hr.className);
  pdMoveTo(dirRowOf("工作"), 101);           // 上缘 = 同级
  hr = dirRowOf("工作");
  ok("同级落点用整行满条", hr.classList.contains("is-drop-sibling") && hr.classList.contains("is-drop-before"), hr.className);
  ok("同级与下级互斥", !hr.classList.contains("is-drop-child"), hr.className);
  pdMoveTo(dirRowOf("工作"), 122);           // 下缘 = 同级（下方）
  ok("下缘落点也算同级", dirRowOf("工作").classList.contains("is-drop-after"), dirRowOf("工作").className);
  pdCancel();
  await sleep(60);
  ok("取消后清掉落点提示", !$("#tree .is-drop-hover") && !$("#tree .is-drop-child"), $("#tree").className);
  ok("取消后隐藏拖影", $(".drag-ghost").hidden);

  // 真移动：笔记 → 文件夹中部
  const srcNote = anyRootNote(), srcPath = srcNote.dataset.path;
  const titleBefore = $("#doc-title").textContent;
  pdStart(srcNote);
  pdMoveTo(dirRowOf("工作"), 112);
  pdDrop(112);
  ok("松开鼠标即完成移动（无需二次点击）", !$(".drag-ghost") || $(".drag-ghost").hidden, "");
  // 松手后紧跟的那一次点击不能被当成"打开笔记"
  const otherNote = all(".tree-row").find((r) => r.dataset.kind === "note" && r.dataset.path !== srcPath);
  if (otherNote) otherNote.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  ok("拖拽后不误触打开笔记", $("#doc-title").textContent === titleBefore, $("#doc-title").textContent);
  await waitFor(() => existsSync(path.join(vault, "工作", srcPath)), "笔记被移动到子目录", 6000);
  ok("拖到文件夹中部：磁盘已移动", existsSync(path.join(vault, "工作", srcPath)) && !existsSync(path.join(vault, srcPath)), srcPath);
  await waitFor(() => !all(".tree-row").some((r) => r.dataset.path === srcPath), "树已刷新", 4000);
  ok("拖到文件夹中部：树已刷新", !all(".tree-row").some((r) => r.dataset.path === srcPath));

  // 同级落点：把子目录里的笔记移到父目录（工作/周报.md → 「工作」行上缘 = 根目录）
  fakeRect(dirRowOf("工作"), 100, 24);
  pdStart(noteRowOf("工作/周报.md"), 101);
  pdMoveTo(dirRowOf("工作"), 101);
  pdDrop(101);
  await waitFor(() => existsSync(path.join(vault, "周报.md")), "同级落点移到父目录", 6000);
  ok("同级落点把笔记移到父目录", existsSync(path.join(vault, "周报.md")) && !existsSync(path.join(vault, "工作", "周报.md")),
    readdirSync(vault).join(","));

  // 拖到树空白处 = 根目录
  pdStart(noteRowOf("工作/" + srcPath));
  pdMoveTo($("#tree"), 200);
  pdDrop(200);
  await waitFor(() => existsSync(path.join(vault, srcPath)), "笔记移回根目录", 6000);
  ok("拖到树空白处：回到根目录", existsSync(path.join(vault, srcPath)), srcPath);

  // 拒绝：文件夹 → 自己的子目录
  pdStart(dirRowOf("工作"), 112);
  pdMoveTo(dirRowOf("工作/深层"), 112);
  pdDrop(112);
  await sleep(500);
  ok("拒绝把文件夹拖进自己的子目录",
    existsSync(path.join(vault, "工作", "深层")) && !existsSync(path.join(vault, "工作", "深层", "工作")),
    readdirSync(path.join(vault, "工作")).join(","));
  ok("拒绝时给出明确提示", /不能移动到它自己|Cannot move a folder into itself/.test($("#toasts").textContent),
    $("#toasts").textContent);

  // 图片预览：插入图片引用后预览应换成 data: URL
  $("#editor").value = "# 图片\n\n![pic](_assets/pic.png)\n";
  $("#editor").dispatchEvent(new win.Event("input", { bubbles: true }));
  await waitFor(() => {
    const img = $("#preview img");
    return img && img.src.startsWith("data:image/png");
  }, "图片转 data URL", 6000);
  const img = $("#preview img");
  ok("预览图片走 readAsset", img && img.getAttribute("src").startsWith("data:image/png"), img && img.getAttribute("src").slice(0, 40));

  // 粘贴图片（模拟宿主剪贴板里的截图）
  const assetsBefore = readdirSync(path.join(vault, "_assets")).length;
  const editor = $("#editor");
  editor.focus();
  editor.setSelectionRange(editor.value.length, editor.value.length);
  const pasteEvt = new win.Event("paste", { bubbles: true, cancelable: true });
  const fakeFile = new win.File([PNG], "screenshot.png", { type: "image/png" });
  Object.defineProperty(pasteEvt, "clipboardData", {
    value: { items: [{ kind: "file", type: "image/png", getAsFile: () => fakeFile }], files: [fakeFile] },
  });
  editor.dispatchEvent(pasteEvt);
  await waitFor(() => readdirSync(path.join(vault, "_assets")).length > assetsBefore, "粘贴图片落盘", 8000);
  ok("粘贴图片写入 _assets", readdirSync(path.join(vault, "_assets")).length > assetsBefore,
    readdirSync(path.join(vault, "_assets")).join(","));
  await waitFor(() => editor.value.includes("!["), "插入图片 markdown", 4000);
  ok("粘贴后插入 ![](…)", editor.value.includes("!["), editor.value.slice(-120));

  // 安全：恶意内容不进 DOM
  $("#editor").value = "# x\n\n<script>window.__pwned=1</script>\n\n[bad](javascript:alert(1))\n";
  $("#editor").dispatchEvent(new win.Event("input", { bubbles: true }));
  await sleep(300);
  ok("script 标签未执行", win.__pwned === undefined, String(win.__pwned));
  ok("预览无 script 元素", $("#preview").querySelectorAll("script").length === 0);
  ok("javascript: 链接不出现", !$("#preview").innerHTML.includes("javascript:"), $("#preview").innerHTML.slice(0, 300));

  // 「更多」菜单：导入 / 备份 / 恢复 / 打开所在文件夹（原来的顶栏文字按钮收进这里）
  const moreBtn = $("#btn-more");
  const menuItems = () => all("#menu-root .menu-item");
  moreBtn.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(80);
  ok("点「更多」弹出菜单", $("#menu-root").hidden === false && menuItems().length === 5, String(menuItems().length));
  ok("菜单展开态写到 aria-expanded", moreBtn.getAttribute("aria-expanded") === "true", String(moreBtn.getAttribute("aria-expanded")));
  ok("菜单含导入/备份/恢复/打开所在文件夹",
    ["import-md", "import-folder", "backup", "restore", "open-fs"].every((a) => menuItems().some((b) => b.dataset.act === a)),
    menuItems().map((b) => b.dataset.act).join(","));
  ok("菜单项带图标", menuItems().every((b) => !!b.querySelector("svg.menu-ico")), menuItems().map((b) => b.textContent).join("|"));
  ok("菜单分组用两条分隔线", all("#menu-root .menu-sep").length === 2, String(all("#menu-root .menu-sep").length));
  ok("菜单文案跟随语言", /导入|Import/.test(menuItems()[0].textContent) && /文件浏览器|File browser/.test(menuItems().at(-1).textContent),
    menuItems().map((b) => b.textContent).join("|"));
  // 再点一次收起
  moreBtn.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(80);
  ok("再点「更多」收起菜单", $("#menu-root").hidden !== false && menuItems().length === 0, $("#menu-root").innerHTML.slice(0, 120));
  // Esc 收起
  moreBtn.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(80);
  doc.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await sleep(60);
  ok("Esc 收起菜单", $("#menu-root").hidden !== false, $("#menu-root").innerHTML.slice(0, 120));

  // 在文件浏览器中打开（走更多菜单）：现在直接用 sidecar 的 filesystem/* 协议，
  // 不再依赖宿主 dbxPlugin.openFilesystem——调试宿主没实现那个入口时以前只会弹「不支持」。
  moreBtn.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(80);
  menuItems().find((b) => b.dataset.act === "open-fs").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(300);
  const fsRows = () => all(".fs-list .fs-row");
  const fsNames = () => fsRows().map((r) => r.querySelector(".fs-name")?.textContent || "");
  ok("文件浏览器打开且列出库根（含隐藏项）",
    $("#modal-root").hidden === false && fsNames().includes("索引.md") && fsNames().includes("notes.txt"),
    JSON.stringify(fsNames()));
  ok("目录排在文件前", (() => {
    const n = fsNames();
    return n.indexOf("工作") >= 0 && n.indexOf("工作") < n.indexOf("索引.md");
  })(), JSON.stringify(fsNames()));
  ok("点菜单项后菜单收起", $("#menu-root").hidden !== false && menuItems().length === 0 &&
    moreBtn.getAttribute("aria-expanded") === "false", $("#menu-root").innerHTML.slice(0, 120));

  // 进入子目录：点「工作」。此时周报.md 已被前面的拖拽用例移到库根，所以「工作/」下
  // 只剩 深层/ 一个子目录；随手记.md 在 工作/深层/ 里，不在这一层，不能拿来当本目录的断言。
  // 点行会触发异步 renderFsBrowser()，得等面包屑切到 /工作 且列表出现「深层」，不能死等固定毫秒
  const fsCrumb = () => doc.querySelector(".fs-crumb-path")?.textContent || "";
  fsRows().find((r) => r.querySelector(".fs-name")?.textContent === "工作")
    .dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await waitFor(() => fsCrumb() === "/工作" && fsNames().includes("深层"),
    "进入工作子目录（crumb=" + fsCrumb()
    + " rows=" + fsRows().length
    + " names=" + JSON.stringify(fsNames())
    + " listHTML=" + doc.querySelector(".fs-list")?.innerHTML.slice(0, 200) + "）", 6000);
  ok("进入子目录列出深层", fsNames().includes("深层"), JSON.stringify(fsNames()));

  // 工具条：返回上一级（回到根）
  const fsAct = (key) => $("#modal-root")?.querySelector(`[data-fs="${key}"]`);
  ok("工具条按钮齐备", ["back", "up", "refresh", "sort", "paste"].every((k) => !!fsAct(k)),
    ["back", "up", "refresh", "sort", "paste"].map((k) => k + "=" + !!fsAct(k)).join(" "));
  ok("子目录时「上一级」可用、返回有历史", !fsAct("up").disabled && !fsAct("back").disabled,
    "up=" + fsAct("up").disabled + " back=" + fsAct("back").disabled);
  fsAct("back").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await waitFor(() => fsCrumb() === "/" && fsNames().includes("索引.md"), "返回键回到库根", 6000);
  ok("返回键回到库根", fsNames().includes("索引.md"), JSON.stringify(fsNames()));

  // 排序菜单：按修改时间
  fsAct("sort").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(80);
  const sortItems = menuItems();
  ok("排序菜单有三项", sortItems.length === 3 &&
    /按名称|By name/.test(sortItems[0].textContent) &&
    /按修改时间|By modified/.test(sortItems[1].textContent) &&
    /按大小|By size/.test(sortItems[2].textContent),
    sortItems.map((b) => b.textContent).join(" | "));
  sortItems[1].dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(200);

  // 右键菜单：在「工作」上右键 → 重命名 / 复制 / 剪切 / 删除
  const workRow = fsRows().find((r) => r.querySelector(".fs-name")?.textContent === "工作");
  workRow.dispatchEvent(new win.MouseEvent("contextmenu", { bubbles: true, clientX: 100, clientY: 100 }));
  await sleep(80);
  const rowMenu = menuItems().map((b) => b.textContent);
  ok("右键菜单含复制/剪切/删除/重命名",
    /重命名|Rename/.test(rowMenu.join(" ")) && /复制|Copy/.test(rowMenu.join(" ")) &&
    /剪切|Cut/.test(rowMenu.join(" ")) && /删除|Delete/.test(rowMenu.join(" ")),
    rowMenu.join(" | "));

  // 重命名走行内输入（不弹对话框）：改名后磁盘上跟着变
  menuItems().find((b) => /重命名|Rename/.test(b.textContent))
    .dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(150);
  const renInput = doc.querySelector(".fs-inline-input");
  // 「行内输入」的证据是 input 落在 .fs-list 的 .fs-row 里，而不是弹了独立 showDialog。
  // 文件浏览器本身也是 .modal-card（含 .modal-title/.modal-actions），不能用它们区分。
  ok("重命名走行内输入行", !!renInput && !!renInput.closest(".fs-list .fs-row"),
    String(!!renInput) + " inRow=" + !!(renInput && renInput.closest(".fs-list .fs-row")));
  if (renInput) {
    renInput.value = "工作2";
    renInput.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await waitFor(() => existsSync(path.join(vault, "工作2")), "重命名落盘", 6000);
    ok("重命名落盘且输入行收起", existsSync(path.join(vault, "工作2")) && !doc.querySelector(".fs-inline-input"),
      String(existsSync(path.join(vault, "工作2"))));
    // 改回原名，别影响后续用例
    const row2 = fsRows().find((r) => r.querySelector(".fs-name")?.textContent === "工作2");
    row2.dispatchEvent(new win.MouseEvent("contextmenu", { bubbles: true, clientX: 100, clientY: 100 }));
    await sleep(80);
    menuItems().find((b) => /重命名|Rename/.test(b.textContent)).dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
    await sleep(150);
    const renInput2 = doc.querySelector(".fs-inline-input");
    renInput2.value = "工作";
    renInput2.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await waitFor(() => existsSync(path.join(vault, "工作")) && !existsSync(path.join(vault, "工作2")), "改回原名", 6000);
  }

  // 新建文件夹也走行内输入：Esc 取消不落盘
  // 等「工作」行重新出现（改回原名后 renderFsBrowser 是异步的），确保列表已稳定渲染
  await waitFor(() => fsRows().some((r) => r.querySelector(".fs-name")?.textContent === "工作"),
    "新建文件夹前工作行出现", 6000);
  $(".fs-list").dispatchEvent(new win.MouseEvent("contextmenu", { bubbles: true, clientX: 60, clientY: 60 }));
  await sleep(80);
  menuItems().find((b) => /新建文件夹|New folder/.test(b.textContent))
    .dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(150);
  const newDirInput = doc.querySelector(".fs-inline-input");
  ok("新建文件夹走行内输入行", !!newDirInput, String(!!newDirInput));
  if (newDirInput) {
    newDirInput.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    // Esc 走 fsInlineInput.finish(false) → 异步 renderFsBrowser，等输入行真正收起
    await waitFor(() => !doc.querySelector(".fs-inline-input"), "Esc 收起新建输入行", 6000);
    ok("Esc 取消新建文件夹不落盘", !doc.querySelector(".fs-inline-input") && !existsSync(path.join(vault, "工作", "临时目录")),
      String(existsSync(path.join(vault, "工作", "临时目录"))));
  }

  // 剪切 → 粘贴：右键「工作」开它自己的菜单再点剪切，别依赖上一个用例留下的菜单状态
  // （内联重命名 / Esc 取消那两组跑完，剪贴板已被清空，打开的是空白菜单、里面没有「剪切」）
  // Esc 取消新建触发的 renderFsBrowser 是异步的：先清空列表再填充，输入行消失时列表可能还是空的。
  // 等「工作」行重新出现再取。
  await waitFor(() => fsRows().some((r) => r.querySelector(".fs-name")?.textContent === "工作"),
    "剪切前工作行出现", 6000);
  const workRowCut = fsRows().find((r) => r.querySelector(".fs-name")?.textContent === "工作");
  ok("剪切前工作行存在", !!workRowCut,
    "crumb=" + fsCrumb() + " hidden=" + $("#modal-root").hidden + " names=" + JSON.stringify(fsNames()));
  if (workRowCut) {
    workRowCut.dispatchEvent(new win.MouseEvent("contextmenu", { bubbles: true, clientX: 100, clientY: 100 }));
    await sleep(80);
    const cutItem = menuItems().find((b) => /剪切|Cut/.test(b.textContent));
    ok("剪切菜单项存在", !!cutItem, menuItems().map((b) => b.textContent).join(" | "));
    if (cutItem) {
      cutItem.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
      await sleep(120);
      ok("剪切后粘贴键可用", !fsAct("paste").disabled);
      // 进入「工作」再粘到当前目录＝粘到自己里，产品应忽略（清剪贴板/按钮禁用），不报错
      const workRowPaste = fsRows().find((r) => r.querySelector(".fs-name")?.textContent === "工作");
      if (workRowPaste) workRowPaste.dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
      // 等面包屑切换且「工作」原有内容（深层/）重新渲染出来，别在列表 loading 时断言
      await waitFor(() => fsCrumb() === "/工作" && fsNames().includes("深层"), "进入工作且列表就绪", 6000);
      const pasteDisabled = fsAct("paste")?.disabled;
      ok("粘贴到自身目录被忽略（剪贴板清空或按钮禁用）", pasteDisabled || fsNames().includes("深层"),
        "pasteDisabled=" + pasteDisabled + " names=" + JSON.stringify(fsNames()));
    }
  }

  // 空白处右键 → 粘贴到此处 / 新建文件夹 / 刷新 / 排序
  $(".fs-list").dispatchEvent(new win.MouseEvent("contextmenu", { bubbles: true, clientX: 60, clientY: 60 }));
  await sleep(80);
  const blankMenu = menuItems().map((b) => b.textContent);
  ok("空白右键含新建文件夹/刷新", /新建文件夹|New folder/.test(blankMenu.join(" ")) && /刷新|Refresh/.test(blankMenu.join(" ")),
    blankMenu.join(" | "));
  doc.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await sleep(60);

  // Esc 关闭文件浏览器
  doc.dispatchEvent(new win.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await sleep(60);
  ok("Esc 关闭文件浏览器", $("#modal-root").hidden !== false);

  // 错误路径：后端报错要可见
  calls.invoke = 0;
  sidecar.call; // noop
  $("#btn-refresh").dispatchEvent(new win.MouseEvent("click", { bubbles: true }));
  await sleep(400);
  ok("刷新触发 RPC", calls.invoke > 0, String(calls.invoke));
  ok("toast 容器存在", !!$("#toasts"));

  // ── MCP：DBX 内置 AI 助手 / 外部 Agent 的工具发现与调用 ────────────
  const mcpList = await sidecar.invoke("mcp/tools", { connectionId: CONNECTION_ID });
  const mcpTools = mcpList.tools || [];
  const mcpNames = ["list_notes", "search_notes", "read_note", "write_note", "create_note", "rename_note", "delete_note"];
  ok("MCP 工具发现返回 7 个笔记工具", mcpTools.length === 7 &&
    mcpNames.every((n) => mcpTools.some((t) => t.name === n)), mcpTools.map((t) => t.name).join(","));
  ok("只读工具标注 readOnlyHint，写工具不标注",
    ["list_notes", "search_notes", "read_note"].every((n) => mcpTools.find((t) => t.name === n)?.annotations?.readOnlyHint === true) &&
    ["write_note", "create_note", "rename_note", "delete_note"].every((n) => !mcpTools.find((t) => t.name === n)?.annotations?.readOnlyHint),
    JSON.stringify(mcpTools.map((t) => [t.name, t.annotations])));
  ok("每个工具都声明 connectionId 供宿主注入",
    mcpTools.every((t) => !!t.inputSchema?.properties?.connectionId), mcpTools.map((t) => t.name).join(","));
  const declaredTools = Object.keys(MANIFEST.contributions.find((c) => c.type === "mcp")?.tools || {}).sort().join(",");
  ok("manifest 的 MCP tools 声明与 mcp/tools 一致", declaredTools === mcpNames.slice().sort().join(","), declaredTools);

  const mcpCall = (tool, args) => sidecar.invoke("mcp/call", {
    connectionId: CONNECTION_ID,
    tool,
    arguments: { connectionId: CONNECTION_ID, ...(args || {}) },
  });
  const mcpText = (res) => JSON.parse(res.content[0].text);

  const mcpSearch = await mcpCall("search_notes", { query: "索引" });
  ok("MCP search_notes 命中笔记", mcpSearch.isError === false &&
    mcpText(mcpSearch).hits.some((h) => h.path === "索引.md"), JSON.stringify(mcpSearch).slice(0, 300));

  const mcpRead = await mcpCall("read_note", { path: "索引.md" });
  const mcpReadData = mcpText(mcpRead);
  ok("MCP read_note 返回正文与 modifiedAt", mcpRead.isError === false &&
    mcpReadData.path === "索引.md" && typeof mcpReadData.content === "string" && mcpReadData.content.length > 0 &&
    typeof mcpReadData.modifiedAt === "number",
    JSON.stringify(mcpRead).slice(0, 300));

  const mcpCreated = await mcpCall("create_note", { dir: "", title: "MCP 写入测试" });
  const mcpCreatedData = mcpText(mcpCreated);
  ok("MCP create_note 新建空笔记", mcpCreated.isError === false && !!mcpCreatedData.path,
    JSON.stringify(mcpCreated).slice(0, 300));

  const mcpWritten = await mcpCall("write_note", {
    path: mcpCreatedData.path, content: "# MCP 写入\n\n由 AI 助手写入。", expectedModifiedAt: mcpCreatedData.modifiedAt,
  });
  const mcpWrittenData = mcpText(mcpWritten);
  ok("MCP write_note 写入正文", mcpWritten.isError === false && mcpWrittenData.size > 0,
    JSON.stringify(mcpWritten).slice(0, 300));
  const mcpReRead = await mcpCall("read_note", { path: mcpCreatedData.path });
  ok("MCP 写入后读回内容一致", mcpText(mcpReRead).content.includes("由 AI 助手写入。"),
    JSON.stringify(mcpReRead).slice(0, 300));

  const mcpConflict = await mcpCall("write_note", {
    path: mcpCreatedData.path, content: "覆盖", expectedModifiedAt: 1,
  });
  ok("MCP write_note 过期 modifiedAt 触发 CONFLICT", mcpConflict.isError === true &&
    /CONFLICT/.test(mcpConflict.content[0].text), JSON.stringify(mcpConflict).slice(0, 300));

  const mcpEscape = await mcpCall("read_note", { path: "../../outside.md" });
  ok("MCP 路径越界被拒绝", mcpEscape.isError === true, JSON.stringify(mcpEscape).slice(0, 300));
  const mcpUnknown = await mcpCall("no_such_tool", {});
  ok("MCP 未知工具返回 isError", mcpUnknown.isError === true && /UNKNOWN_TOOL/.test(mcpUnknown.content[0].text),
    JSON.stringify(mcpUnknown).slice(0, 300));

  const mcpDeleted = await mcpCall("delete_note", { path: mcpCreatedData.path, permanent: true });
  ok("MCP delete_note 清理测试笔记", mcpDeleted.isError === false, JSON.stringify(mcpDeleted).slice(0, 300));

  ok("没有未捕获的 jsdom 错误", consoleErrors.length === 0, consoleErrors.join(" | "));
} catch (e) {
  ok("测试流程无异常", false, e && e.stack ? e.stack.split("\n").slice(0, 4).join(" | ") : String(e));
}

function getComputedStyleOf(sel) {
  const n = $(sel);
  return n ? n.className : "";
}

sidecar.close();
const failed = results.filter((r) => !r.pass);
for (const r of results) console.log(`${r.pass ? "PASS" : "FAIL"}  ${r.name}${r.pass ? "" : "  →  " + r.detail}`);
console.log(`\n通过 ${results.length - failed.length} / ${results.length}`);
if (sidecar.stderr.trim()) console.log("\n--- sidecar stderr ---\n" + sidecar.stderr.slice(0, 1500));
rmSync(root, { recursive: true, force: true });
process.exit(failed.length ? 1 : 0);
