"""Capture the userFriendlyMessage extension shape on both GraphQL planes, both sides.

The core plane (/graphql) publishes upstream's i18n message object; the metadata plane
(/metadata) publishes the rendered string. Evidence for the handoff row on
rust/crates/server/src/metadata/api.rs, where the port shares the core mapping.

usage: probe-friendly-message-shape.py <out.json> <ref-host:3001> <port-base>
"""

import json
import sys
import urllib.error
import urllib.request

DOCUMENT = ('mutation{getAuthTokensFromLoginToken(loginToken:"deadbeef",'
            'origin:"http://localhost:3000"){__typename}}')
MISSING_TOKEN = 'query{currentUser{id}}'


def post(url, host, query):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    request = urllib.request.Request(url, data=json.dumps({"query": query}).encode(),
                                     headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=25) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()
    except Exception as error:  # noqa: BLE001
        return 0, json.dumps({"unreachable": str(error)}).encode()


def friendly(body):
    try:
        payload = json.loads(body)
    except Exception:  # noqa: BLE001
        return {"parse": "failed"}
    errors = payload.get("errors") or []
    if not errors:
        return {"noError": True, "data": payload.get("data")}
    ext = errors[0].get("extensions") or {}
    value = ext.get("userFriendlyMessage")
    return {"type": type(value).__name__, "value": value, "keys": sorted(ext)}


def main():
    out_path, ref_host, port_base = sys.argv[1], sys.argv[2], sys.argv[3]
    result = {}
    for label, base, host in [("reference", "http://127.0.0.1:3001", ref_host),
                              ("port", port_base, None)]:
        for plane in ("graphql", "metadata"):
            for name, doc in [("invalid-login-token", DOCUMENT),
                              ("missing-token", MISSING_TOKEN)]:
                status, body = post(f"{base}/{plane}", host, doc)
                key = f"{label}/{plane}/{name}"
                result[key] = {"http": status, "friendly": friendly(body)}
                print(f"{key:45s} {json.dumps(result[key]['friendly'], ensure_ascii=False)[:150]}")
    with open(out_path, "w") as handle:
        json.dump(result, handle, indent=1, sort_keys=True)


if __name__ == "__main__":
    main()
