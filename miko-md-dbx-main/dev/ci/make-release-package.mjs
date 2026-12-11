// 生成发布包：把一次发版的全部产物打成一个 zip，并写 SHA256SUMS。
//
// 为什么不用 `zip` 命令：CI 是 ubuntu（有 zip），但本地 Windows 往往没有；
// 发版脚本能本地复现才有意义，所以这里用 zlib.deflateRawSync 自己写 zip
// （store/deflate 两种方法 + 本地文件头 + 中央目录 + EOCD，格式很短且稳定）。
//
// 发布包内容（miko.md.notes-<version>-release.zip）：
//   *.dbxp                 各平台候选包
//   *.artifact.json        对应元数据
//   release-candidates.json 商店同步用的汇总
//   SHA256SUMS             全资产校验和（sha256sum -c 可直接用）
//   CHANGELOG.md           版本变更记录
//   release-notes.md       Release 正文
//   RELEASE.json           本包的清单元数据（版本、平台、字节数、生成时间）
//
// 用法: node dev/ci/make-release-package.mjs <assets-dir> --version X --out <dir>
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

/* ── zip 写入（只写文件，不写目录条目；文件名统一 UTF-8） ── */
const CRC_TABLE = (() => {
  const table = new Int32Array(256);
  for (let i = 0; i < 256; i++) {
    let value = i;
    for (let bit = 0; bit < 8; bit++) value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
    table[i] = value;
  }
  return table;
})();

function crc32(buffer) {
  let crc = -1;
  for (let i = 0; i < buffer.length; i++) crc = (crc >>> 8) ^ CRC_TABLE[(crc ^ buffer[i]) & 0xff];
  return (crc ^ -1) >>> 0;
}

function dosDateTime(date) {
  const time = ((date.getHours() & 0x1f) << 11) | ((date.getMinutes() & 0x3f) << 5) | ((date.getSeconds() / 2) & 0x1f);
  const day = (((date.getFullYear() - 1980) & 0x7f) << 9) | (((date.getMonth() + 1) & 0x0f) << 5) | (date.getDate() & 0x1f);
  return { time, day };
}

/**
 * @param {{name: string, data: Buffer}[]} files
 * @returns {Buffer}
 */
/**
 * 打包时间戳：优先 SOURCE_DATE_EPOCH（可复现构建的通行约定），否则用当前时间。
 * 用固定值重跑能得到字节一致的 zip，这样"重新构建后比对摘要"才走得通；
 * 否则每次 generatedAt 与 DOS 时间戳都变，摘要必然不同，sidecar 也就只能当"当次记录"。
 */
function buildDate() {
  const epoch = (process.env.SOURCE_DATE_EPOCH || "").trim();
  if (!epoch) return new Date();
  // 非法值不要静默回落：那样产物照常生成、可复现性却悄悄失效，
  // 而调用方以为自己在做可复现构建。宁可明确报错。
  if (!/^\d+$/.test(epoch)) {
    throw new Error(`SOURCE_DATE_EPOCH 必须是 Unix 秒数（纯数字），实际是 "${epoch}"`);
  }
  return new Date(Number(epoch) * 1000);
}
let BUILD_DATE;
try {
  BUILD_DATE = buildDate();
} catch (error) {
  console.error(`[error] ${error.message}`);
  process.exit(2);
}

function buildZip(files) {
  // zip 的经典格式上限：条目数 65535、单文件与总偏移 4 GiB。
  // 超了就明确失败，而不是写出一个解压时会错位的包。
  if (files.length > 0xffff) {
    throw new Error(`条目数 ${files.length} 超过 zip 上限 65535`);
  }
  const { time, day } = dosDateTime(BUILD_DATE);
  const locals = [];
  const centrals = [];
  let offset = 0;

  for (const file of files) {
    const nameBytes = Buffer.from(file.name, "utf8");
    const raw = file.data;
    if (raw.length > 0xffffffff) {
      throw new Error(`${file.name} 超过 4 GiB，需要 zip64（当前实现不支持）`);
    }
    const deflated = zlib.deflateRawSync(raw, { level: 9 });
    // 压缩后反而更大时按 store 存，避免"越压越大"
    const useDeflate = deflated.length < raw.length;
    const payload = useDeflate ? deflated : raw;
    const method = useDeflate ? 8 : 0;
    const crc = crc32(raw);

    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);           // version needed
    local.writeUInt16LE(0x0800, 6);       // flags: UTF-8 文件名
    local.writeUInt16LE(method, 8);
    local.writeUInt16LE(time, 10);
    local.writeUInt16LE(day, 12);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(payload.length, 18);
    local.writeUInt32LE(raw.length, 22);
    local.writeUInt16LE(nameBytes.length, 26);
    local.writeUInt16LE(0, 28);
    locals.push(local, nameBytes, payload);

    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(20, 4);         // version made by
    central.writeUInt16LE(20, 6);         // version needed
    central.writeUInt16LE(0x0800, 8);
    central.writeUInt16LE(method, 10);
    central.writeUInt16LE(time, 12);
    central.writeUInt16LE(day, 14);
    central.writeUInt32LE(crc, 16);
    central.writeUInt32LE(payload.length, 20);
    central.writeUInt32LE(raw.length, 24);
    central.writeUInt16LE(nameBytes.length, 28);
    central.writeUInt16LE(0, 30);         // extra
    central.writeUInt16LE(0, 32);         // comment
    central.writeUInt16LE(0, 34);         // disk start
    central.writeUInt16LE(0, 36);         // internal attrs
    central.writeUInt32LE(0, 38);         // external attrs
    central.writeUInt32LE(offset, 42);
    centrals.push(central, nameBytes);

    offset += local.length + nameBytes.length + payload.length;
    if (offset > 0xffffffff) {
      throw new Error("打包后总大小超过 4 GiB，需要 zip64（当前实现不支持）");
    }
  }

  const centralBuffer = Buffer.concat(centrals);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(0, 4);
  end.writeUInt16LE(0, 6);
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(centralBuffer.length, 12);
  end.writeUInt32LE(offset, 16);
  end.writeUInt16LE(0, 20);

  return Buffer.concat([...locals, centralBuffer, end]);
}

/* ── 参数 ───────────────────────────────────────────── */
const argv = process.argv.slice(2);
const assetsDir = argv.find((a) => !a.startsWith("--")) || "release-assets";
const valueOf = (name, fallback = "") => {
  const i = argv.indexOf(name);
  return i >= 0 && argv[i + 1] ? argv[i + 1] : fallback;
};
const version = valueOf("--version");
const outDir = valueOf("--out", "dist");

if (!version) {
  console.error("需要 --version（例如 --version 0.1.4）");
  process.exit(2);
}
if (!fs.existsSync(assetsDir)) {
  console.error(`找不到产物目录: ${assetsDir}`);
  process.exit(2);
}

const sha256 = (bytes) => crypto.createHash("sha256").update(bytes).digest("hex");
const files = fs.readdirSync(assetsDir, { withFileTypes: true })
  .filter((entry) => entry.isFile())
  .map((entry) => entry.name)
  // 排除本脚本自己的产物：同一目录跑第二次时，上一次的 SHA256SUMS / 发布包还在，
  // 若把它们计入清单，清单会描述"旧的自己"，覆盖后 `sha256sum -c` 必然失败。
  .filter((name) => name !== "SHA256SUMS" && !name.endsWith("-release.zip"))
  .sort();

const dbxp = files.filter((name) => name.endsWith(".dbxp"));
if (!dbxp.length) {
  console.error(`[error] ${assetsDir} 里没有 .dbxp，无法生成发布包`);
  process.exit(1);
}
for (const name of dbxp) {
  const meta = name.replace(/\.dbxp$/, ".artifact.json");
  if (!files.includes(meta)) {
    console.error(`[error] ${name} 缺少配套的 ${meta}`);
    process.exit(1);
  }
}
if (!files.includes("release-candidates.json")) {
  console.error("[error] 缺少 release-candidates.json（先跑 make-release-candidates.mjs）");
  process.exit(1);
}

/* ── SHA256SUMS（gnu coreutils 格式：<hash>  <name>） ── */
const sums = files.map((name) => {
  const bytes = fs.readFileSync(path.join(assetsDir, name));
  return `${sha256(bytes)}  ${name}`;
});
const sumsText = sums.join("\n") + "\n";

/* ── 发布包清单 ─────────────────────────────────────── */
const candidates = JSON.parse(fs.readFileSync(path.join(assetsDir, "release-candidates.json"), "utf8"));
const targets = (candidates.artifacts || []).map((a) => a.target).sort();
if (candidates.plugin && candidates.plugin.version && candidates.plugin.version !== version) {
  console.error(`[error] release-candidates.json 版本 ${candidates.plugin.version} 与 --version ${version} 不一致`);
  process.exit(1);
}

const packageName = `${candidates.plugin.id}-${version}-release.zip`;
const release = {
  plugin: {
    id: candidates.plugin.id,
    version,
    publisher: candidates.plugin.publisher,
    permissions: candidates.plugin.permissions || [],
  },
  targets,
  generatedAt: BUILD_DATE.toISOString(),
  source: candidates.artifacts.map((a) => ({ target: a.target, file: path.basename(a.url), sha256: a.sha256, size: a.size })),
};

const payload = files.map((name) => ({
  name,
  data: fs.readFileSync(path.join(assetsDir, name)),
}));
payload.push({ name: "SHA256SUMS", data: Buffer.from(sumsText, "utf8") });
payload.push({ name: "RELEASE.json", data: Buffer.from(JSON.stringify(release, null, 2) + "\n", "utf8") });

const zipBytes = buildZip(payload.sort((a, b) => a.name.localeCompare(b.name)));

fs.mkdirSync(outDir, { recursive: true });
const zipPath = path.join(outDir, packageName);
fs.writeFileSync(zipPath, zipBytes);

// SHA256SUMS 也单独落一份到产物目录，方便直接上传 Release 资产
fs.writeFileSync(path.join(assetsDir, "SHA256SUMS"), sumsText, "utf8");

// zip 自己不可能把自己的哈希写进自己的内容里，所以给 zip 单独一个 sidecar。
// Release Notes 里说的是"全部资产的校验和"，zip 也必须能被校验，否则用户下到
// 的发布包是唯一没有校验依据的文件。
const zipDigest = sha256(zipBytes);
fs.writeFileSync(`${zipPath}.sha256`, `${zipDigest}  ${packageName}\n`, "utf8");

console.log(`已生成 ${zipPath}`);
console.log(`  平台: ${targets.join(", ")}`);
console.log(`  条目: ${payload.length}（含 SHA256SUMS、RELEASE.json）`);
console.log(`  ${packageName}  ${zipBytes.length} B  sha256=${zipDigest}`);
console.log(`  校验和: ${path.join(assetsDir, "SHA256SUMS")}（不含自身）、${packageName}.sha256（发布包）`);
