#!/usr/bin/env python3
"""Generate enriched API Catalog for the Postman-like App Simulation Playground.

Scans:
  - Backend OpenAPI spec: YOBUZO_SERVER/yobuzo-http/src/main/resources/yobuzoService.yaml
  - Backend Kotlin handlers & actions (SQL mapping + fallback req/res inference)
  - 5 Frontend apps: YOBUZO_PLUS, YOBUZO_APP, YOBUZO_ADMIN, YOBUZO_DESK, YOBUZO_USER

Outputs:
  - tools/api-playground/data/api-catalog.json
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import re
import subprocess
from pathlib import Path
from typing import Any

import yaml

WORKSPACE_ROOT = Path(__file__).resolve().parent.parent
SERVER_ROOT = WORKSPACE_ROOT / "YOBUZO_SERVER"
OPENAPI_PATH = SERVER_ROOT / "yobuzo-http" / "src" / "main" / "resources" / "yobuzoService.yaml"
KOTLIN_SRC = SERVER_ROOT / "yobuzo-http" / "src" / "main" / "kotlin"

PLUS_SRC = WORKSPACE_ROOT / "YOBUZO_PLUS" / "src"
APP_LIB = WORKSPACE_ROOT / "YOBUZO_APP" / "lib"
ADMIN_SRC = WORKSPACE_ROOT / "YOBUZO_ADMIN" / "src"
DESK_SRC = WORKSPACE_ROOT / "YOBUZO_DESK" / "src"
USER_SRC = WORKSPACE_ROOT / "YOBUZO_USER" / "src"
AWS_ROOT = WORKSPACE_ROOT / "YOBUZO_AWS"
SF_ROOT = WORKSPACE_ROOT / "888-itforce-office"

OUT_DIR = WORKSPACE_ROOT / "tools" / "api-playground" / "data"
OUT_JSON = OUT_DIR / "api-catalog.json"
SUMMARY_JA_PATH = OUT_DIR / "summary-ja.json"


def apply_custom_roots(args: argparse.Namespace) -> None:
    """Allow overriding project scan directories via CLI arguments."""
    global WORKSPACE_ROOT, SERVER_ROOT, OPENAPI_PATH, KOTLIN_SRC
    global PLUS_SRC, APP_LIB, ADMIN_SRC, DESK_SRC, USER_SRC, AWS_ROOT, SF_ROOT
    global OUT_DIR, OUT_JSON, SUMMARY_JA_PATH
    if getattr(args, "server_root", None):
        SERVER_ROOT = Path(args.server_root).resolve()
        WORKSPACE_ROOT = SERVER_ROOT.parent
        OPENAPI_PATH = SERVER_ROOT / "yobuzo-http" / "src" / "main" / "resources" / "yobuzoService.yaml"
        KOTLIN_SRC = SERVER_ROOT / "yobuzo-http" / "src" / "main" / "kotlin"
    if getattr(args, "plus_root", None):
        PLUS_SRC = Path(args.plus_root).resolve() / "src"
    if getattr(args, "app_root", None):
        APP_LIB = Path(args.app_root).resolve() / "lib"
    if getattr(args, "admin_root", None):
        ADMIN_SRC = Path(args.admin_root).resolve() / "src"
    if getattr(args, "desk_root", None):
        DESK_SRC = Path(args.desk_root).resolve() / "src"
    if getattr(args, "user_root", None):
        USER_SRC = Path(args.user_root).resolve() / "src"
    if getattr(args, "aws_root", None):
        AWS_ROOT = Path(args.aws_root).resolve()
    if getattr(args, "sf_root", None):
        SF_ROOT = Path(args.sf_root).resolve()
    if getattr(args, "output", None):
        OUT_JSON = Path(args.output).resolve()
        OUT_DIR = OUT_JSON.parent
    if getattr(args, "summary_ja", None):
        SUMMARY_JA_PATH = Path(args.summary_ja).resolve()

SQL_KEYWORDS = ("SELECT", "WITH", "INSERT", "UPDATE", "DELETE")
TABLE_RE = re.compile(
    r"\b(?:FROM|JOIN|INTO|UPDATE)\s+`?([a-zA-Z_][a-zA-Z0-9_]*)`?",
    re.IGNORECASE,
)


def normalize_url(url: str) -> str:
    """Normalize JS template params, concatenated vars, and OpenAPI params to {param}."""
    url = url.strip()
    url = url.split("?")[0]
    url = re.sub(r"\$\{[^}]+\}", "{param}", url)
    url = re.sub(r"\$[a-zA-Z_][a-zA-Z0-9_]*", "{param}", url)
    url = re.sub(r"\{[^}]+\}", "{param}", url)
    # Collapse duplicate slashes
    url = re.sub(r"/{2,}", "/", url)
    if len(url) > 1 and url.endswith("/"):
        url = url.rstrip("/")
    return url


def extract_concat_url(expr: str) -> str:
    """Convert JS string concatenation expression like '/a/' + id + '/b' into '/a/{param}/b'."""
    parts: list[str] = []
    # Split on + outside quotes
    token_re = re.compile(r"""(['"`])(.*?)\1|([^+'"`\s,]+)""")
    for m in token_re.finditer(expr):
        if m.group(1) is not None:
            seg = m.group(2)
            # Replace template expressions inside backticks
            seg = re.sub(r"\$\{[^}]+\}", "{param}", seg)
            parts.append(seg)
        elif m.group(3) is not None:
            ident = m.group(3).strip()
            if ident:
                parts.append("{param}")
    joined = "".join(parts)
    # Strip query string part
    joined = joined.split("?")[0]
    return joined


def get_git_commit() -> str | None:
    try:
        res = subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            cwd=str(WORKSPACE_ROOT),
            capture_output=True,
            text=True,
            timeout=5,
        )
        if res.returncode == 0:
            return res.stdout.strip()
    except Exception:
        pass
    return None


def resolve_package_dir(path: str) -> str:
    if not path.startswith("/api"):
        return "yobuzo/face/handler"
    if "/v1/platform" in path or "/platform/" in path:
        return "yobuzo/systemPlatform/handler"
    if path.startswith("/api/v1/schedule/"):
        return "yobuzo/schedule/handler"
    if "/welfare/" in path or path.startswith("/api/welfare"):
        return "yobuzo/welfare/handler"
    if "/sys/" in path or path.startswith("/api/sys"):
        return "yobuzo/admin/handler"
    if "/sf/" in path or path.startswith("/api/sf"):
        return "yobuzo/sf/handler"
    return "yobuzo/app/handler"


def extract_kotlin_functions(file_path: Path) -> dict[str, dict[str, Any]]:
    if not file_path.exists():
        return {}
    lines = file_path.read_text(encoding="utf-8", errors="ignore").splitlines()
    funcs: dict[str, dict[str, Any]] = {}
    fun_re = re.compile(r"^\s*(?:(?:private|internal|public|override)\s+)?(?:suspend\s+)?fun\s+([a-zA-Z0-9_]+)\s*\(")

    i = 0
    while i < len(lines):
        m = fun_re.match(lines[i])
        if not m:
            i += 1
            continue
        name = m.group(1)
        start_line = i + 1
        brace_depth = 0
        opened = False
        j = i
        while j < len(lines):
            for ch in lines[j]:
                if ch == "{":
                    brace_depth += 1
                    opened = True
                elif ch == "}":
                    brace_depth -= 1
            if opened and brace_depth <= 0:
                break
            j += 1
        end_line = min(j + 1, len(lines))
        funcs[name] = {
            "startLine": start_line,
            "endLine": end_line,
            "body": "\n".join(lines[i:end_line]),
        }
        i = j + 1
    return funcs


def extract_aws_ops(body: str) -> list[dict[str, str]]:
    """Extract AWS SDK interactions (EventBridge Scheduler, S3, SQS/Lambda) with CRUD classification."""
    if not body:
        return []
    cleaned = "\n".join(line for line in body.splitlines() if not line.lstrip().startswith("//"))
    ops: list[dict[str, str]] = []
    seen: set[tuple[str, str, str]] = set()

    patterns = [
        (r"\b(WelfareCommonHandler\.createAwsSchedule)\s*\(", "EventBridge", "C"),
        (r"\b(STContext\.getSchedulerClient\(\)\.createSchedule)\s*\(", "EventBridge", "C"),
        (r"\b(WelfareCommonHandler\.deleteAwsSchedule)\s*\(", "EventBridge", "D"),
        (r"\b(STContext\.getSchedulerClient\(\)\.deleteSchedule)\s*\(", "EventBridge", "D"),
        (r"\b(deleteScheduleAfterRollback)\s*\(", "EventBridge", "D"),
        (r"\b(S3Utils\.uploadFile)\s*\(", "S3", "C"),
        (r"\b(S3Utils\.downloadFile)\s*\(", "S3", "R"),
        (r"\b(S3Utils\.deleteFile)\s*\(", "S3", "D"),
        (r"\b(CreateGiftCodeSqsInvoker)\b", "SQS", "C"),
        (r"\b(PushUserArticleLambdaInvoker)\b", "Lambda", "C"),
    ]
    for pat, service, crud in patterns:
        for m in re.finditer(pat, cleaned):
            method = m.group(1)
            key = (service, crud, method)
            if key in seen:
                continue
            seen.add(key)
            ops.append({"service": service, "op": crud, "method": method})
    return ops


def extract_notifications_info(body: str) -> tuple[list[str], list[str]]:
    """Detect EmailProxy and Firebase/FCM push notification calls in a Kotlin handler body."""
    if not body:
        return [], []
    # Strip single-line comments so commented-out calls are not counted
    cleaned_lines = [line for line in body.splitlines() if not line.lstrip().startswith("//")]
    cleaned = "\n".join(cleaned_lines)

    email_calls: set[str] = set()
    for m in re.finditer(r"\b(EmailProxy\.[a-zA-Z0-9_]+)\s*\(", cleaned):
        email_calls.add(m.group(1))
    for m in re.finditer(r"\b([A-Za-z0-9_]+Handler\.sendMail[a-zA-Z0-9_]*)\s*\(", cleaned):
        email_calls.add(m.group(1))
    for m in re.finditer(r"EmailVerticle\.Companion\.ACTION\.([a-zA-Z0-9_]+)", cleaned):
        email_calls.add(f"EmailVerticle.{m.group(1)}")

    push_calls: set[str] = set()
    for m in re.finditer(r"\b(FirebasePushProxy\.[a-zA-Z0-9_]+)\s*\(", cleaned):
        push_calls.add(m.group(1))
    for m in re.finditer(r"\b(FirebaseHandler\.[a-zA-Z0-9_]+)\s*\(", cleaned):
        push_calls.add(m.group(1))
    if "PushUserArticleLambdaInvoker" in cleaned:
        push_calls.add("PushUserArticleLambdaInvoker (pushUserArticle Lambda)")

    return sorted(email_calls), sorted(push_calls)


def extract_sql_info(body: str) -> list[dict[str, Any]]:
    results: list[dict[str, Any]] = []
    for m in re.finditer(r'"""(.*?)"""', body, re.DOTALL):
        raw = m.group(1)
        cleaned = "\n".join(
            line.lstrip().lstrip("|").strip() for line in raw.splitlines() if line.strip()
        )
        upper = cleaned.lstrip().upper()
        if not any(upper.startswith(k) for k in SQL_KEYWORDS):
            continue
        stmt_type = upper.split()[0]
        tables = sorted(
            {t.lower() for t in TABLE_RE.findall(cleaned) if t.lower() not in {"select", "dual"}}
        )
        preview = re.sub(r"\s+", " ", cleaned)[:180]
        results.append({"type": stmt_type, "tables": tables, "preview": preview})

    if not results:
        for m in re.finditer(
            r'"((?:SELECT|INSERT|UPDATE|DELETE|WITH)\b[^"]{10,})"', body, re.IGNORECASE
        ):
            cleaned = m.group(1)
            stmt_type = cleaned.lstrip().upper().split()[0]
            tables = sorted(
                {t.lower() for t in TABLE_RE.findall(cleaned) if t.lower() not in {"select", "dual"}}
            )
            results.append({"type": stmt_type, "tables": tables, "preview": cleaned[:180]})
    return results


def infer_kotlin_request_fields(body: str) -> dict[str, Any]:
    """Infer request fields from a Kotlin handler function body."""
    fields: dict[str, dict[str, Any]] = {}
    required: set[str] = set()

    checker_tmap = {
        "String": "string",
        "Int": "integer",
        "Integer": "integer",
        "Long": "integer",
        "Number": "integer",
        "Double": "number",
        "Float": "number",
        "Boolean": "boolean",
        "JsonArray": "array",
        "JsonObject": "object",
    }

    # ParamChecker validators: RequiredChecker<String>("field", ...), CustomChecker<Double>("offset", ...), etc.
    for m in re.finditer(
        r"(Required|Length|Custom|Regex|Range|Email|Phone|NotEmpty|NotBlank|Enum|Date|Time|List|Min|Max)Checker(?:<([^>]+)>)?\(\s*\"([a-zA-Z0-9_]+)\"",
        body,
    ):
        kind, ktype, name = m.group(1), (m.group(2) or "").strip(), m.group(3)
        if kind == "Required":
            required.add(name)
        inferred_type = checker_tmap.get(ktype, "string")
        if name not in fields:
            fields[name] = {"type": inferred_type, "source": "code"}
        elif fields[name]["type"] == "string" and inferred_type != "string":
            fields[name]["type"] = inferred_type

    # params.getXxx("field")
    tmap = {
        "String": "string",
        "Integer": "integer",
        "Long": "integer",
        "Boolean": "boolean",
        "Double": "number",
        "Float": "number",
        "JsonObject": "object",
        "JsonArray": "array",
        "Value": "string",
    }
    for m in re.finditer(
        r'params\s*(?:\?|\.)\s*\.?\s*get(String|Integer|Long|Boolean|Double|Float|JsonObject|JsonArray|Value)\(\s*"([a-zA-Z0-9_]+)"',
        body,
    ):
        ktype, name = m.group(1), m.group(2)
        inferred_type = tmap.get(ktype, "string")
        if name not in fields:
            fields[name] = {"type": inferred_type, "source": "code"}
        elif fields[name]["type"] == "string" and inferred_type != "string":
            fields[name]["type"] = inferred_type

    # params.containsKey("field")
    for m in re.finditer(r'params\.containsKey\(\s*"([a-zA-Z0-9_]+)"', body):
        name = m.group(1)
        fields.setdefault(name, {"type": "string", "source": "code"})

    # Normalize likely integer pagination/count fields typed as Double in Vert.x
    for name, meta in fields.items():
        low = name.lower()
        if meta["type"] == "number" and any(k in low for k in ("offset", "count", "page", "limit", "size", "id", "status", "type", "flg")):
            meta["type"] = "integer"

    path_params = sorted(set(re.findall(r'pathParam\(\s*"([a-zA-Z0-9_]+)"', body)))
    query_params = sorted(set(re.findall(r'queryParam\(\s*"([a-zA-Z0-9_]+)"', body)))
    return {
        "properties": fields,
        "required": sorted(required),
        "pathParams": path_params,
        "queryParams": query_params,
    }


def _guess_kotlin_expr_type(expr: str) -> str:
    e = expr.strip()
    if e.startswith('"') or e.endswith("Name") or e.endswith("Email") or e.endswith("Phone") or e.endswith("Address") or e.endswith("Token") or e == "token":
        return "string"
    if e.startswith("JsonArray") or e.endswith("List") or e.endswith("items") or e.endswith("Array") or ".map" in e:
        return "array"
    if e.startswith("JsonObject") or e.endswith("Json()") or e.endswith("Data"):
        return "object"
    if e in ("true", "false") or e.endswith("Flg") or e.startswith("is") or e.startswith("has"):
        return "boolean"
    if re.fullmatch(r"-?\d+", e) or e.endswith("Count") or e.endswith("count") or e.endswith("Id") or e.endswith("ID"):
        return "integer"
    if re.fullmatch(r"-?\d+\.\d+", e):
        return "number"
    return "string"


def _extract_balanced_call(text: str, open_paren_idx: int) -> str:
    """Return content inside balanced parentheses starting at open_paren_idx."""
    depth = 0
    in_str = False
    esc = False
    for i in range(open_paren_idx, len(text)):
        ch = text[i]
        if esc:
            esc = False
            continue
        if ch == "\\" and in_str:
            esc = True
            continue
        if ch == '"':
            in_str = not in_str
            continue
        if in_str:
            continue
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return text[open_paren_idx + 1 : i]
    return ""


def _parse_json_object_puts(expr: str, var_schemas: dict[str, dict[str, Any]], depth: int = 0) -> dict[str, Any]:
    """Parse chained JsonObject().put("k", v) calls into an OpenAPI-like object schema."""
    if depth > 4:
        return {"type": "object"}
    props: dict[str, Any] = {}
    i = 0
    while True:
        idx = expr.find(".put(", i)
        if idx == -1:
            break
        inner = _extract_balanced_call(expr, idx + 4)
        i = idx + 5 + len(inner)
        if not inner:
            continue
        km = re.match(r'\s*"([a-zA-Z0-9_]+)"\s*,\s*(.*)\s*$', inner, re.DOTALL)
        if not km:
            continue
        key, val_expr = km.group(1), km.group(2).strip()
        if val_expr in var_schemas:
            props[key] = var_schemas[val_expr]
        elif val_expr.startswith("JsonObject(") and ".put(" in val_expr:
            props[key] = _parse_json_object_puts(val_expr, var_schemas, depth + 1)
        elif val_expr.startswith("jsonObjectOf("):
            props[key] = {"type": "object", "source": "code"}
        else:
            vtype = _guess_kotlin_expr_type(val_expr)
            if vtype == "array":
                props[key] = {"type": "array", "items": {"type": "object"}, "source": "code"}
            else:
                props[key] = {"type": vtype, "source": "code"}
    return {"type": "object", "properties": props, "source": "code"}


def infer_kotlin_response_schema(body: str) -> dict[str, Any] | None:
    """Infer response JSON schema from a Kotlin handler's JsonObject().put() / STResponse.ok() calls."""
    if not body:
        return None

    # 1. Collect local JsonObject variable assignments
    var_schemas: dict[str, dict[str, Any]] = {}
    for m in re.finditer(r"val\s+([a-zA-Z0-9_]+)\s*=\s*JsonObject\s*\([^)]*\)", body):
        var_name = m.group(1)
        start = m.start()
        # Capture chained .put(...) lines following the assignment
        tail = body[start : start + 2500]
        # Stop at blank line or next val/return/if/try/catch/when
        stop_m = re.search(r"\n\s*(?:val\s+|var\s+|return\s+|if\s*\(|try\s*\{|catch\s*\(|}\s*catch|\n)", tail[m.end() - start :])
        chunk = tail[: (m.end() - start) + stop_m.start()] if stop_m else tail
        parsed = _parse_json_object_puts(chunk, var_schemas)
        if parsed.get("properties"):
            var_schemas[var_name] = parsed

    # Also capture `varName.put("k", v)` mutations
    for m in re.finditer(r"\b([a-zA-Z0-9_]+)\.put\(\s*\"([a-zA-Z0-9_]+)\"\s*,\s*([^)\n]+)", body):
        vname, key, val_expr = m.group(1), m.group(2), m.group(3).strip()
        if vname in var_schemas:
            if val_expr in var_schemas:
                var_schemas[vname]["properties"][key] = var_schemas[val_expr]
            else:
                vtype = _guess_kotlin_expr_type(val_expr)
                var_schemas[vname]["properties"][key] = (
                    {"type": "array", "items": {"type": "object"}, "source": "code"}
                    if vtype == "array"
                    else {"type": vtype, "source": "code"}
                )

    # 2. Find STResponse.ok(...) return payloads
    ok_payload: dict[str, Any] | None = None
    for m in re.finditer(r"STResponse\.ok\s*\(", body):
        inner = _extract_balanced_call(body, m.end() - 1).strip()
        if not inner:
            ok_payload = {"type": "object", "properties": {}, "source": "code"}
            break
        if inner in var_schemas:
            ok_payload = var_schemas[inner]
            break
        if "JsonObject" in inner and ".put(" in inner:
            parsed = _parse_json_object_puts(inner, var_schemas)
            if parsed.get("properties"):
                ok_payload = parsed
                break
        if inner.endswith("toJson()"):
            ok_payload = {"type": "object", "properties": {"data": {"type": "object", "source": "code"}}, "source": "code"}
            break

    if ok_payload is None:
        return None

    # Wrap with standard STResponse envelope if status/message not already present
    props = dict(ok_payload.get("properties") or {})
    envelope: dict[str, Any] = {
        "status": {"type": "integer", "example": 200},
        "message": {"type": "string", "example": "OK"},
    }
    for k, v in props.items():
        envelope[k] = v

    return {
        "type": "object",
        "properties": envelope,
        "description": "从 Kotlin Handler STResponse.ok(...) 自动抽取",
        "source": "code",
    }


class OpenAPISchemaResolver:
    def __init__(self, spec: dict[str, Any]) -> None:
        self.spec = spec
        self.components = spec.get("components") or {}

    def resolve_ref(self, ref: str) -> Any:
        if not ref.startswith("#/"):
            return None
        node: Any = self.spec
        for part in ref[2:].split("/"):
            if isinstance(node, dict) and part in node:
                node = node[part]
            else:
                return None
        return node

    def expand(self, obj: Any, seen: set[str] | None = None, depth: int = 0) -> Any:
        if depth > 7 or obj is None:
            return obj
        if seen is None:
            seen = set()
        if isinstance(obj, list):
            return [self.expand(item, seen, depth + 1) for item in obj]
        if not isinstance(obj, dict):
            return obj
        if "$ref" in obj:
            ref = obj["$ref"]
            if ref in seen:
                return {"type": "object", "description": f"Circular ref: {ref.split('/')[-1]}"}
            target = self.resolve_ref(ref)
            if target is None:
                return {"type": "object", "description": f"Unresolved ref: {ref}"}
            merged = self.expand(target, seen | {ref}, depth + 1)
            if isinstance(merged, dict):
                result = dict(merged)
                for k, v in obj.items():
                    if k != "$ref":
                        result[k] = self.expand(v, seen, depth + 1)
                return result
            return merged
        return {k: self.expand(v, seen, depth + 1) for k, v in obj.items()}

    def build_sample(self, schema: Any, field_name: str = "", depth: int = 0) -> Any:
        if depth > 5 or not isinstance(schema, dict):
            return None
        if "example" in schema and schema["example"] is not None:
            return schema["example"]
        if "default" in schema and schema["default"] is not None:
            return schema["default"]
        if "enum" in schema and isinstance(schema["enum"], list) and schema["enum"]:
            return schema["enum"][0]

        if "allOf" in schema and isinstance(schema["allOf"], list):
            merged: dict[str, Any] = {}
            for sub in schema["allOf"]:
                val = self.build_sample(sub, field_name, depth + 1)
                if isinstance(val, dict):
                    merged.update(val)
            return merged
        if "oneOf" in schema and isinstance(schema["oneOf"], list) and schema["oneOf"]:
            return self.build_sample(schema["oneOf"][0], field_name, depth + 1)
        if "anyOf" in schema and isinstance(schema["anyOf"], list) and schema["anyOf"]:
            return self.build_sample(schema["anyOf"][0], field_name, depth + 1)

        stype = schema.get("type")
        if stype == "object" or "properties" in schema:
            props = schema.get("properties") or {}
            return {
                k: self.build_sample(v, k, depth + 1)
                for k, v in props.items()
            }
        if stype == "array":
            items = schema.get("items") or {}
            sample_item = self.build_sample(items, field_name, depth + 1)
            return [sample_item] if sample_item is not None else []
        if stype == "integer":
            return 1 if "page" in field_name.lower() else (20 if "size" in field_name.lower() or "limit" in field_name.lower() else 0)
        if stype == "number":
            return 0
        if stype == "boolean":
            return False
        if stype == "string":
            fmt = schema.get("format", "")
            low = field_name.lower()
            if fmt == "date":
                return dt.date.today().isoformat()
            if fmt in ("date-time", "datetime"):
                return dt.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
            if "email" in low or "mail" in low:
                return "test@example.com"
            if "phone" in low or "tel" in low:
                return "09012345678"
            return ""
        return None


def parse_backend() -> tuple[list[dict[str, Any]], dict[str, Any]]:
    spec = yaml.safe_load(OPENAPI_PATH.read_text(encoding="utf-8"))
    resolver = OpenAPISchemaResolver(spec)
    paths = spec.get("paths", {})
    security_schemes = (spec.get("components") or {}).get("securitySchemes") or {}
    default_security = spec.get("security") or []

    kt_cache: dict[Path, dict[str, dict[str, Any]]] = {}
    action_files: dict[str, Path] = {p.stem: p for p in KOTLIN_SRC.rglob("*Action.kt")}
    handler_files: list[Path] = sorted(KOTLIN_SRC.rglob("*Handler.kt"))

    def get_funcs(path: Path) -> dict[str, dict[str, Any]]:
        if path not in kt_cache:
            kt_cache[path] = extract_kotlin_functions(path)
        return kt_cache[path]

    op_index: dict[str, list[Path]] = {}
    for hf in handler_files:
        for fn_name in get_funcs(hf):
            op_index.setdefault(fn_name, []).append(hf)

    action_call_re = re.compile(r"\b([A-Z][A-Za-z0-9_]*Action)\.([a-zA-Z0-9_]+)\s*\(")
    entries: list[dict[str, Any]] = []

    for api_path, methods in paths.items():
        if not isinstance(methods, dict):
            continue
        path_level_params = resolver.expand(methods.get("parameters") or [])
        for http_method, op in methods.items():
            if http_method.lower() not in {"get", "post", "put", "patch", "delete", "head", "options"}:
                continue
            if not isinstance(op, dict) or "operationId" not in op:
                continue
            op_id = op["operationId"]
            method_upper = http_method.upper()
            pkg_dir = resolve_package_dir(api_path)
            candidates = op_index.get(op_id, [])
            handler_file = next(
                (c for c in candidates if pkg_dir in c.as_posix()),
                candidates[0] if candidates else None,
            )

            handler_info = None
            handler_body = ""
            actions_info: list[dict[str, Any]] = []

            if handler_file:
                handler_cls = handler_file.stem
                fn = get_funcs(handler_file).get(op_id)
                if fn:
                    handler_body = fn["body"]
                    rel_h = handler_file.relative_to(WORKSPACE_ROOT).as_posix()
                    handler_info = f"{rel_h}:{fn['startLine']}-{fn['endLine']} ({handler_cls}.{op_id})"
                    seen_actions: set[tuple[str, str]] = set()
                    for act_cls, act_fn in action_call_re.findall(handler_body):
                        if (act_cls, act_fn) in seen_actions:
                            continue
                        seen_actions.add((act_cls, act_fn))
                        act_file = action_files.get(act_cls)
                        sqls: list[dict[str, Any]] = []
                        act_loc = f"{act_cls}.{act_fn}"
                        if act_file:
                            a_fn = get_funcs(act_file).get(act_fn)
                            rel_a = act_file.relative_to(WORKSPACE_ROOT).as_posix()
                            if a_fn:
                                act_loc = f"{rel_a}:{a_fn['startLine']}-{a_fn['endLine']} ({act_cls}.{act_fn})"
                                sqls = extract_sql_info(a_fn["body"])
                        actions_info.append({"action": act_loc, "sqls": sqls})

            # Parameters (merge path-level + op-level)
            op_params = resolver.expand(op.get("parameters") or [])
            merged_params: list[dict[str, Any]] = []
            seen_param_keys: set[tuple[str, str]] = set()
            for p in list(op_params) + list(path_level_params):
                if not isinstance(p, dict):
                    continue
                pname = p.get("name", "")
                pin = p.get("in", "query")
                if not pname or (pin, pname) in seen_param_keys:
                    continue
                seen_param_keys.add((pin, pname))
                p_schema = p.get("schema") if isinstance(p.get("schema"), dict) else {}
                merged_params.append(
                    {
                        "name": pname,
                        "in": pin,
                        "required": bool(p.get("required", pin == "path")),
                        "description": (p.get("description") or "").strip(),
                        "type": p_schema.get("type", "string"),
                        "schema": p_schema,
                        "default": resolver.build_sample(p_schema, pname),
                    }
                )

            # Ensure path template params exist in merged_params
            for tpl_param in re.findall(r"\{([a-zA-Z0-9_]+)\}", api_path):
                if ("path", tpl_param) not in seen_param_keys:
                    merged_params.append(
                        {
                            "name": tpl_param,
                            "in": "path",
                            "required": True,
                            "description": "Path parameter",
                            "type": "string",
                            "schema": {"type": "string"},
                            "default": "",
                        }
                    )
                    seen_param_keys.add(("path", tpl_param))

            # RequestBody
            request_body = None
            req_source = "none"
            raw_rb = op.get("requestBody")
            if isinstance(raw_rb, dict):
                rb = resolver.expand(raw_rb)
                content = rb.get("content") or {}
                media_type = "application/json" if "application/json" in content else next(iter(content.keys()), None)
                if media_type and isinstance(content.get(media_type), dict):
                    schema = content[media_type].get("schema") or {}
                    sample = resolver.build_sample(schema)
                    request_body = {
                        "required": bool(rb.get("required", False)),
                        "contentType": media_type,
                        "description": (rb.get("description") or "").strip(),
                        "schema": schema,
                        "sample": sample,
                        "source": "openapi",
                    }
                    req_source = "openapi"

            # Merge Request fields from Kotlin Handler (codebase scan supplements/completes OpenAPI)
            inferred = infer_kotlin_request_fields(handler_body) if handler_body else {}
            inf_props = inferred.get("properties") or {}
            inf_req = set(inferred.get("required") or [])

            if method_upper in {"POST", "PUT", "PATCH"}:
                if request_body is None and inf_props:
                    inferred_schema = {
                        "type": "object",
                        "required": sorted(inf_req),
                        "properties": {
                            k: {"type": v["type"], "description": "Kotlin Handler コードから抽出"}
                            for k, v in inf_props.items()
                        },
                    }
                    request_body = {
                        "required": bool(inf_req),
                        "contentType": "application/json",
                        "description": "Kotlin Handler コードから自動抽出したリクエスト項目",
                        "schema": inferred_schema,
                        "sample": resolver.build_sample(inferred_schema),
                        "source": "code",
                    }
                    req_source = "code"
                elif request_body is not None and inf_props:
                    schema = request_body.get("schema")
                    if isinstance(schema, dict):
                        props = schema.setdefault("properties", {})
                        changed_by_code = False
                        for k, v in inf_props.items():
                            code_type = v["type"]
                            if k not in props:
                                props[k] = {"type": code_type, "description": "Kotlin Handler コードから追加"}
                                changed_by_code = True
                            elif isinstance(props[k], dict):
                                oa_type = props[k].get("type")
                                # Code takes precedence over yobuzoService.yaml on type conflicts
                                if code_type and oa_type and code_type != oa_type and code_type != "string":
                                    props[k]["type"] = code_type
                                    props[k]["description"] = f"コード実実装で型を上書き (参考OpenAPI: {oa_type})"
                                    props[k].pop("example", None)
                                    props[k].pop("default", None)
                                    changed_by_code = True
                        if inf_req:
                            cur_req = set(schema.get("required") or [])
                            if not inf_req.issubset(cur_req):
                                schema["required"] = sorted(cur_req | inf_req)
                        if changed_by_code:
                            request_body["sample"] = resolver.build_sample(schema)
                            request_body["source"] = "code+openapi"
                            req_source = "code+openapi"
            else:
                # For GET / DELETE / HEAD, merge params read via params.getXxx / ParamChecker / queryParam as query params
                for qp, v in inf_props.items():
                    if ("query", qp) not in seen_param_keys and ("path", qp) not in seen_param_keys:
                        p_schema = {"type": v["type"]}
                        merged_params.append(
                            {
                                "name": qp,
                                "in": "query",
                                "required": qp in inf_req,
                                "description": "从 Kotlin Handler 抽取",
                                "type": v["type"],
                                "schema": p_schema,
                                "default": resolver.build_sample(p_schema, qp),
                                "source": "code",
                            }
                        )
                        seen_param_keys.add(("query", qp))
                        req_source = "openapi+code" if req_source == "openapi" else "code"

            for qp in inferred.get("queryParams", []):
                if ("query", qp) not in seen_param_keys:
                    merged_params.append(
                        {
                            "name": qp,
                            "in": "query",
                            "required": False,
                            "description": "从 Kotlin Handler 抽取",
                            "type": "string",
                            "schema": {"type": "string"},
                            "default": "",
                            "source": "code",
                        }
                    )
                    seen_param_keys.add(("query", qp))
                    req_source = "openapi+code" if req_source == "openapi" else "code"

            # Responses
            responses_out: dict[str, Any] = {}
            has_resp_schema = False
            resp_source = "none"
            for status_code, raw_resp in (op.get("responses") or {}).items():
                if not isinstance(raw_resp, dict):
                    continue
                resp = resolver.expand(raw_resp)
                content = resp.get("content") or {}
                media_type = "application/json" if "application/json" in content else next(iter(content.keys()), None)
                schema = None
                sample = None
                if media_type and isinstance(content.get(media_type), dict):
                    schema = content[media_type].get("schema")
                    if schema:
                        has_resp_schema = True
                        resp_source = "openapi"
                        sample = resolver.build_sample(schema)
                responses_out[str(status_code)] = {
                    "description": (resp.get("description") or "").strip(),
                    "contentType": media_type or "application/json",
                    "schema": schema,
                    "sample": sample,
                }

            # Merge Response fields from Kotlin Handler
            inferred_resp = infer_kotlin_response_schema(handler_body) if handler_body else None
            if inferred_resp is not None:
                resp_200 = responses_out.get("200")
                if resp_200 is None or not resp_200.get("schema"):
                    responses_out["200"] = {
                        "description": "OK (从 Kotlin Handler 抽取)",
                        "contentType": "application/json",
                        "schema": inferred_resp,
                        "sample": resolver.build_sample(inferred_resp),
                        "source": "code",
                    }
                    has_resp_schema = True
                    resp_source = "code"
                else:
                    # Supplement missing keys into existing OpenAPI 200 schema
                    existing_schema = resp_200["schema"]
                    if isinstance(existing_schema, dict):
                        ex_props = existing_schema.setdefault("properties", {})
                        inf_r_props = inferred_resp.get("properties") or {}
                        merged_any = False
                        for rk, rv in inf_r_props.items():
                            if rk not in ex_props:
                                ex_props[rk] = rv
                                merged_any = True
                            elif (
                                isinstance(ex_props[rk], dict)
                                and isinstance(rv, dict)
                                and ex_props[rk].get("type") == "object"
                                and not ex_props[rk].get("properties")
                                and rv.get("properties")
                            ):
                                ex_props[rk]["properties"] = rv["properties"]
                                merged_any = True
                        if merged_any:
                            resp_200["sample"] = resolver.build_sample(existing_schema)
                            resp_200["source"] = "openapi+code"
                            resp_source = "openapi+code"

            sec = op.get("security") if "security" in op else default_security
            requires_auth = bool(sec) or any(
                k for k in ("JWTAuth",) if k in security_schemes and "/login" not in api_path.lower() and "/common/" not in api_path.lower()
            )
            # Be explicit when security is explicitly set to []
            if "security" in op and op["security"] == []:
                requires_auth = False

            all_tables = sorted(
                {t for a in actions_info for s in a.get("sqls", []) for t in s.get("tables", [])}
            )
            write_types = {"INSERT", "UPDATE", "DELETE", "REPLACE", "MERGE"}
            mutation_ops = sorted(
                {
                    s.get("type", "").upper()
                    for a in actions_info
                    for s in a.get("sqls", [])
                    if s.get("type", "").upper() in write_types
                }
            )
            mutation_tables = sorted(
                {
                    t
                    for a in actions_info
                    for s in a.get("sqls", [])
                    if s.get("type", "").upper() in write_types
                    for t in s.get("tables", [])
                }
            )
            mutates_data = bool(mutation_ops)
            email_calls, push_calls = extract_notifications_info(handler_body)
            aws_ops = extract_aws_ops(handler_body)
            seen_aws = {(o["service"], o["op"], o["method"]) for o in aws_ops}
            # Follow local helper calls inside the same Handler file (BFS, e.g. createOrderV1 -> ... -> createAwsSchedule)
            if handler_file:
                h_funcs = get_funcs(handler_file)
                queue = [handler_body]
                visited_h: set[str] = {op_id}
                while queue:
                    cur_body = queue.pop(0)
                    for hfn_name, hfn_data in h_funcs.items():
                        if hfn_name in visited_h:
                            continue
                        if re.search(rf"\b{re.escape(hfn_name)}\s*\(", cur_body):
                            visited_h.add(hfn_name)
                            queue.append(hfn_data["body"])
                            for ao in extract_aws_ops(hfn_data["body"]):
                                key = (ao["service"], ao["op"], ao["method"])
                                if key not in seen_aws:
                                    seen_aws.add(key)
                                    aws_ops.append(ao)
            # Also scan called Action bodies for S3/EventBridge calls (e.g. WelfareCommonAction.downloadFile)
            for act_cls, act_fn in action_call_re.findall(handler_body):
                act_file = action_files.get(act_cls)
                if act_file:
                    a_fn = get_funcs(act_file).get(act_fn)
                    if a_fn:
                        for ao in extract_aws_ops(a_fn["body"]):
                            key = (ao["service"], ao["op"], ao["method"])
                            if key not in seen_aws:
                                seen_aws.add(key)
                                aws_ops.append(ao)
            route_id = f"{method_upper} {api_path}"

            entries.append(
                {
                    "id": route_id,
                    "method": method_upper,
                    "path": api_path,
                    "normalizedPath": normalize_url(api_path),
                    "operationId": op_id,
                    "tags": op.get("tags") or ["untagged"],
                    "summary": (op.get("summary") or op.get("description") or op_id).strip(),
                    "description": (op.get("description") or "").strip(),
                    "requiresAuth": requires_auth,
                    "security": sec,
                    "parameters": merged_params,
                    "requestBody": request_body,
                    "responses": responses_out,
                    "schemaSource": {
                        "request": req_source,
                        "response": resp_source,
                    },
                    "handler": handler_info,
                    "actions": actions_info,
                    "tables": all_tables,
                    "mutatesData": mutates_data,
                    "mutationOps": mutation_ops,
                    "mutationTables": mutation_tables,
                    "sendsEmail": bool(email_calls),
                    "emailCalls": email_calls,
                    "sendsPush": bool(push_calls),
                    "pushCalls": push_calls,
                    "awsOps": aws_ops,
                    "appUsages": [],
                }
            )

    meta_info = {
        "openApiVersion": spec.get("openapi"),
        "defaultServer": ((spec.get("servers") or [{}])[0]).get("url", ""),
        "securitySchemes": security_schemes,
    }
    return entries, meta_info


def derive_module_name(app: str, file_path: str) -> str:
    """Derive a readable page/module group name from a frontend file path."""
    if app == "YOBUZO_SF":
        return Path(file_path.replace("\\", "/")).stem
    if "plus-regist" in file_path.replace("\\", "/"):
        return "plusRegist"
    p = file_path.replace("\\", "/")
    parts = p.split("/")
    for anchor in ("pages", "views", "features", "presentation", "components", "hooks", "stores", "store", "routes"):
        if anchor in parts:
            idx = parts.index(anchor)
            if idx + 1 < len(parts):
                seg = parts[idx + 1]
                # Remove extension if it's a file
                seg = Path(seg).stem
                if seg.lower() == "index" and idx + 2 < len(parts):
                    seg = Path(parts[idx + 2]).stem
                return seg
    return Path(p).stem


def parse_plus_app() -> dict[tuple[str, str], list[dict[str, Any]]]:
    services_dir = PLUS_SRC / "services"
    if not services_dir.exists():
        return {}

    svc_funcs: list[dict[str, Any]] = []
    export_fn_re = re.compile(r"export\s+(?:async\s+)?function\s+([a-zA-Z0-9_]+)\s*\(")
    http_call_re = re.compile(
        r"\b(Get|Post|Put|Patch|Delete)\b[^\n(]*\(\s*([`'\"])(/api/[^`'\"]+)\2",
    )
    for ts_file in sorted(services_dir.glob("*.ts")):
        content = ts_file.read_text(encoding="utf-8", errors="ignore")
        rel_svc = ts_file.relative_to(WORKSPACE_ROOT).as_posix()
        matches = list(export_fn_re.finditer(content))
        for idx, m in enumerate(matches):
            fn_name = m.group(1)
            start = m.start()
            end = matches[idx + 1].start() if idx + 1 < len(matches) else len(content)
            block = content[start:end]
            for hm in http_call_re.finditer(block):
                http_method, _, raw_url = hm.groups()
                svc_funcs.append(
                    {
                        "app": "YOBUZO_PLUS",
                        "serviceFile": rel_svc,
                        "functionName": fn_name,
                        "method": http_method.upper(),
                        "rawUrl": raw_url,
                        "normalizedPath": normalize_url(raw_url),
                        "callers": [],
                    }
                )

    caller_files = [
        p
        for sub in ("pages", "hooks", "components", "stores")
        if (PLUS_SRC / sub).exists()
        for p in (PLUS_SRC / sub).rglob("*.ts*")
    ]
    caller_texts = {
        p.relative_to(WORKSPACE_ROOT).as_posix(): p.read_text(encoding="utf-8", errors="ignore")
        for p in caller_files
    }

    by_endpoint: dict[tuple[str, str], list[dict[str, Any]]] = {}
    for svc in svc_funcs:
        fn_pat = re.compile(rf"\b{re.escape(svc['functionName'])}\s*\(")
        mod_stem = Path(svc["serviceFile"]).stem
        callers = sorted(
            rp for rp, text in caller_texts.items() if mod_stem in text and fn_pat.search(text)
        )
        svc["callers"] = callers
        by_endpoint.setdefault((svc["method"], svc["normalizedPath"]), []).append(svc)
    return by_endpoint


def parse_vue_api_app(app_name: str, src_root: Path) -> dict[tuple[str, str], list[dict[str, Any]]]:
    """Parse Vue apps (YOBUZO_ADMIN / YOBUZO_USER) src/api/*.js with concatenation support."""
    api_dir = src_root / "api"
    if not api_dir.exists():
        return {}

    svc_funcs: list[dict[str, Any]] = []
    export_fn_re = re.compile(r"export\s+(?:async\s+)?function\s+([a-zA-Z0-9_]+)\s*\(")
    url_expr_re = re.compile(r"url\s*:\s*([^,\n}]+)")
    method_re = re.compile(r"method\s*:\s*['\"]([a-zA-Z]+)['\"]")

    for js_file in sorted(api_dir.glob("*.js")):
        content = js_file.read_text(encoding="utf-8", errors="ignore")
        rel_svc = js_file.relative_to(WORKSPACE_ROOT).as_posix()
        matches = list(export_fn_re.finditer(content))
        for idx, m in enumerate(matches):
            fn_name = m.group(1)
            start = m.start()
            end = matches[idx + 1].start() if idx + 1 < len(matches) else len(content)
            block = content[start:end]
            um = url_expr_re.search(block)
            mm = method_re.search(block)
            if not um:
                continue
            raw_expr = um.group(1).strip()
            raw_url = extract_concat_url(raw_expr)
            if not raw_url.startswith("/"):
                continue
            full_url = raw_url if raw_url.startswith("/api/") else f"/api{raw_url}"
            http_method = (mm.group(1) if mm else "GET").upper()
            svc_funcs.append(
                {
                    "app": app_name,
                    "serviceFile": rel_svc,
                    "functionName": fn_name,
                    "method": http_method,
                    "rawUrl": raw_url,
                    "normalizedPath": normalize_url(full_url),
                    "callers": [],
                }
            )

    caller_files = [
        p
        for sub in ("views", "components", "store")
        if (src_root / sub).exists()
        for ext in ("*.vue", "*.js", "*.ts")
        for p in (src_root / sub).rglob(ext)
    ]
    caller_texts = {
        p.relative_to(WORKSPACE_ROOT).as_posix(): p.read_text(encoding="utf-8", errors="ignore")
        for p in caller_files
    }

    by_endpoint: dict[tuple[str, str], list[dict[str, Any]]] = {}
    for svc in svc_funcs:
        fn_pat = re.compile(rf"\b{re.escape(svc['functionName'])}\s*\(")
        mod_stem = Path(svc["serviceFile"]).stem
        callers = sorted(
            rp for rp, text in caller_texts.items() if mod_stem in text and fn_pat.search(text)
        )
        svc["callers"] = callers
        by_endpoint.setdefault((svc["method"], svc["normalizedPath"]), []).append(svc)
    return by_endpoint


def parse_flutter_app() -> dict[tuple[str, str], list[dict[str, Any]]]:
    if not APP_LIB.exists():
        return {}

    dart_files = sorted(APP_LIB.rglob("*.dart"))
    api_str_re = re.compile(r"""(['"])(/api/[^'"\s]+)\1""")
    http_verb_re = re.compile(r"\bhttp\.(get|post|put|patch|delete)\b", re.IGNORECASE)

    pres_dir = APP_LIB / "presentation"
    pres_texts = (
        {
            p.relative_to(WORKSPACE_ROOT).as_posix(): p.read_text(encoding="utf-8", errors="ignore")
            for p in pres_dir.rglob("*.dart")
        }
        if pres_dir.exists()
        else {}
    )

    by_endpoint: dict[tuple[str, str], list[dict[str, Any]]] = {}
    for df in dart_files:
        text = df.read_text(encoding="utf-8", errors="ignore")
        urls = list(api_str_re.finditer(text))
        if not urls:
            continue
        rel_df = df.relative_to(WORKSPACE_ROOT).as_posix()
        verbs_in_file = [m.group(1).upper() for m in http_verb_re.finditer(text)]
        default_verb = verbs_in_file[0] if len(set(verbs_in_file)) == 1 else "ANY"

        stem = df.stem
        class_m = re.search(r"abstract\s+class\s+([A-Za-z0-9_]+)", text)
        sym = class_m.group(1) if class_m else stem
        callers = sorted(rp for rp, pt in pres_texts.items() if sym in pt or stem in pt)

        seen_urls: set[str] = set()
        for um in urls:
            raw_url = um.group(2)
            norm = normalize_url(raw_url)
            if norm in seen_urls:
                continue
            seen_urls.add(norm)
            window = text[um.end() : um.end() + 600]
            vm = http_verb_re.search(window)
            method = vm.group(1).upper() if vm else default_verb
            item = {
                "app": "YOBUZO_APP",
                "serviceFile": rel_df,
                "functionName": sym,
                "method": method,
                "rawUrl": raw_url,
                "normalizedPath": norm,
                "callers": callers,
            }
            by_endpoint.setdefault((method, norm), []).append(item)
    return by_endpoint


def parse_desk_app() -> dict[tuple[str, str], list[dict[str, Any]]]:
    if not DESK_SRC.exists():
        return {}

    api_files = [
        p
        for p in DESK_SRC.rglob("*.ts")
        if ("/api/" in p.as_posix() or "\\api\\" in str(p)) and ".test." not in p.name
    ]
    const_re = re.compile(r"const\s+([A-Z0-9_]+)\s*=\s*([`'\"])(/api/[^`'\"]+)\2")
    export_fn_re = re.compile(r"export\s+(?:async\s+)?function\s+([a-zA-Z0-9_]+)\s*\(")
    client_call_re = re.compile(
        r"\b[a-zA-Z0-9_]*[Cc]lient\.(get|post|put|patch|delete)\b[\s\S]{0,120}?\(\s*([`'\"](/api/[^`'\"]+)[`'\"]|([A-Z0-9_]+))"
    )

    svc_funcs: list[dict[str, Any]] = []
    for af in sorted(api_files):
        content = af.read_text(encoding="utf-8", errors="ignore")
        rel_svc = af.relative_to(WORKSPACE_ROOT).as_posix()
        consts = {m.group(1): m.group(3) for m in const_re.finditer(content)}
        matches = list(export_fn_re.finditer(content))
        for idx, m in enumerate(matches):
            fn_name = m.group(1)
            start = m.start()
            end = matches[idx + 1].start() if idx + 1 < len(matches) else len(content)
            block = content[start:end]
            for cm in client_call_re.finditer(block):
                verb = cm.group(1).upper()
                raw_url = cm.group(3) or consts.get(cm.group(4) or "")
                if not raw_url:
                    continue
                svc_funcs.append(
                    {
                        "app": "YOBUZO_DESK",
                        "serviceFile": rel_svc,
                        "functionName": fn_name,
                        "method": verb,
                        "rawUrl": raw_url,
                        "normalizedPath": normalize_url(raw_url),
                        "callers": [],
                    }
                )

    caller_files = [
        p
        for sub in ("routes", "features", "components", "hooks")
        if (DESK_SRC / sub).exists()
        for p in (DESK_SRC / sub).rglob("*.ts*")
        if ".test." not in p.name and "/api/" not in p.as_posix()
    ]
    caller_texts = {
        p.relative_to(WORKSPACE_ROOT).as_posix(): p.read_text(encoding="utf-8", errors="ignore")
        for p in caller_files
    }

    by_endpoint: dict[tuple[str, str], list[dict[str, Any]]] = {}
    for svc in svc_funcs:
        fn_pat = re.compile(rf"\b{re.escape(svc['functionName'])}\s*\(")
        mod_stem = Path(svc["serviceFile"]).stem
        svc["callers"] = sorted(
            rp for rp, text in caller_texts.items() if mod_stem in text and fn_pat.search(text)
        )
        by_endpoint.setdefault((svc["method"], svc["normalizedPath"]), []).append(svc)
    return by_endpoint


def compute_diff(prev_routes: list[dict[str, Any]], curr_routes: list[dict[str, Any]]) -> dict[str, Any]:
    prev_map = {r["id"]: r for r in prev_routes}
    curr_map = {r["id"]: r for r in curr_routes}

    added = sorted(k for k in curr_map if k not in prev_map)
    removed = sorted(k for k in prev_map if k not in curr_map)
    changed: list[str] = []
    compare_keys = (
        "requestBody", "parameters", "responses", "summary",
        "tables", "mutatesData", "sendsEmail", "sendsPush",
        "awsOps", "salesforceCalls", "lambdaSummaries",
    )
    for k in sorted(curr_map.keys() & prev_map.keys()):
        p = prev_map[k]
        c = curr_map[k]
        if any(
            json.dumps(p.get(ck), sort_keys=True, ensure_ascii=False)
            != json.dumps(c.get(ck), sort_keys=True, ensure_ascii=False)
            for ck in compare_keys
        ):
            changed.append(k)
    return {
        "added": added,
        "removed": removed,
        "changed": changed,
        "hasChanges": bool(added or removed or changed),
    }


MODULE_LABELS_JA: dict[str, str] = {
    # YOBUZO_ADMIN
    "AddDriverDialog": "ドライバー追加",
    "GPS": "GPS位置情報",
    "SendOrderToDriver": "配車依頼送信",
    "article": "記事管理",
    "car": "車両管理",
    "company": "事業者・会社管理",
    "dashboard": "ダッシュボード",
    "driver": "ドライバー管理",
    "login": "ログイン・認証",
    "maintenance": "メンテナンス管理",
    "modules": "共通・状態管理",
    "order": "予約・配車管理",
    "setting": "システム設定",
    "userArticle": "ユーザー記事管理",
    "userService": "施設・ユーザー管理",
    # YOBUZO_APP
    "account_data_access": "アカウント管理",
    "authentication_token_data_access": "認証・トークン",
    "facility_data_access": "施設情報",
    "fcm_token_data_access": "プッシュ通知設定",
    "notifications_data_access": "お知らせ・通知",
    "password_reset_data_access": "パスワード再設定",
    "recipient_data_access": "利用者管理",
    "register_user_data_access": "新規ユーザー登録",
    "registration_point_data_access": "地点登録",
    "reserve_data_access": "予約管理",
    "select_list_data_access": "選択肢マスタ",
    "service_data_access": "サービス・共通",
    "stamp_data_access": "スタンプ管理",
    "taxi_data_access": "タクシー・車両",
    "user_info_data_access": "ユーザー情報",
    # YOBUZO_DESK
    "auth": "ログイン・認証",
    "recipient-places": "利用者送迎先",
    "recipients": "利用者管理",
    "reservations": "予約管理",
    "select-lists": "選択肢マスタ",
    "staff": "担当者・スタッフ",
    # YOBUZO_PLUS
    "MainPage": "メイン画面",
    "app": "アプリ共通",
    "appointments": "予約・配車",
    "calendars": "カレンダー",
    "cars": "車両管理",
    "drivers": "ドライバー管理",
    "fare": "運賃管理",
    "home": "ホーム",
    "notifications": "お知らせ・通知",
    "schedules": "スケジュール管理",
    "settings": "設定",
    "useDriverSettingsStore": "ドライバー設定",
    "useMonthlyPerformanceStore": "月次実績",
    "useNotificationStore": "通知管理",
    # YOBUZO_USER
    "app_login": "アプリログイン",
    "orders": "予約・配車管理",
    "profile": "プロフィール",
    "user": "ユーザー情報",
    "users": "担当者管理",
    "plusRegist": "新規申込・契約者（plus-regist）",
    # YOBUZO_AWS
    "selectDriverOpenSearch": "ドライバー選定（OpenSearch）",
    "cronJobs": "定期バッチ・通知（CronJob）",
    # YOBUZO_SF (888-itforce-office)
    "YobuzoAreaChangeController": "対応エリア変更（SF）",
    "YobuzoContactAddToManagementController": "ドライバー情報連携（SF）",
    "YobuzoWebHPSettingsController": "HP掲載設定（SF）",
}


def build_apps_tree(routes: list[dict[str, Any]]) -> dict[str, list[dict[str, Any]]]:
    """Group matched APIs into app -> module/page -> action entries."""
    tree: dict[str, dict[str, list[dict[str, Any]]]] = {}
    for r in routes:
        for u in r.get("appUsages", []):
            app = u["app"]
            callers = u.get("callers") or []
            if not callers:
                mod = derive_module_name(app, u["serviceFile"])
                entry = {
                    "routeId": r["id"],
                    "method": r["method"],
                    "path": r["path"],
                    "summary": r["summary"],
                    "operationId": r["operationId"],
                    "serviceFile": u["serviceFile"],
                    "functionName": u["functionName"],
                    "callerPath": None,
                    "rawUrl": u["rawUrl"],
                }
                tree.setdefault(app, {}).setdefault(mod, []).append(entry)
            else:
                seen_mods: set[str] = set()
                for c in callers:
                    mod = derive_module_name(app, u["serviceFile"] if app == "YOBUZO_SF" else c)
                    key = (mod, r["id"], u["functionName"])
                    if key in seen_mods:
                        continue
                    seen_mods.add(key)
                    tree.setdefault(app, {}).setdefault(mod, []).append(
                        {
                            "routeId": r["id"],
                            "method": r["method"],
                            "path": r["path"],
                            "summary": r["summary"],
                            "operationId": r["operationId"],
                            "serviceFile": u["serviceFile"],
                            "functionName": u["functionName"],
                            "callerPath": c,
                            "rawUrl": u["rawUrl"],
                        }
                    )

    result: dict[str, list[dict[str, Any]]] = {}
    for app in sorted(tree.keys()):
        mods = []
        for mod in sorted(tree[app].keys()):
            items = sorted(tree[app][mod], key=lambda x: (x["method"], x["path"]))
            mods.append(
                {
                    "module": mod,
                    "label": MODULE_LABELS_JA.get(mod, mod),
                    "count": len(items),
                    "items": items,
                }
            )
        result[app] = mods
    return result


def parse_aws_lambdas(backend_entries: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Detect APIs called by YOBUZO_AWS Lambdas (direct HTTP calls + cronJobs.py innerAccessToken APIs)."""
    aws_lambda_dir = AWS_ROOT / "lambda" / "src"
    st_openapi_path = (
        SERVER_ROOT / "yobuzo-utils" / "src" / "main" / "kotlin" / "swiftechie" / "base" / "STOpenAPI.kt"
    )
    usages_by_route_id: dict[str, list[dict[str, Any]]] = {}

    # 1. Direct path references inside YOBUZO_AWS/lambda/src/*.py (e.g. selectDriverOpenSearch)
    if aws_lambda_dir.exists():
        path_pat = re.compile(r"""(['"])(?:[^'"\s]*?)((?:/api)?/v[0-9]+/(?:platform|web|app|sf)/[^'"\s]+)\1""")
        for py_file in sorted(aws_lambda_dir.rglob("*.py")):
            text = py_file.read_text(encoding="utf-8", errors="ignore")
            rel = py_file.relative_to(WORKSPACE_ROOT).as_posix()
            lambda_name = py_file.parent.name if py_file.parent != aws_lambda_dir else py_file.stem
            # Collect string constants like CALLBACK_PATH = "/v1/platform/..."
            consts = dict(re.findall(r'([A-Z0-9_]+)\s*=\s*["\']([^"\']+)["\']', text))
            raw_paths: set[str] = set()
            for _, val in path_pat.findall(text):
                raw_paths.add(val)
            for k, v in consts.items():
                if v.startswith(("/api/", "/v1/", "/v2/")):
                    raw_paths.add(v)

            for raw in sorted(raw_paths):
                # Strip {BASE_URL} prefix if present
                cleaned = re.sub(r"^\{[^}]+\}", "", raw)
                norm = normalize_url(cleaned if cleaned.startswith("/api/") else f"/api{cleaned}")
                for entry in backend_entries:
                    if entry["normalizedPath"] == norm:
                        # Find calling function name near reference or constant
                        fn_hint = lambda_name
                        usages_by_route_id.setdefault(entry["id"], []).append(
                            {
                                "app": "YOBUZO_AWS",
                                "serviceFile": rel,
                                "functionName": fn_hint,
                                "method": entry["method"],
                                "rawUrl": cleaned,
                                "normalizedPath": norm,
                                "callers": [f"YOBUZO_AWS/lambda/src/{lambda_name}/"],
                            }
                        )

    # 2. Indirect EventBridge -> cronJobs.py innerAccessToken APIs from STOpenAPI.kt
    cron_file = aws_lambda_dir / "cronJobs.py"
    if cron_file.exists() and st_openapi_path.exists():
        st_text = st_openapi_path.read_text(encoding="utf-8", errors="ignore")
        m = re.search(r"innerAccessTokenOperationIds\s*=\s*setOf\(([^)]+)\)", st_text, re.DOTALL)
        if m:
            op_ids = set(re.findall(r'"([a-zA-Z0-9_]+)"', m.group(1)))
            for entry in backend_entries:
                op_id = entry["operationId"]
                if op_id not in op_ids:
                    continue
                # Skip endpoints already directly matched to a specific Lambda or plus-regist email route
                if entry["id"] in usages_by_route_id:
                    continue
                if op_id == "sendPermitImageUploadFailureEmail":
                    continue
                usages_by_route_id.setdefault(entry["id"], []).append(
                    {
                        "app": "YOBUZO_AWS",
                        "serviceFile": "YOBUZO_AWS/lambda/src/cronJobs.py",
                        "functionName": "lambda_handler (innerAccessToken)",
                        "method": entry["method"],
                        "rawUrl": entry["path"],
                        "normalizedPath": entry["normalizedPath"],
                        "callers": ["YOBUZO_AWS/lambda/src/cronJobs.py"],
                    }
                )

    for entry in backend_entries:
        extra = usages_by_route_id.get(entry["id"])
        if extra:
            entry["appUsages"].extend(extra)
    return backend_entries


def parse_salesforce_app() -> dict[tuple[str, str], list[dict[str, Any]]]:
    """Parse 888-itforce-office Salesforce Apex classes and LWC callers for Yobuzo backend APIs."""
    sf_root = SF_ROOT / "force-app" / "main" / "default"
    classes_dir = sf_root / "classes"
    lwc_dir = sf_root / "lwc"
    if not classes_dir.exists():
        return {}

    lwc_texts: dict[str, str] = {}
    if lwc_dir.exists():
        for js_file in lwc_dir.rglob("*.js"):
            if "__tests__" in js_file.parts:
                continue
            rel_js = js_file.relative_to(WORKSPACE_ROOT).as_posix()
            lwc_texts[rel_js] = js_file.read_text(encoding="utf-8", errors="ignore")

    endpoint_re = re.compile(
        r"callout:Yobuzo_Server_Backend_Credential(/api/[^'\"?\s+]+)"
    )
    method_re = re.compile(r"setMethod\s*\(\s*['\"]([A-Za-z]+)['\"]\s*\)")
    apex_fn_re = re.compile(
        r"(?:public|global)\s+(?:static\s+)?[A-Za-z0-9_<>,.\s]+\s+([a-zA-Z0-9_]+)\s*\("
    )

    by_endpoint: dict[tuple[str, str], list[dict[str, Any]]] = {}
    for cls_file in sorted(classes_dir.glob("*.cls")):
        if cls_file.stem.endswith("Test"):
            continue
        text = cls_file.read_text(encoding="utf-8", errors="ignore")
        if "Yobuzo_Server_Backend_Credential" not in text:
            continue
        rel_cls = cls_file.relative_to(WORKSPACE_ROOT).as_posix()
        cls_name = cls_file.stem

        # Find all Apex method declarations to attribute each callout to its method
        fn_positions = [(m.start(), m.group(1)) for m in apex_fn_re.finditer(text)]

        seen_in_file: set[tuple[str, str, str]] = set()
        for em in endpoint_re.finditer(text):
            raw_url = em.group(1)
            norm = normalize_url(raw_url)
            window = text[em.end() : em.end() + 2600]
            mm = method_re.search(window)
            http_method = mm.group(1).upper() if mm else "ANY"

            fn_name = cls_name
            for pos, name in fn_positions:
                if pos <= em.start():
                    fn_name = name
                else:
                    break

            dedup_key = (http_method, norm, fn_name)
            if dedup_key in seen_in_file:
                continue
            seen_in_file.add(dedup_key)

            # Find LWC callers importing @salesforce/apex/<ClassName>.<MethodName>
            apex_import_ref = f"@salesforce/apex/{cls_name}.{fn_name}"
            lwc_callers = sorted(
                rp for rp, ltext in lwc_texts.items() if apex_import_ref in ltext or f"@salesforce/apex/{cls_name}." in ltext
            )
            callers = lwc_callers if lwc_callers else [rel_cls]

            item = {
                "app": "YOBUZO_SF",
                "serviceFile": rel_cls,
                "functionName": f"{cls_name}.{fn_name}",
                "method": http_method,
                "rawUrl": raw_url,
                "normalizedPath": norm,
                "callers": callers,
            }
            by_endpoint.setdefault((http_method, norm), []).append(item)

    return by_endpoint


def _extract_apex_method_body(text: str, method_name: str) -> str:
    """Extract an Apex method body by brace matching starting from its declaration."""
    m = re.search(rf"\b(?:global|public|private)\s+(?:static\s+)?[A-Za-z0-9_<>,.\s]+\s+{re.escape(method_name)}\s*\([^)]*\)\s*\{{", text)
    if not m:
        return ""
    idx = m.end() - 1
    depth = 0
    in_str = False
    esc = False
    for i in range(idx, len(text)):
        ch = text[i]
        if esc:
            esc = False
            continue
        if ch == "\\" and in_str:
            esc = True
            continue
        if ch == "'":
            in_str = not in_str
            continue
        if in_str:
            continue
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return text[m.start() : i + 1]
    return text[m.start() :]


def _parse_apex_soql_and_dml(method_body: str) -> tuple[list[dict[str, Any]], list[dict[str, Any]], list[str]]:
    """Extract SOQL queries, DML operations, and mutated SObject types from an Apex method body."""
    soqls: list[dict[str, Any]] = []
    # Match [SELECT ... FROM <Object> ...] across multiple lines
    for sm in re.finditer(r"\[\s*(SELECT\b[\s\S]*?)\]", method_body, re.IGNORECASE):
        raw_q = re.sub(r"\s+", " ", sm.group(1)).strip()
        fm = re.search(r"\bFROM\s+([A-Za-z_][A-Za-z0-9_]*)", raw_q, re.IGNORECASE)
        obj = fm.group(1) if fm else "Unknown"
        soqls.append({"query": raw_q[:380], "object": obj})

    # Map local variable names -> SObject types (e.g. Account targetAccount = ..., List<Contact> contacts = ...)
    var_types: dict[str, str] = {}
    for vm in re.finditer(r"\bList\s*<\s*([A-Z][A-Za-z0-9_]*)\s*>\s+([a-zA-Z_][A-Za-z0-9_]*)\b", method_body):
        var_types[vm.group(2)] = vm.group(1)
    for vm in re.finditer(r"\b([A-Z][A-Za-z0-9_]*)\s+([a-zA-Z_][A-Za-z0-9_]*)\s*(?:=|;)", method_body):
        tname, vname = vm.group(1), vm.group(2)
        if tname not in {"String", "Integer", "Boolean", "Double", "Decimal", "Date", "Datetime", "Object", "Map", "Set", "List", "Id", "RestRequest", "RestResponse"}:
            var_types.setdefault(vname, tname)

    dml_ops: list[dict[str, Any]] = []
    mutated_objects: set[str] = set()
    seen_dml: set[tuple[str, str]] = set()
    for dm in re.finditer(r"\b(insert|update|upsert|delete)\s+([a-zA-Z_][A-Za-z0-9_]*)\s*;", method_body, re.IGNORECASE):
        op = dm.group(1).upper()
        var_name = dm.group(2)
        obj_name = var_types.get(var_name, var_name)
        if (op, obj_name) in seen_dml:
            continue
        seen_dml.add((op, obj_name))
        dml_ops.append({"op": op, "variable": var_name, "object": obj_name})
        mutated_objects.add(obj_name)

    return soqls, dml_ops, sorted(mutated_objects)


def parse_plus_regist_routes(backend_entries: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Scan YOBUZO_USER/plus-regist/app/api/*/route.ts and link Lambda -> Salesforce Apex REST SOQL/DML."""
    plus_regist_api = USER_SRC.parent / "plus-regist" / "app" / "api"
    if not plus_regist_api.exists():
        return backend_entries

    apex_cls_path = (
        SF_ROOT / "force-app" / "main" / "default" / "classes" / "YobuzoApplicationAutoRegistAPI.cls"
    )
    apex_text = apex_cls_path.read_text(encoding="utf-8", errors="ignore") if apex_cls_path.exists() else ""
    rel_apex = apex_cls_path.relative_to(WORKSPACE_ROOT).as_posix() if apex_cls_path.exists() else ""

    # Known OpenAPI/Gateway -> Lambda -> Salesforce Apex REST mapping
    sf_chain_map: dict[str, dict[str, str]] = {
        "/v1/web/welfare/plusRegist/getApplicationInfo": {
            "lambdaFile": "YOBUZO_AWS/lambda/src/getApplicationInfo/index.py",
            "endpoint": "/services/apexrest/v1/application-auto-regist/getApplicationInfo",
            "apexMethod": "getApplicationInfo",
            "apexHttpMethod": "GET",
            "summary": "新規申込ログイン（申込情報取得 → Lambda → Salesforce）",
        },
        "/v1/web/welfare/plusRegist/sendCompletionEmail": {
            "lambdaFile": "YOBUZO_AWS/lambda/src/applicationRegist/index.py",
            "endpoint": "/services/apexrest/v1/application-auto-regist/applicationRegist",
            "apexMethod": "applicationRegist",
            "apexHttpMethod": "POST",
            "summary": "新規申込完了メール送信・登録連携（→ Lambda → Salesforce）",
        },
        "/v1/web/welfare/plusRegist/sendPermitImageUploadFailureEmail": {
            "lambdaFile": "YOBUZO_AWS/lambda/src/checkWebFormFileVirusStg/lambda_function.py",
            "endpoint": "/services/data/v61.0/sobjects/ContentVersion",
            "apexMethod": "",
            "apexHttpMethod": "POST",
            "summary": "許可証画像アップロード失敗通知（画像連携は ContentVersion → Account）",
        },
        "/v1/web/welfare/plusRegist/driverInfos": {
            "lambdaFile": "",
            "endpoint": "",
            "apexMethod": "",
            "apexHttpMethod": "",
            "summary": "契約者マイページ ドライバー情報取得",
        },
        "/v1/web/welfare/plusRegist/sendUpdateDriverEmail": {
            "lambdaFile": "",
            "endpoint": "",
            "apexMethod": "",
            "apexHttpMethod": "",
            "summary": "契約者内容変更完了メール送信",
        },
    }

    existing_by_norm = {(e["method"], e["normalizedPath"]): e for e in backend_entries}
    base_api_re = re.compile(r"BASE_API_URL\}`?(/v[0-9]+/[^`'\"\s]+)")
    method_re = re.compile(r"export\s+async\s+function\s+(GET|POST|PUT|PATCH|DELETE)\s*\(")

    for route_file in sorted(plus_regist_api.rglob("route.ts")):
        text = route_file.read_text(encoding="utf-8", errors="ignore")
        bm = base_api_re.search(text)
        mm = method_re.search(text)
        if not bm or not mm:
            continue
        raw_path = bm.group(1)
        http_method = mm.group(1).upper()
        api_path = raw_path if raw_path.startswith("/api/") else f"/api{raw_path}"
        norm_path = normalize_url(api_path)
        rel_route = route_file.relative_to(WORKSPACE_ROOT).as_posix()
        chain_cfg = sf_chain_map.get(raw_path, {})

        sf_calls: list[dict[str, Any]] = []
        sf_mut_ops: set[str] = set()
        sf_mut_objs: set[str] = set()

        if chain_cfg.get("endpoint"):
            soqls: list[dict[str, Any]] = []
            dml_ops: list[dict[str, Any]] = []
            mut_objs: list[str] = []
            apex_method = chain_cfg.get("apexMethod", "")
            if apex_method and apex_text:
                m_body = _extract_apex_method_body(apex_text, apex_method)
                soqls, dml_ops, mut_objs = _parse_apex_soql_and_dml(m_body)
            elif "ContentVersion" in chain_cfg["endpoint"]:
                dml_ops = [{"op": "INSERT", "variable": "file_data", "object": "ContentVersion"}]
                mut_objs = ["ContentVersion", "ContentDocumentLink"]

            for d in dml_ops:
                sf_mut_ops.add(d["op"])
            for o in mut_objs:
                sf_mut_objs.add(o)

            sf_calls.append(
                {
                    "lambdaFile": chain_cfg.get("lambdaFile", ""),
                    "endpoint": chain_cfg["endpoint"],
                    "apexClass": rel_apex if apex_method else "",
                    "apexMethod": apex_method,
                    "httpMethod": chain_cfg.get("apexHttpMethod", ""),
                    "soqls": soqls,
                    "dmlOps": dml_ops,
                    "mutatedObjects": mut_objs,
                }
            )

        usage = {
            "app": "YOBUZO_USER",
            "serviceFile": rel_route,
            "functionName": f"plus-regist:{route_file.parent.name}",
            "method": http_method,
            "rawUrl": raw_path,
            "normalizedPath": norm_path,
            "callers": [rel_route],
        }

        if (http_method, norm_path) in existing_by_norm:
            target = existing_by_norm[(http_method, norm_path)]
            target["appUsages"].append(usage)
            if sf_calls:
                target.setdefault("salesforceCalls", []).extend(sf_calls)
            if sf_mut_ops:
                target["mutatesData"] = True
                target["mutationOps"] = sorted(set(target.get("mutationOps") or []) | sf_mut_ops)
                target["mutationTables"] = sorted(set(target.get("mutationTables") or []) | sf_mut_objs)
        else:
            new_entry = {
                "id": f"{http_method} {api_path}",
                "method": http_method,
                "path": api_path,
                "normalizedPath": norm_path,
                "operationId": f"plusRegist_{route_file.parent.name}",
                "tags": ["plusRegist"],
                "summary": chain_cfg.get("summary") or f"plus-regist {route_file.parent.name}",
                "description": f"YOBUZO_USER/plus-regist 代理路由 ({rel_route})",
                "requiresAuth": "Authorization" in text,
                "security": [],
                "parameters": [],
                "requestBody": None,
                "responses": {},
                "schemaSource": {"request": "none", "response": "none"},
                "handler": f"{rel_route} ({http_method})",
                "actions": [],
                "tables": sorted(sf_mut_objs),
                "mutatesData": bool(sf_mut_ops),
                "mutationOps": sorted(sf_mut_ops),
                "mutationTables": sorted(sf_mut_objs),
                "salesforceCalls": sf_calls,
                "appUsages": [usage],
            }
            backend_entries.append(new_entry)
            existing_by_norm[(http_method, norm_path)] = new_entry

    return backend_entries


def _summarize_lambda_file(py_path: Path) -> dict[str, Any] | None:
    """Scan a Lambda source file to extract summary, data sources (DB/S3/OpenSearch/SF/SQS/SNS), email, and push."""
    if not py_path.exists():
        return None
    text = py_path.read_text(encoding="utf-8", errors="ignore")
    rel = py_path.relative_to(WORKSPACE_ROOT).as_posix()
    name = py_path.parent.name if py_path.parent.name != "src" else py_path.stem

    # Extract top module docstring or first meaningful comment as summary
    summary = ""
    dm = re.match(r'\s*(?:"""|\'\'\')([\s\S]*?)(?:"""|\'\'\')', text)
    if dm:
        summary = dm.group(1).strip().splitlines()[0].strip()
    if not summary:
        cm = re.search(r"^\s*#\s*(.+)$", text, re.MULTILINE)
        if cm:
            summary = cm.group(1).strip()

    # DB tables from SQL literals inside Lambda
    db_tables: set[str] = set()
    mut_ops: set[str] = set()
    for qm in re.finditer(r'"""([\s\S]{10,2000}?)"""', text):
        raw = qm.group(1)
        upper = raw.upper()
        if any(kw in upper for kw in ("SELECT ", "INSERT ", "UPDATE ", "DELETE ")):
            for kw in ("INSERT", "UPDATE", "DELETE"):
                if re.search(rf"\b{kw}\b", upper):
                    mut_ops.add(kw)
            for tm in TABLE_RE.findall(raw):
                low = tm.lower()
                if low not in {"select", "dual", "where", "set", "values", "from", "into", "and", "or", "as", "the", "a", "s3"}:
                    db_tables.add(low)

    services: set[str] = set()
    low_text = text.lower()
    if "opensearch" in low_text:
        services.add("OpenSearch")
    if "boto3.client('s3')" in low_text or 'boto3.client("s3")' in low_text or "s3_client" in low_text:
        services.add("S3")
    if "secretsmanager" in low_text:
        services.add("SecretsManager")
    if "boto3.client('sqs')" in low_text or 'boto3.client("sqs")' in low_text or "sqs_client" in low_text or "sqs_queue_url" in low_text:
        services.add("SQS")
    if "boto3.client('sns')" in low_text or 'boto3.client("sns")' in low_text:
        services.add("SNS")
    if "dynamodb" in low_text:
        services.add("DynamoDB")
    if "salesforce" in low_text or "services/apexrest" in low_text or "services/data" in low_text:
        services.add("Salesforce")
    if "pymysql" in low_text or "mysql" in low_text:
        services.add("MySQL")

    sends_email = bool(re.search(r"send_email|send_raw_email|ses_client|sesv2|smtplib|nodemailer", low_text))
    sends_push = bool(re.search(r"firebase_admin|messaging\.send|messaging\.multicast|apnsconfig|fcm", low_text))

    return {
        "name": name,
        "file": rel,
        "summary": summary,
        "services": sorted(services),
        "tables": sorted(db_tables),
        "mutationOps": sorted(mut_ops),
        "mutatesData": bool(mut_ops),
        "sendsEmail": sends_email,
        "sendsPush": sends_push,
    }


def enrich_lambda_summaries(backend_entries: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Attach Lambda processing summaries (data sources, email, push) to all Lambda-related routes."""
    aws_lambda_dir = AWS_ROOT / "lambda" / "src"
    cache: dict[str, dict[str, Any] | None] = {}

    def get_summary(rel_or_name: str) -> dict[str, Any] | None:
        if rel_or_name in cache:
            return cache[rel_or_name]
        cand = WORKSPACE_ROOT / rel_or_name
        if not cand.exists():
            cand = aws_lambda_dir / rel_or_name / "index.py"
        if not cand.exists():
            cand = aws_lambda_dir / rel_or_name / "lambda_function.py"
        res = _summarize_lambda_file(cand) if cand.exists() else None
        cache[rel_or_name] = res
        return res

    for entry in backend_entries:
        files: list[str] = []
        for u in entry.get("appUsages") or []:
            if u.get("app") == "YOBUZO_AWS" and u.get("serviceFile"):
                files.append(u["serviceFile"])
        for sf in entry.get("salesforceCalls") or []:
            if sf.get("lambdaFile"):
                files.append(sf["lambdaFile"])
        if any("pushuserarticle" in p.lower() for p in (entry.get("pushCalls") or [])):
            files.append("YOBUZO_AWS/lambda/src/pushUserArticle/index.py")
        # SQS producer & consumer Lambda chain for CreateGiftCodeSqsInvoker
        if any("creategiftcodesqsinvoker" in (ao.get("method") or "").lower() for ao in (entry.get("awsOps") or [])):
            files.append("YOBUZO_AWS/lambda/src/createGiftCodeSqs/index.py")
            files.append("YOBUZO_AWS/lambda/src/sendGiftCode/index.py")

        seen: set[str] = set()
        summaries: list[dict[str, Any]] = []
        for f in files:
            if f in seen:
                continue
            seen.add(f)
            info = get_summary(f)
            if info:
                summaries.append(info)
                if info["sendsEmail"]:
                    entry["sendsEmail"] = True
                    email_label = f"Lambda:{info['name']} (SES)"
                    if email_label not in (entry.get("emailCalls") or []):
                        entry.setdefault("emailCalls", []).append(email_label)
                if info["sendsPush"]:
                    entry["sendsPush"] = True
                    push_label = f"Lambda:{info['name']} (FCM)"
                    if push_label not in (entry.get("pushCalls") or []):
                        entry.setdefault("pushCalls", []).append(push_label)
                if info["mutatesData"]:
                    entry["mutatesData"] = True
                    entry["mutationOps"] = sorted(set(entry.get("mutationOps") or []) | set(info["mutationOps"]))
                    entry["mutationTables"] = sorted(set(entry.get("mutationTables") or []) | set(info["tables"]))
        if summaries:
            entry["lambdaSummaries"] = summaries
    return backend_entries


STANDALONE_LAMBDA_SUMMARIES_JA: dict[str, str] = {
    "loadDriverRideBookingFees2Salesforce": "S3の月次請求CSVをSalesforce（DriverRideBookingFeesSync）へ同期",
    "get_areas": "OpenSearchから都道府県一覧・事業者数を取得（HP公開用）",
    "get_cities": "OpenSearchから市区町村一覧・事業者数を取得（HP公開用）",
    "get_companies": "OpenSearchから事業者一覧を検索取得（HP公開用）",
    "get_company_detail": "OpenSearchから事業者詳細情報を取得（HP公開用）",
    "updateDriverOpenSearch": "ドライバー情報をOpenSearchインデックスへ更新同期",
    "calculateDriverRideBookingFees": "ドライバー配車利用料の計算処理",
    "driverFareSettings": "ドライバー運賃設定データ処理",
    "getDriverInfo": "ドライバー情報取得（Lambda）",
    "getUsingAreaCodes": "利用中エリアコード一覧取得（Lambda）",
    "orderResulesHandler": "予約実績データの処理ハンドラー",
    "userData": "ユーザーデータ集計・取得（Lambda）",
    "userReview": "ユーザー評価データ処理（Lambda）",
}


def scan_standalone_aws_lambdas(backend_entries: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Scan YOBUZO_AWS/lambda/src/ for standalone Lambdas not linked to any OpenAPI route."""
    aws_lambda_dir = AWS_ROOT / "lambda" / "src"
    if not aws_lambda_dir.exists():
        return backend_entries

    linked_files: set[str] = set()
    for e in backend_entries:
        for lm in e.get("lambdaSummaries") or []:
            if lm.get("file"):
                linked_files.add(lm["file"])
        for u in e.get("appUsages") or []:
            if u.get("app") == "YOBUZO_AWS" and u.get("serviceFile"):
                linked_files.add(u["serviceFile"])

    # Collect candidate Lambda entry files (folders with index.py/lambda_function.py, plus top-level .js)
    candidates: list[Path] = []
    for sub in sorted(aws_lambda_dir.iterdir()):
        if sub.is_dir():
            for fname in ("index.py", "lambda_function.py", "index.js"):
                f = sub / fname
                if f.exists():
                    candidates.append(f)
                    break
        elif sub.is_file() and sub.suffix in (".py", ".js"):
            candidates.append(sub)

    sf_sync_cls = (
        WORKSPACE_ROOT / "888-itforce-office" / "force-app" / "main" / "default" / "classes" / "YobuzoDriverRideBookingFeesSyncAPI.cls"
    )
    sf_sync_text = sf_sync_cls.read_text(encoding="utf-8", errors="ignore") if sf_sync_cls.exists() else ""
    rel_sf_sync = sf_sync_cls.relative_to(WORKSPACE_ROOT).as_posix() if sf_sync_cls.exists() else ""

    for fpath in candidates:
        rel = fpath.relative_to(WORKSPACE_ROOT).as_posix()
        if rel in linked_files:
            continue
        info = _summarize_lambda_file(fpath)
        if not info:
            continue
        name = info["name"]
        # Skip utility-only files without handler
        raw_text = fpath.read_text(encoding="utf-8", errors="ignore")
        if "handler" not in raw_text.lower() and name not in STANDALONE_LAMBDA_SUMMARIES_JA:
            continue

        sf_calls: list[dict[str, Any]] = []
        mut_ops = set(info.get("mutationOps") or [])
        mut_tables = set(info.get("tables") or [])
        if "DriverRideBookingFeesSync" in raw_text and sf_sync_text:
            soqls, dml_ops, mut_objs = _parse_apex_soql_and_dml(sf_sync_text)
            for d in dml_ops:
                mut_ops.add(d["op"])
            for o in mut_objs:
                mut_tables.add(o)
            sf_calls.append(
                {
                    "lambdaFile": rel,
                    "endpoint": "/services/apexrest/DriverRideBookingFeesSync",
                    "apexClass": rel_sf_sync,
                    "apexMethod": "doPost",
                    "httpMethod": "POST",
                    "soqls": soqls,
                    "dmlOps": dml_ops,
                    "mutatedObjects": mut_objs,
                }
            )

        aws_ops: list[dict[str, str]] = []
        for svc in info.get("services") or []:
            if svc in ("MySQL", "Salesforce", "SecretsManager"):
                continue
            crud = "R"
            if svc == "S3" and ("put_object" in raw_text or "upload" in raw_text.lower()):
                crud = "C"
            elif svc == "OpenSearch" and name.startswith("update"):
                crud = "U"
            elif svc == "SQS":
                crud = "C"
            aws_ops.append({"service": svc, "op": crud, "method": f"Lambda:{name}"})

        # Determine nice display summary
        ja_sum = STANDALONE_LAMBDA_SUMMARIES_JA.get(name) or info.get("summary") or f"{name}（独立 Lambda）"
        info["summary"] = ja_sum
        http_method = "GET" if name.startswith("get") else "POST"
        virt_path = f"/lambda/{name}"

        backend_entries.append(
            {
                "id": f"{http_method} {virt_path}",
                "method": http_method,
                "path": virt_path,
                "normalizedPath": virt_path,
                "operationId": f"lambda_{name}",
                "tags": ["awsLambda"],
                "summary": ja_sum,
                "description": f"YOBUZO_AWS 独立 Lambda ({rel})",
                "requiresAuth": False,
                "security": [],
                "parameters": [],
                "requestBody": None,
                "responses": {},
                "schemaSource": {"request": "none", "response": "none"},
                "handler": f"{rel} (Lambda)",
                "actions": [],
                "tables": sorted(info.get("tables") or []),
                "mutatesData": bool(mut_ops),
                "mutationOps": sorted(mut_ops),
                "mutationTables": sorted(mut_tables),
                "sendsEmail": info["sendsEmail"],
                "emailCalls": [f"Lambda:{name} (SES)"] if info["sendsEmail"] else [],
                "sendsPush": info["sendsPush"],
                "pushCalls": [f"Lambda:{name} (FCM)"] if info["sendsPush"] else [],
                "awsOps": aws_ops,
                "salesforceCalls": sf_calls,
                "lambdaSummaries": [info],
                "appUsages": [
                    {
                        "app": "YOBUZO_AWS",
                        "serviceFile": rel,
                        "functionName": name,
                        "method": http_method,
                        "rawUrl": virt_path,
                        "normalizedPath": virt_path,
                        "callers": [rel],
                    }
                ],
            }
        )
    return backend_entries


def scan_glue_jobs(backend_entries: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Scan YOBUZO_AWS/glue/*.json Glue ETL job definitions and add them under YOBUZO_AWS."""
    glue_dir = AWS_ROOT / "glue"
    if not glue_dir.exists():
        return backend_entries

    for jf in sorted(glue_dir.glob("*.json")):
        try:
            data = json.loads(jf.read_text(encoding="utf-8"))
        except Exception:
            continue
        cfg = data.get("jobConfig") or {}
        script = str(data.get("script") or "")
        name = (cfg.get("name") or jf.stem).strip()
        desc = (cfg.get("description") or f"{name}（AWS Glue Job）").strip()
        rel = jf.relative_to(WORKSPACE_ROOT).as_posix()

        # Extract RDS/MySQL source tables from Glue DynamicFrame dbtable options
        tables = sorted({t.lower() for t in re.findall(r'"dbtable"\s*:\s*"([a-zA-Z0-9_]+)"', script)})

        services: set[str] = {"Glue"}
        aws_ops: list[dict[str, str]] = []
        mut_ops: set[str] = set()
        script_low = script.lower()

        if tables or 'connection_type = "mysql"' in script_low:
            services.add("MySQL")
        if "opensearch" in script_low or "_bulk" in script_low:
            services.add("OpenSearch")
            aws_ops.append({"service": "OpenSearch", "op": "C", "method": f"Glue:{name} (index/bulk)"})
            mut_ops.add("INSERT")
            if "requests.delete" in script_low:
                aws_ops.append({"service": "OpenSearch", "op": "D", "method": f"Glue:{name} (delete old index)"})
                mut_ops.add("DELETE")
            if "_aliases" in script_low:
                aws_ops.append({"service": "OpenSearch", "op": "U", "method": f"Glue:{name} (alias swap)"})
                mut_ops.add("UPDATE")
        if "s3.put_object" in script_low or "boto3.client('s3')" in script_low or 'boto3.client("s3")' in script_low:
            services.add("S3")
            crud = "C" if "put_object" in script_low else "R"
            aws_ops.append({"service": "S3", "op": crud, "method": f"Glue:{name} ({'put_object' if crud == 'C' else 'read'})"})
            if crud == "C":
                mut_ops.add("INSERT")

        # Note: treat RDS input tables as read-only SQLs inside synthetic action so CRUD chart renders R badges cleanly
        virt_path = f"/glue/{name}"
        glue_actions = [
            {
                "action": f"{rel} ({name})",
                "sqls": [
                    {"type": "SELECT", "tables": [t], "preview": f"Glue MySQL read: {t}"}
                    for t in tables
                ],
            }
        ] if tables else []

        backend_entries.append(
            {
                "id": f"POST {virt_path}",
                "method": "POST",
                "path": virt_path,
                "normalizedPath": virt_path,
                "operationId": f"glue_{name}",
                "tags": ["awsGlue"],
                "summary": desc,
                "description": f"YOBUZO_AWS Glue ETL Job ({rel})",
                "requiresAuth": False,
                "security": [],
                "parameters": [],
                "requestBody": None,
                "responses": {},
                "schemaSource": {"request": "none", "response": "none"},
                "handler": f"{rel} (Glue Job)",
                "actions": glue_actions,
                "tables": tables,
                "mutatesData": bool(mut_ops),
                "mutationOps": sorted(mut_ops),
                "mutationTables": [],
                "sendsEmail": False,
                "emailCalls": [],
                "sendsPush": False,
                "pushCalls": [],
                "awsOps": aws_ops,
                "salesforceCalls": [],
                "lambdaSummaries": [
                    {
                        "name": f"Glue:{name}",
                        "file": rel,
                        "summary": desc,
                        "services": sorted(services),
                        "tables": tables,
                        "mutationOps": [],
                        "mutatesData": False,
                        "sendsEmail": False,
                        "sendsPush": False,
                    }
                ],
                "appUsages": [
                    {
                        "app": "YOBUZO_AWS",
                        "serviceFile": rel,
                        "functionName": name,
                        "method": "POST",
                        "rawUrl": virt_path,
                        "normalizedPath": virt_path,
                        "callers": [rel],
                    }
                ],
            }
        )
    return backend_entries


def build_catalog() -> dict[str, Any]:
    prev_routes: list[dict[str, Any]] = []
    prev_summaries: dict[str, str] = {}
    if OUT_JSON.exists():
        try:
            prev_data = json.loads(OUT_JSON.read_text(encoding="utf-8"))
            prev_routes = prev_data.get("routes", [])
            for pr in prev_routes:
                ps = (pr.get("summary") or "").strip()
                if ps and ps != pr.get("operationId"):
                    prev_summaries[pr["id"]] = ps
        except Exception:
            pass

    summary_ja_map: dict[str, str] = {}
    if SUMMARY_JA_PATH.exists():
        try:
            summary_ja_map = json.loads(SUMMARY_JA_PATH.read_text(encoding="utf-8"))
        except Exception:
            pass

    backend_entries, meta_info = parse_backend()
    plus_map = parse_plus_app()
    admin_map = parse_vue_api_app("YOBUZO_ADMIN", ADMIN_SRC)
    user_map = parse_vue_api_app("YOBUZO_USER", USER_SRC)
    flutter_map = parse_flutter_app()
    desk_map = parse_desk_app()
    sf_map = parse_salesforce_app()

    matched_keys: set[tuple[str, str]] = set()
    for entry in backend_entries:
        key = (entry["method"], entry["normalizedPath"])
        any_key = ("ANY", entry["normalizedPath"])
        matched_keys.add(key)
        matched_keys.add(any_key)
        entry["appUsages"] = (
            plus_map.get(key, [])
            + admin_map.get(key, [])
            + user_map.get(key, [])
            + desk_map.get(key, [])
            + flutter_map.get(key, [])
            + flutter_map.get(any_key, [])
            + sf_map.get(key, [])
            + sf_map.get(any_key, [])
        )

    parse_aws_lambdas(backend_entries)
    parse_plus_regist_routes(backend_entries)
    enrich_lambda_summaries(backend_entries)
    scan_standalone_aws_lambdas(backend_entries)
    scan_glue_jobs(backend_entries)

    # Apply curated Japanese summaries and never overwrite an existing non-empty summary
    for entry in backend_entries:
        rid = entry["id"]
        ja = (summary_ja_map.get(rid) or "").strip()
        prev_s = (prev_summaries.get(rid) or "").strip()
        scanned_s = (entry.get("summary") or "").strip()
        if ja:
            entry["summary"] = ja
        elif prev_s:
            entry["summary"] = prev_s
        elif scanned_s:
            entry["summary"] = scanned_s
        else:
            entry["summary"] = entry["operationId"]

    unmatched: list[dict[str, Any]] = []
    for app_map in (plus_map, flutter_map, admin_map, user_map, desk_map, sf_map):
        for k, items in sorted(app_map.items()):
            if k not in matched_keys:
                unmatched.extend(items)

    # Deduplicate unmatched entries slightly by (app, method, normalizedPath, functionName)
    apps_tree = build_apps_tree(backend_entries)
    diff = compute_diff(prev_routes, backend_entries)

    app_names = ["YOBUZO_PLUS", "YOBUZO_APP", "YOBUZO_ADMIN", "YOBUZO_DESK", "YOBUZO_USER", "YOBUZO_AWS", "YOBUZO_SF"]
    stats = {
        "totalRoutes": len(backend_entries),
        "mappedRoutes": sum(1 for e in backend_entries if e["appUsages"]),
        "withRequestSchema": sum(
            1 for e in backend_entries if e["requestBody"] is not None or bool(e["parameters"])
        ),
        "withInferredRequest": sum(
            1 for e in backend_entries if e["schemaSource"]["request"] in ("code", "code+openapi", "openapi+code", "inferred")
        ),
        "withResponseSchema": sum(
            1 for e in backend_entries if e["schemaSource"]["response"] != "none"
        ),
        "withInferredResponse": sum(
            1 for e in backend_entries if e["schemaSource"]["response"] in ("code", "code+openapi", "openapi+code")
        ),
        "withSql": sum(1 for e in backend_entries if e["tables"]),
        "mutatingRoutes": sum(1 for e in backend_entries if e.get("mutatesData")),
        "readOnlyRoutes": sum(1 for e in backend_entries if not e.get("mutatesData")),
        "emailRoutes": sum(1 for e in backend_entries if e.get("sendsEmail")),
        "pushRoutes": sum(1 for e in backend_entries if e.get("sendsPush")),
        "unmatchedCount": len(unmatched),
        "byApp": {
            name: sum(
                1 for e in backend_entries if any(u["app"] == name for u in e["appUsages"])
            )
            for name in app_names
        },
        "unmatchedByApp": {
            name: sum(1 for u in unmatched if u["app"] == name) for name in app_names
        },
    }

    catalog = {
        "meta": {
            "generatedAt": dt.datetime.now().astimezone().isoformat(timespec="seconds"),
            "gitCommit": get_git_commit(),
            "openApiVersion": meta_info["openApiVersion"],
            "defaultServer": meta_info["defaultServer"],
            "securitySchemes": meta_info["securitySchemes"],
            "stats": stats,
            "diff": diff,
        },
        "apps": apps_tree,
        "routes": backend_entries,
        "unmatchedFrontendApis": unmatched,
    }

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    OUT_JSON.write_text(json.dumps(catalog, ensure_ascii=False, indent=2), encoding="utf-8")
    return catalog


def main() -> None:
    parser = argparse.ArgumentParser(description="Generate Yobuzo API Catalog")
    parser.add_argument("--server-root", help="Path to YOBUZO_SERVER")
    parser.add_argument("--plus-root", help="Path to YOBUZO_PLUS")
    parser.add_argument("--app-root", help="Path to YOBUZO_APP")
    parser.add_argument("--admin-root", help="Path to YOBUZO_ADMIN")
    parser.add_argument("--desk-root", help="Path to YOBUZO_DESK")
    parser.add_argument("--user-root", help="Path to YOBUZO_USER")
    parser.add_argument("--aws-root", help="Path to YOBUZO_AWS")
    parser.add_argument("--sf-root", help="Path to 888-itforce-office")
    parser.add_argument("--output", help="Path to output api-catalog.json")
    parser.add_argument("--summary-ja", help="Path to summary-ja.json")
    args = parser.parse_args()
    apply_custom_roots(args)

    catalog = build_catalog()
    meta = catalog["meta"]
    stats = meta["stats"]
    diff = meta["diff"]
    try:
        out_label = OUT_JSON.relative_to(WORKSPACE_ROOT).as_posix()
    except ValueError:
        out_label = str(OUT_JSON)
    print(f"Generated {out_label}")
    print(
        f"  Routes: {stats['totalRoutes']} | Mapped to apps: {stats['mappedRoutes']} | "
        f"Req schema/params: {stats['withRequestSchema']} (from code: {stats['withInferredRequest']}) | "
        f"Resp schema: {stats['withResponseSchema']} (from code: {stats['withInferredResponse']}) | "
        f"With SQL: {stats['withSql']} | Mutates: {stats['mutatingRoutes']} | "
        f"Email: {stats['emailRoutes']} | Push: {stats['pushRoutes']}"
    )
    print(f"  By app: {stats['byApp']}")
    print(f"  Unmatched: {stats['unmatchedCount']} ({stats['unmatchedByApp']})")
    print(
        f"  Diff: +{len(diff['added'])} added, ~{len(diff['changed'])} changed, -{len(diff['removed'])} removed"
    )


if __name__ == "__main__":
    main()
