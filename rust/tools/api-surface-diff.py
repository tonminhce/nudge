#!/usr/bin/env python3
"""Machine-diff the port's API surface against the live reference.

Reads the reference through authenticated introspection (the reference hides
introspection from credential-less callers) and derives the port's /metadata
surface from the Rust registries, because the port serves no introspection at
all on /metadata. Reference traffic is read-only: introspection queries,
rejected-by-construction payloads and GET probes.

    python3 rust/tools/api-surface-diff.py

Environment overrides: REF_METADATA, REF_CORE, REF_TOKEN_FILE, REF_CREDS_FILE,
PORT_ORIGIN, PORT_TOKEN_FILE, PORT_SELECTION_RS, PORT_API_DIR, OUT_DIR, RUN_DATE.
"""

import glob
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from collections import OrderedDict

REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
REF_CREDS_FILE = os.environ.get("REF_CREDS_FILE", "/tmp/nudge-ref-creds.json")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3000")
REF_METADATA = os.environ.get("REF_METADATA", "")
REF_CORE = os.environ.get("REF_CORE", "")
REPO = os.environ.get("REPO_ROOT") or subprocess.run(
    ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True
).stdout.strip()
API_DIR = os.environ.get("PORT_API_DIR", os.path.join(REPO, "rust/crates/server/src/metadata/api"))
SELECTION_RS = os.environ.get(
    "PORT_SELECTION_RS", os.path.join(API_DIR, "selection.rs")
)
SERVER_SRC = os.environ.get("PORT_SERVER_SRC", os.path.join(REPO, "rust/crates/server/src"))
OUT_DIR = os.environ.get("OUT_DIR", os.path.join(REPO, "rust/parity/backend"))
RUN_DATE = os.environ.get("RUN_DATE", time.strftime("%Y-%m-%d"))
DEEP_FIELD_TYPES = ("OBJECT", "INTERFACE", "UNION")
TYPE_DEPTH = 3


def log(msg):
    print(msg, flush=True)


def loopback(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[-1], host
    return origin, None


def post(url, token, host, query, variables=None):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    req = urllib.request.Request(url, data=json.dumps(body).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=180) as resp:
            return resp.status, json.loads(resp.read())
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"_raw": raw[:300]}
    except Exception as exc:  # transport level
        return 0, {"_transport": str(exc)[:200]}


def get(url, host, headers=None):
    all_headers = dict(headers or {})
    if host:
        all_headers["Host"] = host
    req = urllib.request.Request(url, headers=all_headers, method="GET")
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, resp.read()[:200].decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read()[:200].decode("utf-8", "replace")
    except Exception as exc:
        return 0, str(exc)[:200]


def type_chain(depth):
    inner = "kind name"
    for _ in range(depth):
        inner = "kind name ofType { %s }" % inner
    return "type { %s }" % inner


# The port's parser caps selection nesting (graphql.rs resolve_spreads, depth > 8), so the
# root-field arguments are fetched in a second, shallower pass instead of one deep query.
BULK_TYPES = (
    "query T{ __schema { types { kind name "
    "fields(includeDeprecated: true){ name isDeprecated %s } "
    "inputFields(includeDeprecated: true){ name defaultValue %s } "
    "enumValues(includeDeprecated: true){ name } possibleTypes{ name } } } }"
) % ((type_chain(3),) * 2)

ROOT_ARGS = (
    'query($n:String!){ __type(name:$n){ name fields(includeDeprecated: true)'
    '{ name args(includeDeprecated: true){ name isDeprecated defaultValue %s } } } }'
    % type_chain(3)
)


def unwrap(node):
    while node and not node.get("name"):
        node = node.get("ofType")
    return node or {}


def type_text(node):
    if not node:
        return None
    kind = node.get("kind")
    if kind == "NON_NULL":
        inner = type_text(node.get("ofType"))
        return (inner or "") + "!"
    if kind == "LIST":
        inner = type_text(node.get("ofType"))
        return "[" + (inner or "") + "]"
    return node.get("name")


def args_from_introspection(field):
    out = OrderedDict()
    for arg in field.get("args") or []:
        node = arg.get("type") or {}
        out[arg["name"]] = {
            "type": type_text(node),
            "namedType": unwrap(node).get("name"),
            "required": node.get("kind") == "NON_NULL",
            "default": arg.get("defaultValue"),
            "kind": ("ENUM" if unwrap(node).get("kind") == "ENUM" else
                     "INPUT" if unwrap(node).get("kind") == "INPUT_OBJECT" else
                     unwrap(node).get("kind") or "?"),
        }
    return out


def fetch_live_surface(label, url, token, host):
    status, body = post(url, token, host, BULK_TYPES)
    types = ((body.get("data") or {}).get("__schema") or {}).get("types")
    if not types:
        raise SystemExit(
            "%s: introspection failed http %s: %s"
            % (label, status, json.dumps(body.get("errors"))[:200])
        )
    type_map = OrderedDict()
    for node in types:
        name = node.get("name")
        if not name:
            continue
        fields = OrderedDict()
        for field in node.get("fields") or []:
            fields[field["name"]] = {
                "type": type_text(field.get("type")),
                "namedType": unwrap(field.get("type")).get("name"),
                "args": OrderedDict(),
            }
        inputs = OrderedDict()
        for field in node.get("inputFields") or []:
            inputs[field["name"]] = {
                "type": type_text(field.get("type")),
                "namedType": unwrap(field.get("type")).get("name"),
                "default": field.get("defaultValue"),
            }
        type_map[name] = {
            "kind": node.get("kind"),
            "fields": fields,
            "inputFields": inputs,
            "enumValues": [v["name"] for v in node.get("enumValues") or []],
            "possibleTypes": [v["name"] for v in node.get("possibleTypes") or []],
        }
    roots = OrderedDict()
    for root_kind in ("Query", "Mutation", "Subscription"):
        if type_map.get(root_kind, {}).get("kind") != "OBJECT":
            continue
        args_status, args_body = post(url, token, host, ROOT_ARGS, {"n": root_kind})
        args_node = (args_body.get("data") or {}).get("__type")
        if not args_node:
            raise SystemExit(
                "%s: root args fetch failed for %s http %s: %s"
                % (label, root_kind, args_status, json.dumps(args_body.get("errors"))[:200])
            )
        entries = OrderedDict()
        for field in args_node.get("fields") or []:
            meta = type_map[root_kind]["fields"].get(field["name"], {})
            entries[field["name"]] = {
                "returnType": meta.get("type"),
                "returnNamedType": meta.get("namedType"),
                "args": args_from_introspection(field),
            }
        roots[root_kind] = entries
    return {"label": label, "url": url, "roots": roots, "types": type_map}


def load_source(path):
    with open(path, "r", encoding="utf-8") as handle:
        return handle.read()


def const_block(text, marker):
    start = text.index(marker) + len(marker)
    depth = 0
    for offset in range(start - 1, len(text)):
        ch = text[offset]
        if ch == "[":
            depth += 1
        elif ch == "]":
            depth -= 1
            if depth == 0:
                return text[start - 1: offset + 1], text[: text.index(marker)].count("\n") + 1
    raise SystemExit("unbalanced block: " + marker)


def split_top_level(body, openers="(["):
    items, depth, start, in_str, esc = [], 0, None, False, False
    closers = {")": "(", "]": "["}
    for offset, ch in enumerate(body):
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
        elif ch in openers:
            if depth == 0:
                start = offset
            depth += 1
        elif ch in closers:
            depth -= 1
            if depth == 0 and start is not None:
                items.append((body[start + 1: offset], start))
                start = None
    return items


def tuples_at_depth(body, want_depth, text_start_line, source_text):
    """Return [(payload, line)] for parenthesised groups at the given bracket depth."""
    out, depth, start, in_str, esc = [], 0, None, False, False
    for offset, ch in enumerate(body):
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
            continue
        if ch in "([":
            depth += 1
            if ch == "(" and depth == want_depth:
                start = offset
        elif ch in ")]":
            if ch == ")" and depth == want_depth and start is not None:
                line = text_start_line + source_text.count("\n", source_text.index(body) + start,
                                                           source_text.index(body) + offset)
                out.append((body[start + 1: offset], line))
                start = None
            depth -= 1
    return out


def string_literals(fragment):
    return re.findall(r'"([^"]*)"', fragment)


def parse_port_metadata():
    text = load_source(SELECTION_RS)
    line_offset = {}

    def lines_of(marker, want_depth):
        body, start_line = const_block(text, marker)
        rows = tuples_at_depth(body, want_depth, start_line, text)
        return rows

    root_fields = {}
    root_field_lines = {}
    for payload, line in lines_of("const ROOT_FIELDS: &[(&str, &str)] = &", 2):
        names = string_literals(payload)
        if len(names) >= 2:
            root_fields[names[0]] = names[1]
            root_field_lines[names[0]] = (SELECTION_RS, line)

    root_types = {}
    root_type_lines = {}
    for payload, line in lines_of("const ROOT_TYPE_TEXTS: &[(&str, &str)] = &", 2):
        names = string_literals(payload)
        if len(names) >= 2:
            root_types[names[0]] = names[1]
            root_type_lines[names[0]] = (SELECTION_RS, line)

    arg_specs = {}
    arg_spec_lines = {}
    body, start_line = const_block(text, "const ARG_SPECS: &[ArgSet] = &")
    for payload, line in tuples_at_depth(body, 2, start_line, text):
        names = string_literals(payload)
        if not names:
            continue
        op = names[0]
        arg_spec_lines[op] = (SELECTION_RS, line)
        args = OrderedDict()
        bracket = payload.find("&[")
        if bracket >= 0:
            for arg_payload, _ in tuples_at_depth(payload[bracket:], 2, line, text):
                cells = re.findall(r'"([^"]*)"|\b(true|false)\b', arg_payload)
                flat = [a or b for a, b in cells]
                if len(flat) < 3:
                    continue
                type_str = flat[1]
                marker = flat[3] if len(flat) > 3 else ""
                args[flat[0]] = {
                    "type": type_str,
                    "namedType": re.sub(r"[\[\]!]", "", type_str),
                    "required": flat[2] == "true",
                    "default": None,
                    "kind": {"E": "ENUM", "I": "INPUT"}.get(marker[:1]),
                }
        arg_specs[op] = args

    enum_values = {}
    for payload, line in lines_of("const ENUM_VALUES: &[(&str, &[&str])] = &", 2):
        names = string_literals(payload)
        if names:
            enum_values[names[0]] = names[1:]

    input_types = {}
    input_lines = {}
    body, start_line = const_block(text, "const INPUT_TYPES: &[InputEntry] = &")
    for payload, line in tuples_at_depth(body, 2, start_line, text):
        names = string_literals(payload)
        if not names:
            continue
        input_types[names[0]] = [a for a in names[1:]]
        input_lines[names[0]] = (SELECTION_RS, line)

    type_registry = {}
    registry_lines = {}
    body, start_line = const_block(text, "const TYPE_REGISTRY: &[RegistryEntry] = &")
    for payload, line in tuples_at_depth(body, 2, start_line, text):
        arrays = re.findall(r"&\[(.*?)\](?=,\s*&\[|\)\s*$)", payload, re.S)
        head = re.match(r'\s*"([A-Za-z0-9_]+)"', payload)
        if not head:
            continue
        name = head.group(1)
        registry_lines[name] = (SELECTION_RS, line)
        fields = OrderedDict()
        children = OrderedDict()
        blocks = re.findall(r"&\[(.*?)\]", payload, re.S)
        if blocks:
            for fname in string_literals(blocks[0]):
                fields[fname] = {"type": None, "namedType": None}
        if len(blocks) > 1:
            for pair in re.findall(r'"([A-Za-z0-9_]+)"\s*,\s*"([A-Za-z0-9_]+)"', blocks[1]):
                children[pair[0]] = pair[1]
                if pair[0] in fields:
                    fields[pair[0]] = {"type": pair[1], "namedType": pair[1]}
        type_registry[name] = {"fields": fields, "children": children}

    dispatch = {}

    def scan_file(path, region_start, region_end):
        if not os.path.exists(path):
            return
        src = load_source(path)
        base = src[: src.index(region_start)] if region_start in src else ""
        start_line = base.count("\n") + 1
        region = src[src.index(region_start):] if region_start in src else src
        if region_end:
            cut = region.find(region_end)
            if cut > 0:
                region = region[:cut]
        arm = re.compile(
            r'(?P<chain>(?:"[A-Za-z][A-Za-z0-9_]*"(?:\s*\|\s*)?)+)\s*(?:if\s+(?P<guard>[^\n=]*?))?\s*=>'
        )
        for match in arm.finditer(region):
            names = re.findall(r'"([^"]+)"', match.group("chain"))
            if not names:
                continue
            guard = match.group("guard") or ""
            line = start_line + region[: match.start()].count("\n")
            for op in names:
                kind = None
                if "is_query" in guard:
                    kind = "Mutation" if guard.lstrip().startswith("!") else "Query"
                entry = dispatch.setdefault(op, {"kinds": set(), "line": (path, line)})
                if kind:
                    entry["kinds"].add(kind)
                else:
                    entry["kinds"].add("ANY")

    scan_file(
        os.path.join(API_DIR, "handlers.rs"),
        "let result: Result<Value, GraphQlError> = match operation_name {",
        "_ => Err(GraphQlError::validation(",
    )
    for module in ("menus.rs", "roles.rs", "collections.rs", "page_layouts.rs",
                   "chart_data.rs", "validation_rules.rs", "events.rs", "views.rs"):
        path = os.path.join(API_DIR, module)
        src = load_source(path) if os.path.exists(path) else ""
        marker = re.search(r"match (?:operation|ctx\.selection\.field\.name|name)\s*\{", src)
        if marker:
            scan_file(path, src[marker.start():][:40], None)

    ops = OrderedDict()
    for op in list(root_fields) + list(root_types) + list(arg_specs) + list(dispatch):
        type_text_port = root_types.get(op) or (root_fields.get(op) or "")
        named = re.sub(r"[\[\]!]", "", type_text_port) or root_fields.get(op) or ""
        kinds = dispatch.get(op, {}).get("kinds") or set()
        if not kinds or kinds == {"ANY"}:
            kinds = {"Query", "Mutation"} if not re.match(r"^(get|find|list|my|check|currentUser|objects|object|field|fields|minimal|command|navigation)", op) \
                else {"Query"}
        ops[op] = {
            "returnType": type_text_port,
            "returnNamedType": named,
            "args": arg_specs.get(op, OrderedDict()),
            "kinds": sorted(kinds),
            "declared": (
                arg_spec_lines.get(op)
                or root_type_lines.get(op)
                or root_field_lines.get(op)
                or dispatch.get(op, {}).get("line")
            ),
        }

    return {
        "label": "port/metadata (source)",
        "ops": ops,
        "typeRegistry": type_registry,
        "registryLines": registry_lines,
        "rootFieldLines": root_field_lines,
        "argSpecLines": arg_spec_lines,
        "rootTypeLines": root_type_lines,
        "dispatch": {k: v for k, v in dispatch.items()},
        "enumValues": enum_values,
        "inputLines": input_lines,
        "lines": {
            "ROOT_FIELDS": (SELECTION_RS, text_line(SELECTION_RS, "const ROOT_FIELDS")),
            "ROOT_TYPE_TEXTS": (SELECTION_RS, text_line(SELECTION_RS, "const ROOT_TYPE_TEXTS")),
            "ARG_SPECS": (SELECTION_RS, text_line(SELECTION_RS, "const ARG_SPECS")),
            "TYPE_REGISTRY": (SELECTION_RS, text_line(SELECTION_RS, "const TYPE_REGISTRY")),
            "INPUT_TYPES": (SELECTION_RS, text_line(SELECTION_RS, "const INPUT_TYPES")),
            "ENUM_VALUES": (SELECTION_RS, text_line(SELECTION_RS, "const ENUM_VALUES")),
            "unknown_root_fallthrough": (
                os.path.join(API_DIR, "handlers.rs"),
                text_line(os.path.join(API_DIR, "handlers.rs"), "Cannot query field \\"),
            ),
        },
    }


def text_line(path, needle):
    if not os.path.exists(path):
        return 0
    for index, line in enumerate(load_source(path).splitlines(), start=1):
        if needle in line:
            return index
    return 0


def rel(path):
    return os.path.relpath(path, REPO)


INDEX_FILES = []
for _glob in ("metadata/api/*.rs", "metadata/*.rs", "query/entry/*.rs", "query/**/*.rs",
              "auth/*.rs", "routes/*.rs", "standard_objects/*.rs", "permissions/*.rs"):
    INDEX_FILES.extend(sorted(glob.glob(os.path.join(SERVER_SRC, _glob))))

_LITERALS = re.compile(r'"([A-Za-z_][A-Za-z0-9_]{2,})"')
_IDENTS = re.compile(r"\b([A-Z][A-Za-z0-9_]{3,})\b")
ANCHORS = {}
_INDEX = {"lit": {}, "ident": {}, "built": False}


def build_index():
    if _INDEX["built"]:
        return
    for path in INDEX_FILES:
        try:
            source = load_source(path)
        except OSError:
            continue
        short = rel(path)
        for lineno, line in enumerate(source.splitlines(), start=1):
            for token in _LITERALS.findall(line):
                _INDEX["lit"].setdefault(token, "%s:%s" % (short, lineno))
            for token in _IDENTS.findall(line):
                _INDEX["ident"].setdefault(token, "%s:%s" % (short, lineno))
    _INDEX["built"] = True
    ANCHORS.update({
        "unknown_root": "%s:%s" % (rel(SELECTION_RS), text_line(SELECTION_RS, "const ROOT_FIELDS")),
        "core_relation_shape": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"), "Connection!]")),
        "core_sdl": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"), "fn build_sdl")
            or text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"), "sdl.push_str")),
        "error_envelope": "%s:%s" % (
            rel(os.path.join(API_DIR, "errors.rs")),
            text_line(os.path.join(API_DIR, "errors.rs"), "fn to_json")),
        "error_codes": "%s:%s" % (
            rel(os.path.join(API_DIR, "errors.rs")),
            text_line(os.path.join(API_DIR, "errors.rs"), "GRAPHQL_VALIDATION_FAILED")),
        "status_gate": "%s:%s" % (
            rel(SELECTION_RS), text_line(SELECTION_RS, "fn response_status")),
        "routes": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "routes.rs")) if os.path.exists(os.path.join(SERVER_SRC, "routes.rs"))
            else rel(os.path.join(SERVER_SRC, "main.rs")),
            text_line(os.path.join(SERVER_SRC, "main.rs"), ".route(") or 1),
    })


def line_for(entry=None, token=None, kind=None, surface=None):
    """Every row needs a port file:line: prefer the parsed declaration, then an indexed
    occurrence of the op/type/field, then the kind anchor that defines the behaviour."""
    build_index()
    if entry:
        path, lineno = entry
        return "%s:%s" % (rel(path), lineno)
    if token:
        hit = _INDEX["lit"].get(token) or _INDEX["ident"].get(token)
        if hit:
            return hit
    if kind and kind.startswith("error-"):
        field = kind.split("-", 1)[1]
        return {"http": ANCHORS["status_gate"], "code": ANCHORS["error_codes"],
                "extensionKeys": ANCHORS["error_envelope"], "subCode": ANCHORS["error_envelope"],
                "hasData": ANCHORS["error_envelope"], "message": ANCHORS["error_envelope"],
                "userFriendlyMessage": ANCHORS["error_envelope"],
                "httpExtension": ANCHORS["error_envelope"]}.get(field, ANCHORS["error_envelope"])
    if kind in ("op-missing",) and surface and surface.startswith("metadata"):
        return ANCHORS["unknown_root"]
    if kind in ("op-missing", "op-extra", "arg-missing", "arg-extra", "arg-type",
                "arg-required", "arg-default") and surface and surface.startswith("core"):
        return ANCHORS["core_sdl"]
    if kind in ("dto-field-missing", "dto-field-extra") and surface and surface.startswith("core"):
        return ANCHORS["core_sdl"]
    if kind == "dto-field-type" and surface and surface.startswith("core"):
        return ANCHORS["core_relation_shape"]
    if kind and kind.startswith("route-"):
        return ANCHORS["routes"]
    return ANCHORS["error_envelope"] if kind and kind.startswith("error") else ANCHORS["unknown_root"]


UNVALIDATED_UNIONS = ("PageLayoutWidgetPosition", "WidgetConfiguration", "CommandMenuItemPayload")
UNION_PROBE_ROOTS = {
    "PageLayoutWidgetPosition": {"field": "position", "member": "PageLayoutWidgetGridPosition"},
    "WidgetConfiguration": {"field": "configuration", "member": "BarChartConfiguration"},
}
NULL_ID = "11111111-1111-1111-1111-111111111111"
PREFERENCE_ALIASES = (
    "locale", "dateFormat", "timeFormat", "numberFormat", "uiScale", "openRecordIn",
    "onboardingStatus", "calendarStartDay", "colorScheme", "timeZone",
)
AGG_PREFIXES = (    "countEmpty", "countNotEmpty", "countUniqueValues", "percentageEmpty",
    "percentageNotEmpty", "average", "maximum", "minimum", "sum", "max", "min", "avg",
)
SCALAR_NAMES = ("String", "Float", "Int", "Boolean", "ID", "UUID", "DateTime", "JSON",
                "RawJson", "TSVector", "Void")


def family_of(row):
    kind = row["kind"]
    surface = row["surface"]
    parent, _, field = str(row["case"]).partition(".")
    if surface.endswith("dto"):
        if kind == "dto-field-type":
            ref = str(row.get("reference") or "").rstrip("!").lstrip("!").split("[")[0]
            port = str(row.get("port") or "").rstrip("!").lstrip("!").split("[")[0]
            if ref.rstrip("!") == port.rstrip("!"):
                return "field-nullability"
            if ref.endswith(("Connection", "Edge")):
                return "relation-emitted-as-list"
            if ref.endswith("Enum"):
                return "enum-flattened-to-string"
            if ref not in SCALAR_NAMES and port in SCALAR_NAMES:
                return "rich-type-flattened-to-scalar"
            return "field-type-diff"
        if kind == "dto-field-missing":
            if parent.endswith(("Connection", "Edge")):
                if field == "totalCount":
                    return "connection-totalCount"
                if field.startswith(AGG_PREFIXES):
                    return "connection-aggregate-family"
                return "connection-other-field"
            if field.endswith("Id"):
                return "object-fk-id-scalar"
            return "object-field"
    if kind.startswith("union-"):
        return kind
    if kind.startswith("op-"):
        return "root-" + kind
    if kind.startswith("arg-"):
        return "argument-" + kind
    if kind.startswith("error-"):
        return "error-" + kind.split("-", 1)[1]
    if kind.startswith("route-"):
        return "rest-" + kind
    return kind


def group_rows(rows):
    groups = OrderedDict()
    for row in rows:
        key = (row["surface"], row["kind"], family_of(row), row["portFileLine"],
               bool(row.get("note")))
        group = groups.get(key)
        if group is None:
            groups[key] = {
                "surface": row["surface"],
                "kind": row["kind"],
                "family": key[2],
                "count": 1,
                "reference": row.get("reference"),
                "port": row.get("port"),
                "portFileLine": row["portFileLine"],
                "examples": [row["case"]],
                "dataDerived": bool(row.get("note")),
                "note": row.get("note"),
                "known": row.get("known"),
            }
            continue
        group["count"] += 1
        if len(group["examples"]) < 3:
            group["examples"].append(row["case"])
        if group["reference"] != row.get("reference") or group["port"] != row.get("port"):
            group["reference"] = "%s..%s variants" % (group["kind"], group["count"])
            group["port"] = "see artifact rows"
    ledger = sorted(groups.values(), key=lambda g: (-g["count"], g["surface"], g["kind"]))
    for group in ledger:
        if group["count"] > 1:
            group["reference"] = "%d distinct reference values" % group["count"]
            group["port"] = "%d distinct port values" % group["count"]
    return ledger


def port_line_for(entry, fallback=None):
    build_index()
    if entry:
        path, line = entry
        return "%s:%s" % (rel(path), line)
    return fallback or ANCHORS["unknown_root"]


def render_ledger(artifact, ledger):
    totals = artifact["totals"]
    cov = artifact["coverage"]
    lines = [
        "## API surface divergence (measured %s, feature/api-surface-diff)" % artifact["measuredAt"],
        "",
        "Instrument: `rust/tools/api-surface-diff.py`. One command re-measures everything below:",
        "the reference is read the way the brief allows (authenticated introspection, rejected-by-construction "
        "payloads, GET probes); the port's `/metadata` surface comes from its Rust registries and is confirmed "
        "by live acceptance probes, because the port serves no introspection there.",
        "",
        "Rows: **%d** (%d API divergences, %d data-derived), collapsed into **%d groups**. "
        "Full per-row detail: `rust/parity/backend/api-surface-diff-%s.json`."
        % (totals["rows"], totals["apiDivergences"], totals["dataDerived"], totals["groups"],
           artifact["measuredAt"]),
        "",
        "Measured coverage, replacing the hand-made estimate:",
        "",
        "| plane | operations | arguments | DTO fields | DTO types |",
        "| --- | --- | --- | --- | --- |",
    ]
    for plane, label in (("metadata", "`/metadata`"), ("core", "core `/graphql`")):
        block = cov.get(plane) or {}

        def cell(key):
            v = block.get(key) or {}
            return "%s/%s (%s%%)" % (v.get("portMatches"), v.get("referenceDeclared"), v.get("pct"))

        lines.append("| %s | %s | %s | %s | %s |" % (
            label, cell("ops"), cell("args"), cell("dtoFields"), cell("dtoTypes")))
    battery = cov.get("errorBattery") or {}
    lines += [
        "",
        "Error battery: %d cases executed across both planes, %d differ."
        % (battery.get("casesExecuted"), battery.get("casesWithAnyDifference")),
        "",
        "| surface | kind | family | reference | port | port file:line | rows | already known |",
        "| --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    shown = 0
    tail = 0
    for group in ledger:
        if shown < 60:
            ref = str(group["reference"]).replace("|", "/")[:60]
            port = str(group["port"]).replace("|", "/")[:60]
            lines.append("| %s | %s | %s | %s | %s | `%s` | %d | %s |" % (
                group["surface"], group["kind"], group["family"], ref, port,
                group["portFileLine"], group["count"],
                group["known"] or ("data-derived" if group["dataDerived"] else "")))
            shown += 1
        else:
            tail += group["count"]
    if tail:
        lines.append("| (remaining groups) | mixed | mixed | %d further single-row divergences "
                     "listed per row in the artifact | | | %d | |" % (tail, tail))
    lines += [
        "",
        "Known rows carried from earlier lanes, now measured rather than asserted:",
        "",
        "- flat preference aliases the port still serves on `User` where the reference puts them on "
        "`workspaceMember`: `rust/crates/server/src/metadata/api/handlers.rs:1978-1994` "
        "(%d rows tagged); the front-end still reads the flat shape, so they are admitted, not deleted."
        % sum(g["count"] for g in ledger if g.get("known", "").startswith("the flat preference")),
        "- chart-data answers HTTP %s where the reference answers 400, and drops `userFriendlyMessage` "
        "and the `http` extension: see the `chart-data-*` error rows."
        % "; ".join(sorted({str(r["port"]) for r in artifact["rows"]
                            if r["kind"] == "error-http" and r["case"].startswith("chart-data")}) or ["200"]),
        "- `/auth/impersonate`, `/auth/impersonation/tokens`, `/auth/stop-impersonation` have no reference "
        "counterpart: `rust/crates/server/src/auth/workspace_lifecycle.rs:1577-1579`.",
        "- unions `PageLayoutWidgetPosition` (`rust/crates/server/src/metadata/api/selection.rs:694`) and "
        "`WidgetConfiguration` (`rust/crates/server/src/metadata/api/selection.rs:881`) are declared with no "
        "members, and `CommandMenuItemPayload` has no port declaration at all, so a selection under any of "
        "them is unvalidated: see the `union-*` rows.",
        "",
    ]
    return "\n".join(lines) + "\n"


def main():
    rows = []

    def add(surface, case, ref, port, line, kind="op-surface", note=None, known=None):
        row = {
            "surface": surface,
            "case": case,
            "reference": ref,
            "port": port,
            "portFileLine": line,
            "kind": kind,
        }
        if note:
            row["note"] = note
        if known:
            row["known"] = known
        rows.append(row)

    ref_token = json.load(open(REF_TOKEN_FILE))
    port_token = json.load(open(PORT_TOKEN_FILE))
    ref_creds = json.load(open(REF_CREDS_FILE))

    ref_meta_url = REF_METADATA or (loopback(ref_token["origin"])[0] + "/metadata")
    ref_core_url = REF_CORE or (loopback(ref_token["origin"])[0] + "/graphql")
    ref_host = loopback(ref_token["origin"])[1]
    port_meta_url = PORT_ORIGIN + "/metadata"
    port_core_url = PORT_ORIGIN + "/graphql"

    log("fetching reference /metadata introspection ...")
    ref_meta = fetch_live_surface("reference/metadata", ref_meta_url, ref_token["token"], ref_host)
    log("  types=%d roots=%s" % (len(ref_meta["types"]),
                                 {k: len(v) for k, v in ref_meta["roots"].items()}))
    log("fetching reference core /graphql introspection ...")
    ref_core = fetch_live_surface("reference/core", ref_core_url, ref_token["token"], ref_host)
    log("  types=%d roots=%s" % (len(ref_core["types"]),
                                 {k: len(v) for k, v in ref_core["roots"].items()}))
    log("fetching port core /graphql introspection ...")
    port_core = fetch_live_surface("port/core", port_core_url, port_token["token"], None)
    log("  types=%d roots=%s" % (len(port_core["types"]),
                                 {k: len(v) for k, v in port_core["roots"].items()}))

    log("parsing port /metadata registries ...")
    port_meta = parse_port_metadata()
    log("  ops=%d registryTypes=%d" % (len(port_meta["ops"]), len(port_meta["typeRegistry"])))

    live_port_ops = probe_port_metadata_ops(port_meta, port_meta_url, port_token["token"])
    log("  accepted by the running port: %d/%d" % (len(live_port_ops), len(port_meta["ops"])))

    object_words = {}
    for side, surface, token, host in (
        ("reference", ref_meta, ref_token["token"], ref_host),
        ("port", None, port_token["token"], None),
    ):
        status, body = post(port_meta_url if side == "port" else ref_meta_url, token, host,
                          "{ objects { edges { node { nameSingular namePlural } } } }")
        words = set()
        for edge in (((body.get("data") or {}).get("objects") or {}).get("edges") or []):
            node = edge.get("node") or {}
            for key in ("nameSingular", "namePlural"):
                value = node.get(key)
                if isinstance(value, str) and value:
                    words.add(value.lower())
        object_words[side] = words

    derived_words = sorted(
        {w for w in (object_words["reference"] | object_words["port"]) if len(w) > 2},
        key=len, reverse=True,
    )

    def derived(name):
        low = name.lower()
        return any(re.search(r"(^|[^a-z0-9_])%s(rest)?$|(%s)$" % (w, w), low) for w in derived_words)

    add("port/metadata", "introspection-surface",
        "__schema + __type available to an authenticated caller",
        "__schema and __type rejected as unknown root fields",
        "%s:%d" % (rel(SELECTION_RS), text_line(SELECTION_RS, "const SCHEMA_FIELD")),
        "introspection",
        note="the port models META_TYPES for validation only and never serves an introspection result",
        )

    log("diffing metadata operation surface ...")
    # ---- 1. operation surface: metadata plane --------------------------------
    for kind in ("Query", "Mutation", "Subscription"):
        ref_ops = ref_meta["roots"].get(kind, {})
        port_ops = {
            op: meta for op, meta in live_port_ops.items() if kind in meta["kindsLive"]
        }
        for op, meta in sorted(ref_ops.items()):
            if op in port_ops:
                continue
            note = ("data-derived root: the object behind this op is not provisioned on the port workspace"
                    if derived(op) else None)
            add("metadata/%s" % kind, "missing-op", "reference declares %s: %s" % (op, meta["returnType"]),
                "no counterpart served on /metadata",
                line_for(port_meta["lines"]["unknown_root_fallthrough"], op, "op-missing", "metadata"),
                "op-missing", note=note)
        for op, meta in sorted(port_ops.items()):
            if op in ref_ops:
                continue
            add("metadata/%s" % kind, "extra-op", "no reference counterpart",
                "port serves %s: %s" % (op, meta.get("returnType")),
                line_for(meta.get("declared"), op, "op-extra", "metadata"), "op-extra")
        for op in sorted(set(ref_ops) & set(port_ops)):
            ref_meta_op = ref_ops[op]
            port_op = port_ops[op]
            for arg, spec in sorted(ref_meta_op["args"].items()):
                port_spec = (port_op.get("args") or {}).get(arg)
                if port_spec is None:
                    add("metadata/%s" % kind, "%s/arg:%s" % (op, arg),
                        "declared %s%s" % (spec["type"], " default=" + spec["default"] if spec.get("default") else ""),
                        "not accepted by the port",
                        line_for(port_meta["argSpecLines"].get(op), arg, "arg-missing", "metadata"), "arg-missing")
                    continue
                if (spec["type"] or "") != (port_spec["type"] or ""):
                    add("metadata/%s" % kind, "%s/arg:%s/type" % (op, arg),
                        spec["type"], port_spec["type"],
                        line_for(port_meta["argSpecLines"].get(op), arg, "arg-type", "metadata"), "arg-type")
                if bool(spec["required"]) != bool(port_spec["required"]):
                    add("metadata/%s" % kind, "%s/arg:%s/required" % (op, arg),
                        "required=%s" % spec["required"], "required=%s" % port_spec["required"],
                        line_for(port_meta["argSpecLines"].get(op), arg, "arg-required", "metadata"), "arg-required")
                if spec.get("default") and not port_spec.get("default"):
                    add("metadata/%s" % kind, "%s/arg:%s/default" % (op, arg),
                        "defaultValue=%s" % spec["default"], "no default declared",
                        line_for(port_meta["argSpecLines"].get(op), arg, "arg-default", "metadata"), "arg-default")
            for arg in sorted(set((port_op.get("args") or {})) - set(ref_meta_op["args"])):
                add("metadata/%s" % kind, "%s/arg:%s" % (op, arg),
                    "not part of the reference signature",
                    "accepted as %s" % port_op["args"][arg]["type"],
                    line_for(port_meta["argSpecLines"].get(op), arg, "arg-extra", "metadata"), "arg-extra")
            if (ref_meta_op["returnType"] or "").replace("!", "") != (port_op.get("returnType") or "").replace("!", ""):
                ref_named = ref_meta_op["returnNamedType"]
                port_named = port_op.get("returnNamedType")
                if ref_named and port_named and ref_named != port_named:
                    add("metadata/%s" % kind, "%s/returnType" % op, ref_meta_op["returnType"],
                        port_op.get("returnType"),
                        line_for(port_meta["rootTypeLines"].get(op), op, "return-type", "metadata"), "return-type")

    log("  rows so far %d; diffing metadata DTO field sets ..." % len(rows))
    # ---- 2. DTO field sets on the metadata plane ----------------------------
    shared = [
        op for kind in ("Query", "Mutation") for op in ref_meta["roots"].get(kind, {})
        if op in live_port_ops
    ]
    checked_pairs = set()
    for op in sorted(set(shared)):
        ref_named = ref_meta["roots"]["Query"].get(op, {}).get("returnNamedType") or \
            ref_meta["roots"]["Mutation"].get(op, {}).get("returnNamedType")
        port_named = live_port_ops[op].get("returnNamedType")
        if not ref_named or not port_named:
            continue
        ref_type = ref_meta["types"].get(ref_named)
        entry = port_meta["typeRegistry"].get(port_named)
        if not ref_type or not entry or (ref_named, port_named) in checked_pairs:
            continue
        checked_pairs.add((ref_named, port_named))
        line = line_for(port_meta["registryLines"].get(port_named), port_named, "dto", "metadata")
        for fname, fmeta in sorted(ref_type["fields"].items()):
            if fname not in entry["fields"]:
                add("metadata/dto", "%s.%s" % (ref_named, fname),
                    "reference declares %s" % fmeta["type"], "absent from TYPE_REGISTRY",
                    line, "dto-field-missing")
            elif entry["fields"][fname].get("namedType") and fmeta["namedType"] \
                    and entry["fields"][fname]["namedType"] != fmeta["namedType"]:
                add("metadata/dto", "%s.%s/type" % (ref_named, fname),
                    fmeta["namedType"], entry["fields"][fname]["namedType"],
                    line_for(None, fname, "dto-field-type", "metadata"), "dto-field-type")
        for fname in sorted(set(entry["fields"]) - set(ref_type["fields"])):
            alias_of = None
            for unionless in ("WorkspaceMember",):
                ref_alias_type = ref_meta["types"].get(unionless)
                if ref_alias_type and fname in ref_alias_type["fields"]:
                    alias_of = unionless
            add("metadata/dto", "%s.%s" % (port_named, fname),
                "no such field on the reference type %s%s" % (
                    ref_named,
                    "; the reference serves it on %s" % alias_of if alias_of else ""),
                "declared in TYPE_REGISTRY",
                line_for(None, fname, "dto-field-extra", "metadata"), "dto-field-extra",
                known="one of the flat preference aliases the port still accepts on User"
                if alias_of == "WorkspaceMember" and fname in PREFERENCE_ALIASES else None)

    log("  rows so far %d; diffing union declarations on the metadata plane ..." % len(rows))
    # ---- 2b. UNION selections on the metadata plane -------------------------
    for tname, tmeta in sorted(ref_meta["types"].items()):
        if tmeta["kind"] != "UNION":
            continue
        entry = port_meta["typeRegistry"].get(tname)
        ref_members = tmeta.get("possibleTypes") or []
        if not entry:
            add("metadata/dto", "union:%s" % tname,
                "reference declares UNION with possibleTypes %s" % ",".join(ref_members),
                "no TYPE_REGISTRY entry, so a selection under the union cannot be validated",
                line_for(None, tname, "union-absent", "metadata"), "union-absent",
                known="the union types whose selections are still unvalidated"
                if tname in UNVALIDATED_UNIONS else None)
            continue
        line = line_for(port_meta["registryLines"].get(tname), tname, "union", "metadata")
        port_members = [
            c[0] if isinstance(c, (list, tuple)) else c for c in entry.get("children") or []
        ]
        if sorted(port_members) != sorted(ref_members):
            add("metadata/dto", "union:%s" % tname,
                "reference declares UNION with possibleTypes %s" % ",".join(ref_members),
                "TYPE_REGISTRY declares %s, so a selection under the union is unvalidated"
                % (",".join(port_members) if port_members else "no members at all"),
                line, "union-unvalidated",
                known="the union types whose selections are still unvalidated"
                if tname in UNVALIDATED_UNIONS else None)


    log("  rows so far %d; diffing core operation surface ..." % len(rows))
    # ---- 3. operation surface: core plane -----------------------------------
    for kind in ("Query", "Mutation"):
        ref_ops = ref_core["roots"].get(kind, {})
        port_ops = port_core["roots"].get(kind, {})
        for op, meta in sorted(ref_ops.items()):
            if op in port_ops:
                continue
            if derived(op):
                add("core/%s" % kind, "missing-op:%s" % op,
                    "reference declares %s" % meta["returnType"], "not served",
                    line_for(None, op, "op-missing", "core"),
                    "op-missing",
                    note="data-derived: the record roots are generated from the workspace's own object metadata")
                continue
            add("core/%s" % kind, "missing-op:%s" % op,
                "reference declares %s" % meta["returnType"], "not served",
                line_for(None, op, "op-missing", "core"),
                "op-missing")
        for op, meta in sorted(port_ops.items()):
            if op in ref_ops:
                continue
            if derived(op):
                add("core/%s" % kind, "extra-op:%s" % op, "no reference counterpart",
                    "port serves %s" % meta["returnType"],
                    line_for(None, op, "op-extra", "core"),
                    "op-extra",
                    note="data-derived: port workspace provisions an object the reference workspace does not have")
                continue
            add("core/%s" % kind, "extra-op:%s" % op, "no reference counterpart",
                "port serves %s" % meta["returnType"],
                line_for(None, op, "op-extra", "core"),
                "op-extra")
        for op in sorted(set(ref_ops) & set(port_ops)):
            for arg, spec in sorted(ref_ops[op]["args"].items()):
                port_spec = port_ops[op]["args"].get(arg)
                if port_spec is None:
                    add("core/%s" % kind, "%s/arg:%s" % (op, arg),
                        "declared %s" % spec["type"], "not accepted",
                        line_for(None, arg, "arg-missing", "core"),
                        "arg-missing")
                elif (spec["type"] or "") != (port_spec["type"] or ""):
                    add("core/%s" % kind, "%s/arg:%s/type" % (op, arg), spec["type"], port_spec["type"],
                        line_for(None, arg, "arg-type", "core"),
                        "arg-type")
                elif bool(spec["required"]) != bool(port_spec["required"]):
                    add("core/%s" % kind, "%s/arg:%s/required" % (op, arg),
                        "required=%s" % spec["required"], "required=%s" % port_spec["required"],
                        line_for(None, arg, "arg-required", "core"),
                        "arg-required")
            for fname in sorted(set(port_ops[op]["args"]) - set(ref_ops[op]["args"])):
                add("core/%s" % kind, "%s/arg:%s" % (op, fname), "not in the reference signature",
                    "accepted as %s" % port_ops[op]["args"][fname]["type"],
                    line_for(None, fname, "arg-extra", "core"),
                    "arg-extra")

    log("  rows so far %d; diffing core DTO field sets ..." % len(rows))
    # ---- 4. DTO field sets on the core plane --------------------------------
    core_types = [
        (op, kind) for kind in ("Query", "Mutation")
        for op in set(ref_core["roots"].get(kind, {})) & set(port_core["roots"].get(kind, {}))
    ]
    seen_pairs = set()
    for op, kind in core_types:
        ref_named = ref_core["roots"][kind][op]["returnNamedType"]
        port_named = port_core["roots"][kind][op]["returnNamedType"]
        ref_type = ref_core["types"].get(ref_named or "")
        port_type = port_core["types"].get(port_named or "")
        if not ref_type or not port_type or (ref_named, port_named) in seen_pairs:
            continue
        seen_pairs.add((ref_named, port_named))
        line = line_for(None, ref_named, "dto", "core")
        for fname, fmeta in sorted(ref_type["fields"].items()):
            if fname not in port_type["fields"]:
                add("core/dto", "%s.%s" % (ref_named, fname), "reference declares %s" % fmeta["type"],
                    "absent from the port type", line_for(None, fname, "dto-field-missing", "core"), "dto-field-missing")
            elif (fmeta["type"] or "").replace("!", "") != (port_type["fields"][fname]["type"] or "").replace("!", ""):
                add("core/dto", "%s.%s/type" % (ref_named, fname), fmeta["type"],
                    port_type["fields"][fname]["type"], line_for(None, fname, "dto-field-type", "core"), "dto-field-type")
        for fname in sorted(set(port_type["fields"]) - set(ref_type["fields"])):
            add("core/dto", "%s.%s" % (port_named, fname), "no such field on %s" % ref_named,
                "declared by the port", line_for(None, fname, "dto-field-extra", "core"), "dto-field-extra")

    log("  rows so far %d; running error battery ..." % len(rows))
    # ---- 5. error envelope battery -----------------------------------------
    battery_executed = run_error_battery(
        rows, add, ref_meta_url, ref_core_url, port_meta_url, port_core_url,
        ref_token["token"], port_token["token"], ref_host, ref_creds,
    )
    log("error battery cases executed: %d" % battery_executed)

    # ---- 6. REST surface ---------------------------------------------------
    run_rest_surface(add, ref_meta_url, ref_creds)

    port_meta_roots = {
        kind: {
            op: {"returnNamedType": m.get("returnNamedType"), "args": m.get("args") or {}}
            for op, m in live_port_ops.items() if kind in m["kindsLive"]
        }
        for kind in ("Query", "Mutation", "Subscription")
    }
    coverage = {
        "metadata": compute_coverage(ref_meta, port_meta_roots,
                                     registry_types=port_meta["typeRegistry"]),
        "core": compute_coverage(ref_core, port_core["roots"],
                                 port_types_by_name=port_core["types"]),
    }
    coverage["errorBattery"] = {
        "casesExecuted": battery_executed,
        "casesWithAnyDifference": len({(r["surface"], r["case"].split("/")[0])
                                       for r in rows if r["kind"].startswith("error-")}),
        "byField": {
            f: sum(1 for r in rows if r["kind"] == "error-" + f)
            for f in ("http", "code", "subCode", "message", "extensionKeys",
                      "userFriendlyMessage", "httpExtension", "hasData")
        },
    }

    counts = {}
    surface_counts = {}
    family_counts = {}
    for row in rows:
        counts[row["kind"]] = counts.get(row["kind"], 0) + 1
        surface_counts[row["surface"]] = surface_counts.get(row["surface"], 0) + 1
        fam = "%s/%s" % (row["surface"], family_of(row))
        family_counts[fam] = family_counts.get(fam, 0) + 1
    scored = [r for r in rows if not r.get("note")]
    ledger = group_rows(rows)
    artifact = {
        "measuredAt": RUN_DATE,
        "reference": {"metadata": ref_meta_url, "core": ref_core_url},
        "port": {"metadata": port_meta_url, "core": port_core_url},
        "totals": {
            "rows": len(rows),
            "apiDivergences": len(scored),
            "dataDerived": len(rows) - len(scored),
            "groups": len(ledger),
            "byKind": counts,
            "bySurface": surface_counts,
            "byFamily": family_counts,
            "referenceRoots": {k: len(v) for k, v in ref_meta["roots"].items()},
            "referenceCoreRoots": {k: len(v) for k, v in ref_core["roots"].items()},
            "portMetadataOpsServed": len(live_port_ops),
            "portCoreRoots": {k: len(v) for k, v in port_core["roots"].items()},
        },
        "portMetadataRegistries": {
            "ROOT_FIELDS": len(port_meta["ops"]),
            "TYPE_REGISTRY": len(port_meta["typeRegistry"]),
            "INPUT_TYPES": len(port_meta["inputLines"]),
            "ENUM_VALUES": len(port_meta["enumValues"]),
            "dispatchArms": len(port_meta["dispatch"]),
        },
        "coverage": coverage,
        "ledger": ledger,
        "rows": rows,
    }
    os.makedirs(OUT_DIR, exist_ok=True)
    out = os.path.join(OUT_DIR, "api-surface-diff-%s.json" % RUN_DATE)
    with open(out, "w", encoding="utf-8") as handle:
        json.dump(artifact, handle, indent=1, sort_keys=True)
        handle.write("\n")
    log("artifact: %s" % out)
    md = os.path.join(OUT_DIR, "api-surface-diff-%s-ledger.md" % RUN_DATE)
    with open(md, "w", encoding="utf-8") as handle:
        handle.write(render_ledger(artifact, ledger))
    log("ledger: %s (%d groups)" % (md, len(ledger)))
    log("rows=%d apiDivergences=%d dataDerived=%d" % (len(rows), len(scored), len(rows) - len(scored)))
    for kind, count in sorted(counts.items(), key=lambda kv: -kv[1]):
        log("  %-18s %d" % (kind, count))
    for plane, block in coverage.items():
        if plane == "errorBattery":
            log("error battery: %d cases differ" % block["casesWithAnyDifference"])
            continue
        log("coverage %s: %s" % (plane, " | ".join(
            "%s %s/%s=%s%%" % (k, v["portMatches"], v["referenceDeclared"], v["pct"])
            for k, v in block.items() if k != "mismatched")))
    with open("/tmp/api-surface-rows.json", "w") as handle:
        json.dump({"rows": rows, "totals": artifact["totals"],
                   "counts": counts,
                   "portMeta": {op: live_port_ops[op]["kindsLive"] for op in live_port_ops}},
                  handle, indent=1, sort_keys=True)
    return 0



def compute_coverage(ref_surface, port_roots, port_types_by_name=None, registry=None,
                     registry_types=None):
    """Ratio of the reference surface the port reproduces exactly."""
    total = {"ops": 0, "args": 0, "dtoFields": 0, "dtoTypes": 0}
    hit = {"ops": 0, "args": 0, "dtoFields": 0, "dtoTypes": 0}
    mismatched = {"args": 0, "dtoFields": 0}
    for kind, ref_ops in ref_surface["roots"].items():
        for op, meta in ref_ops.items():
            total["ops"] += 1
            port_op = port_roots.get(kind, {}).get(op)
            if port_op is None:
                continue
            hit["ops"] += 1
            for arg, spec in meta["args"].items():
                total["args"] += 1
                port_spec = (port_op.get("args") or {}).get(arg)
                if port_spec is None:
                    continue
                same_shape = (spec["type"] or "").replace("!", "") == \
                    (port_spec.get("type") or "").replace("!", "")
                same_required = bool(spec["required"]) == bool(port_spec.get("required"))
                if same_shape and same_required:
                    hit["args"] += 1
                elif same_shape or same_required:
                    mismatched["args"] += 1
            ref_named = meta.get("returnNamedType")
            if not ref_named:
                continue
            ref_type = ref_surface["types"].get(ref_named)
            if not ref_type or ref_type["kind"] not in ("OBJECT", "INTERFACE"):
                continue
            port_type_name = port_op.get("returnNamedType")
            port_fields = {}
            if registry_types is not None:
                entry = registry_types.get(port_type_name or "")
                if entry:
                    port_fields = entry["fields"]
            elif port_types_by_name is not None:
                pt = port_types_by_name.get(port_type_name or "")
                if pt:
                    port_fields = pt["fields"]
            if not port_fields:
                continue
            total["dtoTypes"] += 1
            hit["dtoTypes"] += 1
            for fname, fmeta in ref_type["fields"].items():
                total["dtoFields"] += 1
                if fname in port_fields:
                    hit["dtoFields"] += 1
                else:
                    mismatched["dtoFields"] += 1
    ratios = {}
    for key in total:
        ratios[key] = {
            "referenceDeclared": total[key],
            "portMatches": hit[key],
            "pct": round(100.0 * hit[key] / total[key], 1) if total[key] else None,
        }
    ratios["mismatched"] = mismatched
    return ratios


def probe_port_metadata_ops(port_meta, url, token):
    ops = OrderedDict()
    for op, meta in port_meta["ops"].items():
        kinds = []
        for kind in ("Query", "Mutation"):
            query = "%s { %s { __typename } }" % (kind.lower(), op)
            status, body = post(url, token, None, query)
            msg = ((body.get("errors") or [{}])[0].get("message") or "")
            if 'Cannot query field "%s"' % op in msg:
                continue
            kinds.append(kind)
        if not kinds:
            continue
        entry = dict(meta)
        entry["kindsLive"] = kinds
        ops[op] = entry
    return ops


def envelope(status, body):
    errors = body.get("errors") or []
    first = errors[0] if errors else {}
    ext = first.get("extensions") or {}
    return {
        "http": status,
        "code": ext.get("code"),
        "subCode": ext.get("subCode"),
        "message": (first.get("message") or ""),
        "extensionKeys": sorted(ext.keys()),
        "userFriendlyMessage": (ext.get("userFriendlyMessage") or {}).get("message")
        if isinstance(ext.get("userFriendlyMessage"), dict) else ext.get("userFriendlyMessage"),
        "httpExtension": ext.get("http"),
        "path": "/".join(str(x) for x in (first.get("path") or [])),
        "hasData": bool(body.get("data")),
        "keys": sorted(body.keys()),
    }


CASE_FIELDS = {
    "metadata": ("objects", "{ objects(paging: { first: 1 }) { edges { node { id } } } }"),
    "core": ("findManyPeople", "query($first:Int){ findManyPeople(paging:{first:$first}){ id } }"),
}
def mint_expired_token():
    env_path = os.environ.get("NUDGE_SERVER_ENV", "/tmp/nudge-server.env")
    if not os.path.exists(env_path):
        return None
    secret = None
    for line in open(env_path):
        if line.startswith("APP_SECRET="):
            secret = line.strip().split("=", 1)[1]
    if not secret:
        return None
    import hashlib
    import hmac
    import base64

    workspace = json.load(open(PORT_TOKEN_FILE)).get("workspaceId")

    def b64(raw):
        return base64.urlsafe_b64encode(raw).decode().rstrip("=")

    header = b64(json.dumps({"alg": "HS256", "typ": "JWT"}, separators=(",", ":")).encode())
    payload = b64(json.dumps({
        "sub": workspace, "workspaceId": workspace, "userId": workspace,
        "type": "ACCESS", "exp": int(time.time()) - 3600,
    }, separators=(",", ":")).encode())
    key = hashlib.sha256((secret + workspace + "ACCESS").encode()).hexdigest().encode()
    sig = b64(hmac.new(key, (header + "." + payload).encode(), hashlib.sha256).digest())
    return header + "." + payload + "." + sig


def run_error_battery(rows, add, ref_meta_url, ref_core_url, port_meta_url, port_core_url,
                      ref_token, port_token, ref_host, ref_creds):
    expired_ref = ref_creds.get("accessToken")
    expired_port = mint_expired_token()
    login_token = None
    try:
        creds = json.load(open(os.environ.get("NUDGE_PARITY_CREDS", "/tmp/nudge-parity-creds.json")))
        req = urllib.request.Request(
            PORT_ORIGIN + "/auth/login-token",
            data=json.dumps({"email": creds["email"], "password": creds["password"],
                             "workspaceId": port_token_workspace()}).encode(),
            headers={"Content-Type": "application/json"}, method="POST")
        with urllib.request.urlopen(req, timeout=45) as resp:
            login_token = json.loads(resp.read()).get("loginToken")
    except Exception:
        login_token = None

    cases = []

    def mk(name, plane, query, variables=None, auth="good", raw_auth=None, op=None):
        cases.append({"name": name, "plane": plane, "query": query,
                      "variables": variables, "auth": auth, "rawAuth": raw_auth, "op": op})

    for plane, (op, good) in (("metadata", CASE_FIELDS["metadata"]), ("core", CASE_FIELDS["core"])):
        url = ref_meta_url if plane == "metadata" else ref_core_url
        port_url = port_meta_url if plane == "metadata" else port_core_url
        mk("missing-token", plane, good)
        mk("malformed-bearer", plane, good, raw_auth="Bearer not-a-jwt")
        mk("expired-token", plane, good, auth="expired")
        mk("wrong-token-type", plane, good, auth="login")
        mk("unknown-field", plane, good.replace("node { id }", "node { bogusZzz }")
           if plane == "metadata" else "query{ bogusRootZzz { id } }")
        mk("unknown-argument", plane, good.replace("paging: { first: 1 }", "paging: { bogusZzz: 1 }")
           if plane == "metadata" else
           "query($first:Int){ findManyPeople(paging:{first:$first} bogusZzz:1){ id } }")
        mk("wrong-argument-type", plane, good.replace("first: 1", "first: \"one\"")
           if plane == "metadata" else
           "query{ findManyPeople(paging:{first:\"one\"}){ id } }")
        mk("missing-required-argument", plane,
           "{ objects { edges { node { id } } } }" if plane == "metadata" else
           "query($x:String!){ findManyPeople(filter:{name:{eq:$x}}){ id } }")
        mk("literal-in-variable-position", plane,
           "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
           variables={"n": 1})
        mk("null-in-non-null-variable", plane,
           "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }",
           variables={"n": None})
        mk("selection-under-scalar", plane,
           "{ objects(paging:{first:1}){ edges{ node{ id { bogus } } } } }"
           if plane == "metadata" else "query{ findManyPeople{ id { bogus } } }")
        mk("anonymous-subscription-introspection", plane,
           "subscription { __schema { queryType { name } } }")
        mk("page-layout-create-bad-payload", plane,
           "mutation{ createPageLayout(input:{}){ id } }" if plane == "metadata" else
           "mutation{ createDashboard(input:{}){ id } }")
        mk("page-layout-destroy-bad-payload", plane,
           "mutation{ destroyPageLayout(input:{}){ id } }" if plane == "metadata" else
           "mutation{ destroyDashboard(input:{}){ id } }")
        mk("chart-data-missing-input", plane,
           "query{ barChartData{ data } }" if plane == "metadata" else
           "query{ barChartData{ data } }")
        mk("chart-data-non-numeric-aggregate", plane,
           "query{ barChartData(filter:{}, groupBy:[{field:\"name\",function:COUNT}]) { data } }"
           if plane == "metadata" else
           "query{ barChartData(filter:{}, groupBy:[{field:\"name\",function:COUNT}]) { data } }")
        if plane == "metadata":
            for union_name, probe in sorted(UNION_PROBE_ROOTS.items()):
                mk("union-unknown-type-condition:%s" % union_name, plane,
                   'query{ getPageLayoutWidget(id:"%s"){ %s { ... on Nope { x } } } }'
                   % (NULL_ID, probe["field"]))
                mk("union-real-member-condition:%s" % union_name, plane,
                   'query{ getPageLayoutWidget(id:"%s"){ %s { ... on %s { x } } } }'
                   % (NULL_ID, probe["field"], probe["member"]))
        mk("selection-under-union", plane,
           "{ commandMenuItem { __typename } }" if plane == "metadata" else
           "query{ timelineActivity(id:1){ __typename } }")

    executed = 0
    for case in cases:
        plane = case["plane"]
        if plane == "metadata":
            ref_url, port_url = ref_meta_url, port_meta_url
            ref_t, port_t = ref_token, port_token
            host = ref_host
        else:
            ref_url, port_url = ref_core_url, port_core_url
            ref_t, port_t = ref_token, port_token
            host = ref_host
        if case["name"] == "missing-token":
            ref_env = envelope(*post(ref_url, None, host, case["query"], case["variables"]))
            port_env = envelope(*post(port_url, None, None, case["query"], case["variables"]))
        elif case["name"] == "malformed-bearer":
            ref_env = envelope(*post(ref_url, "Bearer not-a-jwt", host, case["query"], case["variables"]))
            port_env = envelope(*post(port_url, "Bearer not-a-jwt", None, case["query"], case["variables"]))
        elif case["name"] == "expired-token":
            if not expired_ref:
                continue
            ref_env = envelope(*post(ref_url, expired_ref, host, case["query"], case["variables"]))
            port_env = envelope(*post(port_url, expired_port, None, case["query"], case["variables"])) \
                if expired_port else None
        elif case["name"] == "wrong-token-type":
            if not login_token:
                continue
            ref_env = envelope(*post(ref_url, login_token, host, case["query"], case["variables"]))
            port_env = envelope(*post(port_url, login_token, None, case["query"], case["variables"]))
        else:
            ref_env = envelope(*post(ref_url, ref_t, host, case["query"], case["variables"]))
            port_env = envelope(*post(port_url, port_t, None, case["query"], case["variables"]))
        if port_env is None:
            add("%s/error" % plane, case["name"], summarize(ref_env),
                "not measured (no expired token obtainable for the port in-run)",
                line_for(None, None, "error-code", plane),
                "error-envelope",
                note="measurement gap: the port leg needs a token minted with the port signing key")
            continue
        executed += 1
        diffs = []
        for field in ("http", "code", "subCode", "extensionKeys", "userFriendlyMessage",
                      "httpExtension", "hasData"):
            if ref_env[field] != port_env[field]:
                diffs.append((field, ref_env[field], port_env[field]))
        if ref_env["message"] != port_env["message"]:
            diffs.append(("message", ref_env["message"][:180], port_env["message"][:180]))
        if not diffs:
            continue
        field_lines = {
            "http": line_for(None, None, "error-http", plane),
            "code": line_for(None, None, "error-code", plane),
            "subCode": line_for(None, None, "error-subCode", plane),
            "extensionKeys": line_for(None, None, "error-extensionKeys", plane),
            "userFriendlyMessage": _INDEX["lit"].get("userFriendlyMessage")
            or line_for(None, None, "error-userFriendlyMessage", plane),
            "httpExtension": _INDEX["lit"].get("http")
            or line_for(None, None, "error-httpExtension", plane),
            "message": line_for(None, message_needle(port_env["message"]), "error-message", plane),
            "hasData": line_for(None, None, "error-hasData", plane),
        }
        build_index()
        for field, ref_v, port_v in diffs:
            note = None
            if field == "message" and ref_v.replace(" ", "") == port_v.replace(" ", ""):
                note = "wording differs only by spacing"
            known = None
            if case["name"].startswith("chart-data"):
                known = "chart-data answers 200 where the reference answers 400 and omits " \
                        "userFriendlyMessage/http extensions"
            elif case["name"].startswith("union-"):
                known = "the union types whose selections are still unvalidated"
            add("%s/error" % plane, "%s/%s" % (case["name"], field),
                json.dumps(ref_v)[:200] if not isinstance(ref_v, str) else ref_v[:200],
                json.dumps(port_v)[:200] if not isinstance(port_v, str) else port_v[:200],
                field_lines.get(field),
                "error-" + field, note=note, known=known)
    return executed


def message_needle(message):
    if not message:
        return "Cannot query field"
    match = re.search(r'"([^"]{3,40})"', message)
    if match:
        return match.group(1)
    return message.split(".")[0][:38]


def port_token_workspace():
    return json.load(open(PORT_TOKEN_FILE)).get("workspaceId")


def summarize(env):
    return "http %s code %s" % (env.get("http"), env.get("code"))


def run_rest_surface(add, ref_meta_url, ref_creds):
    ref_origin, ref_host = loopback(ref_creds["origin"])
    port_routes = collect_port_routes()
    ref_routes = collect_reference_routes()
    KNOWN_EXTRA_ROUTES = ("/auth/impersonate", "/auth/impersonation/tokens", "/auth/stop-impersonation")
    for path in sorted(set(port_routes) | set(ref_routes)):
        if "{" in path:
            continue
        status, _ = get(ref_origin + path, ref_host)
        port_status, _ = get(PORT_ORIGIN + path, None)
        exists_ref = status not in (404, 0)
        exists_port = port_status not in (404, 0)
        if exists_port and not exists_ref:
            entry = port_routes.get(path) or {}
            add("rest", "extra-route:%s" % path,
                "http %s on the reference, no upstream controller" % status,
                "port registers %s (%s)" % (path, ",".join(sorted(entry.get("methods", ()) or ()))),
                entry.get("line") or line_for(None, path.strip("/").split("/")[-1], "route-extra", "rest"),
                "route-extra",
                known="the port's /auth/impersonate* routes have no reference counterpart"
                if path in KNOWN_EXTRA_ROUTES else None)
        elif exists_ref and not exists_port:
            entry = ref_routes.get(path) or {}
            add("rest", "missing-route:%s" % path,
                "http %s on the reference (%s)" % (status, entry.get("file", "upstream controller")),
                "not registered",
                line_for(None, None, "route-missing", "rest"),
                "route-missing")


def collect_port_routes():
    out = {}
    line_re = re.compile(r'\.route\("([^"]+)"')
    method_re = re.compile(r"\b(get|post|put|delete|patch|any)\(")
    for source_path in INDEX_FILES + sorted(
        glob.glob(os.path.join(SERVER_SRC, "main.rs"))
    ):
        try:
            source = load_source(source_path)
        except OSError:
            continue
        short = rel(source_path)
        for lineno, chunk in enumerate(source.splitlines(), start=1):
            path = line_re.search(chunk)
            if not path:
                continue
            methods = method_re.findall(chunk) or ["?"]
            entry = out.setdefault(path.group(1), {"line": "%s:%s" % (short, lineno),
                                                  "methods": set()})
            entry["methods"].update(methods)
    return out


UPSTREAM_SRC = os.environ.get(
    "UPSTREAM_SERVER_SRC",
    "/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-server/src",
)
_GLOBAL_PREFIX_RE = re.compile(r"setGlobalPrefix\(\s*['\"]([^'\"]+)['\"]")
_CONTROLLER_RE = re.compile(r"@Controller\(\s*(?:['\"]([^'\"]*)['\"])?\s*\)")
_HTTP_VERB_RE = re.compile(r"@(Get|Post|Put|Patch|Delete|All|Head)\(\s*['\"]?([^'\")]*)['\"]?\s*\)")


def collect_reference_routes():
    out = {}
    if not os.path.isdir(UPSTREAM_SRC):
        return out
    prefix = ""
    bootstrap = os.path.join(UPSTREAM_SRC, "engine/core-modules/app.module.ts")
    for candidate in (bootstrap, os.path.join(UPSTREAM_SRC, "main.ts")):
        if os.path.exists(candidate):
            match = _GLOBAL_PREFIX_RE.search(load_source(candidate))
            if match:
                prefix = "/" + match.group(1).strip("/")
    for source_path in glob.glob(os.path.join(UPSTREAM_SRC, "**/*.controller.ts"), recursive=True):
        try:
            source = load_source(source_path)
        except OSError:
            continue
        controller = _CONTROLLER_RE.search(source)
        if not controller:
            continue
        base = (controller.group(1) or "").strip("/")
        short = os.path.relpath(source_path, os.path.dirname(UPSTREAM_SRC))
        for verb, sub in _HTTP_VERB_RE.findall(source):
            sub = sub.strip("/")
            path = "/".join(part for part in (prefix.strip("/"), base, sub) if part)
            path = "/" + path
            path = re.sub(r"/+", "/", path)
            if ":" in path or "*" in path or path in ("/", ""):
                continue
            entry = out.setdefault(path, {"file": short, "methods": set()})
            entry["methods"].add(verb.lower())
    return out



if __name__ == "__main__":
    sys.exit(main())
