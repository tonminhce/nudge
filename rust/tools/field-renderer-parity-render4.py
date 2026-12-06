#!/usr/bin/env python3
"""Census the four hidden/internal field types on one metadata plane.

Reads NUMERIC, RATING, POSITION, TS_VECTOR (plus NUMBER and SELECT for contrast) from a GraphQL
`/metadata` endpoint and prints, per type: how many fields carry it, which objects, and what the
field's own settings/options/defaultValue say. Auth verdict is read from the payload, never the
status code: a dead token answers HTTP 200 with `errors[]` and the read is empty.

    python3 field-renderer-parity-render4.py <endpoint> <creds-file> <out-json>
"""
import datetime
import json
import subprocess
import sys

TARGETS = ("NUMERIC", "RATING", "POSITION", "TS_VECTOR", "NUMBER", "SELECT", "ARRAY", "RAW_JSON")

QUERY = """
{
  objects(paging: {first: 500}) {
    pageInfo { hasNextPage }
    edges {
      node {
        nameSingular
        namePlural
        isActive
        fieldsList {
          name
          label
          type
          isSystem
          isUIEditable
          isNullable
          defaultValue
          options
          settings
        }
      }
    }
  }
}
"""

ENUM_Q = '{ __type(name:"FieldMetadataType") { enumValues { name } } }'

endpoint, creds, out = sys.argv[1], sys.argv[2], sys.argv[3]


def ask(query, name):
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    subprocess.run(["python3", "/tmp/fr-gql.py", endpoint, query, creds, f"{out}-{name}.json"], check=True)
    doc = json.load(open(f"{out}-{name}.json"))
    payload = doc.get("payload") or {}
    return stamp, doc.get("http"), payload.get("data"), payload.get("errors")


stamp, http, data, errors = ask(ENUM_Q, "enum")
names = [e["name"] for e in (((data or {}).get("__type") or {}).get("enumValues") or [])]
print(f"ENUM|measuredAt={stamp}|http={http}|values={len(names)}|errors={len(errors or [])}")

stamp, http, data, errors = ask(QUERY.strip(), "objects")
conn = ((data or {}).get("objects") or {})
nodes = [e["node"] for e in (conn.get("edges") or []) if e.get("node")]
print(f"OBJECTS|measuredAt={stamp}|http={http}|objects={len(nodes)}|hasNextPage={conn.get('pageInfo')}|errors={len(errors or [])}")

rows = []
for node in nodes:
    for fld in node.get("fieldsList") or []:
        rows.append({"object": node["namePlural"], "singular": node["nameSingular"], **fld})

open(f"{out}-rows.json", "w").write(json.dumps(rows, ensure_ascii=False, indent=1))

for target in TARGETS:
    hits = [r for r in rows if r["type"] == target]
    objs = sorted({r["object"] for r in hits})
    print(f"\nTYPE|{target}|fields={len(hits)}|objects={len(objs)}")
    print(f"  objects: {', '.join(objs[:10])}")
    for r in hits[:4]:
        print(
            f"  {r['object']}.{r['name']} label={r['label']!r} system={r['isSystem']}"
            f" uiEditable={r['isUIEditable']} nullable={r['isNullable']}"
            f" default={json.dumps(r.get('defaultValue'))[:40]}"
            f" options={json.dumps(r.get('options'))[:40]} settings={json.dumps(r.get('settings'))[:90]}"
        )
