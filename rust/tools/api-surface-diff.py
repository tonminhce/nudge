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
import io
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
    """Rewrite a .localhost origin onto 127.0.0.1 while keeping the virtual host in the Host header.

    urllib cannot resolve `<sub>.localhost`, but it resolves plain `localhost`, so the tail must be
    taken only from a real `.localhost` split: a bare `localhost:3001` origin has no port tail and
    rewriting it as if it did yields the unroutable `http://127.0.0.1localhost:3001`."""
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        tail = host.split(".localhost", 1)[1]
    elif host.startswith("localhost:"):
        tail = host[len("localhost"):]
    else:
        return origin, None
    return "http://127.0.0.1" + tail, host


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


def post_ct(url, token, host, query, variables=None):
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
            return resp.status, json.loads(resp.read()), resp.headers.get("Content-Type")
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        ctype = err.headers.get("Content-Type") if err.headers else None
        try:
            return err.code, json.loads(raw), ctype
        except ValueError:
            return err.code, {"_raw": raw[:300]}, ctype
    except Exception as exc:
        return 0, {"_transport": str(exc)[:200]}, None


def meta_field_refused(body, field):
    """True when a /metadata answer refuses the introspection `field`.

    An unknown-root error, a missing data map, or a null value under the field all count as a refusal;
    only a populated data answer counts as served. The introspection leg and its selftest share this
    so the scored rule lives in one place.
    """
    for error in body.get("errors") or []:
        if "Cannot query field" in (error.get("message") or ""):
            return True
    return not (body.get("data") or {}).get(field)


# One body window for both halves of a dispatch comparison. The reference half used to cut at 200 and
# the port half at 240, so a byte-identical error body between those lengths (the record dispatcher's
# 228-byte refusal behind #251's `/rest/dashboards/{}/duplicate`) reported refPartial=true and
# portPartial=false. A truncated error head never clears, so no port-side change could close the row: the
# leg was measuring its own window.
PROBE_HEAD_WINDOW = 240

# The window the ENVELOPE comparison reads, wider than the evidence head. Two list bodies of different
# lengths truncated at the same 240 bytes do not show the same top-level keys: the reference's
# /rest/companies answer runs past the window inside its first row, so only `data` is visible, while the
# port's shorter answer closes its root within it and shows `data,pageInfo,totalCount`. Comparing those
# two reads reported "envelope ref=json[data] port=json[data,pageInfo,totalCount]" for a pair that is
# byte-for-byte the same shape, and because this pair is the dispatch control it voided every clear in the
# bucket. Evidence stays at the head window; only the shape scan reads further.
PROBE_ENVELOPE_WINDOW = 8192


def get(url, host, headers=None, window=PROBE_HEAD_WINDOW):
    return http_probe("GET", url, host, headers, window=window)


def http_probe(method, url, host, headers=None, window=PROBE_HEAD_WINDOW):
    """Method-aware request used by the behaviour-based REST legs. Returns (status, body_head);
    a transport failure reports status 0 so callers treat it as inconclusive, never as absent."""
    all_headers = dict(headers or {})
    if host:
        all_headers["Host"] = host
    body = None if method in ("GET", "HEAD", "DELETE", "OPTIONS") else b"{}"
    req = urllib.request.Request(url, data=body, headers=all_headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, resp.read()[:window].decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read()[:window].decode("utf-8", "replace")
    except Exception as exc:
        return 0, str(exc)[:200]


def framing_probe(method, url, host, headers=None):
    """Header-aware request for the REST framing leg: returns the response's header-name set,
    the declared vs actual body length, and the transfer-encoding/content-type facts.

    Unlike http_probe this keeps every header, because the framing divergences the ledger tracks
    (#162's app-level credentialed CORS layer) live in names the status/body legs never see."""
    all_headers = dict(headers or {})
    if host:
        all_headers["Host"] = host
    body = None if method in ("GET", "HEAD", "DELETE", "OPTIONS") else b"{}"
    req = urllib.request.Request(url, data=body, headers=all_headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return _framing_shape(resp.status, resp.headers, resp.read())
    except urllib.error.HTTPError as err:
        return _framing_shape(err.code, err.headers, err.read())
    except Exception as exc:
        return {"status": 0, "transport": str(exc)[:200], "names": [], "declaredLength": None,
                "bodyLen": 0, "contentType": None, "transferEncoding": None, "bodyHead": ""}


def _framing_shape(status, msg, raw):
    pairs = [(k.lower(), v) for (k, v) in msg.items()]
    lengths = [v for (k, v) in pairs if k == "content-length"]
    encodings = [v for (k, v) in pairs if k == "transfer-encoding"]
    types = [v for (k, v) in pairs if k == "content-type"]
    return {"status": status, "names": sorted({k for (k, _) in pairs}),
            "values": {k: v for (k, v) in pairs if k.startswith("access-control-")},
            "declaredLength": lengths[0] if lengths else None,
            "lengthHeaders": len(lengths),
            "transferEncoding": encodings[0] if encodings else None,
            "contentType": types[0] if types else None,
            "bodyLen": len(raw), "bodyHead": raw[:240].decode("utf-8", "replace")}


def framing_divergences(ref, port):
    """Per-axis framing differences between a reference and a port response, [] when identical."""
    diffs = []
    if ref["status"] != port["status"]:
        diffs.append("status ref=%s port=%s" % (ref["status"], port["status"]))
    if (ref.get("contentType") or "") != (port.get("contentType") or ""):
        diffs.append("content-type ref=%r port=%r"
                     % (ref.get("contentType"), port.get("contentType")))
    for label, side in (("reference", ref), ("port", port)):
        if side.get("transferEncoding"):
            diffs.append("%s sends transfer-encoding: %s" % (label, side["transferEncoding"]))
        if side["status"] not in (204, 304) and str(side["bodyLen"]) != str(side["declaredLength"]):
            diffs.append("%s declares content-length=%r but the body is %s bytes"
                         % (label, side["declaredLength"], side["bodyLen"]))
    only_ref = sorted(set(ref["names"]) - set(port["names"]))
    only_port = sorted(set(port["names"]) - set(ref["names"]))
    if only_ref or only_port:
        diffs.append("header names ref-only=%s port-only=%s" % (only_ref, only_port))
    # The CORS trio can be present on both sides and still diverge: a wildcard
    # access-control-allow-origin beside access-control-allow-credentials: true is rejected by
    # browsers for credentialed requests, so the value is the finding, not the name. Each side is
    # probed with its own Origin, so a reflected value is compared as the policy `<request-origin>`
    # rather than the literal string, otherwise two agreeing sides read as a divergence.
    for name in sorted(set(ref["values"]) | set(port["values"])):
        if not name.startswith("access-control-"):
            continue
        ref_value = cors_canonical(ref, name)
        port_value = cors_canonical(port, name)
        if ref_value != port_value:
            diffs.append("%s ref=%r port=%r" % (name, ref_value, port_value))
    ref_text = _auth_refusal(ref)
    port_text = _auth_refusal(port)
    if ref_text and ref_text != port_text:
        diffs.append("auth-refusal text ref=%r port=%r" % (ref_text, port_text or None))
    return diffs


def cors_canonical(resp, name):
    """An access-control header value expressed as the policy it proves: a value equal to the
    request's own Origin is a reflection, which is the same decision on either side."""
    value = resp["values"].get(name)
    if value is None:
        return None
    origin = resp.get("requestOrigin")
    if origin and value == origin:
        return "<request-origin>"
    return value


def _auth_refusal(resp):
    """The reference's caller-not-allowed sentence, or None when the body is not that refusal."""
    if "not available to this caller" in (resp.get("bodyHead") or ""):
        return "This endpoint is not available to this caller"
    return None


def type_chain(depth):
    inner = "kind name"
    for _ in range(depth):
        inner = "kind name ofType { %s }" % inner
    return "type { %s }" % inner


# The port's parser caps selection nesting (graphql.rs resolve_spreads, depth > 8), so the
# root-field arguments are fetched in a second, shallower pass instead of one deep query.
BULK_TYPES = (
    "query T{ __schema { types { kind name "
    "fields(includeDeprecated: true){ name isDeprecated deprecationReason %s } "
    "inputFields(includeDeprecated: true){ name defaultValue isDeprecated deprecationReason %s } "
    "enumValues(includeDeprecated: true){ name isDeprecated deprecationReason } "
    "possibleTypes{ name } } } }"
) % ((type_chain(3),) * 2)

ROOT_ARGS = (
    'query($n:String!){ __type(name:$n){ name fields(includeDeprecated: true)'
    '{ name args(includeDeprecated: true){ name isDeprecated deprecationReason defaultValue %s } } } }'
    % type_chain(3)
)

# The three introspection selections the deprecation leg reads, kept here so a selftest can fail a query
# rewrite that silently drops one half of the contract.
DEPRECATION_SELECTIONS = (
    "fields(includeDeprecated: true){ name isDeprecated deprecationReason",
    "inputFields(includeDeprecated: true){ name defaultValue isDeprecated deprecationReason",
    "args(includeDeprecated: true){ name isDeprecated deprecationReason",
)
ROOT_TYPE_NAMES = ("Query", "Mutation", "Subscription")


def is_meta(name):
    """Introspection meta fields and meta types are not application surface."""
    return str(name or "").startswith("__")


def strip_meta(mapping):
    return OrderedDict((k, v) for k, v in mapping.items() if not is_meta(k))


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


def core_root_field_view(src, path):
    head = src.index("const CORE_ROOT_FIELDS:")
    line = src[:head].count("\n") + 1
    body = src[head:src.index("];", head) + 1]
    published = set(re.findall(r'field_entry\(\s*\n?\s*"([A-Za-z][A-Za-z0-9_]*)"', src))
    found = OrderedDict()
    for name in re.findall(r'"([A-Za-z][A-Za-z0-9_]*)"', body):
        if name.startswith("__"):
            continue
        found[name] = {"line": (path, line), "published": name in published}
    return found


def parse_core_root_fields():
    """Read the core roots the server dispatches by hand, and which of them publish schema.

    `CORE_ROOT_FIELDS` at query/entry/graphql.rs lists the names the core plane answers outside the
    generated schema, and `schema_type_specs` publishes a root only when it builds a `field_entry`
    for it. A name in the first without the second is served but invisible to introspection, so the
    port looks merely absent instead of published-without-a-schema and the row never appears.
    """
    path = os.path.join(SERVER_SRC, "query/entry/graphql.rs")
    if not os.path.exists(path):
        return OrderedDict()
    src = load_source(path)
    if "const CORE_ROOT_FIELDS:" not in src:
        return OrderedDict()
    return core_root_field_view(src, path)


def fetch_live_surface(label, url, token, host):
    status, body = post(url, token, host, BULK_TYPES)
    types = ((body.get("data") or {}).get("__schema") or {}).get("types")
    if not types:
        raise SystemExit(
            "%s: introspection failed http %s: %s"
            % (label, status, json.dumps(body.get("errors"))[:200])
        )
    type_map = OrderedDict()
    dropped = {"types": 0, "fields": 0, "inputFields": 0, "rootFields": 0, "rootArgs": 0}
    for node in types:
        name = node.get("name")
        if not name:
            continue
        if is_meta(name):
            dropped["types"] += 1
            continue
        fields = OrderedDict()
        field_deprecation = OrderedDict()
        for field in node.get("fields") or []:
            if is_meta(field["name"]):
                dropped["fields"] += 1
                continue
            fields[field["name"]] = {
                "type": type_text(field.get("type")),
                "namedType": unwrap(field.get("type")).get("name"),
                "args": OrderedDict(),
            }
            field_deprecation[field["name"]] = (bool(field.get("isDeprecated")),
                                                field.get("deprecationReason"))
        inputs = OrderedDict()
        input_deprecation = OrderedDict()
        for field in node.get("inputFields") or []:
            if is_meta(field["name"]):
                dropped["inputFields"] += 1
                continue
            inputs[field["name"]] = {
                "type": type_text(field.get("type")),
                "namedType": unwrap(field.get("type")).get("name"),
                "default": field.get("defaultValue"),
            }
            input_deprecation[field["name"]] = (bool(field.get("isDeprecated")),
                                                field.get("deprecationReason"))
        type_map[name] = {
            "kind": node.get("kind"),
            "fields": fields,
            "inputFields": inputs,
            "enumValues": [v["name"] for v in node.get("enumValues") or []],
            # Deprecation is kept parallel to the name list, never folded into it, so the
            # name/order diff reads the identical `enumValues` sequence as before this change.
            "enumValueDeprecation": OrderedDict(
                (v["name"], (bool(v.get("isDeprecated")), v.get("deprecationReason")))
                for v in node.get("enumValues") or []),
            "fieldDeprecation": field_deprecation,
            "inputFieldDeprecation": input_deprecation,
            "possibleTypes": [v["name"] for v in node.get("possibleTypes") or []],
        }
    roots = OrderedDict()
    root_arg_deprecation = OrderedDict()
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
        field_arg_deprecation = OrderedDict()
        for field in args_node.get("fields") or []:
            if is_meta(field["name"]):
                dropped["rootFields"] += 1
                continue
            meta = type_map[root_kind]["fields"].get(field["name"], {})
            arg_specs = strip_meta(args_from_introspection(field))
            dropped["rootArgs"] += len(field.get("args") or []) - len(arg_specs)
            entries[field["name"]] = {
                "returnType": meta.get("type"),
                "returnNamedType": meta.get("namedType"),
                "args": arg_specs,
            }
            field_arg_deprecation[field["name"]] = OrderedDict(
                (arg["name"], (bool(arg.get("isDeprecated")), arg.get("deprecationReason")))
                for arg in field.get("args") or [] if not is_meta(arg["name"]))
        roots[root_kind] = entries
        root_arg_deprecation[root_kind] = field_arg_deprecation
    return {"label": label, "url": url, "roots": roots, "types": type_map,
            "rootArgDeprecation": root_arg_deprecation,
            "metaExcluded": dropped}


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


def skip_line_comment(text, index):
    """Return the offset just past a `//` comment, or -1 when text[index:] is not one."""
    if text[index: index + 2] != "//":
        return -1
    newline = text.find("\n", index)
    return len(text) if newline < 0 else newline + 1


def tuples_at_depth(body, want_depth, text_start_line, source_text):
    """Return [(payload, line)] for parenthesised groups at the given bracket depth."""
    out, depth, start, offset = [], 0, None, 0
    body_index = source_text.index(body)
    while offset < len(body):
        past = skip_line_comment(body, offset)
        if past >= 0:
            offset = past
            continue
        literal, nxt = scan_rust_strings(body, offset)
        if literal is not None:
            offset = nxt
            continue
        ch = body[offset]
        if ch in "([":
            depth += 1
            if ch == "(" and depth == want_depth:
                start = offset
        elif ch in ")]":
            if ch == ")" and depth == want_depth and start is not None:
                line = text_start_line + source_text.count("\n", body_index, body_index + start)
                out.append((body[start + 1: offset], line))
                start = None
            depth -= 1
        offset += 1
    return out


def string_literals(fragment):
    return re.findall(r'"([^"]*)"', fragment)


def scan_rust_strings(text, index):
    """Return (literal, next_index) for a Rust string starting at index, or (None, index)."""
    raw_hash = text.startswith('r#"', index)
    raw_plain = not raw_hash and text.startswith('r"', index)
    if raw_hash:
        end = text.find('"#', index + 3)
        if end < 0:
            return None, index
        return text[index + 3:end], end + 2
    if raw_plain:
        end = text.find('"', index + 2)
        if end < 0:
            return None, index
        return text[index + 2:end], end + 1
    if text[index] != '"':
        return None, index
    offset = index + 1
    while offset < len(text):
        if text[offset] == "\\":
            offset += 2
            continue
        if text[offset] == '"':
            return text[index + 1:offset], offset + 1
        offset += 1
    return None, index


def paren_tuples(text):
    """Return [(payload, char_offset)] for the top-level parenthesised groups in text."""
    out, depth, opened, index = [], 0, None, 0
    while index < len(text):
        past = skip_line_comment(text, index)
        if past >= 0:
            index = past
            continue
        if text[index] == '"':
            index = scan_rust_strings(text, index)[1]
            continue
        if text[index] == "(":
            depth += 1
            if depth == 1:
                opened = index
            index += 1
            continue
        if text[index] == ")":
            depth -= 1
            if depth == 0 and opened is not None:
                out.append((text[opened + 1:index], opened))
                opened = None
            index += 1
            continue
        index += 1
    return out


def rust_string_cells(fragment):
    cursor = 0
    cells = []
    while cursor < len(fragment):
        literal, cursor = scan_rust_strings(fragment, cursor)
        if literal is None:
            cursor += 1
            continue
        cells.append(literal)
    return cells


def arg_default_entries(body, start_line):
    """Yield (root, [(arg, default_literal)], line) for the ARG_DEFAULTS table."""
    for payload, offset in paren_tuples(body):
        bracket = payload.find("&[")
        if bracket < 0:
            continue
        heads = rust_string_cells(payload[:bracket])
        pairs = []
        for inner, _ in paren_tuples(payload[bracket:]):
            cells = rust_string_cells(inner)
            if len(cells) >= 2:
                pairs.append((cells[0], cells[1]))
        if heads and pairs:
            yield heads[0], pairs, start_line + body[:offset].count("\n")



def parse_port_metadata():
    text = load_source(SELECTION_RS)
    line_offset = {}
    dropped = {"ops": 0, "args": 0, "registryTypes": 0, "registryFields": 0}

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

    arg_default_lines = {}
    defaults_body, defaults_line = const_block(
        text, "const ARG_DEFAULTS: &[(&str, &[(&str, &str)])] = &")
    for op, pairs, line in arg_default_entries(defaults_body, defaults_line):
        arg_default_lines[op] = (SELECTION_RS, line)
        for name, literal in pairs:
            if name in arg_specs.get(op, {}):
                arg_specs[op][name]["default"] = literal

    enum_values = {}
    enum_lines = {}
    for payload, line in lines_of("const ENUM_VALUES: &[(&str, &[&str])] = &", 2):
        names = string_literals(payload)
        if names:
            enum_values[names[0]] = names[1:]
            enum_lines[names[0]] = (SELECTION_RS, line)

    enum_deprecation = {}
    enum_depr_lines = {}
    if "const ENUM_VALUE_DEPRECATIONS" in text:
        for payload, line in lines_of("const ENUM_VALUE_DEPRECATIONS: &[(&str, &str, &str)] = &", 2):
            names = string_literals(payload)
            if len(names) >= 3:
                enum_deprecation.setdefault(names[0], {})[names[1]] = (True, names[2])
                enum_depr_lines.setdefault(names[0], (SELECTION_RS, line))
    enum_depr_view = {}
    for ename, vals in enum_values.items():
        if not enum_deprecation:
            break
        per_value = {value: (False, None) for value in vals}
        per_value.update(enum_deprecation.get(ename, {}))
        enum_depr_view[ename] = per_value

    # The /metadata responder publishes isDeprecated/deprecationReason for the four member classes
    # from these registries, so the port half of the deprecation leg is a wire answer here too.
    field_depr = OrderedDict()
    field_depr_lines = {}
    root_field_depr = OrderedDict()
    root_field_depr_lines = {}
    argument_depr = OrderedDict()
    argument_depr_lines = {}
    input_field_depr = OrderedDict()
    input_field_depr_lines = {}
    for cls, marker, arity, sink, lines in (
        ("field", "const FIELD_DEPRECATIONS: &[(&str, &str, &str)] = &", 3, field_depr, field_depr_lines),
        ("rootField", "const ROOT_FIELD_DEPRECATIONS: &[(&str, &str, &str)] = &", 3,
         root_field_depr, root_field_depr_lines),
        ("argument", "const ARGUMENT_DEPRECATIONS: &[(&str, &str, &str, &str)] = &", 4,
         argument_depr, argument_depr_lines),
        ("inputField", "const INPUT_FIELD_DEPRECATIONS: &[(&str, &str, &str)] = &", 3,
         input_field_depr, input_field_depr_lines),
    ):
        if marker.replace(" = &", "") not in text:
            continue
        for payload, line in lines_of(marker, 2):
            names = string_literals(payload)
            if len(names) < arity:
                continue
            owner = sink.setdefault(names[0], OrderedDict())
            if cls == "argument":
                owner = owner.setdefault(names[1], OrderedDict())
                member, reason = names[2], names[3]
                lines.setdefault((names[0], names[1]), (SELECTION_RS, line))
            else:
                member, reason = names[1], names[2]
                lines.setdefault(names[0], (SELECTION_RS, line))
            owner[member] = (True, reason)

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
                if is_meta(fname):
                    dropped["registryFields"] += 1
                    continue
                fields[fname] = {"type": None, "namedType": None}
        if len(blocks) > 1:
            for pair in re.findall(r'"([A-Za-z0-9_]+)"\s*,\s*"([A-Za-z0-9_]+)"', blocks[1]):
                if is_meta(pair[0]) or is_meta(pair[1]):
                    dropped["registryFields"] += 1
                    continue
                children[pair[0]] = pair[1]
                if pair[0] in fields:
                    fields[pair[0]] = {"type": pair[1], "namedType": pair[1]}
        if is_meta(name):
            dropped["registryTypes"] += 1
            continue
        type_registry[name] = {"fields": fields, "children": children}

    # validate_selection consults UNION_REGISTRY, not TYPE_REGISTRY: a union's TYPE_REGISTRY tuple
    # is a placeholder whose member list is empty by construction. Reading only TYPE_REGISTRY makes
    # every validated union read as unvalidated.
    union_registry = {}
    union_registry_lines = {}
    body, start_line = const_block(text, "const UNION_REGISTRY: &[UnionEntry] = &")
    for payload, line in tuples_at_depth(body, 2, start_line, text):
        head = re.match(r'\s*"([A-Za-z0-9_]+)"', payload)
        if not head:
            continue
        members = []
        for group, _offset in split_top_level(payload):
            for member, _o in split_top_level(group):
                names = string_literals(member)
                if names:
                    members.append((names[0], names[1:]))
        union_registry[head.group(1)] = members
        union_registry_lines[head.group(1)] = (SELECTION_RS, line)

    # The leaf rule ("must have a selection of subfields") for a union-typed field is driven by
    # OBJECT_FIELD_TYPES, a table UNION_REGISTRY membership does not cover: a union can be declared
    # with the reference's members and still answer a bare field selection with `errors: null` when
    # no (owner, field, typeText) triple names it.
    object_field_types = []
    object_field_type_lines = {}
    body, start_line = const_block(
        text, "const OBJECT_FIELD_TYPES: &[(&str, &str, &str)] = &")
    for payload, line in tuples_at_depth(body, 2, start_line, text):
        names = string_literals(payload)
        if len(names) >= 3:
            object_field_types.append((names[0], names[1], names[2]))
            object_field_type_lines.setdefault((names[0], names[1]), (SELECTION_RS, line))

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
        cursor = 0
        for arrow in re.finditer(r"=>", region):
            segment = region[cursor: arrow.start()]
            cursor = arrow.end()
            names = re.findall(r'"([A-Za-z][A-Za-z0-9_]*)"', segment)
            if not names:
                continue
            line = start_line + region[: arrow.start()].count("\n")
            kind = None
            if "is_query" in segment:
                head = segment[segment.rindex("if"):segment.rindex("is_query")]
                kind = "Mutation" if "!" in head else "Query"
            for op in names:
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
    dropped_ops = set()
    for op in list(root_fields) + list(root_types) + list(arg_specs) + list(dispatch):
        if is_meta(op):
            dropped_ops.add(op)
            continue
        type_text_port = root_types.get(op) or (root_fields.get(op) or "")
        named = re.sub(r"[\[\]!]", "", type_text_port) or root_fields.get(op) or ""
        kinds = dispatch.get(op, {}).get("kinds") or set()
        if not kinds or kinds == {"ANY"}:
            kinds = {"Query", "Mutation"} if not re.match(r"^(get|find|list|my|check|currentUser|objects|object|field|fields|minimal|command|navigation)", op) \
                else {"Query"}
        declared_args = strip_meta(arg_specs.get(op, OrderedDict()))
        dropped["args"] += len(arg_specs.get(op, {})) - len(declared_args)
        ops[op] = {
            "returnType": type_text_port,
            "returnNamedType": named,
            "args": declared_args,
            "kinds": sorted(kinds),
            "declared": (
                arg_spec_lines.get(op)
                or root_type_lines.get(op)
                or root_field_lines.get(op)
                or dispatch.get(op, {}).get("line")
            ),
        }

    dropped["ops"] = len(dropped_ops)

    return {
        "label": "port/metadata (source)",
        "ops": ops,
        "typeRegistry": type_registry,
        "unionRegistry": union_registry,
        "unionRegistryLines": union_registry_lines,
        "objectFieldTypes": object_field_types,
        "objectFieldTypeLines": object_field_type_lines,
        # is_validated_root consults exactly these two name sets, so the union leg needs them to
        # tell a declared union apart from a union whose declaration is never reached.
        "rootFieldNames": sorted(root_fields),
        "argSpecNames": sorted(arg_specs),
        "rootFieldNamesLines": root_field_lines,
        "argSpecNamesLines": arg_spec_lines,
        "metaExcluded": dropped,
        "registryLines": registry_lines,
        "rootFieldLines": root_field_lines,
        "argSpecLines": arg_spec_lines,
        "argDefaultLines": arg_default_lines,
        "rootTypeLines": root_type_lines,
        "dispatch": {k: v for k, v in dispatch.items()},
        "enumValues": enum_values,
        "enumLines": enum_lines,
        "enumValueDeprecation": enum_depr_view,
        "enumDeprecationLines": enum_depr_lines,
        "fieldDeprecation": field_depr,
        "fieldDeprecationLines": field_depr_lines,
        "rootFieldDeprecation": root_field_depr,
        "rootFieldDeprecationLines": root_field_depr_lines,
        "argumentDeprecation": argument_depr,
        "argumentDeprecationLines": argument_depr_lines,
        "inputFieldDeprecation": input_field_depr,
        "inputFieldDeprecationLines": input_field_depr_lines,
        "inputTypes": input_types,
        "inputLines": input_lines,
        "lines": {
            "ROOT_FIELDS": (SELECTION_RS, text_line(SELECTION_RS, "const ROOT_FIELDS")),
            "ROOT_TYPE_TEXTS": (SELECTION_RS, text_line(SELECTION_RS, "const ROOT_TYPE_TEXTS")),
            "ARG_SPECS": (SELECTION_RS, text_line(SELECTION_RS, "const ARG_SPECS")),
            "ARG_DEFAULTS": (SELECTION_RS, text_line(SELECTION_RS, "const ARG_DEFAULTS")),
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
        "registry": "%s:%s" % (
            rel(SELECTION_RS), text_line(SELECTION_RS, "const TYPE_REGISTRY")),
        "unknown_root": "%s:%s" % (rel(SELECTION_RS), text_line(SELECTION_RS, "const ROOT_FIELDS")),
        "object_field_types": "%s:%s" % (
            rel(SELECTION_RS), text_line(SELECTION_RS, "const OBJECT_FIELD_TYPES")),
        "union_registry": "%s:%s" % (
            rel(SELECTION_RS), text_line(SELECTION_RS, "const UNION_REGISTRY")),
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
        # A case where the port answered no error at all never reaches the envelope builder, so the
        # row belongs to the gate that admitted the document.
        "validator": "%s:%s" % (rel(SELECTION_RS), text_line(SELECTION_RS, "fn validate_selection")),
        "error_codes": "%s:%s" % (
            rel(os.path.join(API_DIR, "errors.rs")),
            text_line(os.path.join(API_DIR, "errors.rs"), "GRAPHQL_VALIDATION_FAILED")),
        "error_locations": "%s:%s" % (
            rel(os.path.join(API_DIR, "errors.rs")),
            text_line(os.path.join(API_DIR, "errors.rs"), 'insert("locations"')),
        "content_type": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "metadata/api.rs")),
            text_line(os.path.join(SERVER_SRC, "metadata/api.rs"), "fn graphql_json_response")),
        # The `error-subCode` family compares a slot the carrier's auth mapper decides per code, so the
        # row cites the arm that holds the rule rather than the generic envelope writer. The arm is
        # the internal fallthrough of `GraphQlError::from_auth_error`; a re-worded arm falls back to
        # the function itself so the anchor never resolves to nothing.
        "sub_code_rule": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "metadata/api.rs")),
            text_line(os.path.join(SERVER_SRC, "metadata/api.rs"), "_ => Self::internal(message),")
            or text_line(os.path.join(SERVER_SRC, "metadata/api.rs"), "pub fn from_auth_error")),
        "status_gate": "%s:%s" % (
            rel(SELECTION_RS), text_line(SELECTION_RS, "fn response_status")),
        "routes": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "routes", "mod.rs")),
            text_line(os.path.join(SERVER_SRC, "routes", "mod.rs"), "pub fn router") or 1),
        "connection_emit": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"),
                      "type {connection_name} {{")),
        "groupby_connection_emit": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"),
                      "type {group_by_connection_name} {{")),
        "core_plural_args": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"),
                      "{plural_camel}(first: Int")),
        "core_singular_args": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"),
                      "{singular_camel}(filter: JSON")),
        "core_groupby_args": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"),
                      "{plural_camel}GroupBy(groupBy:")),
        "core_search_args": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"),
                      "search(searchInput: String!")),
        "core_bulk_args": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"),
                      "updateMany{plural}(filter:")),
        "object_field_loop": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"),
                      "for field in self.fields(")),
        # The one site that writes a `@deprecated` into the core SDL, so every deprecation row on that
        # plane belongs here rather than to the type that declares the member.
        "core_deprecation": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/schema.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/schema.rs"),
                      '@deprecated(reason:')),
        # #280: the reference reads `batch` as the first segment, so the row cites the REST entry that
        # decides which segment is reserved. #280 moved that decision into `batch_prefix`, so the strip
        # arm is the literal; a re-worded arm falls back to the pre-#280 reserved test, then the handler.
        "rest_batch": "%s:%s" % (
            rel(os.path.join(SERVER_SRC, "query/entry/rest.rs")),
            text_line(os.path.join(SERVER_SRC, "query/entry/rest.rs"),
                      'path.first().copied() == Some("batch")')
            or text_line(os.path.join(SERVER_SRC, "query/entry/rest.rs"), 'reserved == "batch"')
            or text_line(os.path.join(SERVER_SRC, "query/entry/rest.rs"), "fn rest_endpoint") or 1),
    })
    unresolved = [name for name in (
        "registry", "unknown_root", "validator", "status_gate", "error_envelope",
        "error_codes", "error_locations", "content_type", "sub_code_rule", "core_sdl")
        if str(ANCHORS.get(name, "")).endswith(":0")]
    if unresolved:
        raise SystemExit(
            "differ anchors unresolved, refusing to cite a missing line: %s" % ", ".join(unresolved))


def error_code_lines():
    build_index()
    if _INDEX.get("codes") is not None:
        return _INDEX["codes"]
    path = os.path.join(API_DIR, "errors.rs")
    codes = {}
    if os.path.exists(path):
        for lineno, line in enumerate(load_source(path).splitlines(), start=1):
            match = re.match(r'pub const ([A-Z_]+): &str = "([A-Z_]+)"', line.strip())
            if match:
                codes.setdefault(match.group(2), "%s:%s" % (rel(path), lineno))
    _INDEX["codes"] = codes
    return codes


def error_field_anchor(field, port_env, plane):
    """Cite the code that chose the port's answer for one error-envelope field.

    `errors.rs` writes every envelope the same way, so its line cannot tell a reader which construction
    site picked the value the row compares; the literal wins when the source carries it. Where the port
    raised no error at all the divergence is the admission, so those rows belong to the validator rather
    than to a writer that never ran.
    """
    if port_env.get("code") is None and not port_env.get("message") \
            and field in ("code", "subCode", "extensionKeys", "userFriendlyMessage", "message",
                          "hasData"):
        return ANCHORS["validator"]
    if field == "http":
        return line_for(None, None, "error-http", plane)
    if field == "code":
        return error_code_lines().get(str(port_env.get("code"))) \
            or line_for(None, None, "error-code", plane)
    if field in ("message", "subCode", "userFriendlyMessage"):
        found = value_line(port_env.get(field))
        if found:
            return found
        if field == "message":
            return line_for(None, message_needle(port_env.get("message") or ""),
                            "error-message", plane)
        if field == "userFriendlyMessage":
            return _INDEX["lit"].get("userFriendlyMessage") \
                or line_for(None, None, "error-userFriendlyMessage", plane)
        return line_for(None, None, "error-subCode", plane)
    if field == "extensionKeys":
        for key in ("subCode", "userFriendlyMessage"):
            if key in (port_env.get("extensionKeys") or []):
                found = value_line(port_env.get(key))
                if found:
                    return found
        return line_for(None, None, "error-extensionKeys", plane)
    if field == "httpExtension":
        return _INDEX["lit"].get("http") or line_for(None, None, "error-httpExtension", plane)
    return line_for(None, None, "error-" + field, plane)


def value_line(value):
    """Find the Rust line that writes a string literal the port answered with.

    The token index only maps identifier-shaped literals, so a message or a reason with spaces has no
    entry there and an error row falls back to `errors.rs`, which formats every envelope identically and
    cannot say which construction site chose the value. Whole-literal matching answers that.
    """
    build_index()
    if not isinstance(value, str) or not value:
        return None
    cache = _INDEX.setdefault("valueLines", {})
    if value in cache:
        return cache[value]
    needle = '"%s"' % value
    hit = None
    for path in INDEX_FILES:
        try:
            source = load_source(path)
        except OSError:
            continue
        for lineno, line in enumerate(source.splitlines(), start=1):
            if needle in line:
                hit = "%s:%s" % (rel(path), lineno)
                break
        if hit:
            break
    cache[value] = hit
    return hit


def core_arg_line(op, arg):
    build_index()
    if arg in GROUP_BY_ARGS or op.endswith("GroupBy"):
        return ANCHORS["core_groupby_args"]
    if arg in SEARCH_ARGS or op == "search":
        return ANCHORS["core_search_args"]
    if arg in BULK_ARGS or re.match(r"^(updateMany|destroyMany)", op):
        return ANCHORS["core_bulk_args"]
    if arg in PLURAL_ARGS:
        return ANCHORS["core_plural_args"]
    return ANCHORS["core_singular_args"]


def core_connection_line(ref_named, fname):
    build_index()
    if not ref_named:
        return None
    if ref_named.endswith("GroupByConnection"):
        return ANCHORS["groupby_connection_emit"]
    if ref_named.endswith("Connection"):
        return ANCHORS["connection_emit"]
    if fname.endswith("Id"):
        return ANCHORS["object_field_loop"]
    return None


def metadata_op_line(port_meta, op):
    for key in ("argSpecLines", "rootFieldLines", "rootTypeLines"):
        found = (port_meta.get(key) or {}).get(op)
        if found:
            return "%s:%s" % (rel(found[0]), found[1])
    arm = (port_meta.get("dispatch") or {}).get(op)
    if arm:
        return "%s:%s" % (rel(arm["line"][0]), arm["line"][1])
    return None


def line_for(entry=None, token=None, kind=None, surface=None):
    """Every row needs a port file:line: prefer the parsed declaration, then an indexed
    occurrence of the op/type/field, then the kind anchor that defines the behaviour."""
    build_index()
    if entry:
        path, lineno = entry
        return "%s:%s" % (rel(path), lineno)
    if kind in ("op-missing", "op-extra") and surface and surface.startswith("core"):
        return ANCHORS["core_sdl"]
    if token:
        hit = _INDEX["lit"].get(token) or _INDEX["ident"].get(token)
        if hit:
            return hit
    if kind and kind.startswith("error-"):
        field = kind.split("-", 1)[1]
        return {"http": ANCHORS["status_gate"], "code": ANCHORS["error_codes"],
                "extensionKeys": ANCHORS["error_envelope"], "subCode": ANCHORS["sub_code_rule"],
                "hasData": ANCHORS["error_envelope"], "message": ANCHORS["error_envelope"],
                "userFriendlyMessage": ANCHORS["error_envelope"],
                "httpExtension": ANCHORS["error_envelope"],
                "hasLocations": ANCHORS["error_locations"],
                "contentType": ANCHORS["content_type"]}.get(field, ANCHORS["error_envelope"])
    if kind in ("op-missing",) and surface and surface.startswith("metadata"):
        return ANCHORS["unknown_root"]
    if kind in ("op-missing", "op-extra", "arg-missing", "arg-extra", "arg-type",
                "arg-required", "arg-default", "arg-order", "type-missing") and surface and surface.startswith("core"):
        return ANCHORS["core_sdl"]
    if kind in ("dto-field-missing", "dto-field-extra") and surface and surface.startswith("core"):
        return ANCHORS["core_sdl"]
    if kind == "dto-field-type" and surface and surface.startswith("core"):
        return ANCHORS["core_relation_shape"]
    if kind and kind.startswith("route-"):
        return ANCHORS["routes"]
    return ANCHORS["error_envelope"] if kind and kind.startswith("error") else ANCHORS["unknown_root"]


def union_verdict(ref_members, port_members, table):
    """Decide one reference UNION against the members the port declares for it.

    `table` names the registry the members were read from; None means neither UNION_REGISTRY nor
    TYPE_REGISTRY names the type. Returns None when every member the reference declares is validated,
    otherwise (kind, port_says).
    """
    if table is None:
        return ("union-absent",
                "neither UNION_REGISTRY nor TYPE_REGISTRY names the union, so a selection under it "
                "cannot be validated (searched rust/crates/server/src: the name appears nowhere)")
    if sorted(port_members) == sorted(ref_members):
        return None
    unvalidated = [m for m in ref_members if m not in port_members]
    return ("union-unvalidated",
            "%s declares %s, so a selection under the union is unvalidated for %s"
            % (table,
               ",".join(port_members) if port_members else "no members at all",
               ",".join(unvalidated) if unvalidated
               else "member(s) the reference does not declare"))


def union_root_verdict(table, member_count, owners, checked_roots, unvalidated_roots):
    """Decide whether a union's member declaration is reachable on each root that serves it.

    `validate_selection` only walks a document whose top-level operation `is_validated_root` accepts,
    and that predicate is membership in ROOT_FIELDS or ARG_SPECS. A union can therefore carry the
    reference's exact members and still validate nothing on one path while validating on another, so
    the row is per root rather than per union: it names the roots that are missing from both tables
    and the ones that make the declaration effective. Returns None when the union is not tabled at all
    (the membership classes own that), when no reference root reaches it, or when every reaching root
    is validated.
    """
    if table is None or not unvalidated_roots:
        return None
    validated = [op for op in checked_roots if op not in unvalidated_roots]
    return ("union-root-unreachable",
            "%s declares %d member(s), but %s reach the owner type(s) %s without a ROOT_FIELDS or "
            "ARG_SPECS entry, so is_validated_root rejects them and the declaration validates nothing "
            "on those paths%s" % (
                table, member_count, ",".join(unvalidated_roots), ",".join(owners),
                "; it is effective on %s" % ",".join(validated) if validated else ""))


def union_leaf_verdict(table, union_name, unpinned):
    """Decide the leaf-rule reachability of one reference UNION.

    The reference rejects a bare selection on a union-typed field with "must have a selection of
    subfields". The port only emits that message when OBJECT_FIELD_TYPES carries an
    (owner, field, typeText) triple naming the union: UNION_REGISTRY membership covers inline
    fragments, not the leaf rule. `unpinned` is the subset of the reference's fields typed with this
    union that the port has no triple for, so an empty list is parity and emits nothing.
    """
    if table is None or not unpinned:
        return None
    return ("union-field-without-leaf-pin",
            "%s declares the union, but OBJECT_FIELD_TYPES has no triple typing %s for %s, so a bare "
            "selection on %s answers errors: null where the reference rejects it and the member "
            "fields stay queryable as plain subfields"
            % (table, union_name, ", ".join(unpinned), ", ".join(unpinned)))


PLURAL_ARGS = {"filter", "orderBy", "limit", "offset", "first", "last", "before", "after",
               "paging", "includeRelations", "manyRelationFieldPaths", "treatInvalidFiltersAsEmpty"}
GROUP_BY_ARGS = {"groupBy", "orderByForRecords", "offsetForRecords", "viewId"}
SEARCH_ARGS = {"searchInput", "includedObjectNameSingulars", "excludedObjectNameSingulars"}
BULK_ARGS = {"data", "where", "ids", "keys", "filterForMutation"}
UNION_PROBE_ROOTS = {
    "PageLayoutWidgetPosition": {"root": 'getPageLayoutWidget(id:"{id}")', "field": "position",
                                 "member": "PageLayoutWidgetGridPosition"},
    "WidgetConfiguration": {"root": 'getPageLayoutWidget(id:"{id}")', "field": "configuration",
                            "member": "BarChartConfiguration"},
    "CommandMenuItemPayload": {"root": "commandMenuItems", "field": "payload",
                               "member": "PathCommandMenuItemPayload"},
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


def ordered_arg_names(args):
    return [name for name in (args or {}) if not is_meta(name)]


def first_order_diff(ref_names, port_names):
    for index in range(min(len(ref_names), len(port_names))):
        if ref_names[index] != port_names[index]:
            return index
    return min(len(ref_names), len(port_names))


# The row kinds the name/order diff emits. The summary keeps counting exactly this set as
# `rowsEmitted` so that figure stays identical to the batch G capture; deprecation rows are a
# separate, additive dimension counted under `deprecationRows`.
ENUM_NAME_ORDER_KINDS = ("enum-absent", "enum-value-missing", "enum-value-extra", "enum-value-order")
ENUM_DEPRECATION_KINDS = ("enum-value-deprecated", "enum-value-deprecation-reason")
# The same additive treatment for the member classes whose `isDeprecated` the bulk and root-args
# queries already fetch: one row per divergent (type, member) pair, never folded into a name-set row.
DEPRECATION_KINDS = ("field-deprecated", "root-field-deprecated", "argument-deprecated",
                     "input-field-deprecated")
DEPRECATION_MARKER_KIND = "deprecation-unmeasurable"
# cls -> (row kind, row surface) for the four member classes the leg scores.
DEPRECATION_CLASSES = OrderedDict((
    ("field", ("field-deprecated", "field")),
    ("rootField", ("root-field-deprecated", "root-field")),
    ("argument", ("argument-deprecated", "argument")),
    ("inputField", ("input-field-deprecated", "input-field")),
))


def enum_deprecation_rows(add, plane, tname, ref_values, ref_depr, port_set, port_depr, line):
    """Emit the additive deprecation rows for one reference ENUM type.

    Each reference value flagged `isDeprecated` gets an `enum-value-deprecated` row and an
    `enum-value-deprecation-reason` row, so a name-set `enum-value-missing` on a value the
    reference hides from the default view stops reading as a live-value gap on its own. The
    name/order rows are produced elsewhere and are untouched by this helper.

    `port_depr` is the port's `{value: (isDeprecated, reason)}` map, or None where the port
    cannot supply deprecation: there every reason row is reference-only evidence. Where the map
    IS available - the `/metadata` leg reads the port's `ENUM_VALUE_DEPRECATIONS` registry, the
    only evidence that plane offers because it serves no introspection, and the core leg
    introspects both sides - a value both sides mark deprecated with the same reason is parity
    and emits nothing, so the rows that survive name a divergence: the port omits the value,
    declares it without deprecation, or gives a different reason.
    """
    emitted = 0
    for value in ref_values:
        info = (ref_depr or {}).get(value)
        if not info or not info[0]:
            continue
        reason = info[1]
        present = value in port_set
        if port_depr is None:
            presence = "declares" if present else "omits"
            port_text = ("port %s %s; the `/metadata` leg has no `ENUM_VALUE_DEPRECATIONS` entry "
                         "for this type (`selection.rs:7796`) so it carries no deprecation to compare"
                         % (presence, value)) if plane == "metadata" else (
                "port %s %s; port-side enum deprecation not captured in this run"
                % (presence, value))
            port_reason = "port side supplies no deprecationReason on this plane"
        else:
            pinfo = port_depr.get(value)
            if present and pinfo and pinfo[0] and (pinfo[1] or None) == (reason or None):
                continue
            if not present:
                port_text = "port omits the deprecated value %s" % value
            elif not pinfo or not pinfo[0]:
                port_text = "port declares %s but does NOT mark it deprecated" % value
            else:
                port_text = "port declares %s deprecated with a different reason" % value
            p_reason = (pinfo[1] if pinfo else None) or "(port gives none)"
            port_reason = p_reason + (
                "" if (pinfo or (None, None))[1] == reason else " [differs from reference]")
        add("%s/enum" % plane, "%s/deprecated:%s" % (tname, value),
            "reference deprecates %s%s" % (value, ": " + reason if reason else ""),
            port_text, line, "enum-value-deprecated")
        add("%s/enum" % plane, "%s/deprecation-reason:%s" % (tname, value),
            reason or "(reference gives no deprecationReason)",
            port_reason, line, "enum-value-deprecation-reason")
        emitted += 2
    return emitted


def deprecation_state(info):
    return (bool(info[0]), info[1]) if info else (False, None)


def deprecation_text(side, info):
    """How one side's answer for a single member reads in a row."""
    deprecated, reason = deprecation_state(info)
    if not deprecated:
        return "%s declares it without deprecation" % side
    return "%s deprecates it%s" % (side, ": " + reason if reason else " with no reason given")


def deprecation_members(ref_depr, port_depr, ref_names, port_names):
    """Yield (member, ref_info, port_info, paired) for the members either side flags as deprecated.

    `paired` is False where one side's schema does not declare the member at all: that half is already a
    `*-missing`/`*-extra` row in the name-set legs, so it stays reference evidence and emits no deprecation
    row here - one gap must not read as two.
    """
    for name in sorted({k for k, v in (ref_depr or {}).items() if v and v[0]} |
                       {k for k, v in (port_depr or {}).items() if v and v[0]}):
        yield (name, (ref_depr or {}).get(name), (port_depr or {}).get(name),
               name in ref_names and name in port_names)


def deprecation_divergence(ref_info, port_info, port_has_column):
    """(divergent, reference text, port text) for a member pair present on both sides.

    Divergence is a difference in `isDeprecated`, or an equal flag whose `deprecationReason` differs, so a
    member both sides deprecated for the same reason emits nothing. Where the port half comes from a table
    with no deprecation column (`port_has_column` False) only a reference flag can diverge, because the
    plane offers no way to read the port's answer.
    """
    ref_dep, ref_reason = deprecation_state(ref_info)
    if not port_has_column:
        if not ref_dep:
            return False, None, None
        return (True, deprecation_text("reference", ref_info),
                "port declares the member in a registry that carries no deprecation column")
    port_dep, port_reason = deprecation_state(port_info)
    if (ref_dep, ref_reason or None) == (port_dep, port_reason or None):
        return False, None, None
    port_text = deprecation_text("port", port_info)
    if ref_dep and port_dep:
        port_text += " [reason differs from reference]"
    return True, deprecation_text("reference", ref_info), port_text


def union_member_field_index(port_meta):
    """Member name -> the fields it declares, for every union in the port's `UNION_REGISTRY`.

    `__type(name: "<member>")` answers an OBJECT whose field list comes from the member's own tuple in
    `UNION_REGISTRY`, not from a `TYPE_REGISTRY` row, so a deprecated field of a union variant is a pair
    the port declares. Without this index the member looks type-absent and the pair lands in the marker
    list even though the responder publishes it, which is how the registry and the generator disagreed
    on `ObjectMetadataCommandMenuItemPayload.objectMetadataItemId` (`rust/parity/deprecation/
    LANE-230-2026-12-04.md` section 7). One rule lives here so the generator and the selftest cannot
    drift apart again.
    """
    index = {}
    for members in (port_meta.get("unionRegistry") or {}).values():
        for member, fields in members:
            index.setdefault(member, set()).update(fields)
    return index


def deprecation_contract_rows(add, plane, ref, port, port_root_names, port_root_args,
                              port_arg_depr, port_has_column, line_of, prior_rows=()):
    """Score the `@deprecated` contract over object fields, root fields, arguments and input fields.

    The enum leg has done this for `ENUM` values since batch K; the reference publishes 51 deprecations
    on `/metadata` and 4 on core `/graphql` across four more member classes (`rust/parity/deprecation/
    reference-live-2026-12-03.json`), and until now a deprecated field, root, argument or input field was
    invisible unless its name also differed. Rows: `field-deprecated`, `root-field-deprecated`,
    `argument-deprecated`, `input-field-deprecated`, one per divergent (type, member) pair.

    `port` is the port's type map, normalised to `fields`/`inputFields` name sets plus, where the plane
    serves introspection, the parallel `fieldDeprecation`/`inputFieldDeprecation` maps. Where it does not
    (`/metadata` refuses `__schema`/`__type`), `port_has_column` is False, the port half is the source
    registry, and one `deprecation-unmeasurable` marker row per class records that the comparison is
    single-sided rather than silently passing.

    A deprecated member only one schema declares is left to the name-set legs - unless the enclosing type
    appears in no row of this run at all (`prior_rows`), in which case the pair is unmeasurable AND
    unfilled, and a marker row says so instead of the gap passing silently.
    """
    stats = OrderedDict((cls, {"referenceDeprecated": 0, "portDeprecated": 0, "scored": 0,
                               "declaredOnOneSideOnly": 0, "rows": 0})
                        for cls in DEPRECATION_CLASSES)
    plane_path = "`/metadata`" if plane == "metadata" else "core `/graphql`"
    uncovered = OrderedDict()

    def emit(cls, case, tname, ref_info, port_info, paired, line):
        kind, surface = DEPRECATION_CLASSES[cls]
        bucket = stats[cls]
        if deprecation_state(ref_info)[0]:
            bucket["referenceDeprecated"] += 1
        if deprecation_state(port_info)[0]:
            bucket["portDeprecated"] += 1
        if not paired:
            bucket["declaredOnOneSideOnly"] += 1
            if tname:
                uncovered.setdefault(tname, []).append(case)
            return
        bucket["scored"] += 1
        divergent, ref_text, port_text = deprecation_divergence(
            ref_info, port_info, port_has_column)
        if not divergent:
            return
        bucket["rows"] += 1
        add("%s/%s" % (plane, surface), case, ref_text, port_text, line, kind)

    for tname, tmeta in sorted(ref["types"].items()):
        type_kind = tmeta.get("kind")
        if tname in ROOT_TYPE_NAMES or type_kind not in ("OBJECT", "INTERFACE", "INPUT_OBJECT"):
            continue
        port_type = port.get(tname) or {}
        if type_kind in ("OBJECT", "INTERFACE"):
            for name, ref_info, port_info, paired in deprecation_members(
                    tmeta.get("fieldDeprecation"),
                    port_type.get("fieldDeprecation") if port_has_column else None,
                    tmeta.get("fields") or {}, port_type.get("fields") or {}):
                emit("field", "%s.%s" % (tname, name), tname, ref_info, port_info, paired,
                     line_of("field", tname, name, None))
        else:
            for name, ref_info, port_info, paired in deprecation_members(
                    tmeta.get("inputFieldDeprecation"),
                    port_type.get("inputFieldDeprecation") if port_has_column else None,
                    tmeta.get("inputFields") or {}, port_type.get("inputFields") or {}):
                emit("inputField", "%s.%s" % (tname, name), tname, ref_info, port_info, paired,
                     line_of("inputField", tname, name, None))
    for root_kind in ROOT_TYPE_NAMES:
        ref_root = (ref.get("roots") or {}).get(root_kind) or {}
        if not ref_root:
            continue
        port_roots = port_root_names(root_kind) or {}
        ref_root_depr = (ref["types"].get(root_kind) or {}).get("fieldDeprecation")
        port_root_depr = (port.get(root_kind) or {}).get("fieldDeprecation") if port_has_column else None
        for name, ref_info, port_info, paired in deprecation_members(
                ref_root_depr, port_root_depr, ref_root, port_roots):
            emit("rootField", "%s.%s" % (root_kind, name), None, ref_info, port_info, paired,
                 line_of("rootField", root_kind, name, None))
        ref_arg_depr = (ref.get("rootArgDeprecation") or {}).get(root_kind) or {}
        for field in sorted(ref_root):
            for arg, ref_info, port_info, paired in deprecation_members(
                    ref_arg_depr.get(field),
                    (port_arg_depr or {}).get(root_kind, {}).get(field) if port_has_column else None,
                    ref_root[field].get("args") or {},
                    (port_root_args(root_kind, field) or {})):
                emit("argument", "%s.%s/arg:%s" % (root_kind, field, arg), None,
                     ref_info, port_info, paired, line_of("argument", root_kind, field, arg))
    markers = 0
    if not port_has_column:
        for cls, label in (("field", "object field"), ("rootField", "root field"),
                           ("argument", "argument"), ("inputField", "input field")):
            if not stats[cls]["referenceDeprecated"]:
                continue
            markers += 1
            add("%s/deprecation" % plane, "port-side-source:%s" % cls,
                "reference %s answers isDeprecated/deprecationReason for %ss" % (plane_path, label),
                "port %s rejects introspection, so the port half of these rows is its source registry, "
                "which has no deprecation column for %ss" % (plane_path, label),
                "%s:%s" % (rel(SELECTION_RS), text_line(SELECTION_RS, "const SCHEMA_FIELD")),
                DEPRECATION_MARKER_KIND,
                note="measurement gap: unmeasurable on the wire; the port's `%s` leg reads TYPE_REGISTRY/"
                     "ROOT_FIELDS/ARG_SPECS/INPUT_TYPES, where only `ENUM_VALUE_DEPRECATIONS` carries a "
                     "deprecation at all" % plane)
    uncovered_rows = 0
    for tname in sorted(uncovered):
        filed = any("%s." % tname in str(r.get("case")) or tname in str(r.get("reference"))
                    or tname in str(r.get("port")) for r in prior_rows
                    if r["kind"] not in DEPRECATION_KINDS
                    and r["kind"] != DEPRECATION_MARKER_KIND)
        if filed:
            continue
        uncovered_rows += 1
        add("%s/deprecation" % plane, "type-absent:%s" % tname,
            "reference %s deprecates %s, members of a type the port's %s surface does not declare" % (
                plane_path, ", ".join(sorted(uncovered[tname])), plane_path),
            "no row in this run names %s, so neither the deprecation pair nor a name-set diff is "
            "measured for it" % tname,
            line_of("field", tname, "", None), DEPRECATION_MARKER_KIND,
            note="measurement gap: unmeasurable, the reference's type %s is absent from the port's `%s` "
                 "surface and unfilled by any other leg" % (tname, plane))
    return {"portSideFromSource": not port_has_column, "classes": stats,
            "markerRows": markers + uncovered_rows,
            "uncoveredTypeRows": uncovered_rows,
            "uncoveredTypes": sorted(uncovered),
            "rowsByKind": OrderedDict(
                (DEPRECATION_CLASSES[cls][0], stats[cls]["rows"])
                for cls in DEPRECATION_CLASSES)}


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
    if kind == "arg-order":
        return "argument-order"
    if kind.startswith("arg-"):
        return "argument-" + kind
    if kind.startswith("error-"):
        return "error-" + kind.split("-", 1)[1]
    if kind.startswith("route-"):
        return "rest-" + kind
    return kind


def group_rows(rows):
    """Collapse rows into groups. Every value a group renders comes from the same
    deterministically chosen representative member, so a re-run over an unchanged tree -
    or the same rows in any order - yields byte-identical ledger text."""
    groups = OrderedDict()
    for row in rows:
        key = (row["surface"], row["kind"], family_of(row), row["portFileLine"],
               (row.get("note") or "").startswith("data-derived"))
        group = groups.get(key)
        if group is None:
            groups[key] = {
                "surface": row["surface"],
                "kind": row["kind"],
                "family": key[2],
                "portFileLine": row["portFileLine"],
                "count": 1,
                "dataDerived": (row.get("note") or "").startswith("data-derived"),
                "members": [row],
            }
            continue
        group["count"] += 1
        group["members"].append(row)
    ledger = []
    for group in groups.values():
        members = sorted(
            group["members"],
            key=lambda r: (str(r["case"]), str(r.get("reference")), str(r.get("port"))),
        )
        representative = members[0]
        distinct_reference = list(OrderedDict.fromkeys(str(r.get("reference")) for r in members))
        distinct_port = list(OrderedDict.fromkeys(str(r.get("port")) for r in members))
        group["examples"] = [r["case"] for r in members[:3]]
        group["example"] = representative["case"]
        group["reference"] = representative.get("reference")
        group["port"] = representative.get("port")
        group["note"] = representative.get("note")
        group["known"] = next((r.get("known") for r in members if r.get("known")), None)
        group["distinctReferenceCount"] = len(distinct_reference)
        group["distinctPortCount"] = len(distinct_port)
        if group["count"] > 1:
            ref_note = " (%d distinct)" % len(distinct_reference) \
                if len(distinct_reference) > 1 else ""
            port_note = " (%d distinct)" % len(distinct_port) \
                if len(distinct_port) > 1 else ""
            group["reference"] = "%s%s" % (str(group["reference"])[:70], ref_note)
            group["port"] = "%s%s" % (str(group["port"])[:70], port_note)
        del group["members"]
        ledger.append(group)
    ledger.sort(key=lambda g: (-g["count"], g["surface"], g["kind"], g["family"],
                               g["portFileLine"], g["example"]))
    return ledger


def port_line_for(entry, fallback=None):
    build_index()
    if entry:
        path, line = entry
        return "%s:%s" % (rel(path), line)
    return fallback or ANCHORS["unknown_root"]


def alias_range(rows):
    lines = sorted(int(r["portFileLine"].rsplit(":", 1)[1]) for r in rows if r["portFileLine"])
    if not lines:
        return "-"
    path = rows[0]["portFileLine"].rsplit(":", 1)[0]
    if len(lines) == 1:
        return "%s:%s" % (path, lines[0])
    return "%s:%s-%s" % (path, lines[0], lines[-1])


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
        "| plane | operations | arguments | argument order | DTO fields | DTO types |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for plane, label in (("metadata", "`/metadata`"), ("core", "core `/graphql`")):
        block = cov.get(plane) or {}

        def cell(key):
            v = block.get(key) or {}
            return "%s/%s (%s%%)" % (v.get("portMatches"), v.get("referenceDeclared"), v.get("pct"))

        lines.append("| %s | %s | %s | %s | %s | %s |" % (
            label, cell("ops"), cell("args"), cell("argOrder"),
            cell("dtoFields"), cell("dtoTypes")))
    order = totals.get("argOrder") or {}
    meta = totals.get("metaFieldsExcluded") or {}
    raw = totals.get("rawCountsBeforeMetaExclusion") or {}
    rest = artifact.get("rest") or {}
    framing = artifact.get("restFraming") or {}
    coercion = artifact.get("graphqlCoercion") or {}
    rows_all = artifact["rows"]
    n_route_extra = sum(1 for r in rows_all if r["kind"] == "route-extra")
    n_route_missing = sum(1 for r in rows_all if r["kind"] == "route-missing")
    n_ref_reached = len(rest.get("referenceReachedExtra") or [])
    n_dispatch = len(rest.get("dispatchCoveredMissing") or [])
    n_dispatch_gap = len(rest.get("dispatchGapMissing") or [])
    dispatch_control_entry = rest.get("dispatchControl") or {}
    dispatch_control_note = (
        "control `%s` agrees (%s)" % (dispatch_control_entry.get("path"),
                                      (dispatch_control_entry.get("detail") or {}).get("refShape"))
        if dispatch_control_entry.get("clears") else
        "control `%s` DIVERGED (%s) so no path was allowed to clear" % (
            dispatch_control_entry.get("path"), dispatch_control_entry.get("axis")))
    dispatch_gap_paths = ", ".join("`%s` (%s)" % (e["path"], e["gapAxis"])
                                   for e in (rest.get("dispatchGapMissing") or [])[:4])
    n_scan_miss = len(rest.get("referenceScanMisses") or [])
    scan_miss_paths = ", ".join("`%s` (%s, http %s)" % (e["path"], e["why"], e["refHttp"])
                                for e in (rest.get("referenceScanMisses") or [])[:4])
    deprecation_blocks = OrderedDict(
        (plane, (cov.get(plane) or {}).get("deprecation"))
        for plane in ("metadata", "core") if (cov.get(plane) or {}).get("deprecation"))
    deprecation_note = ", ".join(
        "`%s` plane: %s, %s reference-deprecated member(s) over the four classes, %d row(s), %d "
        "unmeasurable marker row(s) of which %d name a type no other leg filed%s" % (
            plane,
            ", ".join("%s %d/%d scored (%d row(s))" % (
                cls, entry["scored"], entry["referenceDeprecated"], entry["rows"])
                for cls, entry in (block.get("classes") or {}).items()),
            sum(entry["referenceDeprecated"] for entry in (block.get("classes") or {}).values()),
            sum(entry["rows"] for entry in (block.get("classes") or {}).values()),
            block.get("markerRows", 0), block.get("uncoveredTypeRows", 0),
            "; the port half is its source registry, which carries no deprecation column"
            if block.get("portSideFromSource") else "; both halves introspected")
        for plane, block in deprecation_blocks.items()) or (
        "this artifact carries no deprecation block, so the leg had not run when it was written")
    n_deprecation_rows = sum(1 for r in rows_all if r["kind"] in DEPRECATION_KINDS)
    n_deprecation_markers = sum(1 for r in rows_all
                                if r["kind"] == DEPRECATION_MARKER_KIND)
    lines += [
        "",
        "`arguments` is the per-argument shape match (name, type, required) and `argument order` is the "
        "per-root declaration-order match over root fields declaring two or more arguments — the two are "
        "counted separately on purpose, since a port can declare the reference's argument set in a "
        "different order and score 100%% on the first while a client rendering `__Type.fields.args` sees a "
        "different list. Order rows are emitted as `arg-order` with the root, the plane and the index where "
        "the two lists first diverge: %s." % ", ".join(
            "`%s` %d/%d roots match, %d row%s emitted" % (
                plane, (order.get(plane) or {}).get("declarationOrderMatches", 0),
                (order.get(plane) or {}).get("rootsWithTwoOrMoreArgs", 0),
                (order.get(plane) or {}).get("orderRowsEmitted", 0),
                "" if (order.get(plane) or {}).get("orderRowsEmitted") == 1 else "s")
            for plane in ("metadata", "core"))
        + " The reference leg is introspected with `includeDeprecated: true` on fields and arguments, so a "
        "deprecated reference root stays in scope here; `rust/tools/measure-metadata-arg-order.py` asks for "
        "the default non-deprecated view and reports a smaller denominator for the same comparison.",
        "",
        "Introspection meta fields (`__`-prefixed names) are excluded from every numerator and denominator "
        "on both sides, so no side gains a phantom root or DTO field. This run dropped %d name(s) on the "
        "reference `/metadata` leg, %d on reference core, %d on port core and %d from the port's `/metadata` "
        "source registries. Root fields counted before the exclusion: reference `/metadata` %d (after: %d), "
        "reference core %d (after: %d), port core %d (after: %d); the port's `/metadata` ops are "
        "membership-tested live, not read from a fixed list — every name the reference introspects on any "
        "root plus every op the source registries declare is probed by name against the running port and "
        "kept only if it accepts the field (the plane serves no introspection), so a root the port serves "
        "but the parser missed surfaces and a table entry the port does not actually serve does not. "
        "%d source ops, %d served live after the union probe." % (
            sum((meta.get("referenceMetadata") or {}).values()),
            sum((meta.get("referenceCore") or {}).values()),
            sum((meta.get("portCore") or {}).values()),
            sum((meta.get("portMetadataSource") or {}).values()),
            raw.get("referenceMetadataRootFields", 0),
            sum((totals.get("referenceRoots") or {}).values()),
            raw.get("referenceCoreRootFields", 0),
            sum((totals.get("referenceCoreRoots") or {}).values()),
            raw.get("portCoreRootFields", 0),
            sum((totals.get("portCoreRoots") or {}).values()),
            raw.get("portMetadataOps", 0),
            totals.get("portMetadataOpsServed", 0)),
    ]
    battery = cov.get("errorBattery") or {}
    guard = battery.get("writeGuard") or {}
    enums = enum_coverage_blocks(cov)
    unreadable = [side for side in ("reference", "port")
                  if guard.get("%sBefore" % side) is None
                  or guard.get("%sAfter" % side) is None]
    guard_note = ("" if not unreadable else
                  " This run's guard is UNPROVEN: the count read returned no value on %s, so the battery "
                  "cannot show it persisted nothing - see the `write-guard-unproven` row."
                  % " and ".join("`%s`" % s for s in unreadable))
    lines += [
        "",
        "Enum declarations: %s. Each reference `ENUM` type's value list is compared with the port's, so a "
        "value the port omits, adds, or merely re-orders now becomes a row (`enum-value-missing`, "
        "`enum-value-extra`, `enum-value-order`) instead of staying invisible, and a reference enum the "
        "port does not declare at all is `enum-absent`. On the `/metadata` leg the port's list is its "
        "`ENUM_VALUES` registry, which is the only evidence that plane offers because it serves no "
        "introspection." % ", ".join(
            "`%s` %d/%d compared enums identical (%d row(s))" % (
                plane, (enums.get(plane) or {}).get("valueOrderMatches", 0),
                (enums.get(plane) or {}).get("compared", 0),
                (enums.get(plane) or {}).get("rowsEmitted", 0))
            for plane in ("metadata", "core") if enums.get(plane)),
        "Enum deprecation: each reference `ENUM` value is also introspected for `isDeprecated`/`"
        "deprecationReason`, and a deprecated value is its own row pair (`enum-value-deprecated`, "
        "`enum-value-deprecation-reason`) rather than being folded into the name-set diff - so an "
        "`enum-value-missing` on a value the reference hides from the default (non-deprecated) view no "
        "longer reads as a live-value gap on its own. %s. Both planes now supply a port half: the "
        "`/metadata` leg reads `ENUM_VALUE_DEPRECATIONS` (`&[(&str, &str, &str)]`, "
        "rust/crates/server/src/metadata/api/selection.rs:7796) as a source declaration because the "
        "plane serves no introspection, and the core leg introspects the running port; a value both "
        "sides mark deprecated with the same reason is parity and emits nothing, so the rows that "
        "survive name a divergence (port omits it / declares it live / different reason). Residual: "
        "that registry has no production caller - `enum_values_view`/`enum_value_projection` are "
        "reached only from the `selection.rs` tests, and the `/metadata` responder still projects "
        "`enum_values_of`, so nothing about deprecation is served on the wire yet." % ", ".join(
            "`%s` plane: %d deprecated reference value(s), %d row(s)" % (
                plane, (enums.get(plane) or {}).get("deprecatedReferenceValues", 0),
                (enums.get(plane) or {}).get("deprecationRows", 0))
            for plane in ("metadata", "core") if enums.get(plane)),
        "Deprecation contract beyond ENUM values: the same `isDeprecated`/`deprecationReason` pair is "
        "now scored on the four other member classes, one row per divergent (type, member) pair - "
        "`field-deprecated`, `root-field-deprecated`, `argument-deprecated`, `input-field-deprecated`. "
        "Divergent means the flags differ, or both sides mark it deprecated with different reasons. A "
        "member present on only one side gets no deprecation row here, because a name-set leg files that "
        "gap already; the measured exception is a deprecated member whose enclosing type appears in no "
        "row of the run at all, which would otherwise pass silently, so it gets a "
        "`deprecation-unmeasurable` marker naming the type. %d deprecation row(s) plus %d "
        "`deprecation-unmeasurable` marker row(s) survive this run. %s. The reference "
        "publishes 51 deprecations on `/metadata` and 4 on core `/graphql` (the live capture is "
        "rust/parity/deprecation/reference-live-2026-12-03.json); the single `/metadata` enum value "
        "among them belongs to the enum leg, so these four classes cover the other 50 there. On core all "
        "4 are in scope: `RichText.blocknote` and `RichTextFilterInput.blocknote` exist only on the "
        "reference and the two port input fields carry the reference's reason verbatim, so core emits 0 "
        "deprecation rows and only its 2 type-absent markers." % (
            n_deprecation_rows, n_deprecation_markers, deprecation_note),
        "",
        "REST surface: %d routes parsed from the pinned upstream controllers (%d of them take a "
        "path parameter), %d routes the port registers (%d templated), %d paths probed. Both legs are "
        "behaviour-based, not declaration diffs: a port-only path is re-probed on the reference with "
        "every HTTP method the port registers (a Nest `@Post` controller answers 404 to GET, so GET "
        "alone is not evidence of absence) and drops out as soon as a method reaches a handler; a "
        "reference-declared path is probed live on the port and resolved when a specific handler answers "
        "it. %d `/rest/metadata/*` paths the server builds with `format!` over entities::SPECS (`%s`) — "
        "invisible to a literal `.route(\"...\")` scan — are matched statically and confirmed by the "
        "live probe. Axum `{param}` and Nest `:param` spellings compare as the same segment, so %d "
        "templated pairs count as parity without a probe; a GET probe on a templated path would have to "
        "invent identifiers, so those rows stay declaration-only. Upstream `*` wildcard mounts are not "
        "named paths, so they stay out of the paired diff but are recorded (%d mounts under %s) because "
        "the reference serves any path below them. A verb decorator listing several paths is now read in "
        "full: %d alias path(s) the first-literal reader dropped are back in the reference denominator, "
        "including `/webhooks/cloudflare`, which was previously mis-paired as a port extra. After "
        "resolution %d `route-extra` and %d `route-missing` rows survive as genuine divergence; %d extras "
        "cleared because a reference handler answered the port's own method, and %d paths cleared as "
        "dispatcher/live-served, i.e. instrument artifacts rather than gaps." % (
            (artifact.get("rest") or {}).get("referenceDeclared", 0),
            (artifact.get("rest") or {}).get("referenceTemplated", 0),
            (artifact.get("rest") or {}).get("portDeclared", 0),
            (artifact.get("rest") or {}).get("portTemplated", 0),
            (artifact.get("rest") or {}).get("probed", 0),
            len(rest.get("restMetadataRoutes") or []), rest.get("restMetadataAnchor") or "not resolved",
            len(rest.get("pairedTemplated") or []),
            len(rest.get("referenceWildcardMounts") or []),
            ", ".join("`%s`" % p for p in (rest.get("routeCountTrust") or {}).get(
                "referenceWildcardPrefixes") or ["-"]),
            len((rest.get("routeCountTrust") or {}).get("referenceAliasPathsRecovered") or []),
            n_route_extra, n_route_missing, n_ref_reached, n_dispatch),
        "",
        "How far the route counts can be trusted: the reference denominator is a scan of controller "
        "decorators, and this run recovered %d paths that scan missed by reading only the first decorator "
        "literal plus %d paths (%s) that no decorator declares at all but the reference demonstrably "
        "serves, so a `route-extra` row means \"no upstream controller declares this AND the running "
        "reference cannot route it with any method the port registers\", which is a claim about behaviour. "
        "A `route-missing` row is weaker: %d reference paths already live under the reference's own "
        "wildcard mounts, and both sides' record dispatchers answer unregistered paths, so those rows say "
        "the port's handler refused the probe, not that the route is unreachable. %d path(s) answered with "
        "no body on every method and are counted as inconclusive instead of divergence, because a 204 "
        "preflight and an unroutable HEAD both carry zero bytes and prove nothing either way." % (
            len((rest.get("routeCountTrust") or {}).get("referenceAliasPathsRecovered") or []),
            len(rest.get("referenceServesOutsideControllers") or []),
            ", ".join("`%s`" % p for p in (rest.get("referenceServesOutsideControllers") or [])[:4]) or "-",
            len((rest.get("routeCountTrust") or {}).get(
                "referenceDeclaredUnderItsOwnWildcard") or []),
            len(rest.get("inconclusive") or [])),
        "",
        "REST framing: %d credentialed Origin-bearing comparisons over %d paths and the GET/POST/OPTIONS "
        "methods, %d of which diverge. %s. The leg re-derives the facts a hand capture had recorded: "
        "content-length equals the body byte count on %d/%d reference and %d/%d port bodyful responses, no "
        "response on either side uses transfer-encoding, and the reference's caller-refusal text is matched "
        "as a body comparison; the same cross-check against `%s` scores %s. The fixture controls %s %s, so "
        "%d divergent comparison(s) read as framing claims and %d are filed against the harness instead. "
        "CORS headers were carried "
        "(so a zero-row result is agreement, not an untested leg): %s. Header *order* is not compared "
        "— the two stacks interleave their headers differently and that is not fixable from this side." % (
            framing.get("comparisons", 0), len(framing.get("sampledPaths") or []),
            framing.get("divergentComparisons", 0),
            ", ".join("%s %d" % (k, v) for k, v in (framing.get("causes") or {}).items()) or "no divergence",
            ((framing.get("invariants") or {}).get("reference") or {}).get("lengthMatchesBody", 0),
            ((framing.get("invariants") or {}).get("reference") or {}).get("of", 0),
            ((framing.get("invariants") or {}).get("port") or {}).get("lengthMatchesBody", 0),
            ((framing.get("invariants") or {}).get("port") or {}).get("of", 0),
            FRAMING_HAND_CAPTURE,
            ", ".join("%s %d" % (k, v) for k, v in
                      ((framing.get("handCaptureCrosscheck") or {}).get("counts") or {}).items())
            or "not run",
            ", ".join("%s %s" % (m.upper(), p) for p, m in FRAMING_FIXTURE_CONTROLS),
            ("agree on both sides" if (framing.get("fixtureControl") or {}).get("usable")
             else "DIVERGED (%s)" % "; ".join(
                 "%s %s: %s" % (e["method"].upper(), e["path"], e["axis"])
                 for e in ((framing.get("fixtureControl") or {}).get("legs") or [])
                 if e["axis"] is not None)),
            framing.get("rowsReleased", 0),
            framing.get("rowsVoided", 0),
            "; ".join(
                "%s: reference %s name(s) on %d comparison(s), port %s, %d value divergence(s)"
                % (method, "/".join(str(n) for n in block["referenceHeaders"]),
                   block["comparisons"], "/".join(str(n) for n in block["portHeaders"]),
                   block["valueDivergences"])
                for method, block in sorted((framing.get("corsCoverage") or {}).items())
                if block["comparisons"]) or "no comparison carried CORS headers"),
        "",
        "Variable coercion: %s" % (
            ("this artifact carries no graphqlCoercion block, so the leg had not run when it was "
             "written and the coercion rows below are not covered by it")
            if not coercion else
            "%d cases compared over `%s` (status, error code, subCode, message, data-key presence): "
            "%d diverge. The controls %s %s, so %d row(s) read as coercion claims and %d are filed "
            "against the harness instead. Payload/answer consistency: %s. Against the pre-fix "
            "capture the same cases diverged %s time(s), so the count change is %s"
            % (coercion.get("comparisons", 0), coercion.get("source", "unknown"),
               coercion.get("divergentComparisons", 0),
               ", ".join("`%s`" % n for n in (coercion.get("controlCases") or [])) or "-",
               ("agree on both sides" if (coercion.get("control") or {}).get("usable")
                else "DIVERGED (%s)" % "; ".join(
                    "%s: %s" % (e["name"], e["axis"])
                    for e in ((coercion.get("control") or {}).get("legs") or [])
                    if e["axis"] is not None)),
               coercion.get("rowsReleased", 0), coercion.get("rowsVoided", 0),
               ("all filed answers quote a value their own query sent"
                if not coercion.get("payloadMismatch") else
                "%d leg(s) answered with a number their filed query never sent: %s" % (
                    len(coercion.get("payloadMismatch") or []),
                    ", ".join("`%s` quotes %s over `%s`" % (m["name"], m["quoted"], m["query"])
                              for m in (coercion.get("payloadMismatch") or [])[:3]))),
               coercion.get("baselineDivergentComparisons"),
               ("not measured (no pre-fix capture readable)"
                if coercion.get("baselineDivergentComparisons") is None else
                "%+d" % (coercion.get("divergentComparisons", 0)
                         - coercion.get("baselineDivergentComparisons", 0))))),
        "",
        "Error battery: %d cases executed across both planes, %d differ. Every mutation case is "
        "argument-less, which the tool enforces before it sends anything: a case carrying "
        "arguments aborts the run because an accepted mutation would write rows into the read-only "
        "reference. The battery also snapshots the person count on both sides before and after, so "
        "a write that slipped through would show up as an integrity row (people totalCount %s→%s "
        "on the reference, %s→%s on the port).%s"
        % (battery.get("casesExecuted"), battery.get("casesWithAnyDifference"),
           guard.get("referenceBefore"), guard.get("referenceAfter"),
           guard.get("portBefore"), guard.get("portAfter"), guard_note),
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
    rows = artifact["rows"]

    def matching(prefix, kind=None, surface=None):
        return [r for r in rows if r["case"].startswith(prefix)
                and (kind is None or r["kind"] == kind)
                and (surface is None or r["surface"] == surface)]

    alias_rows = [r for r in rows if (r.get("known") or "").startswith("one of the flat")]
    chart_rows = matching("chart-data")
    route_rows = [r for r in rows if r["kind"] == "route-extra"]
    union_rows = [r for r in rows if r["kind"].startswith("union-")]
    union_by_kind = OrderedDict(
        (k, sum(1 for r in union_rows if r["kind"] == k))
        for k in sorted({r["kind"] for r in union_rows})
    )
    union_case_rows = [r for r in rows
                       if r["case"].startswith("union-") and not r["kind"].startswith("union-")]
    name_probe = ((cov.get("errorBattery") or {}).get("unionNameConditions") or {})
    port_named = sorted(u for u, v in name_probe.items() if v.get("portUnknownTypeName"))
    ref_named = sorted(u for u, v in name_probe.items() if v.get("referenceUnknownTypeName"))
    union_detail = "; ".join(
        "`%s` — **%s**: %s (anchor `%s`)" % (
            r["case"].split(":", 1)[1], r["kind"], r.get("port") or "-",
            r.get("portFileLine") or "not anchored")
        for r in sorted(union_rows, key=lambda r: r["case"])
    ) or (
        "none — every reference UNION has its members declared in UNION_REGISTRY, its root reachable by "
        "`is_validated_root`, and its union-typed fields pinned in OBJECT_FIELD_TYPES"
    )
    union_closing = (
        "By class: %s. The union probes raised %d further row(s) of their own under the `error-*` kinds "
        "(the error-envelope family, not counted above). On the live `__typename`-under-union probe, "
        "which ran for %d reference UNION(s), the port reports the union-name unknown-type condition on "
        "%s and the reference on %s. A `commandMenuItems` list-vs-connection difference stays an envelope "
        "row of its own, not a union row."
        % (", ".join("`%s` %d" % (k, n) for k, n in union_by_kind.items()) if union_by_kind
           else "no rows in any class",
           len(union_case_rows), len(name_probe),
           ", ".join("`%s`" % n for n in port_named) if port_named else "none",
           ", ".join("`%s`" % n for n in ref_named) if ref_named else "none")
    )
    lines += [
        "",
        "Known rows carried from earlier lanes, now measured:",
        "",
        "- **flat preference aliases** (%d rows): %s are served on the port's `User` where the reference "
        "serves them on `workspaceMember`; emitted at `%s`. The front-end still reads the flat "
        "shape, so they are admitted rather than deleted."
        % (len(alias_rows), ", ".join("`%s`" % r["case"].split(".", 1)[1] for r in alias_rows),
           alias_range(alias_rows)),
        "- **chart-data error envelope** (%d rows): the HTTP status matches on both planes, so the earlier "
        "\"400 vs 200\" row is measured differently now — the port answers %s where the reference answers "
        "%s, and returns a payload where the reference returns none."
        % (len(chart_rows),
           ", ".join(sorted({str(r["port"]) for r in chart_rows if r["kind"] == "error-code"}) or ["-"]),
           ", ".join(sorted({str(r["reference"]) for r in chart_rows if r["kind"] == "error-code"}) or ["-"])),
        "- **port-only REST routes** (%d rows): %s have no upstream controller and stay un-routed by the "
        "reference for every method the port registers (`cannot route` on each), anchored per row at its "
        "own registration. The extra-route leg now probes with the port's own methods, so the %d path(s) "
        "previously claimed as extras did resolve to a live reference handler (e.g. a POST-only webhook "
        "controller that 404s to GET) and are no longer emitted."
        % (len(matching("extra-route:", "route-extra")),
           ", ".join("`%s`" % r["case"].split(":", 1)[1] for r in route_rows[:6])
           + (" (+%d more)" % (len(route_rows) - 6) if len(route_rows) > 6 else ""),
           n_ref_reached),
        "- **route-missing resolved by the port's own behaviour** (%d rows): the reference declares these "
        "paths and the port serves them, but a literal `.route(\"...\")` scan missed them because they are "
        "built at run time — %d via the `/rest/metadata` dispatcher (`%s`, format!-registered over "
        "entities::SPECS) and the rest by a live handler answering the probe. A path clears only when its "
        "answer matches the reference's on status (exact for an error pair, 2xx-class for a success pair) "
        "and on the top-level envelope keys visible in the probed head, and only while the neutral sibling "
        "control agrees: %s. Presence of a port answer alone proves nothing, because the `/rest/{*path}` "
        "record dispatcher answers any path."
        % (n_dispatch, len(rest.get("restMetadataRoutes") or []),
           rest.get("restMetadataAnchor") or "not resolved", dispatch_control_note),
        "- **dispatch answers that did not clear** (%d rows): %s. These paths are back in the `route-missing` "
        "count: the port's handler ran, but its status or envelope is not the reference's, which is the "
        "signature of the record dispatcher swallowing a path the reference declares as its own route "
        "(#251 for the last-segment identifier rule). %s"
        % (n_dispatch_gap, dispatch_gap_paths or "none on this run",
           "A diverging control also lands here, since the fixture cannot prove agreement either way."),
        "- **reference paths the reference refuses** (%d rows): %s. A harvested decorator whose live "
        "answer is the framework's cannot-route or the SPA shell cannot support a `route-missing` claim "
        "about the port, so the row is filed against the collector at `%s` as a measurement gap instead. "
        "This is the shape the #253 phantom took: the scan filed `/file` while the reference answered "
        "`Cannot GET /file`."
        % (n_scan_miss, scan_miss_paths or "none on this run",
           rest.get("referenceScanAnchor") or "not resolved"),
        "- **union fidelity classes** (%d rows): %s. The leg reads `UNION_REGISTRY` before "
        "`TYPE_REGISTRY` — `validate_selection` consults the former via `union_members`, while a union's "
        "`TYPE_REGISTRY` tuple carries an empty member list by construction, so consulting it alone "
        "reported unions whose selections ARE validated as unvalidated. Four classes are kept separate: "
        "`union-unvalidated` (declared members differ from the reference's `possibleTypes`, so the row "
        "names the members actually declared and the ones left unvalidated), `union-absent` (neither table "
        "names the type), `union-root-unreachable` (members are declared but no `ROOT_FIELDS`/`ARG_SPECS` "
        "row makes the root eligible for `is_validated_root`, so the declaration validates nothing), and "
        "`union-field-without-leaf-pin` (the union is declared and reachable but no `OBJECT_FIELD_TYPES` "
        "triple covers its field, so a bare selection answers `errors: null` instead of the reference's "
        "\"must have a selection of subfields\"). %s"
        % (len(union_rows), union_detail, union_closing),
    ]
    order_rows = [r for r in rows if r["kind"] == "arg-order"]
    if order_rows:
        for plane, label in (("metadata/", "`/metadata` "), ("core/", "core `/graphql` ")):
            plane_rows = sorted(
                (r for r in order_rows if r["surface"].startswith(plane)),
                key=lambda r: r["case"],
            )
            if not plane_rows:
                continue
            named = [r["case"].split("/")[0] for r in plane_rows]
            lines.append(
                "- **%sargument declaration order** (%d rows): %s%s declare the reference's argument set "
                "in a different order, so the set comparison used to pass them. Each row names the index "
                "where the two lists first diverge, and the divergence is open work in the port's own "
                "declaration, not a measurement artifact."
                % (label, len(plane_rows), ", ".join("`%s`" % name for name in named[:10]),
                   " (+%d more)" % (len(named) - 10) if len(named) > 10 else ""))
    typename_rows = [r for r in rows if r["case"].startswith("typename-alongside-root-field")]
    if typename_rows:
        tn_meta = [r for r in typename_rows if r["surface"] == "metadata/error"]
        tn_core = [r for r in typename_rows if r["surface"] == "core/error"]
        tn_answer = next((str(r["port"])[:80] for r in tn_meta if r["kind"] == "error-message"), "")
        lines.append(
            "- **`__typename` counted as a root field** (%d rows): on `/metadata` the reference validates "
            "`query{ __typename objects(paging:{first:1}){…} }` and answers data while the port answers %s "
            "— `rust/crates/server/src/metadata/api/graphql.rs:196` counts the meta field as a root field, "
            "where graphql-js excludes it from the count (%d rows). On core `/graphql` both sides reject the "
            "same document with the same message, so only the envelope differs (%d rows: %s)." % (
                len(typename_rows), "`%s`" % tn_answer if tn_answer else "an error", len(tn_meta),
                len(tn_core), ", ".join("`%s`" % r["case"].rsplit("/", 1)[1] for r in tn_core) or "-"))
    lines.append("")
    return "\n".join(lines) + "\n"


def ledger_only():
    path = os.path.join(OUT_DIR, "api-surface-diff-%s.json" % RUN_DATE)
    artifact = json.load(open(path))
    ledger = group_rows(artifact["rows"])
    artifact["totals"]["groups"] = len(ledger)
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(artifact, handle, indent=1, sort_keys=True)
        handle.write("\n")
    out = os.path.join(OUT_DIR, "api-surface-diff-%s-ledger.md" % RUN_DATE)
    with open(out, "w", encoding="utf-8") as handle:
        handle.write(render_ledger(artifact, ledger))
    log("ledger: %s (%d groups)" % (out, len(ledger)))
    sync_ui_parity(out)
    return 0


def determinism_check():
    """Re-render a stored artifact under shuffled row order. Any difference means a group renders
    from the order rows happened to arrive in rather than from the rows themselves."""
    import random

    path = None
    for arg in sys.argv[1:]:
        if arg.endswith(".json"):
            path = arg
    if path is None:
        path = os.path.join(OUT_DIR, "api-surface-diff-%s.json" % RUN_DATE)
    artifact = json.load(open(path))
    rows = artifact["rows"]

    def render(ordered_rows):
        ledger = group_rows(ordered_rows)
        probe = dict(artifact)
        probe["totals"] = dict(artifact["totals"])
        probe["totals"]["groups"] = len(ledger)
        return render_ledger(probe, ledger), json.dumps(ledger, sort_keys=True)

    base_md, base_json = render(rows)
    permutations = [list(reversed(rows))]
    for seed in range(8):
        shuffled = list(rows)
        random.Random(seed).shuffle(shuffled)
        permutations.append(shuffled)
    for index, shuffled in enumerate(permutations):
        md, ledger_json = render(shuffled)
        if md != base_md or ledger_json != base_json:
            log("permutation %d produced a different ledger" % index)
            diff = [i for i, (a, b) in enumerate(zip(base_md.split("\n"), md.split("\n"))) if a != b]
            for line in diff[:10]:
                log("  line %d\n    base: %s\n    perm: %s"
                    % (line, base_md.split("\n")[line][:160], md.split("\n")[line][:160]))
            return 1
    log("determinism: %d permutations of %d rows produced byte-identical ledger text and group json"
        % (len(permutations), len(rows)))
    return 0


def route_selftest():
    """Server-free check of the REST-leg route collector.

    normalize_route must collapse every param spelling (curly, colon, bare star) to the {}
    placeholder; collect_port_routes must KEEP the wildcard catch-all, attribute it to the nest it
    is served under, and STOP at the first #[cfg(test)] so framing-test routers are not counted as
    declared surface. On the pre-change collector (wildcards skipped, bare * unmapped, cfg(test)
    included) the catch-all, bare-star and leak assertions below fail, so this test can move."""
    failures = []

    def check(name, got, want):
        if got != want:
            failures.append("%s: got %r want %r" % (name, got, want))

    check("curly-star", normalize_route("/rest/{*path}"), "/rest/{}")
    check("curly", normalize_route("/file/{id}/{name}"), "/file/{}/{}")
    check("colon", normalize_route("/auth/saml/login/:idp"), "/auth/saml/login/{}")
    check("bare-star", normalize_route("/rest/metadata/*"), "/rest/metadata/{}")
    check("literal-unchanged", normalize_route("/healthz"), "/healthz")

    port_routes = collect_port_routes()
    check("no-raw-star-keys", sorted(k for k in port_routes if "*" in k), [])
    catch = list(CATCH_ALL_ROUTES)
    if not catch:
        failures.append("catch-all not harvested: CATCH_ALL_ROUTES is empty "
                        "(the collector is dropping wildcard routes again)")
    if not any("*" in entry.get("declared", "") for entry in catch):
        failures.append("harvested catch-all carries no wildcard declaration: %r"
                        % sorted(e.get("declared") for e in catch))
    for entry in catch:
        if "*" in entry["path"]:
            failures.append("catch-all key not normalized to a placeholder: %r" % entry)
        if ":" not in (entry.get("line") or ""):
            failures.append("catch-all missing a file:line anchor: %r" % entry)

    mounts = catch_all_mounts(catch)
    if catch and not mounts:
        failures.append("catch-all harvested but no nest mount resolved")
    if "/rest" not in mounts:
        failures.append("expected the rest catch-all to resolve under /rest, got %r"
                        % sorted(mounts))
    if under_catch_all("/rest/metadata/objects", mounts) != "/rest":
        failures.append("a /rest alias path was not matched to the /rest catch-all mount")
    if under_catch_all("/auth/sign-up", mounts) is not None:
        failures.append("a non-catch-all path was wrongly matched under a catch-all mount")

    # cfg(test) regions must not leak into the declared port surface. The five framing
    # test files are entirely inside #[cfg(test)]; their .route() strings are not surface the
    # server mounts, so they must be absent from portDeclared and counted as excluded.
    if not TEST_REGION_EXCLUDED:
        failures.append("no test-region routes excluded (the cfg(test) cut is not active)")
    leaked = sorted(k for k in ("/nope", "/people", "/rest/", "/shell", "/metadata/nope",
                                "/graphql/nope", "/rest/people", "/rest/companies")
                    if k in port_routes)
    if leaked:
        failures.append("cfg(test)-only paths leaked into portDeclared: %r" % leaked)
    framing = ("json_framing.rs", "server_signature.rs", "cors.rs", "json_charset.rs", "json_etag.rs")
    framing_lines = sorted({v["line"] for v in port_routes.values()
                            if any(v["line"].startswith("rust/crates/server/src/routes/%s:" % f)
                                   for f in framing)})
    if framing_lines:
        failures.append("a framing-test file still contributes a declared route: %r" % framing_lines)

    # The reference interpolates more than ApiPath into a decorator, and a bare reference is a whole
    # base only when the argument IS that reference (#253).
    enums = upstream_api_paths()
    if not enums:
        failures.append("no reference enum members loaded, so the #253 template rules cannot be checked")
    check("enum-qualified-api-path", enums.get("ApiPath.File"), "file")
    check("enum-qualified-second-file", enums.get("FileFolder.RecordExport"), "record-export")
    check("enum-api-path-keeps-bare-spelling", enums.get("AdminPanel"), enums.get("ApiPath.AdminPanel"))
    check("enum-ambiguous-bare-withdrawn", enums.get("ACTIVE"), None)
    check("enum-ambiguous-qualified-kept", enums.get("CalendarChannelSyncStatus.ACTIVE"), "ACTIVE")
    check("two-enum-template-not-truncated",
          decorator_paths("`" + "${ApiPath.File}/${FileFolder.RecordExport}/:id`" + "`", enums),
          ["file/record-export/:id"])
    check("lone-reference-still-resolves", decorator_paths("`" + "${ApiPath.File}" + "`", enums), ["file"])
    REF_SCAN_UNRESOLVED.clear()
    check("unresolvable-template-contributes-nothing",
          decorator_paths("`" + "${ApiPath.File}/${Nope.NotAThing}/:id`" + "`", enums, where="probe.ts"), [])
    check("unresolvable-verb-path-recorded",
          [(e["file"], e["kind"]) for e in REF_SCAN_UNRESOLVED], [("probe.ts", "verb-path")])
    REF_SCAN_UNRESOLVED.clear()
    check("unresolvable-base-contributes-nothing",
          decorator_bases("`" + "${ApiPath.File}/${Nope.NotAThing}" + "`", enums, where="probe.ts"), [])
    check("unresolvable-controller-base-recorded",
          [(e["file"], e["kind"]) for e in REF_SCAN_UNRESOLVED], [("probe.ts", "controller-base")])
    for source_name in sorted({e["file"] for e in REF_SCAN_UNRESOLVED} - {"probe.ts"}):
        failures.append("a real decorator stopped resolving after #253: %s" % source_name)

    ref_routes = collect_reference_routes()
    if not ref_routes:
        failures.append("no reference routes harvested (UPSTREAM_SRC missing?), so the #253 "
                        "phantom-base regression cannot be seen")
    else:
        check("phantom-base-absent", "/file" in ref_routes, False)
        record = ref_routes.get("/file/record-export/{}")
        check("record-export-harvested", bool(record), True)
        if record:
            check("record-export-file", record["file"],
                  "src/engine/core-modules/file/controllers/file.controller.ts")
            check("record-export-methods", sorted(record["methods"]), ["get"])
            check("record-export-declared", record["declared"], "/file/record-export/:id")
        check("reference-decorators-all-resolved", REF_SCAN_UNRESOLVED, [])

        # #253 generalised beyond /file: a controller base joins the reference set only because a verb
        # decorator registers the base itself, so every handler-less base must stay outside it. The
        # denominator is asserted first because a scan that harvested no base at all would otherwise
        # satisfy the exclusion without measuring anything.
        base_paths = set()
        root_handler_bases = set()
        for controller_file in sorted(glob.glob(os.path.join(UPSTREAM_SRC, "**/*.controller.ts"),
                                                recursive=True)):
            controller = _CONTROLLER_DEC_RE.search(load_source(controller_file))
            if not controller:
                continue
            source_text = load_source(controller_file)
            for base in decorator_bases(controller.group(1), enums):
                norm = normalize_route("/" + base.strip("/"))
                if norm in ("/", ""):
                    continue
                base_paths.add(norm)
                if _EMPTY_ARG_VERB_DEC_RE.search(source_text):
                    root_handler_bases.add(norm)
        check("controller-bases-are-harvested-from-the-tree", len(base_paths) >= 20, True)
        check("handler-less-bases-exist-to-be-excluded", bool(base_paths - root_handler_bases), True)
        check("every-harvested-base-registers-the-base-itself",
              sorted((base_paths & set(ref_routes)) - root_handler_bases), [])
        check("no-handler-less-controller-base-is-harvested",
              sorted((base_paths - root_handler_bases) & set(ref_routes)), [])

    # A harvested route the running reference refuses is the collector's problem, not the port's.
    phantom = reference_handler_for(
        404, '{"message":"Cannot GET /file","error":"Not Found","statusCode":404}')
    check("scan-miss-sees-a-framework-refusal", phantom, (False, "cannot-route"))
    genuine = reference_handler_for(404, '{"message":"Export not found."}')
    check("control-real-handler-404-is-not-a-scan-miss", genuine, (True, "handler http 404"))
    shell = reference_handler_for(200, "<!DOCTYPE html><html><body><div id=root></body></html>")
    check("scan-miss-sees-the-spa-shell", shell, (False, "spa-shell"))
    if not re.fullmatch(r"rust/tools/api-surface-diff\.py:\d+", REF_SCAN_ANCHOR):
        failures.append("the scan-miss anchor is not a self-resolved differ file:line: %r" % REF_SCAN_ANCHOR)
    else:
        anchor_line = int(REF_SCAN_ANCHOR.rsplit(":", 1)[1])
        anchor_source = load_source(os.path.join(
            os.path.dirname(os.path.abspath(__file__)), "api-surface-diff.py")).splitlines()
        if "def collect_reference_routes" not in anchor_source[anchor_line - 1]:
            failures.append("the scan-miss anchor points at %r, not at the collector"
                            % anchor_source[anchor_line - 1][:48])
    source = open(os.path.join(os.path.dirname(os.path.abspath(__file__)),
                               "api-surface-diff.py"), encoding="utf-8").read()
    leg_start = re.search(r"^def run_rest_surface\(", source, re.M)
    if not leg_start:
        failures.append("the REST leg definition was not found, so its scan check cannot be pinned")
        leg_body = ""
    else:
        leg_body = source[leg_start.start():].split("\ndef ", 1)[0]
    for fragment in ('if not ref_ok and ref_why in ("cannot-route", "spa-shell"):',
                     '"reference-scan-miss:%s" % path', "reference_scan_misses.append(",
                     'note="measurement gap: the reference\'s own answer contradicts the harvested route"'):
        if fragment not in leg_body:
            failures.append("the reference-side scan check is not wired into the REST leg: missing %r"
                            % fragment)
    ledger_body = source.split("def render_ledger")[1].split("\ndef ", 1)[0]
    if leg_body.count('summary["referenceScanMisses"]') != 1:
        failures.append("the REST leg files referenceScanMisses %d time(s) instead of once"
                        % leg_body.count('summary["referenceScanMisses"]'))
    if ledger_body.count('"referenceScanMisses"') < 1:
        failures.append("referenceScanMisses is written but the ledger never reads it back")
    if ledger_body.count("referenceScanAnchor") < 1:
        failures.append("the ledger bullet never names the collector the row is filed against")
    if "the reference refuses" not in ledger_body:
        failures.append("a scan miss has no ledger bullet, so the row would sit in the artifact unseen")

    for line in failures:
        log("FAIL %s" % line)
    if failures:
        log("route-selftest: %d check(s) failed" % len(failures))
        return 1
    return 0


FIDELITY_PROBE_FILE = "differ-fidelity-probe-2026-12-03.json"
FIDELITY_DISPATCH_FIXTURE = "differ-fidelity-dispatch-fixture.rs"


def fidelity_selftest():
    """Server-free proof that the three REST/GraphQL-root blind spots changed decision, not just wording.

    Every assertion is a real call into the code the differ runs (collect_port_routes,
    rest_metadata_routes, port_specific_handler, reference_handler_for, probe_port_metadata_ops)
    against a live two-sided body capture in differ-fidelity-probe-2026-12-03.json. For each blind
    spot the OLD decision emitted a row and the NEW decision resolves it (or keeps the row with
    method-accurate evidence). On the pre-change instrument the old-flag assertions below are the
    ones that fail, so this test can move."""
    failures = []
    probe_path = os.path.join(OUT_DIR, FIDELITY_PROBE_FILE)
    if not os.path.exists(probe_path):
        log("FAIL fidelity selftest: missing live capture %s" % rel(probe_path))
        return 1
    cases = {c["label"]: c for c in json.load(open(probe_path))["cases"]}

    # ---- blind spot 1: a dispatcher route built with format! is invisible to a literal scan ----
    # The synthetic router reproduces the exact rest_metadata/mod.rs pattern; feeding its text
    # through the SAME regex the live scan uses shows the entity paths never appear.
    fixture_path = os.path.join(OUT_DIR, FIDELITY_DISPATCH_FIXTURE)
    if not os.path.exists(fixture_path):
        failures.append("missing synthetic dispatcher fixture %s" % rel(fixture_path))
    else:
        seen = {normalize_route(p) for p, _ in _PORT_ROUTE_RE.findall(load_source(fixture_path))}
        for hidden in ("/widget/gizmos", "/widget/sprockets"):
            if hidden in seen:
                failures.append("literal scan unexpectedly sees dispatcher path %s" % hidden)
        if "/widget/{}" not in seen:
            failures.append("the fixture's one literal catch-all should be visible to the scan, got %r"
                            % sorted(seen))

    # ... and the same is true on the real repo: the /rest/metadata family is not in portDeclared.
    port_routes = collect_port_routes()
    if "/rest/metadata/views" in port_routes:
        failures.append("the literal collector now sees /rest/metadata/views — the artifact premise is "
                        "no longer demonstrable, the selftest must move with the scanner")
    meta_routes, meta_anchor = rest_metadata_routes()
    if not meta_routes:
        failures.append("rest_metadata_routes resolved nothing (the dispatcher is unaccounted for)")
    for need in ("/rest/metadata/views", "/rest/metadata/views/{}", "/rest/apiKeys",
                 "/rest/webhooks/{}", "/rest/metadata/objects"):
        if need not in meta_routes:
            failures.append("dispatcher path %s missing from resolved rest_metadata routes" % need)
    if not (meta_anchor or "").count(":") >= 1:
        failures.append("rest_metadata_routes has no file:line anchor: %r" % meta_anchor)

    # The new resolution is behavioural, so it must tell a served handler from the two fakes.
    for label in ("metadata-views", "metadata-objects", "rest-apikeys-dual"):
        c = cases[label]
        served, _ = port_specific_handler(c["http"], c["body"])
        if not served:
            failures.append("%s (http %s) not classified as a served port handler" % (label, c["http"]))
    c = cases["metadata-views-id"]
    served, why = port_specific_handler(c["http"], c["body"])
    if not served or "cannot-route" in why:
        failures.append("metadata item 404 must count as a real handler, not a missing route: %s" % why)
    for label in ("rest-ai-todo", "rest-fake-catchall"):
        c = cases[label]
        if port_specific_handler(c["http"], c["body"])[0]:
            failures.append("%s (record catch-all) wrongly classified as served" % label)
    if port_specific_handler(cases["app-reg-claim"]["http"], cases["app-reg-claim"]["body"])[0]:
        failures.append("the SPA shell was classified as a served API handler")
    if not _is_cannot_route(cases["signup-GET-old"]["http"], cases["signup-GET-old"]["body"]):
        failures.append("generic cannot-route body not recognised, so real gaps would be mislabelled served")

    # ---- blind spot 2: an extra route probed with GET only misses a POST-only controller ----
    cf = cases["cloudflare-GET-old"]
    if reference_handler_for(cf["http"], cf["body"])[0]:
        failures.append("cloudflare GET is a cannot-route; the fixture no longer exercises the GET-only gap")
    # The reference declares this path with POST only, which is the whole blind spot: a leg that
    # probes GET reads a genuine controller as absence. Once the alias decorator was read in full the
    # declaration side agrees with the live probe, so assert both halves instead of the old premise
    # that the path be absent from the controllers.
    cf_entry = collect_reference_routes().get("/webhooks/cloudflare")
    if cf_entry is None:
        failures.append("/webhooks/cloudflare is not reference-declared, so this case can no longer "
                        "show a POST-only controller that a GET probe reads as absence")
    elif cf_entry["methods"] != {"post"}:
        failures.append("/webhooks/cloudflare is declared for %r, not POST-only, so the GET-only gap "
                        "is no longer what this fixture measures" % (sorted(cf_entry["methods"]),))
    post_case = cases["cloudflare-POST-new"]
    reached, why = reference_handler_for(post_case["http"], post_case["body"])
    if not reached:
        failures.append("cloudflare POST (http %s) reached no reference handler: the method-aware probe "
                        "is not firing (%s)" % (post_case["http"], why))
    # A genuine port-only route must STAY a row, with evidence naming the method actually tried.
    su = cases["signup-POST-new"]
    if reference_handler_for(su["http"], su["body"])[0]:
        failures.append("sign-up POST resolved, but the reference truly has no REST sign-up controller")
    if 'Cannot POST /auth/sign-up' not in su["body"]:
        failures.append("sign-up evidence does not name the POST probe, so the row is still GET-based")
    # The trap this leg created for itself: bodyless answers prove nothing. The reference's CORS layer
    # 204s on EVERY path and an unroutable HEAD 404s with no bytes, so accepting either would resolve
    # rows (including /auth/sign-up) that the instrument never measured.
    for label in ("cloudflare-OPTIONS-bodyless", "cloudflare-HEAD-bodyless",
                  "signup-OPTIONS-bodyless", "madeup-OPTIONS-bodyless"):
        c = cases[label]
        ok, why = reference_handler_for(c["http"], c["body"])
        if ok or why != "bodyless-no-evidence":
            failures.append("%s (http %s, empty body) classified as %s instead of bodyless-no-evidence"
                            % (label, c["http"], why))
    if port_specific_handler(cases["cloudflare-HEAD-bodyless"]["http"],
                            cases["cloudflare-HEAD-bodyless"]["body"])[0]:
        failures.append("a bodyless 404 HEAD was classified as a served port handler")
    # A real cannot-route that DOES carry a body stays distinguishable from the bodyless 204.
    mk = cases["madeup-POST-new"]
    if reference_handler_for(mk["http"], mk["body"])[0] or not _is_cannot_route(mk["http"], mk["body"]):
        failures.append("a genuine cannot-route POST 404 stopped being recognised as such")

    # ---- blind spot 3: metadata root membership from a fixed source list, not a live union ----
    src = OrderedDict([("objects", {}), ("fields", {})])          # what the source registries declare
    ref_names = {"objects", "fields", "serverlessFunctions"}      # reference introspects one more
    served_live = {"objects", "fields", "serverlessFunctions"}    # the port serves all three
    old_membership = {op for op in src if op in served_live}     # iterate ONLY the source table
    if "serverlessFunctions" in old_membership:
        failures.append("old source-bounded membership already saw the live-only root, fixture is inert")
    real_post = globals()["post"]

    def scripted(url, token, host, query, variables=None):
        name = (query.split("{", 1)[1] if "{" in query else "").split()[0]
        if name in served_live:
            return 200, {"data": {name: {"__typename": "X"}}}
        return 200, {"errors": [{"message": 'Cannot query field "%s" on type "Query".' % name}]}

    globals()["post"] = scripted
    try:
        live = probe_port_metadata_ops({"ops": src}, "http://port.invalid", "t", ref_names)
    finally:
        globals()["post"] = real_post
    if "serverlessFunctions" not in live:
        failures.append("probe_port_metadata_ops ignored a reference root the port serves live because "
                        "the source table omits it — the fixed-list blind spot is not closed")
    for keep in ("objects", "fields"):
        if keep not in live:
            failures.append("probe_port_metadata_ops dropped a source+reference served op %s" % keep)
    # a table entry the port does NOT serve live must not become a phantom root
    globals()["post"] = scripted
    try:
        phantom = probe_port_metadata_ops(
            {"ops": OrderedDict([("objects", {}), ("ghost", {})])},
            "http://port.invalid", "t", {"objects", "ghost"})
    finally:
        globals()["post"] = real_post
    if "ghost" in phantom:
        failures.append("probe_port_metadata_ops kept a source table root the port does not serve live")

    # ---- blind spot 4: the reference leg was declaration-only and read one decorator literal ----
    ref_routes = collect_reference_routes()
    if "/webhooks/cloudflare" not in ref_routes:
        failures.append("/webhooks/cloudflare is not reference-declared: the upstream alias controller "
                        "is being read with the first-literal resolver again, so a port-only row is "
                        "manufactured out of a scan miss")
    if "post" not in (ref_routes.get("/webhooks/cloudflare") or {}).get("methods", set()):
        failures.append("/webhooks/cloudflare lost its POST verb, so the method-aware probe cannot pair it")
    # prove the OLD reader really dropped it, on the real upstream decorator text
    cf_src = os.path.join(UPSTREAM_SRC, "engine/core-modules/cloudflare/controllers",
                          "dns-cloudflare.controller.ts")
    if os.path.exists(cf_src):
        with open(cf_src, encoding="utf-8") as handle:
            source = handle.read()
        verbs = dict(_HTTP_VERB_DEC_RE.findall(source))
        args = verbs.get("Post") or ""
        first_only = decorator_path(args, upstream_api_paths())
        all_paths = decorator_paths(args, upstream_api_paths())
        if len(all_paths) < 2:
            failures.append("the cloudflare @Post decorator resolves to %r, so the multi-path array is "
                            "not being read at all" % (all_paths,))
        if len([p for p in all_paths if p != first_only]) < 1:
            failures.append("decorator_paths returns no path beyond the first literal, so it cannot "
                            "recover the alias the singular reader dropped")
    wild = list(REF_WILDCARD_MOUNTS)
    if not any(e["path"].startswith("/rest/") for e in wild):
        failures.append("no /rest/* wildcard mount recorded: the reference's own record catch-all is "
                        "being silently dropped, which is what made route counts unauditable")
    if not any(e["path"].startswith("/s/") for e in wild):
        failures.append("the /s/*path share mount is missing from REF_WILDCARD_MOUNTS")
    prefixes = ref_wild_prefixes()
    if "/rest" not in prefixes or "/s" not in prefixes:
        failures.append("ref_wild_prefixes resolved %r; the route-missing trust bound needs both record "
                        "and share mounts" % (prefixes,))
    trust = route_count_trust(ref_routes, prefixes, list(REF_ALIAS_MOUNTS),
                              [{"path": "/webhooks/cloudflare"}], {"/rest"}, 37, 8,
                              [{"path": "/auth/x"}])
    for need in ("referenceNamedRoutesScanned", "referenceAliasPathsRecovered",
                 "referenceWildcardPrefixes", "referenceScanMissesProvedLive",
                 "referenceDeclaredUnderItsOwnWildcard", "trustworthy"):
        if need not in trust:
            failures.append("routeCountTrust omits %s, so the artifact still cannot state how far the "
                            "route counts reach" % need)
    if not trust["referenceAliasPathsRecovered"]:
        failures.append("no reference alias path recovered this run — either the fixture moved or the "
                        "plural resolver is inert")

    # ---- blind spot 5: no leg compared response framing at all ----
    if loopback("http://localhost:3001") != ("http://127.0.0.1:3001", "localhost:3001"):
        failures.append("loopback rewrites a bare localhost origin to something unroutable, which "
                        "silently reduces a whole leg to transport failures: %r"
                        % (loopback("http://localhost:3001"),))
    if loopback("http://ws-1.localhost:3001") != ("http://127.0.0.1:3001", "ws-1.localhost:3001"):
        failures.append("loopback lost the port tail of a .localhost origin: %r"
                        % (loopback("http://ws-1.localhost:3001"),))

    def shape(status, names, body_len, ctype="application/json; charset=utf-8",
              declared=None, te=None, ac=None, origin=None, head=""):
        return {"status": status, "names": sorted(names),
                "values": dict(ac or {}), "requestOrigin": origin,
                "declaredLength": declared if declared is not None else (
                    None if not body_len else str(body_len)),
                "transferEncoding": te, "contentType": ctype, "bodyLen": body_len,
                "bodyHead": head}

    # previously invisible: the reference sends an etag for a response the port serves without one
    etag_ref = shape(200, ["content-type", "content-length", "etag", "cache-control"], 1513,
                     declared="1513")
    etag_port = shape(200, ["content-type", "content-length", "cache-control"], 1513,
                      declared="1513")
    diffs = framing_divergences(etag_ref, etag_port)
    if not any("etag" in d for d in diffs):
        failures.append("a reference-only etag produced no framing row (%r), so the header leg is "
                        "blind to exactly what it was added to see" % (diffs,))
    if framing_cause(diffs)[0] != "caching-header":
        failures.append("the etag divergence classified as %r instead of caching-header"
                        % (framing_cause(diffs)[0],))
    # previously invisible: axum 405-with-no-body where the reference 404s with a JSON envelope
    md_ref = shape(404, ["content-type", "content-length"], 71, declared="71",
                   head='{"message":"Cannot POST /healthz"}')
    md_port = shape(405, [], 0, ctype=None, declared=None)
    diffs = framing_divergences(md_ref, md_port)
    if framing_cause(diffs)[0] != "method-dispatch":
        failures.append("a 404-vs-405 pair classified as %r, so the rows cannot be grouped by cause"
                        % (framing_cause(diffs)[0],))
    if not any("declares content-length" not in d for d in diffs):
        failures.append("framing_divergences invented a length mismatch on a bodyless response")
    # both sides reflecting their OWN origin must agree, not read as a divergence
    reflect_ref = shape(200, ["content-type"], 10, origin="http://ws-1.localhost:3001",
                        ac={"access-control-allow-origin": "http://ws-1.localhost:3001"})
    reflect_port = shape(200, ["content-type"], 10, origin="http://127.0.0.1:3021",
                         ac={"access-control-allow-origin": "http://127.0.0.1:3021"})
    if framing_divergences(reflect_ref, reflect_port):
        failures.append("two sides that both reflect the request Origin report a CORS divergence, so "
                        "the leg manufactures a row per path")
    # the port's actual defect: wildcard origin beside allow-credentials
    wildcard_port = shape(200, ["content-type"], 10, origin="http://127.0.0.1:3021",
                          ac={"access-control-allow-origin": "*",
                              "access-control-allow-credentials": "true"})
    diffs = framing_divergences(reflect_ref, wildcard_port)
    if not any("access-control-allow-origin" in d for d in diffs):
        failures.append("a wildcard access-control-allow-origin against a reflected one produced no row "
                        "(#162 stays invisible): %r" % (diffs,))
    if framing_cause(diffs)[0] != "cors-policy":
        failures.append("the CORS divergence classified as %r" % (framing_cause(diffs)[0],))
    # a declared length that does not match the bytes must be reported per side, not skipped
    lying = shape(200, ["content-length"], 90, declared="96")
    honest = shape(200, ["content-length"], 90, declared="90")
    if not any("declares content-length" in d for d in framing_divergences(lying, honest)):
        failures.append("a content-length that disagrees with the body produced no row")
    # chunked on either side must surface
    chunked = shape(200, ["transfer-encoding"], 90, te="chunked")
    if not any("transfer-encoding" in d for d in framing_divergences(chunked, honest)):
        failures.append("a chunked response produced no transfer-encoding row")
    # the caller-refusal text is compared, so a different 403 body is visible
    refusal_ref = shape(403, ["content-type"], 96,
                        head='{"message":"This endpoint is not available to this caller"}')
    refusal_port = shape(403, ["content-type"], 69, head='{"error":"forbidden"}')
    diffs = framing_divergences(refusal_ref, refusal_port)
    if not any(d.startswith("auth-refusal") for d in diffs):
        failures.append("the reference's caller-refusal text is not compared: %r" % (diffs,))
    if framing_cause(diffs)[0] != "guard-body":
        failures.append("the both-sides-refusal divergence classified as %r" % (framing_cause(diffs)[0],))
    mismatch_diffs = framing_divergences(shape(403, ["content-type"], 96,
                                              head='{"message":"This endpoint is not available"}'),
                                         shape(400, ["content-type"], 89, head='{"message":"bad request"}'))
    if framing_cause(mismatch_diffs)[0] != "guard-mismatch":
        failures.append("the reference-refuses/port-parses divergence classified as %r"
                        % (framing_cause(mismatch_diffs)[0],))
    inv = framing_invariants([{"reference": md_ref, "port": md_port},
                              {"reference": honest, "port": honest}])
    if inv["port"]["lengthMatchesBody"] != 1 or inv["reference"]["of"] != 2:
        failures.append("framing_invariants mis-counted the length/transfer-encoding facts: %r" % (inv,))
    if inv["port"]["bodylessNon204"] != 1:
        failures.append("a bodyless 405 was not counted, so the method-dispatch class stays hidden")
    REST_SURFACE_SAMPLE["paired"] = ["/apps/connections/list", "/auth/apps/authorize",
                                     "/emailing/unsubscribe", "/oauth/introspect", "/healthz"]
    REST_SURFACE_SAMPLE["portOnly"] = ["/webhooks/cloudflare", "/.well-known/api-catalog"]
    REST_SURFACE_SAMPLE["referenceOnly"] = ["/rest/open-api/core", "/graphql"]
    cors_ref = shape(200, ["content-type"], 10, origin="http://ws-1.localhost:3001",
                     ac={"access-control-allow-origin": "*",
                         "access-control-allow-credentials": "true",
                         "access-control-expose-headers": "WWW-Authenticate"})
    cors_port = shape(200, ["content-type"], 10, origin="http://127.0.0.1:3021",
                      ac={"access-control-allow-origin": "*",
                          "access-control-allow-credentials": "true",
                          "access-control-expose-headers": "WWW-Authenticate"})
    cover = framing_cors_coverage([{"method": "get", "reference": cors_ref, "port": cors_port,
                                    "divergences": []},
                                   {"method": "options", "reference": honest, "port": honest,
                                    "divergences": []}])
    if cover.get("get", {}).get("referenceHeaders") != [3] or cover.get("get", {}).get(
            "portHeaders") != [3]:
        failures.append("framing_cors_coverage does not report the CORS headers both sides sent (%r), "
                        "so a 0-row framing leg could not be told apart from an untested one" % (cover,))
    if cover.get("options", {}).get("referenceHeaders") != [0]:
        failures.append("framing_cors_coverage hid a header-less comparison: %r" % (cover,))
    sample = framing_sample(4, None)
    if len(sample) < 4:
        failures.append("framing_sample returned %r from a populated REST_SURFACE_SAMPLE — the leg "
                        "would compare nothing" % (sample,))
    if any("{}" in p for p in sample):
        failures.append("framing_sample picked a templated path, so a row would describe the "
                        "synthesised id rather than the route: %r" % (sample,))
    if len({p.split("/")[1] for p in sample}) != len(sample):
        failures.append("framing_sample clustered twice in one URL segment, so the sample is not "
                        "cluster-representative: %r" % (sample,))

    agree = [{"path": "/healthz", "method": "get", "divergences": []},
             {"path": "/totally-made-up-xyz", "method": "get", "divergences": []}]
    if not framing_fixture_control(agree)["usable"]:
        failures.append("two fixture controls that agree still read as unusable, so the leg voids its "
                        "own verdict and no framing axis could ever be published")
    broken = framing_fixture_control([agree[0], {"path": "/totally-made-up-xyz", "method": "get",
                                                 "divergences": ["status ref=200 port=404"]}])
    if broken["usable"] or broken["legs"][1]["axis"] is None:
        failures.append("a fixture control that diverges left the run usable, so a harness comparing "
                        "two different fixtures would publish framing parity")
    unprobed = framing_fixture_control(agree[:1])
    if unprobed["usable"] or unprobed["legs"][1]["axis"] != "control never probed":
        failures.append("a fixture control that was never probed reads as usable, so an empty sample "
                        "would clear the leg")
    if framing_row_note(framing_fixture_control(agree)) is not None:
        failures.append("an agreeing fixture control still voided the framing rows")
    void = framing_row_note(broken) or ""
    if not void.startswith("measurement gap:") or "/totally-made-up-xyz" not in void:
        failures.append("a diverging fixture control does not file the row as a measurement gap naming "
                        "the control: %r" % (void,))
    differ_src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                   "api-surface-diff.py"), encoding="utf-8").read()
    framing_start = re.search(r"^def run_rest_framing\(", differ_src, re.M)
    framing_body = differ_src[framing_start.start():].split("\ndef ", 1)[0] if framing_start else ""
    if framing_body.count("framing_fixture_control(results)") != 1:
        failures.append("run_rest_framing does not read the fixture control over its own results, so "
                        "the controls are probed but never decide anything: %r"
                        % framing_body.count("framing_fixture_control(results)"))
    if framing_body.count('note=row_note') != 1 or framing_body.count('add("rest-framing"') != 1:
        failures.append("run_rest_framing still emits a framing row outside the control gate, so a "
                        "diverging fixture pair can publish a pass")
    if framing_body.count("pending.append(") != 1:
        failures.append("run_rest_framing emits rows inside the probe loop, before the fixture control "
                        "of the last leg is known")
    if not re.search(r'"restFraming":\s*framing_leg\b', differ_src):
        failures.append("the framing leg's summary is never keyed into the artifact, so the ledger "
                        "cannot read the control outcome back")
    ledger_text = differ_src.split("def render_ledger")[1].split("\ndef ", 1)[0]
    if "fixtureControl" not in ledger_text or "filed against the harness" not in ledger_text:
        failures.append("the renderer never reports the fixture-control outcome, so a run whose "
                        "fixture cannot prove agreement reads as silence")

    # ---- the ledger must actually be writable for every artifact shape it is handed ----
    # render_ledger runs only after the probes finish, so a format string with more placeholders than
    # arguments raises at the moment the ledger is written and every fixture-only leg above stays green.
    seeded_artifacts = sorted(glob.glob(os.path.join(OUT_DIR, "api-surface-diff-*-seeded.json")))
    if not seeded_artifacts:
        failures.append("no tracked seeded artifact is present to render, so the ledger's "
                        "raise-on-write failure class is untested")
    else:

        def coercion_fixture(control_usable, mismatch):
            return {
                "source": "live", "comparisons": 6, "divergentComparisons": 2,
                "controlCases": ["scalar-at-list", "string-at-int"],
                "control": {"usable": control_usable,
                            "legs": [{"name": "scalar-at-list",
                                      "axis": None if control_usable else "status ref=200 port=400"}]},
                "rowsReleased": 2 if control_usable else 0,
                "rowsVoided": 0 if control_usable else 2,
                "payloadMismatch": mismatch,
                "baselineDivergentComparisons": 3 if control_usable else None,
            }

        def render_shape(coercion_value, drop_framing):
            art = json.loads(json.dumps(json.load(open(seeded_artifacts[-1]))))
            if coercion_value is None:
                art.pop("graphqlCoercion", None)
            else:
                art["graphqlCoercion"] = coercion_value
            if drop_framing:
                art.pop("restFraming", None)
            rendered = group_rows(art["rows"])
            art["totals"]["groups"] = len(rendered)
            return render_ledger(art, rendered)

        mismatch_legs = [{"name": "offset-str", "quoted": "3", "query": "people(offset: \"3\") {"}]
        for shape_label, shape_coercion, shape_framing_absent, must_contain in (
                ("absent block", None, False, ["carries no graphqlCoercion block"]),
                ("agreeing controls", coercion_fixture(True, []), False,
                 ["cases compared over", "agree on both sides",
                  "all filed answers quote a value their own query sent",
                  "the count change is -1"]),
                ("diverging control and a payload mismatch", coercion_fixture(False, mismatch_legs),
                 False, ["DIVERGED (scalar-at-list: status ref=200 port=400)",
                         "leg(s) answered with a number their filed query never sent",
                         "not measured (no pre-fix capture readable)"]),
                ("framing leg never run", coercion_fixture(True, []), True,
                 ["Variable coercion: "])):
            try:
                rendered = render_shape(shape_coercion, shape_framing_absent)
            except Exception as exc:
                failures.append("render_ledger raised %s for the %s artifact shape, so the batch "
                                "measure would lose its ledger at write time: %s"
                                % (type(exc).__name__, shape_label, exc))
                continue
            coercion_paras = [ln for ln in rendered.split("\n") if ln.startswith("Variable coercion:")]
            framing_paras = [ln for ln in rendered.split("\n") if ln.startswith("REST framing:")]
            if len(coercion_paras) != 1 or len(framing_paras) != 1:
                failures.append("the %s artifact shape renders %d coercion and %d framing paragraph(s), "
                                "so the ledger either double-reports or drops a leg"
                                % (shape_label, len(coercion_paras), len(framing_paras)))
                continue
            missing = [frag for frag in must_contain if frag not in rendered]
            if missing:
                failures.append("the %s artifact shape renders without the clause(s) %s, so the ledger "
                                "states something other than what the block records"
                                % (shape_label, missing))
            if "%s" in "".join(coercion_paras) + "".join(framing_paras):
                failures.append("the %s artifact shape leaves an unfilled %%s in the coercion or "
                                "framing paragraph, so the ledger publishes a format string" % shape_label)

    # ---- the coercion leg must probe the payloads it claims to cover, and be gated ----
    finding_names = {n for n, _q in COERCION_FINDINGS}
    control_names = {n for n, _q in COERCION_CONTROLS}
    if not finding_names or not control_names:
        failures.append("the coercion leg has no findings or no controls, so it can emit nothing "
                        "and void nothing")
    if finding_names & control_names:
        failures.append("a coercion case is both a finding and a control: %s — the control would "
                        "gate its own divergence" % sorted(finding_names & control_names))
    if not any("first:2.5" in q for _n, q in COERCION_FINDINGS):
        failures.append("the coercion leg does not probe a float at the Int-shaped `first`, so the "
                        "#294 payload stays unanswered")
    if not any(re.search(r"(first|offset):\[\d", q) for _n, q in COERCION_FINDINGS):
        failures.append("the coercion leg does not probe a list at a scalar argument, so it cannot "
                        "tell a coerced rejection from a silently dropped argument")
    base_shape = {"status": 200, "code": None, "subCode": None, "message": None, "hasDataKey": True}
    if coercion_divergences(base_shape, dict(base_shape)) != []:
        failures.append("two identical coercion answers read as divergent, so the leg would file a "
                        "row for every case")
    code_only = coercion_divergences(base_shape, dict(base_shape, code="BAD_USER_INPUT"))
    if len(code_only) != 1 or "code" not in code_only[0]:
        failures.append("a coercion answer differing only in extensions.code is not reported as a "
                        "code divergence: %r" % (code_only,))
    two_axis = coercion_divergences(base_shape, dict(base_shape, status=400, message="bad"))
    if sorted(d.split(" ")[0] for d in two_axis) != ["message", "status"]:
        failures.append("a coercion answer differing in status and message reports %r, so a "
                        "message-only divergence could hide behind the status" % (two_axis,))
    agree = [{"name": n, "divergences": []} for n in sorted(control_names)]
    if not coercion_control(agree)["usable"]:
        failures.append("agreeing coercion controls still void the run, so no coercion row could "
                        "ever be published")
    broken = [{"name": n, "divergences": []} for n in sorted(control_names)]
    broken[0]["divergences"] = ["status ref=200 port=400"]
    if coercion_control(broken)["usable"]:
        failures.append("a diverging coercion control left the run usable, so a harness comparing "
                        "two different fixtures would publish coercion parity")
    missing = coercion_control(agree[:len(agree) - 1] if len(agree) > 1 else [])
    if missing["usable"] or not any(e["axis"] == "control never probed" for e in missing["legs"]):
        failures.append("a coercion control that was never probed reads as usable, so an empty "
                        "sample would clear the leg")
    if coercion_row_note(coercion_control(agree)) is not None:
        failures.append("agreeing coercion controls still void their rows")
    void = coercion_row_note(coercion_control(broken)) or ""
    if not void.startswith("measurement gap:") or sorted(control_names)[0] not in void:
        failures.append("a diverging coercion control does not file the row as a measurement gap "
                        "naming the control: %r" % (void,))
    offenders = coercion_payload_consistency([{
        "name": "float-at-first",
        "query": 'query{ people(first:1.5){ edges { node { id } } } }',
        "reference": {"message": 'invalid input syntax for type bigint: "2.5"'},
    }])
    if len(offenders) != 1 or offenders[0]["quoted"] != "2.5":
        failures.append("an answer quoting a number its filed query never sent clears the "
                        "consistency check: %r — this is the tracked core capture's shape" % (offenders,))
    consistent = coercion_payload_consistency([{
        "name": "literal-list-at-first",
        "query": 'query{ people(first:[1,2]){ edges { node { id } } } }',
        "reference": {"message": 'Invalid argument: "first" must be a number'},
    }])
    if consistent:
        failures.append("a coercion answer consistent with its query is filed as an offender: %r"
                        % (consistent,))
    coercion_start = re.search(r"^def run_graphql_coercion\(", differ_src, re.M)
    coercion_body = (differ_src[coercion_start.start():].split("\ndef ", 1)[0]
                     if coercion_start else "")
    if not coercion_start:
        failures.append("run_graphql_coercion is not in the differ, so the coercion rows have no "
                        "producer")
    if coercion_body.count("coercion_control(legs)") != 1:
        failures.append("run_graphql_coercion does not read the controls over its own results, so "
                        "the controls are declared but never decide anything")
    gap_case = "coercion:" + "unmeasured"
    if coercion_body.count("add(COERCION_SURFACE") != 2 or gap_case not in coercion_body:
        failures.append("the coercion leg either emits rows outside the control gate or stays quiet "
                        "when neither responder answered: %r add call(s)"
                        % coercion_body.count("add(COERCION_SURFACE"))
    for cause in ("float-at-int", "list-at-scalar"):
        anchor = coercion_anchor(cause)
        if not anchor.startswith(rel(COERCION_GRAPHQL_RS)) or anchor.endswith(":0"):
            failures.append("the coercion anchor for %s is %r, which cites no live line in the "
                            "argument-shape checker — the literal the leg cites has moved" % (cause, anchor))
    if not re.search(r'"graphqlCoercion":\s*coercion_leg\b', differ_src):
        failures.append("the coercion leg's summary is never keyed into the artifact, so the "
                        "ledger cannot read the control outcome back")
    if "graphqlCoercion" not in ledger_text or "Variable coercion" not in ledger_text:
        failures.append("the renderer never reports the coercion leg, so a run whose responders "
                        "were unreachable reads as silence")

    # ---- the UNION leg must consult UNION_REGISTRY, which is what validate_selection reads ----
    source = load_source(SELECTION_RS)
    pmeta = parse_port_metadata()
    ureg = pmeta.get("unionRegistry") or {}
    if len(ureg) < 2:
        failures.append("UNION_REGISTRY parses to %r — with nothing to consult the union leg falls back "
                        "to the placeholder TYPE_REGISTRY tuples and re-creates the false rows"
                        % sorted(ureg))
    for name, members in sorted(ureg.items()):
        if not members:
            failures.append("union %s parsed with 0 members, so the nested member list was lost" % name)
        for member, _fields in members:
            if '"%s"' % member not in source:
                failures.append("union %s lists member %r, which the source never says — the reader "
                                "invented it" % (name, member))
    def union_case(ref_members, port_members, table):
        return union_verdict(ref_members, port_members, table)
    if union_case(["A", "B"], ["A", "B"], "UNION_REGISTRY") is not None:
        failures.append("a UNION whose members match UNION_REGISTRY still emits a row")
    if union_case(["B", "A"], ["A", "B"], "UNION_REGISTRY") is not None:
        failures.append("union membership is a set, so a declaration in another order must not be a row")
    partial = union_case(["A", "B", "C"], ["A", "B"], "UNION_REGISTRY")
    if partial is None or partial[0] != "union-unvalidated" or "A,B" not in partial[1] \
            or "C" not in partial[1]:
        failures.append("a partial UNION_REGISTRY match must name the members actually declared and the "
                        "ones left unvalidated, got %r" % (partial,))
    extra = union_case(["A"], ["A", "B"], "UNION_REGISTRY")
    if extra is None or extra[0] != "union-unvalidated":
        failures.append("a member the reference does not declare produced no row: %r" % (extra,))
    absent = union_case(["A"], [], None)
    if absent is None or absent[0] != "union-absent" or "neither UNION_REGISTRY nor TYPE_REGISTRY" \
            not in absent[1]:
        failures.append("a union named by neither table must read union-absent, got %r" % (absent,))
    placeholder = union_case(["A"], [], "TYPE_REGISTRY")
    if placeholder is None or placeholder[1] != "TYPE_REGISTRY declares no members at all, so a " \
            "selection under the union is unvalidated for A":
        failures.append("the TYPE_REGISTRY-only decision no longer reads as the empty placeholder it "
                        "really is: %r" % (placeholder,))
    for name in sorted(ureg):
        members = [m for m, _f in ureg[name]]
        if union_case(members, members, "UNION_REGISTRY") is not None:
            failures.append("the fixed decision emits a row for %s, whose declared members equal the "
                            "reference's possibleTypes" % name)
        children = [(c[0] if isinstance(c, (list, tuple)) else c)
                    for c in (pmeta["typeRegistry"].get(name) or {}).get("children") or []]
        if union_case(members, children, "TYPE_REGISTRY") is None:
            failures.append("%s's TYPE_REGISTRY tuple is no longer the empty placeholder, so the pin no "
                            "longer distinguishes the pre-fix leg (a row) from the fixed one (none)"
                            % name)
    # ---- the core leg must tell a hand-dispatched root apart from an unpublished one ----
    synthetic = ('const CORE_ROOT_FIELDS: [&str; 3] = [\n    "alphaRoot",\n    "betaRoot",\n'
                 '    "__typename",\n];\n\nfn schema_type_specs() {\n'
                 '    field_entry(\n        "alphaRoot",\n        non_null(named_type("A")),\n    );\n}\n')
    view = core_root_field_view(synthetic, "graphql.rs")
    if sorted(view) != ["alphaRoot", "betaRoot"]:
        failures.append("the core root const parsed to %r, so the reader either stopped on the "
                        "[&str; N] bracket or forgot the __typename exclusion" % sorted(view))
    if not view.get("alphaRoot", {}).get("published"):
        failures.append("a root whose field_entry is split across lines must read published")
    if view.get("betaRoot", {}).get("published"):
        failures.append("a root with no field_entry must read unpublished, otherwise the op-unpublished "
                        "row can never fire")
    live_view = parse_core_root_fields()
    if not live_view:
        failures.append("CORE_ROOT_FIELDS parses to %r against this tree, so the core leg has nothing "
                        "to attribute a missing root to" % sorted(live_view))
    # ---- the two reachability classes: declared != reachable, and the leaf-rule pin ----
    if not pmeta.get("rootFieldNames") or not pmeta.get("argSpecNames"):
        failures.append("ROOT_FIELDS/ARG_SPECS name sets came back empty (%r/%r), so the reachability "
                        "class would report every union as unreachable"
                        % (len(pmeta.get("rootFieldNames") or []), len(pmeta.get("argSpecNames") or [])))
    for op in list(pmeta["rootFieldNames"])[:5] + list(pmeta["argSpecNames"])[:5]:
        if '"%s"' % op not in source:
            failures.append("validated-root set contains %r, which the source never says" % op)
    oft = pmeta.get("objectFieldTypes") or []
    if len(oft) < 50:
        failures.append("OBJECT_FIELD_TYPES parses to %d triples — the leaf-pin class would treat real "
                        "pins as missing" % len(oft))
    for owner, fname, type_text in oft[:5]:
        if '"%s"' % owner not in source or '"%s"' % fname not in source \
                or '"%s"' % type_text not in source:
            failures.append("OBJECT_FIELD_TYPES triple (%s, %s, %s) does not appear in the source — the "
                            "reader invented it" % (owner, fname, type_text))
    if union_root_verdict("UNION_REGISTRY", 2, ["Owner"], ["r1", "r2"], ["r1", "r2"]) is None:
        failures.append("a union whose every reaching root is outside ROOT_FIELDS/ARG_SPECS produced no "
                        "union-root-unreachable row")
    partial_root = union_root_verdict("UNION_REGISTRY", 2, ["Owner"], ["r1", "r2"], ["r2"])
    if partial_root is None or "r2" not in partial_root[1] or "effective on r1" not in partial_root[1]:
        failures.append("reachability is per root, so an unvalidated root alongside a validated one must "
                        "still name the unvalidated one and credit the validated one: %r"
                        % (partial_root,))
    if union_root_verdict("UNION_REGISTRY", 2, ["Owner"], ["r1"], []) is not None:
        failures.append("a union whose every reaching root is in ROOT_FIELDS/ARG_SPECS read as "
                        "unreachable, so the class could not distinguish a registered root")
    if union_root_verdict("UNION_REGISTRY", 2, ["Owner"], [], []) is not None:
        failures.append("no evidence of a root reaching the union was reported as unreachable")
    if union_root_verdict(None, 0, ["Owner"], ["r1"], ["r1"]) is not None:
        failures.append("an absent union is already reported by the membership class, so the "
                        "reachability class must not duplicate it")
    unreachable = union_root_verdict(
        "UNION_REGISTRY", 2, ["CommandMenuItem"],
        ["commandMenuItem", "commandMenuItems"], ["commandMenuItems"])
    if unreachable is None or unreachable[0] != "union-root-unreachable" \
            or "ROOT_FIELDS or ARG_SPECS" not in unreachable[1] or "CommandMenuItem" not in unreachable[1] \
            or "commandMenuItems" not in unreachable[1]:
        failures.append("union-root-unreachable must name the table, the rejected root, the owner type "
                        "and the two tables the root is missing from, got %r" % (unreachable,))
    if union_leaf_verdict("UNION_REGISTRY", "U", []) is not None:
        failures.append("a union-typed field with an OBJECT_FIELD_TYPES triple still read as a leaf gap")
    leaf = union_leaf_verdict("UNION_REGISTRY", "U", ["Owner.field"])
    if leaf is None or leaf[0] != "union-field-without-leaf-pin" or "Owner.field" not in leaf[1] \
            or "OBJECT_FIELD_TYPES" not in leaf[1]:
        failures.append("union-field-without-leaf-pin must name the unpinned field and the table it is "
                        "missing from, got %r" % (leaf,))
    if union_leaf_verdict(None, "U", ["Owner.field"]) is not None:
        failures.append("an absent union is already reported by the membership class, so the leaf class "
                        "must not duplicate it")
    union_pair_set = set(
        (owner, fname)
        for owner, fname, type_text in oft
        if re.sub(r"[\[\]!]", "", type_text) in set(ureg)
    )
    if oft and not union_pair_set:
        failures.append("no OBJECT_FIELD_TYPES triple names a UNION_REGISTRY union, so the leg cannot "
                        "tell a pinned union field from an unpinned one")
    # ---- the battery guard must refuse a run that silently loses a union case ----
    def guarded(case_list):
        try:
            assert_cases_cannot_persist(case_list)
        except SystemExit:
            return True
        return False

    pinned = [{"name": "%s:metadata" % label, "query": query}
              for label, query in metadata_union_cases()]
    if not pinned:
        failures.append("metadata_union_cases() returned nothing, so the live union leg cannot run")
    if guarded(pinned):
        failures.append("the battery guard refuses its own complete case list, so no run can execute")
    for drop in ("union-name-condition:", "union-unknown-type-condition:",
                 "union-real-member-condition:"):
        lost = [c for c in pinned if not c["name"].startswith(drop)]
        if len(lost) == len(pinned):
            failures.append("no union case is named %s, so the label the guard pins is invented" % drop)
        elif not guarded(lost):
            failures.append("the guard passes a case list that lost every %s case" % drop)
    weakened = [dict(c, query='query{ commandMenuItems { payload { path } } }')
                if c["name"] == "union-name-condition:CommandMenuItemPayload:metadata" else c
                for c in pinned]
    if not guarded(weakened):
        failures.append("the guard passes a union-name case that no longer selects __typename under the "
                        "union, which is the condition the row claims to measure")
    if not guarded([{"name": "write:core",
                     "query": 'mutation{ createPerson(data:{id:"x"}) { id } }'}]):
        failures.append("the persistence half of the guard no longer refuses an argument-carrying "
                        "mutation, so the read-only reference could be written by the battery")
    excused = pinned + [
        {"name": "invitation-refusal:metadata",
         "query": 'mutation{ resendWorkspaceInvitation(appTokenId:"00000000-dead-4000-8000'
                  '-000000000000") { result { id } errors } }'},
        {"name": "sign-up-gate:metadata",
         "query": 'mutation{ signUpInWorkspace(email: "parity-battery@example.invalid", '
                  'password: "abcdefgh") { loginToken { token } } }'}]
    if guarded(excused):
        failures.append("the write guard refuses the refused-before-persistence envelope cases, so the "
                        "error-subCode leg can never run against the live reference")

    def unexercised(case_list):
        try:
            assert_excused_roots_are_exercised(case_list)
        except SystemExit:
            return True
        return False

    if not guarded([{"name": "orphan:metadata",
                     "query": 'mutation{ someOtherRoot(appTokenId:"x") { id } }'}]):
        failures.append("the guard passes an argument-carrying mutation whose root is not on the "
                        "refused-before-persistence table, so the exemption is not a per-root rule")
    if not unexercised(pinned):
        failures.append("the dead-exemption leg passes a case list that exercises no excused root, so a "
                        "stale table entry would widen the write guard unnoticed")
    if unexercised(excused):
        failures.append("the dead-exemption leg refuses the battery's own complete case list, so no run "
                        "with the new envelope cases could execute")
    for proof_root in sorted(REFUSED_BEFORE_PERSISTENCE):
        gap = refusal_proof_missing(proof_root, REFUSED_BEFORE_PERSISTENCE[proof_root])
        if gap:
            failures.append("%s is excused from the write guard but %s, so the battery would send an "
                            "argument-carrying mutation to the read-only reference" % (proof_root, gap))
    if refusal_proof_missing("inventedRoot", REFUSED_BEFORE_PERSISTENCE["signUpInWorkspace"]) is None:
        failures.append("refusal_proof_missing accepts a capture that never names the root it excuses, so "
                        "a swapped artifact would silently widen the write guard")
    mixed = {"dto": {"portMatches": 1, "referenceDeclared": 2, "pct": 50.0},
             "mismatched": 7,
             "unionTypesInReference": 3,
             "unionLeg": {"X": {"table": "UNION_REGISTRY", "declaredMembers": 2,
                                "referenceMembers": 2, "unvalidatedRoots": ["r1"],
                                "withoutLeafPin": ["A.b"]}}}
    try:
        rendered = coverage_log_lines("metadata", mixed)
    except (TypeError, KeyError) as err:
        rendered = ["raised: %s" % err]
    if len(rendered) != 2 or "dto 1/2=50.0%" not in rendered[0] or "mismatched" in rendered[0]:
        failures.append("the coverage logger cannot render a plane that mixes coverage blocks with int "
                        "evidence and a unionLeg detail, so a run dies before the ledger sync: %s"
                        % rendered)
    if "X via UNION_REGISTRY (2/2 members, 1 unvalidated root(s), 1 field(s) without a leaf pin)" \
            not in rendered[-1]:
        failures.append("the union-leg detail line does not report the table and the counts the classes "
                        "were measured from: %s" % rendered[-1])
    if len(coverage_log_lines("core", {"dto": {"portMatches": 0, "referenceDeclared": 1,
                                               "pct": 0.0}})) != 1:
        failures.append("the coverage logger emits a union-leg line for a plane with no unionLeg block")
    enum_fixture = {"dto": {"portMatches": 1, "referenceDeclared": 2, "pct": 50.0},
                    "enumValues": {"compared": 4, "valueOrderMatches": 3, "rowsEmitted": 2,
                                   "deprecationRows": 1, "deprecatedReferenceValues": 5}}
    enum_rendered = coverage_log_lines("metadata", enum_fixture)
    if len(enum_rendered) != 2 or "enum values metadata: 3/4 compared" not in enum_rendered[-1]:
        failures.append("an enum block filed inside its plane renders no detail line: %s"
                        % enum_rendered)
    if enum_coverage_blocks({"metadata": enum_fixture, "core": {}}) != {
            "metadata": enum_fixture["enumValues"]}:
        failures.append("the ledger cannot read an enum block from inside its plane, so the enum "
                        "sentence would go empty on a fresh artifact")
    if enum_coverage_blocks({"enumValues": {"core": {"compared": 9}}}) != {"core": {"compared": 9}}:
        failures.append("the ledger cannot read the pre-move artifact shape, so `--ledger-only` on a "
                        "committed capture would lose its enum numbers")
    build_index()
    if not ANCHORS["validator"].startswith("%s:" % rel(SELECTION_RS)) \
            or ANCHORS["validator"] == ANCHORS["error_envelope"]:
        failures.append("the pass-through anchor is not the validator (`%s` == envelope `%s`), so a row "
                        "about a document the port accepted would still cite the writer"
                        % (ANCHORS["validator"], ANCHORS["error_envelope"]))
    spaced = value_line("An error occurred.")
    if not spaced or not spaced.startswith("rust/crates/server/src/metadata/api/errors.rs:"):
        failures.append("value_line cannot locate a literal with spaces, so message rows keep falling "
                        "back to the generic anchor: %r" % spaced)
    if _INDEX["lit"].get("An error occurred.") is not None:
        failures.append("the token index now maps spaced literals, so the value_line pin no longer "
                        "distinguishes the gap it closes")
    if value_line("") or value_line(None) or value_line(7):
        failures.append("value_line treats an absent or non-string answer as a literal to search")
    validator_line = load_source(SELECTION_RS).splitlines()[
        int(ANCHORS["validator"].rsplit(":", 1)[1]) - 1]
    if "fn validate_selection" not in validator_line:
        failures.append("ANCHORS.validator resolves to %r, not the gate that admits a selection, so a "
                        "pass-through row would cite the wrong code" % validator_line.strip())
    pass_through = {"http": 200, "code": None, "subCode": None, "extensionKeys": [],
                    "userFriendlyMessage": None, "httpExtension": None, "hasData": True, "message": ""}
    for field in ("code", "subCode", "extensionKeys", "userFriendlyMessage", "message", "hasData"):
        anchor = error_field_anchor(field, pass_through, "metadata")
        if anchor != ANCHORS["validator"]:
            failures.append("a document the port accepted cites `%s` for %s instead of the validator, so "
                            "the row points at an envelope writer that never ran" % (anchor, field))
    if error_field_anchor("http", pass_through, "metadata") != ANCHORS["status_gate"]:
        failures.append("the pass-through rule moved a status row off the status gate")
    # A constructed error whose three literals are each written on exactly one indexed line. The
    # not-found family cannot be used here: its message is a `format!` template and its friendly
    # string is the same literal the shared envelope writer carries, so `value_line` would cite a
    # writer rather than the site that chose the value.
    constructed = {"http": 200, "code": "BAD_USER_INPUT", "subCode": "INVALID_PAGE_LAYOUT_DATA",
                   "extensionKeys": ["code", "subCode", "userFriendlyMessage"],
                   "userFriendlyMessage": "Invalid page layout data.",
                   "httpExtension": None, "hasData": True, "message": "Page layout name is required"}
    for field in ("message", "subCode", "userFriendlyMessage", "extensionKeys"):
        anchor = error_field_anchor(field, constructed, "metadata")
        if not anchor or anchor == ANCHORS["error_envelope"]:
            failures.append("%s of a constructed error cites the shared envelope writer instead of the "
                            "line that wrote the value: %r" % (field, anchor))
    if constructed["extensionKeys"] and error_field_anchor(
            "extensionKeys", constructed, "metadata") != value_line(constructed["subCode"]):
        failures.append("the key-set row no longer cites the constructor that added the extra keys")
    unfindable = dict(constructed, message="a wording no source line contains zzz")
    if error_field_anchor("message", unfindable, "metadata") != ANCHORS["error_envelope"]:
        failures.append("a message with no source literal no longer falls back to the envelope anchor, "
                        "so the value lookup would be reporting an invented line")
    for miss in ROUTE_SCAN_MISSES:
        forms = miss.get("argForms") or {}
        if sum(forms.values()) != miss["sites"]:
            failures.append("%s classifies %d of its %d `.route(` sites, so an unparsed count still has "
                            "no cause: %r" % (miss["file"], sum(forms.values()), miss["sites"], forms))
        if forms.get("literal", 0) != miss["parsed"]:
            failures.append("%s reports %d literal route args but the scan parsed %d, so the two "
                            "counters disagree" % (miss["file"], forms.get("literal", 0),
                                                   miss["parsed"]))
    dispatcher = next((m for m in ROUTE_SCAN_MISSES
                       if meta_anchor and m["file"] == meta_anchor.rsplit(":", 1)[0]), None)
    if dispatcher is None or (dispatcher.get("argForms") or {}).get("literal") == dispatcher["sites"]:
        failures.append("no scan miss is attributed to the dispatcher module, so `unparsedRouteCalls` "
                        "cannot show that the SPECS parse accounts for its routes")
    for akey in ("error_locations", "content_type"):
        a = ANCHORS.get(akey, "")
        if a.endswith(":0"):
            failures.append("anchor %s resolves to %r, so a row for the new measured error field would "
                            "cite a missing line" % (akey, a))
        elif a == ANCHORS["error_envelope"]:
            failures.append("anchor %s collapses onto the generic envelope writer, so the field has no "
                            "distinct citation: %r" % (akey, a))
    if ANCHORS["content_type"] == ANCHORS["error_locations"]:
        failures.append("content_type and error_locations anchors resolved to the same line")
    if "metadata/api.rs" not in ANCHORS["content_type"]:
        failures.append("content_type anchor is not the metadata response writer: %r"
                        % ANCHORS["content_type"])
    if line_for(None, None, "error-contentType", "metadata") != ANCHORS["content_type"]:
        failures.append("error-contentType does not resolve to the content_type anchor, so the row falls "
                        "back to the generic envelope invisibly")
    if line_for(None, None, "error-hasLocations", "metadata") != ANCHORS["error_locations"]:
        failures.append("error-hasLocations does not resolve to the error_locations anchor, so the row "
                        "falls back to the generic envelope invisibly")
    if line_for(None, None, "error-subCode", "metadata") != ANCHORS["sub_code_rule"]:
        failures.append("error-subCode does not resolve to the sub_code_rule anchor, so a subCode row "
                        "cites the generic envelope instead of the arm that decides the slot")
    if ANCHORS["sub_code_rule"] == ANCHORS["error_envelope"]:
        failures.append("sub_code_rule collapses onto the generic envelope writer: %r"
                        % ANCHORS["sub_code_rule"])
    if "metadata/api.rs" not in ANCHORS["sub_code_rule"]:
        failures.append("sub_code_rule is not the carrier's auth error mapper: %r"
                        % ANCHORS["sub_code_rule"])
    ref_stamp = envelope(200, {"errors": [{"message": "x", "extensions": {
        "code": "BAD_USER_INPUT", "subCode": "INVALID_INPUT"}}]}, "application/json")
    port_bare = envelope(200, {"errors": [{"message": "x", "extensions": {
        "code": "BAD_USER_INPUT"}}]}, "application/json")
    if [f for f, _, _ in envelope_field_diffs(ref_stamp, port_bare)] != ["subCode", "extensionKeys"]:
        failures.append("the envelope comparison misses a leg where the reference stamps a subCode the "
                        "port does not carry: %r"
                        % [f for f, _, _ in envelope_field_diffs(ref_stamp, port_bare)])
    if [f for f, _, _ in envelope_field_diffs(port_bare, ref_stamp)] != ["subCode", "extensionKeys"]:
        failures.append("the envelope comparison misses the mirrored leg where the port stamps a subCode "
                        "the reference does not carry: %r"
                        % [f for f, _, _ in envelope_field_diffs(port_bare, ref_stamp)])
    ref_object = envelope(200, {"errors": [{"message": "x", "extensions": {
        "code": "UNAUTHENTICATED", "subCode": "UNAUTHENTICATED",
        "userFriendlyMessage": {"id": "z+7x/s", "message": "You must be authenticated."}}}]},
        "application/json")
    port_string = envelope(200, {"errors": [{"message": "x", "extensions": {
        "code": "UNAUTHENTICATED", "subCode": "UNAUTHENTICATED",
        "userFriendlyMessage": "You must be authenticated."}}]}, "application/json")
    kind_leg = [f for f, _, _ in envelope_field_diffs(ref_object, port_string)]
    if kind_leg != ["userFriendlyMessageKind"]:
        failures.append("the reference answers the auth class with an object friendly message and the "
                        "port with the same text as a string (measured 2026-12-06, "
                        "co1-envelope-2026-12-06/ref-keysets-2026-12-06.md), yet the envelope "
                        "comparison reports %r - so the text-only slot is hiding the type "
                        "divergence it exists to score" % kind_leg)
    other_object = envelope(200, {"errors": [{"message": "x", "extensions": {
        "code": "UNAUTHENTICATED", "subCode": "UNAUTHENTICATED",
        "userFriendlyMessage": {"id": "z+7x/s", "message": "Different text."}}}]},
        "application/json")
    control_leg = [f for f, _, _ in envelope_field_diffs(ref_object, other_object)]
    if "userFriendlyMessageKind" in control_leg or "userFriendlyMessage" not in control_leg:
        failures.append("the kind slot fires on two objects that differ only in text, so it scores the "
                        "wrong thing: %r" % control_leg)
    if ref_object["userFriendlyMessageKind"] != "object" \
            or port_string["userFriendlyMessageKind"] != "string" \
            or ref_stamp["userFriendlyMessageKind"] != "absent":
        failures.append("the kind slot does not name the three shapes the reference and the port "
                        "produce: %r %r" % (ref_object["userFriendlyMessageKind"],
                                            port_string["userFriendlyMessageKind"]))
    rule_table = {"legs": [], "byReferenceCode": {}, "legsCompared": 0, "legsAgreeing": 0}
    sub_code_rule_record("ref-stamps:metadata", ref_stamp, port_bare, rule_table)
    sub_code_rule_record("port-stamps:metadata", port_bare, ref_stamp, rule_table)
    sub_code_rule_record("both-bare:metadata", port_bare, port_bare, rule_table)
    if rule_table["legsCompared"] != 3 or rule_table["legsAgreeing"] != 1:
        failures.append("the subCode rule table counts %d legs and %d agreeing over three synthetic "
                        "legs, so the agreement figure published for the class is not the measured one"
                        % (rule_table["legsCompared"], rule_table["legsAgreeing"]))
    cell = rule_table["byReferenceCode"].get("BAD_USER_INPUT") or {}
    if cell.get("referenceLegs") != 3 or cell.get("referenceStamping") != 1 \
            or cell.get("portStamping") != 1 or cell.get("legsAgreeing") != 1:
        failures.append("the subCode rule table does not separate what the reference stamps from what "
                        "the port stamps for one code: %r" % cell)
    if rule_table["legs"][0]["referenceHasSubCode"] is not True \
            or rule_table["legs"][0]["portHasSubCode"] is not False:
        failures.append("the subCode rule legs do not carry each side's hasSubCode boolean, so the "
                        "published (code, hasSubCode) pair is not in the artifact")
    cross_code = {"legs": [], "byReferenceCode": {}, "legsCompared": 0, "legsAgreeing": 0}
    guard_env = envelope(200, {"errors": [{"message": "x", "extensions": {
        "code": "UNAUTHENTICATED", "subCode": "UNAUTHENTICATED"}}]}, "application/json")
    sub_code_rule_record("guard-vs-internal:metadata", guard_env, port_bare, cross_code)
    if cross_code["legsAgreeing"] != 0 or cross_code["byReferenceCode"].get("BAD_USER_INPUT"):
        failures.append("the subCode rule table filed a guard-code/reference vs internal-code/port leg "
                        "under the reference code, so a category change would read as a stamping "
                        "difference: %r" % dict(cross_code["byReferenceCode"]))
    same_code = {"legs": [], "byReferenceCode": {}, "legsCompared": 0, "legsAgreeing": 0}
    internal_bare = envelope(200, {"errors": [{"message": "x", "extensions": {
        "code": "INTERNAL_SERVER_ERROR"}}]}, "application/json")
    internal_stamp = envelope(200, {"errors": [{"message": "x", "extensions": {
        "code": "INTERNAL_SERVER_ERROR", "subCode": "INVALID_INVITATION"}}]}, "application/json")
    sub_code_rule_record("internal-stamp:metadata", internal_bare, internal_stamp, same_code)
    same_cell = same_code["byReferenceCode"].get("INTERNAL_SERVER_ERROR") or {}
    if same_cell.get("referenceStamping") != 0 or same_cell.get("portStamping") != 1 \
            or same_cell.get("legsAgreeing") != 0:
        failures.append("the subCode rule table does not flag a port subCode the reference does not "
                        "stamp on the same code, which is the divergence class this leg exists for: %r"
                        % same_cell)
    env_with = envelope(200, {"errors": [{"message": "x", "extensions": {"code": "Y"},
                                          "locations": [{"line": 1, "column": 2}]}]},
                        "application/json; charset=utf-8")
    env_without = envelope(200, {"errors": [{"message": "x", "extensions": {"code": "Y"}}]},
                           "application/json")
    if env_with["hasLocations"] is not True or env_without["hasLocations"] is not False:
        failures.append("envelope does not measure whether the first error carries locations, so the "
                        "locations blind spot stays invisible")
    if env_with["contentType"] != "application/json; charset=utf-8" \
            or env_without["contentType"] != "application/json":
        failures.append("envelope does not carry the measured response content-type")
    if is_expired_verdict({"code": "UNAUTHENTICATED", "message": "Token has expired."}) is not True:
        failures.append("the expired verifier does not recognise the real expiry rejection, so an "
                        "unproven #219 case would report parity")
    if is_expired_verdict({"code": "UNAUTHENTICATED", "message": "Token invalid."}):
        failures.append("the expired verifier accepts a non-expiry rejection, so a forged-token leg that "
                        "never reached expiry would read as parity")
    if jwt_claims("a.b.c") != {} or jwt_claims(None) != {}:
        failures.append("jwt_claims does not return an empty claim set for a malformed token, so the "
                        "expired-token age proof would raise instead of marking the case unproven")
    import base64 as _b64

    def _aged_jwt(exp_value):
        def _seg(obj):
            return _b64.urlsafe_b64encode(json.dumps(obj).encode()).decode().rstrip("=")
        return "%s.%s.sig" % (_seg({"alg": "HS256", "typ": "JWT"}), _seg({"exp": exp_value}))

    _probe_now = 1000000
    _aged = _aged_jwt(_probe_now - 10)
    _live = _aged_jwt(_probe_now + 3600)
    _stale = _aged_jwt(_probe_now - REF_TOKEN_KEEP_SECONDS - 5)
    _spent, _kept = take_expired_ref_token([{"token": _aged}, {"token": _live}], _probe_now)
    if _spent != _aged or len(_kept) != 2 or _kept[0].get("token") != _aged or _kept[1].get("token") != _live:
        failures.append("take_expired_ref_token does not pick exactly the aged reference token and keep "
                        "both entries, so the #219 probe either spends a token whose exp is still in the "
                        "future or throws away the aged entry the next run needs")
    _again, _kept_again = take_expired_ref_token(_kept, _probe_now)
    if _again != _aged or len(_kept_again) != 2:
        failures.append("take_expired_ref_token cannot reuse the aged reference token, so the expiry case "
                        "flips between measured and unproven from run to run and the ledger oscillates")
    if ref_token_exp("a.b.c") or ref_token_exp(None) or ref_token_exp(_aged) != _probe_now - 10:
        failures.append("ref_token_exp does not report 0 for an unusable token and the real exp for a "
                        "readable one, so the chronicle could keep an entry no run can age")
    _stored = keep_ref_token(_kept, _live, _probe_now)
    if (len(_stored) != 3 or _stored[0].get("token") != _aged or _stored[1].get("token") != _live
            or _stored[-1].get("exp") != _probe_now + 3600 or not _stored[-1].get("storedAt")):
        failures.append("keep_ref_token does not hold the aged entry AND the live entry AND append the "
                        "live reference token with its exp, so the deferred expiry probe either loses its "
                        "fuel or can never become decidable in a later run")
    _stale_kept = keep_ref_token([{"token": _stale}], None, _probe_now)
    if len(_stale_kept) != 1 or _stale_kept[0].get("token") != _stale:
        failures.append("keep_ref_token drops the aged reference token, so once the only expired entry "
                        "exists it disappears and the #219 expiry case can never be proved again")
    _many = [{"token": _aged_jwt(_probe_now - 10 - i)} for i in range(REF_TOKEN_EXPIRED_KEEP + 2)]
    if len(keep_ref_token(_many, None, _probe_now)) != REF_TOKEN_EXPIRED_KEEP:
        failures.append("keep_ref_token does not bound the aged entries it holds, so the chronicle grows "
                        "without limit across runs")
    if keep_ref_token(_kept, "a.b.c", _probe_now) != _kept:
        failures.append("keep_ref_token stores a token with no readable exp, so a later run cannot tell "
                        "it from a genuinely aged reference token")
    if load_ref_token_chronicle("/tmp/definitely-not-a-chronicle.json") != []:
        failures.append("load_ref_token_chronicle does not treat a missing sidecar as empty, so the "
                        "first run after a /tmp sweep would raise instead of filing the gap")
    if not save_ref_token_chronicle([], "/tmp/nudge-chronicle-selftest.json"):
        failures.append("save_ref_token_chronicle cannot write the sidecar, so aged tokens would never "
                        "be available to the next measure run")
    try:
        _mode = _os_stat_perm("/tmp/nudge-chronicle-selftest.json")
    except OSError:
        _mode = None
    if _mode is not None and _mode & 0o077:
        failures.append("the reference-token chronicle is world-readable, so a credential file would be "
                        "exposed to every process on the host")
    try:
        os.remove("/tmp/nudge-chronicle-selftest.json")
    except OSError:
        pass
    if expired_port_secret({"APP_SECRET": '"exported"'}) != ("exported", "env"):
        failures.append("expired_port_secret does not prefer the exported APP_SECRET (or does not strip "
                        "its quotes), so a forged expired token is signed with a secret the running "
                        "instance never had and the port answers its signature refusal instead of its "
                        "expiry refusal")
    if expired_port_secret({"APP_SECRET": '"e"', "NUDGE_SERVER_ENV": "/tmp/unused.env"},
                           file_reader=lambda _p: 'APP_SECRET="f"\n') != ("e", "env"):
        failures.append("expired_port_secret reads a fixed env file even when APP_SECRET is exported, so "
                        "the secret the measure run fingerprint-matched to the live signing key is "
                        "ignored and the #219 port half scores a divergence it cannot fix")
    if expired_port_secret({"NUDGE_SERVER_ENV": "/tmp/unused.env"},
                           file_reader=lambda _p: 'OTHER=1\nAPP_SECRET="f"\n') != ("f", "file"):
        failures.append("expired_port_secret does not fall back to the env file the caller names, so a "
                        "standalone differ run cannot mint an expired port token at all")
    if expired_port_secret({"NUDGE_SERVER_ENV": "/tmp/unused.env"},
                           file_reader=lambda _p: 'OTHER=1\n') != ("", "no-secret"):
        failures.append("expired_port_secret invents a secret when the env file has none, so the expiry "
                        "leg would sign with garbage and be reported as a product divergence")

    def _unreadable_env(_p):
        raise OSError("no such env file")

    if expired_port_secret({"NUDGE_SERVER_ENV": "/tmp/definitely-not-an-env"},
                           file_reader=_unreadable_env) != ("", "missing-file"):
        failures.append("expired_port_secret raises instead of reporting an unreadable env file, so the "
                        "battery would die rather than stamp the source it could not read")
    unresolved_probe = {"broken": "x.rs:0"}
    if not [k for k in ("broken",) if str(unresolved_probe.get(k, "")).endswith(":0")]:
        failures.append("the loud anchor guard predicate never flags an unresolved :0 anchor, so a "
                        "missing anchor would still fall back invisibly")
    for line in failures:
        log("FAIL fidelity: %s" % line)
    if failures:
        log("differ-fidelity-selftest: %d check(s) failed" % len(failures))
        return 1
    log("differ-fidelity-selftest: dispatcher family resolves %d /rest/metadata routes from %s while a "
        "literal scan sees 0 of them (the format! fixture yields only its catch-all); POST-probing "
        "resolves /webhooks/cloudflare (reference 500 handler) and keeps /auth/sign-up as a real POST "
        "cannot-route; live-union metadata membership surfaces a root the source table omits and drops "
        "a root it over-declares; the UNION leg reads UNION_REGISTRY before TYPE_REGISTRY and keeps "
        "its reachability classes separate; the reference scan recovers %d alias path(s) and %d "
        "wildcard mount(s) "
        "it used to drop; the framing leg sees etag, 405-vs-404, CORS-policy, length and refusal-text "
        "divergences and stays silent when both sides only reflect their own origin; the core leg reads "
        "%d hand-dispatched core root(s) from the const and flags %d of them as served without schema; "
        "the union leg sees %d union(s) against %d ROOT_FIELDS/ARG_SPECS root names and %d "
        "OBJECT_FIELD_TYPES triples, with the battery guard refusing a run that loses any of the %d "
        "pinned union cases" % (
            len(meta_routes), meta_anchor, len(trust["referenceAliasPathsRecovered"]), len(wild),
            len(live_view), sum(1 for v in live_view.values() if not v["published"]),
            len(ureg),
            len(set(pmeta["rootFieldNames"]) | set(pmeta["argSpecNames"])), len(oft), len(pinned)))
    return 0


def enum_selftest():
    """Server-free check of the enum deprecation leg (defect 4).

    The name/order rows are produced by the unchanged loop in `main`, so this test only
    exercises the additive helper: it must emit one `enum-value-deprecated` plus one
    `enum-value-deprecation-reason` row per reference-deprecated value, nothing for live
    values, and it must never emit a name/order kind.
    """
    failures = []

    def run(plane, ref_values, ref_depr, port_set, port_depr):
        rows = []

        def add(surface, case, ref, port, line, kind="op-surface", note=None, known=None):
            rows.append({"surface": surface, "case": case, "reference": ref, "port": port,
                         "kind": kind})
        enum_deprecation_rows(add, plane, "E", ref_values, ref_depr, port_set, port_depr, "f.rs:1")
        return rows

    # the query must actually ask for the two deprecation fields
    if "enumValues(includeDeprecated: true){ name isDeprecated deprecationReason }" not in BULK_TYPES:
        failures.append("BULK_TYPES does not request enumValue isDeprecated/deprecationReason")
    # the deprecation kinds must be excluded from the name/order count
    if set(ENUM_DEPRECATION_KINDS) & set(ENUM_NAME_ORDER_KINDS):
        failures.append("a deprecation kind is double-listed as a name/order kind")

    canvas_reason = "Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior."
    # metadata plane: reference deprecates CANVAS, port omits it, port has no deprecation map
    meta = run("metadata", ["GRID", "VERTICAL_LIST", "CANVAS"],
               {"GRID": (False, None), "VERTICAL_LIST": (False, None),
                "CANVAS": (True, canvas_reason)},
               {"GRID", "VERTICAL_LIST"}, None)
    kinds = [r["kind"] for r in meta]
    if kinds != ["enum-value-deprecated", "enum-value-deprecation-reason"]:
        failures.append("metadata deprecated value emitted %r, wanted the two deprecation kinds" % kinds)
    if any(r["kind"] in ENUM_NAME_ORDER_KINDS for r in meta):
        failures.append("the deprecation helper emitted a name/order kind")
    dep = next((r for r in meta if r["kind"] == "enum-value-deprecated"), {})
    rea = next((r for r in meta if r["kind"] == "enum-value-deprecation-reason"), {})
    if canvas_reason not in str(dep.get("reference")):
        failures.append("enum-value-deprecated did not carry the reason text: %r" % dep)
    if "omits CANVAS" not in str(dep.get("port")):
        failures.append("metadata deprecated row did not note the port omits the value: %r" % dep)
    if canvas_reason not in str(rea.get("reference")):
        failures.append("enum-value-deprecation-reason lost the reference reason: %r" % rea)
    if "names-only" in str(dep.get("port")) or "supplies no deprecationReason" not in str(rea.get("port")):
        failures.append("metadata rows must state the registry offers no entry: %r %r" % (dep, rea))
    if "ENUM_VALUE_DEPRECATIONS" not in str(dep.get("port")):
        failures.append("metadata deprecated row does not name the registry it looked in: %r" % dep)

    # two-sided metadata: agreement is parity and emits nothing
    agree = run("metadata", ["GRID", "VERTICAL_LIST", "CANVAS"],
                {"GRID": (False, None), "VERTICAL_LIST": (False, None),
                 "CANVAS": (True, canvas_reason)},
                {"GRID", "VERTICAL_LIST", "CANVAS"},
                {"GRID": (False, None), "VERTICAL_LIST": (False, None),
                 "CANVAS": (True, canvas_reason)})
    if agree:
        failures.append("two-sided agreement still emitted rows: %r" % agree)
    # port declares the value but not deprecated -> fires
    unmarked = run("metadata", ["GRID", "CANVAS"],
                   {"GRID": (False, None), "CANVAS": (True, canvas_reason)},
                   {"GRID", "CANVAS"}, {"GRID": (False, None), "CANVAS": (False, None)})
    un_dep = next((r for r in unmarked if r["kind"] == "enum-value-deprecated"), {})
    if "does NOT mark it deprecated" not in str(un_dep.get("port")):
        failures.append("metadata declared-live value not classified: %r" % un_dep)
    # port marks it deprecated with a different reason -> fires with the marker
    off = run("metadata", ["GRID", "CANVAS"],
              {"GRID": (False, None), "CANVAS": (True, canvas_reason)},
              {"GRID", "CANVAS"},
              {"GRID": (False, None), "CANVAS": (True, "Use something else.")})
    off_rea = next((r for r in off if r["kind"] == "enum-value-deprecation-reason"), {})
    if "[differs from reference]" not in str(off_rea.get("port")):
        failures.append("metadata reason mismatch not flagged: %r" % off_rea)

    # the parser must actually read the registry out of the port source
    try:
        parsed = parse_port_metadata()
    except SystemExit:
        parsed = {}
    source = ""
    try:
        with open(SELECTION_RS) as handle:
            source = handle.read()
    except OSError:
        pass
    if "const ENUM_VALUE_DEPRECATIONS" in source:
        view = parsed.get("enumValueDeprecation") or {}
        canvas = (view.get("PageLayoutTabLayoutMode") or {}).get("CANVAS")
        if not canvas or not canvas[0] or canvas[1] != canvas_reason:
            failures.append("parse_port_metadata did not read the CANVAS deprecation: %r" % (canvas,))
        grid = (view.get("PageLayoutTabLayoutMode") or {}).get("GRID")
        if grid != (False, None):
            failures.append("a live value must parse as not-deprecated, got %r" % (grid,))

    # vacuity guard: a value the reference does NOT deprecate emits nothing
    live = run("metadata", ["GRID", "VERTICAL_LIST"],
               {"GRID": (False, None), "VERTICAL_LIST": (False, None)},
               {"GRID", "VERTICAL_LIST"}, None)
    if live:
        failures.append("non-deprecated values emitted rows: %r" % live)

    # core plane, two-sided: reference deprecates X (R1); port marks X deprecated with R2 (differs)
    core = run("core", ["A", "B", "X"],
               {"A": (False, None), "B": (True, "R1"), "X": (True, "R1")},
               {"A", "B", "X"}, {"B": (True, "R2"), "X": (False, None)})
    core_dep = [r for r in core if r["kind"] == "enum-value-deprecated"]
    core_rea = {(r["case"].split(":")[-1]): r for r in core if r["kind"] == "enum-value-deprecation-reason"}
    if len(core_dep) != 2:
        failures.append("core two-sided: expected 2 deprecated rows, got %d" % len(core_dep))
    b_reason = core_rea.get("B", {})
    if "[differs from reference]" not in str(b_reason.get("port")):
        failures.append("core two-sided reason did not flag the differing port reason: %r" % b_reason)
    x_dep = next((r for r in core_dep if "X" in str(r.get("case"))), {})
    if "does NOT mark it deprecated" not in str(x_dep.get("port")):
        failures.append("core two-sided missed port declaring the value live: %r" % x_dep)
    # core plane, port omits the deprecated value entirely
    omit = run("core", ["A", "Q"], {"A": (False, None), "Q": (True, "gone")},
               {"A"}, {"A": (False, None)})
    om_dep = next((r for r in omit if r["kind"] == "enum-value-deprecated"), {})
    if "omits the deprecated value Q" not in str(om_dep.get("port")):
        failures.append("core omit-of-deprecated value not classified: %r" % om_dep)

    for line in failures:
        log("FAIL %s" % line)
    if failures:
        log("enum-selftest: %d check(s) failed" % len(failures))
        return 1
    log("enum-selftest: a port with no registry entry yields reference-only rows (omits/declares, "
        "supplies no reason); with the registry read from source, agreement emits nothing while "
        "declared-live / different-reason / omitted each fire; core is two-sided; live values emit "
        "nothing; deprecation kinds kept out of rowsEmitted")
    return 0


def deprecation_selftest():
    """Server-free check of the field/root-field/argument/input-field deprecation leg.

    The leg must fire on a changed flag and on a changed reason, stay silent on parity and on a member
    that only one schema declares (the name-set legs already file that), and mark a single-sided plane
    with a `deprecation-unmeasurable` row instead of passing quietly.
    """
    failures = []

    def side(types, roots=None, root_arg_depr=None):
        out = {"types": types, "roots": roots or {}}
        if root_arg_depr is not None:
            out["rootArgDeprecation"] = root_arg_depr
        return out

    def run(ref, port, port_has_column, plane="core", prior_rows=()):
        rows = []

        def add(surface, case, ref, port_, line, kind="op-surface", note=None, known=None):
            rows.append({"surface": surface, "case": case, "reference": ref, "port": port_,
                         "portFileLine": line, "kind": kind, "note": note})
        summary = deprecation_contract_rows(
            add, plane, ref, port.get("types") or {}, lambda kind: port.get("roots", {}).get(kind) or {},
            lambda kind, field: ((port.get("roots") or {}).get(kind) or {}).get(field, {}).get("args") or {},
            port.get("rootArgDeprecation"), port_has_column,
            lambda cls, tname, member, parent=None: "%s.rs:x" % cls, prior_rows)
        return rows, summary

    reason = "Use scope instead."
    live = (False, None)
    dep = (True, reason)

    for selection in DEPRECATION_SELECTIONS:
        if selection not in BULK_TYPES and selection not in ROOT_ARGS:
            failures.append("no introspection query asks for %r" % selection)
    if set(DEPRECATION_KINDS) & (set(ENUM_DEPRECATION_KINDS) | set(ENUM_NAME_ORDER_KINDS)):
        failures.append("a deprecation kind is double-listed as an enum kind")

    object_ref = side({"Widget": {"kind": "OBJECT", "fields": {"gridPosition": {}, "title": {}},
                                  "fieldDeprecation": {"gridPosition": dep, "title": live}}})
    object_port = {"Widget": {"fields": {"gridPosition": {}, "title": {}},
                              "fieldDeprecation": {"gridPosition": dep, "title": live}}}

    # parity: both sides deprecate the field for the same reason -> nothing
    rows, summary = run(object_ref, side(object_port), True)
    if rows:
        failures.append("field parity emitted rows: %r" % rows)
    if summary["classes"]["field"]["scored"] != 1:
        failures.append("field parity did not score the deprecated member: %r" % summary["classes"]["field"])

    # flag differs: reference deprecates, the port declares the same field live -> fires
    port_flag = {"Widget": {"fields": {"gridPosition": {}},
                            "fieldDeprecation": {"gridPosition": live, "title": live}}}
    rows, summary = run(object_ref, side(port_flag), True)
    kinds = [r["kind"] for r in rows]
    if kinds != ["field-deprecated"]:
        failures.append("changed flag emitted %r, wanted one field-deprecated row" % kinds)
    if rows and "declares it without deprecation" not in str(rows[0]["port"]):
        failures.append("changed-flag row does not state the port keeps it live: %r" % rows[0])
    if rows and rows[0]["surface"] != "core/field":
        failures.append("field row landed on surface %r" % rows[0]["surface"])

    # reason differs: both deprecated, different text -> fires with the marker
    port_reason = {"Widget": {"fields": {"gridPosition": {}},
                              "fieldDeprecation": {"gridPosition": (True, "Use position instead."),
                                                   "title": live}}}
    rows, summary = run(object_ref, side(port_reason), True)
    if [r["kind"] for r in rows] != ["field-deprecated"]:
        failures.append("changed reason emitted %r" % [r["kind"] for r in rows])
    if rows and "[reason differs from reference]" not in str(rows[0]["port"]):
        failures.append("changed-reason row not flagged: %r" % rows[0])

    # one side only: the port does not declare the deprecated field at all -> no deprecation row, but a
    # marker when nothing else in the run names that type
    port_absent = {"Widget": {"fields": {"title": {}}, "fieldDeprecation": {"title": live}}}
    rows, summary = run(object_ref, side(port_absent), True)
    dep_rows = [r for r in rows if r["kind"] != DEPRECATION_MARKER_KIND]
    if dep_rows:
        failures.append("a member the port omits got a deprecation row: %r" % dep_rows)
    if [r["case"] for r in rows if r["kind"] == DEPRECATION_MARKER_KIND] != ["type-absent:Widget"]:
        failures.append("uncovered type did not get a marker row: %r" % rows)
    marker = rows[-1]
    if not str(marker["note"]).startswith("measurement gap:"):
        failures.append("uncovered-type marker is not a measurement gap: %r" % marker)
    if summary["classes"]["field"]["declaredOnOneSideOnly"] != 1:
        failures.append("one-side-only member not tallied: %r" % summary["classes"]["field"])
    if summary["classes"]["field"]["referenceDeprecated"] != 1:
        failures.append("reference denominator lost the one-side-only member: %r" %
                        summary["classes"]["field"])
    # the same member, but another leg already filed the type -> no marker, no double-count
    filed = [{"surface": "core/dto", "case": "Widget.gridPosition", "kind": "dto-field-missing",
              "reference": "reference declares String", "port": "absent"}]
    rows, summary = run(object_ref, side(port_absent), True, prior_rows=filed)
    if rows:
        failures.append("a type another leg already filed got a marker row: %r" % rows)
    if summary["uncoveredTypeRows"] != 0:
        failures.append("uncovered tally wrong for a filed type: %r" % summary)

    # input fields take their own kind
    input_ref = side({"Filter": {"kind": "INPUT_OBJECT", "inputFields": {"visibility": {}},
                                 "inputFieldDeprecation": {"visibility": dep}}})
    input_port = {"Filter": {"inputFields": {"visibility": {}},
                             "inputFieldDeprecation": {"visibility": live}}}
    rows, summary = run(input_ref, side(input_port), True)
    if [r["kind"] for r in rows] != ["input-field-deprecated"]:
        failures.append("input field emitted %r" % [r["kind"] for r in rows])
    if rows and rows[0]["surface"] != "core/input-field":
        failures.append("input-field row landed on surface %r" % rows[0]["surface"])

    # root fields and arguments
    root_ref = side({"Mutation": {"kind": "OBJECT",
                                 "fields": {"uploadAppTarball": {"args": {"file": {}}}},
                                 "fieldDeprecation": {"uploadAppTarball": dep}}},
                    roots={"Mutation": {"uploadAppTarball": {"args": {"file": {}}}}},
                    root_arg_depr={"Mutation": {"uploadAppTarball": {"file": dep}}})
    root_port = side({"Mutation": {"kind": "OBJECT", "fields": {"uploadAppTarball": {"args": {"file": {}}}},
                                   "fieldDeprecation": {"uploadAppTarball": live}}},
                      roots={"Mutation": {"uploadAppTarball": {"args": {"file": {}}}}},
                      root_arg_depr={"Mutation": {"uploadAppTarball": {"file": live}}})
    rows, summary = run(root_ref, root_port, True)
    got = sorted(r["kind"] for r in rows)
    if got != ["argument-deprecated", "root-field-deprecated"]:
        failures.append("root/argument classes emitted %r" % got)
    for cls in ("rootField", "argument"):
        if summary["classes"][cls]["rows"] != 1:
            failures.append("%s class tallied %r" % (cls, summary["classes"][cls]))

    # single-sided plane: rows fire from the reference flag and each class gets an unmeasurable marker
    rows, summary = run(object_ref, side(object_port), False, plane="metadata")
    if [r["kind"] for r in rows if r["kind"] != DEPRECATION_MARKER_KIND] != ["field-deprecated"]:
        failures.append("single-sided field leg emitted %r" % [r["kind"] for r in rows])
    if rows and "no deprecation column" not in str(rows[0]["port"]):
        failures.append("single-sided row does not name the missing column: %r" % rows[0])
    markers = [r for r in rows if r["kind"] == DEPRECATION_MARKER_KIND]
    if [r["case"] for r in markers] != ["port-side-source:field"]:
        failures.append("marker rows are %r, wanted one for the field class" % [r["case"] for r in markers])
    if not str(markers[0]["note"]).startswith("measurement gap:"):
        failures.append("marker note is not a measurement gap: %r" % markers[0]["note"])
    if summary["markerRows"] != 1 or not summary["portSideFromSource"]:
        failures.append("single-sided summary wrong: %r" % summary)
    if rows and any(r["kind"] in ENUM_DEPRECATION_KINDS for r in rows):
        failures.append("the deprecation leg emitted an enum kind")

    # Every class must CLOSE, not only fire: the same fixture with the port declaring the reference's
    # pair on all four classes emits nothing, and breaking one class moves exactly that class's row.
    def close_ref_side():
        return side({
            "Widget": {"kind": "OBJECT", "fields": {"gridPosition": {}, "title": {}},
                       "fieldDeprecation": {"gridPosition": dep, "title": live}},
            "Filter": {"kind": "INPUT_OBJECT", "inputFields": {"visibility": {}},
                       "inputFieldDeprecation": {"visibility": dep}},
            "Mutation": {"kind": "OBJECT",
                         "fields": {"uploadAppTarball": {"args": {"file": {}}}},
                         "fieldDeprecation": {"uploadAppTarball": dep}},
        }, roots={"Mutation": {"uploadAppTarball": {"args": {"file": {}}}}},
           root_arg_depr={"Mutation": {"uploadAppTarball": {"file": dep}}})

    def close_port_side(break_cls=None):
        field_depr = {"gridPosition": dep, "title": live}
        input_depr = {"visibility": dep}
        root_depr = {"uploadAppTarball": dep}
        arg_depr = {"Mutation": {"uploadAppTarball": {"file": dep}}}
        if break_cls == "field":
            field_depr = {"gridPosition": live, "title": live}
        elif break_cls == "inputField":
            input_depr = {"visibility": live}
        elif break_cls == "rootField":
            root_depr = {"uploadAppTarball": live}
        elif break_cls == "argument":
            arg_depr = {"Mutation": {"uploadAppTarball": {"file": live}}}
        return side({
            "Widget": {"fields": {"gridPosition": {}, "title": {}}, "fieldDeprecation": field_depr},
            "Filter": {"inputFields": {"visibility": {}}, "inputFieldDeprecation": input_depr},
            "Mutation": {"fields": {"uploadAppTarball": {"args": {"file": {}}}},
                         "fieldDeprecation": root_depr},
        }, roots={"Mutation": {"uploadAppTarball": {"args": {"file": {}}}}},
           root_arg_depr=arg_depr)

    rows, summary = run(close_ref_side(), close_port_side(), True, plane="metadata")
    if rows:
        failures.append("a port declaring the reference pair on all four classes emitted rows: %r" % rows)
    for cls in DEPRECATION_CLASSES:
        if summary["classes"][cls]["scored"] != 1 or summary["classes"][cls]["rows"] != 0:
            failures.append("closing case did not score %s cleanly: %r" % (cls, summary["classes"][cls]))
    if summary["markerRows"] != 0 or summary["portSideFromSource"]:
        failures.append("a port half read from a deprecation column still reported a source gap: %r" % summary)

    for cls, kind, surface in (("field", "field-deprecated", "metadata/field"),
                               ("inputField", "input-field-deprecated", "metadata/input-field"),
                               ("rootField", "root-field-deprecated", "metadata/root-field"),
                               ("argument", "argument-deprecated", "metadata/argument")):
        rows, summary = run(close_ref_side(), close_port_side(cls), True, plane="metadata")
        got = [r["kind"] for r in rows]
        if got != [kind]:
            failures.append("breaking %s on the metadata plane emitted %r, wanted [%r]"
                           % (cls, got, kind))
        if rows and rows[0]["surface"] != surface:
            failures.append("%s row landed on surface %r" % (cls, rows[0]["surface"]))
        if summary["classes"][cls]["rows"] != 1:
            failures.append("%s class tallied its own row wrong: %r" % (cls, summary["classes"][cls]))
        for other in DEPRECATION_CLASSES:
            if other == cls:
                continue
            if summary["classes"][other]["rows"] != 0:
                failures.append("breaking %s also fired %s: %r" % (cls, other, summary["classes"][other]))

    # The port half of the metadata leg is the four deprecation registries, so the registries must
    # carry the tracked reference capture pair-for-pair. Server-free: no port or reference instance.
    capture_path = os.path.join(
        REPO, "rust", "parity", "deprecation", "reference-live-2026-12-03.json")
    if not os.path.exists(capture_path):
        failures.append("the tracked reference capture is missing at %s" % capture_path)
    else:
        meta = json.load(open(capture_path))["planes"]["/metadata"]["deprecations"]
        port_meta = parse_port_metadata()
        ops = port_meta["ops"]
        closed = dict(field=0, rootField=0, argument=0, inputField=0)
        unclosed = []
        closed_pairs = set()
        member_fields = union_member_field_index(port_meta)
        for cls, key, member_key in (("field", "objectFields", "field"),
                                     ("rootField", "rootFields", "field"),
                                     ("argument", "arguments", "arg"),
                                     ("inputField", "inputFields", "inputField")):
            for row in meta.get(key) or []:
                owner, member = row.get("type"), row.get(member_key)
                if cls == "field":
                    got = (port_meta["fieldDeprecation"].get(owner) or {}).get(member)
                    declared = member in (
                        (port_meta["typeRegistry"].get(owner) or {}).get("fields") or {}) or (
                        member in member_fields.get(owner, set()))
                elif cls == "rootField":
                    got = (port_meta["rootFieldDeprecation"].get(owner) or {}).get(member)
                    declared = member in ops
                elif cls == "argument":
                    got = ((port_meta["argumentDeprecation"].get(owner) or {})
                           .get(row.get("field")) or {}).get(member)
                    declared = member in ((ops.get(row.get("field")) or {}).get("args") or {})
                else:
                    got = (port_meta["inputFieldDeprecation"].get(owner) or {}).get(member)
                    declared = member in (port_meta["inputTypes"].get(owner) or [])
                if got == (True, row.get("reason")) and declared:
                    closed[cls] += 1
                    closed_pairs.add("%s/%s.%s" % (cls, owner, member))
                else:
                    unclosed.append("%s/%s.%s" % (cls, owner, member))
        if closed != {"field": 30, "rootField": 11, "argument": 1, "inputField": 8}:
            failures.append("the registries close %r, wanted 30/11/1/8" % closed)
        if unclosed:
            failures.append("the registries leave %r undeclared, wanted none now that both enclosing "
                            "types are declared" % sorted(unclosed))
        for formerly_absent in ("field/RichTextBody.blocknote", "inputField/IndexFilter.isCustom"):
            if formerly_absent not in closed_pairs:
                failures.append("%s is not closed by the four registries" % formerly_absent)
        if sum(closed.values()) + len(unclosed) != sum(
                len(meta.get(k) or []) for k in
                ("objectFields", "rootFields", "arguments", "inputFields")):
            failures.append("the closure census does not add up to the capture: %r + %r"
                            % (closed, unclosed))

    for line in failures:
        log("FAIL %s" % line)
    if failures:
        log("deprecation-selftest: %d check(s) failed" % len(failures))
        return 1
    log("deprecation-selftest: parity and one-side-only members emit nothing while a changed flag, a "
        "changed reason, a root field, an argument and an input field each fire with their own kind; all "
        "four classes close when the port declares the reference pair, and breaking one class moves only "
        "that class's row; a plane with no port deprecation column fires from the reference alone and "
        "adds a `measurement gap` marker row; the port's four deprecation registries carry 30 field, 11 "
        "root-field, 1 argument and 8 input-field pairs of the tracked reference capture verbatim, "
        "including the union member whose field list comes from UNION_REGISTRY rather than "
        "TYPE_REGISTRY, so no reference pair is left unmeasurable on `/metadata` since both enclosing "
        "types are declared; the "
        "deprecation kinds stay out of the enum kinds")
    return 0


def enum_coverage_blocks(cov):
    """The per-plane enum blocks out of an artifact's coverage, in whichever shape it stores them.

    An artifact re-rendered by `--ledger-only` was written by the tool version that produced it, and
    captures before the block moved inside its plane keep it as a sibling of the planes.
    """
    blocks = dict(
        (plane, block["enumValues"]) for plane, block in cov.items()
        if isinstance(block, dict) and isinstance(block.get("enumValues"), dict))
    blocks.update(cov.get("enumValues") or {})
    return blocks


def coverage_log_lines(plane, block):
    """Render the coverage line for a plane plus the union-leg detail line when the plane carries one.

    A plane dict holds coverage blocks and evidence values together, so only the blocks feed the
    matched/declared line.
    """
    lines = ["coverage %s: %s" % (plane, " | ".join(
        "%s %s/%s=%s%%" % (k, v["portMatches"], v["referenceDeclared"], v["pct"])
        for k, v in block.items()
        if k != "mismatched" and isinstance(v, dict)
        and all(key in v for key in ("portMatches", "referenceDeclared", "pct"))))]
    leg = block.get("unionLeg")
    if leg:
        lines.append("  union leg: %s" % ", ".join(
            "%s via %s (%d/%d members, %d unvalidated root(s), %d field(s) without a leaf pin)"
            % (name, ev["table"], ev["declaredMembers"], ev["referenceMembers"],
               len(ev["unvalidatedRoots"]), len(ev["withoutLeafPin"]))
            for name, ev in leg.items()))
    enums = block.get("enumValues")
    if enums:
        lines.append("  enum values %s: %d/%d compared enums declare the reference's values in the "
                     "reference's order (%d row(s), %d deprecation row(s) over %d deprecated "
                     "value(s))" % (plane, enums["valueOrderMatches"], enums["compared"],
                                    enums["rowsEmitted"], enums["deprecationRows"],
                                    enums["deprecatedReferenceValues"]))
    depr = block.get("deprecation")
    if depr:
        lines.append("  deprecation %s: %s | %d row(s) over %d reference-deprecated member(s), "
                     "%d unmeasurable marker row(s), port half %s" % (
                         plane,
                         ", ".join("%s %d row(s) of %d scored/%d reference" % (
                             cls, entry["rows"], entry["scored"], entry["referenceDeprecated"])
                             for cls, entry in depr["classes"].items()),
                         sum(entry["rows"] for entry in depr["classes"].values()),
                         sum(entry["referenceDeprecated"] for entry in depr["classes"].values()),
                         depr["markerRows"],
                         "source registries (no introspection)" if depr["portSideFromSource"]
                         else "introspected"))
    return lines


DISPATCH_SELFTEST_AI_PORT_BODY = ('{"statusCode":400,"error":"BadRequestException","messages":'
                                  '["\'generate-text\' is not a valid UUID"]}')
# The two /rest/companies heads the batch-W artifact recorded (reference 1,917 bytes, port 1,864), cut
# where the probes cut them. The control leg clears or nothing clears, so its real fixture is pinned here.
DISPATCH_SELFTEST_CONTROL_REF = ('{"data":{"companies":[{"id":"5ce57075-dffa-4c86-9703-1b6cf6c5fdf7",'
                                 '"updatedBy":{"source":"')
DISPATCH_SELFTEST_CONTROL_PORT = ('{"data":{"companies":[{"createdAt":"2026-11-28T16:44:12.635Z",'
                                  '"searchVector":"\'initech\':1"')
DISPATCH_SELFTEST_FIXTURES = (
    ("the measured #287 swallow", 200, '{"data":[{"id":"1","name":"n"}]}', 400,
     DISPATCH_SELFTEST_AI_PORT_BODY, "status class"),
    ("same error status, different envelope keys", 400,
     '{"statusCode":400,"error":"BadRequestException","message":"bad"}', 400,
     DISPATCH_SELFTEST_AI_PORT_BODY, "envelope"),
    ("error status codes differ", 404, '{"statusCode":404,"error":"NotFoundException"}', 400,
     DISPATCH_SELFTEST_AI_PORT_BODY, "status code"),
    ("html where the port answers json", 200, "<!doctype html><html><body>spa</body></html>", 200,
     '{"data":[]}', "answer kind"),
    ("both succeed on different top-level keys", 200, '{"data":{"company":{}},"meta":{"total":1}}',
     200, '{"data":{"company":{}}}', "envelope"),
    ("a 200 pair where the closed side carries a key the other head never reaches", 200,
     '{"data":{"company":{"id":"1"}},"meta":{"total":1}}', 200, '{"data":{"company":{"id":"1"}},"me',
     "envelope"),
    ("a 400 head truncated before its root closed", 400, '{"statusCode":400,"error":"BadReq', 400,
     '{"statusCode":400,"error":"BadRequestException"}', "error head truncated"),
)
DISPATCH_SELFTEST_CLEARS = (
    ("a success pair one step apart in code", 201, '{"data":{"company":{"id":"1"}}}', 200,
     '{"data":{"company":{"id":"1"}}}'),
    ("a 200 pair whose row payloads differ", 200, '{"data":[{"id":"1"},{"id":"2"}]}', 200,
     '{"data":[{"id":"9"}]}'),
    ("nested payload keys differ", 200, '{"data":[{"workflowCount":1}]}', 200,
     '{"data":[{"nudgeWorkflowCount":1}]}'),
    ("two same-shaped 400 refusals differing in wording", 400,
     '{"statusCode":400,"error":"BadRequestException","messages":["x"]}', 400,
     '{"statusCode":400,"error":"BadRequestException","messages":["y"]}'),
    ("the published control pair, both heads truncated at the probe limit", 200,
     DISPATCH_SELFTEST_CONTROL_REF, 200, DISPATCH_SELFTEST_CONTROL_PORT),
)
# Both halves of `/rest/dashboards/11111111-1111-1111-1111-111111111111/duplicate` answer this exact
# record-dispatcher refusal (#251's surviving row), captured in
# rust/parity/rest-dispatch-2/route-missing-2026-12-04/dashboards-duplicate-legs.json. It sits between the
# windows the two capture helpers used to use, so the row could never reach a closed root on the reference
# side no matter what the port answered.
DISPATCH_SELFTEST_DASH_BODY = (
    b'{"statusCode":400,"error":"BadRequestException","messages":["Query path '
    b"'/rest/dashboards/11111111-1111-1111-1111-111111111111/duplicate' invalid. Valid examples: "
    b'/rest/companies/id or /rest/companies or /rest/batch/companies"]}'
)
DISPATCH_SELFTEST_LONG_BODY = (
    b'{"statusCode":400,"error":"BadRequestException","messages":["' + b"x" * 200 + b'"]}'
)

# The measured control asymmetry (ledger run 2026-12-04T13:45Z on dec54aa3): the reference's
# /rest/companies answer runs past the evidence head inside its rows, so a head-window read shows only
# `data`, while the port's shorter answer closes its root within the same window and shows all three keys.
# The control reported "envelope ref=json[data] port=json[data,pageInfo,totalCount]" for two envelopes a
# full read proves identical, and because this pair gates the bucket it filed every reference path as
# route-missing. The fixture reproduces the shape at BOTH windows so the pin breaks if either changes.
def _control_pair(row_count):
    rows = ",".join('{"id":"5ce57075-dffa-4c86-9703-1b6cf6c5%03d","name":"company %d",'
                    '"createdAt":"2026-11-28T16:44:12.635Z","archived":false,"value":%d}'
                    % (row, row, row * 7) for row in range(row_count))
    return ('{"data":{"companies":[%s]},"pageInfo":{"hasNextPage":false,"endCursor":null},'
            '"totalCount":%d}' % (rows, row_count))


class _StubbedResponse:
    """The 2xx shape `get()`/`http_probe()` consume: a status, a readable body, and a context manager."""

    def __init__(self, status, body):
        self.status = status
        self._body = body

    def read(self):
        return self._body

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def capture_window_legs(body):
    """Send the same bytes through both capture helpers and both branches they slice, keyed by
    (side, branch), so the window pin tests the helpers rather than the literals in their source."""
    heads = {}
    original = urllib.request.urlopen
    try:
        for branch in ("2xx", "http-error"):
            def fake(req, timeout=None, branch=branch):
                if branch == "http-error":
                    raise urllib.error.HTTPError("http://127.0.0.1/probe", 400, "Bad Request",
                                                 {}, io.BytesIO(body))
                return _StubbedResponse(400, body)
            urllib.request.urlopen = fake
            heads[("ref", branch)] = get("http://127.0.0.1/probe", None, None)[1]
            heads[("port", branch)] = http_probe("GET", "http://127.0.0.1/probe", None, None)[1]
    finally:
        urllib.request.urlopen = original
    return heads


def dispatch_clear_selftest():
    """Fixture-only proof of the #287 clearing rule, so the fix is measurable without a running pair.

    Each case names the axis the leg must report; the nested-payload case is the boundary, because this
    leg compares envelope shape rather than row data and a 200-vs-200 payload difference is a data
    claim made elsewhere."""
    failures = []
    for name, ref_status, ref_body, port_status, port_body, expect in DISPATCH_SELFTEST_FIXTURES:
        clears, axis, detail = dispatch_clear_verdict(ref_status, ref_body, port_status, port_body)
        if clears:
            failures.append("%s cleared, so an unmatched pair is back to being silent" % name)
        if expect not in (axis or ""):
            failures.append("%s reported %r instead of naming %r" % (name, axis, expect))
    for name, ref_status, ref_body, port_status, port_body in DISPATCH_SELFTEST_CLEARS:
        clears, axis, detail = dispatch_clear_verdict(ref_status, ref_body, port_status, port_body)
        if not clears or axis:
            failures.append("%s failed to clear (%r), which would re-file every path the metadata "
                            "dispatcher serves as a gap" % (name, axis))
        if not (detail["refPartial"] or detail["portPartial"]) and "truncated" in name:
            failures.append("%s lost its partiality marker, so the ledger cannot show the comparison "
                            "was made over a probed head" % name)
    brace_clears, brace_axis, brace_detail = dispatch_clear_verdict(
        200, '{"data":"a { b } c","note":1}', 200, '{"data":"x","note":2}')
    if not brace_clears or brace_axis or brace_detail["refShape"] != "json[data,note]":
        failures.append("a brace inside a string value moved the counted top-level keys (%s / %r)"
                        % (brace_detail["refShape"], brace_axis))
    transport_clears, transport_axis, _ = dispatch_clear_verdict(0, "", 400, DISPATCH_SELFTEST_AI_PORT_BODY)
    if transport_clears or "transport" not in (transport_axis or ""):
        failures.append("a transport failure on the reference side was treated as agreement (%r)"
                        % transport_axis)
    # The control pair the bucket gates on, compared at both windows: the head read must still show the
    # measured asymmetry (so the fixture stays real), the envelope read must clear it, and a delta between
    # two CLOSED envelopes must stay a proven divergence rather than be swallowed by the wider read.
    asym_ref = _control_pair(24)
    asym_port = ('{"data":{"companies":[]},"pageInfo":{"hasNextPage":false,"endCursor":null},'
                 '"totalCount":0}')
    head_clears, head_axis, head_detail = dispatch_clear_verdict(
        200, asym_ref[:PROBE_HEAD_WINDOW], 200, asym_port[:PROBE_HEAD_WINDOW])
    if head_clears or "not comparable" not in (head_axis or ""):
        failures.append("the head-window control pair (%s vs %s) read as %r instead of an unprovable "
                        "envelope delta, so this fixture no longer reproduces what gated the bucket"
                        % (head_detail["refShape"], head_detail["portShape"], head_axis))
    if head_detail["refShape"] != "json[data]":
        failures.append("the reference half of the control fixture closes inside %d bytes, so the leg is "
                        "no longer testing a truncated read" % PROBE_HEAD_WINDOW)
    wide_clears, wide_axis, wide_detail = dispatch_clear_verdict(
        200, asym_ref[:PROBE_HEAD_WINDOW], 200, asym_port[:PROBE_HEAD_WINDOW],
        ref_envelope=asym_ref, port_envelope=asym_port)
    if not wide_clears or wide_axis:
        failures.append("the same control pair read over the envelope window still fails to clear (%r), so "
                        "every reference path is back to being filed as route-missing on a fixture artifact"
                        % wide_axis)
    if wide_detail["refShape"] != "json[data,pageInfo,totalCount]" or \
            wide_detail["portShape"] != "json[data,pageInfo,totalCount]":
        failures.append("the envelope-window shapes are %s / %s, not the reference REST envelope on both "
                        "sides" % (wide_detail["refShape"], wide_detail["portShape"]))
    if wide_detail["shapeWindow"] != PROBE_ENVELOPE_WINDOW or \
            head_detail["shapeWindow"] != PROBE_HEAD_WINDOW:
        failures.append("the comparison does not record which window it read (%s vs %s), so the ledger "
                        "cannot show that a partial key set was not scored as a product delta"
                        % (head_detail["shapeWindow"], wide_detail["shapeWindow"]))
    extra_clears, extra_axis, extra_detail = dispatch_clear_verdict(
        200, asym_port, 200, asym_port[:-1] + ',"meta":{"v":1}}')
    if extra_clears or "not comparable" in (extra_axis or "") or "envelope" not in (extra_axis or ""):
        failures.append("two closed envelopes differing by one top-level key read as %r (%s), so the wider "
                        "window turns a real divergence into silence" % (extra_axis, extra_detail["portShape"]))
    for clears, control, expect in ((True, True, "covered"), (True, False, "gap"),
                                    (False, True, "gap"), (False, False, "gap")):
        if dispatch_clear_outcome(clears, control) != expect:
            failures.append("the clear/gate truth table released clears=%s control=%s as %s instead of %s"
                            % (clears, control, dispatch_clear_outcome(clears, control), expect))
    for label, body, expect_clear in (
            ("the measured 228-byte dispatcher body", DISPATCH_SELFTEST_DASH_BODY, True),
            ("an error body past the capture window", DISPATCH_SELFTEST_LONG_BODY, False)):
        heads = capture_window_legs(body)
        for branch in ("2xx", "http-error"):
            ref_head, port_head = heads[("ref", branch)], heads[("port", branch)]
            if len(ref_head) != len(port_head):
                failures.append("%s on the %s branch: the reference head is %d bytes while the port head "
                                "is %d, so the dispatch leg compares two windows and a body between them "
                                "can never close on both sides"
                                % (label, branch, len(ref_head), len(port_head)))
            clears, axis, detail = dispatch_clear_verdict(400, ref_head, 400, port_head)
            if clears != expect_clear:
                failures.append("%s (%d bytes) through a %d-byte window: verdict=%s axis=%r "
                                "refPartial=%s portPartial=%s, so the leg %s for the bytes the ledger "
                                "actually probes"
                                % (label, len(body), PROBE_HEAD_WINDOW, clears, axis,
                                   detail["refPartial"], detail["portPartial"],
                                   "must clear" if expect_clear else "must stay open"))
    source = open(os.path.join(os.path.dirname(os.path.abspath(__file__)),
                               "api-surface-diff.py"), encoding="utf-8").read()
    ledger_body = source.split("def render_ledger")[1].split("\ndef ", 1)[0]
    for key in ("dispatchCoveredMissing", "dispatchGapMissing", "dispatchControl"):
        if source.count('summary["%s"]' % key) != 1:
            failures.append("the writer files %s %d time(s) instead of once"
                            % (key, source.count('summary["%s"]' % key)))
        if ledger_body.count('"%s"' % key) < 1:
            failures.append("%s is written but the ledger never reads it back, so a change to the "
                            "bucket is invisible in the markdown" % key)
    if "did not clear" not in ledger_body:
        failures.append("the gap bucket has no ledger bullet, so a path this rule re-opened would be "
                        "missing from the markdown while still sitting in the artifact")
    if ledger_body.count("dispatch_control_note") < 2:
        failures.append("the control leg's outcome is never stated, so a run whose fixture cannot prove "
                        "agreement would read as a clean clear")
    leg_start = re.search(r"^def run_rest_surface\(", source, re.M)
    if not leg_start:
        failures.append("the REST leg is not in the differ source, so the clearing rule has no proven "
                        "application site and only the function is tested")
    else:
        leg_body = source[leg_start.start():].split("\ndef ", 1)[0]
        release = re.search(
            r'dispatch_clear_outcome\(clears, dispatch_control\["clears"\]\) == "covered":\s*\n\s*'
            r'dispatch_covered\.append\(record\)\n\s*continue', leg_body)
        if not release:
            failures.append("the REST leg releases a path from the route-missing count on something other "
                            "than a covered verdict, so a bare handler answer clears the row again")
        if leg_body.count("dispatch_clear_outcome(") != 1:
            failures.append("the REST leg consults the clearing rule %d time(s), so a second release site "
                            "could bypass the control gate" % leg_body.count("dispatch_clear_outcome("))
        if leg_body.count("dispatch_clear_verdict(ref_status, ref_body,") != 1:
            failures.append("the REST leg does not compare the two heads it probed, so the verdict is "
                            "computed over something other than the captured answer pair")
        if leg_body.count("ref_envelope=ref_full") != 1 or leg_body.count("port_envelope=port_full") != 1:
            failures.append("the REST leg's comparison does not pass the wider read, so a reference list "
                            "body past the evidence head hides its trailing keys and the bucket is gated on "
                            "a length artifact again")
        if leg_body.count("window=PROBE_ENVELOPE_WINDOW") != 2:
            failures.append("the REST leg probes %d side(s) over the envelope window instead of both, so "
                            "one half of the comparison is read at a different length than the other"
                            % leg_body.count("window=PROBE_ENVELOPE_WINDOW"))
        if leg_body.count("port_body = port_full[:PROBE_HEAD_WINDOW]") != 1:
            failures.append("the REST leg no longer keeps the evidence head separate from the envelope read, "
                            "so handler classification depends on how many bytes the leg happened to read")
        if "if served or static_dispatch:" not in leg_body:
            failures.append("the REST leg no longer requires a specific handler answer before it may clear "
                            "a route-missing row")
        if "served, why = port_specific_handler(port_status, port_body)" not in leg_body:
            failures.append("the REST leg never asks port_specific_handler about the port's own answer")
        if 'dispatch_gaps.append(record)' not in leg_body:
            failures.append("the gap bucket is never filled, so a path this rule re-opened has no record "
                            "naming the axis it diverged on")
        if '"controlUsable": dispatch_control["clears"]}' not in leg_body:
            failures.append("a gap record does not carry the control outcome, so the artifact cannot show "
                            "whether the release was voided by the fixture or by the comparison")
        if ('dispatch_gaps.append(record)' in leg_body and '"missing-route:%s"' in leg_body
                and leg_body.index('dispatch_gaps.append(record)') > leg_body.index('"missing-route:%s"')):
            failures.append("the route-missing row is emitted before the gap record is filed, so the ledger "
                            "bullet and the artifact would disagree about which paths the rule re-opened")
    build_index()
    anchor = str(ANCHORS.get("routes") or "")
    if "rest" not in anchor and "routes" not in anchor:
        failures.append("routes anchor cites %s, not the REST dispatcher" % anchor)
    if "batch" in DISPATCH_CLEAR_CONTROL or DISPATCH_CLEAR_CONTROL.count("/") != 2:
        failures.append("the dispatch control %r is not a plain object route" % DISPATCH_CLEAR_CONTROL)
    control_start = re.search(r"^def dispatch_clear_control\(", source, re.M)
    if not control_start:
        failures.append("the control leg is not in the differ source, so the gate that releases the "
                        "bucket has no application site and only the fixture is tested")
    else:
        control_body = source[control_start.start():].split("\ndef ", 1)[0]
        if control_body.count("ref_envelope=ref_body, port_envelope=port_body") != 1:
            failures.append("the control leg compares its heads instead of its envelope read, so the gate "
                            "that voids every clear is measured at the length that produced the false "
                            "delta")
        if control_body.count("window=PROBE_ENVELOPE_WINDOW") != 2:
            failures.append("the control probes %d side(s) over the envelope window instead of both, so "
                            "one half of the gate is read at a different length than the other"
                            % control_body.count("window=PROBE_ENVELOPE_WINDOW"))
    if failures:
        for failure in failures:
            log("FAIL dispatch-clear-selftest: %s" % failure)
        raise SystemExit(1)
    log("dispatch-clear-selftest: %d unmatched pairs stay rows (the measured #287 swallow, a "
        "same-status envelope delta, an error-code delta, an html-vs-json pair, a top-level key delta "
        "and a truncated error head), %d pairs clear (a 200 payload difference, a nested payload "
        "difference, two same-shaped 400 refusals and the published /rest/companies control heads), the "
        "control pair whose reference rows overrun %d bytes clears only on the %d-byte read while two "
        "closed envelopes one key apart stay a proven divergence, the truth table releases nothing without "
        "the control, and the anchor resolves to %s"
        % (len(DISPATCH_SELFTEST_FIXTURES), len(DISPATCH_SELFTEST_CLEARS), PROBE_HEAD_WINDOW,
           PROBE_ENVELOPE_WINDOW, anchor))
    return 0


def introspection_leg_selftest():
    """Server-free check of the metadata introspection leg.

    The leg fires only when the reference serves an introspection field and the port refuses it, so the
    scored rule has to reject an unknown-root error, a missing data map and a null answer, and accept a
    populated data answer. If the leg were left unconditional the row would survive a real port fix;
    if `meta_field_refused` were loosened the row would vanish without the port answering.
    """
    failures = []
    served_schema = {"data": {"__schema": {"queryType": {"name": "Query"}}}}
    served_type = {"data": {"__type": {"name": "Query"}}}
    unknown_root = {
        "errors": [
            {
                "message": 'Cannot query field "__schema" on type "Query".',
                "extensions": {"code": "GRAPHQL_VALIDATION_FAILED"},
            }
        ]
    }
    if not meta_field_refused(unknown_root, "__schema"):
        failures.append("an unknown-root rejection did not read as a refusal")
    if meta_field_refused(served_schema, "__schema"):
        failures.append("a populated __schema data answer read as a refusal")
    if meta_field_refused(served_type, "__type"):
        failures.append("a populated __type data answer read as a refusal")
    if not meta_field_refused({"data": {"__schema": None}}, "__schema"):
        failures.append("a null __schema answer did not read as a refusal")
    if not meta_field_refused({"_transport": "unreachable"}, "__schema"):
        failures.append("a transport failure did not read as a refusal")
    if not meta_field_refused({}, "__type"):
        failures.append("an empty body did not read as a refusal")

    if core_op_extra_decision(False, True):
        failures.append("a core root the reference serves though __schema hides it scored as op-extra")
    if not core_op_extra_decision(False, False):
        failures.append("a core root the reference refuses was dropped instead of scored")
    if not core_op_extra_decision(False, None):
        failures.append("an inconclusive behaviour probe dropped a core op-extra row")
    if not core_op_extra_decision(True, True):
        failures.append("a data-derived port-only root must stay a row even when probed served")

    guard_only = json.loads('{"errors":[{"message":"Authentication required",'
                            '"extensions":{"code":"UNAUTHENTICATED"}}]}')
    if core_root_probe_verdict("recordPermissions", guard_only) is not None:
        failures.append("a bearer-guard refusal was read as a behaviour verdict, so an expired token "
                        "could silently clear a port-only core root row")
    absent = json.loads('{"errors":[{"message":"Cannot query field \\"recordPermissions\\" on type '
                        '\\"Query\\".","extensions":{"code":"GRAPHQL_VALIDATION_FAILED"}}]}')
    if core_root_probe_verdict("recordPermissions", absent) is not False:
        failures.append("the reference cannot-route frame did not read as root absence")
    served_complaint = json.loads('{"errors":[{"message":"Field \\"search\\" argument '
                                  '\\"searchInput\\" of type \\"String!\\" is required, but it was not '
                                  'provided.","extensions":{"code":"GRAPHQL_VALIDATION_FAILED"}}]}')
    if core_root_probe_verdict("search", served_complaint) is not True:
        failures.append("a selection/argument complaint was not read as proof the reference serves the "
                        "root the schema hides")
    answered = json.loads('{"data":{"search":{"__typename":"SearchResultConnection"}}}')
    if core_root_probe_verdict("search", answered) is not True:
        failures.append("a populated data answer did not read as served")
    if core_root_probe_verdict("search", {}) is not None:
        failures.append("an empty body was read as a behaviour verdict")
    mixed = json.loads('{"errors":[{"message":"Authentication required","extensions":{"code":'
                       '"UNAUTHENTICATED"}},{"message":"Cannot query field \\"search\\" on type '
                       '\\"Query\\".","extensions":{"code":"GRAPHQL_VALIDATION_FAILED"}}]}')
    if core_root_probe_verdict("search", mixed) is not False:
        failures.append("a guard refusal hid the cannot-route frame in the same body")

    build_index()
    search_anchor = line_for(None, "search", "op-extra", "core")
    if search_anchor != ANCHORS["core_sdl"]:
        failures.append("the core op-extra row anchors at %r, not the core SDL declaration" % search_anchor)
    if "builders.rs" in search_anchor:
        failures.append("the search op-extra row still anchors at the metadata keyword table: %s" % search_anchor)
    if line_for(None, "search", "op-missing", "core") != ANCHORS["core_sdl"]:
        failures.append("the core op-missing row is not attributed to the core SDL family")
    for extra_root in ("createFileUpload", "completeFileUpload", "recordPermissions"):
        anchor = line_for(None, extra_root, "op-extra", "core")
        if anchor != ANCHORS["core_sdl"]:
            failures.append("the %s core op-extra row anchors at %r, not the core SDL declaration, so "
                            "a reader would look for the fix in the metadata source" % (extra_root, anchor))

    for line in failures:
        log("FAIL introspection-selftest: %s" % line)
    if failures:
        log("introspection-selftest: %d check(s) failed" % len(failures))
        return 1
    log("introspection-selftest: an unknown-root error, a missing data map, an empty body and a null "
        "answer each read as a refusal; only a populated data answer reads as served, so the leg fires "
        "when the reference answers and the port refuses and stays silent when the port answers alike. "
        "The core op-extra probe reads only the cannot-route frame as absence, so a bearer-guard refusal "
        "leaves the row and a served root the reference hides from __schema still suppresses it.")
    return 0


CORE_ROOT_GUARD_CODES = ("UNAUTHENTICATED", "FORBIDDEN", "INTERNAL_SERVER_ERROR")

# What the port root-membership probe actually decided, published so a DTO denominator can be traced to
# the probe that produced it. `undecidedGuardFrames` > 0 means the token or the server was not healthy
# for part of the probe, so the membership set - and every ratio keyed on it - is not comparable to a
# healthy run.
PORT_PROBE_CENSUS = {}


def core_root_probe_verdict(op, body):
    """Whether the reference serves a core root, from its answer to a direct request for it.

    Only `Cannot query field "<op>"` proves absence. A selection/argument complaint or a data answer
    means the schema recognises the root. An answer made ONLY of bearer-guard or server failures says
    nothing about the field, so it stays inconclusive and the row survives: without that rule a token
    that expired mid-run reads as "served" and silently clears every port-only core root."""
    errors = body.get("errors") or []
    for error in errors:
        if ('Cannot query field "%s"' % op) in (error.get("message") or ""):
            return False
    if errors and all((error.get("extensions") or {}).get("code") in CORE_ROOT_GUARD_CODES
                      for error in errors):
        return None
    if errors:
        return True
    return True if body.get("data") is not None else None


def reference_serves_core_root(ref_core_url, token, host, op, kind):
    """Behavioural existence check for a port-only core root (read-only against the reference).

    The reference can serve a root while hiding it from `__schema` (the measured `search` gap), so the
    schema dump alone cannot call it extra. Ask for it on the operation type the port declares."""
    status, body = post(ref_core_url, token, host, '%s { %s { __typename } }' % (kind.lower(), op))
    if status == 0:
        return None
    return core_root_probe_verdict(op, body)


def core_op_extra_decision(derived, behaviour_serves):
    """Whether a port-only core root scores as op-extra.

    A derived root stays a row: the port provisioned an object the reference workspace lacks, a real
    surface delta, not a publication gap. A root the reference actually serves while hiding it from
    __schema (behaviour_serves True) is NOT extra (the search case). None from the probe is inconclusive
    and stays a row, so a transport failure never erases a divergence."""
    if derived:
        return True
    return behaviour_serves is not True


def main():
    if "--ledger-only" in sys.argv:
        return ledger_only()
    if "--determinism-check" in sys.argv:
        return determinism_check()
    if "--route-selftest" in sys.argv:
        return route_selftest()
    if "--enum-selftest" in sys.argv:
        return enum_selftest()
    if "--deprecation-selftest" in sys.argv:
        return deprecation_selftest()
    if "--differ-fidelity-selftest" in sys.argv:
        return fidelity_selftest()
    if "--batch-route-selftest" in sys.argv:
        return batch_route_selftest()
    if "--dispatch-clear-selftest" in sys.argv:
        return dispatch_clear_selftest()
    if "--introspection-selftest" in sys.argv:
        return introspection_leg_selftest()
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

    log("parsing port core hand-dispatched roots ...")
    core_hand = parse_core_root_fields()
    log("  handDispatched=%d unpublished=%s" % (
        len(core_hand),
        [n for n, v in core_hand.items() if not v["published"]]))

    log("parsing port /metadata registries ...")
    port_meta = parse_port_metadata()
    log("  ops=%d registryTypes=%d" % (len(port_meta["ops"]), len(port_meta["typeRegistry"])))

    ref_meta_root_names = set()
    for kind in ("Query", "Mutation", "Subscription"):
        ref_meta_root_names |= set(ref_meta["roots"].get(kind, {}))
    live_port_ops = probe_port_metadata_ops(port_meta, port_meta_url, port_token["token"],
                                            ref_meta_root_names)
    log("  accepted by the running port: %d/%d" % (len(live_port_ops), len(port_meta["ops"])))
    # Built once, here, so the DTO row leg and `compute_coverage` pair over the same membership. The
    # probe census is logged with it because every DTO denominator below is keyed on that membership.
    port_meta_roots = {
        kind: {
            op: {"returnNamedType": m.get("returnNamedType"), "args": m.get("args") or {}}
            for op, m in live_port_ops.items() if kind in m["kindsLive"]
        }
        for kind in ("Query", "Mutation", "Subscription")
    }
    log("  membership census: %s" % json.dumps(PORT_PROBE_CENSUS, sort_keys=True))

    object_words = {}
    user_object_words = {}
    for side, url, token, host in (
        ("reference", ref_meta_url, ref_token["token"], ref_host),
        ("port", port_meta_url, port_token["token"], None),
    ):
        status, body = post(url, token, host,
                            "{ objects(paging: { first: 500 }) { edges { node {"
                            " nameSingular namePlural isSystem } } } }")
        names = []
        for edge in (((body.get("data") or {}).get("objects") or {}).get("edges") or []):
            node = edge.get("node") or {}
            names.append(tuple(
                value.lower() for key in ("nameSingular", "namePlural")
                if isinstance(value := node.get(key), str) and value
            ) + (bool(node.get("isSystem")),))
        object_words[side] = {w for entry in names for w in entry[:2]}
        user_object_words[side] = {w for entry in names if not entry[2] for w in entry[:2]}
        log("  %s objects=%d words=%d user words=%d" % (
            side, len(names), len(object_words[side]), len(user_object_words[side])))

    derived_words = sorted(
        {w for w in (object_words["reference"] | object_words["port"]) if len(w) > 2},
        key=len, reverse=True,
    )

    def one_sided_user_words(side):
        other = "port" if side == "reference" else "reference"
        return sorted(
            {w for w in user_object_words[side] - object_words[other] if len(w) > 3},
            key=len, reverse=True,
        )

    one_sided = {side: one_sided_user_words(side) for side in ("reference", "port")}

    def one_sided_object(text):
        tokens = {t.lower() for t in re.findall(r"[A-Z]+(?![a-z])|[A-Z][a-z]+|[a-z0-9]+", str(text))}
        for side, words in one_sided.items():
            for word in words:
                if word in tokens:
                    return word, side
        return None

    def derived(name):
        low = name.lower()
        return any(re.search(r"(^|[^a-z0-9_])%s(rest)?$|(%s)$" % (w, w), low) for w in derived_words)

    refused = []
    for meta_field, probe in (
        ("__schema", "{ __schema { queryType { name } } }"),
        ("__type", '{ __type(name: "Query") { name } }'),
    ):
        _ref_status, ref_body = post(ref_meta_url, ref_token["token"], ref_host, probe)
        _port_status, port_body = post(port_meta_url, port_token["token"], None, probe)
        if meta_field_refused(ref_body, meta_field):
            continue
        if meta_field_refused(port_body, meta_field):
            refused.append(meta_field)
    if refused:
        add("port/metadata", "introspection-surface",
            "__schema + __type available to an authenticated caller",
            "%s rejected as unknown root fields" % " and ".join(refused),
            "%s:%d" % (rel(SELECTION_RS), text_line(SELECTION_RS, "const SCHEMA_FIELD")),
            "introspection",
            note="scored live: the port's /metadata plane refuses the introspection field(s) named "
                 "here to an authenticated caller, while the reference answers the same probe",
            )

    log("diffing metadata operation surface ...")
    # ---- 1. operation surface: metadata plane --------------------------------
    # The port dispatches /metadata on the root field name, and 65 of its live roots answer under
    # both a query and a mutation operation. Comparing kind by kind therefore reported the same
    # root twice: an extra under the kind the reference does not use, missing under the kind it
    # does. Presence is compared by name; the operation-type placement is its own divergence.
    ref_kind_of = {}
    ref_ops = {}
    for kind in ("Query", "Mutation", "Subscription"):
        for op, meta in ref_meta["roots"].get(kind, {}).items():
            ref_kind_of.setdefault(op, kind)
            ref_ops.setdefault(op, meta)
    for op, meta in sorted(ref_ops.items()):
        if op in live_port_ops:
            continue
        kind = ref_kind_of[op]
        note = ("data-derived root: the object behind this op is not provisioned on the port workspace"
                if derived(op) else None)
        add("metadata/%s" % kind, "missing-op:%s" % op, "reference declares %s: %s" % (op, meta["returnType"]),
            "no counterpart served on /metadata",
            line_for(port_meta["lines"]["unknown_root_fallthrough"], op, "op-missing", "metadata"),
            "op-missing", note=note)
    for op, meta in sorted(live_port_ops.items()):
        if op in ref_ops:
            continue
        kinds = "/".join(meta["kindsLive"]) or "unclassified"
        add("metadata/%s" % kinds, "extra-op:%s" % op, "no reference counterpart",
            "port serves %s: %s" % (op, meta.get("returnType")),
            line_for(meta.get("declared"), op, "op-extra", "metadata"), "op-extra")
    for op in sorted(set(ref_ops) & set(live_port_ops)):
        ref_meta_op = ref_ops[op]
        port_op = live_port_ops[op]
        if op not in port_meta["ops"]:
            continue
        kind = ref_kind_of[op]
        port_kinds = set(port_op["kindsLive"])
        if port_kinds != {kind}:
            extra_kinds = sorted(port_kinds - {kind})
            add("metadata/%s" % kind, "placement-op:%s" % op,
                "reference answers %s under %s only" % (op, kind),
                "port also answers it under %s" % " + ".join(extra_kinds) if extra_kinds
                else "port answers it under %s" % " + ".join(sorted(port_kinds)),
                metadata_op_line(port_meta, op), "op-placement")
        op_line = metadata_op_line(port_meta, op)
        for arg, spec in sorted(ref_meta_op["args"].items()):
            port_spec = (port_op.get("args") or {}).get(arg)
            if port_spec is None:
                add("metadata/%s" % kind, "%s/arg:%s" % (op, arg),
                    "declared %s%s" % (spec["type"], " default=" + spec["default"] if spec.get("default") else ""),
                    "not accepted by the port",
                    op_line, "arg-missing")
                continue
            if (spec["type"] or "") != (port_spec["type"] or ""):
                add("metadata/%s" % kind, "%s/arg:%s/type" % (op, arg),
                    spec["type"], port_spec["type"],
                    op_line, "arg-type")
            if bool(spec["required"]) != bool(port_spec["required"]):
                add("metadata/%s" % kind, "%s/arg:%s/required" % (op, arg),
                    "required=%s" % spec["required"], "required=%s" % port_spec["required"],
                    op_line, "arg-required")
            if spec.get("default") and not port_spec.get("default"):
                add("metadata/%s" % kind, "%s/arg:%s/default" % (op, arg),
                    "defaultValue=%s" % spec["default"], "no default declared",
                    op_line, "arg-default")
        for arg in sorted(set((port_op.get("args") or {})) - set(ref_meta_op["args"])):
            add("metadata/%s" % kind, "%s/arg:%s" % (op, arg),
                "not part of the reference signature",
                "accepted as %s" % port_op["args"][arg]["type"],
                op_line, "arg-extra")
        ref_order = ordered_arg_names(ref_meta_op["args"])
        port_order = ordered_arg_names(port_op.get("args"))
        if len(ref_order) > 1 and ref_order != port_order:
            index = first_order_diff(ref_order, port_order)
            add("metadata/%s" % kind, "%s/argOrder" % op,
                ",".join(ref_order), ",".join(port_order),
                op_line, "arg-order",
                note="declaration order differs from index %d; the reference leg is live "
                     "introspection order, the port leg is ARG_SPECS source order (the port "
                     "serves no introspection on /metadata)" % index)
        if (ref_meta_op["returnType"] or "").replace("!", "") != (port_op.get("returnType") or "").replace("!", ""):
            ref_named = ref_meta_op["returnNamedType"]
            port_named = port_op.get("returnNamedType")
            if ref_named and not port_named:
                # A root the reference types and the port leaves with no type used to fall through this
                # guard, so the whole class cost field units in the coverage ratio and never appeared as
                # a row the ledger could name (DT-21).
                add("metadata/%s" % kind, "%s/returnType" % op, ref_meta_op["returnType"],
                    "the port publishes no return type for this root",
                    line_for(port_meta["rootTypeLines"].get(op), op, "return-type", "metadata"),
                    "root-return-type")
            elif ref_named and port_named and ref_named != port_named:
                add("metadata/%s" % kind, "%s/returnType" % op, ref_meta_op["returnType"],
                    port_op.get("returnType"),
                    line_for(port_meta["rootTypeLines"].get(op), op, "return-type", "metadata"), "return-type")

    log("  rows so far %d; diffing metadata DTO field sets ..." % len(rows))
    # ---- 2. DTO field sets on the metadata plane ----------------------------
    # This leg used to build its own Query/Mutation pairing with a `checked_pairs` dedup while
    # `compute_coverage` summed the same surface per root, so one artifact published two DTO
    # denominators (1,464 pair units vs 4,562 per-root units) and the five Subscription roots entered
    # neither. Both legs now call `dto_pair_units`, so a row and a ratio can be audited against the
    # same set of pairs.
    dto_pairs, dto_per_root, dto_skipped = dto_pair_units(
        ref_meta, port_meta_roots,
        lambda name: (port_meta["typeRegistry"].get(name or {}) or {}).get("fields") or {})
    log("  dto pairing: %d pair units, %d per-root field units over %d roots, skipped %s"
        % (len(dto_pairs), dto_per_root["fields"], dto_per_root["roots"], dto_skipped))
    for key in sorted(dto_pairs):
        pair = dto_pairs[key]
        ref_named, port_named = key
        ref_type = ref_meta["types"].get(ref_named)
        port_fields = pair["portFields"]
        if not port_named or not pair["portFields"]:
            # The port names the root's return type (or names nothing) but TYPE_REGISTRY has no field
            # list for it, so every reference field under it is uncheckable. Say so per type instead of
            # leaving the coverage hole out of the ledger entirely (DT-15).
            add("metadata/dto", "%s/-" % ref_named,
                "reference field-lists %d fields" % len(ref_type["fields"]),
                "%s publishes no field list%s"
                % (port_named or "the port's root", "" if port_named else " (no return type)"),
                line_for(port_meta["registryLines"].get(port_named), port_named or ref_named,
                         "dto", "metadata"),
                "dto-type-hollow",
                note="measurement gap: unmeasurable, reached by %s; the port has no field list for %s so "
                     "no reference field under it can be compared"
                     % (",".join(pair["roots"]), port_named or "its return type"))
            continue
        line = line_for(port_meta["registryLines"].get(port_named), port_named, "dto", "metadata")
        for fname, fmeta in sorted(ref_type["fields"].items()):
            if fname not in port_fields:
                add("metadata/dto", "%s.%s" % (ref_named, fname),
                    "reference declares %s" % fmeta["type"], "absent from TYPE_REGISTRY",
                    line, "dto-field-missing")
            elif port_fields[fname].get("namedType") and fmeta["namedType"] \
                    and port_fields[fname]["namedType"] != fmeta["namedType"]:
                add("metadata/dto", "%s.%s/type" % (ref_named, fname),
                    fmeta["namedType"], port_fields[fname]["namedType"],
                    line_for(None, fname, "dto-field-type", "metadata"), "dto-field-type")
        for fname in sorted(set(port_fields) - set(ref_type["fields"])):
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
    # Three separate defects share the union space, so each gets its own kind: the members a
    # selection is validated against, whether the declaring table is reachable at all through
    # is_validated_root, and whether a union-typed field carries the leaf-rule pin.
    ref_unions = OrderedDict(
        (tname, tmeta.get("possibleTypes") or [])
        for tname, tmeta in sorted(ref_meta["types"].items()) if tmeta["kind"] == "UNION"
    )
    union_fields = OrderedDict()
    for owner, ometa in sorted(ref_meta["types"].items()):
        for fname, fmeta in sorted((ometa.get("fields") or {}).items()):
            if fmeta.get("namedType") in ref_unions:
                union_fields.setdefault(fmeta["namedType"], []).append((owner, fname))
    roots_by_return = OrderedDict()
    for kind_name in ("Query", "Mutation"):
        for op, ometa in sorted(ref_meta["roots"].get(kind_name, {}).items()):
            if ometa.get("returnNamedType"):
                roots_by_return.setdefault(ometa["returnNamedType"], []).append(op)
    port_validated_roots = set(port_meta["rootFieldNames"]) | set(port_meta["argSpecNames"])
    pinned_pairs = set(
        (owner, fname)
        for owner, fname, type_text in (port_meta.get("objectFieldTypes") or [])
        if re.sub(r"[\[\]!]", "", type_text) in ref_unions
    )
    union_leg = OrderedDict()

    for tname, ref_members in ref_unions.items():
        entry = port_meta["typeRegistry"].get(tname)
        if tname in port_meta.get("unionRegistry", {}):
            port_members = [m for m, _fields in port_meta["unionRegistry"][tname]]
            line = line_for(port_meta["unionRegistryLines"].get(tname), tname, "union", "metadata")
            table = "UNION_REGISTRY"
        elif entry:
            port_members = [
                c[0] if isinstance(c, (list, tuple)) else c for c in entry.get("children") or []
            ]
            line = line_for(port_meta["registryLines"].get(tname), tname, "union", "metadata")
            table = "TYPE_REGISTRY"
        else:
            port_members = []
            line = ANCHORS["registry"]
            table = None
        member_verdict = union_verdict(ref_members, port_members, table)
        if member_verdict is not None:
            kind, port_says = member_verdict
            add("metadata/dto", "union:%s" % tname,
                "reference declares UNION with possibleTypes %s" % ",".join(ref_members),
                port_says, line, kind,
                known="the union types whose selections are still unvalidated")
        owners = sorted({owner for owner, _f in union_fields.get(tname, [])})
        candidate_roots = sorted({
            op for owner in owners for op in roots_by_return.get(owner, [])})
        # The reachability classes describe the table `validate_selection` actually consults, so a
        # union only named by the TYPE_REGISTRY placeholder gets its membership row and nothing else.
        declared_table = table if table == "UNION_REGISTRY" else None
        unvalidated_roots = [op for op in candidate_roots if op not in port_validated_roots]
        root_verdict = union_root_verdict(declared_table, len(port_members), owners, candidate_roots,
                                          unvalidated_roots)
        if root_verdict is not None:
            kind, port_says = root_verdict
            add("metadata/dto", "union-root:%s" % tname,
                "reference reaches the union through %s, whose owner type(s) %s are returned by "
                "root(s) %s" % (",".join("%s.%s" % pair for pair in union_fields[tname]),
                                ",".join(owners), ",".join(candidate_roots)),
                port_says, ANCHORS["unknown_root"], kind,
                known="unions declared in the port's union table whose roots are never validated",
                note="the battery case `union-name-condition:%s` probes this path live and records "
                     "each side's message under `errorBattery.unionNameConditions`" % tname)
        unpinned = ["%s.%s" % pair for pair in union_fields.get(tname, [])
                    if pair not in pinned_pairs]
        union_leg[tname] = {
            "table": table,
            "declaredMembers": len(port_members),
            "referenceMembers": len(ref_members),
            "unionTypedFields": ["%s.%s" % pair for pair in union_fields.get(tname, [])],
            "withoutLeafPin": unpinned,
            "rootsReachingUnion": candidate_roots,
            "unvalidatedRoots": unvalidated_roots,
        }
        leaf_verdict = union_leaf_verdict(declared_table, tname, unpinned)
        if leaf_verdict is not None:
            kind, port_says = leaf_verdict
            add("metadata/dto", "union-leaf:%s" % tname,
                "reference rejects a bare selection on %s with \"must have a selection of subfields\""
                % ", ".join(unpinned),
                port_says, ANCHORS["object_field_types"], kind,
                known="union-typed fields with no leaf-rule pin in OBJECT_FIELD_TYPES")

    log("  rows so far %d; diffing enum value declarations ..." % len(rows))
    # ---- 2c. enum value sets and their declaration order --------------------
    enum_summary = {}
    for plane, ref_types, port_values_of, port_depr_of in (
        ("metadata", ref_meta["types"], lambda n: port_meta["enumValues"].get(n),
         lambda n: (port_meta.get("enumValueDeprecation") or {}).get(n)),
        ("core", ref_core["types"],
         lambda n: (port_core["types"].get(n) or {}).get("enumValues"),
         lambda n: (port_core["types"].get(n) or {}).get("enumValueDeprecation")),
    ):
        compared = matched = 0
        for tname, tmeta in sorted(ref_types.items()):
            if tmeta.get("kind") != "ENUM":
                continue
            ref_values = tmeta.get("enumValues") or []
            port_values = port_values_of(tname)
            if port_values is None:
                if plane != "metadata":
                    continue
                add("metadata/enum", "enum:%s" % tname,
                    "reference declares %d value(s): %s" % (len(ref_values), ",".join(ref_values)),
                    "no ENUM_VALUES entry declares this type",
                    line_for(port_meta["lines"].get("ENUM_VALUES"), tname,
                             "enum-absent", plane), "enum-absent",
                    note="the port's `/metadata` leg reads its source registries because the plane "
                         "serves no introspection")
                continue
            compared += 1
            ref_set = set(ref_values)
            port_set = set(port_values)
            missing = [v for v in ref_values if v not in port_set]
            extra = [v for v in port_values if v not in ref_set]
            if missing:
                add("%s/enum" % plane, "%s/value-missing" % tname,
                    ",".join(ref_values), "omits %s" % ",".join(missing),
                    line_for((port_meta.get("enumLines") or {}).get(tname), tname,
                             "enum-value-missing", plane), "enum-value-missing")
            if extra:
                add("%s/enum" % plane, "%s/value-extra" % tname,
                    "no such value(s): %s" % ",".join(extra), ",".join(port_values),
                    line_for((port_meta.get("enumLines") or {}).get(tname), tname,
                             "enum-value-extra", plane), "enum-value-extra")
            if not missing and not extra:
                if ref_values == port_values:
                    matched += 1
                else:
                    add("%s/enum" % plane, "%s/valueOrder" % tname,
                        ",".join(ref_values), ",".join(port_values),
                        line_for((port_meta.get("enumLines") or {}).get(tname), tname,
                                 "enum-value-order", plane), "enum-value-order",
                        note="both sides declare the same %d value(s); order differs from index %d"
                             % (len(ref_values), first_order_diff(ref_values, port_values)))
            # Additive: every reference-deprecated value is its own row pair, so the name/order
            # rows above stay byte-identical and the batch G `rowsEmitted` figure is preserved.
            enum_deprecation_rows(
                add, plane, tname, ref_values, tmeta.get("enumValueDeprecation"), port_set,
                port_depr_of(tname),
                line_for((port_meta.get("enumLines") or {}).get(tname), tname,
                         "enum-value-deprecated", plane))
        enum_summary[plane] = {
            "referenceDeclared": sum(
                1 for t in ref_types.values() if t.get("kind") == "ENUM"),
            "compared": compared,
            "valueOrderMatches": matched,
            "valueOrderDiffers": compared - matched,
            "rowsEmitted": sum(1 for r in rows
                               if r["kind"] in ENUM_NAME_ORDER_KINDS
                               and r["surface"].startswith(plane + "/")),
            "deprecationRows": sum(1 for r in rows
                                   if r["kind"] in ENUM_DEPRECATION_KINDS
                                   and r["surface"].startswith(plane + "/")),
            "deprecatedReferenceValues": sum(
                1 for t in ref_types.values() if t.get("kind") == "ENUM"
                for v in (t.get("enumValues") or [])
                if (t.get("enumValueDeprecation") or {}).get(v, (False, None))[0]),
            "portSuppliesDeprecation": plane != "metadata",
        }
        log("  %s enums: %d/%d same order, %d rows (+%d deprecation rows on %d deprecated value(s))" % (
            plane, matched, compared, enum_summary[plane]["rowsEmitted"],
            enum_summary[plane]["deprecationRows"],
            enum_summary[plane]["deprecatedReferenceValues"]))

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
            if op in core_hand:
                hand = core_hand[op]
                add("core/%s" % kind, "unpublished-root:%s" % op,
                    "reference declares %s" % meta["returnType"],
                    "port dispatches the root but publishes no schema for it",
                    hand["line"], "op-unpublished",
                    note="measured from CORE_ROOT_FIELDS and the absence of a field_entry for the name "
                         "in schema_type_specs, so introspection cannot report it either way",
                    known="the core roots the server dispatches by hand without publishing schema")
                continue
            add("core/%s" % kind, "missing-op:%s" % op,
                "reference declares %s" % meta["returnType"], "not served",
                line_for(None, op, "op-missing", "core"),
                "op-missing")
        for op, meta in sorted(port_ops.items()):
            if op in ref_ops:
                continue
            is_derived = derived(op)
            if not core_op_extra_decision(is_derived, reference_serves_core_root(
                    ref_core_url, ref_token["token"], ref_host, op, kind)):
                continue
            if is_derived:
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
                        core_arg_line(op, arg), "arg-missing")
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
            ref_order = ordered_arg_names(ref_ops[op]["args"])
            port_order = ordered_arg_names(port_ops[op]["args"])
            if len(ref_order) > 1 and ref_order != port_order:
                index = first_order_diff(ref_order, port_order)
                add("core/%s" % kind, "%s/argOrder" % op,
                    ",".join(ref_order), ",".join(port_order),
                    core_arg_line(op, ref_order[0]), "arg-order",
                    note="declaration order differs from index %d; both legs are live "
                         "introspection order" % index)

    log("  rows so far %d; diffing core type names ..." % len(rows))
    # ---- 3b. type surface: core plane ---------------------------------------
    ref_core_types = ref_core.get("types") or {}
    port_core_types = port_core.get("types") or {}
    for tname in sorted(set(ref_core_types) - set(port_core_types)):
        tmeta = ref_core_types[tname] or {}
        add("core/types", "missing-type:%s" % tname,
            "reference declares %s %s" % (tmeta.get("kind", "type"), tname),
            "not served",
            line_for(None, tname, "type-missing", "core"),
            "type-missing",
            note="measured from the reference's core type names against the port's published core "
                 "schema: the port declares no type with this name, so no member of it can be served")

    log("  rows so far %d; diffing core DTO field sets ..." % len(rows))
    # ---- 4. DTO field sets on the core plane --------------------------------
    core_types = [
        (op, kind) for kind in ("Query", "Mutation")
        for op in sorted(set(ref_core["roots"].get(kind, {})) & set(port_core["roots"].get(kind, {})))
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
                    "absent from the port type",
                    core_connection_line(ref_named, fname)
                    or line_for(None, fname, "dto-field-missing", "core"), "dto-field-missing")
            elif (fmeta["type"] or "").replace("!", "") != (port_type["fields"][fname]["type"] or "").replace("!", ""):
                add("core/dto", "%s.%s/type" % (ref_named, fname), fmeta["type"],
                    port_type["fields"][fname]["type"], line_for(None, fname, "dto-field-type", "core"), "dto-field-type")
        for fname in sorted(set(port_type["fields"]) - set(ref_type["fields"])):
            add("core/dto", "%s.%s" % (port_named, fname), "no such field on %s" % ref_named,
                "declared by the port", line_for(None, fname, "dto-field-extra", "core"), "dto-field-extra")

    log("  rows so far %d; scoring the @deprecated contract ..." % len(rows))
    # ---- 4b. the @deprecated contract on every member class ------------------
    # The reference flags deprecations on four classes beyond ENUM values, so each is scored against the
    # port's own answer for the same member. The `/metadata` port half is its source registries (the plane
    # refuses introspection); the core half is live introspection on both sides.
    port_meta_types = OrderedDict()
    for name in sorted(set(port_meta["typeRegistry"]) | set(port_meta["inputTypes"])):
        port_meta_types[name] = {
            "fields": (port_meta["typeRegistry"].get(name) or {}).get("fields") or {},
            "inputFields": dict.fromkeys(port_meta["inputTypes"].get(name) or ()),
            "fieldDeprecation": (port_meta["fieldDeprecation"] or {}).get(name) or {},
            "inputFieldDeprecation": (port_meta["inputFieldDeprecation"] or {}).get(name) or {},
        }
    for member, fields in sorted(union_member_field_index(port_meta).items()):
        if member in port_meta["typeRegistry"]:
            continue
        port_meta_types[member] = {
            "fields": dict.fromkeys(sorted(fields)),
            "inputFields": {},
            "fieldDeprecation": (port_meta["fieldDeprecation"] or {}).get(member) or {},
            "inputFieldDeprecation": {},
        }
    for root_type in ROOT_TYPE_NAMES:
        port_meta_types[root_type] = {
            "fields": {},
            "fieldDeprecation": (port_meta["rootFieldDeprecation"] or {}).get(root_type) or {},
        }

    def metadata_depr_line(cls, tname, member, parent=None):
        if cls in ("rootField", "argument"):
            return metadata_op_line(port_meta, member) or ANCHORS["unknown_root"]
        if cls == "inputField":
            return port_line_for((port_meta.get("inputLines") or {}).get(tname), ANCHORS["registry"])
        return port_line_for((port_meta.get("registryLines") or {}).get(tname), ANCHORS["registry"])

    def core_depr_line(cls, tname, member, parent=None):
        if cls == "rootField":
            return ANCHORS["core_sdl"]
        if cls == "argument":
            return core_arg_line(member, parent)
        return ANCHORS["core_deprecation"]

    deprecation_summary = OrderedDict((plane, deprecation_contract_rows(
        add, plane, ref, port, port_root_names, port_root_args, port_arg_depr, has_column, line_of,
        prior_rows)) for
        plane, ref, port, port_root_names, port_root_args, port_arg_depr, has_column, line_of,
        prior_rows in (
        ("metadata", ref_meta, port_meta_types, lambda kind: live_port_ops,
         lambda kind, op: (live_port_ops.get(op) or {}).get("args") or {},
         port_meta["argumentDeprecation"], True, metadata_depr_line, rows),
        ("core", ref_core, port_core["types"],
         lambda kind: port_core["roots"].get(kind, {}),
         lambda kind, op: (port_core["roots"].get(kind, {}).get(op) or {}).get("args") or {},
         port_core.get("rootArgDeprecation"), True, core_depr_line, rows),
    ))
    for plane, block in deprecation_summary.items():
        log("  %s deprecation: %s (+%d unmeasurable marker row(s), %d naming a type no other leg "
            "filed)" % (
            plane, ", ".join("%s %d/%d (%d row(s))" % (
                cls, block["classes"][cls]["rows"], block["classes"][cls]["referenceDeprecated"],
                block["classes"][cls]["scored"]) for cls in DEPRECATION_CLASSES),
            block["markerRows"], block["uncoveredTypeRows"]))

    log("  rows so far %d; running error battery ..." % len(rows))
    # ---- 5. error envelope battery -----------------------------------------
    battery_executed = run_error_battery(
        rows, add, ref_meta_url, ref_core_url, port_meta_url, port_core_url,
        ref_token["token"], port_token["token"], ref_host, ref_creds,
    )
    log("error battery cases executed: %d" % battery_executed)

    # ---- 6. REST surface ---------------------------------------------------
    rest_leg = run_rest_surface(add, ref_meta_url, ref_creds,
                                ref_token["token"], port_token["token"])
    framing_leg = run_rest_framing(add, ref_creds,
                                   ref_token["token"], port_token["token"])
    log("rest framing comparisons: %d (%d divergent)"
        % (framing_leg["comparisons"], framing_leg["divergentComparisons"]))
    batch_leg = run_rest_batch_route(add, ref_creds,
                                     ref_token["token"], port_token["token"])
    log("rest batch-route comparisons: %d (%d divergent) usable=%s rows=%d"
        % (batch_leg["comparisons"], batch_leg["divergentComparisons"],
           batch_leg["usable"], batch_leg["rowsEmitted"]))
    coercion_leg = run_graphql_coercion(add, ref_core_url, port_core_url, ref_host,
                                        ref_token, port_token)
    log("graphql coercion comparisons: %d (%d divergent) source=%s usable=%s rows=%d mismatch=%d"
        % (coercion_leg["comparisons"], coercion_leg["divergentComparisons"],
           coercion_leg["source"], coercion_leg["control"]["usable"],
           coercion_leg["rowsEmitted"], len(coercion_leg["payloadMismatch"])))

    coverage = {
        "metadata": compute_coverage(ref_meta, port_meta_roots,
                                     registry_types=port_meta["typeRegistry"]),
        "core": compute_coverage(ref_core, port_core["roots"],
                                 port_types_by_name=port_core["types"]),
    }
    # The enum comparison runs per plane, so each block is filed inside the plane it measured. A
    # sibling of the planes made `coverage.metadata.enumValues` read None and forced the log loop to
    # special-case the whole key.
    for enum_plane, enum_block in enum_summary.items():
        coverage[enum_plane]["enumValues"] = enum_block
    for depr_plane, depr_block in deprecation_summary.items():
        coverage[depr_plane]["deprecation"] = depr_block
    # compute_coverage counts union entries out of the port's TYPE_REGISTRY snapshot, which is the
    # placeholder table; the union leg knows the reference's UNION set and the three reachability
    # classes, so it is the only place `validated` can be stated truthfully.
    coverage["metadata"]["unionTypesInReference"] = len(ref_unions)
    coverage["metadata"]["unionTypesValidated"] = sum(
        1 for entry in union_leg.values()
        if entry["table"] == "UNION_REGISTRY"
        and entry["declaredMembers"] == entry["referenceMembers"]
        and not entry["withoutLeafPin"]
        and not entry["unvalidatedRoots"]
    )
    coverage["metadata"]["unionLeg"] = union_leg
    coverage["errorBattery"] = {
        "casesExecuted": battery_executed,
        "casesWithAnyDifference": len({(r["surface"], r["case"].split("/")[0])
                                       for r in rows if r["kind"].startswith("error-")}),
        "byField": {
            f: sum(1 for r in rows if r["kind"] == "error-" + f)
            for f in ERROR_ENVELOPE_FIELDS + ("message",)
        },
        "subCodeRule": json.loads(json.dumps(SUB_CODE_RULE)),
        "writeGuard": dict(WRITE_GUARD),
        "expiredProof": {plane: dict(EXPIRED_PROOF.get(plane) or {})
                         for plane in ("metadata", "core")},
        # Per reference UNION: the live `__typename`-under-union probe and whether each side's answer
        # carries the union-name unknown-type condition. Published so a 0-row union result reads as
        # measured agreement rather than as a leg that never ran.
        "unionNameConditions": dict(UNION_NAME_CONDITIONS),
    }

    arg_order_summary = {}
    for plane, prefix in (("metadata", "metadata/"), ("core", "core/")):
        order = coverage[plane]["argOrder"]
        arg_order_summary[plane] = {
            "rootsWithTwoOrMoreArgs": order["referenceDeclared"],
            "declarationOrderMatches": order["portMatches"],
            "declarationOrderDiffers": order["referenceDeclared"] - order["portMatches"],
            "argumentsShapeMatched": coverage[plane]["args"]["portMatches"],
            "argumentsShapeTotal": coverage[plane]["args"]["referenceDeclared"],
            "orderRowsEmitted": sum(1 for r in rows if r["kind"] == "arg-order"
                                    and r["surface"].startswith(prefix)),
        }

    workspace_data_rows = 0
    for row in rows:
        note = row.get("note") or ""
        if note.startswith(("data-derived", "measurement gap")):
            continue
        hit = one_sided_object(" ".join((
            str(row.get("case") or ""), str(row.get("reference") or ""), str(row.get("port") or ""))))
        if hit:
            row["note"] = ("data-derived: '%s' is a user object in the %s workspace fixture, "
                           "not a product surface" % hit)
            workspace_data_rows += 1
    log("one-sided user objects: reference=%s port=%s rows reclassified=%d" % (
        one_sided["reference"], one_sided["port"], workspace_data_rows))

    counts = {}
    surface_counts = {}
    family_counts = {}
    for row in rows:
        counts[row["kind"]] = counts.get(row["kind"], 0) + 1
        surface_counts[row["surface"]] = surface_counts.get(row["surface"], 0) + 1
        fam = "%s/%s" % (row["surface"], family_of(row))
        family_counts[fam] = family_counts.get(fam, 0) + 1
    def is_data(row):
        return (row.get("note") or "").startswith("data-derived")

    def is_gap(row):
        return (row.get("note") or "").startswith("measurement gap")

    scored = [r for r in rows if not is_data(r) and not is_gap(r)]
    ledger = group_rows(rows)
    artifact = {
        "measuredAt": RUN_DATE,
        "reference": {"metadata": ref_meta_url, "core": ref_core_url},
        "port": {"metadata": port_meta_url, "core": port_core_url},
        "totals": {
            "rows": len(rows),
            "apiDivergences": len(scored),
            "dataDerived": sum(1 for r in rows if is_data(r)),
            "measurementGaps": sum(1 for r in rows if is_gap(r)),
            "groups": len(ledger),
            "workspaceDataRows": workspace_data_rows,
            "oneSidedUserObjects": one_sided,
            "byKind": counts,
            "bySurface": surface_counts,
            "byFamily": family_counts,
            "referenceRoots": {k: len(v) for k, v in ref_meta["roots"].items()},
            "referenceCoreRoots": {k: len(v) for k, v in ref_core["roots"].items()},
            "portMetadataOpsServed": len(live_port_ops),
            "portCoreRoots": {k: len(v) for k, v in port_core["roots"].items()},
            "metaFieldsExcluded": {
                "referenceMetadata": ref_meta["metaExcluded"],
                "referenceCore": ref_core["metaExcluded"],
                "portCore": port_core["metaExcluded"],
                "portMetadataSource": port_meta["metaExcluded"],
            },
            "rawCountsBeforeMetaExclusion": {
                "referenceMetadataTypes": len(ref_meta["types"]) + ref_meta["metaExcluded"]["types"],
                "referenceCoreTypes": len(ref_core["types"]) + ref_core["metaExcluded"]["types"],
                "portCoreTypes": len(port_core["types"]) + port_core["metaExcluded"]["types"],
                "referenceMetadataRootFields": sum(
                    len(v) for v in ref_meta["roots"].values()) + ref_meta["metaExcluded"]["rootFields"],
                "referenceCoreRootFields": sum(
                    len(v) for v in ref_core["roots"].values()) + ref_core["metaExcluded"]["rootFields"],
                "portCoreRootFields": sum(
                    len(v) for v in port_core["roots"].values()) + port_core["metaExcluded"]["rootFields"],
                "portMetadataOps": len(port_meta["ops"]) + port_meta["metaExcluded"]["ops"],
            },
            "argOrder": arg_order_summary,
        },
        "portMetadataRegistries": {
            "ROOT_FIELDS": len(port_meta["ops"]),
            "ARG_DEFAULTS": len(port_meta["argDefaultLines"]),
            "TYPE_REGISTRY": len(port_meta["typeRegistry"]),
            "INPUT_TYPES": len(port_meta["inputLines"]),
            "ENUM_VALUES": len(port_meta["enumValues"]),
            "dispatchArms": len(port_meta["dispatch"]),
        },
        "rest": rest_leg,
        "restFraming": framing_leg,
        "restBatchRoute": batch_leg,
        "graphqlCoercion": coercion_leg,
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
    log("rows=%d apiDivergences=%d dataDerived=%d gaps=%d" % (
        len(rows), len(scored), sum(1 for r in rows if (r.get("note") or "").startswith("data-derived")),
        sum(1 for r in rows if (r.get("note") or "").startswith("measurement gap"))))
    for kind, count in sorted(counts.items(), key=lambda kv: -kv[1]):
        log("  %-18s %d" % (kind, count))
    for plane, block in coverage.items():
        if plane == "errorBattery":
            log("error battery: %d cases differ" % block["casesWithAnyDifference"])
            continue
        for line in coverage_log_lines(plane, block):
            log(line)
    with open("/tmp/api-surface-rows.json", "w") as handle:
        json.dump({"rows": rows, "totals": artifact["totals"],
                   "counts": counts,
                   "portMeta": {op: live_port_ops[op]["kindsLive"] for op in live_port_ops}},
                  handle, indent=1, sort_keys=True)
    sync_ui_parity(md)
    if WRITE_GUARD.get("referenceDrift"):
        log("INTEGRITY: the battery wrote rows into the reference - the capture taken after "
            "this run is not trustworthy")
        return 1
    if WRITE_GUARD.get("portDrift"):
        log("INTEGRITY: the battery wrote rows into the port fixture (port counts "
           "%s -> %s); clean them with the port's own destroy mutations"
           % (WRITE_GUARD.get("portBefore"), WRITE_GUARD.get("portAfter")))
    return 0




LEDGER_BEGIN = "<!-- BEGIN GENERATED api-surface-diff -->"
LEDGER_END = "<!-- END GENERATED api-surface-diff -->"
UI_PARITY = os.environ.get("UI_PARITY_MD", os.path.join(REPO, "rust", "UI_PARITY.md"))



def sync_ui_parity(ledger_path):
    section = open(ledger_path, encoding="utf-8").read().strip("\n")
    body = "\n".join(
        line if line.startswith("## ") else line for line in section.split("\n"))
    block = "%s\n\n%s\n%s\n" % (LEDGER_BEGIN, body, LEDGER_END)
    if not os.path.exists(UI_PARITY):
        log("UI_PARITY.md not found; skipping ledger sync")
        return
    text = open(UI_PARITY, encoding="utf-8").read()
    lines = text.splitlines(keepends=True)
    begin_at = next((i for i, line in enumerate(lines) if line.strip() == LEDGER_BEGIN), None)
    end_at = None
    if begin_at is not None:
        end_at = next((i for i, line in enumerate(lines) if i > begin_at and line.strip() == LEDGER_END), None)
    if begin_at is not None and end_at is not None:
        head = "".join(lines[:begin_at])
        tail = "".join(lines[end_at + 1:])
        text = head + block.strip("\n") + "\n" + tail.lstrip("\n")
    else:
        text = text.rstrip("\n") + "\n\n" + block
    with open(UI_PARITY, "w", encoding="utf-8") as handle:
        handle.write(text)
    log("UI_PARITY ledger synced: %s" % rel(UI_PARITY))



def dto_pair_units(ref_surface, port_roots, port_fields_of):
    """The one pairing contract both DTO legs consume.

    A unit is a (reference type, port type) pair reached through a root the port serves on the same
    operation kind, restricted to reference types the reference field-lists (OBJECT/INTERFACE). Before
    this function existed the two legs of this instrument paired the same surface differently: the row
    leg (was `:4573-4588`) deduped by pair over Query/Mutation and the coverage leg (`:5223-5281`)
    summed per root over Query/Mutation, so one read of the same tree published 1,464 field units in
    one place and 4,562 in the other, and the five Subscription roots entered neither. Measured on the
    2026-12-06 live artifacts: 208 distinct pairs, 72 of them reached by more than one root (View x6,
    PageLayout x6, PageLayoutWidget x5), which is the whole 3,098-unit gap.

    `perRoot` keeps the published per-root sum so an already-published cell stays comparable, and
    `pairs` is the auditable denominator both legs now share. Each pair carries the root names that
    reached it, so `perRoot == sum(len(pair["roots"]) for pair in pairs.values())` by construction.
    """
    pairs = OrderedDict()
    per_root = {"types": 0, "fields": 0, "roots": 0}
    skipped = {"scalarOrMissingRefType": 0, "portWithoutNamedType": 0}
    for kind in ("Query", "Mutation", "Subscription"):
        for op, meta in sorted((ref_surface["roots"].get(kind) or {}).items()):
            port_op = (port_roots.get(kind) or {}).get(op)
            if port_op is None:
                continue
            ref_named = meta.get("returnNamedType")
            ref_type = (ref_surface["types"] or {}).get(ref_named or "")
            if not ref_type or ref_type["kind"] not in ("OBJECT", "INTERFACE"):
                skipped["scalarOrMissingRefType"] += 1
                continue
            port_named = port_op.get("returnNamedType")
            if not port_named:
                skipped["portWithoutNamedType"] += 1
            per_root["roots"] += 1
            per_root["types"] += 1
            per_root["fields"] += len(ref_type["fields"])
            key = (ref_named, port_named or "")
            entry = pairs.get(key)
            if entry is None:
                entry = pairs[key] = {
                    "refNamed": ref_named,
                    "portNamed": port_named or "",
                    "refFields": ref_type["fields"],
                    "portFields": port_fields_of(port_named),
                    "roots": [],
                }
            entry["roots"].append("%s/%s" % (kind, op))
    return pairs, per_root, skipped


def compute_coverage(ref_surface, port_roots, port_types_by_name=None, registry=None,
                     registry_types=None):
    """Ratio of the reference surface the port reproduces exactly."""
    total = {"ops": 0, "args": 0, "argOrder": 0, "dtoFields": 0, "dtoTypes": 0}
    hit = {"ops": 0, "args": 0, "argOrder": 0, "dtoFields": 0, "dtoTypes": 0}
    mismatched = {"args": 0, "argOrder": 0, "dtoFields": 0}
    for kind, ref_ops in ref_surface["roots"].items():
        for op, meta in ref_ops.items():
            total["ops"] += 1
            port_op = port_roots.get(kind, {}).get(op)
            if port_op is None:
                continue
            hit["ops"] += 1
            ref_order = ordered_arg_names(meta["args"])
            port_order = ordered_arg_names(port_op.get("args"))
            if len(ref_order) > 1:
                total["argOrder"] += 1
                if ref_order == port_order:
                    hit["argOrder"] += 1
                else:
                    mismatched["argOrder"] += 1
            for arg in ref_order:
                spec = meta["args"][arg]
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
            # The unit list is the shared pairing contract (`dto_pair_units`), so this leg and the row
            # leg can no longer disagree about which (reference type, port type) pairs exist. The sums
            # below stay per-root so the published `dtoFields`/`dtoTypes` cells keep their meaning; the
            # per-pair view is reported alongside them, with the multiplicity that relates the two.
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
            total["dtoTypes"] += 1
            if not port_fields:
                # The port publishes no fields for this type: that is a MISS, not a comparison to
                # skip. Counting it as a hit reported 100% dtoTypes coverage for a surface the port
                # does not serve.
                total["dtoFields"] += len(ref_type["fields"])
                mismatched["dtoFields"] += len(ref_type["fields"])
                continue
            hit["dtoTypes"] += 1
            for fname, fmeta in ref_type["fields"].items():
                total["dtoFields"] += 1
                if fname in port_fields:
                    hit["dtoFields"] += 1
                else:
                    mismatched["dtoFields"] += 1
    pairs, per_root, _skipped = dto_pair_units(
        ref_surface, port_roots,
        lambda name: (registry_types or port_types_by_name or {}).get(name or {}, {}).get("fields") or {})
    dto_pairs = {"units": len(pairs), "fields": 0, "fieldsMatched": 0, "typesWithPortFields": 0}
    hollow = {"types": 0, "fields": 0}
    for (_ref_name, port_name), pair in pairs.items():
        dto_pairs["fields"] += len(pair["refFields"])
        if not pair["portFields"]:
            continue
        dto_pairs["typesWithPortFields"] += 1
        dto_pairs["fieldsMatched"] += sum(1 for f in pair["refFields"] if f in pair["portFields"])
        hollow["fields"] += sum(1 for f in pair["refFields"]
                                if f in pair["portFields"] and not pair["portFields"][f].get("namedType"))
        if any(f in pair["portFields"] and not pair["portFields"][f].get("namedType")
               for f in pair["refFields"]):
            hollow["types"] += 1
    ratios = {}
    for key in total:
        ratios[key] = {
            "referenceDeclared": total[key],
            "portMatches": hit[key],
            "pct": round(100.0 * hit[key] / total[key], 1) if total[key] else None,
        }
    ratios["mismatched"] = mismatched
    ratios["dtoPairs"] = {
        "units": dto_pairs["units"],
        "fieldUnits": dto_pairs["fields"],
        "fieldUnitsMatched": dto_pairs["fieldsMatched"],
        "typesWithPortFields": dto_pairs["typesWithPortFields"],
        "perRootTypeUnits": per_root["types"],
        "perRootFieldUnits": per_root["fields"],
        # The two views of ONE pairing. `perRootAgrees` false means the instrument disagrees with
        # itself (the loop above and `dto_pair_units` diverged), which is a tooling defect rather than
        # a port divergence - the condition DT-13 was filed for.
        "perRootAgrees": per_root["types"] == total["dtoTypes"]
                         and per_root["fields"] == total["dtoFields"],
        # Where the port names a field but publishes no type for it: the `dto-field-type` comparison
        # cannot run there, so the layer is unproven rather than equal (DT-15, DT-10).
        "typeLayerHollow": hollow,
        "membership": dict(PORT_PROBE_CENSUS) if registry_types is not None else {},
    }
    return ratios


def probe_port_metadata_ops(port_meta, url, token, extra_names=()):
    """Decide the port's /metadata root membership by ASKING the running server, not by trusting
    the source registry. The candidate set is the union of every root name the reference introspects
    (extra_names) and every op the source registries declare, so a root the port serves live but the
    parser missed surfaces, and a table entry the port does not actually serve does not. The port
    plane serves no introspection, so a per-name probe is the only behavioural source of truth.

    A guard frame (expired bearer, forbidden, server error) decides nothing about a root: it is not a
    `Cannot query field`, so treating "not rejected" as "served" let a token that died mid-run accept
    every candidate and GROW the DTO denominator. Those candidates are counted in
    `PORT_PROBE_CENSUS["undecidedGuardFrames"]` and left out, so the run reads as a shrunken
    membership plus a non-zero stamp instead of a healthy 100%."""
    ops = OrderedDict()
    candidates = sorted(set(port_meta["ops"]) | set(extra_names))
    undecided = 0
    for op in candidates:
        kinds = []
        guarded = False
        for kind in ("Query", "Mutation", "Subscription"):
            query = "%s { %s { __typename } }" % (kind.lower(), op)
            status, body = post(url, token, None, query)
            errors = body.get("errors") or []
            if errors and all(
                (error.get("extensions") or {}).get("code") in CORE_ROOT_GUARD_CODES
                for error in errors
            ):
                guarded = True
                break
            msg = ((errors[0] if errors else {}).get("message") or "")
            if 'Cannot query field "%s"' % op in msg:
                continue
            kinds.append(kind)
        if guarded:
            undecided += 1
            continue
        if not kinds:
            continue
        entry = dict(port_meta["ops"].get(op, {}))
        entry["kindsLive"] = kinds
        entry.setdefault("declared", None)
        ops[op] = entry
    PORT_PROBE_CENSUS.clear()
    PORT_PROBE_CENSUS.update({
        "candidates": len(candidates),
        "served": len(ops),
        "undecidedGuardFrames": undecided,
    })
    return ops


def envelope(status, body, content_type=None):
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
        # The text alone cannot see this class: measured 2026-12-06, the reference answers the auth
        # errors with `userFriendlyMessage` as an OBJECT `{id, message}` while the port answers the same
        # text as a STRING, so a comparison of the text only would read those two frames as equal.
        "userFriendlyMessageKind": "object" if isinstance(ext.get("userFriendlyMessage"), dict)
        else ("string" if isinstance(ext.get("userFriendlyMessage"), str)
              else "absent" if ext.get("userFriendlyMessage") is None
              else type(ext.get("userFriendlyMessage")).__name__),
        "httpExtension": ext.get("http"),
        "path": "/".join(str(x) for x in (first.get("path") or [])),
        "hasData": bool(body.get("data")),
        "keys": sorted(body.keys()),
        "contentType": content_type,
        "hasLocations": "locations" in first,
        "locations": first.get("locations"),
    }


CASE_FIELDS = {
    "metadata": ("objects", "{ objects(paging: { first: 1 }) { edges { node { id } } } }"),
    "core": ("findManyPeople", "query($first:Int){ findManyPeople(paging:{first:$first}){ id } }"),
}

# The slots the error battery compares per case. `subCode` is the one the carrier's auth mapper decides
# per code, so the table is what makes an envelope divergence in that slot a scored row rather than a
# reading that only a hand probe notices.
ERROR_ENVELOPE_FIELDS = ("http", "code", "subCode", "extensionKeys", "userFriendlyMessage",
                         "userFriendlyMessageKind", "httpExtension", "hasData", "contentType",
                         "hasLocations")


def envelope_field_diffs(ref_env, port_env, fields=ERROR_ENVELOPE_FIELDS):
    return [(field, ref_env[field], port_env[field]) for field in fields
            if ref_env[field] != port_env[field]]
def jwt_claims(token):
    import base64
    if not token or token.count(".") != 2:
        return {}
    seg = token.split(".")[1]
    seg += "=" * (-len(seg) % 4)
    try:
        return json.loads(base64.urlsafe_b64decode(seg))
    except Exception:
        return {}


def is_expired_verdict(env):
    return bool(env and env.get("code") == "UNAUTHENTICATED"
                and "expired" in (env.get("message") or "").lower())


def envelope_probe_fields(env):
    if not env:
        return None
    return OrderedDict((k, env.get(k)) for k in
                       ("http", "code", "subCode", "message", "contentType", "hasLocations"))


EXPIRED_PROOF = {}

REF_TOKEN_CHRONICLE = os.environ.get("NUDGE_REF_TOKEN_CHRONICLE",
                                     "/tmp/nudge-ref-token-chronicle.json")
REF_TOKEN_KEEP_SECONDS = 24 * 3600
REF_TOKEN_EXPIRED_KEEP = 3


def ref_token_exp(token):
    try:
        return int(jwt_claims(token).get("exp") or 0)
    except (TypeError, ValueError):
        return 0


def load_ref_token_chronicle(path=None):
    try:
        stored = json.load(open(path or REF_TOKEN_CHRONICLE))
    except Exception:
        return []
    return stored if isinstance(stored, list) else []


def take_expired_ref_token(entries, now=None):
    now = int(time.time()) if now is None else now
    spent = None
    kept = []
    for entry in entries:
        token = entry.get("token") if isinstance(entry, dict) else entry
        exp = ref_token_exp(token)
        if exp and exp < now and spent is None:
            spent = token
        kept.append(entry)
    return spent, kept


def keep_ref_token(entries, token, now=None):
    now = int(time.time()) if now is None else now
    kept = []
    expired_seen = 0
    for entry in entries:
        entry_token = entry.get("token") if isinstance(entry, dict) else entry
        exp = ref_token_exp(entry_token)
        if not exp:
            continue
        if exp <= now:
            if expired_seen < REF_TOKEN_EXPIRED_KEEP:
                kept.append(entry)
                expired_seen += 1
        elif exp > now - REF_TOKEN_KEEP_SECONDS:
            kept.append(entry)
    if token:
        exp = ref_token_exp(token)
        if exp:
            kept.append(OrderedDict((("token", token), ("exp", exp), ("storedAt", now))))
    return kept


def save_ref_token_chronicle(entries, path=None):
    target = path or REF_TOKEN_CHRONICLE
    try:
        fd = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, "w") as handle:
            json.dump(entries, handle)
        return True
    except Exception:
        return False


def _os_stat_perm(path):
    return os.stat(path).st_mode & 0o777


EXPIRED_PORT_SECRET_SOURCE = ""


def expired_port_secret(env=None, file_reader=None):
    """The APP_SECRET the running instance actually verifies with, and where it came from.

    The measure run fingerprints core."signingKey" and exports the matching secret, so a probe that
    reads a fixed file path instead signs its forged token with a secret the instance never had: the
    port then answers its signature refusal rather than its expiry refusal and the leg scores as a
    divergence that is only an environment split.
    """
    env = dict(os.environ) if env is None else env
    secret = (env.get("APP_SECRET") or "").strip().strip('"').strip("'")
    if secret:
        return secret, "env"
    path = env.get("NUDGE_SERVER_ENV") or "/tmp/nudge-server.env"
    read = file_reader or (lambda p: open(p, encoding="utf-8").read())
    try:
        text = read(path)
    except OSError:
        return "", "missing-file"
    match = re.search(r'^APP_SECRET="?([^"\n]+)"?', text, re.M)
    if not match:
        return "", "no-secret"
    return match.group(1).strip(), "file"


def mint_expired_token():
    global EXPIRED_PORT_SECRET_SOURCE
    secret, source = expired_port_secret()
    EXPIRED_PORT_SECRET_SOURCE = source
    if not secret:
        return None
    import hashlib
    import hmac
    import base64

    live = json.load(open(PORT_TOKEN_FILE))
    token = live.get("token")
    workspace = live.get("workspaceId")
    if not token:
        return None
    claims = jwt_claims(token)
    now = int(time.time())
    iat = int(claims.get("iat") or now - 3600)
    exp = int(claims.get("exp") or iat + 3600)
    lifetime = max(60, exp - iat)
    body = workspace or claims.get("workspaceId")

    def b64(raw):
        return base64.urlsafe_b64encode(raw).decode().rstrip("=")

    payload_map = OrderedDict()
    for key_name, value in (
        ("sub", claims.get("sub") or claims.get("userId")),
        ("workspaceId", body),
        ("userId", claims.get("userId") or claims.get("sub")),
        ("userWorkspaceId", claims.get("userWorkspaceId")),
        ("authProvider", claims.get("authProvider") or "password"),
        ("type", "ACCESS"),
        ("iat", iat),
        ("nbf", iat - lifetime),
        ("exp", iat - lifetime),
    ):
        if value is not None:
            payload_map[key_name] = value
    header = b64(json.dumps({"alg": "HS256", "typ": "JWT"}, separators=(",", ":")).encode())
    payload = b64(json.dumps(payload_map, separators=(",", ":")).encode())
    key = hashlib.sha256((secret + str(body) + "ACCESS").encode()).hexdigest().encode()
    sig = b64(hmac.new(key, (header + "." + payload).encode(), hashlib.sha256).digest())
    return header + "." + payload + "." + sig




WRITE_GUARD = {}

MUTATION_ROOT_FIELD = re.compile(r"mutation\s*\{\s*([A-Za-z_][A-Za-z0-9_]*)(\s*\()?", re.I)

# Mutation roots the live reference refuses before it can write, each with the artifact that measured
# the refusal and the row count around it. The battery needs error-envelope legs on mutation roots, and
# an argument-less mutation cannot reach a handler's own validation - so instead of dropping the class,
# the guard admits only roots whose refusal is captured, and the selftest refuses the list if an
# artifact goes missing.
# Mutation roots proven to be rejected before persistence, each with the capture that measured the
# refusal and the substrings in it that carry the proof (the refused code on one side, the unchanged row
# count on the other). The battery needs error-envelope legs on mutation roots because an argument-less
# mutation cannot reach a handler's own validation, and the guard refuses every argument-carrying
# mutation by default: so a root joins this table only with a captured refusal, and the guard stops the
# run when an artifact goes missing or stops showing the refusal.
REFUSED_BEFORE_PERSISTENCE = {
    "resendWorkspaceInvitation": (
        "rust/parity/auth-transport-2/resend-error-contract-2026-12-05/"
        "ref-app-token-run1-2026-12-05.txt",
        ("sub=None", "COUNT before", "COUNT after")),
    "signUpInWorkspace": (
        "rust/parity/meta-converge-2/signUpInWorkspace/reference-invite-legs.json",
        ('"code": "FORBIDDEN"', '"subCode": "SIGNUP_DISABLED"', '"changed": false')),
}


def refusal_proof_missing(root, entry):
    """None when the capture still shows this root being refused before it can write."""
    artifact, needles = entry
    path = os.path.join(REPO, artifact)
    if not os.path.exists(path):
        return "capture %s is not in the tree" % artifact
    try:
        text = load_source(path)
    except OSError as exc:
        return "capture %s is unreadable (%s)" % (artifact, exc)
    if root not in text:
        return "capture %s never names %s" % (artifact, root)
    absent = [needle for needle in needles if needle not in text]
    if absent:
        return "capture %s no longer shows %s for %s" % (artifact, ", ".join(absent), root)
    return None


def mutation_could_persist(query):
    match = MUTATION_ROOT_FIELD.search(query)
    if not match or not match.group(2):
        return False
    return match.group(1) not in REFUSED_BEFORE_PERSISTENCE


def metadata_union_cases():
    """The live `/metadata` union probes, as data so the harness guard can assert the list stayed
    complete.

    Three conditions per reference UNION: the unknown member type (the wording task #209 pinned), a
    member the reference lists in `possibleTypes`, and the bare `__typename` selection under the
    union — the command whose port answer changed from a 500 unknown-type to data once the
    declaration landed. `root` carries the validated path per union because the command-menu union is
    reached through `commandMenuItems`, not through a page-layout widget.
    """
    cases = []
    for union_name, probe in sorted(UNION_PROBE_ROOTS.items()):
        root = probe["root"].format(id=NULL_ID)
        cases.append(("union-unknown-type-condition:%s" % union_name,
                      'query{ %s{ %s { ... on Nope { x } } } }' % (root, probe["field"])))
        cases.append(("union-real-member-condition:%s" % union_name,
                      'query{ %s{ %s { ... on %s { x } } } }' % (root, probe["field"], probe["member"])))
        cases.append(("union-name-condition:%s" % union_name,
                      'query{ %s{ %s { __typename } } }' % (root, probe["field"])))
    return cases


def union_name_unknown_type(messages, union_name):
    """True only when the reply reports the union NAME as an unknown type.

    The union cases must be pinned to this condition rather than to "an error came back": a field
    error naming the same type (`Cannot query field "path" on type "CommandMenuItemPayload"`) and an
    unknown DIFFERENT type (`Unknown type "Nope"`) are both errors but neither is the union-name
    condition, so a leg that only asked "did it error" would report agreement by accident.
    """
    needle = 'Unknown type "%s"' % union_name
    return any(needle in (m or "") for m in messages or [])


UNION_NAME_CONDITIONS = OrderedDict()

# Per compared error leg: the (code, hasSubCode) pair on each side, grouped by the code the reference
# answered. This is the measured form of the rule the carrier's auth mapper has to follow - a stamping
# the reference does on a guard code and not on an internal one is a per-code fact, so the table has to
# show both sides per code rather than a single yes/no for the battery.
SUB_CODE_RULE = {"legs": [], "byReferenceCode": {}, "legsCompared": 0, "legsAgreeing": 0}


def sub_code_rule_record(case_name, ref_env, port_env, table=None):
    table = SUB_CODE_RULE if table is None else table
    ref_pair = (ref_env["code"], ref_env["subCode"] is not None)
    port_pair = (port_env["code"], port_env["subCode"] is not None)
    leg = OrderedDict((
        ("case", case_name),
        ("referenceCode", ref_env["code"]),
        ("referenceSubCode", ref_env["subCode"]),
        ("referenceHasSubCode", ref_pair[1]),
        ("portCode", port_env["code"]),
        ("portSubCode", port_env["subCode"]),
        ("portHasSubCode", port_pair[1]),
        ("agree", ref_pair == port_pair),
    ))
    cell = table["byReferenceCode"].setdefault(ref_env["code"], OrderedDict((
        ("referenceLegs", 0), ("referenceStamping", 0),
        ("portLegs", 0), ("portStamping", 0), ("legsAgreeing", 0)))
    )
    cell["referenceLegs"] += 1
    cell["referenceStamping"] += 1 if ref_pair[1] else 0
    cell["portLegs"] += 1 if port_pair[0] == ref_pair[0] else 0
    cell["portStamping"] += 1 if (port_pair[0] == ref_pair[0] and port_pair[1]) else 0
    cell["legsAgreeing"] += 1 if leg["agree"] else 0
    table["legs"].append(leg)
    table["legsCompared"] += 1
    table["legsAgreeing"] += 1 if leg["agree"] else 0
    return leg


def assert_cases_cannot_persist(cases):
    # The union conditions are the only live evidence that a reference UNION is validated on a path,
    # so a battery that quietly drops one must not run: the static leg's no-row result would then be
    # the only signal, and that is the blind spot task #218 exists to close.
    built = {case["name"]: case["query"] for case in cases}
    for label, query in metadata_union_cases():
        keyed = "%s:metadata" % label
        if keyed not in built:
            raise SystemExit(
                "refusing to run the battery: the harness lost union case %s, so the union's "
                "behaviour would be unmeasured on the live plane" % label)
        if built[keyed] != query:
            raise SystemExit(
                "refusing to run the battery: union case %s queries %r instead of the pinned %r"
                % (label, built[keyed], query))
        if label.startswith("union-name-condition:") and "__typename" not in query:
            raise SystemExit(
                "refusing to run the battery: union case %s no longer selects __typename under the "
                "union, which is the condition task #209 was measured with" % label)
    for case in cases:
        if mutation_could_persist(case["query"]):
            raise SystemExit(
                "refusing to run the battery: mutation case %s carries arguments, so the "
                "read-only reference could accept and persist it (an envelope leg that needs "
                "arguments belongs in REFUSED_BEFORE_PERSISTENCE with the capture that proves the "
                "reference refuses it)" % case["name"])
    for root, entry in sorted(REFUSED_BEFORE_PERSISTENCE.items()):
        gap = refusal_proof_missing(root, entry)
        if gap:
            raise SystemExit(
                "refusing to run the battery: %s is excused from the write guard but %s, so the "
                "refusal that excuses it is unproven" % (root, gap))


def assert_excused_roots_are_exercised(cases):
    """Run only on a complete battery case list: an exemption nobody exercises is a hole in the write
    guard that stays invisible until a future case uses it."""
    for root in sorted(REFUSED_BEFORE_PERSISTENCE):
        if not any("%s(" % root in case["query"] for case in cases):
            raise SystemExit(
                "refusing to run the battery: %s is on the refused-before-persistence table but no "
                "case exercises it, so the exemption widens the write guard for nothing" % root)


def people_total(url, token, host):
    _, body = post(url, token, host, "query{ people { totalCount } }")
    if not isinstance(body, dict):
        return None
    return ((body.get("data") or {}).get("people") or {}).get("totalCount")


def run_error_battery(rows, add, ref_meta_url, ref_core_url, port_meta_url, port_core_url,
                      ref_token, port_token, ref_host, ref_creds):
    chronicle = load_ref_token_chronicle()
    expired_ref, chronicle = take_expired_ref_token(chronicle)
    expired_ref_source = "chronicle" if expired_ref else "none"
    if ref_creds.get("accessToken"):
        expired_ref = ref_creds["accessToken"]
        expired_ref_source = "creds"
    chronicle = keep_ref_token(chronicle, ref_token)
    chronicle_saved = save_ref_token_chronicle(chronicle)
    expired_port = mint_expired_token()
    login_token = None
    try:
        creds = json.load(open(os.environ.get("NUDGE_PARITY_CREDS", "/tmp/nudge-parity-creds.json")))
        _, sign_in = post(
            PORT_ORIGIN + "/metadata",
            None,
            None,
            "mutation signIn { signIn(email: %s, password: %s) { availableWorkspaces "
            "{ availableWorkspacesForSignIn { id loginToken } } } }"
            % (json.dumps(creds["email"]), json.dumps(creds["password"])),
        )
        entries = (
            (((sign_in.get("data") or {}).get("signIn") or {}).get("availableWorkspaces") or {}).get(
                "availableWorkspacesForSignIn"
            )
            or []
        )
        login_token = entries[0].get("loginToken") if entries else None
    except Exception:
        login_token = None

    cases = []

    def mk(name, plane, query, variables=None, auth="good", raw_auth=None, op=None):
        cases.append({"name": "%s:%s" % (name, plane), "plane": plane, "query": query,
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
        mk("unknown-field-under-connection-node", plane,
           "{ objects(paging:{first:1}){ edges{ node{ id bogusZzz } } } }" if plane == "metadata" else
           "query{ people(first:1){ edges { node { id bogusZzz } } } }")
        mk("unknown-argument", plane,
           "query{ objects(paging: { bogusZzz: 1 }){ edges{ node{ id } } } }" if plane == "metadata" else
           "query{ findManyPeople(bogusZzz: 1){ id } }")
        mk("wrong-argument-type", plane,
           'query{ objects(paging: { first: "one" }){ edges{ node{ id } } } }' if plane == "metadata" else
           'query{ findManyPeople(limit: "one"){ id } }')
        mk("missing-required-argument", plane,
           "query{ getPageLayoutWidget { id } }" if plane == "metadata" else
           "mutation{ destroyPerson { id } }")
        mk("undeclared-variable", plane,
           "query{ objects(paging:{ first: $undeclaredN }){ edges{ node{ id } } } }"
           if plane == "metadata" else "query{ findManyPeople(limit: $undeclaredN){ id } }")
        mk("null-in-non-null-variable", plane,
           "query($n:Int!){ objects(paging:{first:$n}){ edges{ node{ id } } } }"
           if plane == "metadata" else "query($n:Int!){ findManyPeople(limit:$n){ id } }",
           variables={"n": None})
        mk("literal-in-variable-position", plane,
           "query($n:Int!){ objects(paging:{first:1}){ edges{ node{ id } } } }"
           if plane == "metadata" else "query($n:Int!){ findManyPeople(limit:1){ id } }")
        mk("selection-under-scalar", plane,
           "{ objects(paging:{first:1}){ edges{ node{ id { bogus } } } } }" if plane == "metadata" else
           "query{ findManyPeople(limit:1){ id { bogus } } }")
        mk("anonymous-subscription-introspection", plane,
           "subscription { __schema { queryType { name } } }")
        mk("typename-alongside-root-field", plane,
           "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }"
           if plane == "metadata" else
           "query{ __typename people(first:1){ edges{ node{ id } } } }")
        mk("page-layout-create-bad-payload", plane,
           "mutation{ createPageLayout { id } }" if plane == "metadata" else
           "mutation{ createPerson { id } }")
        mk("page-layout-destroy-bad-payload", plane,
           "mutation{ destroyPageLayout { id } }" if plane == "metadata" else
           "mutation{ destroyPerson { id } }")
        mk("chart-data-missing-input", plane, "query{ barChartData{ data } }")
        mk("chart-data-non-numeric-aggregate", plane,
           'query{ barChartData(filter:{}, groupBy:[{field:"name",function:COUNT}]) { data } }')
        if plane == "metadata":
            for label, query in metadata_union_cases():
                mk(label, plane, query)
            # The two error-envelope legs whose reference frames are captured, both refused before any
            # write: a dead appTokenId has no invitation row, and the sign-up gate is the reference's own
            # refusal for a well-formed address. The subCode slot these legs score is the one the carrier's
            # auth mapper decides per code, so the documents are pinned exactly as measured.
            mk("invitation-refusal", plane,
               'mutation{ resendWorkspaceInvitation(appTokenId: '
               '"00000000-dead-4000-8000-000000000000") { result { id } errors } }')
            mk("invitation-cast-refusal", plane,
               'mutation{ resendWorkspaceInvitation(appTokenId: "not-a-uuid") { result { id } errors } }')
            mk("sign-up-gate", plane,
               'mutation{ signUpInWorkspace(email: "parity-battery@example.invalid", '
               'password: "abcdefgh") { loginToken { token } } }')

    assert_cases_cannot_persist(cases)
    assert_excused_roots_are_exercised(cases)

    WRITE_GUARD["referenceBefore"] = people_total(ref_core_url, ref_token, ref_host)
    WRITE_GUARD["portBefore"] = people_total(port_core_url, port_token, None)

    build_index()
    SUB_CODE_RULE["legs"] = []
    SUB_CODE_RULE["byReferenceCode"] = {}
    SUB_CODE_RULE["legsCompared"] = 0
    SUB_CODE_RULE["legsAgreeing"] = 0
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
        if case["name"].startswith("missing-token:"):
            ref_env = envelope(*post_ct(ref_url, None, host, case["query"], case["variables"]))
            port_env = envelope(*post_ct(port_url, None, None, case["query"], case["variables"]))
        elif case["name"].startswith("malformed-bearer:"):
            ref_env = envelope(*post_ct(ref_url, "Bearer not-a-jwt", host, case["query"], case["variables"]))
            port_env = envelope(*post_ct(port_url, "Bearer not-a-jwt", None, case["query"], case["variables"]))
        elif case["name"].startswith("expired-token:"):
            ref_env = envelope(*post_ct(ref_url, expired_ref, host, case["query"], case["variables"])) \
                if expired_ref else None
            port_env = envelope(*post_ct(port_url, expired_port, None, case["query"], case["variables"])) \
                if expired_port else None
            ref_reached = is_expired_verdict(ref_env)
            port_reached = is_expired_verdict(port_env)
            EXPIRED_PROOF[plane] = OrderedDict((
                ("reference", envelope_probe_fields(ref_env)),
                ("port", envelope_probe_fields(port_env)),
                ("referenceTokenSource", expired_ref_source),
                ("referenceChronicleEntries", len(chronicle)),
                ("referenceChronicleSaved", chronicle_saved),
                ("referenceTokenExpired", bool(expired_ref
                    and jwt_claims(expired_ref).get("exp", 0) < int(time.time()))),
                ("portTokenExpired", bool(expired_port
                    and jwt_claims(expired_port).get("exp", 0) < int(time.time()))),
                ("referenceReachedExpiry", ref_reached),
                ("portReachedExpiry", port_reached),
                ("portSecretSource", EXPIRED_PORT_SECRET_SOURCE),
            ))
            if not (ref_reached and port_reached):
                blocked = [name for name, reached in (("reference", ref_reached), ("port", port_reached))
                           if not reached]
                add("%s/error" % plane, "%s/unproven" % case["name"],
                    "both sides reject the token for being expired",
                    "reference reachedExpiry=%s (code=%s), port reachedExpiry=%s (code=%s)" % (
                        ref_reached, (ref_env or {}).get("code"),
                        port_reached, (port_env or {}).get("code")),
                    line_for(None, None, "error-code", plane),
                    "error-envelope",
                    note="measurement gap: %s did not reach the expiry rejection (it answered code=%s "
                         "with a non-expiry message), so parity for this case is unproven. Reference "
                         "token source %s with %d aged entry(ies) held; the port token was minted with "
                         "APP_SECRET source %s (referenceReachedExpiry=%s, so an aging failure on the "
                         "reference half is not what is missing here)" % (
                             " and ".join(blocked),
                             ((port_env or {}) if "port" in blocked else (ref_env or {})).get("code"),
                             expired_ref_source, len(chronicle), EXPIRED_PORT_SECRET_SOURCE or "unknown",
                             ref_reached))
                continue
        elif case["name"].startswith("wrong-token-type:"):
            if not login_token:
                continue
            ref_env = envelope(*post_ct(ref_url, login_token, host, case["query"], case["variables"]))
            port_env = envelope(*post_ct(port_url, login_token, None, case["query"], case["variables"]))
        else:
            ref_env = envelope(*post_ct(ref_url, ref_t, host, case["query"], case["variables"]))
            port_env = envelope(*post_ct(port_url, port_t, None, case["query"], case["variables"]))
        if port_env is None:
            add("%s/error" % plane, case["name"], summarize(ref_env),
                "not measured (no expired token obtainable for the port in-run)",
                line_for(None, None, "error-code", plane),
                "error-envelope",
                note="measurement gap: the port leg needs a token minted with the port signing key")
            continue
        executed += 1
        if case["name"].startswith("union-name-condition:"):
            union = case["name"].split(":")[1]
            UNION_NAME_CONDITIONS[union] = OrderedDict((
                ("query", case["query"]),
                ("referenceHttp", ref_env["http"]),
                ("portHttp", port_env["http"]),
                ("referenceMessage", ref_env["message"][:160]),
                ("portMessage", port_env["message"][:160]),
                ("referenceUnknownTypeName",
                 union_name_unknown_type([ref_env["message"]], union)),
                ("portUnknownTypeName", union_name_unknown_type([port_env["message"]], union)),
            ))
        diffs = []
        # Every leg that scored an envelope lands in the rule table, including the agreeing ones: the
        # published figure is how often each side stamped, which a row list cannot show.
        sub_code_rule_record(case["name"], ref_env, port_env)
        diffs = envelope_field_diffs(ref_env, port_env)
        if ref_env["message"] != port_env["message"]:
            diffs.append(("message", ref_env["message"][:180], port_env["message"][:180]))
        if not diffs:
            continue
        field_lines = dict(
            (field, error_field_anchor(field, port_env, plane))
            for field in ERROR_ENVELOPE_FIELDS + ("message",))
        for field, ref_v, port_v in diffs:
            note = None
            if field == "message" and ref_v.replace(" ", "") == port_v.replace(" ", ""):
                note = "wording differs only by spacing"
            known = None
            if case["name"].startswith("chart-data"):
                known = "chart-data: the measured HTTP status matches, the error code and " \
                        "payload presence do not"
            elif case["name"].startswith("union-"):
                known = "the union types whose selections are still unvalidated"
            elif field == "contentType":
                known = "the reference answers this error with a bare application/json raw writer; " \
                        "the port's graphql_json_response emits application/json; charset=utf-8"
            elif field == "hasLocations":
                known = "the reference attaches locations to this /metadata error; the port builds " \
                        "GraphQlError without locations there"
            add("%s/error" % plane, "%s/%s" % (case["name"], field),
                json.dumps(ref_v)[:200] if not isinstance(ref_v, str) else ref_v[:200],
                json.dumps(port_v)[:200] if not isinstance(port_v, str) else port_v[:200],
                field_lines.get(field),
                "error-" + field, note=note, known=known)
    WRITE_GUARD["referenceAfter"] = people_total(ref_core_url, ref_token, ref_host)
    WRITE_GUARD["portAfter"] = people_total(port_core_url, port_token, None)
    for side, url, token, host in (("reference", ref_core_url, ref_token, ref_host),
                                   ("port", port_core_url, port_token, None)):
        before = WRITE_GUARD["%sBefore" % side]
        after = WRITE_GUARD["%sAfter" % side]
        unreadable = [leg for leg, value in (("before", before), ("after", after))
                      if value is None]
        if unreadable:
            WRITE_GUARD["%sUnproven" % side] = True
            add("%s/integrity" % side, "write-guard-unproven:%s" % side,
                "people totalCount readable before and after the battery",
                "the count read returned no value %s" % " and ".join(unreadable),
                line_for(None, "people", "write-guard-unproven", "core"),
                "write-guard-unproven",
                note="measurement gap: `%s { totalCount }` did not answer on the %s, so this run "
                     "cannot show the battery persisted nothing"
                     % (" and ".join(unreadable), side))
            continue
        if before == after:
            continue
        WRITE_GUARD["%sDrift" % side] = True
        add("%s/integrity" % side, "mutation-persisted:%s" % side,
            "people totalCount %s before the battery" % before,
            "people totalCount %s after the battery" % after,
            line_for(None, "createPerson", "integrity-write", "core"), "integrity-write",
            note="a mutation case was accepted and wrote rows; keep every mutation case "
                 "argument-less so both sides reject it before persistence")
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


RECORD_UNKNOWN_OBJECT = re.compile(r"object '[^']*' not found")


def _is_cannot_route(status, body):
    """Both the port's axum not_found_fallback and the reference's Nest default 404 answer a
    route that was never registered with the same shape: `{"message":"Cannot {METHOD} {path}",
    "error":"Not Found","statusCode":404}`. A 404 from a real handler (a row-not-found, a domain
    error) carries different text and is NOT a cannot-route."""
    if status != 404:
        return False
    flat = (body or "").replace(" ", "")
    return '"Cannot' in flat or '"NotFound"' in flat


def _is_bodyless(status, body):
    """A response with no bytes carries no evidence either way. Measured on the reference: its CORS
    layer answers EVERY path - including a made-up one - with `204` and an empty body, and an unroutable
    `HEAD` answers `404` with an empty body. Treating either as a reached handler would silently resolve
    rows the instrument never proved. A real handler always answers with a body (an empty collection is
    `[]`, not nothing), so a bodyless answer is reported as inconclusive instead of served."""
    return status != 0 and not (body or "").strip()


def port_specific_handler(status, body):
    """A route-missing candidate counts as SERVED on the port only when a specific handler answered:
    not a transport failure, not the SPA fallback, not the generic cannot-route 404, not a bodyless
    answer, and not the /rest/{*path} record dispatcher replying `object 'x' not found` (which means the
    record catch-all swallowed the path, not that the port implements this endpoint)."""
    if status == 0:
        return False, "transport"
    if _is_bodyless(status, body):
        return False, "bodyless-no-evidence"
    if is_spa_shell(body):
        return False, "spa-shell"
    if _is_cannot_route(status, body):
        return False, "cannot-route"
    if RECORD_UNKNOWN_OBJECT.search(body or ""):
        return False, "record-catch-all"
    return True, "handler http %s" % status


def reference_handler_for(status, body):
    """A route-extra candidate counts as served by the reference when the path reaches a handler for
    the probed method. A cannot-route 404, the SPA fallback, or a bodyless answer (the CORS preflight
    204 and an unroutable HEAD 404 both send no bytes on any path) proves nothing; a status that
    carries a real payload means a handler is behind it."""
    if status == 0:
        return False, "transport"
    if _is_bodyless(status, body):
        return False, "bodyless-no-evidence"
    if is_spa_shell(body):
        return False, "spa-shell"
    if _is_cannot_route(status, body):
        return False, "cannot-route"
    return True, "handler http %s" % status


def rest_metadata_routes():
    """Resolve the /rest/metadata dispatcher family statically from the same source the server
    compiles. rest_metadata/mod.rs:119-143 builds `.route(&format!("{METADATA_PREFIX}{}", spec.name))`
    at run time over entities::SPECS, so a literal `.route("...")` scan cannot see any of these paths
    and every /rest/metadata/<entity> the reference declares looks port-missing. Returns the set of
    normalized route keys the dispatcher registers plus the file:line anchor."""
    mod = os.path.join(SERVER_SRC, "rest_metadata", "mod.rs")
    entities = os.path.join(SERVER_SRC, "rest_metadata", "entities.rs")
    if not os.path.exists(mod) or not os.path.exists(entities):
        return set(), None
    source = load_source(mod)
    prefix_match = re.search(r'const\s+METADATA_PREFIX\s*:\s*&str\s*=\s*"([^"]+)"', source)
    if not prefix_match:
        return set(), None
    prefix = prefix_match.group(1)
    anchor = "%s:%s" % (rel(mod), source[:prefix_match.start()].count("\n") + 1)
    names = set()
    dual = set()
    for spec_block in re.findall(r'Spec\s*\{(.*?)\n\s*\},', load_source(entities), re.S):
        name = re.search(r'\bname:\s*"([^"]+)"', spec_block)
        if not name:
            continue
        names.add(name.group(1))
        if re.search(r'\bdual:\s*true', spec_block):
            dual.add(name.group(1))
    routes = set()
    for name in names:
        routes.add(normalize_route(prefix + name))
        routes.add(normalize_route(prefix + name + "/{id}"))
        if name in dual:
            routes.add(normalize_route("/rest/" + name))
            routes.add(normalize_route("/rest/" + name + "/{id}"))
    return routes, anchor


DISPATCH_CLEAR_CONTROL = "/rest/companies"


def envelope_shape(head):
    """The top-level JSON keys visible in a body head, plus whether the root object closed inside it.

    The clearing rule compares what an answer IS rather than what it says: a success envelope and a REST
    error envelope have different key sets even under one status, and the record dispatcher's
    `'<segment>' is not a valid UUID` refusal keeps the error shape the metadata plane also uses. The
    probes read PROBE_HEAD_WINDOW bytes on both sides and a seeded list response runs to ~1.9 KB, so a truncated
    head is normal for a 2xx pair: the leading keys are still real evidence, and the scan reports
    partiality instead of inventing a key set or discarding the comparison."""
    text = (head or "").strip()
    if not text:
        return "empty", [], False
    if not text.startswith("{"):
        kind = "html" if text[:60].lower().startswith(("<!doctype", "<html")) else "text"
        return kind, [], False
    stack = []
    keys = []
    i = 0
    while i < len(text):
        ch = text[i]
        if ch in "{[":
            stack.append(ch)
            i += 1
            continue
        if ch in "}]":
            if not stack:
                break
            stack.pop()
            if not stack:
                return "json", sorted(set(keys)), True
            i += 1
            continue
        if ch == '"':
            end = i + 1
            while end < len(text) and text[end] != '"':
                end += 2 if text[end] == "\\" else 1
            if end >= len(text):
                break
            top_level_key = stack == ["{"] and text[end + 1:].lstrip().startswith(":")
            if top_level_key:
                keys.append(text[i + 1:end])
            i = end + 1
            continue
        i += 1
    return "json", sorted(set(keys)), False


def dispatch_clear_verdict(ref_status, ref_body, port_status, port_body,
                           ref_envelope=None, port_envelope=None):
    """#287: a reference-declared path only clears when the port's answer matches the reference's on
    status AND envelope shape.

    Before this rule the bucket asked the port alone whether a handler answered, so the `/rest/{*path}`
    record dispatcher clearing `/rest/ai/generate-text` with `400 BadRequestException
    ["'generate-text' is not a valid UUID"]` read as parity: it proved a handler ran, not that the port
    implements the route. Two 2xx codes may differ because the row payload is a data comparison this leg
    does not make, an error pair must agree exactly, and a head that ends before the root object closes
    only proves its leading keys.

    `ref_envelope`/`port_envelope` are the same answers read over PROBE_ENVELOPE_WINDOW: the body that
    classifies the handler and seeds the artifact evidence stays at the head window, while the key set is
    scanned far enough to close the root. Without that, a longer list body on one side hides the keys that
    follow it, so two identical envelopes compare as different. When a key set still cannot be closed
    inside the window the delta is reported as NOT COMPARABLE rather than as a divergence: the truncated
    side does not prove the absent key is absent, and a product-divergence claim needs that proof. Either
    way the pair does not clear, so a wider read can reveal real deltas but cannot release rows."""
    ref_read = ref_body if ref_envelope is None else ref_envelope
    port_read = port_body if port_envelope is None else port_envelope
    ref_kind, ref_keys, ref_closed = envelope_shape(ref_read)
    port_kind, port_keys, port_closed = envelope_shape(port_read)
    detail = {
        "refHttp": ref_status,
        "portHttp": port_status,
        "refShape": "%s[%s]" % (ref_kind, ",".join(ref_keys)),
        "portShape": "%s[%s]" % (port_kind, ",".join(port_keys)),
        "refPartial": not ref_closed,
        "portPartial": not port_closed,
        "shapeWindow": (PROBE_ENVELOPE_WINDOW if ref_envelope is not None else PROBE_HEAD_WINDOW),
    }
    if ref_status == 0 or port_status == 0:
        return False, "transport ref=%s port=%s" % (ref_status, port_status), detail
    if (ref_status >= 400) != (port_status >= 400):
        return False, "status class ref=%s port=%s" % (ref_status, port_status), detail
    if ref_status >= 400 and ref_status != port_status:
        return False, "status code ref=%s port=%s" % (ref_status, port_status), detail
    if ref_kind != port_kind:
        return False, "answer kind ref=%s port=%s" % (detail["refShape"], detail["portShape"]), detail
    if ref_kind == "json" and (not ref_keys or not port_keys):
        return False, "no top-level key visible ref=%s port=%s" % (
            detail["refShape"], detail["portShape"]), detail
    if ref_keys != port_keys:
        only_ref = [key for key in ref_keys if key not in port_keys]
        only_port = [key for key in port_keys if key not in ref_keys]
        if (only_ref and not port_closed) or (only_port and not ref_closed):
            return False, "envelope not comparable over the read window ref=%s port=%s" % (
                detail["refShape"], detail["portShape"]), detail
        return False, "envelope ref=%s port=%s" % (detail["refShape"], detail["portShape"]), detail
    if ref_status >= 400 and (not ref_closed or not port_closed):
        return False, "error head truncated before the root closed ref=%s port=%s" % (
            detail["refShape"], detail["portShape"]), detail
    return True, None, detail


def dispatch_clear_control(ref_origin, ref_host, ref_headers, port_headers):
    """The neutral sibling that keeps this leg's verdict honest: a plain record-list route both sides
    declare statically, so nothing about the comparison depends on the #251 dispatcher rule. When this
    pair disagrees the seeded workspace is not being served the same way on both sides, and no path may
    be cleared from the bucket on that evidence.

    Both answers are read over the envelope window because this route's body runs to ~1.9 KB: at the
    evidence head window the two sides showed different counts of leading keys purely from payload length,
    which made the control report a divergence for a pair whose envelopes are the same."""
    ref_status, ref_body = get(ref_origin + DISPATCH_CLEAR_CONTROL, ref_host, ref_headers,
                               window=PROBE_ENVELOPE_WINDOW)
    port_status, port_body = http_probe("GET", PORT_ORIGIN + DISPATCH_CLEAR_CONTROL, None, port_headers,
                                        window=PROBE_ENVELOPE_WINDOW)
    clears, axis, detail = dispatch_clear_verdict(ref_status, ref_body[:PROBE_HEAD_WINDOW],
                                                port_status, port_body[:PROBE_HEAD_WINDOW],
                                                ref_envelope=ref_body, port_envelope=port_body)
    detail["path"] = DISPATCH_CLEAR_CONTROL
    detail["refBytes"] = len(ref_body)
    detail["portBytes"] = len(port_body)
    return {"path": DISPATCH_CLEAR_CONTROL, "clears": clears, "axis": axis, "detail": detail}


def dispatch_clear_outcome(clears, control_clears):
    """The truth table the REST leg applies to every reference path the port answers.

    A path is only released from the `route-missing` count when its own answer matches AND the neutral
    sibling control matched, so a fixture that cannot show agreement can only ever add rows, never
    remove them."""
    if clears and control_clears:
        return "covered"
    return "gap"


def run_rest_surface(add, ref_meta_url, ref_creds, ref_token=None, port_token=None):
    build_index()
    ref_origin, ref_host = loopback(ref_creds["origin"])
    # Both planes were historically probed credential-less, so a ref=403 / port=403 pair was
    # two independent auth gates agreeing rather than identity. Send the already-loaded tokens
    # and label which credential each side used; DIFF_REST_UNAUTHENTICATED=1 reproduces the old
    # behaviour for prior captures. Only the token file path is ever recorded, never its value.
    unauth = os.environ.get("DIFF_REST_UNAUTHENTICATED") == "1"
    ref_headers = None if (unauth or not ref_token) else {"Authorization": "Bearer " + ref_token}
    port_headers = None if (unauth or not port_token) else {"Authorization": "Bearer " + port_token}
    port_routes = collect_port_routes()
    catch_all = list(CATCH_ALL_ROUTES)
    catch_mounts = catch_all_mounts(catch_all)
    ref_routes = collect_reference_routes()
    known_extra = ("/auth/impersonate", "/auth/impersonation/tokens", "/auth/stop-impersonation")
    dispatch_covered = []
    dispatch_gaps = []
    reference_reached = []
    reference_scan_misses = []
    inconclusive = []
    catch_all_covered = []
    extra_rows = 0
    missing_rows = 0
    probed = 0
    paired = []
    port_only = []
    ref_only = []
    paired_templated = []
    meta_routes, meta_anchor = rest_metadata_routes()
    dispatch_control = dispatch_clear_control(ref_origin, ref_host, ref_headers, port_headers)
    for miss in ROUTE_SCAN_MISSES:
        if meta_anchor and miss["file"] == meta_anchor.rsplit(":", 1)[0]:
            miss["resolvedBy"] = "%d templated paths parsed from entities::SPECS at %s" % (
                len(meta_routes), meta_anchor)
    for path in sorted(set(port_routes) | set(ref_routes)):
        if path in ("/", ""):
            continue
        in_port = path in port_routes
        if in_port == (path in ref_routes):
            paired.append(path)
            if "{}" in path:
                paired_templated.append(path)
            continue
        if in_port:
            port_only.append(path)
            entry = port_routes[path]
            if entry.get("catch_all"):
                continue
            methods = sorted(entry["methods"]) or ["get"]
            verdicts = []
            reached = False
            bodyless = 0
            for method in methods:
                status, body = http_probe(method.upper(), ref_origin + path, ref_host, ref_headers)
                probed += 1
                ok, why = reference_handler_for(status, body)
                verdicts.append("%s:%s %s" % (method, status, why))
                if why == "bodyless-no-evidence":
                    bodyless += 1
                if ok:
                    reached = True
                    reference_reached.append({"path": path, "method": method, "http": status,
                                              "evidence": (body or "")[:120]})
                    break
            if reached:
                continue
            if all(v.endswith(" transport") for v in verdicts):
                inconclusive.append({"path": path, "side": "reference", "verdicts": verdicts})
                continue
            if bodyless == len(verdicts):
                inconclusive.append({"path": path, "side": "reference",
                                     "verdicts": verdicts,
                                     "why": "every method answered without a body"})
            extra_rows += 1
            add("rest", "extra-route:%s" % path,
                "reference cannot route %s for any method the port registers (%s); no upstream "
                "controller declares it" % (path, "; ".join(verdicts)),
                "port registers %s (%s)" % (path, ",".join(sorted(entry["methods"]))),
                entry["line"], "route-extra",
                known=(("the port's /auth/impersonate* routes have no "
                        "reference counterpart") if path in known_extra else None)
                      or rest_group_note(path))
            continue
        entry = ref_routes[path]
        ref_only.append(path)
        probe_path = path.replace("{}", NULL_ID) if "{}" in path else path
        # Read once, over the envelope window, and keep the head-window slice for everything that
        # classifies an answer or lands in the artifact: only the top-level key scan needs the extra
        # bytes, and a list body longer than the head hides the keys that follow it on one side only.
        port_status, port_full = http_probe("GET", PORT_ORIGIN + probe_path, None, port_headers,
                                           window=PROBE_ENVELOPE_WINDOW)
        ref_status, ref_full = get(ref_origin + probe_path, ref_host, ref_headers,
                                   window=PROBE_ENVELOPE_WINDOW)
        port_body = port_full[:PROBE_HEAD_WINDOW]
        ref_body = ref_full[:PROBE_HEAD_WINDOW]
        probed += 1
        ref_ok, ref_why = reference_handler_for(ref_status, ref_body)
        if not ref_ok and ref_why in ("cannot-route", "spa-shell"):
            reference_scan_misses.append({
                "path": path, "declared": entry.get("declared", path),
                "file": entry.get("file", ""), "refHttp": ref_status, "why": ref_why,
                "portHttp": port_status, "referenceHead": (ref_body or "")[:120]})
            add("rest", "reference-scan-miss:%s" % path,
                "the decorator scan files %s as a reference route from %s, but the running reference "
                "refuses it (http %s, %s): either the collector mis-harvested the path or the module "
                "is not mounted upstream" % (
                    path, entry.get("file", "an upstream controller"), ref_status, ref_why),
                "port answers http %s; a refusal on BOTH sides says nothing about the port, so this "
                "row is attributed to the scan" % port_status,
                REF_SCAN_ANCHOR, "reference-scan-miss",
                note="measurement gap: the reference's own answer contradicts the harvested route",
                known=rest_group_note(path))
            continue
        served, why = port_specific_handler(port_status, port_body)
        static_dispatch = path in meta_routes
        gap_axis = None
        if served or static_dispatch:
            clears, axis, detail = dispatch_clear_verdict(ref_status, ref_body,
                                                         port_status, port_body,
                                                         ref_envelope=ref_full,
                                                         port_envelope=port_full)
            record = {"path": path, "declared": entry.get("declared", path),
                      "portHttp": port_status, "handler": why,
                      "staticDispatcher": static_dispatch,
                      "evidence": (port_body or "")[:120],
                      "comparison": detail,
                      "controlUsable": dispatch_control["clears"]}
            if dispatch_clear_outcome(clears, dispatch_control["clears"]) == "covered":
                dispatch_covered.append(record)
                continue
            gap_axis = axis if not clears else "control diverged"
            record["gapAxis"] = gap_axis
            dispatch_gaps.append(record)
        if port_status == 0:
            inconclusive.append({"path": path, "side": "port", "http": port_status})
        mount = under_catch_all(path, catch_mounts)
        if mount:
            catch_all_covered.append({"path": path, "mount": mount, "portHttp": port_status,
                                      "probed": True})
        missing_rows += 1
        port_side = "port answers http %s via %s: %s" % (
            port_status, why, (port_body or "").replace("\n", " ")[:90])
        if gap_axis:
            port_side += " | the answer does not match the reference on status or envelope (#287): %s" % gap_axis
        add("rest", "missing-route:%s" % path,
            "reference declares %s (%s, http %s on the reference)"
            % (path, entry.get("file", "upstream controller"), ref_status),
            port_side,
            ANCHORS["routes"], "route-missing",
            known=rest_group_note(path))
    summary = rest_summary(port_routes, ref_routes, probed, reference_reached,
                           paired_templated)
    summary["referenceScanMisses"] = sorted(reference_scan_misses, key=lambda e: e["path"])
    summary["referenceUnresolvedDecoratorPaths"] = sorted(
        REF_SCAN_UNRESOLVED, key=lambda e: (e["file"], e["kind"], e["argument"]))
    summary["referenceWildcardMounts"] = sorted(
        ({"path": e["path"], "declared": e["declared"], "method": e["method"], "file": e["file"]}
         for e in REF_WILDCARD_MOUNTS), key=lambda e: (e["path"], e["method"]))
    summary["pairedCount"] = len(paired)
    summary["portOnlyCount"] = len(port_only)
    summary["referenceOnlyCount"] = len(ref_only)
    summary["restMetadataRoutes"] = sorted(meta_routes)
    summary["restMetadataAnchor"] = meta_anchor
    summary["dispatchCoveredMissing"] = sorted(dispatch_covered, key=lambda e: e["path"])
    summary["dispatchGapMissing"] = sorted(dispatch_gaps, key=lambda e: e["path"])
    summary["dispatchControl"] = dispatch_control
    summary["referenceReachedExtra"] = sorted(reference_reached, key=lambda e: e["path"])
    summary["inconclusive"] = sorted(inconclusive, key=lambda e: e["path"])
    summary["referenceAuth"] = "none" if not ref_headers else "token"
    summary["portAuth"] = "none" if not port_headers else "token"
    summary["unauthenticatedSwitch"] = unauth
    summary["referenceTokenFile"] = REF_TOKEN_FILE if ref_headers else None
    summary["portTokenFile"] = PORT_TOKEN_FILE if port_headers else None
    summary["portHasCatchAll"] = bool(catch_all)
    summary["catchAllHarvested"] = catch_all
    summary["catchAllMounts"] = sorted(catch_mounts)
    summary["catchAllCoveredMissing"] = sorted(catch_all_covered, key=lambda e: e["path"])
    summary["testRegionRoutesExcluded"] = sum(e["sites"] for e in TEST_REGION_EXCLUDED)
    summary["testRegionParsedExcluded"] = sum(e["parsed"] for e in TEST_REGION_EXCLUDED)
    summary["testRegionFiles"] = sorted(TEST_REGION_EXCLUDED, key=lambda e: e["file"])
    summary["routeCountTrust"] = route_count_trust(
        ref_routes, ref_wild_prefixes(), list(REF_ALIAS_MOUNTS), reference_reached,
        catch_mounts, extra_rows, missing_rows, inconclusive)
    REST_SURFACE_SAMPLE["paired"] = sorted(paired)
    REST_SURFACE_SAMPLE["portOnly"] = sorted(port_only)
    REST_SURFACE_SAMPLE["referenceOnly"] = sorted(ref_only)
    return summary


FRAMING_METHODS = ("get", "post", "options")
FRAMING_CONTROLS = ("/healthz", "/totally-made-up-xyz")
FRAMING_FIXTURE_CONTROLS = (("/healthz", "get"), ("/totally-made-up-xyz", "get"))
FRAMING_HAND_CAPTURE = "auth-framing-probe-2026-12-03-envelope-tip.json"
REST_SURFACE_SAMPLE = {"paired": [], "portOnly": [], "referenceOnly": []}


def ref_wild_prefixes():
    """The path prefixes the reference serves through an Express wildcard mount rather than a named
    controller path, measured from the decorators themselves."""
    prefixes = set()
    for entry in REF_WILDCARD_MOUNTS:
        head = entry["path"].split("{}")[0].rstrip("/")
        if head:
            prefixes.add(head)
    return sorted(prefixes)


def under_prefix(path, prefixes):
    for prefix in sorted(prefixes, key=len, reverse=True):
        if path == prefix or path.startswith(prefix + "/"):
            return prefix
    return None


def route_count_trust(ref_routes, wild_prefixes, alias_mounts, reference_reached,
                      port_catch_mounts, extra_rows, missing_rows, inconclusive):
    """How far the route-missing/route-extra counts can be trusted, as measured numbers."""
    alias_paths = sorted({e["path"] for e in alias_mounts})
    missing_under_ref_wild = sorted({p for p in under_prefix_rows(ref_routes, wild_prefixes)})
    return {
        "referenceNamedRoutesScanned": len(ref_routes),
        "referenceAliasPathsRecovered": alias_paths,
        "referenceWildcardPrefixes": wild_prefixes,
        "referenceScanMissesProvedLive": sorted({e["path"] for e in reference_reached}),
        "portCatchAllMounts": sorted(port_catch_mounts),
        "routeExtraRows": extra_rows,
        "routeMissingRows": missing_rows,
        "inconclusivePaths": sorted({e["path"] for e in inconclusive}),
        "referenceDeclaredUnderItsOwnWildcard": missing_under_ref_wild,
        "trustworthy": {
            "routeExtra": ("a row is emitted only when every method the port registers answers the "
                           "reference with a cannot-route or bodyless response, so a POST-only "
                           "controller can no longer masquerade as absent"),
            "routeMissing": ("trustworthy for named controller paths only; %d reference paths live "
                             "under its own Express wildcard mounts, and both sides' record "
                             "dispatchers answer unregistered paths, so a missing row there means "
                             "the port's dispatcher refused, not that the route is absent"
                             % len(missing_under_ref_wild)),
            "unusable": ("paths where every method answered with no body are counted in "
                         "inconclusivePaths and never as a divergence"),
        },
    }


def under_prefix_rows(routes, prefixes):
    out = []
    for path in routes:
        if "{}" in path:
            continue
        if under_prefix(path, prefixes):
            out.append(path)
    return out


FRAMING_CAUSE_ANCHORS = {
    "cors-policy": ("routes/cors.rs", 44),
}


def framing_anchor(cause):
    """The CORS reflection decision has its own line; every other framing cause is a property of
    the merged router stack, so it cites the router builder rather than inventing a pointer."""
    if cause in FRAMING_CAUSE_ANCHORS:
        file_part, line = FRAMING_CAUSE_ANCHORS[cause]
        return "%s:%s" % (rel(os.path.join(SERVER_SRC, file_part)), line)
    return ANCHORS.get("routes", "%s:80" % rel(os.path.join(SERVER_SRC, "routes", "mod.rs")))


def framing_headers(origin, token, method):
    """Origin + credential on every request: the app-level CORS layer only reflects for an
    Origin-bearing credentialed call, which is what makes #162's headers visible."""
    headers = {"Origin": origin}
    if token:
        headers["Authorization"] = "Bearer " + token
    if method == "options":
        headers["Access-Control-Request-Method"] = "POST"
        headers["Access-Control-Request-Headers"] = "content-type,authorization"
    return headers


def framing_shape_line(resp):
    return "http %s ct=%s len=%s/%s te=%s" % (
        resp["status"], resp.get("contentType"), resp.get("declaredLength"), resp["bodyLen"],
        resp.get("transferEncoding") or "-")


def load_framing_capture():
    """The hand-measured framing facts this leg has to reproduce; None when absent."""
    path = os.path.join(OUT_DIR, FRAMING_HAND_CAPTURE)
    if not os.path.exists(path):
        return None
    try:
        with open(path, encoding="utf-8") as handle:
            return json.load(handle)
    except (OSError, ValueError):
        return None


def framing_sample(cap, capture):
    """Cluster-representative paths for the framing leg: one path per top-level URL segment,
    taken round-robin across the paired / port-only / reference-only sets, plus the paths the
    hand capture measured and two controls. Templated paths are skipped because a framing row on
    a synthesised id describes the id, not the route."""
    buckets = {}
    for paths in (REST_SURFACE_SAMPLE["paired"], REST_SURFACE_SAMPLE["portOnly"],
                  REST_SURFACE_SAMPLE["referenceOnly"]):
        for path in paths:
            if "{}" in path or path.count("/") < 2:
                continue
            buckets.setdefault(path.split("/")[1], []).append(path)
    picked = []
    while len(picked) < cap and buckets:
        for key in sorted(buckets):
            if not buckets[key]:
                continue
            candidate = buckets[key].pop(0)
            if candidate not in picked and len(picked) < cap:
                picked.append(candidate)
            if not buckets[key]:
                del buckets[key]
            if len(picked) >= cap:
                break
    if capture:
        picked += [leg["path"] for leg in capture.get("legs", [])]
    return sorted(set(picked) | set(FRAMING_CONTROLS))


def framing_cors_only(ref, port):
    return {"reference": sorted(set(ref["values"]) - set(port["values"])),
            "port": sorted(set(port["values"]) - set(ref["values"]))}


def framing_crosscheck(results, capture):
    """Re-derive the hand-measured framing capture from the automated leg so the recorded facts are
    reproduced by the instrument rather than restated in prose. A leg can only match exactly when
    the hand request needed no body, so body-dependent legs are compared on their invariants."""
    if not capture:
        return {"status": "capture absent", "legs": []}
    by_key = {(e["path"], e["method"]): e["reference"] for e in results}
    legs = []
    for leg in capture.get("legs", []):
        key = (leg["path"], leg["method"].lower())
        got = by_key.get(key)
        if got is None:
            legs.append({"method": leg["method"], "path": leg["path"], "match": "not sampled"})
            continue
        body_dependent = leg["path"] in ("/graphql", "/metadata")
        checks = {"status": str(leg["status"]) == str(got["status"]),
                  "content-type": leg["content_type"] == got["contentType"],
                  "transferEncoding": (leg["transfer_encoding"] or "-")
                                      == (got["transferEncoding"] or "-"),
                  "lengthEqualsBody": str(leg["content_length"]) == str(leg["body_len"])}
        legs.append({"method": leg["method"], "path": leg["path"],
                     "bodyDependent": body_dependent, "checks": checks,
                     "measured": framing_shape_line(got),
                     "hand": "http %s ct=%s len=%s/%s te=%s" % (
                         leg["status"], leg["content_type"], leg["content_length"],
                         leg["body_len"], leg["transfer_encoding"] or "-"),
                     "match": ("invariants" if body_dependent and checks["transferEncoding"]
                               and checks["lengthEqualsBody"] else
                               "exact" if all(checks.values()) else "differs")})
    counts = {}
    for leg in legs:
        counts[leg["match"]] = counts.get(leg["match"], 0) + 1
    return {"capture": FRAMING_HAND_CAPTURE, "counts": counts, "legs": legs}


def framing_cause(diffs):
    """What a framing row means, so the ledger can group rows by cause instead of by path."""
    joined = " | ".join(diffs)
    if "auth-refusal" in joined:
        return "guard-body", ("both sides refuse with the same status and only the refusal TEXT differs: "
                              "the guard fired on both sides, so this is the refusal envelope, not the "
                              "order in which the guard runs")
    if re.search(r"status ref=403 port=400\b", joined):
        return "guard-mismatch", ("the reference's guard answers 403 and the port answers 400: the cause "
                                  "can be the guard order (tracker #181), the PROBE'S OWN role/seed flags, "
                                  "or a different envelope - the wire alone cannot tell them apart, so the "
                                  "owning lane must attribute it")
    if re.search(r"status ref=404 port=405\b", joined):
        return "method-dispatch", ("axum answers a registered path with an unregistered method as "
                                   "405 with no body, while the reference falls through to its 404 "
                                   "cannot-route JSON envelope")
    if re.search(r"status ref=400 port=200\b", joined):
        return "empty-body-acceptance", ("the leg sends an empty JSON body: the reference rejects "
                                         "it at parse time, the port answers a GraphQL error payload")
    if "access-control-" in joined:
        return "cors-policy", ("the port answers access-control-allow-origin: * while also sending "
                               "allow-credentials: true, which a browser rejects for credentialed "
                               "requests (tracker #162)")
    names = re.search(r"header names ref-only=(\[[^\]]*\]) port-only=(\[[^\]]*\])", joined)
    if names and "etag" in names.group(1):
        return "caching-header", "the reference emits an etag for this response, the port does not"
    if names:
        return "header-set", "the two sides send different header names for the same request"
    return "other", None


def framing_invariants(results):
    """The framing facts a hand capture recorded, re-derived across the whole sample: no chunked
    encoding, and content-length equal to the number of body bytes on every non-204 answer."""
    checked = {"comparisons": len(results)}
    for side in ("reference", "port"):
        bodyful = [r[side] for r in results if r[side]["status"] not in (204, 304)]
        checked[side] = {
            "lengthMatchesBody": sum(1 for r in bodyful
                                     if str(r["declaredLength"]) == str(r["bodyLen"])),
            "of": len(bodyful),
            "withTransferEncoding": sum(1 for r in bodyful if r["transferEncoding"]),
            "bodylessNon204": sum(1 for r in bodyful if not r["bodyLen"]),
        }
    return checked


def framing_cors_coverage(results):
    """How many access-control-* headers each side actually sent, per method. A framing leg that
    compared nothing would also report zero divergences, so the coverage is published next to it."""
    out = {}
    for method in FRAMING_METHODS:
        rows = [r for r in results if r["method"] == method]
        if not rows:
            continue
        out[method] = {
            "comparisons": len(rows),
            "referenceHeaders": sorted({min((len(r["reference"]["values"]) for r in rows),
                                           default=0)}),
            "portHeaders": sorted({min((len(r["port"]["values"]) for r in rows), default=0)}),
            "namesReference": sorted({n for r in rows for n in r["reference"]["values"]}),
            "namesPort": sorted({n for r in rows for n in r["port"]["values"]}),
            "valueDivergences": sum(1 for r in rows
                                    if any(d.startswith("access-control-") for d in r["divergences"])),
        }
    return out


def framing_fixture_control(results):
    """The two always-probed legs whose agreement is a property of the harness rather than of the
    port: GET on a live health route and GET on a path neither side routes. Either one diverging
    means the two sides were not compared over the same transport, so the run cannot read as parity
    or as divergence anywhere else either."""
    legs = []
    for path, method in FRAMING_FIXTURE_CONTROLS:
        rows = [r for r in results if r["path"] == path and r["method"] == method]
        if not rows:
            legs.append({"path": path, "method": method, "axis": "control never probed"})
            continue
        diffs = rows[0]["divergences"]
        legs.append({"path": path, "method": method,
                     "axis": None if not diffs else "; ".join(diffs)[:160]})
    return {"legs": legs, "usable": all(e["axis"] is None for e in legs)}


def framing_row_note(control):
    """The void stamp a diverging fixture control puts on every framing row of the run."""
    if control["usable"]:
        return None
    bad = "; ".join("%s %s: %s" % (e["method"], e["path"], e["axis"])
                    for e in control["legs"] if e["axis"] is not None)
    return "measurement gap: the framing fixture control diverged (%s)" % bad[:220]


def run_rest_framing(add, ref_creds, ref_token, port_token):
    """Framing leg: for a sample of paths, issue credentialed Origin-bearing GET/POST/OPTIONS at
    both sides and compare status, content-type, declared vs actual length, transfer-encoding, the
    header-name set and the access-control-* values. Historically no leg carried header content, so
    every framing row in a prior capture was invisible."""
    cap = int(os.environ.get("DIFF_FRAMING_CAP", "12"))
    ref_api, ref_host = loopback(ref_creds["origin"])
    capture = load_framing_capture()
    results = []
    pending = []
    transport = []
    axes = {}
    causes = {}
    detail = []
    cors_rows = []
    for path in framing_sample(cap, capture):
        for method in FRAMING_METHODS:
            ref = framing_probe(method.upper(), ref_api + path, ref_host,
                                framing_headers(ref_creds["origin"], ref_token, method))
            port = framing_probe(method.upper(), PORT_ORIGIN + path, None,
                                 framing_headers(PORT_ORIGIN, port_token, method))
            ref["requestOrigin"] = ref_creds["origin"]
            port["requestOrigin"] = PORT_ORIGIN
            if ref["status"] == 0 or port["status"] == 0:
                transport.append({"path": path, "method": method,
                                  "reference": ref["status"], "port": port["status"]})
                continue
            diffs = framing_divergences(ref, port)
            cors = framing_cors_only(ref, port)
            entry = {"path": path, "method": method, "reference": ref, "port": port,
                     "divergences": diffs, "corsOnly": cors}
            results.append(entry)
            for diff in diffs:
                axis = diff.split(" ", 1)[0]
                axes[axis] = axes.get(axis, 0) + 1
            if diffs:
                cors_only = [d for d in diffs if d.startswith("access-control-")]
                if cors_only:
                    cors_rows.append({"path": path, "method": method, "values": cors_only})
                cause, note = framing_cause(diffs)
                causes[cause] = causes.get(cause, 0) + 1
                detail.append({"path": path, "method": method, "cause": cause,
                               "reference": framing_shape_line(ref),
                               "port": framing_shape_line(port),
                               "diffs": diffs,
                               "corsOnly": framing_cors_only(ref, port)})
                pending.append({
                    "case": "framing:%s %s" % (method.upper(), path),
                    "reference": framing_shape_line(ref) + " names=" + ",".join(ref["names"]),
                    "port": framing_shape_line(port) + " names=" + ",".join(port["names"]),
                    "anchor": framing_anchor(cause),
                    "known": note,
                })
    control = framing_fixture_control(results)
    row_note = framing_row_note(control)
    released = 0
    voided = 0
    for entry in pending:
        if row_note is None:
            released += 1
        else:
            voided += 1
        add("rest-framing", entry["case"], entry["reference"], entry["port"],
            entry["anchor"], "framing", note=row_note, known=entry["known"])
    return {
        "fixtureControl": control,
        "rowsReleased": released,
        "rowsVoided": voided,
        "methods": list(FRAMING_METHODS),
        "credentialed": bool(ref_token and port_token),
        "sampleCap": cap,
        "sampledPaths": sorted({e["path"] for e in results}),
        "comparisons": len(results),
        "divergentComparisons": sum(1 for e in results if e["divergences"]),
        "cleanComparisons": sum(1 for e in results if not e["divergences"]),
        "axes": dict(sorted(axes.items())),
        "causes": dict(sorted(causes.items())),
        "invariants": framing_invariants(results),
        "divergentDetails": sorted(detail, key=lambda e: (e["path"], e["method"])),
        "corsValueRows": sorted(cors_rows, key=lambda e: (e["path"], e["method"])),
        "corsHeaderTotals": {
            "referenceOnly": sorted({n for e in results for n in e["corsOnly"]["reference"]}),
            "portOnly": sorted({n for e in results for n in e["corsOnly"]["port"]}),
        },
        "corsCoverage": framing_cors_coverage(results),
        "transportFailures": sorted(transport, key=lambda e: (e["path"], e["method"])),
        "handCaptureCrosscheck": framing_crosscheck(results, capture),
        "anchor": framing_anchor("cors-policy"),
        "wildcardNote": ("204 preflight and unroutable HEAD carry no bytes on either side, so a "
                         "bodyless response is never counted as evidence of presence or absence"),
    }


COERCION_GRAPHQL_RS = os.path.join(SERVER_SRC, "query", "entry", "graphql.rs")
COERCION_SURFACE = "graphql-coercion"
COERCION_KIND = "variable-coercion"
COERCION_CAPTURE_DIR = os.path.join(REPO, "rust/parity/core-introspection")
COERCION_CAPTURES = ("var-coercion-2026-12-03-after.json",
                     "var-coercion-2026-12-03-before.json")
COERCION_FINDINGS = (
    ("float-at-first", 'query{ people(first:2.5){ edges { node { id } } } }'),
    ("literal-list-at-first", 'query{ people(first:[1,2]){ edges { node { id } } } }'),
    ("list-at-offset", 'query{ people(offset:[1,2], first:1){ edges { node { id } } } }'),
)
COERCION_CONTROLS = (
    ("control-null-at-first", 'query{ people(first:null){ edges { node { id } } } }'),
    ("control-valid-first", 'query{ people(first:1){ edges { node { id } } } }'),
)
COERCION_SHAPE_KEYS = ("status", "code", "subCode", "message", "hasDataKey")


def coercion_shape(status, body):
    """One side's answer reduced to the keys the leg compares, with the same field names the
    tracked captures carry so a live pair and a capture pair are the same measurement."""
    errs = body.get("errors") if isinstance(body, dict) else None
    first = errs[0] if isinstance(errs, list) and errs and isinstance(errs[0], dict) else {}
    ext = first.get("extensions") if isinstance(first.get("extensions"), dict) else {}
    data = body.get("data") if isinstance(body, dict) else None
    return {
        "status": status,
        "code": ext.get("code"),
        "subCode": ext.get("subCode"),
        "message": first.get("message"),
        "hasDataKey": isinstance(body, dict) and "data" in body,
        "dataNull": data is None,
        "transport": body.get("_transport") if isinstance(body, dict) else None,
    }


def coercion_side_line(shape):
    return "http %s code=%s sub=%s data=%s msg=%s" % (
        shape["status"], shape["code"], shape["subCode"], shape["hasDataKey"],
        (shape["message"] or "")[:110])


def coercion_divergences(ref, port):
    return ["%s ref=%r port=%r" % (key, ref.get(key), port.get(key))
            for key in COERCION_SHAPE_KEYS if ref.get(key) != port.get(key)]


def coercion_cause(name, diffs):
    if name == "float-at-first":
        return "float-at-int"
    if any("code ref=" in d for d in diffs):
        return "error-shape"
    return "list-at-scalar"


def coercion_anchor(cause):
    """Each coercion cause cites the decision that produces it, resolved from the live source so a
    moved line cannot leave a stale file:0 citation in the ledger."""
    needles = {
        "float-at-int": '"first" | "last" | "offset" => value.is_number(),',
        "list-at-scalar": "fn validate_connection_arguments",
        "error-shape": "fn validate_connection_arguments",
    }
    line = text_line(COERCION_GRAPHQL_RS, needles.get(cause, "fn validate_connection_arguments"))
    if not line:
        return "%s:0" % rel(COERCION_GRAPHQL_RS)
    return "%s:%s" % (rel(COERCION_GRAPHQL_RS), line)


def coercion_control(results):
    """The two legs whose agreement is a property of the transport rather than of the port: a null
    at an Int argument and a well-typed first. Either one diverging means the two sides were not
    compared over the same fixture, so no coercion claim from the run can be read either way."""
    legs = []
    for name, _query in COERCION_CONTROLS:
        rows = [r for r in results if r["name"] == name]
        if not rows:
            legs.append({"name": name, "axis": "control never probed"})
            continue
        diffs = rows[0]["divergences"]
        legs.append({"name": name, "axis": None if not diffs else "; ".join(diffs)[:160]})
    return {"legs": legs, "usable": all(e["axis"] is None for e in legs)}


def coercion_row_note(control):
    if control["usable"]:
        return None
    bad = "; ".join("%s: %s" % (e["name"], e["axis"]) for e in control["legs"] if e["axis"])
    return "measurement gap: the coercion control diverged (%s)" % bad[:220]


def coercion_payload_consistency(rows):
    """A captured answer has to belong to the payload it is filed under. The tracked core captures
    hold a leg whose reference message quotes a number the stored query never sent, which is enough
    to make its divergence unattributable, so the leg checks the pairing instead of trusting it."""
    offenders = []
    for row in rows:
        message = row.get("reference", {}).get("message") or ""
        for value in re.findall(r'-?\d+(?:\.\d+)?', message):
            if value not in (row.get("query") or ""):
                offenders.append({"name": row["name"], "quoted": value,
                                  "query": (row.get("query") or "")[:90]})
                break
    return offenders


def coercion_capture_legs():
    """The newest tracked two-sided coercion capture, keyed by leg name, or None."""
    for name in COERCION_CAPTURES:
        path = os.path.join(COERCION_CAPTURE_DIR, name)
        if not os.path.exists(path):
            continue
        try:
            with open(path, encoding="utf-8") as handle:
                cap = json.load(handle)
        except (OSError, ValueError):
            continue
        legs = cap.get("legs") or {}
        ref, port = legs.get("reference") or {}, legs.get("port") or {}
        keyed = {}
        for case in list(COERCION_FINDINGS) + list(COERCION_CONTROLS):
            name_key, query = case[0], case[1]
            if name_key not in ref or name_key not in port:
                continue
            keyed[name_key] = {
                "name": name_key,
                "query": ref[name_key].get("query") or query,
                "reference": {k: ref[name_key].get(k) for k in COERCION_SHAPE_KEYS},
                "port": {k: port[name_key].get(k) for k in COERCION_SHAPE_KEYS},
            }
        if keyed:
            return {"file": name, "measuredAt": cap.get("measuredAt"),
                    "sha": cap.get("portGitSha"), "legs": keyed}
    return None


def run_graphql_coercion(add, ref_core_url, port_core_url, ref_host, ref_token, port_token):
    """Coercion leg: ask both sides the same malformed-argument payload and compare the error each
    one returns, because a status code alone cannot tell an accepted float from a silently dropped
    one. Live when both responders answer; otherwise the newest tracked two-sided capture, labelled
    as such; and when neither exists the leg files a gap rather than staying quiet."""
    probed = []
    transport = []
    for name, query in list(COERCION_FINDINGS) + list(COERCION_CONTROLS):
        ref_status, ref_body = post(ref_core_url, (ref_token or {}).get("token"), ref_host, query)
        port_status, port_body = post(port_core_url, (port_token or {}).get("token"), None, query)
        ref_shape = coercion_shape(ref_status, ref_body)
        port_shape = coercion_shape(port_status, port_body)
        if ref_shape["transport"] or port_shape["transport"] or ref_status == 0 or port_status == 0:
            transport.append({"name": name,
                              "reference": ref_shape["transport"] or "http %s" % ref_status,
                              "port": port_shape["transport"] or "http %s" % port_status})
            continue
        probed.append({"name": name, "query": query,
                       "reference": ref_shape, "port": port_shape,
                       "divergences": coercion_divergences(ref_shape, port_shape)})
    source = "live"
    capture = None
    legs = probed
    if transport or not probed:
        capture = coercion_capture_legs()
        if capture:
            source = "tracked-capture:%s@%s" % (capture["file"], (capture["sha"] or "")[:8])
            legs = []
            for name, _query in list(COERCION_FINDINGS) + list(COERCION_CONTROLS):
                entry = capture["legs"].get(name)
                if not entry:
                    continue
                legs.append(dict(entry, divergences=coercion_divergences(
                    entry["reference"], entry["port"])))
    control = coercion_control(legs)
    row_note = coercion_row_note(control)
    mismatch = coercion_payload_consistency(legs)
    mismatch_names = {m["name"] for m in mismatch}
    pending = []
    for entry in legs:
        if not entry["divergences"]:
            continue
        cause = coercion_cause(entry["name"], entry["divergences"])
        note = row_note
        if entry["name"] in mismatch_names and note is None:
            note = ("measurement gap: the %s answer quotes a number the filed query never sent "
                    "(quoted %s), so the pair cannot be attributed to a payload"
                    % (entry["name"], ", ".join(m["quoted"] for m in mismatch
                                                if m["name"] == entry["name"])))
        pending.append({
            "case": "coercion:%s" % entry["name"],
            "reference": coercion_side_line(entry["reference"]),
            "port": coercion_side_line(entry["port"]),
            "anchor": coercion_anchor(cause),
            "note": note,
            "known": "%s over %s" % (cause, source),
        })
    released = sum(1 for e in pending if e["note"] is None)
    voided = len(pending) - released
    for entry in pending:
        add(COERCION_SURFACE, entry["case"], entry["reference"], entry["port"],
            entry["anchor"], COERCION_KIND, note=entry["note"], known=entry["known"])
    if not legs:
        add(COERCION_SURFACE, "coercion:unmeasured",
            "neither side reachable: %s" % json.dumps(transport[:2]),
            "no tracked capture in %s" % rel(COERCION_CAPTURE_DIR),
            coercion_anchor("list-at-scalar"), COERCION_KIND,
            note="measurement gap: neither coercion responder answered and no tracked capture was "
                 "readable, so the leg compared nothing")
    baseline = None
    if len(COERCION_CAPTURES) > 1:
        older = os.path.join(COERCION_CAPTURE_DIR, COERCION_CAPTURES[1])
        if os.path.exists(older):
            try:
                with open(older, encoding="utf-8") as handle:
                    old = (json.load(handle).get("legs") or {})
                oref, oport = old.get("reference") or {}, old.get("port") or {}
                baseline = sum(1 for n, _ in list(COERCION_FINDINGS) + list(COERCION_CONTROLS)
                               if n in oref and n in oport and coercion_divergences(
                                   {k: oref[n].get(k) for k in COERCION_SHAPE_KEYS},
                                   {k: oport[n].get(k) for k in COERCION_SHAPE_KEYS}))
            except (OSError, ValueError):
                baseline = None
    return {
        "source": source,
        "control": control,
        "cases": [n for n, _ in COERCION_FINDINGS],
        "controlCases": [n for n, _ in COERCION_CONTROLS],
        "comparisons": len(legs),
        "divergentComparisons": sum(1 for e in legs if e["divergences"]),
        "baselineDivergentComparisons": baseline,
        "rowsEmitted": len(pending) + (1 if not legs else 0),
        "rowsReleased": released,
        "rowsVoided": voided,
        "payloadMismatch": mismatch,
        "transportFailures": transport,
        "axes": {e["name"]: e["divergences"] for e in legs if e["divergences"]},
        "anchor": coercion_anchor("list-at-scalar"),
        "note": ("a float at an Int-shaped argument is a coercion question the port answers by "
                 "reading is_number, so the integer test is the divergence rather than the status"),
    }


REST_BATCH_ROUTE_PATHS = ("/rest/batch/companies", "/rest/companies/batch")
REST_BATCH_ROUTE_CONTROL = "/rest/companies"
REST_BATCH_ROUTE_SURFACE = "rest-batch-route"
REST_BATCH_ROUTE_KIND = "rest-batch-segment-order"


def batch_route_side_line(resp):
    return "http %s ct=%s len=%s body=%s" % (
        resp["status"], resp.get("contentType"), resp["bodyLen"],
        (resp.get("bodyHead") or "").replace("\n", " ")[:90])


def batch_route_message(resp):
    """The error body the status alone hides, measured rather than recalled.

    The head is a prefix, so an unparseable fragment is compared as text at the same length on both
    sides; that keeps a tail-only difference invisible and says so in the row rather than guessing."""
    raw = (resp.get("bodyHead") or "").strip()
    try:
        parsed = json.loads(raw)
    except ValueError:
        return "body=%s" % raw[:90]
    if isinstance(parsed, dict):
        parts = []
        for key in ("message", "messages", "error", "code"):
            value = parsed.get(key)
            if isinstance(value, (list, tuple)):
                value = ",".join(str(v) for v in value)
            if value:
                parts.append("%s=%s" % (key, value))
        if parts:
            return " ".join(parts)[:140]
    return "body=%s" % raw[:90]


def batch_route_axis(ref, port):
    """The axis the #280 claim rests on: does this segment order resolve to a route, and does the
    refusal say the same thing when both sides refuse?

    A GET writes nothing, so a status delta is a route-shape fact rather than a data fact, and two
    sides agreeing on 404 is a pass, not a missing measurement. A 200 pair is a data comparison, so
    only an error status gets its body read."""
    if ref["status"] != port["status"]:
        return "status ref=%s port=%s" % (ref["status"], port["status"])
    if ref["status"] >= 400:
        ref_body, port_body = batch_route_message(ref), batch_route_message(port)
        if ref_body != port_body:
            return "%s | body %s vs %s" % ("error-body", ref_body, port_body)
    return None


def batch_route_rows(results, control_axis):
    """The plain-object control gates the verdict: when `GET /rest/companies` itself differs the two
    sides are not serving the same seeded workspace, so a batch row would describe the fixture rather
    than the parser. A row is a route-shape claim only while the control agrees."""
    if control_axis:
        return []
    return [entry for entry in results if entry["axis"]]


def run_rest_batch_route(add, ref_creds, ref_token, port_token):
    """Batch-route leg (#280): the reference's parser treats `batch` as the FIRST segment
    (engine/api/rest/input-request-parsers/path-parser-utils/parse-core-path.utils.ts:38), so
    /rest/batch/companies is the batch route there and /rest/companies/batch names an object called
    batch. No leg probed either order before, so the port's reserved arm could invert the rule and
    the ledger stayed silent."""
    ref_api, ref_host = loopback(ref_creds["origin"])
    results = []
    raw = {}
    for path in REST_BATCH_ROUTE_PATHS:
        ref = framing_probe("GET", ref_api + path, ref_host,
                            framing_headers(ref_creds["origin"], ref_token, "get"))
        port = framing_probe("GET", PORT_ORIGIN + path, None,
                             framing_headers(PORT_ORIGIN, port_token, "get"))
        axis = batch_route_axis(ref, port)
        raw[path] = (ref, port)
        results.append({"path": path,
                        "reference": {"status": ref["status"], "bodyLen": ref["bodyLen"],
                                      "message": batch_route_message(ref)},
                        "port": {"status": port["status"], "bodyLen": port["bodyLen"],
                                 "message": batch_route_message(port)},
                        "axis": axis})
    control_ref = framing_probe("GET", ref_api + REST_BATCH_ROUTE_CONTROL, ref_host,
                                framing_headers(ref_creds["origin"], ref_token, "get"))
    control_port = framing_probe("GET", PORT_ORIGIN + REST_BATCH_ROUTE_CONTROL, None,
                                 framing_headers(PORT_ORIGIN, port_token, "get"))
    control_axis = batch_route_axis(control_ref, control_port)
    emitting = batch_route_rows(results, control_axis)
    for entry in emitting:
        ref, port = raw[entry["path"]]
        add(REST_BATCH_ROUTE_SURFACE, "batch-route:GET %s" % entry["path"],
            batch_route_side_line(ref), batch_route_side_line(port),
            ANCHORS.get("rest_batch"), REST_BATCH_ROUTE_KIND,
            known="the two sides disagree on which segment order the REST dispatcher reserves")
    return {
        "paths": list(REST_BATCH_ROUTE_PATHS),
        "control": {"path": REST_BATCH_ROUTE_CONTROL,
                    "reference": {"status": control_ref["status"], "bodyLen": control_ref["bodyLen"],
                                  "message": batch_route_message(control_ref)},
                    "port": {"status": control_port["status"], "bodyLen": control_port["bodyLen"],
                             "message": batch_route_message(control_port)},
                    "axis": control_axis},
        "usable": control_axis is None,
        "credentialed": bool(ref_token and port_token),
        "comparisons": len(results),
        "divergentComparisons": sum(1 for e in results if e["axis"]),
        "rowsEmitted": len(emitting),
        "details": sorted(results, key=lambda e: e["path"]),
        "parserRule": ("twenty-server/src/engine/api/rest/input-request-parsers/"
                       "path-parser-utils/parse-core-path.utils.ts:38"),
        "anchor": ANCHORS.get("rest_batch"),
    }


def batch_route_selftest():
    """A leg that emits a row for every status delta, including a delta the port does not have, would
    turn a fixed route into a new divergence; a leg that emits on nothing would pass the inverted
    order. Both directions are pinned here without a server."""
    failures = []
    build_index()
    resolved = {"status": 200, "bodyLen": 4210, "contentType": "application/json",
                "bodyHead": '{"data":[{"id":"11111111-1111-1111-1111-111111111111"}'}
    unroutable = {"status": 404, "bodyLen": 62, "contentType": "application/json",
                  "bodyHead": '{"message":"Cannot GET /rest/batch/companies","error":"Not Found"'}
    if batch_route_axis(resolved, unroutable) is None:
        failures.append("an inverted batch segment produced no axis")
    if batch_route_axis(resolved, resolved) is not None:
        failures.append("two sides resolving the same order produced a row")
    if batch_route_axis(unroutable, unroutable) is not None:
        failures.append("two sides refusing the same order produced a row")
    uuid_refusal = {"status": 400, "bodyLen": 71, "contentType": "application/json",
                    "bodyHead": '{"message":"\\"batch\\" is not a valid UUID",'
                                '"error":"Bad Request","statusCode":400}'}
    object_refusal = {"status": 400, "bodyLen": 88, "contentType": "application/json",
                      "bodyHead": '{"statusCode":400,"error":"Error",'
                                  '"messages":["object \'batch\' not found. eg: companies"]}'}
    list_answer = {"status": 200, "bodyLen": 3120, "contentType": "application/json",
                   "bodyHead": '{"data":[{"id":"22222222-2222-2222-2222-222222222222"}'}
    if batch_route_axis(uuid_refusal, object_refusal) is None:
        failures.append("two http 400 refusals saying different things produced no axis")
    if batch_route_axis(uuid_refusal, uuid_refusal) is not None:
        failures.append("the same http 400 refusal on both sides produced a row")
    if batch_route_axis(resolved, list_answer) is not None:
        failures.append("two http 200 answers with different rows produced a route row")
    if "not a valid UUID" not in batch_route_message(uuid_refusal):
        failures.append("batch_route_message lost the reference wording: %r"
                        % batch_route_message(uuid_refusal))
    anchor = str(ANCHORS.get("rest_batch") or "")
    if not anchor or anchor.endswith(":0"):
        failures.append("rest_batch anchor unresolved: %r" % anchor)
    if "batch" not in anchor.split(":")[0] and "rest.rs" not in anchor:
        failures.append("rest_batch anchor cites %s, not the REST entry" % anchor)
    if list(REST_BATCH_ROUTE_PATHS) != ["/rest/batch/companies", "/rest/companies/batch"]:
        failures.append("batch route sample lost one of the two orders: %r"
                        % (list(REST_BATCH_ROUTE_PATHS),))
    for line in (batch_route_side_line(resolved), batch_route_side_line(unroutable)):
        if "http" not in line or "body=" not in line:
            failures.append("batch route shape line dropped its evidence: %r" % line)
    two_orders = [{"path": REST_BATCH_ROUTE_PATHS[0], "axis": "status ref=200 port=404"},
                  {"path": REST_BATCH_ROUTE_PATHS[1], "axis": "error-body a vs b"}]
    if [entry["path"] for entry in batch_route_rows(two_orders, None)] != list(REST_BATCH_ROUTE_PATHS):
        failures.append("an agreeing plain-object control suppressed a batch row: %r"
                        % (batch_route_rows(two_orders, None),))
    if batch_route_rows(two_orders, "status ref=200 port=403"):
        failures.append("a diverging plain-object control still let batch rows out, so an unseeded or "
                        "unauthenticated workspace would read as a parser defect")
    if batch_route_rows([{"path": REST_BATCH_ROUTE_PATHS[0], "axis": None}], None):
        failures.append("two sides agreeing on a batch order emitted a row")
    if REST_BATCH_ROUTE_CONTROL in REST_BATCH_ROUTE_PATHS:
        failures.append("the plain-object control re-probes an order it holds constant: %r"
                        % REST_BATCH_ROUTE_CONTROL)
    if failures:
        for failure in failures:
            log("FAIL batch-route-selftest: %s" % failure)
        raise SystemExit(1)
    log("batch-route-selftest: a status delta or a differing http 400 body on either order emits "
        "exactly one row while the plain-object control agrees, agreement in either direction, a "
        "200-vs-200 body difference and any diverging control emit none, and the anchor resolves "
        "to %s" % anchor)
    return 0


_NEST_TARGET_RE = re.compile(r'\.nest\(\s*"([^"]+)"\s*,\s*([^;]*?::router\s*\(\s*\))')


def catch_all_mounts(catch_all):
    """Nest prefixes whose target router lives in a file that harvested a catch-all route.

    collect_port_routes does not fold .nest() prefixes, so a sub-router's `/{*path}`
    catch-all is harvested bare; this maps it back to the mount it is served under."""
    mounts = set()
    if not catch_all:
        return mounts
    stems = {os.path.splitext(os.path.basename(entry["file"]))[0] for entry in catch_all}
    for source_path in glob.glob(os.path.join(SERVER_SRC, "**/*.rs"), recursive=True):
        try:
            source = load_source(source_path)
        except OSError:
            continue
        if ".nest(" not in source:
            continue
        for prefix, target in _NEST_TARGET_RE.findall(source):
            for stem in stems:
                if re.search(r"\b%s\s*::\s*router\s*\(" % re.escape(stem), target):
                    mounts.add(prefix.rstrip("/") or "/")
    return mounts


def under_catch_all(path, mounts):
    for mount in sorted(mounts, key=len, reverse=True):
        if path == mount or path.startswith(mount.rstrip("/") + "/"):
            return mount
    return None


SPA_SHELL_MARKERS = ("<!doctype html", "<html")

REST_TODO_GROUPS = (
    ("/app/billing", "billing is a tracked todo cluster"),
    ("/app/charge", "billing is a tracked todo cluster"),
    ("/app/credits", "billing is a tracked todo cluster"),
    ("/mcp", "the MCP server surface is a tracked todo cluster"),
    ("/rest/ai/", "POST /rest/ai/generate-text answers the reference's permission denial from "
                  "routes/rest_app/ai_generate_text.rs; the generation handler is a tracked todo "
                  "cluster owned by the ai lane"),
    ("/rest/generate-text", "the AI generate-text surface is a tracked todo cluster"),
    ("/webhooks/google", "connected-account sync webhooks are a tracked todo cluster"),
    ("/webhooks/microsoft", "connected-account sync webhooks are a tracked todo cluster"),
    ("/webhooks/messaging", "messaging webhooks are a tracked todo cluster"),
    ("/webhooks/stripe", "billing is a tracked todo cluster"),
    ("/cloudflare", "custom hostname provisioning is a tracked todo cluster"),
    ("/rest/metadata/", "metadata writes ride the /metadata GraphQL plane until the REST metadata aliases are ported"),
    ("/rest/apiKeys", "api-key REST aliases for the GraphQL apiKey mutations"),
    ("/auth/", "REST credential endpoints; upstream authenticates over GraphQL mutations and its "
               "auth controllers declare only GET redirects plus SSO callbacks under /auth"),
    ("/rest/metadata", "sdk-client REST alias"),
    ("/open-api", "the OpenAPI document endpoints are a tracked todo cluster"),
    ("/oauth/", "the OAuth 2.0 authorization-server endpoints for installed apps"),
    ("/emailing", "the port exposes emailing unsubscribe under /rest/v1 instead of /emailing"),
)


def rest_group_note(path):
    for prefix, reason in REST_TODO_GROUPS:
        if path.startswith(prefix):
            return reason
    return None


def is_spa_shell(body):
    head = (body or "").lstrip().lower()
    return head.startswith(SPA_SHELL_MARKERS)


_PARAM_SEGMENT_RE = re.compile(r"(?<=/)(?::\w+|\{[^/}]*\}|\*)")


def normalize_route(path):
    return _PARAM_SEGMENT_RE.sub("{}", path)


_PORT_ROUTE_RE = re.compile(r'\.route\(\s*"([^"]+)"(?:\s*,\s*([a-z_]+(?:::[a-z_]+)?))?\s*\(')
_PORT_VERB_RE = re.compile(r"\b(get|post|put|patch|delete|head|options|trace)\s*\(")
_AXUM_METHODS = ("delete", "get", "head", "options", "patch", "post", "put", "trace")


def route_methods(region, combinator):
    methods = set(_PORT_VERB_RE.findall(region))
    verb = (combinator or "").split("::")[-1]
    if verb == "any":
        methods.update(_AXUM_METHODS)
    elif verb in _AXUM_METHODS:
        methods.add(verb)
    return sorted(methods)


ROUTE_SCAN_MISSES = []
CATCH_ALL_ROUTES = []
TEST_REGION_EXCLUDED = []

_ROUTE_ARG_RE = re.compile(r"\.route\(\s*([^,\n]*)")


def route_arg_forms(prod):
    """Name the argument each `.route(...)` call passes, so a scan miss explains its own cause.

    `_PORT_ROUTE_RE` only accepts a string literal, which makes `parsed: 0, sites: 6` meaningless on its
    own: `format!`-built and variable arguments are resolved by a different parser, and a bare count
    cannot distinguish that from a route the leg simply failed to see.
    """
    forms = {"literal": 0, "format": 0, "identifier": 0, "other": 0}
    for match in _ROUTE_ARG_RE.finditer(prod):
        arg = match.group(1).strip()
        if arg.startswith('"'):
            forms["literal"] += 1
        elif arg.startswith("format!(") or arg.startswith("&format!("):
            forms["format"] += 1
        elif re.fullmatch(r"&?[A-Za-z_][A-Za-z0-9_]*", arg):
            forms["identifier"] += 1
        else:
            forms["other"] += 1
    return forms

_CFG_TEST_MOD_RE = re.compile(
    r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]\s*(?:#\[[^\]]*\]\s*|//[^\n]*\n|\s)*\bmod\b")


def collect_port_routes():
    out = {}
    del CATCH_ALL_ROUTES[:]
    del TEST_REGION_EXCLUDED[:]
    del ROUTE_SCAN_MISSES[:]
    for source_path in sorted(glob.glob(os.path.join(SERVER_SRC, "**/*.rs"), recursive=True)):
        try:
            source = load_source(source_path)
        except OSError:
            continue
        if ".route(" not in source:
            continue
        short = rel(source_path)
        # The framing tests (json_framing/json_charset/json_etag/cors/server_signature) and the
        # provider_webhooks tests build private axum routers inside a #[cfg(test)] mod block; those
        # .route() strings are not application surface. Cut at the first cfg(test) MODULE. The
        # boundary must be a `mod`, not any #[cfg(test)]: rest.rs has a test-gated `use` at line 22
        # and the real #[cfg(test)] mod only at line 1844, so cutting on the first marker would
        # drop the production /rest/{*path} catch-all at line 77.
        test_at = _CFG_TEST_MOD_RE.search(source)
        prod = source[:test_at.start()] if test_at else source
        if test_at:
            tail = source[test_at.start():]
            test_sites = len(re.findall(r"\.route\(", tail))
            test_parsed = len(_PORT_ROUTE_RE.findall(tail))
            if test_sites or test_parsed:
                TEST_REGION_EXCLUDED.append(
                    {"file": short, "sites": test_sites, "parsed": test_parsed,
                     "markerLine": source[:test_at.start()].count("\n") + 1})
        sites = len(re.findall(r"\.route\(", prod))
        calls = [(match.group(1), match.group(2), match.start())
                 for match in _PORT_ROUTE_RE.finditer(prod)]
        if sites > len(calls):
            ROUTE_SCAN_MISSES.append({"file": short, "sites": sites, "parsed": len(calls),
                                      "argForms": route_arg_forms(prod)})
        for index, (path, combinator, start) in enumerate(calls):
            end = calls[index + 1][2] if index + 1 < len(calls) else start + 600
            methods = route_methods(prod[start:end], combinator)
            if not methods:
                continue
            is_catch_all = "*" in path
            key = normalize_route(path)
            entry = out.setdefault(key,
                                   {"line": "%s:%s" % (short,
                                                       prod[:start].count("\n") + 1),
                                    "methods": set(), "declared": path})
            entry["methods"].update(methods)
            if is_catch_all:
                entry["catch_all"] = True
                CATCH_ALL_ROUTES.append(
                    {"path": key, "declared": path, "file": short,
                     "line": "%s:%s" % (short, prod[:start].count("\n") + 1),
                     "methods": sorted(entry["methods"])})
    return out


UPSTREAM_SRC = os.environ.get(
    "UPSTREAM_SERVER_SRC",
    "/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-server/src",
)
_GLOBAL_PREFIX_RE = re.compile(r"setGlobalPrefix\(\s*['\"]([^'\"]+)['\"]")
_CONTROLLER_DEC_RE = re.compile(r"@Controller\(([^)]*)\)")
_HTTP_VERB_DEC_RE = re.compile(r"@(Get|Post|Put|Patch|Delete|All|Head)\(([^)]*)\)")
_EMPTY_ARG_VERB_DEC_RE = re.compile(
    r"@(Get|Post|Put|Patch|Delete|All|Head)\s*\(\s*(?:['\"]\s*['\"])?\s*\)")
_DECORATOR_STRING_RE = re.compile(r"`([^`]*)`|'([^']*)'|\"([^\"]*)\"")
_API_PATH_REF_RE = re.compile(r"\bApiPath\.(\w+)")
_LONE_API_PATH_REF_RE = re.compile(r"[`'\"]?(?:\$\{)?ApiPath\.\w+(?:\})?[`'\"]?")
REF_WILDCARD_MOUNTS = []
REF_ALIAS_MOUNTS = []
REF_SCAN_UNRESOLVED = []
_PATH_OPTION_RE = re.compile(r"\bpath\s*:\s*")
_OPTION_KEY_AFTER_RE = re.compile(r",\s*\w+\s*:")


def upstream_api_paths():
    """Every string enum member a reference route decorator can interpolate.

    `@Get(`${ApiPath.File}/${FileFolder.RecordExport}/:id`)` (engine/core-modules/file/controllers/
    file.controller.ts:195) names two enums. Reading only ApiPath.ts resolved the first half, so the
    caller's lone-reference fallback returned `file` and the collector filed `/file` as a route no
    handler declares - the phantom behind #253 - while dropping the real `/file/record-export/:id`.
    Keys are stored qualified (`FileFolder.RecordExport`) and bare (`RecordExport`); a bare name claimed
    by two files is withdrawn rather than guessed, except that ApiPath keeps the bare spelling every
    existing lookup uses."""
    packages = os.path.dirname(os.path.dirname(UPSTREAM_SRC))
    enum_dir = os.path.join(packages, "twenty-shared/src/types")
    api_path_file = os.path.join(enum_dir, "ApiPath.ts")
    files = ([api_path_file] if os.path.exists(api_path_file) else [])
    files.extend(sorted(path for path in glob.glob(os.path.join(enum_dir, "*.ts"))
                        if path != api_path_file))
    values = {}
    bare_owner = {}
    for source_path in files:
        enum_name = os.path.splitext(os.path.basename(source_path))[0]
        try:
            source = load_source(source_path)
        except OSError:
            continue
        for name, value in re.findall(r"""^\s*(\w+)\s*=\s*['"]([^'"]*)['"]""", source, re.M):
            values["%s.%s" % (enum_name, name)] = value
            if enum_name == "ApiPath":
                values[name] = value
                bare_owner[name] = "ApiPath"
            elif bare_owner.get(name) is None:
                values[name] = value
                bare_owner[name] = enum_name
            elif bare_owner[name] != "ApiPath":
                values.pop(name, None)
                bare_owner[name] = "ambiguous"
    return values


def resolve_template(text, api_paths):
    """Substitute each `${X.Y}` interpolation, preferring the qualified spelling.

    A dotted reference is looked up whole first so `FileFolder.RecordExport` cannot silently take another
    enum's bare `RecordExport`."""
    def substitute(match):
        ref = match.group(1).strip()
        return (api_paths.get(ref) or api_paths.get(ref.split(".")[-1], "\x00unresolved\x00"))
    return re.sub(r"\$\{([^}]+)\}", substitute, text)


def decorator_path_argument(args):
    text = (args or "").strip()
    match = _PATH_OPTION_RE.search(text)
    if not match:
        return text
    rest = text[match.end():]
    if rest.lstrip().startswith("["):
        depth = 0
        for index, char in enumerate(rest):
            if char == "[":
                depth += 1
            elif char == "]":
                depth -= 1
                if depth == 0:
                    return rest[:index + 1]
        return rest
    return _OPTION_KEY_AFTER_RE.split(rest, 1)[0]


def decorator_bases(args, api_paths, where=None):
    """The base paths a `@Controller(...)` declares. `@Controller(ApiPath.File)` and
    ``@Controller(`${ApiPath.File}`)`` are both used upstream, so a bare reference is a whole base; a
    multi-segment argument is not, and truncating it there is what invented paths for #253."""
    text = decorator_path_argument(args)
    if not text:
        return [""]
    bases = []
    for literal in _DECORATOR_STRING_RE.finditer(text):
        value = resolve_template(
            next(group for group in literal.groups() if group is not None), api_paths)
        if value and "\x00" not in value:
            bases.append(value.strip("/"))
    if bases:
        return bases
    if _LONE_API_PATH_REF_RE.fullmatch(text):
        for name in _API_PATH_REF_RE.findall(text):
            value = api_paths.get(name)
            if value:
                bases.append(value.strip("/"))
        return bases
    if "ApiPath." in text and "\x00" in resolve_template(text, api_paths):
        REF_SCAN_UNRESOLVED.append({"file": where or "", "kind": "controller-base",
                                    "argument": text[:120]})
    return bases


def decorator_paths(args, api_paths, where=None):
    """Every path a verb decorator registers. NestJS accepts `@Post([a, b])`, and upstream uses it for
    alias endpoints (engine/core-modules/cloudflare/controllers/dns-cloudflare.controller.ts:24-27
    registers `${ApiPath.Cloudflare}/custom-hostname-webhooks` AND `${ApiPath.Webhooks}/cloudflare`),
    so reading only the first literal made the reference look like it lacked an endpoint it actually
    serves and turned a reference-side scan miss into a port `route-extra` row.

    The bare-reference fallback runs only for an argument that IS a lone `${ApiPath.X}`: applying it to a
    multi-segment template handed back the first constant alone, which is how `/file` was invented for
    #253. A template that still cannot be resolved is recorded in REF_SCAN_UNRESOLVED and contributes no
    path, so an unresolvable decorator reads as a stated scan miss rather than a shorter route."""
    args = decorator_path_argument(args)
    text = (args or "").strip()
    if not text:
        return [""]
    paths = []
    for literal in _DECORATOR_STRING_RE.finditer(text):
        value = resolve_template(next(g for g in literal.groups() if g is not None), api_paths)
        if value and "\x00" not in value:
            paths.append(value.strip("/"))
    if paths:
        return paths
    if _LONE_API_PATH_REF_RE.fullmatch(text):
        for name in _API_PATH_REF_RE.findall(text):
            value = api_paths.get(name)
            if value:
                paths.append(value.strip("/"))
        return paths
    if "ApiPath." in text and "\x00" in resolve_template(text, api_paths):
        REF_SCAN_UNRESOLVED.append({"file": where or "", "kind": "verb-path",
                                    "argument": text[:120]})
    return paths


def decorator_path(args, api_paths):
    args = decorator_path_argument(args)
    literal = _DECORATOR_STRING_RE.search(args or "")
    if not literal:
        if (args or "").strip():
            refs = [api_paths.get(name) for name in _API_PATH_REF_RE.findall(args)]
            refs = [ref for ref in refs if ref]
            return refs[0].strip("/") if refs else None
        return ""
    value = next(group for group in literal.groups() if group is not None)
    return resolve_template(value, api_paths)


def collect_reference_routes():
    out = {}
    REF_WILDCARD_MOUNTS.clear()
    REF_ALIAS_MOUNTS.clear()
    REF_SCAN_UNRESOLVED.clear()
    if not os.path.isdir(UPSTREAM_SRC):
        return out
    api_paths = upstream_api_paths()
    prefix = ""
    for candidate in (os.path.join(UPSTREAM_SRC, "engine/core-modules/app.module.ts"),
                      os.path.join(UPSTREAM_SRC, "main.ts")):
        if os.path.exists(candidate):
            match = _GLOBAL_PREFIX_RE.search(load_source(candidate))
            if match:
                prefix = "/" + match.group(1).strip("/")
    for source_path in sorted(
        glob.glob(os.path.join(UPSTREAM_SRC, "**/*.controller.ts"), recursive=True)
    ):
        try:
            source = load_source(source_path)
        except OSError:
            continue
        controller = _CONTROLLER_DEC_RE.search(source)
        if not controller:
            continue
        short = os.path.relpath(source_path, os.path.dirname(UPSTREAM_SRC))
        bases = decorator_bases(controller.group(1), api_paths, where=short)
        if not bases:
            continue
        for verb, args in _HTTP_VERB_DEC_RE.findall(source):
            subs = decorator_paths(args, api_paths, where=short)
            if not subs:
                continue
            for sub in subs:
                alias = len(subs) > 1 and sub != subs[0]
                for base in bases or [""]:
                    raw = "/" + "/".join(
                        part for part in (prefix.strip("/"), base, sub.strip("/")) if part)
                    raw = re.sub(r"/+", "/", raw)
                    if raw in ("/", ""):
                        continue
                    if "*" in raw:
                        # A wildcard mount is not a named endpoint: keep it out of the paired diff but
                        # record it so the artifact states what the route counts cannot see.
                        REF_WILDCARD_MOUNTS.append(
                            {"path": normalize_route(raw), "declared": raw,
                             "method": verb.lower(), "file": short})
                        continue
                    path = normalize_route(raw)
                    if alias:
                        REF_ALIAS_MOUNTS.append(
                            {"path": path, "declared": raw, "method": verb.lower(), "file": short})
                    entry = out.setdefault(path, {"file": short, "methods": set(),
                                                  "templated": "{}" in path,
                                                  "declared": raw})
                    entry["methods"].add(verb.lower())
    return out


# The scan-miss row points at the collector itself, so the anchor is read from the function rather than
# typed as a line number that rots the next time the file changes.
REF_SCAN_ANCHOR = "rust/tools/api-surface-diff.py:%d" % collect_reference_routes.__code__.co_firstlineno


def rest_summary(port_routes, ref_routes, probed, served_outside_controllers,
                 paired_templated):
    return {"portDeclared": len(port_routes), "referenceDeclared": len(ref_routes),
            "portTemplated": sum(1 for k in port_routes if "{}" in k),
            "referenceTemplated": sum(1 for e in ref_routes.values() if e.get("templated")),
            "pairedTemplated": sorted(paired_templated),
            "probed": probed,
            "unparsedRouteCalls": sorted(ROUTE_SCAN_MISSES, key=lambda e: e["file"]),
            "referenceScanAnchor": REF_SCAN_ANCHOR,
            "referenceServesOutsideControllers": sorted(entry["path"] for entry in served_outside_controllers),
            "referencePrefixes": sorted({p.split("/")[1] for p in ref_routes if "/" in p[1:]})[:12]}



if __name__ == "__main__":
    sys.exit(main())
