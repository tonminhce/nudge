#!/usr/bin/env python3
"""Capture the two halves the api-surface-diff DTO columns consume.

Reads the reference /metadata plane by authenticated introspection only (no mutation, no DDL)
and the port's /metadata half from its own Rust registries via the differ's parser, so both files
carry exactly the shape `compute_coverage` walks. Refuses to write an artifact when the reference
answers an error frame: the plane returns HTTP 200 with `errors` for a dead token, so the payload
is the proof, not the status code.

    python3 rust/tools/dto-field-parity-capture.py --side reference
    python3 rust/tools/dto-field-parity-capture.py --side port
    PORT_ORIGIN=http://127.0.0.1:3077 python3 rust/tools/dto-field-parity-capture.py --side port-live
"""

import importlib.util
import json
import os
import sys
import time
from collections import OrderedDict

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("REPO_ROOT") or os.path.abspath(os.path.join(HERE, "..", ".."))
os.environ.setdefault("REPO_ROOT", REPO)
OUT_DIR = os.environ.get("OUT_DIR", os.path.join(REPO, "rust/parity/dto-field-parity"))
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
RUN_DATE = os.environ.get("RUN_DATE", time.strftime("%Y-%m-%d"))
REF_METADATA = os.environ.get("REF_METADATA", "")
CAPTURE_HOST = os.environ.get("CAPTURE_HOST", "")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3077")
PORT_METADATA = os.environ.get("PORT_METADATA", "")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-dto-field-parity.json")
BIN_PROVENANCE = os.environ.get("BIN_PROVENANCE", "unrecorded")


def differ():
    path = os.path.join(REPO, "rust/tools/api-surface-diff.py")
    spec = importlib.util.spec_from_file_location("api_surface_diff", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def json_default(obj):
    if isinstance(obj, (set, frozenset)):
        return sorted(obj)
    raise TypeError(type(obj).__name__)


def capture_reference(mod):
    creds = json.load(open(REF_TOKEN_FILE, encoding="utf-8"))
    url = REF_METADATA or (mod.loopback(creds["origin"])[0] + "/metadata")
    host = mod.loopback(creds["origin"])[1]
    surface = mod.fetch_live_surface("reference/metadata", url, creds["token"], host)
    object_with_fields = sum(1 for t in surface["types"].values()
                             if t["kind"] in ("OBJECT", "INTERFACE") and t["fields"])
    payload = {
        "side": "reference",
        "plane": "metadata",
        "url": url,
        "host": host,
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "tokenExp": _exp(creds["token"]),
        "metaExcluded": surface["metaExcluded"],
        "kindCensus": _kinds(surface["types"]),
        "roots": surface["roots"],
        "types": surface["types"],
    }
    if object_with_fields == 0:
        raise SystemExit("reference leg answered no object fields; refusing to write a hollow "
                         "artifact (kind census %s)" % _kinds(surface["types"]))
    return payload


def _exp(token):
    import base64
    try:
        part = token.split(".")[1]
        part += "=" * (-len(part) % 4)
        return json.loads(base64.b64decode(part)).get("exp")
    except Exception:
        return None


def _kinds(types):
    out = {}
    for t in types.values():
        out[t["kind"]] = out.get(t["kind"], 0) + 1
    return dict(sorted(out.items()))


def capture_port(mod):
    parsed = mod.parse_port_metadata()
    payload = {
        "side": "port",
        "plane": "metadata",
        "source": mod.SELECTION_RS,
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "metaExcluded": parsed["metaExcluded"],
        "ops": parsed["ops"],
        "typeRegistry": parsed["typeRegistry"],
        "registryLines": {k: list(v) for k, v in parsed["registryLines"].items()},
        "rootTypeLines": {k: list(v) for k, v in parsed["rootTypeLines"].items()},
        "enumValues": parsed["enumValues"],
        "inputTypes": parsed["inputTypes"],
        "unionRegistry": parsed["unionRegistry"],
        "objectFieldTypes": parsed["objectFieldTypes"],
    }
    return payload


TYPE_ONE = (
    'query($n:String!){ __type(name:$n){ name kind '
    'fields(includeDeprecated: true){ name isDeprecated deprecationReason %s '
    'args(includeDeprecated: true){ name defaultValue isDeprecated deprecationReason %s } } '
    'inputFields(includeDeprecated: true){ name defaultValue isDeprecated deprecationReason %s } '
    'enumValues(includeDeprecated: true){ name isDeprecated deprecationReason } '
    'possibleTypes{ name } } }'
)


def capture_port_live(mod):
    """Introspect the running port's /metadata plane one type at a time.

    The differ parses the port half from Rust source registries because the plane's
    `__schema { types { fields } }` answers type NAMES with empty field lists at every selection
    depth while `__type(name:)` on the same type returns the real list, so a bulk capture of the
    port is hollow and a per-type walk is the only behavioural source of truth for /metadata.
    """
    token = json.load(open(PORT_TOKEN_FILE, encoding="utf-8"))["token"]
    url = PORT_METADATA or (PORT_ORIGIN.rstrip("/") + "/metadata")
    query = TYPE_ONE % (mod.type_chain(3), mod.type_chain(3), mod.type_chain(3))
    names = live_type_names(mod, url, token)
    type_map = OrderedDict()
    hollow = []
    for name in names:
        if mod.is_meta(name):
            continue
        entry = live_type(mod, url, token, query, name)
        if entry is None:
            hollow.append(name)
            continue
        type_map[name] = entry
    roots = live_roots(mod, url, token, type_map)
    object_with_fields = sum(1 for t in type_map.values()
                             if t["kind"] in ("OBJECT", "INTERFACE") and t["fields"])
    payload = {
        "side": "port-live",
        "plane": "metadata",
        "url": url,
        "binary": BIN_PROVENANCE,
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "tokenExp": _exp(token),
        "workspaceId": json.load(open(PORT_TOKEN_FILE, encoding="utf-8")).get("workspaceId"),
        "metaExcluded": {"types": 0, "fields": 0, "inputFields": 0, "rootFields": 0,
                         "rootArgs": 0},
        "kindCensus": _kinds(type_map),
        "bulkSchemaHollowTypes": len(hollow),
        "roots": roots,
        "types": type_map,
    }
    if object_with_fields == 0:
        raise SystemExit("port live leg answered no object fields; refusing to write a hollow "
                         "artifact (kind census %s)" % _kinds(type_map))
    return payload


def live_type_names(mod, url, token):
    status, body = mod.post(url, token, None,
                            "{ __schema { types { name kind } } }")
    nodes = (((body.get("data") or {}).get("__schema") or {}).get("types"))
    if not nodes:
        raise SystemExit("port live leg: __schema types failed http %s: %s"
                         % (status, json.dumps(body.get("errors"))[:200]))
    return [n["name"] for n in nodes if n.get("name")]


def live_type(mod, url, token, query, name):
    status, body = mod.post(url, token, None, query, {"n": name})
    node = (body.get("data") or {}).get("__type")
    if node:
        return normalize(mod, node)
    if not body.get("data"):
        raise SystemExit("port live leg: __type(%s) errored http %s: %s"
                         % (name, status, json.dumps(body.get("errors"))[:200]))
    return None


def normalize(mod, node):
    """Fold one raw `__type` node into the shape `compute_coverage` walks.

    Mirrors fetch_live_surface's per-type branch so the live port half is directly comparable to
    the reference half, including the `!` and `[]` wrappers the source registries cannot express.
    """
    fields = OrderedDict()
    for field in node.get("fields") or []:
        if mod.is_meta(field["name"]):
            continue
        fields[field["name"]] = {
            "type": mod.type_text(field.get("type")),
            "namedType": mod.unwrap(field.get("type")).get("name"),
            "args": mod.strip_meta(mod.args_from_introspection(field)),
        }
    inputs = OrderedDict()
    for field in node.get("inputFields") or []:
        if mod.is_meta(field["name"]):
            continue
        inputs[field["name"]] = {
            "type": mod.type_text(field.get("type")),
            "namedType": mod.unwrap(field.get("type")).get("name"),
            "default": field.get("defaultValue"),
        }
    return {
        "kind": node.get("kind"),
        "fields": fields,
        "inputFields": inputs,
        "enumValues": [v["name"] for v in node.get("enumValues") or []],
        "possibleTypes": [v["name"] for v in node.get("possibleTypes") or []],
    }


def live_roots(mod, url, token, type_map):
    roots = OrderedDict()
    for kind in ("Query", "Mutation", "Subscription"):
        if type_map.get(kind, {}).get("kind") != "OBJECT":
            continue
        entries = OrderedDict()
        for fname, meta in type_map[kind]["fields"].items():
            entries[fname] = {"returnType": meta.get("type"),
                              "returnNamedType": meta.get("namedType"),
                              "args": meta.get("args") or {}}
        roots[kind] = entries
    return roots


def main():
    side = "reference"
    if "--side" in sys.argv:
        side = sys.argv[sys.argv.index("--side") + 1]
    mod = differ()
    os.makedirs(OUT_DIR, exist_ok=True)
    fn = {"reference": capture_reference, "port": capture_port,
          "port-live": capture_port_live}[side]
    payload = fn(mod)
    name = os.path.join(OUT_DIR, "dto-%s-metadata-%s.json" % (side, RUN_DATE))
    with open(name, "w", encoding="utf-8") as handle:
        json.dump(payload, handle, default=json_default, sort_keys=False)
    print("wrote %s (%d B)" % (os.path.relpath(name, REPO), os.path.getsize(name)))
    for key in ("kindCensus", "capturedAt", "tokenExp", "metaExcluded"):
        if key in payload:
            print("  %s = %s" % (key, json.dumps(payload[key], default=json_default)[:160]))
    if side == "port":
        reg = payload["typeRegistry"]
        empty = [n for n, e in reg.items() if not e["fields"]]
        print("  registryTypes = %d, empty-field entries = %d, ops = %d" % (
            len(reg), len(empty), len(payload["ops"])))


if __name__ == "__main__":
    main()
