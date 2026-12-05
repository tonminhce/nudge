#!/usr/bin/env python3
"""Read-only reference capture helper for the meta-converge lane.

Reads /tmp/mc-av-ref-token.json (origin, token, workspaceId) minted by
metadata-op-extra-2026-12-04/mint-ref-token.py. The reference origin is a
`.localhost` workspace host that only resolves when the request is sent to
127.0.0.1:3001 with the workspace host as the `Host` header; this mirrors
mint-ref-token.py::metadata_url so a probe cannot fake getaddrinfo ENOTFOUND.

Never issues a mutating operation. Every query here is a read (introspection or
a __typename-carrying selection); callers must keep it that way.
"""

import json
import sys
import urllib.error
import urllib.request

TOKEN = "/tmp/mc-av-ref-token.json"


def endpoint():
    d = json.load(open(TOKEN))
    origin = d["origin"]
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
        return url, host, d["token"]
    return origin.rstrip("/") + "/metadata", None, d["token"]


def call(query, variables=None, signed=True):
    url, host, token = endpoint()
    headers = {"content-type": "application/json"}
    if host:
        headers["host"] = host
    if signed and token:
        headers["authorization"] = "Bearer " + token
    body = {"query": query}
    if variables:
        body["variables"] = variables
    req = urllib.request.Request(
        url, data=json.dumps(body).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, json.loads(resp.read().decode())
    except urllib.error.HTTPError as err:
        raw = err.read().decode() or "{}"
        try:
            return err.code, json.loads(raw)
        except json.JSONDecodeError:
            return err.code, {"_raw": raw[:400]}


def summarize(label, status, js):
    out = {"label": label, "http": status}
    if isinstance(js, dict) and js.get("errors"):
        out["error_codes"] = sorted(
            {e.get("extensions", {}).get("code") for e in js["errors"]}
        )
        out["messages"] = [e.get("message") for e in js["errors"]][:4]
    out["data"] = js.get("data") if isinstance(js, dict) else None
    if isinstance(js, dict) and "_raw" in js:
        out["raw"] = js["_raw"]
    return out


def show(res):
    print(json.dumps(res, ensure_ascii=False))


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "introspection"
    if mode == "introspection":
        q_schema = (
            "query{__schema{queryType{name} mutationType{name}"
            " types{name kind} directives{name}}}"
        )
        show(summarize("signed __schema", *call(q_schema, signed=True)))
        show(summarize("anonymous __schema", *call(q_schema, signed=False)))
        q_type = 'query{__type(name:"WorkspaceMetadata"){name kind fields{name}}}'
        show(summarize("signed __type", *call(q_type, signed=True)))
        show(summarize("anonymous __type", *call(q_type, signed=False)))
