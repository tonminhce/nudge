#!/usr/bin/env python3
"""Read-only capture of the reference's anonymous frames on each plane.

No bearer is presented, so every leg is refused before any handler can write, and the mutation-free
queries below are selected for the same reason. Output is the tracked capture beside this file.
"""
import json
import sys
import urllib.error
import urllib.request

REFERENCE = "http://127.0.0.1:3001"

LEG = [
    ("metadata currentUser", "/metadata", {"query": "{ currentUser { id } }"}),
    ("graphql currentUser", "/graphql", {"query": "{ currentUser { id } }"}),
    ("rest people", "/rest/companies?limit=1", None),
]


def post(path, body):
    data = b"{}" if body is None else json.dumps(body).encode()
    request = urllib.request.Request(
        REFERENCE + path,
        data=data,
        method="POST",
        headers={"content-type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=12) as response:
            return response.status, response.headers, response.read(400)
    except urllib.error.HTTPError as error:
        return error.code, error.headers, error.read(400)


def main():
    for label, path, body in LEG:
        status, headers, raw = post(path, body if body is not None else {})
        print(
            "%-24s http=%s ct=%s set-cookie=%s"
            % (label, status, headers.get("content-type"), headers.get("set-cookie"))
        )
        print("    body=%s" % raw.decode("utf-8", "replace").strip())
    return 0


if __name__ == "__main__":
    sys.exit(main())
