#!/usr/bin/env python3
"""Capture the `__type` contract of named types on one GraphQL endpoint.

Reads {"origin","token","workspaceId"} and prints one line per type with the full
type-reference chain (LIST/NON_NULL wrapping resolved through ofType) plus the
deprecation flag and reason of every member. Writes nothing, prints no token.

`includeDeprecated: true` is passed to `fields`, `inputFields` and `enumValues`. The
default view hides deprecated members on this schema, and it does so for `inputFields`
too even though the October 2021 spec only defines the argument on `fields` and
`enumValues` - so a default-view capture of a type that has a deprecated member reads
as a shorter member list, not as a member flagged deprecated. `--default-view` re-runs
without the arguments so the two views can be diffed against each other.
"""

import json
import sys
import urllib.error
import urllib.request

TYPE_REF = "kind name ofType { kind name ofType { kind name ofType { kind name } } }"

QUERY = (
    "query($name: String!) { __type(name: $name) { name kind description "
    "fields(includeDeprecated: true) { name type { %s } isDeprecated deprecationReason } "
    "inputFields(includeDeprecated: true) { name type { %s } isDeprecated deprecationReason "
    "defaultValue } "
    "enumValues(includeDeprecated: true) { name isDeprecated deprecationReason } "
    "possibleTypes { name } } }" % (TYPE_REF, TYPE_REF)
)


DEFAULT_VIEW_QUERY = QUERY.replace("(includeDeprecated: true)", "")


def unwrap(ref):
    """Render a type reference the way a schema SDL would: [IndexFilter!]!"""
    out = []
    while ref and not ref.get("name"):
        out.append(ref.get("kind"))
        ref = ref.get("ofType") or {}
    name = ref.get("name") if ref else None
    text = name or "?"
    for kind in reversed(out):
        text = "[%s]" % text if kind == "LIST" else text
        if kind == "NON_NULL":
            text += "!"
    return text


def main():
    argv = sys.argv[1:]
    default_view = "--default-view" in argv
    if default_view:
        argv.remove("--default-view")
    creds = json.load(open(argv[0]))
    path = argv[1]
    names = argv[2:]
    query = DEFAULT_VIEW_QUERY if default_view else QUERY
    host = creds["origin"].split("://", 1)[1]
    # The `.localhost` host is what the app uses in a browser; connect to the loopback address
    # and pass the workspace host in the Host header instead, as the other reference tools do.
    if ".localhost" in host or host.startswith("localhost:"):
        request_origin = "http://127.0.0.1" + host.split(".localhost", 1)[1]
    else:
        request_origin = creds["origin"].rstrip("/")
    url = request_origin + path
    headers = {
        "content-type": "application/json",
        "authorization": "Bearer " + creds["token"],
    }
    if ".localhost" in host or host.startswith("localhost:"):
        headers["host"] = host

    def call(name):
        body = json.dumps({"query": query, "variables": {"name": name}}).encode()
        req = urllib.request.Request(url, data=body, headers=headers, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=45) as response:
                return json.loads(response.read().decode())
        except urllib.error.HTTPError as error:
            return {"http": error.code, "body": error.read()[:300].decode("utf8", "replace")}

    print("connect=%s host_header=%s view=%s" % (
        url, headers.get("host", "(none)"),
        "default(includeDeprecated omitted)" if default_view else "includeDeprecated:true"))
    for name in names:
        payload = call(name)
        if "errors" in payload:
            print("%-24s ERRORS %s" % (name, json.dumps(payload["errors"])[:200]))
            continue
        if "http" in payload:
            print("%-24s HTTP %s %s" % (name, payload["http"], payload["body"][:120]))
            continue
        info = (payload.get("data") or {}).get("__type")
        if info is None:
            print("%-24s -> null" % name)
            continue
        fields = info.get("fields") or []
        inputs = info.get("inputFields") or []
        enums = info.get("enumValues") or []
        print("%-24s kind=%s" % (name, info["kind"]))
        for member in fields:
            flag = " DEPRECATED(%s)" % member["deprecationReason"] if member["isDeprecated"] else ""
            print("    field       %-26s %-24s%s" % (member["name"], unwrap(member["type"]), flag))
        for member in inputs:
            flag = " DEPRECATED(%s)" % member["deprecationReason"] if member["isDeprecated"] else ""
            print("    inputField  %-26s %-24s%s" % (member["name"], unwrap(member["type"]), flag))
        if enums:
            print("    enumValues  %s" % ", ".join(
                "%s%s" % (e["name"], "(dep)" if e["isDeprecated"] else "") for e in enums))
        if info.get("possibleTypes"):
            print("    possible    %s" % ", ".join(p["name"] for p in info["possibleTypes"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
