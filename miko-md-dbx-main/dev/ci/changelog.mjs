// 生成版本变更记录：把 Conventional Commits 归组，输出 Markdown。
//
// 为什么要单独一个脚本，而不是在 workflow 里内联 shell：
//   · 发版日志要能本地复现（`node dev/ci/changelog.mjs --to HEAD`），不然只能靠发版失败来调试；
//   · 归组规则、跳过规则、不兼容变更的识别都在这里一处定义，Release Notes 与 CHANGELOG 复用同一份；
//   · 纯 git + 标准库，不依赖网络与第三方包。
//
// 归组：feat 新功能 / fix 修复 / perf 性能 / refactor 重构 / docs 文档 / test 测试 /
//       build 构建 / ci 持续集成 / style 样式 / revert 回滚 / chore 杂项
// 不兼容变更：`type!:` 或正文里出现 `BREAKING CHANGE:`（单独置顶一节）
// 跳过：合并提交、`chore(release)` 版本号提交、带 `[skip ci]` 的提交
//
// 用法:
//   node dev/ci/changelog.mjs --to v0.1.4                      # 上一个 tag 到 v0.1.4
//   node dev/ci/changelog.mjs --from v0.1.3 --to HEAD
//   node dev/ci/changelog.mjs --to HEAD --version 0.1.4 --out CHANGELOG.md --all
//   node dev/ci/changelog.mjs --to HEAD --format json
import { spawnSync } from "node:child_process";
import fs from "node:fs";

const GROUPS = [
  { key: "feat", title: "新功能" },
  { key: "fix", title: "修复" },
  { key: "perf", title: "性能" },
  { key: "refactor", title: "重构" },
  { key: "docs", title: "文档" },
  { key: "test", title: "测试" },
  { key: "build", title: "构建" },
  { key: "ci", title: "持续集成" },
  { key: "style", title: "样式" },
  { key: "revert", title: "回滚" },
  { key: "chore", title: "杂项" },
];
const GROUP_TITLE = new Map(GROUPS.map((g) => [g.key, g.title]));
const SKIP_TYPES = new Set(["chore"]);
const FIELD = "\u001f";
const RECORD = "\u001e";

function parseArgs(argv) {
  const opts = { from: "", to: "HEAD", version: "", out: "", format: "markdown", all: false, repo: "." };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--all") opts.all = true;
    else if (arg === "--from") opts.from = argv[++i] || "";
    else if (arg === "--to") opts.to = argv[++i] || "HEAD";
    else if (arg === "--version") opts.version = argv[++i] || "";
    else if (arg === "--out") opts.out = argv[++i] || "";
    else if (arg === "--format") opts.format = argv[++i] || "markdown";
    else if (arg === "--repo") opts.repo = argv[++i] || ".";
    else if (arg === "-h" || arg === "--help") { printHelp(); process.exit(0); }
    else { console.error(`未知参数: ${arg}`); process.exit(2); }
  }
  return opts;
}

function printHelp() {
  console.log(`用法: node dev/ci/changelog.mjs [--from <ref>] [--to <ref>] [--version X] [--out file] [--all] [--format markdown|json]

  --from <ref>    起点（不含），留空则自动取 --to 之前最近的一个 tag
  --to <ref>      终点（含），默认 HEAD
  --version X     标题里用的版本号，留空则从 tag 名推断（去 v 前缀）
  --out <file>    写文件而不是 stdout
  --all           生成从第一个提交到 --to 的完整历史（给 CHANGELOG.md 用）
  --format        输出 markdown（默认）或 json`);
}

function git(repo, args) {
  const result = spawnSync("git", ["-C", repo, ...args], { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 });
  if (result.error) throw new Error(`git ${args.join(" ")} 执行失败: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`git ${args.join(" ")} 失败: ${(result.stderr || "").trim()}`);
  return result.stdout;
}

const HEADER_RE = /^(?<type>[a-zA-Z]+)(?:\((?<scope>[^)]*)\))?(?<breaking>!)?:\s*(?<subject>.+)$/;
// footer 里顶格的 BREAKING CHANGE（m：按行首匹配）。两处判定共用，避免规则漂移。
const BREAKING_RE = /^BREAKING[ -]CHANGE:/m;

function parseCommit(raw) {
  // 字段顺序与 collect() 的 --format 一致：%h、%s、%b
  const [short, subject, body] = raw.split(FIELD);
  if (!subject) return null;
  if (/\[skip ci\]/i.test(subject)) return null;
  const text = subject.trim();
  // git 默认的 revert 提交长这样：Revert "feat: xxx"，不带 type 前缀；
  // 不识别的话它会掉进"杂项"，变更记录里就看不到"回滚了什么"。
  const revertMatch = /^Revert\s+"(.+)"$/.exec(text);
  if (revertMatch) {
    return { short, type: "revert", scope: "", subject: `回滚 ${revertMatch[1]}`, breaking: false };
  }
  const match = HEADER_RE.exec(text);
  if (!match) {
    // 不合规的提交照样进变更记录，落到杂项里，别让它们从日志里消失。
    // 不兼容判定与规范提交用同一个锚点正则，避免两处规则不一致。
    return { short, type: "chore", scope: "", subject: text, breaking: BREAKING_RE.test(body || "") };
  }
  const { type, scope, breaking, subject: rest } = match.groups;
  const lowerType = type.toLowerCase();
  // 不兼容变更的判定按 Conventional Commits 的规则：头部有 `!`，或 footer 里有
  // 顶格的 `BREAKING CHANGE:` / `BREAKING-CHANGE:`。
  // 不测主题行正文：`docs: explain BREAKING CHANGE: syntax` 这种提交只是在"提到"
  // 它，不该被提升成不兼容变更。
  const isBreaking = Boolean(breaking) || BREAKING_RE.test(body || "");
  // 发版自己的版本号提交不进日志（否则每个版本都会有一条"版本号"噪音）
  if (lowerType === "chore" && (scope || "").toLowerCase() === "release") return null;
  return { short, type: GROUP_TITLE.has(lowerType) ? lowerType : "chore", scope: scope || "", subject: rest.trim(), breaking: isBreaking };
}

function previousTag(repo, to) {
  const result = spawnSync("git", ["-C", repo, "describe", "--tags", "--abbrev=0", `${to}^`], { encoding: "utf8" });
  if (result.status !== 0) return "";
  return (result.stdout || "").trim();
}

/**
 * 把 ref 解析成 SHA 再用。
 * 直接把用户传来的 ref 拼进 git 参数里，`--to --all` 这种值会被 git 当选项吃掉
 * （不是注入命令，但会让范围解析结果莫名其妙）。解析成 SHA 后参数一定安全。
 */
function resolveRef(repo, ref) {
  const result = spawnSync("git", ["-C", repo, "rev-parse", "--verify", "--quiet", `${ref}^{commit}`], { encoding: "utf8" });
  if (result.status !== 0) return "";
  return (result.stdout || "").trim();
}

function collect(repo, from, to) {
  const range = from ? `${from}..${to}` : to;
  const format = ["%h", "%s", "%b"].join(FIELD) + RECORD;
  const out = git(repo, ["log", "--no-merges", `--format=${format}`, range, "--"]);
  return out
    .split(RECORD)
    .map((chunk) => chunk.replace(/^\n+/, ""))
    .filter((chunk) => chunk.trim())
    .map((chunk) => parseCommit(chunk.replace(/\n+$/, "")))
    .filter(Boolean);
}

function render(commits, { version, from, to, toLabel, date }) {
  // from 可能是 40 位 SHA（解析过），显示时缩成 7 位；to 用调用方给的原始 ref 名
  const fromLabelOf = (sha) => (/^[0-9a-f]{40}$/.test(sha) ? sha.slice(0, 7) : sha);
  const breaking = commits.filter((c) => c.breaking);
  const groups = new Map();
  for (const commit of commits) {
    if (commit.breaking) continue;             // 不兼容变更单独置顶，不在分组里重复
    if (!groups.has(commit.type)) groups.set(commit.type, []);
    groups.get(commit.type).push(commit);
  }

  const lines = [];
  const scopeLabel = version ? `${version}` : (toLabel || to || "HEAD");
  lines.push(`## ${scopeLabel} — ${date}`);
  lines.push("");
  if (from) {
    // 显示用短标签：解析成 SHA 是为了给 git 用，写进文档会是一长串十六进制
    const fromLabel = fromLabelOf(from);
    lines.push(`> 变更范围：\`${fromLabel}..${toLabel}\``);
    lines.push("");
  }
  if (!commits.length) {
    lines.push("本次没有用户可见的变更。");
    lines.push("");
    return lines.join("\n");
  }
  if (breaking.length) {
    lines.push("### 不兼容变更");
    lines.push("");
    for (const c of breaking) lines.push(`- ${formatCommit(c)}`);
    lines.push("");
  }
  for (const group of GROUPS) {
    const items = groups.get(group.key);
    if (!items || !items.length) continue;
    lines.push(`### ${group.title}`);
    lines.push("");
    for (const c of items) lines.push(`- ${formatCommit(c)}`);
    lines.push("");
  }
  return lines.join("\n");
}

function formatCommit(commit) {
  const scope = commit.scope ? `**${commit.scope}**: ` : "";
  return `${scope}${commit.subject} (${commit.short})`;
}

function main() {
  const opts = parseArgs(process.argv.slice(2));
  const repo = opts.repo;
  const toRaw = opts.to;
  let to = toRaw;
  let from = opts.from;

  // 先把 --to 解析成 SHA：下面的 previousTag 与范围拼接都依赖它，越早定死越安全
  const toSha = resolveRef(repo, toRaw);
  if (!toSha) {
    console.error(`[error] 无法解析 --to "${toRaw}"（不是有效的 ref？）`);
    process.exit(1);
  }
  to = toSha;

  if (opts.all) {
    from = "";                                    // 显式完整历史
  } else if (opts.from) {
    const fromSha = resolveRef(repo, opts.from);
    if (!fromSha) {
      console.error(`[error] 无法解析 --from "${opts.from}"`);
      process.exit(1);
    }
    from = fromSha;
  } else {
    from = previousTag(repo, to);
  }

  let commits;
  try {
    commits = collect(repo, from, to);
  } catch (error) {
    console.error(`[error] ${error.message}`);
    process.exit(1);
  }

  // 标题里的版本号用未解析的 ref 名（SHA 会是 40 位十六进制，不适合当标题）
  let version = opts.version;
  if (!version && /^v?\d+\.\d+\.\d+/.test(toRaw)) version = toRaw.replace(/^v/, "");

  const date = new Date().toISOString().slice(0, 10);
  if (opts.format === "json") {
    const payload = { version, from: opts.from || from, to: toRaw, date, commits };
    const text = JSON.stringify(payload, null, 2) + "\n";
    if (opts.out) fs.writeFileSync(opts.out, text);
    else process.stdout.write(text);
    return;
  }

  const label = { version, from: opts.from || from, to: toRaw, toLabel: toRaw, date };
  const text = render(commits, label);
  if (opts.out) {
    fs.writeFileSync(opts.out, text);
    console.log(`已生成 ${opts.out}（${commits.length} 条提交）`);
  } else {
    process.stdout.write(text);
  }
}

main();
