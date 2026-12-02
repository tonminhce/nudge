#!/usr/bin/env python3
"""Read-only capture of the core /graphql root-argument surface on both sides.

Imports the differ's own introspection helper so the shapes come from the same
reader the ledger uses. Writes a JSON artifact with the reference and port root
signatures plus the input-object shapes the reference declares for the
agent/messaging families.

    REF_TOKEN_FILE=/tmp/ref-token-creds.json PORT_TOKEN_FILE=/tmp/acs-port-token.json \
      python3 rust/tools/agent-core-surface-capture.py [out.json]
"""

import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__))))

import importlib.util

spec = importlib.util.spec_from_file_location(
    "diff", os.path.join(os.path.dirname(os.path.abspath(__file__)), "api-surface-diff.py")
)
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)

REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/acs-port-token.json")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3000")


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/agent-core-surface.json"
    ref_token = json.load(open(REF_TOKEN_FILE))
    port_token = json.load(open(PORT_TOKEN_FILE))
    base, host = diff.loopback(ref_token["origin"])

    ref = diff.fetch_live_surface("reference/core", base + "/graphql", ref_token["token"], host)
    port = diff.fetch_live_surface("port/core", PORT_ORIGIN + "/graphql", port_token["token"], None)

    record = {"reference": {}, "port": {}, "refInputTypes": {}}
    for kind in ("Query", "Mutation"):
        for op, meta in sorted(ref["roots"].get(kind, {}).items()):
            record["reference"]["%s.%s" % (kind, op)] = {
                "returnType": meta.get("returnType"),
                "args": {a: s["type"] for a, s in meta["args"].items()},
            }
        for op, meta in sorted(port["roots"].get(kind, {}).items()):
            record["port"]["%s.%s" % (kind, op)] = {
                "returnType": meta.get("returnType"),
                "args": {a: s["type"] for a, s in meta["args"].items()},
            }

    for tname, tmeta in sorted(ref["types"].items()):
        if tmeta["kind"] != "INPUT_OBJECT":
            continue
        record["refInputTypes"][tname] = {
            f: v["type"] for f, v in sorted(tmeta["inputFields"].items())
        }

    json.dump(record, open(out, "w"), indent=1, sort_keys=True)
    print("reference roots: Query %d Mutation %d" % (
        len(ref["roots"].get("Query", {})), len(ref["roots"].get("Mutation", {}))))
    print("port roots:      Query %d Mutation %d" % (
        len(port["roots"].get("Query", {})), len(port["roots"].get("Mutation", {}))))
    print("reference input types: %d" % len(record["refInputTypes"]))
    print("wrote", out)


if __name__ == "__main__":
    main()
