"""Sweep every SELECT-typed record field the port metadata declares and compare
the full introspection chain on the reference core API against the port build.

usage: sweep-all-select-fields.py <db-uri> <ref-token> <ref-base> <ref-host|-> \
                                  <port-token> <port-base> <port-host|-> <out-json>

The field list comes from the port's own core."fieldMetadata" rows, so the sweep
cannot be narrower than the family the ledger counts. Reference traffic is
introspection only.
"""

import json
import subprocess
import sys
import urllib.request

DEPTH = "kind name ofType{kind name ofType{kind name ofType{kind name ofType{kind name}}}}"
PSQL = "/opt/homebrew/opt/postgresql@17/bin/psql"


def select_fields(db_uri):
    sql = (
        'select distinct o."nameSingular", f.name from core."fieldMetadata" f '
        'join core."objectMetadata" o on o.id = f."objectMetadataId" '
        "where f.type = 'SELECT' order by 1, 2"
    )
    out = subprocess.run(
        [PSQL, db_uri, "-Atc", sql], capture_output=True, text=True, check=True
    ).stdout
    rows = []
    for line in out.splitlines():
        if not line.strip():
            continue
        singular, field = line.split("|", 1)
        rows.append((singular[0].upper() + singular[1:], field))
    return rows


def post(url, token, host, query):
    headers = {"Content-Type": "application/json", "Authorization": "Bearer " + token["token"]}
    if host and host != "-":
        headers["Host"] = host
    req = urllib.request.Request(
        url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    with urllib.request.urlopen(req, timeout=180) as resp:
        return json.loads(resp.read().decode())


def type_map(base, token, host, names):
    out = {}
    for name in sorted(names):
        query = (
            '{ __type(name: "%s") { name fields(includeDeprecated: true) '
            "{ name type { %s } } } }" % (name, DEPTH)
        )
        body = post(base + "/graphql", token, host, query)
        if body.get("errors"):
            raise SystemExit(
                "%s %s introspection errors: %s"
                % (base, name, json.dumps(body["errors"])[:400])
            )
        t = (body.get("data") or {}).get("__type")
        out[name] = {f["name"]: f["type"] for f in (t or {}).get("fields") or []}
    return out


def render(chain):
    parts = []
    while chain:
        parts.append({"kind": chain.get("kind"), "name": chain.get("name")})
        chain = chain.get("ofType")
    return parts


def main():
    db, ref_tok_p, ref_base, ref_host, port_tok_p, port_base, port_host, out_path = sys.argv[1:9]
    ref_tok = json.load(open(ref_tok_p))
    port_tok = json.load(open(port_tok_p))
    pairs = select_fields(db)
    names = {obj for obj, _ in pairs}
    ref = type_map(ref_base, ref_tok, ref_host, names)
    port = type_map(port_base, port_tok, port_host, names)

    rows = []
    for obj, field in pairs:
        rc = render((ref.get(obj) or {}).get(field))
        pc = render((port.get(obj) or {}).get(field))
        rows.append(
            {
                "object": obj,
                "field": field,
                "reference_chain": rc,
                "port_chain": pc,
                "reference_name": "".join(
                    p["name"] or ("" if p["kind"] != "NON_NULL" else "") for p in rc
                ),
                "match": rc == pc,
                "reference_object_present": bool(ref.get(obj)),
                "port_object_present": bool(port.get(obj)),
            }
        )
    matched = sum(1 for r in rows if r["match"])
    json.dump(
        {
            "reference": ref_base,
            "port": port_base,
            "database": db.split("/")[-1],
            "total": len(rows),
            "matched": matched,
            "rows": rows,
        },
        open(out_path, "w"),
        indent=2,
    )
    print("select fields swept: %d, full-chain matches: %d" % (len(rows), matched))
    for r in rows:
        if not r["match"]:
            print(
                "MISMATCH %s.%s ref=%s port=%s"
                % (r["object"], r["field"], json.dumps(r["reference_chain"]), json.dumps(r["port_chain"]))
            )


if __name__ == "__main__":
    main()
