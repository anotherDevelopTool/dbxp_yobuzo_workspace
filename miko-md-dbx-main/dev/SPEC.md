# MIKO.MD 笔记 —— 实现契约（后端与 UI 共同遵守）

插件 id `miko.md.notes`，版本 `0.1.0`。两个实现方（Go Sidecar / 沙箱 UI）只通过本文件定义的 JSON-RPC 交互。
任何一方需要偏离，先改本文件再改代码。

## 0. 平台事实（不要推翻）

- Sidecar 走 `stdio-jsonl`：一行一条 JSON-RPC 2.0 消息，单条 ≤8 MiB。**stdout 只允许协议消息**，日志一律 stderr。
- 插件 UI 在 sandbox iframe 里：无网络、无 `localStorage`、无 `navigator.clipboard`、无 `alert/confirm/prompt`。
- UI 只能通过这些对象跨边界：`dbxPlugin.invoke/notify/ready/context/onContext/locale/theme/storage/setTitle/getTitle/openFilesystem/fileTransfer/copy/readAssetUrl/capabilities`。
- 不做构建步骤：`ui/index.html` + `ui/app.js` + `ui/markdown.js` + `ui/style.css` 直接就是产物，无 npm、无打包、无 CDN、无外部字体。

## 1. 消息形态

请求：`{"jsonrpc":"2.0","id":<number>,"method":"<m>","params":{...}}`
成功：`{"jsonrpc":"2.0","id":<number>,"result":{...}}`
失败：`{"jsonrpc":"2.0","id":<number>,"error":{"code":<int>,"message":"<CODE>: 说明"}}`

错误码约定：

| code | 用途 |
| --- | --- |
| -32601 | 未知方法 |
| -32602 | 参数非法 / 缺字段 |
| -32000 | 运行时错误（文件系统、zip、冲突、越界访问） |
| -32001 | 找不到会话（连接未打开） |

参数**形态**错误（含 `PATH_INVALID`、`PATH_OUTSIDE_VAULT` 这类越界/非法路径）回 `-32602`；真正的运行期失败（文件不存在、冲突、zip 损坏、IO）回 `-32000`。**UI 一律按 message 前缀判读，不依赖 code 数值**（两种 code 都可能出现）。

`message` 必须以稳定前缀开头，UI 用它做本地化：`VAULT_NOT_FOUND`、`VAULT_NOT_DIR`、`PATH_INVALID`、`PATH_OUTSIDE_VAULT`、`NOT_FOUND`、`ALREADY_EXISTS`、`CONFLICT`、`NOT_A_NOTE`、`NOT_A_DIR`、`IO_ERROR`、`ZIP_INVALID`、`SESSION_MISSING`、`HANDLE_MISSING`、`PAYLOAD_TOO_LARGE`、`UNSUPPORTED`。
格式：`"NOT_FOUND: 笔记不存在: a/b.md"`。

## 2. 路径与数据约定

- **笔记库内路径**（下文叫 `path`/`dir`）：一律 `/` 分隔、相对笔记库根、不以 `/` 开头、不含 `..`、不含反斜杠、不含 NUL。空字符串表示根目录。
- 任何解析后的绝对路径必须落在笔记库根之内（含符号链接解析后的结果），否则 `PATH_OUTSIDE_VAULT`。
- 笔记 = 扩展名 `.md` 或 `.markdown`（大小写不敏感）。**其他文件照常列出但标记为非笔记**（`kind: "file"`），可在文件系统视图里读写，编辑器只处理笔记。
- 隐藏项：以 `.` 开头的目录与文件（`.trash`、`.obsidian`、`.git` 等）默认**不**出现在 `notes/tree`、`notes/list`、`notes/search` 中；文件系统视图里正常出现。
- `modifiedAt` 用**epoch 毫秒**（number）。`size` 用字节（number）。
- 时间字符串不参与传输，UI 自己格式化。

## 3. 连接生命周期（Host → Sidecar）

连接表单里声明了三个 `config` 字段（DBX 存进 `external_config`）：`vault_path`、`assets_dir`（默认 `_assets`）、`trash_enabled`（默认 `true`）。

读取配置的兜底顺序（后端实现要求）：`params.connection.external_config[key]` → `params.connection[key]` → 默认值。
`vault_path` 支持 `~` 前缀展开与绝对路径；相对路径按 Sidecar 进程当前工作目录解析。

### 3.1 `connection/test`

params: `{ provider, connection, runtime }`（`connection.id` 可能不存在）
result: `{ success: true, message: "<可直接展示的说明>", vault: { path, exists, noteCount } }`
校验：目录存在且是目录（不存在 → `VAULT_NOT_FOUND`；是文件 → `VAULT_NOT_DIR`）、可读、可写（用临时文件探测后删除）。
不创建目录。

### 3.2 `connection/connect`

params: 同上
result: `{ success: true, vault: { path, name, noteCount, folderCount } }`
建立会话：`sessions[connection.id] = vault`。重复 connect 幂等（覆盖同一 key）。

**连接配置要落盘**（`pluginDataDir()/sessions.json`，`{connectionId -> {vault_path, assets_dir, trash_enabled}}`，原子写）。原因：sidecar 重启后内存会话全丢，而有些宿主（包括插件调试页）**从不发 `connection/connect`**，只带 `connectionId` 直接调 `notes/*` / `filesystem/*`。不落盘就会每个请求都回 `SESSION_MISSING`，UI 每 2 秒重试一次，日志被刷满。`session(id)` 查不到内存会话时先尝试 `restoreSession(id)`（校验目录仍存在且是目录），成功则回填内存。只存连接配置，不存任何笔记内容。

### 3.3 `connection/disconnect`

params: `{ provider, connection, runtime }`
result: `{ success: true }`；删除会话，幂等。同时删掉 `sessions.json` 里的对应记录，否则下次会被当成本地仍有效而自动恢复。

### 3.4 `connection/action`

params: `{ provider, connection, runtime, action: { id } }`
**只支持** `id == "create-vault"`：按 `vault_path` 递归创建目录（含父级），写入一篇 `README.md`（仅当不存在时），result `{ success: true, message, fieldValues: { vault_path: "<解析后的绝对路径>" } }`。
其他 id → `UNSUPPORTED`。

## 4. 笔记 API（UI → Sidecar）

除特别说明，`params.connectionId` 必需（字符串，来自 `dbxPlugin.context.connectionId`）。会话不存在 → `-32001 SESSION_MISSING: 连接未打开`。

### 4.1 `notes/info`

params: `{ connectionId }`
result:

```json
{
  "vault": { "path": "/abs/path", "name": "notes", "assetsDir": "_assets", "trashEnabled": true,
             "uriRoot": "mdnotes://vault/" },
  "stats": { "notes": 12, "folders": 3, "bytes": 48213, "images": 4 },
  "plugin": { "id": "miko.md.notes", "version": "0.1.0" }
}
```

`stats` 递归统计（跳过隐藏项）。`images` 统计 `assetsDir` 与笔记同目录图片（`.png .jpg .jpeg .gif .webp .svg .bmp .avif`）。

### 4.2 `notes/tree`

params: `{ connectionId, dir?: "", depth?: 6 }`
result: `{ nodes: [Node] }`

```json
Node = {
  "name": "子目录名或文件名",
  "path": "相对/路径.md",
  "kind": "dir" | "note" | "file",
  "size": 1234,                  // file/note
  "modifiedAt": 1764150000000,   // file/note
  "noteCount": 5,                // dir：该子树中的笔记数
  "children": [Node]             // dir：展开；超过 depth 时省略并置 "truncated": true
}
```

排序：目录在前、笔记其次、其他文件最后；同类按 `name` 不区分大小写升序。隐藏项不返回。
单层最多返回 2000 个节点（超出截断并置 `"truncated": true`）。

### 4.3 `notes/list`

params: `{ connectionId, dir?: "" }`
result: `{ entries: [ { name, path, kind, size, modifiedAt } ] }`（规则同 4.2 的排序与隐藏项）

### 4.4 `notes/read`

params: `{ connectionId, path }`
result: `{ path, name, content, size, modifiedAt }`
`content` 必须是 UTF-8 文本；非法 UTF-8 字节用 U+FFFD 替换而不报错。>4 MiB 的笔记 → `PAYLOAD_TOO_LARGE`。

### 4.5 `notes/write`

params: `{ connectionId, path, content, expectedModifiedAt?: number }`
result: `{ path, size, modifiedAt, created: boolean }`
- 父目录不存在时自动创建。
- 原子写：写 `<name>.tmp-<rand>` 后 `rename` 覆盖；保留原文件权限位。
- 传了 `expectedModifiedAt` 且与磁盘当前 `modifiedAt` 不一致 → `-32000 CONFLICT: 文件已被外部修改`，不写入。

### 4.6 `notes/create`

params: `{ connectionId, dir?: "", title?: "未命名笔记" }`
result: `{ path, name, content, modifiedAt }`
在 `dir` 下创建空的 `.md`。文件名 = 去除 `/ \ : * ? " < > |` 与控制字符后的标题，去空白；空标题用 `Untitled`。
重名时追加 ` 2`、` 3`…（在扩展名之前）。父目录自动创建。

### 4.7 `notes/rename`

params: `{ connectionId, path, newName }`
result: `{ path, name }`
`newName` 是**单段名称**（`/`、`\`、`..` → `PATH_INVALID`）。目标已存在 → `ALREADY_EXISTS`。
允许改扩展名（`.md` ↔ `.markdown`），但改名后不是笔记也不报错。

### 4.8 `notes/move`

params: `{ connectionId, path, targetDir }`
result: `{ path }`；`targetDir` 为空串表示根。目标内已有同名 → `ALREADY_EXISTS`。
禁止把目录移进自己的子树 → `PATH_INVALID`。

### 4.9 `notes/mkdir`

params: `{ connectionId, dir, name }`
result: `{ path }`；已存在且是目录 → 直接返回成功（幂等）。

### 4.10 `notes/delete`

params: `{ connectionId, path, permanent?: false }`
result: `{ path, trashedTo?: "相对路径" }`
- `trash_enabled`（连接配置）为真且 `permanent != true`：移动到 `<vault>/.trash/<yyyymmdd-HHMMSS>-<name>`，返回 `trashedTo`。
- 否则永久删除（目录递归）。
- 根目录（空 path）→ `PATH_INVALID`。

### 4.11 `notes/search`

params: `{ connectionId, query, limit?: 50 }`
result: `{ hits: [ { path, name, title, line, text, snippet } ] }`

- 大小写不敏感的子串匹配；扫 `.md`/`.markdown`，跳过隐藏项与 `.trash`。
- 每篇最多贡献 3 条命中；`line` 为 1 起的行号；`text` 为该行裁剪到 ≤200 字符；`snippet` 为命中前后各 40 字符。
- `title` 取首个 `# ` 标题，没有则用文件名（去扩展名）。
- 结果总数上限 `min(limit, 200)`；`query` 空 → 返回空数组。

### 4.12 `notes/saveImage`

params: `{ connectionId, notePath?: "", name?: "", dataBase64, mimeType?: "" }`
result: `{ path, name, markdown, bytes }`

- 落盘到 `<vault>/<assetsDir>/`；`assetsDir` 为空则用笔记所在目录（`notePath` 的目录），再不行用根。
- 文件名：给 `name` 就用（清洗），否则 `<yyyymmdd-HHMMSS>-<8 位随机>`；扩展名按 `mimeType` 或嗅探字节（PNG/JPEG/GIF/WebP/AVIF/BMP/SVG），未知则 `.bin`。
- 重名追加 `-2`、`-3`…
- `markdown` = 从 `notePath` 所在目录指向该图片的相对路径（`/` 分隔），形式 `![name](rel)`，路径含空格时用 `<...>` 包裹。
- 单图 ≤8 MiB（解码后）→ 超限 `PAYLOAD_TOO_LARGE`。

### 4.13 `notes/importFile`

params: `{ connectionId, name, relativePath?: "", targetDir?: "", dataBase64, overwrite?: false }`
result: `{ path }`

- 目标路径 = `targetDir` + (`relativePath` 若非空，否则 `name`)。`relativePath` 来自拖入文件夹展开，可能含 `/`。
- 已存在且 `overwrite != true` → 追加 ` 2`、` 3`… 而不是报错（导入是批量操作，不要中断）。
- 父目录自动创建。

### 4.14 `notes/importFolder`

params: `{ connectionId, sourcePath, targetDir?: "" }`
result: `{ targetDir, imported, skipped, bytes }`

- `sourcePath` 可以是绝对路径（通常在笔记库外），也可以是笔记库内相对路径。
- 递归复制 `.md`/`.markdown` 与常见图片；**跳过**隐藏项、`node_modules`、`.git`、`.trash`、`dist`、以及 >16 MiB 的单个文件（计入 `skipped`）。
- 目标 = `targetDir` + 源目录名；同名文件不覆盖，追加 ` 2`…（计入 `imported`）。
- 目录不存在 → `PATH_INVALID`。

### 4.15 `notes/readAsset`

params: `{ connectionId, path, maxBytes?: 4194304 }`
result: `{ path, contentType, dataBase64, truncated, size }`
用于预览里的图片。超过 `maxBytes` 时返回前 `maxBytes` 字节并 `truncated: true`。
非图片扩展名也允许（`contentType` 按扩展名猜，猜不到 `application/octet-stream`）。

### 4.16 `notes/exportNote`

params: `{ connectionId, path }`
result: `{ name, contentType: "text/markdown; charset=utf-8", dataBase64, size }`（>8 MiB → `PAYLOAD_TOO_LARGE`）

### 4.17 `notes/revealInFolder`

params: `{ connectionId, path }`
result: `{ path, dir, abs }`

在系统文件管理器里打开该笔记/文件夹所在目录并选中它。路径经 `absPath` 做词法+符号链接双重包含检查，**只允许 vault 内的路径**（越界 → `PATH_OUTSIDE_VAULT`）；不存在 → `NOT_FOUND`。

平台分支（`openInFileManager`）：Windows `explorer /select,<file>`（目录直接 `explorer <dir>`，成功返回码是 1，只看 `Start()` 错误）；macOS `open -R`；其余 `xdg-open`。唤起失败 → `UNSUPPORTED`。

UI 侧 `actionRevealInFolder` **优先后端**（能选中文件），仅在 `UNSUPPORTED` / `NOT_FOUND` / `METHOD_NOT_FOUND` 时退回宿主 `openFilesystem` 打开库根——旧 sidecar 没有这个方法，退到宿主至少能打开笔记库。

> 构建提醒：Windows 上 `bin/miko-md-notes` 与 `bin/miko-md-notes.exe` 并存时，执行无后缀路径会静默跑到同名 `.exe`（可能正是旧版本），表现为「构建成功但新 RPC 报 METHOD_NOT_FOUND」。产物统一输出为 `miko-md-notes.exe`；`dev/ui-test*.mjs` 已改成挑两者中 mtime 更新的那个。

> 提交前必须跑 `gofmt -w backend/*.go`。**Windows 上有个陷阱**：`core.autocrlf=true` 会把检出转成 CRLF，而 `gofmt` 只认 LF，于是 `gofmt -l backend` 会把**所有** Go 文件都列出来，看起来像「全都没格式化」，真正的对齐问题（比如往 map 字面量里加一个更长的键，导致整块对齐基准变化）反而被淹没。判断方法：先 `gofmt -d <file>` 看差异是不是整个文件——是整个文件就是换行符问题，是局部几行就是真的没格式化。仓库侧已用 `.gitattributes` 钉死 `eol=lf`，所以 CI（Linux）看到的始终是 LF，本地看到的 CRLF 差异不会进仓库。

## 5. 备份与恢复（zip，流式分块）

备份产物是一个 zip，解压后回到笔记库结构（含 `_assets`）。**备份文件本身写进 Sidecar 的数据目录**（`DBX_PLUGIN_DATA_DIR`，未设置时用 `os.TempDir()`），不污染笔记库。

### 5.1 `notes/backupBegin`

params: `{ connectionId, includeTrash?: false }`
result: `{ handle, name, size, entries }`
`name` = `<vaultName>-backup-<yyyymmdd-HHMMSS>.zip`。跳过隐藏项（`.trash` 仅当 `includeTrash`）；跳过 >64 MiB 的单文件（计入日志，不中断）。

### 5.2 `notes/backupRead`

params: `{ connectionId, handle, offset, length?=1048576 }`
result: `{ dataBase64, offset, eof }`
`length` 夹在 1..4 MiB。offset 越界 → `PATH_INVALID`。

### 5.3 `notes/backupEnd`

params: `{ connectionId, handle }`
result: `{ success: true }`；删除临时 zip。handle 不存在 → `HANDLE_MISSING`。

### 5.4 `notes/restoreBegin`

params: `{ connectionId }`
result: `{ handle }`

### 5.5 `notes/restoreChunk`

params: `{ connectionId, handle, dataBase64 }`
result: `{ received }`（累计字节数）。累计 >256 MiB → `PAYLOAD_TOO_LARGE`。

### 5.6 `notes/restoreCommit`

params: `{ connectionId, handle, targetDir?: "", overwrite?: false }`
result: `{ restored, skipped, targetDir }`
校验 zip（不是 zip → `ZIP_INVALID`）；拒绝包含 `..`、绝对路径、符号链接的条目（跳过并计入 `skipped`）。
同名：`overwrite` 为真则覆盖，否则跳过。恢复完删除临时文件。**不要**恢复 `.trash`。

### 5.7 `notes/restoreAbort`

params: `{ connectionId, handle }`
result: `{ success: true }`

## 6. 文件系统协议（Host → Sidecar，`mdnotes://`）

URI：`mdnotes://vault/<相对路径>`；根是 `mdnotes://vault/`（也接受 `mdnotes://vault` 与 `mdnotes:///<相对路径>`）。
Host 可能不传 `connectionId`：此时若只存在一个会话就用它，否则 `SESSION_MISSING`。

| 方法 | params | result |
| --- | --- | --- |
| `filesystem/list` | `providerId`、`connectionId?`、`uri`、`cursor?`、`limit?` | `{ entries: [ { name, uri, kind, size?, modifiedAt?, contentType? } ], nextCursor? }` |
| `filesystem/read` | 同身份字段、`uri`、`maxBytes` | `{ dataBase64, contentType?, truncated, etag? }` |
| `filesystem/write` | `uri`、`dataBase64`、`create`、`overwrite`、`etag?` | `{ success, message?, entry? }` |
| `filesystem/createDirectory` | `uri` | `{ success, message?, entry? }` |
| `filesystem/delete` | `uri`、`recursive` | `{ success, message? }` |
| `filesystem/rename` | `sourceUri`、`targetUri`、`overwrite` | `{ success, message?, entry? }` |

- `kind` ∈ `file` / `directory` / `symlink` / `other`；`name` 是单段名，不含 `/`、`\`、`.`、`..`。
- **`size` / `modifiedAt` 必须是 JSON number（非负整数，宿主按 `u64` 解码）**。输出成字符串会让宿主报 `invalid type: string "410", expected u64`，整个文件浏览器打不开。
  - Go 侧用 `*uint64` 而不是 `*int64`：serde 的 `u64` 拒收负数，而 `os.FileInfo.Size()` 与 `ModTime().UnixMilli()` 都是 `int64`。统一走 `u64Pair(info)` 把负值钳到 0，宁可显示 0 也不让整个列表崩。
  - 曾被误判成字符串：观察到的 `invalid type: number, expected a string` 并不来自这两个字段，别照那句去改类型——认准报错里给的类型名（`expected u64`）和实际值（`"410"` 带引号）。
- 隐藏项**要**出现在这一层（用户就是在看真实目录）。
- 分页：`limit` 默认 200、上限 500；`nextCursor` 为不透明字符串（比如已返回条数的十进制），最后一页省略。
- `etag` 用 `size + "-" + modifiedAt`；`write` 传了 `etag` 且不匹配 → `CONFLICT`。
- `write` 时 `create == false` 且文件不存在 → `NOT_FOUND`；`overwrite == false` 且已存在 → `ALREADY_EXISTS`。
- 内联读写上限 4 MiB（超出 `PAYLOAD_TOO_LARGE`）。
- `contentType` 按扩展名猜：`.md`/`.markdown` → `text/markdown; charset=utf-8`，图片按类型，其余 `application/octet-stream` 或 `text/plain; charset=utf-8`（文本类扩展名）。

## 7. UI 行为要求

### 7.1 外壳

- 纵向结构：`.shell` 用 **flex column**（topbar / banner / workspace / statusbar），workspace 吃掉剩余高度（`flex: 1 1 auto; min-height: 0`），statusbar `flex: 0 0 auto` 且固定 26px。**不要改回按位置分配行的 `grid-template-rows`**：`#banner` 是 `hidden`（`display:none`）时不占行，grid 会把 workspace 挤进 `auto` 行、statusbar 挤进 `1fr` 行，表现为底栏被撑高或挤出视口。
- **两栏**：左「目录树」+ 右「编辑器/预览」。**没有二级笔记列表**——全部导航靠树形展开；点文件夹是展开/收起并把它作为新建笔记的落点，点笔记直接打开。目录栏**不随窗口宽度自动收缩**（宽窄都是两栏），收起只靠工具条上的折叠按钮（见 7.3）。
- **目录树上方的图标条**（`.pane-tree > .tree-tools`，`role="toolbar"`）：新建笔记、新建文件夹（左），刷新、更多（右，中间 `.grow` 撑开）。按钮是 26×26 的 `.tree-act`，**只有 15px 线描 SVG、没有文字**——`title` 给鼠标，`aria-label` 给读屏（`applyStaticI18n` 里对 `[data-i18n-title]` 同时写这两项）。新建笔记用主色（`.is-primary`）作为唯一的强调。
- **「更多」是弹出菜单**（`openMoreMenu` + `showMenu`），锚在按钮左下：导入 .md / 导入文件夹 · 备份 / 恢复 · 在文件浏览器中打开（文案复用 `importMd` / `importFolder` / `backup` / `restore` / `openFs`，菜单项带 14px 图标与 `data-act`，分组用 `.menu-sep`）。**不要把这些再放回顶栏**——顶栏只留笔记库名、统计、搜索框、视图切换。
- 菜单交互细节：点「更多」再点一次收起（`S.menuAnchor` 在 `menuOut` 里豁免锚点自身的 mousedown，否则会先关后开、看着像点不动）；`Esc` 收起；菜单展开时锚点 `aria-expanded="true"`，收起或选中任一项后复位并清空 `#menu-root`。
- 顶栏：笔记库名、统计、搜索框、视图切换（编辑 / 分屏 / 预览）。导入、备份、恢复、文件浏览器、刷新这些动作在目录树上方的图标条与「更多」菜单里。
- 搜索结果占用目录树的位置（含「搜索结果 · N」与「清除」），不再另开一栏。
- **目录树的图标契约**：目录行用 14px 线描 chevron（`svg.twisty`，展开态加 `.is-open` 旋转 90°，`transition 120ms`），文件行放同宽空 `span.twisty` 占位以对齐标签；行内再放 13px 线描文件夹/笔记图标（`svg.ico`，`stroke: currentColor`）。不要用 `▸ / ▾` 文字符号——字重、基线和不同平台的字体回退都不一致。
- **拖拽移动用 pointer 事件自绘，不要用 HTML5 DnD**：沙箱 iframe（Tauri/WKWebView）里 `dataTransfer` 经常收不到 `dragover`/`drop`，表现为"能拖但放不下、也没有反馈"。做法：`#tree` 上 `pointerdown` 记录起点与行，`window` 上 `pointermove` 超过 4px 阈值才算拖拽（`S.drag` + `.is-dragging` + 跟随指针的 `.drag-ghost` 胶囊），用 `document.elementFromPoint` + `closest(".tree-row")` 反查目标行；`pointerup` 落点、`pointercancel`/`Esc`/`window.blur` 取消。拖完 350ms 内抑制 click，避免顺手把笔记打开。系统文件拖入仍走 `fileTransfer.onDrop` 或 `dataTransfer.files`，两套互不干扰。
- **三档落点**（按指针在目标行内的垂直位置）：上 1/3 = 放到该行上方（同级）、下 1/3 = 放到该行下方（同级）、中间 1/3 = 放进该文件夹（下级）；指针不在任何行上 = 根目录。同级落点的目录是**目标行的父目录**，下级落点是**目标目录本身**。
- **视觉反馈**：悬停行加 `.is-drop-hover`（主色 14% 背景）；插入条是行内 `::after` 的 2px 主色条——同级 `.is-drop-sibling` + `.is-drop-before`/`.is-drop-after`（条占满整行，贴在行的上/下缘），下级 `.is-drop-child`（条从 `left:17px` 起，短一档＝再深一层）。非法落点用 `.is-drop-invalid`（危险色）。根目录落点用 `.tree.is-drop-root`。
- **拒绝规则**：文件夹拖进自己或自己的子孙、落到它当前所在的目录 → 不执行，给 toast 说明原因。
- 移动成功后刷新树、展开目标目录；被移动的正是当前打开的笔记（或因父目录被移动而受影响）时 `S.note.path` 跟着改而编辑器内容不动。内部拖拽必须 `stopPropagation()`，否则会冒泡到系统文件导入逻辑。

#### 外部文件拖放（从系统拖进工作台）

- **两套拖拽必须都绑**：`bindDrop()` 里无条件调用 `bindTreeDrag()` + `bindExternalFileDrop()`。早期实现写了 `if (有 fileTransfer.onDrop) { ...; return; }`，宿主一提供 `onDrop` 就把 `bindTreeDrag()` 短路掉，表现为「目录树突然拖不动了」。两者互不相干，不要再用 `return` 跳过其中一个。
- **落点决定行为**（`S.fileHint`）：
  - 指针在 `.pane-tree` 内 → 复用 7.1 的三档几何（`resolveDropTarget`，与树内移动同一套），把 `mode` 判成目录；**拖到文件夹行中间 1/3 = 导入进这个目录**，落在行上/下缘 = 导入到它的父目录，空白处 = 根目录。
  - 指针在 `.pane-main` 内 → `{ mode: "editor" }`，**只临时打开**，不移动、不落盘、不进树。
- **导入到指定目录**：`handleDropFiles(files, targetDir, "vault")` → `importItems(items, targetDir)` → `notes/importFile({ targetDir, relativePath })`。后端 `joinRel(targetDir, relativePath)` 负责拼路径，重名自动 `uniqueRelPath`，不需要 UI 侧去重。
- **临时打开**（`openEphemeral`）：把文件内容直接读进一个新标签页，标签页打 `ephemeral: true`，`path` 用 `"\u0000ext/..."` 这样一个绝不与真实库路径冲突的占位串。
  - `rememberLast` 必须跳过 `\u0000` 开头的路径，否则下次启动会去恢复一个不存在的笔记。
  - `syncCurrentWithDisk` 必须跳过 `ephemeral` 标签页，否则 `diskModifiedAt` 拿到 `null` 会误判成「笔记被删除」并弹横幅。
  - 用户真要保存时走 `saveNote` 里的 `ephemeral` 分支 → `commitEphemeral()`：用 `notes/importFile` 把它落成真笔记，再把标签页换成真实 `path`。
  - `ephemeral` 标签页上贴图片会被拒绝（`saveFirst` 提示）——`notes/saveImage` 要按笔记路径算相对路径，占位路径没有意义。

### 7.2 外部变化轮询（AI 助手 / 外部编辑器改盘后界面自动跟上）

sidecar 不主动推消息给 UI（协议里 sidecar 只应答请求），所以 AI 助手经 MCP 工具改盘、或用户在外部编辑器改文件时，UI 必须自己轮询才能看到。**轮询是纯 UI 行为，不新增协议方法。**

- 周期 `POLL_MS = 2000`；`document.hidden` 为真时该 tick 直接返回（后台标签不轮询，省电也省 RPC）。
- 每个 tick 做两件事：
  1. `notes/tree` 取整棵树 → 算指纹 `treeFingerprint`（每个节点 `depth:path:kind:mtime:children数` 拼接）。指纹和上次不同才写回 `S.tree` 并 `renderTree()`——没变化不重绘。
  2. `syncCurrentWithDisk()`：当前打开的笔记若磁盘 `modifiedAt` 变了，本地干净就静默 `reloadCurrent(true)`，有未保存改动只 `showBanner("conflict")` 不覆盖。
- **跳过条件**（这些 tick 直接 return，绝不在用户操作中途换内容）：`S.pollBusy`（上一次还没回来）、无 `connectionId`、`document.hidden`、拖拽中（`S.drag`/`S.dragDepth`）、「更多」/右键菜单开着（`S.menuAnchor`）、搜索模态有结果、有在途保存（`S.savingHandle`）。
- **指纹基线**：`init` 连接就绪后和每次 `refreshTree()` 都把 `S.extFp` 设成当前树指纹，这样用户手动刷新不会让下一个 tick 误判"有变化"再刷一遍。
- `pagehide` / `beforeunload` 里 `stopPolling()` 清掉定时器。
- 轮询失败静默（不 `reportError`、不弹 toast），下一次 tick 自然重试——断连或瞬时 IO 错误不该反复打扰用户。

### 7.3 目录栏宽度与折叠（可拖拽改宽 + 收起/展开）

`.workspace` 是两栏 grid：`grid-template-columns: var(--tree-w, 268px) minmax(0, 1fr)`。目录栏宽度由 CSS 变量 `--tree-w` 控制，JS 写入。

- **拖拽改宽**：栏间有个 `#pane-resize` 手柄（`.pane-resize`），absolute 定位贴在目录栏右缘（`left: var(--pane-edge)`），宽 10px 命中区、中间 4px 抓握条，`cursor: col-resize`。pointerdown 进入拖拽 → pointermove 按 `e.clientX - workspace.left` 算新宽度 → pointerup 落盘。
  - `setPointerCapture` **必须包 try/catch**：少数环境（jsdom、个别沙箱）没有这个 API 或会抛错，缺了只是移出手柄跟丢，不该让整个拖拽失效。
  - 宽度夹在 `TREE_W_MIN=180`、`TREE_W_MAX=480`，且不超过 workspace 宽度的 50%（`clampTreeW`）。拖到超宽被静默夹住。
- **折叠/展开（圆形按钮压边框）**：一个圆形 `#pane-toggle`（`.pane-toggle`，22px、`border-radius:50%`、半透明底 `color-mix(in srgb, var(--md-bg) 72%, transparent)` + 1px 边框，hover 才转主色）压在目录栏右边框上、**垂直居中**（`top:50%; left:var(--pane-edge); translate(-50%,-50%)`），里面是专用的 `paneChevron()` 箭头。展开时箭头朝左（点它收起），折叠后 `rotate(180deg)` 翻成朝右（点它展开）；`title`/`aria-label` 跟着切 `collapsePane`/`expandPane`。
  - **箭头必须用 `.pane-chevron`，不能复用树行的 `twisty`**：`.twisty.is-open { rotate(90deg) }` 是树行文件夹的展开规则，会连带把按钮箭头转成朝下，而且特异性盖掉按钮自己的 rotate。
  - **折叠不留窄边**：grid 列宽直接吃 `--pane-edge`（不是 `--tree-w`），`.shell[data-collapsed="1"]` 时把它覆成 `0px`，第一列真的收成 0——目录栏整个消失。`--tree-w` 只存用户拖出来的宽度，展开时自动还原。折叠态 `.pane-tree` 的 `border-right` 也归零，免得留一条竖线；手柄 `display:none`（列宽 0 没得拖）。
  - **折叠态按钮位置**：目录栏宽 0 时按钮若仍 `translate(-50%)` 会有一半跑到视口外（`x` 为负被裁），必须改成 `left:4px; translate(0,-50%)` 让它整体落在框内，并保持完整圆形。
  - 工具条里**没有**收起按钮——收起/展开只靠这个圆形按钮（旧的 `btn-collapse`/`btn-expand` 已删）。
- **持久化**：`LAYOUT_KEY + connectionId` 存 `{ treeW, collapsed }`，`init` 时 `loadTreeLayout()` 读回并 `applyTreeLayout()`。宽度与折叠态都按连接记，不同笔记库各记各的。
- **窄屏**：已移除旧的 ≤900px 单栏切换（`data-pane` + `.only-narrow`），目录栏宽窄都是两栏，`bindTreeResize` 里不再有宽度守卫，手柄任何宽度都能拖。收起只靠圆形按钮。
- 拖拽改宽的 pointermove 只改 CSS 变量 + 重设 grid，不触碰 `renderTree()`，所以拖动时目录树不重排、不闪。
