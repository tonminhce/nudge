#!/usr/bin/env python3
"""Ask one /metadata endpoint what it answers for the introspection roots.

Read-only: every document here is a query, and the four shapes are the ones the reference's own
`__type`/`__schema` contract distinguishes (variable name, literal name, `includeDeprecated`,
nested `__schema`). Prints one `INTROSPECT_<n>` line per document with the http status, how many
fields came back, the data keys and the first error message, so a `declared` verdict is never
inferred from a transport failure.
"""

import json
import sys
import urllib.error
import urllib.request

DOCS = [
    (
        "type-variable-Query",
        'query($name: String!) { __type(name: $name) { name fields { name } } }',
        {"name": "Query"},
    ),
    (
        "type-variable-Mutation-deprecated",
        'query($name: String!) { __type(name: $name) { name '
        'fields(includeDeprecated: true) { name isDeprecated deprecationReason } } }',
        {"name": "Mutation"},
    ),
    (
        "type-literal",
        '{ __type(name: "CursorPaging") { name kind fields { name } } }',
        None,
    ),
    ("schema-querytype", "{ __schema { queryType { name } } }", None),
    ("schema-types", "{ __schema { types { kind name } } }", None),
]


def main():
    creds = json.load(open(sys.argv[1]))
    path = sys.argv[2] if len(sys.argv) > 2 else "/metadata"
    host = creds["origin"].split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + path
        headers = {"host": host}
    else:
        url = creds["origin"].rstrip("/") + path
        headers = {}
    headers["content-type"] = "application/json"
    headers["authorization"] = "Bearer " + creds["token"]

    print("connect=%s path=%s" % (url, path))
    for index, (label, query, variables) in enumerate(DOCS):
        body = {"query": query}
        if variables is not None:
            body["variables"] = variables
        request = urllib.request.Request(
            url, data=json.dumps(body).encode(), headers=headers, method="POST"
        )
        try:
            with urllib.request.urlopen(request, timeout=45) as response:
                payload = json.loads(response.read().decode("utf8", "replace"))
                status = response.status
        except urllib.error.HTTPError as error:
            raw = error.read().decode("utf8", "replace")
            try:
                payload = json.loads(raw)
            except ValueError:
                payload = {"raw": raw[:200]}
            status = error.code

        data = payload.get("data") if isinstance(payload, dict) else None
        errors = (payload.get("errors") or []) if isinstance(payload, dict) else []
        counts = []
        keys = "-"
        if isinstance(data, dict):
            keys = ",".join(sorted(data))
            node = data.get("__type") or (data.get("__schema") or {})
            if isinstance(node, dict):
                counts.append(("fields", len(node.get("fields") or [])))
                counts.append(("types", len(node.get("types") or [])))
        first = errors[0].get("message", "-") if errors else "-"
        print(
            "INTROSPECT_%s %s http=%s data[%s] %s error=%s" % (
                index, label, status, keys,
                " ".join("%s=%d" % pair for pair in counts),
                json.dumps(first)[:150],
            )
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
