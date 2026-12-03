#!/usr/bin/env python3
"""H2 REST-facade comparison for the page-layout not-found family.

The metadata GraphQL error writer is shared with `/rest/metadata/**` (`dispatch_node` calls
`handlers::dispatch`, and `graphql_failure` derives the REST `code` from `extensions["subCode"]`),
so the GraphQL-side envelope change has to be measured on the REST plane too. Read-only: every
probe is a GET.

Usage:
  python3 rust/parity/meta-converge/probe-h2-rest.py OUT.txt \
      reference /tmp/mc-ref-token.json http://127.0.0.1:3001 \
      port /tmp/mc-port-token.json http://127.0.0.1:3051
"""

import json
import sys
import urllib.error
import urllib.request

NIL = "00000000-0000-4000-8000-000000000001"

PATHS = [
    "/rest/metadata/pageLayouts/not-a-uuid",
    "/rest/metadata/pageLayouts/%s" % NIL,
    "/rest/metadata/pageLayoutTabs?pageLayoutId=not-a-uuid",
    "/rest/metadata/pageLayoutTabs?pageLayoutId=%s" % NIL,
    "/rest/metadata/pageLayoutWidgets?pageLayoutTabId=not-a-uuid",
    "/rest/metadata/pageLayoutWidget/not-a-uuid",
]


def side(label, token_path, base_url):
    auth = json.load(open(token_path))
    headers = {"authorization": "Bearer " + auth["token"]}
    origin = auth.get("origin") or ""
    if ".localhost:" in origin:
        host = origin.split("://", 1)[1]
        headers["host"] = host
        base_url = "http://127.0.0.1:%s" % host.split(".localhost:")[1]

    rows = []
    for path in PATHS:
        request = urllib.request.Request(base_url + path, headers=headers, method="GET")
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                rows.append((label, path, response.status, response.read().decode().strip()))
        except urllib.error.HTTPError as error:
            rows.append((label, path, error.code, error.read().decode().strip()))
        except urllib.error.URLError as error:
            rows.append((label, path, "ERR", str(error)[:200]))
    return rows


def main():
    args = sys.argv[1:]
    rows = []
    for i in range(1, len(args), 3):
        rows.extend(side(args[i], args[i + 1], args[i + 2]))

    lines = ["%-5s %-62s %s %s" % row for row in rows]
    open(args[0], "w").write("\n".join(lines) + "\n")

    by_path = {}
    for label, path, status, body in rows:
        by_path.setdefault(path, {})[label] = (status, body)

    same = 0
    for path, sides_seen in by_path.items():
        if len(sides_seen) == 2:
            agree = sides_seen["reference"] == sides_seen["port"]
            same += agree
            print("%-62s %s" % (path, "MATCH" if agree else "DIFF"))
            if not agree:
                for label, answer in sides_seen.items():
                    print("    %-10s %s %s" % (label, answer[0], answer[1][:180]))
        else:
            print("%-62s one-sided" % path)
    print("paths=%d matched=%d" % (len(by_path), same))
    return 0


if __name__ == "__main__":
    sys.exit(main())
