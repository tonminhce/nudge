#!/usr/bin/env python3
"""Compute the core-plane morph-`target` publication set difference.

For every object type that carries a MORPH_RELATION (`target`) head plus its
Connection, introspect BOTH the live reference and the running port on core
/graphql, then list exactly which `target*` / `count*Target*` /
`percentage*Target*` field names each side publishes. The (port - reference)
difference is the work list for the morph-publication lane; the
(reference - port) difference is the custom-object noise (targetProbe*).

Read-only. No mutation is ever sent to either side. Reference traffic uses the
Host header pinned to the workspace subdomain so .localhost resolves.
"""

import json
import os
import sys
import urllib.request
from datetime import datetime, timezone

REF_ORIGIN = os.environ.get("REF_ORIGIN", "http://127.0.0.1:3001")
REF_HOST = os.environ.get("REF_HOST", "ws-17jjf9u2w16ju9hkk0noxopgi.localhost")
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3000")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")
LABEL = sys.argv[1] if len(sys.argv) > 1 else "before"
OUT = os.path.join(
    os.path.dirname(os.path.abspath(__file__)),
    "morph-publication-%s-2026-12-03.json" % LABEL,
)

JOIN_TYPES = [
    "NoteTarget",
    "TaskTarget",
    "Attachment",
    "TimelineActivity",
    "MessageThreadTarget",
    "CalendarEventTarget",
    "AgentChatThreadTarget",
]

FRAGMENT = 'fragment T on __Type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }'


def label(node):
    if not node:
        return "?"
    kind = node.get("kind")
    inner = node.get("ofType")
    if kind == "NON_NULL":
        return label(inner) + "!"
    if kind == "LIST":
        return "[" + label(inner) + "]"
    return node.get("name") or "?"


def post(url, token, host, query):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(url, data=body, method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Authorization", "Bearer " + token)
    if host:
        req.add_header("Host", host)
    try:
        with urllib.request.urlopen(req, timeout=40) as res:
            return {"status": res.status, "body": json.loads(res.read().decode("utf-8", "replace"))}
    except urllib.error.HTTPError as exc:
        raw = exc.read().decode("utf-8", "replace")
        try:
            parsed = json.loads(raw)
        except ValueError:
            parsed = raw
        return {"status": exc.code, "body": parsed}


def fields_of(base, token, host, name):
    q = FRAGMENT + ('query { __type(name: "%s") { name kind fields { name type { ...T } } } }' % name)
    res = post(base + "/graphql", token, host, q)
    t = (res.get("body") or {}).get("data", {}).get("__type")
    if not t:
        return None, res
    return {f["name"]: label(f["type"]) for f in t.get("fields", [])}, res


def morphish(names):
    return sorted(n for n in names if n.startswith("target") or
                  (n[:1].isupper() is False and any(
                      n.startswith(p) and "Target" in n
                      for p in ("count", "percentage"))))


def main():
    ref_token = json.load(open(REF_TOKEN_FILE))
    ref_token = ref_token.get("accessToken") or ref_token.get("token")
    port_token = json.load(open(PORT_TOKEN_FILE))
    port_token = port_token.get("accessToken") or port_token.get("token")

    per_type = {}
    for name in (
        JOIN_TYPES
        + [t + "Connection" for t in JOIN_TYPES]
        + [t + "GroupByConnection" for t in JOIN_TYPES]
    ):
        ref_fields, _ = fields_of(REF_ORIGIN, ref_token, REF_HOST, name)
        port_fields, _ = fields_of(PORT_ORIGIN, port_token, None, name)
        ref_morph = morphish(ref_fields or {})
        port_morph = morphish(port_fields or {})
        per_type[name] = {
            "reference": ref_morph,
            "port": port_morph,
            "port_only": sorted(set(port_morph) - set(ref_morph)),
            "reference_only": sorted(set(ref_morph) - set(port_morph)),
            "types": {
                n: {"reference": (ref_fields or {}).get(n), "port": (port_fields or {}).get(n)}
                for n in sorted(set(ref_morph) | set(port_morph))
            },
        }

    port_only_total = sum(len(v["port_only"]) for v in per_type.values())
    summary = {
        "joinTypes": JOIN_TYPES,
        "portOnlyFieldNames": {k: v["port_only"] for k, v in per_type.items() if v["port_only"]},
        "referenceOnlyFieldNames": {k: v["reference_only"] for k, v in per_type.items() if v["reference_only"]},
        "portOnlyTotal": port_only_total,
    }
    artifact = {
        "capturedAt": datetime.now(timezone.utc).isoformat(),
        "reference": REF_ORIGIN,
        "referenceHost": REF_HOST,
        "port": PORT_ORIGIN,
        "readOnly": True,
        "perType": per_type,
        "summary": summary,
    }
    with open(OUT, "w") as fh:
        json.dump(artifact, fh, indent=2, ensure_ascii=False)
    print("wrote", os.path.normpath(OUT))
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
