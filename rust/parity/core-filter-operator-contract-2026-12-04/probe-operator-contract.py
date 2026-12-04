#!/usr/bin/env python3
"""Two-sided probe of the filter operator contract on the core plane.

Each document is a read-only `people`/`tasks` query whose filter argument carries one invalid (or
valid) operator shape. Nothing is written on either side: the reference and the port either reject
the document or return records.

  python3 probe-operator-contract.py <ref-token-json> <port-token-json> <port-base> <out-json>

For every shape the script records, per side, the HTTP status and the first error's message, code
and path, then scores the pair on:

  agree      both sides answer with the same code and the same path
  rejects    the side answers any error at all

`REJECTS port=n/8 reference=m/8` is the headline: a shape the port types as `JSON` cannot be
rejected at validation time, so the count moves only when the members carry real filter types.
"""

import json
import sys
import urllib.error
import urllib.parse
import urllib.request

SHAPES = [
    ("is-nope", '{ jobTitle: { is: "nope" } }'),
    ("is-null", "{ jobTitle: { is: null } }"),
    ("unknown-operator", '{ jobTitle: { matches: "a" } }'),
    ("eq-on-is-only", '{ avatarFile: { eq: "x" } }'),
    ("in-not-list", '{ jobTitle: { in: "a" } }'),
    ("like-wrong-scalar", '{ jobTitle: { like: 5 } }'),
    ("empty-object", "{}"),
    ("valid-is-null", '{ jobTitle: { is: "NULL" } }'),
]
DOC = 'query { people(filter: %s) { edges { node { id } } totalCount } }'


def first_error(body):
    errors = body.get("errors") or []
    if not errors:
        return None
    head = errors[0]
    return {
        "message": (head.get("message") or "")[:200],
        "code": (head.get("extensions") or {}).get("code"),
        "path": "/".join(str(x) for x in (head.get("path") or [])),
    }


def run(base, token, host, shape):
    req = urllib.request.Request(
        base + "/graphql",
        data=json.dumps({"query": DOC % shape}).encode(),
        headers={"content-type": "application/json", "authorization": "Bearer " + token,
                 "cookie": "token=%s" % token, **({"host": host} if host else {})},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=45) as response:
            status, raw = response.status, response.read().decode()
    except urllib.error.HTTPError as exc:
        status, raw = exc.code, exc.read().decode()
    try:
        body = json.loads(raw)
    except ValueError:
        body = {"errors": [{"message": raw[:200]}]}
    return {"http": status, "error": first_error(body)}


def main():
    ref = json.load(open(sys.argv[1]))
    port_token = json.load(open(sys.argv[2]))["token"]
    port_base = sys.argv[3]
    out = sys.argv[4]
    ref_host = urllib.parse.urlparse(ref["origin"]).netloc
    result = {}
    ref_rejects = port_rejects = agreed = 0
    for label, shape in SHAPES:
        left = run("http://127.0.0.1:3001", ref["token"], ref_host, shape)
        right = run(port_base, port_token, None, shape)
        ref_rejects += 1 if left["error"] else 0
        port_rejects += 1 if right["error"] else 0
        same = bool(left["error"]) == bool(right["error"]) and (
            not left["error"]
            or (left["error"]["code"] == right["error"]["code"]
                and left["error"]["path"] == right["error"]["path"])
        )
        agreed += 1 if same else 0
        result[label] = {"shape": shape, "reference": left, "port": right, "agree": same}
        print("%-18s ref=%s/%s port=%s/%s %s" % (
            label, left["http"], (left["error"] or {}).get("code"),
            right["http"], (right["error"] or {}).get("code"), "" if same else "DIFFER"))
        if left["error"] and right["error"]:
            print("   ref-msg : %s" % left["error"]["message"])
            print("   port-msg: %s" % right["error"]["message"])
    json.dump({"referenceBase": "http://127.0.0.1:3001", "referenceHostHeader": ref_host,
               "portBase": port_base, "readOnly": True, "shapes": result},
              open(out, "w"), indent=2, sort_keys=True)
    print("REJECTS port=%d/%d reference=%d/%d" % (port_rejects, len(SHAPES), ref_rejects, len(SHAPES)))
    print("AGREE %d/%d" % (agreed, len(SHAPES)))
    print("CAPTURED %s" % out)


main()
