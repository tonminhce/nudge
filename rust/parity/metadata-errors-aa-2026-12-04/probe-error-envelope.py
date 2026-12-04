#!/usr/bin/env python3
"""Capture the /metadata error envelope of one plane for the eight ledger cases.

Reads {"origin","token"} and, for --login-file, a second token minted through
/auth/login-token. Prints one line per case: status, response content-type, whether the
first error carries `locations`, the locations array, the extension code and the message.
The documents are copied verbatim from the battery in rust/tools/api-surface-diff.py so a
line here is comparable to the ledger row of the same case name.

Sends the same login token to both sides, as the differ does: the port rejects it for the
wrong type and the reference rejects it for the signature, and the ledger row is about what
each side answers, not about how it got there. Writes nothing, prints no token.
"""

import json
import sys
import urllib.error
import urllib.request

NULL_ID = "11111111-1111-1111-1111-111111111111"

UNION_CASES = (
    ("PageLayoutWidgetPosition", 'getPageLayoutWidget(id:"%s")' % NULL_ID, "position"),
    ("WidgetConfiguration", 'getPageLayoutWidget(id:"%s")' % NULL_ID, "configuration"),
    ("CommandMenuItemPayload", "commandMenuItems", "payload"),
)

CASES = [
    ("malformed-bearer", "query{ objects(paging:{first:1}){ edges{ node{ id } } } }", "raw"),
    ("wrong-token-type", "query{ objects(paging:{first:1}){ edges{ node{ id } } } }", "login"),
    ("no-credential", "query{ objects(paging:{first:1}){ edges{ node{ id } } } }", "none"),
    ("unknown-argument", "query{ objects(paging: { bogusZzz: 1 }){ edges{ node{ id } } } }", "good"),
    ("wrong-argument-type", 'query{ objects(paging: { first: "one" }){ edges{ node{ id } } } }', "good"),
    ("anonymous-subscription-introspection", "subscription { __schema { queryType { name } } }", "good"),
    ("unknown-field-under-connection-node",
     "{ objects(paging:{first:1}){ edges{ node{ id bogusZzz } } } }", "good"),
    ("missing-required-argument", "query{ getPageLayoutWidget { id } }", "good"),
    ("typename-alongside-root-field",
     "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }", "good"),
    ("page-layout-create-bad-payload", "mutation{ createPageLayout { id } }", "good"),
    ("page-layout-destroy-bad-payload", "mutation{ destroyPageLayout { id } }", "good"),
    ("spread-unknown-type-under-object",
     "query{ objects(paging:{first:1}){ edges { node { ... on Nope { id } } } } }", "good"),
]
for name, root, field in UNION_CASES:
    CASES.append(("union-unknown-type-condition:%s" % name,
                  "query{ %s{ %s { ... on Nope { x } } } }" % (root, field), "good"))


def split_origin(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[1], host
    return origin.rstrip("/"), None


def main():
    argv = sys.argv[1:]
    login_file = None
    if "--login-file" in argv:
        at = argv.index("--login-file")
        login_file = argv[at + 1]
        del argv[at:at + 2]
    creds = json.load(open(argv[0]))
    path = argv[1] if len(argv) > 1 else "/metadata"
    request_origin, host_header = split_origin(creds["origin"])
    url = request_origin + path
    login = json.load(open(login_file))["token"] if login_file else None

    def call(query, auth):
        headers = {"content-type": "application/json"}
        if host_header:
            headers["host"] = host_header
        if auth:
            headers["authorization"] = auth
        body = json.dumps({"query": query}).encode()
        req = urllib.request.Request(url, data=body, headers=headers, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=45) as response:
                return response.status, dict(response.getheaders()), response.read().decode("utf8", "replace")
        except urllib.error.HTTPError as error:
            return error.code, dict(error.headers.items()), error.read().decode("utf8", "replace")

    print("connect=%s host_header=%s login_token=%s" % (
        url, host_header or "(none)", "present" if login else "absent"))
    for name, query, kind in CASES:
        if kind == "raw":
            auth = "Bearer not-a-jwt"
        elif kind == "login":
            if not login:
                print("%-46s SKIPPED no login token" % name)
                continue
            auth = "Bearer " + login
        elif kind == "none":
            auth = None
        else:
            auth = "Bearer " + creds["token"]
        status, headers, body = call(query, auth)
        ctype = headers.get("content-type") or headers.get("Content-Type") or "(absent)"
        try:
            payload = json.loads(body)
        except ValueError:
            print("%-46s http=%s contentType=%s NOT_JSON %s" % (name, status, ctype, body[:90]))
            continue
        errors = payload.get("errors")
        if not errors:
            print("%-46s http=%s contentType=%s NO_ERRORS data=%s" % (
                name, status, ctype, json.dumps(payload.get("data"))[:90]))
            continue
        first = errors[0]
        ext = first.get("extensions") or {}
        locations = first.get("locations")
        print("%-46s http=%s contentType=%-30s hasLocations=%s locations=%s code=%s message=%s" % (
            name, status, ctype, locations is not None,
            json.dumps(locations) if locations is not None else "-",
            ext.get("code", "-"), str(first.get("message"))[:110]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
