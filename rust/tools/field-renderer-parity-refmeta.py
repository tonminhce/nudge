#!/usr/bin/env python3
"""Capture the reference per-object field-type surface from its live /metadata GraphQL API.

Read-only. Never prints the token. Writes JSON under /tmp/fr and prints a digest.
"""
import datetime
import json
import subprocess
import sys

ENUM_Q = '{ __type(name:"FieldMetadataType") { name kind enumValues { name } } }'

OBJECTS_Q = """
{
  objects(paging: {first: 500}) {
    pageInfo { hasNextPage }
    edges {
      node {
        nameSingular
        namePlural
        labelPlural
        isActive
        openRecordIn
        labelIdentifierFieldMetadataId
        fieldsList { name label type isActive isSystem isNullable }
      }
    }
  }
}
"""

EP = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3001/metadata"
CREDS = sys.argv[2] if len(sys.argv) > 2 else "/tmp/ref-token-creds.json"
OUT = sys.argv[3] if len(sys.argv) > 3 else "/tmp/fr"


def run(query, name):
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    subprocess.run(
        ["python3", "/tmp/fr-gql.py", EP, query, CREDS, f"{OUT}/{name}.json"],
        check=True,
    )
    open(f"{OUT}/{name}-measured-at.txt", "w").write(stamp + "\n")
    doc = json.load(open(f"{OUT}/{name}.json"))
    errors = (doc.get("payload") or {}).get("errors")
    return stamp, doc, errors


stamp, enum_doc, enum_err = run(ENUM_Q, "ref-fieldtype-enum")
names = [
    e["name"]
    for e in ((((enum_doc.get("payload") or {}).get("data") or {}).get("__type") or {}).get("enumValues") or [])
]
print(f"enum measuredAt={stamp} http={enum_doc.get('http')} n={len(names)} errors={bool(enum_err)}")
print(" ".join(names))

stamp2, obj_doc, obj_err = run(OBJECTS_Q, "ref-objects-live")
conn = (((obj_doc.get("payload") or {}).get("data") or {}).get("objects") or {})
nodes = [e["node"] for e in (conn.get("edges") or []) if e.get("node")]
print(f"pageInfo={conn.get('pageInfo')} edgeCount={len(conn.get('edges') or [])}")
live_types = {
    f["type"] for n in nodes for f in (n.get("fieldsList") or []) if f.get("isActive") is not False
}
print(f"objects measuredAt={stamp2} http={obj_doc.get('http')} objects={len(nodes)} errors={bool(obj_err)}")
print(f"instantiated types={len(live_types)} declared={len(names)} declared-only={sorted(set(names) - live_types)}")

for plural in ("people", "companies"):
    node = next((n for n in nodes if n["namePlural"] == plural), None)
    if not node:
        print(f"{plural}: NOT PRESENT in this workspace")
        continue
    fields = [f for f in node["fieldsList"] if f.get("isActive") is not False]
    types = sorted({f["type"] for f in fields})
    print(f"\n{plural}: fields={len(fields)} types={len(types)} openRecordIn={node.get('openRecordIn')}")
    print(" ".join(types))
    for f in fields:
        print(f"  {f['name']:38} {f['type']:14} {f['label']}")
