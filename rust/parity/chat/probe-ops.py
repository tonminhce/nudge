#!/usr/bin/env python3
"""Replay the chat surface's wire documents against one side and save the raw answers."""

import json
import subprocess
import sys
import urllib.error
import urllib.request


def call(origin, host, token, body):
    url = origin.rstrip("/") + "/metadata"
    if host and ".localhost" in host:
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
    headers = {
        "content-type": "application/json",
        "authorization": "Bearer " + token,
    }
    if host:
        headers["host"] = host
    req = urllib.request.Request(
        url,
        data=json.dumps(body).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=45) as response:
            return response.status, response.read().decode()
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode()


def main():
    side = sys.argv[1]
    token_file = sys.argv[2]
    out = sys.argv[3]
    state = json.load(open(token_file))
    token = state["token"]
    origin = state["origin"] if side == "reference" else sys.argv[4]
    host = origin.split("://", 1)[1] if side == "reference" else None
    documents = json.load(open(sys.argv[5]))
    result = {"side": side, "origin": origin, "captures": []}
    for item in documents:
        body = {"query": item["query"], "operationName": item["name"]}
        if item.get("variables") is not None:
            body["variables"] = item["variables"]
        status, text = call(origin, host, token, body)
        result["captures"].append(
            {"name": item["name"], "query": item["query"], "status": status, "body": text}
        )
    json.dump(result, open(out, "w"), indent=1)
    for cap in result["captures"]:
        print("%s %s %s" % (side, cap["name"], cap["body"][:220].replace("\n", " ")))


if __name__ == "__main__":
    main()
