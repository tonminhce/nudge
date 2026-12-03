#!/usr/bin/env python3
"""Reference-side /metadata read probes for the metadata/api stub roots (#154).

Read-only: arg-less Query probes plus invalid-by-construction argument errors.
Nothing here writes to the reference database.
"""
import json
import sys
import urllib.request
import urllib.error

CREDS = "/tmp/ref-token-creds.json"


def _split(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[-1], host
    return origin, None


def post(origin, token, plane, query, variables=None):
    url, host = _split(origin)
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    req = urllib.request.Request(url + plane, data=json.dumps(body).encode(), headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.loads(e.read().decode())
        except Exception:
            return e.code, {"_raw": "unparseable"}
    except Exception as e:
        return 0, {"_transport": str(e)[:200]}


def main():
    creds = json.load(open(CREDS))
    origin, token = creds["origin"], creds["token"]
    roots = sys.argv[1:]
    out = {"origin": origin, "workspaceId": creds.get("workspaceId"), "probes": {}}
    for name in roots:
        q = "query { %s { __typename } }" % name
        st, b = post(origin, token, "/metadata", q)
        out["probes"][name] = {"http": st, "body": b}
    print(json.dumps(out, indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
