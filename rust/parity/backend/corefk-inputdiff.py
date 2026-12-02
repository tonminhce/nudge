#!/usr/bin/env python3
"""Diff the core order-by/filter/group-by input shapes of the morph-target types.

Reads the port token from /tmp/corefk-port3100.json and the reference token from
/tmp/corefk-ref-token.json (both minted by tools/mint-port-token.py and
tools/mint-reference-token.py) and prints the port-only / reference-only argument
names per input type.
"""

import json
import sys
import urllib.request

REF_ORIGIN = "http://127.0.0.1:3001"
REF_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
PORT_ORIGIN = "http://127.0.0.1:3100"

QUERY = """{ __type(name: "%s") { inputFields { name } } }"""


def fields(side, type_name):
    if side == "ref":
        token = json.load(open("/tmp/corefk-ref-token.json"))["token"]
        req = urllib.request.Request(
            REF_ORIGIN + "/graphql",
            data=json.dumps({"query": QUERY % type_name}).encode(),
            headers={
                "Content-Type": "application/json",
                "Host": REF_HOST,
                "Authorization": "Bearer " + token,
            },
        )
    else:
        token = json.load(open("/tmp/corefk-port3100.json"))["token"]
        req = urllib.request.Request(
            PORT_ORIGIN + "/graphql",
            data=json.dumps({"query": QUERY % type_name}).encode(),
            headers={
                "Content-Type": "application/json",
                "Authorization": "Bearer " + token,
            },
        )
    body = json.load(urllib.request.urlopen(req, timeout=40))
    entry = (body.get("data") or {}).get("__type") or {}
    return [item["name"] for item in entry.get("inputFields") or []]


def main():
    types = sys.argv[1:] or [
        "NoteTargetFilterInput",
        "NoteTargetOrderByInput",
        "NoteTargetGroupByInput",
        "NoteTargetOrderByWithGroupByAggregateInput",
    ]
    for type_name in types:
        port = set(fields("port", type_name))
        ref = set(fields("ref", type_name))
        print(
            "%s port=%d ref=%d portOnly=%s refOnly=%s"
            % (type_name, len(port), len(ref), sorted(port - ref), sorted(ref - port))
        )


if __name__ == "__main__":
    main()
