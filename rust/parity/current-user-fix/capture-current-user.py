#!/usr/bin/env python3
"""Capture the `currentUser` root over /metadata on both sides of the parity seam.

The failure this pins is a row-decode error, not a schema difference, so it is invisible to
introspection: the reference answers a User object for the same token while the port answers
HTTP 200 with `data: null`. The selection is kept to fields both planes accept so a red run
means the decode path regressed rather than the field list.

Usage: capture-current-user.py <out.json> <label> <origin> <token-file>
  label      free-form name recorded with the response, e.g. port-before
  origin     e.g. http://localhost:3051
  token-file JSON written by rust/tools/mint-port-token.py or mint-reference-token.py
"""

import json
import sys
import urllib.error
import urllib.request

QUERY = "query CurrentUserMembers { currentUser { id email workspaceMembers { id userEmail userId userWorkspaceId roles { id label } } } }"
SECRET_KEYS = {"passwordHash", "token", "accessToken", "refreshToken", "secret"}


def scrub(node, key=None):
    if isinstance(node, dict):
        return {
            name: ("<redacted>" if name in SECRET_KEYS else scrub(value, name))
            for name, value in node.items()
        }
    if isinstance(node, list):
        return [scrub(item, key) for item in node]
    if key == "message":
        return node
    if isinstance(node, str) and len(node) > 40:
        return node[:12] + "…<len %d>" % len(node)
    return node


def post_metadata(origin, token_file):
    token = json.load(open(token_file)).get("token", "")
    request = urllib.request.Request(
        origin + "/metadata",
        data=json.dumps({"query": QUERY}).encode(),
        headers={
            "Content-Type": "application/json",
            "Accept": "application/graphql-response+json",
            "Authorization": "Bearer " + token,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        body = error.read().decode("utf8", "replace")
        try:
            return error.code, json.loads(body)
        except ValueError:
            return error.code, {"_raw": body[:500]}


def verdict(side):
    response = side["response"]
    if isinstance(response.get("data"), dict) and isinstance(
        response["data"].get("currentUser"), dict
    ):
        return "answered a currentUser object"
    codes = [error.get("extensions", {}).get("code") for error in response.get("errors", [])]
    return "data:null with %s" % (codes or ["<no errors>"])


def main():
    if len(sys.argv) < 3:
        print(__doc__, file=sys.stderr)
        return 1
    out_path, label, origin, token_file = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
    side = {"case": label, "origin": origin}
    status, body = post_metadata(origin, token_file)
    side["httpStatus"] = status
    side["response"] = scrub(body)
    side["verdict"] = verdict(side)
    json.dump(side, open(out_path, "w"), indent=2, sort_keys=False)
    print("%s -> %s" % (label, side["verdict"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
