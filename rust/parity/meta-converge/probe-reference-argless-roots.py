#!/usr/bin/env python3
"""Read-only reference leg for task #154 (the /metadata stub responder).

Takes the inventory produced by inventory-stub-roots.py, keeps the Query roots the
stub catch-all answers with no required arguments, and asks the reference each one
of them the way the port's responder can answer it: an object return type gets
`{ __typename }` (a union/object leaf has no selectable scalar child guaranteed),
a list or scalar return type gets the bare field. Mutations and subscriptions are
never sent because the reference instance is read-only.

Usage:
  python3 rust/parity/meta-converge/probe-reference-argless-roots.py \
      /tmp/mc-stub-inventory.json reference-token.json out.json

The token file is the output of rust/tools/mint-reference-token.py and is never
copied into the capture.
"""

import json
import sys
import urllib.error
import urllib.request

SCALARS = {
    "Boolean",
    "Int",
    "Float",
    "String",
    "ID",
    "UUID",
    "DateTime",
    "Timestamp",
    "TSVector",
    "JSON",
    "JSONObject",
}


def named(return_type):
    return return_type.rstrip("!").lstrip("[").rstrip("]").rstrip("!")


def is_scalar(return_type):
    base = named(return_type)
    return base in SCALARS


def document(root):
    return_type = root["returnType"]
    if is_scalar(return_type):
        return "query{ %s }" % root["name"]
    return "query{ %s { __typename } }" % root["name"]


def main():
    inventory_path, token_path, out_path = sys.argv[1:4]
    inventory = json.load(open(inventory_path))
    auth = json.load(open(token_path))
    origin = auth["origin"]
    host = origin.split("://", 1)[1]
    url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
    headers = {
        "content-type": "application/json",
        "host": host,
        "authorization": "Bearer " + auth["token"],
    }
    selected = [
        root
        for root in inventory
        if root["kind"] == "Query"
        and root["argLess"]
        and root["answeredBy"] == "stub catch-all"
    ]
    capture = {}
    for root in selected:
        body = json.dumps({"query": document(root)})
        request = urllib.request.Request(url, data=body.encode(), headers=headers, method="POST")
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                capture[root["name"]] = {
                    "http": response.status,
                    "type": root["returnType"],
                    "body": json.loads(response.read().decode()),
                }
        except urllib.error.HTTPError as error:
            capture[root["name"]] = {
                "http": error.code,
                "type": root["returnType"],
                "body": json.loads(error.read().decode()),
            }
        except Exception as error:  # noqa: BLE001 - record, keep probing
            capture[root["name"]] = {
                "http": 0,
                "type": root["returnType"],
                "body": {"unreachable": str(error)},
            }
    json.dump(capture, open(out_path, "w"), indent=1, sort_keys=True)
    print("probed %d arg-less stub-answered Query roots, wrote %s" % (len(capture), out_path))
    return 0


if __name__ == "__main__":
    sys.exit(main())
