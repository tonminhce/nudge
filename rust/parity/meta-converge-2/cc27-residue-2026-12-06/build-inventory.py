"""Write the CC-27 residue inventory: which port types answer fields whose return type resolves to no name.

Same selector and same null definition as the census instrument (FIELD_Q with the 4-level ofType walk),
so the counts are comparable with `cc-field-enum-divergences.json`. Output is a tracked JSON artifact.
"""
import json
import subprocess
import sys
import time

ART = "rust/parity/coverage-census-2026-12-05/backend/cc-field-enum-divergences.json"
OUT = "rust/parity/meta-converge-2/cc27-residue-2026-12-06/port-null-type-inventory.json"
FIELD_Q = """query T($n:String!){ __type(name:$n){ name kind
  fields(includeDeprecated:true){ name
    type{kind name ofType{kind name ofType{kind name ofType{kind name}}}}
  }
}}"""


def tok(path):
    raw = json.load(open(path))
    return raw.get("token") if isinstance(raw, dict) else raw


def probe(url, bearer, name):
    p = subprocess.run(
        ["curl", "-sS", "-X", "POST",
         "-H", "Content-Type: application/json",
         "-H", "Authorization: Bearer " + bearer,
         "-H", "Connection: close", "--max-time", "20",
         "-d", json.dumps({"query": FIELD_Q, "variables": {"n": name}}), url],
        capture_output=True, text=True, timeout=30)
    if p.returncode != 0:
        raise RuntimeError("curl rc=%s %s" % (p.returncode, p.stderr[:120]))
    return json.loads(p.stdout)


def first_name(t):
    while t:
        if t.get("name"):
            return t["name"]
        t = t.get("ofType")
    return None


def main():
    art = json.load(open(ART))
    bearer = tok("/tmp/nudge-token-mcfo.json")
    url = "http://127.0.0.1:3077/metadata"
    names = sorted({r["name"] for k in ("all_null_field_types", "partial_null_field_types")
                    for r in art["buckets"][k]})
    rows = []
    for n in names:
        f = probe(url, bearer, n)
        t = (f.get("data") or {}).get("__type")
        fields = ((t or {}).get("fields") or [])
        unresolved = [x["name"] for x in fields if first_name(x.get("type")) is None]
        rows.append({"name": n, "kind": (t or {}).get("kind"), "fieldCount": len(fields),
                     "unresolvedCount": len(unresolved), "unresolvedFields": unresolved})
    all_null = [r for r in rows if r["fieldCount"] and r["unresolvedCount"] == r["fieldCount"]]
    partial = [r for r in rows if r["unresolvedCount"] and r["unresolvedCount"] < r["fieldCount"]]
    clean = [r for r in rows if r["fieldCount"] and not r["unresolvedCount"]]
    missing = [r["name"] for r in rows if not r["fieldCount"]]
    out = {
        "plane": "port (lane tip, :3077, nudge_ui_parity)",
        "measuredAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "walked": len(rows),
        "bucketDefinitions": "same FIELD_Q selector and null rule as coverage-census cc-field-enum-divergences.json",
        "allNullTypes": len(all_null),
        "partialNullTypes": len(partial),
        "cleanTypes": len(clean),
        "typeDoesNotResolve": len(missing),
        "edgesRequiredForAllNull": sum(r["fieldCount"] for r in all_null),
        "edgesRequiredForPartial": sum(r["unresolvedCount"] for r in partial),
        "unresolvedEdgesTotal": sum(r["unresolvedCount"] for r in rows),
        "sampleAllNull": [r["name"] for r in all_null[:20]],
        "sampleNotResolved": missing[:20],
        "rows": rows,
    }
    json.dump(out, open(OUT, "w"), indent=1, sort_keys=True)
    print("INVENTORY|walked=%d|all_null=%d|partial=%d|clean=%d|not_resolved=%d|edges_total=%d" % (
        out["walked"], out["allNullTypes"], out["partialNullTypes"], out["cleanTypes"],
        out["typeDoesNotResolve"], out["unresolvedEdgesTotal"]))
    print("EDGES_FOR_ALL_NULL=%d EDGES_FOR_PARTIAL=%d" % (
        out["edgesRequiredForAllNull"], out["edgesRequiredForPartial"]))
    print("SAMPLE_ALL_NULL=%s" % out["sampleAllNull"][:10])
    print("SAMPLE_NOT_RESOLVED=%s" % out["sampleNotResolved"][:10])


if __name__ == "__main__":
    sys.exit(main())
