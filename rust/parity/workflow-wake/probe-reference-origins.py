#!/usr/bin/env python3
"""Read-only reachability probe of the reference: which app origin answers with the stored token."""

import json
import sys
import urllib.error
import urllib.request

QUERY = "query { currentUser { id firstName workspace { id displayName subdomain } } }"


def post(url, host, token, query):
    headers = {
        "content-type": "application/json",
        "authorization": "Bearer " + token,
    }
    if host:
        headers["host"] = host
    req = urllib.request.Request(
        url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        return error.code, error.read()[:300].decode("utf8", "replace")


def main():
    creds = json.load(open(sys.argv[1]))
    token = creds["token"]
    handles = [
        creds["origin"].split("://", 1)[1],
        "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001",
    ]
    seen = set()
    for handle in handles:
        if handle in seen:
            continue
        seen.add(handle)
        name, port = handle.split(".localhost")[0], handle.split(":")[1]
        status, body = post("http://127.0.0.1:%s/metadata" % port, handle, token, QUERY)
        data = body if isinstance(body, dict) else {"raw": body}
        user = (data.get("data") or {}).get("currentUser")
        print(
            json.dumps(
                {
                    "host": handle,
                    "status": status,
                    "currentUser": user,
                    "errors": [e.get("message") for e in data.get("errors", [])],
                }
            )
        )


main()
