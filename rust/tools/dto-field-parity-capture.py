#!/usr/bin/env python3
"""Capture the two halves the api-surface-diff DTO columns consume.

Reads the reference /metadata plane by authenticated introspection only (no mutation, no DDL)
and the port's /metadata half from its own Rust registries via the differ's parser, so both files
carry exactly the shape `compute_coverage` walks. Refuses to write an artifact when the reference
answers an error frame: the plane returns HTTP 200 with `errors` for a dead token, so the payload
is the proof, not the status code.

    python3 rust/tools/dto-field-parity-capture.py --side reference
    python3 rust/tools/dto-field-parity-capture.py --side port
"""

import importlib.util
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("REPO_ROOT") or os.path.abspath(os.path.join(HERE, "..", ".."))
os.environ.setdefault("REPO_ROOT", REPO)
OUT_DIR = os.environ.get("OUT_DIR", os.path.join(REPO, "rust/parity/dto-field-parity"))
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
RUN_DATE = os.environ.get("RUN_DATE", time.strftime("%Y-%m-%d"))
REF_METADATA = os.environ.get("REF_METADATA", "")
CAPTURE_HOST = os.environ.get("CAPTURE_HOST", "")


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


def main():
    side = "reference"
    if "--side" in sys.argv:
        side = sys.argv[sys.argv.index("--side") + 1]
    mod = differ()
    os.makedirs(OUT_DIR, exist_ok=True)
    fn = capture_reference if side == "reference" else capture_port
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
