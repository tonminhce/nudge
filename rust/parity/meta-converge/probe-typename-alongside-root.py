#!/usr/bin/env python3
"""Two-sided #136 probe: `__typename` beside a root field on `/metadata`.

The reference excludes the meta field from the single-root-field rule and answers
both keys; the question is which shape the port answers for each document. Every
document here is a query, so neither side is written to.

Usage:
  python3 rust/parity/meta-converge/probe-typename-alongside-root.py OUT.json \
      reference /tmp/mc-ref-token.json http://127.0.0.1:3001 \
      port /tmp/mc-port-token.json http://localhost:3051

A token file holding an `origin` key is read as the reference app origin and the
request carries that value as the `Host` header against 127.0.0.1.
"""

import json
import sys
import urllib.error
import urllib.request

METADATA_DOCS = [
    ("differ-case", "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }"),
    ("typename-last", "query{ objects(paging:{first:1}){ edges{ node{ id } } } __typename }"),
    ("typename-aliased", "query{ t: __typename objects(paging:{first:1}){ edges{ node{ id } } } }"),
    ("typename-alone", "query{ __typename }"),
    ("typename-beside-currentUser", "query{ __typename currentUser{ id } }"),
    ("typename-with-argument", "query{ __typename(x:1) objects(paging:{first:1}){ edges{ node{ id } } } }"),
    ("typename-with-selection", "query{ __typename{ bogus } objects(paging:{first:1}){ edges{ node{ id } } } }"),
]

CORE_DOCS = [
    ("core-differ-case", "query{ __typename people(first:1){ edges{ node{ id } } } }"),
]


def post(url, headers, query):
    body = json.dumps({"query": query}).encode()
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode()
        try:
            return error.code, json.loads(raw)
        except ValueError:
            return error.code, {"raw": raw[:400]}


def side(label, token_path, base_url):
    auth = json.load(open(token_path))
    headers = {"content-type": "application/json", "authorization": "Bearer " + auth["token"]}
    origin = auth.get("origin") or ""
    if ".localhost:" in origin:
        host = origin.split("://", 1)[1]
        headers["host"] = host
        base_url = "http://127.0.0.1:%s" % host.split(".localhost:")[1]

    rows = []
    for name, query in METADATA_DOCS:
        http, body = post(base_url + "/metadata", headers, query)
        rows.append({"side": label, "plane": "metadata", "case": name, "query": query, "http": http, "body": body})
    for name, query in CORE_DOCS:
        http, body = post(base_url + "/graphql", headers, query)
        rows.append({"side": label, "plane": "core", "case": name, "query": query, "http": http, "body": body})
    return rows


def verdict(row):
    body = row["body"]
    errors = body.get("errors") or []
    data = body.get("data")
    if errors:
        code = (errors[0].get("extensions") or {}).get("code", "-")
        return "error:%s %s" % (code, errors[0]["message"][:70])
    if isinstance(data, dict):
        return "data keys=%s" % sorted(data.keys())
    return "no data/no errors: %s" % json.dumps(body)[:70]


def main():
    args = sys.argv[1:]
    out_path, sides = args[0], args[1:]
    rows = []
    for i in range(0, len(sides), 3):
        rows.extend(side(sides[i], sides[i + 1], sides[i + 2]))
    json.dump(rows, open(out_path, "w"), indent=1)

    by_case = {}
    for row in rows:
        by_case.setdefault((row["plane"], row["case"]), {})[row["side"]] = verdict(row)
    for (plane, case), verdicts in by_case.items():
        print("%-8s %-26s" % (plane, case), " | ".join("%s: %s" % (s, v) for s, v in verdicts.items()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
