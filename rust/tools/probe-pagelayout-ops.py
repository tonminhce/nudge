#!/usr/bin/env python3
"""Read-only introspection of the reference metadata schema for page-layout
and dashboard operations, plus the port's own surface for comparison."""

import json
import re
import sys
import urllib.request

REF_CREDS = "/tmp/nudge-ref-creds.json"
INTEREST = re.compile(r"(pagelayout|page_layout|dashboard|widget|chartdata)", re.I)

FULL = """
query Introspect {
  __schema {
    mutationType { fields { name description
      args { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } }
      type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
    } }
    queryType { fields { name
      args { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } }
      type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
    } }
    types {
      name kind description
      inputFields { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } }
      fields { name }
      enumValues { name }
    }
  }
}
"""


def named(t):
    while t and not t.get("name"):
        t = t.get("ofType")
    return t.get("name") if t else None


def unwrap(t):
    out, suffix = [], ""
    while t:
        if t.get("name"):
            base = t["name"]
            return ("list(" + ",".join(out) + ")" if out else base) + suffix
        out.append(t.get("kind"))
        if t.get("kind") == "NON_NULL":
            suffix = "!"
        t = t.get("ofType")
    return "?"


def post(url, token, query, variables=None):
    body = json.dumps({"query": query, "variables": variables or {}}).encode()
    req = urllib.request.Request(url, data=body, method="POST")
    req.add_header("content-type", "application/json")
    if token:
        req.add_header("authorization", "Bearer " + token)
    with urllib.request.urlopen(req, timeout=90) as res:
        return json.loads(res.read())


def main():
    url = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3001/metadata"
    out = sys.argv[2] if len(sys.argv) > 2 else "parity/dashboards/reference-pagelayout-schema.json"
    token = ""
    if "3001" in url:
        token = json.load(open(REF_CREDS))["accessToken"]
    data = post(url, token, FULL)
    if "errors" in data:
        print("introspection errors:", json.dumps(data["errors"])[:400])
        return 1
    schema = data["data"]["__schema"]
    json.dump(schema, open(out, "w"), indent=1)

    roots = {
        "Mutation": schema["mutationType"]["fields"],
        "Query": schema["queryType"]["fields"],
    }
    for root, fields in roots.items():
        hits = [f for f in fields if INTEREST.search(f["name"])]
        print(f"\n=== {root}: {len(hits)} matching fields ===")
        for f in sorted(hits, key=lambda x: x["name"]):
            args = ", ".join(
                f"{a['name']}: {unwrap(a['type'])}" for a in f.get("args") or []
            )
            print(f"  {f['name']}({args}) -> {unwrap(f['type'])}")

    types = {t["name"]: t for t in schema["types"] if t.get("name")}
    print("\n=== input/object types ===")
    for name in sorted(types):
        t = types[name]
        if not INTEREST.search(name):
            continue
        if t["kind"] == "INPUT_OBJECT":
            fs = ", ".join(
                f"{i['name']}: {unwrap(i['type'])}" for i in t.get("inputFields") or []
            )
            print(f"  input {name} {{ {fs} }}")
        elif t["kind"] == "ENUM":
            print(f"  enum {name} = {'|'.join(e['name'] for e in t.get('enumValues') or [])}")
    print(f"\nwrote {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
