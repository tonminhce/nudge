#!/usr/bin/env python3
"""Authenticated two-sided capture of the `introspection-surface` premise.

The ledger row's note says the port models META_TYPES for validation only and never serves an
introspection result, and the brief for this row says the reference serves `__schema` + `__type` on its
metadata endpoint to an authenticated caller. Which layer answers depends on the auth state: an
anonymous `__schema` against the reference's /metadata is refused by the schema itself ("GraphQL
introspection has been disabled") while the same document on /graphql is refused by the auth guard
("Authentication required"). So the token has to exist before the premise is decidable.

The reference token comes from `tools/mint-reference-token.py` (one signIn, written to
/tmp/mc-ae-ref-token.json) because the metadata plane's AuthTokenPair carries no accessToken field.
The port signs in once per plane the same way. objectRecordCounts is censused before and after: every
leg here is a read.
"""

import json
import urllib.error
import urllib.parse
import urllib.request

REF_ORIGIN = "http://127.0.0.1:3001"
REF_TOKEN_FILE = "/tmp/mc-ae-ref-token.json"
PORT_ORIGIN = "http://127.0.0.1:3097"
PORT_TOKEN_FILE = "/tmp/mc-port-3097-token.json"

SCHEMA_DOC = "query { __schema { types { name kind } queryType { name } } }"
TYPE_DOC = 'query { __type(name: "Workspace") { name kind fields { name } } }'
CENSUS = "query { objectRecordCounts { totalCount } }"


def post(url, token, host, query, timeout=90, variables=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    if host:
        headers["Host"] = host
    payload = {"query": query}
    if variables is not None:
        payload["variables"] = variables
    request = urllib.request.Request(
        url, data=json.dumps(payload).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read(), dict(response.headers)
    except urllib.error.HTTPError as error:
        return error.code, error.read(), dict(error.headers)
    except Exception as error:  # noqa: BLE001
        return "ERR-" + type(error).__name__, b"{}", {}


def brief(label, url, token, host, query):
    status, raw, headers = post(url, token, host, query)
    try:
        payload = json.loads(raw)
    except ValueError:
        print(
            "%-24s status=%s ct=%s cl=%s non_json=%d"
            % (label, status, headers.get("Content-Type"), headers.get("Content-Length"), len(raw))
        )
        return
    data = payload.get("data")
    schema = (data or {}).get("__schema") if isinstance(data, dict) else None
    types = (schema or {}).get("types") or []
    node = data.get("__type") if isinstance(data, dict) else None
    print(
        "%-24s status=%s ct=%s cl=%s top=%s type_count=%d type_field_count=%s errors=%s"
        % (
            label,
            status,
            headers.get("Content-Type"),
            headers.get("Content-Length"),
            sorted(payload.keys()),
            len(types),
            len(node.get("fields") or []) if isinstance(node, dict) else "-",
            json.dumps(payload.get("errors"))[:170] if payload.get("errors") else "-",
        )
    )


def census(url, token, host):
    _, raw, _ = post(url, token, host, CENSUS)
    try:
        return json.dumps(json.loads(raw).get("data"))[:120]
    except ValueError:
        return "non_json"


def port_token():
    try:
        with open(PORT_TOKEN_FILE) as handle:
            token = json.load(handle).get("token")
    except Exception as error:  # noqa: BLE001
        print("PORT_TOKEN_MISSING %s" % type(error).__name__)
        return None
    if not token:
        print("PORT_TOKEN_EMPTY")
        return None
    print("PORT_TOKEN_LEN=%d" % len(token))
    return token


def main():
    with open(REF_TOKEN_FILE) as handle:
        ref = json.load(handle)
    host = urllib.parse.urlsplit(ref["origin"]).netloc

    print("REF_CENSUS_BEFORE=%s" % census(REF_ORIGIN + "/metadata", ref["token"], host))
    print("REF_TOKEN_LEN=%d" % len(ref["token"]))
    brief("ref/metadata __schema", REF_ORIGIN + "/metadata", ref["token"], host, SCHEMA_DOC)
    brief("ref/metadata __type", REF_ORIGIN + "/metadata", ref["token"], host, TYPE_DOC)
    brief("ref/graphql __schema", REF_ORIGIN + "/graphql", ref["token"], host, SCHEMA_DOC)
    brief("ref/graphql __type", REF_ORIGIN + "/graphql", ref["token"], host, TYPE_DOC)
    brief("ref/metadata anon", REF_ORIGIN + "/metadata", None, host, SCHEMA_DOC)
    brief("ref/graphql anon", REF_ORIGIN + "/graphql", None, host, SCHEMA_DOC)
    print("REF_CENSUS_AFTER=%s" % census(REF_ORIGIN + "/metadata", ref["token"], host))

    token = port_token()
    if not token:
        print("PORT_SIGNED_IN=0 - the port legs below carry no token")
    brief("port/metadata __schema", PORT_ORIGIN + "/metadata", token, None, SCHEMA_DOC)
    brief("port/metadata __type", PORT_ORIGIN + "/metadata", token, None, TYPE_DOC)
    brief("port/graphql __schema", PORT_ORIGIN + "/graphql", token, None, SCHEMA_DOC)
    brief("port/graphql anon", PORT_ORIGIN + "/graphql", None, None, SCHEMA_DOC)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
