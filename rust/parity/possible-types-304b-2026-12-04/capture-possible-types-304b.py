#!/usr/bin/env python3
"""Two-sided `__Type.possibleTypes` capture for the three unions the port declares (#304b).

Every document sent is a query; the reference database is never written. The stored access token is
read from a token file, used in a header, and never printed or written into the artifact.

  python3 capture-possible-types-304b.py <ref-token-file> <port-token-file|-> <out-json>

The port side runs against the lane server; the port registry list is parsed straight out of
`metadata/api/selection.rs` so the comparison does not depend on any test fixture.
"""

import json
import re
import sys
import time
import urllib.error
import urllib.request
from collections import Counter
from urllib.parse import urlparse

REF_BASE = "http://127.0.0.1:3001"
PORT_BASE = "http://127.0.0.1:3091"
WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/core-introspection"
SELECTION = WT + "/rust/crates/server/src/metadata/api/selection.rs"
UNIONS = ["WidgetConfiguration", "PageLayoutWidgetPosition", "CommandMenuItemPayload"]
NON_UNIONS = ["Person", "PageInfo", "BarChartConfiguration"]
CENSUS = "query{ __schema{ types{ kind name } } }"
TYPE_QUERY = 'query{ __type(name: "%s") { kind name possibleTypes { kind name } } }'


def ask(base, token, host, plane, query):
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    if host:
        headers["Host"] = host
    request = urllib.request.Request(base + plane, data=json.dumps({"query": query}).encode(),
                                     headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode()
        try:
            return error.code, json.loads(raw)
        except Exception:  # noqa: BLE001
            return error.code, {"raw": raw[:200]}
    except Exception as error:  # noqa: BLE001
        return None, {"err": repr(error)[:160]}


def port_registry():
    source = open(SELECTION, encoding="utf-8").read()
    start = source.index("const UNION_REGISTRY")
    block = source[start:start + source[start:].index("\n];")]
    entries = re.findall(r'^    \(\n        "([A-Za-z]+)",\n        &\[(.*?)^        \],\n    \),',
                         block, re.S | re.M)
    return {name: re.findall(r'\(\s*\n?\s*"([A-Za-z]+)",', body) for name, body in entries}


def side(base, token, host, registry):
    out = {}
    for plane in ("/metadata", "/graphql"):
        status, payload = ask(base, token, host, plane, CENSUS)
        types = ((payload.get("data") or {}).get("__schema") or {}).get("types") or []
        kinds = dict(Counter(t.get("kind") for t in types))
        entry = {
            "httpStatus": status,
            "typeCount": len(types),
            "kindCensus": kinds,
            "unionNames": sorted(t.get("name") for t in types if t.get("kind") == "UNION"),
            "schemaErrors": [e.get("message") for e in (payload.get("errors") or [])][:1],
            "unions": {},
            "nonUnions": {},
        }
        for name in UNIONS + NON_UNIONS:
            status, payload = ask(base, token, host, plane, TYPE_QUERY % name)
            answer = (payload.get("data") or {}).get("__type")
            members = (answer or {}).get("possibleTypes")
            row = {
                "httpStatus": status,
                "typeAnswered": answer is not None,
                "kind": (answer or {}).get("kind"),
                "possibleTypesIsNull": members is None,
                "possibleTypeNames": [m.get("name") for m in (members or [])],
                "possibleTypeKeys": sorted({k for m in (members or []) for k in m}),
                "errors": [e.get("message") for e in (payload.get("errors") or [])][:1],
            }
            (entry["unions"] if name in UNIONS else entry["nonUnions"])[name] = row
        out[plane] = entry
    return out


def compare(reference_side, registry):
    rows = {}
    reference = reference_side["/metadata"]["unions"]
    for name, members in sorted(registry.items()):
        ref = (reference.get(name) or {}).get("possibleTypeNames") or []
        rows[name] = {
            "portRegistryCount": len(members),
            "referenceCount": len(ref),
            "setEqual": sorted(members) == sorted(ref),
            "orderEqual": members == ref,
            "portOnly": [m for m in members if m not in ref],
            "referenceOnly": [m for m in ref if m not in members],
            "referenceOrder": ref,
            "portOrder": members,
        }
    return rows


def main():
    ref_file = sys.argv[1]
    port_file = sys.argv[2] if len(sys.argv) > 2 else "-"
    out_path = sys.argv[3]
    stored = json.load(open(ref_file))
    ref_token = stored.get("token") or stored.get("accessToken")
    ref_host = urlparse(stored.get("origin", "")).netloc or None
    registry = port_registry()
    artifact = {
        "measuredAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "referenceBase": REF_BASE,
        "portBase": PORT_BASE,
        "refTokenUsed": bool(ref_token),
        "portUnionRegistry": {name: members for name, members in sorted(registry.items())},
        "portUnionRegistryTotals": {"unions": len(registry),
                                    "members": sum(len(v) for v in registry.values())},
        "sides": {},
    }
    artifact["sides"]["reference"] = side(REF_BASE, ref_token, ref_host, registry)
    if port_file != "-":
        port_token = json.load(open(port_file)).get("token")
        artifact["sides"]["port"] = side(PORT_BASE, port_token, None, registry)
    artifact["comparison"] = {
        "referenceUnionCensus": {
            plane: artifact["sides"]["reference"][plane]["kindCensus"].get("UNION", 0)
            for plane in ("/metadata", "/graphql")
        },
        "registryVsReferenceMetadata": compare(artifact["sides"]["reference"], registry),
    }
    body = json.dumps(artifact, indent=1, sort_keys=True)
    if re.search(r"eyJ[A-Za-z0-9_-]{20,}", body):
        print("TOKEN_SHAPED_STRING_REFUSED=1")
        return 7
    open(out_path, "w").write(body + "\n")
    ref_meta = artifact["sides"]["reference"]["/metadata"]
    ref_core = artifact["sides"]["reference"]["/graphql"]
    print("PAIR_RC=0 ref_meta_types=%d ref_meta_unions=%d ref_core_types=%d ref_core_unions=%d" % (
        ref_meta["typeCount"], ref_meta["kindCensus"].get("UNION", 0),
        ref_core["typeCount"], ref_core["kindCensus"].get("UNION", 0)))
    for name, row in sorted(artifact["comparison"]["registryVsReferenceMetadata"].items()):
        print("  %-26s port=%d ref=%d setEqual=%s orderEqual=%s portOnly=%s refOnly=%s" % (
            name, row["portRegistryCount"], row["referenceCount"], row["setEqual"],
            row["orderEqual"], row["portOnly"], row["referenceOnly"]))
    for plane, entry in sorted(artifact["sides"]["reference"].items()):
        for name, row in sorted(entry["nonUnions"].items()):
            print("  REF %-9s non-union %-22s answered=%s possibleTypesIsNull=%s" % (
                plane, name, row["typeAnswered"], row["possibleTypesIsNull"]))
    return 0


sys.exit(main())
