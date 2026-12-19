# DBX Workflow Studio 使用指南

> 插件 ID：`io.dbx.workflow`（DBX 工作流编排中心）  
> 适用范围：DBX 桌面端插件及接入 DBX MCP 的 AI Agent 协同执行。

---

## 1. 界面与交互说明

### 1.1 顶部工具栏
- **模式切换**：
  - **工作流编排**：设计节点与连线；点击该标签页时若左侧「工作流一览」处于收起状态会自动展开。
  - **运行监控与历史**：查看每次执行的节点状态与入参/出参日志；点击该标签页时若左侧「运行与历史」处于收起状态会自动展开。
- **当前工作流胶囊**：显示当前工作流名称，圆点为绿色表示已开启「公开给 MCP」。
- **图标操作区**（鼠标悬停 90ms 显示提示）：
  - **新建 / 添加节点**：创建空白工作流，或打开右侧节点选择器（支持 Trigger、MCP 工具、If、Switch、Code、Set、HTTP Request、Wait、Human Confirm、AI Agent）。
  - **工作流设置**：编辑名称、描述、入参 Schema（JSON）以及仅对当前工作流生效的附加 AI Prompt。
  - **全局 AI 执行规范（盾牌图标）**：打开独立 Markdown 弹窗，查看、编辑或恢复默认全局 AI 规范（带绿点表示已自定义）。
  - **复制 AI 提示词（星芒图标）**：一键复制包含当前 `workflowId`、全局规范与附加 Prompt 的完整提示词。
  - **公开给 MCP（地球图标）**：切换是否将该工作流公开给 AI MCP 调用。
  - **保存 / 执行**：保存工作流定义，或打开本地执行入参弹窗。
- **多语言切换**：支持 `中文` / `EN` / `日本語` 实时切换并持久化。

### 1.2 左侧弹出/收起抽屉
- **工作流一览 / 运行与历史**：以左侧悬浮抽屉形式展示，支持关键字搜索。
- **自动收起与抓手**：点击画布空白处或抽屉右上角 `‹` 按钮可收起抽屉；收起后左侧边缘保留小抓手，点击即可再次弹出。
- **安全删除**：悬停卡片右上角会出现垃圾桶图标，首次点击变为红色 `确认?`（3 秒内有效），再次点击即可删除对应工作流或运行履历。
- **画布自动居中**：打开或切换工作流/运行记录时自动自适应居中预览一次，后续拖拽节点、平移或缩放不会强制重置视角。

---

## 2. 两种执行方式

### 方式 A：本地 Runner 执行
1. 点击工具栏绿色 **「▶ 执行工作流」** 图标。
2. 在弹窗中确认或填写 `inputSchema` 定义的入参，点击 **「▶ 立即启动」**。
3. 页面自动切换至「运行监控与历史」查看实时进度；点击画布中的节点可在右侧抽屉查看入参、出参及错误信息。
4. 当执行到 `human_confirm` 节点时，画布底部会弹出 **「⏸ 等待人工介入确认」** 操作栏，可填写备注并点击对应分支按钮继续或取消。

> **注意**：若工作流包含需要动态多选（如从 SQL 多行结果中选择某一个或全部用户）或 `agent_task` 节点，建议使用下方的 **AI Agent 协同执行**。

### 方式 B：AI Agent 协同执行（推荐用于动态交互与复杂编排）
1. 在支持 DBX MCP 的 AI 对话中直接让 Agent 执行指定工作流（或点击工具栏 **复制 AI 提示词** 粘贴给 Agent）。
2. Agent 会调用 `get_workflow_definition` 读取节点定义与执行规范：
   - **回写 DBX**：若当前 MCP 公开了 `start_workflow_run`、`report_workflow_step`、`finish_workflow_run`，Agent 会实时将每步状态与摘要同步回 DBX 画布；若未公开写回工具或权限受限，规范要求 Agent **必须第一时间明确告知用户无法回写 DBX 及原因**。
   - **友好交互**：遇到入参收集、用户/模板选择或 `human_confirm` 确认时，优先使用选项卡、结构化输入框，必要时使用 `generative_ui` 渲染交互界面向用户确认。

---

## 3. 全局 AI 执行规范（Markdown 定制）

1. 点击工具栏 **盾牌图标（全局 AI 执行规范）** 打开独立弹窗。
2. 支持 **分栏（编辑 + 实时预览）** / **仅编辑** / **仅预览** 三种模式，顶部提供常用 Markdown 快捷按钮（`H2`、加粗、斜体、行内代码、代码块、列表、引用）。
3. 支持 `Ctrl+S`（macOS 为 `Cmd+S`）快捷保存，保存后持久化至 `workflows.db` 的 `plugin_settings` 表，**无需重新编译插件**即可对后续所有通过 MCP 启动的工作流生效。
4. 如需还原内置默认规范，点击左下角 **「恢复默认」** 即可。

---

## 4. 已内置的 Yobuzo 推送工作流示例

- **Workflow ID**：`yobuzo-users-fcm-push`（Yobuzo 用户筛选与模板推送工作流）
- **流程**：
  1. `n1` (`trigger`)：接收 `usernameKeyword`（默认 `xu.jingjiang`）与可选 `envName`
  2. `n2` (`mcp_tool` - `dbx_query`)：从 `yobuzo_staging.users` 查询用户名匹配且 `FIREBASE_TOKEN` 非空的用户记录
  3. `n3` (`if`)：校验是否存在有效 Token
  4. `n4` (`mcp_tool` - `list_firebase_envs`)：获取可用 Firebase 环境
  5. `n5` (`human_confirm`)：由人工选择发送给「单个用户」或「所有匹配用户」并确认环境
  6. `n6` (`mcp_tool` - `list_firebase_templates`)：拉取目标环境的通知模板
  7. `n7` (`human_confirm`)：选择模板并确认通知内容
  8. `n9` (`agent_task`)：按选定范围单条或遍历调用 `send_fcm_message` 完成推送并汇总结果

> 运行前请确保 DBX 中 **Yobuzo 环境工作台** 对应的 `yobuzo_staging` MySQL 代理已启动，且目标 Firebase 环境的 Access Token 已获取。

---

## 5. 本地开发与打包命令

```powershell
# 1. 构建前端
cd dbx-plugin-workflow
npm run build

# 2. 打包为 .dbxp 安装包（产物位于 dist/）
npx @dbx-app/plugin-cli package .
```

> **Windows 本地 dev 说明**：若使用 `npx @dbx-app/plugin-cli dev --port 5190` 启动调试，因 `@dbx-app/plugin-cli` 在 Windows 下会向 `cmd.exe` 传入带 `\\?\` 前缀的路径导致 `[dev] ui_build` 报错，调试前可先运行 `npm run build` 并临时注释 `dbx-plugin.toml` 中的 `[dev]` 段，调试结束后再恢复。
