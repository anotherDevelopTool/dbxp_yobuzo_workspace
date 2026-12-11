package main

import (
	"encoding/json"
	"fmt"
	"strings"
	"sync/atomic"
)

// MCP 工具声明。DBX 内置 AI 助手和外部 dbx MCP 服务器通过 mcp/tools 发现
// 这些工具，再通过 mcp/call 调用；普通插件 RPC 对 AI 不可见。
type mcpTool struct {
	Name        string         `json:"name"`
	Description string         `json:"description"`
	InputSchema map[string]any `json:"inputSchema"`
	Annotations map[string]any `json:"annotations,omitempty"`
}

func mcpStr(desc string) map[string]any {
	return map[string]any{"type": "string", "description": desc}
}

func mcpInt(desc string) map[string]any {
	return map[string]any{"type": "integer", "description": desc}
}

func mcpBool(desc string) map[string]any {
	return map[string]any{"type": "boolean", "description": desc}
}

// DBX 只向 inputSchema 明确声明了 connectionId 的工具注入当前绑定连接的 id。
// 不把它放进 required：模型看不到这个字段，值由宿主在转发时补齐。
func mcpSchema(props map[string]any, required ...string) map[string]any {
	all := make(map[string]any, len(props)+1)
	for k, v := range props {
		all[k] = v
	}
	all["connectionId"] = mcpStr("由 DBX 宿主注入，指向当前打开的笔记库连接；不要手动填写。")
	return map[string]any{
		"type":       "object",
		"properties": all,
		"required":   required,
	}
}

const mcpPathHint = "相对笔记库根目录的 .md 文件路径，使用正斜杠，例如 工作/周报.md。先用 list_notes 或 search_notes 获取路径，不要猜路径。"

var mcpToolDefs = []mcpTool{
	{
		Name:        "list_notes",
		Description: "列出笔记库中某个文件夹下的笔记和子文件夹。dir 为空字符串表示根目录。",
		InputSchema: mcpSchema(map[string]any{
			"dir": mcpStr("文件夹路径，使用正斜杠；留空表示笔记库根目录。"),
		}),
		Annotations: map[string]any{"readOnlyHint": true},
	},
	{
		Name:        "search_notes",
		Description: "按关键词搜索笔记的文件名和正文，返回路径、标题与命中片段。适合在不知道具体路径时定位笔记。",
		InputSchema: mcpSchema(map[string]any{
			"query": mcpStr("搜索关键词，支持中文和英文。"),
			"limit": mcpInt("最多返回条数，默认 50，上限 200。"),
		}, "query"),
		Annotations: map[string]any{"readOnlyHint": true},
	},
	{
		Name:        "read_note",
		Description: "读取一篇笔记的完整 Markdown 内容，同时返回 size 与 modifiedAt。修改笔记前应先调用本工具，并把 modifiedAt 传给 write_note 以避免覆盖他人的修改。",
		InputSchema: mcpSchema(map[string]any{
			"path": mcpStr(mcpPathHint),
		}, "path"),
		Annotations: map[string]any{"readOnlyHint": true},
	},
	{
		Name:        "write_note",
		Description: "写入或覆盖一篇笔记。path 必须来自 list_notes / search_notes / read_note 的返回值。强烈建议先 read_note 并把返回的 modifiedAt 作为 expectedModifiedAt 传入；若文件被外部修改，写入会以 CONFLICT 失败，不会静默覆盖。",
		InputSchema: mcpSchema(map[string]any{
			"path":               mcpStr(mcpPathHint),
			"content":            mcpStr("完整的笔记 Markdown 文本，会替换原有内容。"),
			"expectedModifiedAt": mcpInt("read_note 返回的 modifiedAt（Unix 毫秒）。传入后仅在文件未被改动时写入。"),
		}, "path", "content"),
	},
	{
		Name:        "create_note",
		Description: "在指定文件夹新建一篇空笔记，返回新笔记的 path。随后用 write_note 写入正文。标题会被清理成安全的文件名。",
		InputSchema: mcpSchema(map[string]any{
			"dir":   mcpStr("目标文件夹路径，使用正斜杠；留空表示根目录。"),
			"title": mcpStr("笔记标题，用于生成文件名。"),
		}, "title"),
	},
	{
		Name:        "rename_note",
		Description: "重命名一篇笔记或文件夹，保持内容不变。会返回新的 path。",
		InputSchema: mcpSchema(map[string]any{
			"path":    mcpStr(mcpPathHint),
			"newName": mcpStr("新的名称，不含路径分隔符。"),
		}, "path", "newName"),
	},
	{
		Name:        "delete_note",
		Description: "删除一篇笔记或文件夹。默认移入 .trash（若连接开启了回收站），设置 permanent 为 true 则永久删除。此操作不可撤销，执行前必须得到用户确认。",
		InputSchema: mcpSchema(map[string]any{
			"path":      mcpStr(mcpPathHint),
			"permanent": mcpBool("是否永久删除。默认 false，即移入 .trash。"),
		}, "path"),
	},
}

// 工具名是 mcp/tools 返回的名字；宿主会按 <前缀>__<工具名> 暴露，
// 本插件 id 为 miko.md.notes，前缀取最后一段 notes。
var mcpToolMethods = map[string]string{
	"list_notes":   "notes/list",
	"search_notes": "notes/search",
	"read_note":    "notes/read",
	"write_note":   "notes/write",
	"create_note":  "notes/create",
	"rename_note":  "notes/rename",
	"delete_note":  "notes/delete",
}

func (s *server) mcpTools(_ rawParams) (any, *rpcError) {
	return map[string]any{"tools": mcpToolDefs}, nil
}

// mcpToolResult 返回 MCP CallToolResult。工具执行失败通过 isError 表达，
// 而不是让整个 JSON-RPC 调用失败，这样模型能看到错误并自行纠正。
func mcpToolResult(result any, rerr *rpcError) map[string]any {
	if rerr != nil {
		return map[string]any{
			"content": []any{map[string]any{"type": "text", "text": rerr.Message}},
			"isError": true,
		}
	}
	text, err := json.Marshal(result)
	if err != nil {
		return map[string]any{
			"content": []any{map[string]any{"type": "text", "text": "MCP 结果序列化失败: " + err.Error()}},
			"isError": true,
		}
	}
	return map[string]any{
		"content": []any{map[string]any{"type": "text", "text": string(text)}},
		"isError": false,
	}
}

func mcpEncodeParams(p rawParams) json.RawMessage {
	b, err := json.Marshal(p)
	if err != nil {
		return json.RawMessage("{}")
	}
	return b
}

var mcpTempSessionSeq atomic.Uint64

// mcpResolveVault 找到本次工具调用要用的笔记库会话。
// 正常情况下宿主会把 connectionId 注入工具参数；lifecycle 与 connection/connect
// 载荷相同，可作为兜底建立一次性会话。单会话宿主也予以兼容。
func (s *server) mcpResolveVault(args rawParams, lifecycle map[string]json.RawMessage) (*Vault, string, *rpcError) {
	lc := rawParams(lifecycle)
	cid := args.str("connectionId")
	if strings.TrimSpace(cid) == "" {
		cid = lc.str("connectionId")
	}
	if strings.TrimSpace(cid) == "" {
		cid = lc.conn().id
	}
	if strings.TrimSpace(cid) != "" {
		if v, rerr := s.session(cid); rerr == nil {
			return v, cid, nil
		}
	}

	if lc.raw("connection") != nil {
		v, rerr := vaultFromParams(lc)
		if rerr != nil {
			return nil, "", rerr
		}
		key := fmt.Sprintf("mcp-temp-%d", mcpTempSessionSeq.Add(1))
		s.mu.Lock()
		s.sessions[key] = v
		s.mu.Unlock()
		return v, key, nil
	}

	s.mu.Lock()
	defer s.mu.Unlock()
	if len(s.sessions) == 1 {
		for id, v := range s.sessions {
			if v != nil {
				return v, id, nil
			}
		}
	}
	return nil, "", errSession()
}

func (s *server) mcpCall(p rawParams) (any, *rpcError) {
	tool, _ := rawToString(p.raw("tool"))
	method, ok := mcpToolMethods[tool]
	if !ok {
		return mcpToolResult(nil, errParams("UNKNOWN_TOOL", "未知工具: "+tool)), nil
	}

	args := rawParams{}
	if raw := p.raw("arguments"); raw != nil {
		parsed, perr := parseParams(raw)
		if perr != nil {
			return mcpToolResult(nil, errParams("INVALID_REQUEST", "arguments 必须是 JSON 对象")), nil
		}
		args = parsed
	}

	_, cid, rerr := s.mcpResolveVault(args, p.object("lifecycle"))
	if rerr != nil {
		return mcpToolResult(nil, rerr), nil
	}
	if strings.HasPrefix(cid, "mcp-temp-") {
		defer func() {
			s.mu.Lock()
			delete(s.sessions, cid)
			s.mu.Unlock()
		}()
	}

	params := rawParams{}
	for k, v := range args {
		// dbx_connection / connectionName 是宿主的连接选择参数，不是笔记方法参数。
		if k == "dbx_connection" || k == "connectionName" {
			continue
		}
		params[k] = v
	}
	cidJSON, _ := json.Marshal(cid)
	params["connectionId"] = cidJSON

	result, rerr := s.invoke(method, mcpEncodeParams(params))
	return mcpToolResult(result, rerr), nil
}
