#!/usr/bin/env python3
"""Re-measure CC-19..CC-22 + CC-23 on the freshly booted port.

Reads:
  /tmp/cc-hk/port-token.json                 {origin, token} — minted by boot-and-login.sh
  /tmp/cc-hk/ref-typenames-fresh.txt         fresh reference aggregate type-name list
  /tmp/cc-hk/ref-mcp-shape.json              McpServerTool ref field list (not in saved file)
  /tmp/ref-token-creds.json                  {origin, token} — reference token (19:41Z expiry)
  rust/parity/metadata-missing-types/ref-type-shapes.json   saved ref field shapes (11 types)
  rust/parity/coverage-census-2026-12-05/backend/cc-port-typenames.txt  pre-fold port list

Emits /tmp/cc-hk/re-measure-2026-12-06.json.
"""
import json
import subprocess
import sys
import time
from pathlib import Path

TWELVE = [
    "Webhook", "ObjectRecordEvent", "ObjectRecordEventProperties",
    "ObjectRecordEventWithQueryIds", "MetadataEvent", "EventLogPageInfo",
    "EnqueuedJob", "PermissionFlag", "MarketplaceAppRoleObjectPermission",
    "MarketplaceAppRoleFieldPermission", "UpsertRowLevelPermissionRulesResult",
    "McpServerTool",
]
PORT = "http://127.0.0.1:3079"
REF_SHAPES = Path("/Users/tonminh-mac/Documents/GitHub/nudge/rust/parity/metadata-missing-types/ref-type-shapes.json")
OUT = Path("/tmp/cc-hk/re-measure-2026-12-06.json")


def gql(url, host, token, query):
    args = ["curl", "-sS", "-X", "POST", url, "-H", "content-type: application/json"]
    if token:
        args += ["-H", f"authorization: Bearer {token}"]
    if host:
        args += ["-H", f"host: {host}"]
    args += ["--data", json.dumps({"query": query})]
    p = subprocess.run(args, capture_output=True, text=True)
    if p.returncode:
        return {"_tr": p.stderr}
    try:
        return json.loads(p.stdout)
    except json.JSONDecodeError:
        return {"_parse": p.stdout[:400]}


def parse_host(o):
    return o.split("://", 1)[1] if "://" in o else o


def type_shape(url, host, token, name):
    q = ('{__type(name:"%s"){name kind fields(includeDeprecated:true){name '
         'type{kind name ofType{kind name ofType{kind name}}} }}}') % name
    body = gql(url, host, token, q)
    if "errors" in body:
        return {"_present": False, "_errors": body["errors"]}
    t = (body.get("data") or {}).get("__type")
    if t is None:
        return {"_present": False, "_raw": body}
    fields = t.get("fields") or []
    fnames = [f["name"] for f in fields]
    return {"_present": True, "kind": t.get("kind"), "fields": fnames,
            "n_fields": len(fnames)}


def main():
    port_tok = json.load(open("/tmp/cc-hk/port-token.json"))
    pt = port_tok["token"]
    ref_tok = json.load(open("/tmp/ref-token-creds.json"))
    rh = parse_host(ref_tok["origin"])
    rt = ref_tok["token"]

    saved = json.load(open(REF_SHAPES))["types"]
    saved["McpServerTool"] = json.load(open("/tmp/cc-hk/ref-mcp-shape.json"))

    # Fresh port aggregate type names
    r = gql(f"{PORT}/metadata", None, pt, "{__schema{types{name}}}")
    if (r.get("data") or {}).get("__schema"):
        port_names = sorted({t["name"] for t in r["data"]["__schema"]["types"]})
    else:
        print(f"PORT_AGGREGATE_FAILED: {json.dumps(r)[:400]}", file=sys.stderr)
        sys.exit(2)

    ref_names = [l.strip() for l in open("/tmp/cc-hk/ref-typenames-fresh.txt") if l.strip()]

    per = {}
    for name in TWELVE:
        ref_shape = saved.get(name, {})
        ref_fields = [f["name"] for f in (ref_shape.get("fields") or [])]
        port = type_shape(f"{PORT}/metadata", None, pt, name)
        port_fields = port.get("fields", []) if port.get("_present") else []
        if not port.get("_present"):
            verdict = "PORT_ABSENT"
        elif set(port_fields) != set(ref_fields):
            verdict = "PORT_FIELD_DIFF"
        elif port_fields != ref_fields:
            verdict = "PORT_ORDER_DIFF"
        else:
            verdict = "PORT_MATCHES"
        per[name] = {
            "ref_n_fields": len(ref_fields), "ref_fields": ref_fields,
            "port": port, "port_n_fields": len(port_fields), "verdict": verdict,
        }
        print(f"{name:44s} ref={len(ref_fields):3d} port={len(port_fields):3d} {verdict}")

    pset = set(port_names); rset = set(ref_names)
    summary = {
        "port_name_count_fresh": len(pset),
        "ref_name_count_fresh": len(rset),
        "ref_only_fresh": len(rset - pset),
        "port_only_fresh": len(pset - rset),
        "port_only_names_sample": sorted(pset - rset)[:20],
        "closed_of_twelve": [n for n in TWELVE if n in pset],
        "still_absent_of_twelve": [n for n in TWELVE if n not in pset],
        "pre_fold_port_count": 603, "pre_fold_ref_only": 129,
    }
    OUT.write_text(json.dumps({"ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                                "per_type": per, "summary": summary}, indent=2))
    print(f"WROTE={OUT}")
    print(f"SUMMARY: port {summary['port_name_count_fresh']} ref {summary['ref_name_count_fresh']} "
          f"ref-only {summary['ref_only_fresh']} port-only {summary['port_only_fresh']}")
    print(f"closed_of_twelve: {summary['closed_of_twelve']}")
    print(f"still_absent: {summary['still_absent_of_twelve']}")


if __name__ == "__main__":
    main()
