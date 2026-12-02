#!/usr/bin/env python3
"""Read-only: dump root-field argument signatures from both sides via introspection."""

import json
import os
import sys
import urllib.error
import urllib.request

REF_CREDS = "/tmp/nudge-ref-creds.json"
PORT_TOKEN = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3000")

TYPE_CHAIN = "type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"
ROOT_ARGS = (
    "query($n:String!){ __type(name:$n){ name fields(includeDeprecated: true)"
    "{ name args(includeDeprecated: true){ name defaultValue isDeprecated %s } } } }" % TYPE_CHAIN
)


def loopback(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[-1], host
    return origin, None


def post(url, token, query, variables=None, host=None):
    hdr = {"Content-Type": "application/json"}
    if host:
        hdr["Host"] = host
    if token:
        hdr["Authorization"] = "Bearer " + token
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    req = urllib.request.Request(url, data=json.dumps(body).encode(), headers=hdr, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            return resp.status, json.loads(resp.read())
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"_raw": raw[:300]}
    except Exception as exc:
        return 0, {"_transport": str(exc)[:200]}


def unwrap(node):
    while node and not node.get("name"):
        node = node.get("ofType")
    return node or {}


def type_text(node):
    if not node:
        return None
    kind = node.get("kind")
    if kind == "NON_NULL":
        return (type_text(node.get("ofType")) or "") + "!"
    if kind == "LIST":
        return "[" + (type_text(node.get("ofType")) or "") + "]"
    return node.get("name")


def side_urls(side):
    if side == "ref":
        creds = json.load(open(REF_CREDS))
        base, host = loopback(creds["origin"])
        return base, creds["accessToken"], host
    tok = json.load(open(PORT_TOKEN))
    return PORT_ORIGIN, tok["token"], None


def root_args(side, kind):
    base, token, host = side_urls(side)
    st, body = post(base + "/graphql", token, ROOT_ARGS, {"n": kind}, host)
    node = (body.get("data") or {}).get("__type")
    if not node:
        print("%s %s FAILED http %s %s" % (side, kind, st, json.dumps(body.get("errors"))[:200]))
        return {}
    out = {}
    for field in node.get("fields") or []:
        out[field["name"]] = {
            a["name"]: type_text(a.get("type")) for a in (field.get("args") or [])
        }
    return out


def main():
    kind = sys.argv[1] if len(sys.argv) > 1 else "Query"
    names = sys.argv[2:]
    ref = root_args("ref", kind)
    port = root_args("port", kind)
    print("reference %s roots: %d   port %s roots: %d" % (kind, len(ref), kind, len(port)))
    for name in names:
        print("\n=== %s ===" % name)
        print("  REF  %s" % ("PRESENT " + json.dumps(ref[name], sort_keys=True) if name in ref else "ABSENT"))
        print("  PORT %s" % ("PRESENT " + json.dumps(port[name], sort_keys=True) if name in port else "ABSENT"))


if __name__ == "__main__":
    main()
