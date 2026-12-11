// 制品审计：打开一个 .dbxp，检查"这个包能不能装、里面有没有不该有的东西"。
//
// 为什么要它，而不是只信 dbx-plugin package 的退出码：
//   · 打包成功 ≠ 装得上：manifest 的可执行入口写错、UI 入口引用的 css/js 没进包，
//     都要等用户装上白屏才发现；这里在发版前把包当"外部输入"重新审一遍。
//   · 包里混进 dev/、node_modules/、source map、.env 属于发布事故，必须拦住。
//   · checksums.json 是包自身的完整性清单，逐个文件核对 sha256，能抓出打包中途写入
//     不一致（例如构建产物被并发覆盖）的情况。
//   · artifact.json 的 size/sha256 必须与包的实际字节相符，否则商店同步会拒收；
//     `source.dirty=true` 说明是从脏工作树打出来的，不能当正式制品发布。
//
// 用法:
//   node dev/ci/check-package-contents.mjs <pkg.dbxp> [--expect-version X] [--expect-target T]
//                                          [--allow-dirty] [--expect-signed]
//
// 依赖 unzip（ubuntu runner 自带；Windows 上可用 Git Bash 的 unzip）。
import { execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const argv = process.argv.slice(2);
const flags = new Set(argv.filter((a) => a.startsWith("--")));
const positional = argv.filter((a) => !a.startsWith("--"));
const valueOf = (name, fallback = "") => {
  const i = argv.indexOf(name);
  return i >= 0 && argv[i + 1] ? argv[i + 1] : fallback;
};

const pkg = positional[0];
const expectVersion = valueOf("--expect-version");
const expectTarget = valueOf("--expect-target");
const allowDirty = flags.has("--allow-dirty");
const expectSigned = flags.has("--expect-signed");

const errors = [];
const warnings = [];
const fail = (message) => errors.push(message);
const warn = (message) => warnings.push(message);

if (!pkg) {
  console.error("用法: node dev/ci/check-package-contents.mjs <pkg.dbxp> [--expect-version X] [--expect-target T] [--allow-dirty] [--expect-signed]");
  process.exit(2);
}
if (!fs.existsSync(pkg)) {
  console.error(`找不到制品: ${pkg}`);
  process.exit(2);
}

function unzip(args) {
  // 包里有几 MB 的 Sidecar 二进制，默认 1 MiB 的 maxBuffer 会直接 ENOBUFS
  return execFileSync("unzip", args, { maxBuffer: 512 * 1024 * 1024, encoding: "utf8" });
}

/** 列出条目（目录条目以 / 结尾，去掉） */
function listEntries(file) {
  const raw = unzip(["-Z1", file]);
  return raw.split(/\r?\n/).map((line) => line.trim()).filter(Boolean).filter((name) => !name.endsWith("/"));
}

// 整包解到临时目录，之后一律从磁盘读。
// 不用 `unzip -p pkg <name>`：unzip 的成员参数是通配模式，条目名里出现 `[`、`*`
// 时（例如 app[1].js）会一次吐出多个文件拼在一起，校验和比对随即误报。
const sha256 = (bytes) => crypto.createHash("sha256").update(bytes).digest("hex");

let entries;
try {
  entries = listEntries(pkg);
} catch (error) {
  console.error(`[error] 打不开制品（不是有效 zip？）: ${error.message}`);
  process.exit(1);
}
const entrySet = new Set(entries);

/* ── 0. 条目路径合法：必须在解包之前判定 ─────────────── */
// 不同版本的 unzip 对 `../` 条目的处理不一致（有的剥离、有的直接写出去），
// 把安全边界交给工具的版本差异是不行的。这里先看清单，命中就直接退出、不碰磁盘。
const unsafeEntries = entries.filter((entry) => {
  const segments = entry.split("/");
  return entry.startsWith("/") || segments.includes("..") || /^[A-Za-z]:/.test(entry) || entry.includes("\\");
});
if (unsafeEntries.length) {
  for (const entry of unsafeEntries) console.error(`[error] 条目路径非法（疑似路径穿越）: ${entry}`);
  console.error(`FAIL — ${unsafeEntries.length} 个非法条目，拒绝解包`);
  process.exit(1);
}

const stage = fs.mkdtempSync(path.join(os.tmpdir(), "dbxp-audit-"));
process.on("exit", () => fs.rmSync(stage, { recursive: true, force: true }));
try {
  unzip(["-q", "-o", pkg, "-d", stage]);
} catch (error) {
  console.error(`[error] 解包失败: ${(error.stderr || error.message || "").toString().trim()}`);
  process.exit(1);
}
// 解包后核对：解出来的文件必须全部落在 stage 内，且与清单一一对应。
// 这一层是兜底——路径校验在上面已拦过，但如果 unzip 自己有奇怪行为，这里还能发现。
const stageRoot = path.resolve(stage) + path.sep;
const outside = [];
const walkStage = (dir) => {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, e.name);
    if (e.isDirectory()) { walkStage(full); continue; }
    if (!path.resolve(full).startsWith(stageRoot)) outside.push(full);
  }
};
walkStage(stage);
if (outside.length) {
  for (const file of outside) console.error(`[error] 解包后文件落在临时目录之外: ${file}`);
  console.error("FAIL — 解包越界");
  process.exit(1);
}

const staged = (name) => {
  const full = path.resolve(stage, ...name.split("/"));
  if (!full.startsWith(stageRoot)) throw new Error(`条目路径越界: ${name}`);
  return full;
};
const readText = (name) => fs.readFileSync(staged(name), "utf8");
const readBytes = (name) => fs.readFileSync(staged(name));

/* ── 1. manifest 身份与入口 ─────────────────────────── */
if (!entrySet.has("manifest.json")) {
  fail("包里没有 manifest.json");
}
let manifest = null;
if (entrySet.has("manifest.json")) {
  try {
    manifest = JSON.parse(readText("manifest.json"));
  } catch (error) {
    fail(`manifest.json 不是合法 JSON: ${error.message}`);
  }
}

if (manifest) {
  for (const key of ["id", "name", "version", "publisher"]) {
    if (typeof manifest[key] !== "string" || !manifest[key].trim()) fail(`manifest.json 缺字段 '${key}'`);
  }
  if (expectVersion && manifest.version !== expectVersion) {
    fail(`版本不符：包内 ${manifest.version}，期望 ${expectVersion}`);
  }
  if (!/^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$/.test(manifest.version || "")) {
    fail(`manifest.version 不是语义化版本: ${manifest.version}`);
  }

  const backend = (manifest.entrypoints && manifest.entrypoints.backend) || {};
  const executable = backend.executable;
  if (!executable) {
    fail("manifest 缺 entrypoints.backend.executable");
  } else {
    if (!entrySet.has(executable)) fail(`可执行入口不在包里: ${executable}`);
    if (!/^bin\/[a-z0-9-]+\//.test(executable)) fail(`可执行入口不在 bin/<target>/ 下: ${executable}`);
    if (expectTarget && !executable.startsWith(`bin/${expectTarget}/`)) {
      fail(`可执行入口与目标平台不符：${executable}（期望 bin/${expectTarget}/）`);
    }
  }

  const ui = (manifest.entrypoints && manifest.entrypoints.ui) || {};
  const uiEntry = ui.entry;
  if (!uiEntry) {
    fail("manifest 缺 entrypoints.ui.entry");
  } else if (!entrySet.has(uiEntry)) {
    fail(`UI 入口不在包里: ${uiEntry}`);
  } else {
    // UI 入口里引用的本地资源必须都在包里，否则装上就是白屏 + 404
    const html = readText(uiEntry);
    const refs = [...html.matchAll(/(?:src|href)\s*=\s*"([^"]+)"/g)].map((m) => m[1]);
    for (const ref of refs) {
      if (/^(?:https?:|data:|mailto:|#)/.test(ref)) continue;
      const target = path.posix.normalize(path.posix.join(path.posix.dirname(uiEntry), ref));
      if (!entrySet.has(target)) fail(`${uiEntry} 引用的 ${ref} 不在包里（应为 ${target}）`);
    }
  }
}

/* ── 2. 不该出现在制品里的东西 ───────────────────────── */
const FORBIDDEN = [
  { pattern: /(^|\/)node_modules\//, reason: "开发依赖" },
  { pattern: /(^|\/)\.git\//, reason: "版本库元数据" },
  { pattern: /(^|\/)dev\//, reason: "开发脚本与测试" },
  { pattern: /\.map$/, reason: "source map" },
  { pattern: /(^|\/)\.env(?:\.|$)/, reason: "环境变量文件" },
  { pattern: /(^|\/)\.DS_Store$/, reason: "macOS 垃圾文件" },
  { pattern: /^dist\//, reason: "构建产物目录" },
  { pattern: /\.(?:log|tmp|bak)$/, reason: "临时/日志文件" },
];
for (const entry of entries) {
  for (const rule of FORBIDDEN) {
    if (rule.pattern.test(entry)) fail(`制品里不该有${rule.reason}: ${entry}`);
  }
}
const hasSignature = entrySet.has("signature.json");
if (expectSigned && !hasSignature) fail("期望已签名，但包里没有 signature.json");
if (!expectSigned && hasSignature) fail("候选包必须未签名，但包里有 signature.json");

/* ── 3. checksums.json 逐文件核对 ─────────────────────── */
if (!entrySet.has("checksums.json")) {
  warn("包里没有 checksums.json，跳过完整性清单核对");
} else {
  let checksums = null;
  try {
    checksums = JSON.parse(readText("checksums.json"));
  } catch (error) {
    fail(`checksums.json 不是合法 JSON: ${error.message}`);
  }
  if (checksums) {
    if (checksums.algorithm !== "sha256") fail(`checksums.algorithm 应为 sha256，实际 ${checksums.algorithm}`);
    const listed = checksums.files || {};
    for (const [name, expected] of Object.entries(listed)) {
      if (!entrySet.has(name)) {
        fail(`checksums.json 列出的文件不在包里: ${name}`);
        continue;
      }
      const actual = sha256(readBytes(name));
      if (actual !== String(expected).toLowerCase()) {
        fail(`校验和不符: ${name}（清单 ${String(expected).slice(0, 12)}… 实际 ${actual.slice(0, 12)}…）`);
      }
    }
    // 反向：包里的每个文件都该被清单覆盖（checksums.json 自己除外）。
    // 用 Set 而不是 `entry in listed`：后者会沿原型链命中原生属性，
    // 名为 "toString"/"constructor" 的条目会被误判为"已覆盖"，反向核对形同虚设。
    const listedNames = new Set(Object.keys(listed));
    for (const entry of entries) {
      if (entry === "checksums.json") continue;
      if (!listedNames.has(entry)) fail(`包里有文件没进 checksums.json 清单: ${entry}`);
    }
  }
}

/* ── 4. 兄弟 artifact.json 与包实际字节一致 ───────────── */
const artifactFile = pkg.replace(/\.dbxp$/, ".artifact.json");
if (!fs.existsSync(artifactFile)) {
  fail(`缺少配套的 ${path.basename(artifactFile)}（商店同步需要它）`);
} else {
  let artifact = null;
  try {
    artifact = JSON.parse(fs.readFileSync(artifactFile, "utf8"));
  } catch (error) {
    fail(`${path.basename(artifactFile)} 不是合法 JSON: ${error.message}`);
  }
  if (artifact) {
    const bytes = fs.readFileSync(pkg);
    const digest = sha256(bytes);
    if (artifact.size !== bytes.length) fail(`artifact.size=${artifact.size}，实际 ${bytes.length} 字节`);
    if (String(artifact.sha256 || "").toLowerCase() !== digest) {
      fail(`artifact.sha256 与包不符（记录 ${String(artifact.sha256).slice(0, 12)}… 实际 ${digest.slice(0, 12)}…）`);
    }
    if (expectTarget && artifact.target !== expectTarget) {
      fail(`artifact.target=${artifact.target}，期望 ${expectTarget}`);
    }
    if (artifact.signingKeyId !== undefined) fail("候选包不能声明 signingKeyId");
    const dirty = Boolean(artifact.source && artifact.source.dirty);
    if (dirty && !allowDirty) fail("artifact 记录 source.dirty=true：正式制品必须从干净的工作树构建");
    if (dirty && allowDirty) warn("artifact 记录 source.dirty=true（已用 --allow-dirty 放行）");
    if (!artifact.source || !artifact.source.revision) warn("artifact 缺少 source.revision，无法追溯构建来源");
  }
}

/* ── 汇总 ───────────────────────────────────────────── */
for (const message of warnings) console.warn(`[warn]  ${message}`);
for (const message of errors) console.error(`[error] ${message}`);
if (!errors.length) {
  console.log(`OK — ${path.basename(pkg)} 通过（${entries.length} 个条目，${manifest ? `${manifest.id}@${manifest.version}` : "无 manifest"}，${warnings.length} warning）`);
  process.exit(0);
}
console.error(`FAIL — ${errors.length} error`);
process.exit(1);
