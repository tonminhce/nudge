#!/usr/bin/env python3
"""Ask one server what it does with the six port-only core roots.

Usage: probe-op-extra.py TOKEN_FILE PATH [OUT]

Reads {"origin","token"}, sends one read-only (or invalid-by-construction) document per root and
one `__type` membership query for Query and Mutation, then prints per case: status, the data keys,
the first error code and message, and whether the root name appears in the declared field list.
Nothing here writes a row: the file mutations omit a required argument or name an upload id that
cannot exist, and `createFileUpload` is deliberately missing `fileFolder` so neither side can
persist an upload session. Prints no token.
"""

import json
import sys
import urllib.error
import urllib.request

ROOTS = "currentWorkspace recordPermissions search abortFileUpload completeFileUpload createFileUpload".split()

CASES = [
    ("currentWorkspace", "query{ currentWorkspace { id name } }", "Query"),
    ("recordPermissions",
     'query{ recordPermissions(targets: [{objectMetadataId: "nope", '
     'recordId: "11111111-1111-1111-1111-111111111111"}]) { objectMetadataId recordId } }', "Query"),
    ("search", 'query{ search(searchInput: "aa310-no-such-term", limit: 1){ edges{ node{ id } } } }', "Query"),
    ("abortFileUpload", 'mutation{ abortFileUpload(fileId: "00000000-0000-0000-0000-000000000000") }', "Mutation"),
    ("completeFileUpload",
     'mutation{ completeFileUpload(fileId: "00000000-0000-0000-0000-000000000000") { id } }', "Mutation"),
    ("createFileUpload", 'mutation{ createFileUpload(filename: "aa-probe.txt", size: 1.0) { id } }', "Mutation"),
    ("search-typename", 'query{ search(searchInput: "aa310-no-such-term", limit: 1)'
     '{ edges{ node{ __typename } } } }', "Query"),
]

MEMBER_QUERY = 'query($name: String!) { __type(name: $name) { name fields { name } } }'
DEPRECATED_QUERY = (
    'query($name: String!) { __type(name: $name) { name '
    'fields(includeDeprecated: true) { name isDeprecated deprecationReason } } }'
)


def main():
    creds = json.load(open(sys.argv[1]))
    path = sys.argv[2] if len(sys.argv) > 2 else "/graphql"
    host = creds["origin"].split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + path
        headers = {"host": host}
    else:
        url = creds["origin"].rstrip("/") + path
        headers = {}
    headers["content-type"] = "application/json"
    headers["authorization"] = "Bearer " + creds["token"]

    def call(query, variables=None):
        body = json.dumps({"query": query, "variables": variables or {}}).encode()
        req = urllib.request.Request(url, data=body, headers=headers, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=45) as resp:
                return resp.status, json.loads(resp.read().decode("utf8", "replace"))
        except urllib.error.HTTPError as error:
            raw = error.read().decode("utf8", "replace")
            try:
                return error.code, json.loads(raw)
            except ValueError:
                return error.code, {"raw": raw[:200]}

    print("connect=%s path=%s" % (url, path))
    declared = {}
    hidden = {}
    for root_type in ("Query", "Mutation"):
        status, payload = call(MEMBER_QUERY, {"name": root_type})
        info = (payload.get("data") or {}).get("__type") if isinstance(payload, dict) else None
        names = [f["name"] for f in (info or {}).get("fields", [])]
        declared[root_type] = set(names)
        print("__type(%s) http=%s fields=%d" % (root_type, status, len(names)))
        if not names and "errors" in payload:
            print("    errors=%s" % json.dumps(payload["errors"])[:160])

        status, payload = call(DEPRECATED_QUERY, {"name": root_type})
        info = (payload.get("data") or {}).get("__type") if isinstance(payload, dict) else None
        members = (info or {}).get("fields", [])
        hidden[root_type] = {
            f["name"]: f.get("deprecationReason") or "-"
            for f in members if f.get("isDeprecated")
        }
        print("__type(%s, includeDeprecated) http=%s fields=%d deprecated=%d" % (
            root_type, status, len(members), len(hidden[root_type])))
        for name, reason in sorted(hidden[root_type].items()):
            print("    DEPRECATED_ROOT %s %s reason=%s marked=%s" % (
                root_type, name, reason, "yes" if name in ROOTS else "no"))

    for name, query, root_type in CASES:
        status, payload = call(query)
        errors = payload.get("errors") or []
        first = errors[0] if errors else {}
        ext = first.get("extensions") or {}
        data = payload.get("data")
        data_keys = "-" if data is None else ",".join(
            "%s=%s" % (k, "null" if v is None else type(v).__name__) for k, v in data.items())
        state = "present"
        if name not in declared.get(root_type, set()):
            state = "deprecated-hidden" if name in hidden.get(root_type, {}) else "absent"
        print("%-20s http=%s declared=%s data[%s] code=%s message=%s" % (
            name, status, state,
            data_keys, ext.get("code", "-"), (first.get("message") or "-")[:120]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
