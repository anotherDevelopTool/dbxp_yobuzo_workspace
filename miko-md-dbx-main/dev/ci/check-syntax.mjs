// 代码检查（不依赖任何 node_modules）：语法 + 清单一致性 + 静态引用完整性。
//
// 这些是"能便宜地跑、又能真的抓到错"的检查，push main 与发版前都会跑：
//   · 所有 .js/.mjs/.cjs 能被 node 解析（`node --check`，不执行）
//   · 所有 JSON 能解析（含 manifest.json / .dbx-store.json / dev/package*.json）
//   · manifest.json ↔ 仓库真实文件：图标、UI 入口、UI 入口里引用的 css/js
//   · manifest.json ↔ backend/main.go 的 pluginVersion：两处不一致时插件装得上但
//     握手会报 IDENTITY_MISMATCH，必须在合入前拦住（bump-release.sh 之外的第二道闸）
//   · 包里不该出现的开发残留（source map / .env / node_modules 之类）出现在源码树里时给警告
//
// 用法: node dev/ci/check-syntax.mjs [--root .]
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const args = process.argv.slice(2);
const rootArg = args.indexOf("--root");
const ROOT = path.resolve(rootArg >= 0 ? args[rootArg + 1] : ".");

const SKIP_DIRS = new Set([".git", "node_modules", "dist", "bin", "release-assets", ".dbx-dev", ".obsidian"]);
const SKIP_DIR_PREFIXES = ["dev/.preview", "dev/.tmp"];
const errors = [];
const warnings = [];
const fail = (message) => errors.push(message);
const warn = (message) => warnings.push(message);

const rel = (p) => path.relative(ROOT, p).split(path.sep).join("/");

function walk(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    const relPath = rel(full);
    if (entry.isDirectory()) {
      if (SKIP_DIRS.has(entry.name)) continue;
      if (SKIP_DIR_PREFIXES.some((prefix) => relPath === prefix || relPath.startsWith(prefix + "/"))) continue;
      walk(full, out);
      continue;
    }
    if (entry.isFile()) out.push(full);
  }
  return out;
}

const files = walk(ROOT);

/* ── 1. JS 语法 ─────────────────────────────────────── */
let jsCount = 0;
for (const file of files) {
  if (!/\.(?:js|mjs|cjs)$/.test(file)) continue;
  jsCount++;
  const result = spawnSync(process.execPath, ["--check", file], { encoding: "utf8" });
  if (result.status !== 0) {
    const detail = (result.stderr || result.stdout || "").trim().split("\n").slice(0, 4).join(" | ");
    fail(`${rel(file)} 语法错误: ${detail}`);
  }
}

/* ── 2. JSON 可解析 ─────────────────────────────────── */
const jsonFiles = files.filter((file) => file.endsWith(".json"));
let jsonCount = 0;
const parsed = new Map();
for (const file of jsonFiles) {
  try {
    parsed.set(rel(file), JSON.parse(fs.readFileSync(file, "utf8")));
    jsonCount++;
  } catch (error) {
    fail(`${rel(file)} 不是合法 JSON: ${error.message}`);
  }
}

/* ── 3. manifest 与仓库真实文件对得上 ───────────────── */
const manifestPath = path.join(ROOT, "manifest.json");
const manifest = parsed.get("manifest.json");
if (!manifest) {
  fail("缺少 manifest.json");
} else {
  for (const key of ["id", "name", "version", "publisher", "description"]) {
    if (typeof manifest[key] !== "string" || !manifest[key].trim()) fail(`manifest.json 缺少必需字段 '${key}'`);
  }
  if (!/^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$/.test(manifest.version || "")) {
    fail(`manifest.json version 不是语义化版本: ${manifest.version}`);
  }
  if (manifest.icon && !fs.existsSync(path.join(ROOT, manifest.icon))) {
    fail(`manifest.json icon 指向的文件不存在: ${manifest.icon}`);
  }
  const ui = manifest.entrypoints && manifest.entrypoints.ui;
  if (!ui || !ui.entry) {
    fail("manifest.json 缺少 entrypoints.ui.entry");
  } else if (!fs.existsSync(path.join(ROOT, ui.entry))) {
    fail(`UI 入口不存在: ${ui.entry}`);
  }
}

/* ── 4. UI 入口里的本地引用都存在（打包后才不会白屏） ── */
const uiEntry = manifest && manifest.entrypoints && manifest.entrypoints.ui && manifest.entrypoints.ui.entry;
if (uiEntry && fs.existsSync(path.join(ROOT, uiEntry))) {
  const html = fs.readFileSync(path.join(ROOT, uiEntry), "utf8");
  const refs = [...html.matchAll(/(?:src|href)\s*=\s*"([^"]+)"/g)].map((m) => m[1]);
  for (const ref of refs) {
    if (/^(?:https?:|data:|mailto:|#)/.test(ref)) continue;
    const target = path.resolve(path.dirname(path.join(ROOT, uiEntry)), ref);
    if (!fs.existsSync(target)) fail(`${uiEntry} 引用的文件不存在: ${ref}`);
  }
  if (!refs.length) warn(`${uiEntry} 没有任何本地资源引用，确认是不是漏了 css/js`);
}

/* ── 5. manifest.version ↔ backend/main.go pluginVersion ── */
const goMain = path.join(ROOT, "backend", "main.go");
if (manifest && fs.existsSync(goMain)) {
  const source = fs.readFileSync(goMain, "utf8");
  const match = /pluginVersion\s*=\s*"([^"]+)"/.exec(source);
  if (!match) {
    warn("backend/main.go 里找不到 pluginVersion 字面量，跳过版本一致性检查");
  } else if (match[1] !== manifest.version) {
    fail(`版本不一致：manifest.json=${manifest.version} 但 backend/main.go pluginVersion=${match[1]}（握手会报 IDENTITY_MISMATCH）`);
  }
}

/* ── 6. 源码树里的开发残留 ───────────────────────────── */
for (const file of files) {
  const relPath = rel(file);
  if (/\.map$/.test(relPath)) warn(`源码树里有 source map: ${relPath}`);
  if (/(^|\/)\.env(?:\.|$)/.test(relPath)) warn(`源码树里有 .env 文件: ${relPath}`);
}

for (const message of warnings) console.warn(`[warn]  ${message}`);
for (const message of errors) console.error(`[error] ${message}`);
if (!errors.length) {
  console.log(`OK — 语法检查 ${jsCount} 个 JS / ${jsonCount} 个 JSON，清单一致性通过（${warnings.length} warning）`);
  process.exit(0);
}
console.error(`FAIL — ${errors.length} error`);
process.exit(1);
