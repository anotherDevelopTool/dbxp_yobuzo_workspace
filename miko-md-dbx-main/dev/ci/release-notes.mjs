// 组装 Release 正文：安装说明 + 版本变更记录 + 各平台产物表 + 校验命令。
//
// 为什么从 workflow 的 heredoc 搬到这里：inline bash 拼 Markdown 一旦出错只能在
// 发版时才发现；拆成脚本后可以本地 `node dev/ci/release-notes.mjs ...` 直接看结果。
//
// 用法:
//   node dev/ci/release-notes.mjs --candidates release-assets/release-candidates.json \
//        --changelog changelog.md --version 0.1.4 [--out release-notes.md]
//        [--repo <owner/name>] [--tag v0.1.4]
import fs from "node:fs";

const argv = process.argv.slice(2);
const valueOf = (name, fallback = "") => {
  const i = argv.indexOf(name);
  return i >= 0 && argv[i + 1] ? argv[i + 1] : fallback;
};

const candidatesPath = valueOf("--candidates", "release-assets/release-candidates.json");
const changelogPath = valueOf("--changelog");
const version = valueOf("--version");
const outPath = valueOf("--out");
const repo = valueOf("--repo", "mikodream/miko-md-dbx");
const tag = valueOf("--tag", version ? `v${version}` : "");

if (!fs.existsSync(candidatesPath)) {
  console.error(`找不到 ${candidatesPath}`);
  process.exit(2);
}
if (!version) {
  console.error("需要 --version");
  process.exit(2);
}

const candidates = JSON.parse(fs.readFileSync(candidatesPath, "utf8"));
const plugin = candidates.plugin || {};
const artifacts = candidates.artifacts || [];
if (!artifacts.length) {
  console.error("[error] release-candidates.json 里没有产物");
  process.exit(1);
}
if (plugin.version && plugin.version !== version) {
  console.error(`[error] 产物版本 ${plugin.version} 与 --version ${version} 不一致`);
  process.exit(1);
}

const changelog = changelogPath && fs.existsSync(changelogPath) ? fs.readFileSync(changelogPath, "utf8").trim() : "";

const lines = [];
lines.push(`## MIKO.MD 笔记 ${version}`);
lines.push("");
lines.push("真实 Markdown 笔记库的 DBX 插件：笔记是磁盘上的 `.md` 文件，文件夹是真实子目录，同一份库也能以 `mdnotes://vault/` 浏览。");
lines.push("");

if (changelog) {
  lines.push("### 版本变更记录");
  lines.push("");
  // changelog 自带 "## <version> — <date>" 标题，这里把它降一级并去掉重复的标题行
  const body = changelog.replace(/^##\s+.*\n+/, "").trim();
  lines.push(body);
  lines.push("");
}

lines.push("### 安装");
lines.push("");
lines.push("1. 在 DBX 中打开 **插件中心 → 允许安装未签名开发包**；");
lines.push("2. 下载下表中对应平台的 `.dbxp` 并安装；");
lines.push("3. 新建连接，类型选「MIKO.MD 笔记」，填笔记库目录。");
lines.push("");
lines.push("### 产物");
lines.push("");
lines.push("| 平台 | 文件 | 大小 | SHA-256 |");
lines.push("| --- | --- | --- | --- |");
for (const artifact of artifacts) {
  const name = artifact.url.split("/").pop();
  const size = typeof artifact.size === "number" ? artifact.size.toLocaleString("en-US") + " B" : "—";
  const digest = String(artifact.sha256 || "").slice(0, 16);
  const link = `[\`${name}\`](https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(name)})`;
  lines.push(`| \`${artifact.target}\` | ${link} | ${size} | \`${digest}…\` |`);
}
lines.push("");
lines.push(`插件 \`${plugin.id}\` ${plugin.version}，publisher \`${plugin.publisher}\`，权限：${(plugin.permissions || []).join("、") || "无"}`);
lines.push("");
lines.push("### 校验");
lines.push("");
lines.push("```bash");
lines.push("sha256sum -c <<'EOF'");
for (const artifact of artifacts) {
  lines.push(`${artifact.sha256}  ${artifact.url.split("/").pop()}`);
}
lines.push("EOF");
lines.push("```");
lines.push("");
lines.push("### 其它资产");
lines.push("");
lines.push("- `release-candidates.json` — 供 dbx-store 同步的产物汇总；");
lines.push("- `SHA256SUMS` — 全部资产的校验和；");
lines.push(`- \`${plugin.id}-${version}-release.zip\` — 本次发版的完整发布包（含以上全部文件、变更记录与 \`RELEASE.json\`）。`);
lines.push("");
lines.push("> 候选包未签名；进入官方商店需由 dbx-store 审核并签 Ed25519。");

const text = lines.join("\n") + "\n";
if (outPath) {
  fs.writeFileSync(outPath, text);
  console.log(`已生成 ${outPath}（${artifacts.length} 个平台，变更记录 ${changelog ? "有" : "无"}）`);
} else {
  process.stdout.write(text);
}
