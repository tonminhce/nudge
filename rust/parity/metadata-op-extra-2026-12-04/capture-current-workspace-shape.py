#!/usr/bin/env python3
"""Two-sided shape capture for `currentWorkspace`, the one `op-extra` root with no frontend caller.

The row cannot be closed from this lane: the port declares `currentWorkspace` on BOTH planes and only the
core registration is port-only, so the close is a drop in `query/entry/graphql.rs`. What this lane owes the
fold is proof that the metadata plane already answers the reference's shape, so the drop needs no caller
move. The metadata plane refuses `__schema` but serves `__type`, which is how both field sets are read.

Read-only legs: one `__type` per plane and one `currentWorkspace { ... }` selection per plane, and the
reference's row census printed around them.
"""

import json
import urllib.error
import urllib.parse
import urllib.request

REF_ORIGIN = "http://127.0.0.1:3001"
REF_TOKEN_FILE = "/tmp/mc-av-ref-token.json"
PORT_ORIGIN = "http://127.0.0.1:3097"
PORT_TOKEN_FILE = "/tmp/mc-port-3097-token.json"

WORKSPACE_FIELDS = [
    "id",
    "displayName",
    "domainName",
    "inviteHash",
    "logo",
    "locale",
    "activationTime",
    "createdAt",
    "updatedAt",
    "workspaceCustomUrl",
]
TYPE_DOC = 'query { __type(name: "Workspace") { name kind fields { name } } }'
CENSUS = "query { objectRecordCounts { totalCount } }"


def load_token(path):
    try:
        with open(path) as handle:
            payload = json.load(handle)
    except Exception as error:  # noqa: BLE001
        return None, "%s" % type(error).__name__
    return payload.get("token"), "ok"


def post(url, token, host, query):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    if host:
        headers["Host"] = host
    request = urllib.request.Request(
        url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()
    except Exception as error:  # noqa: BLE001
        return "ERR-" + type(error).__name__, b"{}"


def field_names(label, url, token, host):
    status, raw = post(url, token, host, TYPE_DOC)
    try:
        node = (json.loads(raw).get("data") or {}).get("__type")
    except ValueError:
        print("%-26s status=%s non_json" % (label, status))
        return None
    if not isinstance(node, dict):
        print("%-26s status=%s no_type_node" % (label, status))
        return None
    names = sorted((field.get("name") or "") for field in node.get("fields") or [])
    print("%-26s status=%s field_count=%d" % (label, status, len(names)))
    return names


def answer(label, url, token, host, fields):
    selection = " ".join(fields)
    status, raw = post(url, token, host, "query { currentWorkspace { %s } }" % selection)
    try:
        payload = json.loads(raw)
    except ValueError:
        print("%-26s status=%s non_json=%d" % (label, status, len(raw)))
        return None
    error = (payload.get("errors") or [None])[0]
    node = (payload.get("data") or {}).get("currentWorkspace")
    print(
        "%-26s status=%s keys=%s error=%s"
        % (
            label,
            status,
            sorted(node.keys()) if isinstance(node, dict) else node,
            json.dumps(error.get("message"))[:120] if error else "-",
        )
    )
    return node


def main():
    ref, ref_state = load_token(REF_TOKEN_FILE)
    port, port_state = load_token(PORT_TOKEN_FILE)
    host = urllib.parse.urlsplit(ref or REF_ORIGIN).netloc if ref else None
    print("REF_TOKEN=%s len=%s PORT_TOKEN=%s len=%s" % (ref_state, len(ref or ""), port_state, len(port or "")))
    _, census_before = post(REF_ORIGIN + "/metadata", ref, host, CENSUS)
    print("REF_CENSUS_BEFORE=%s" % census_before[:90])

    ref_fields = field_names("ref/metadata Workspace", REF_ORIGIN + "/metadata", ref, host)
    port_fields = field_names("port/metadata Workspace", PORT_ORIGIN + "/metadata", port, None)
    if ref_fields and port_fields:
        only_ref = sorted(set(ref_fields) - set(port_fields))
        only_port = sorted(set(port_fields) - set(ref_fields))
        print("FIELD_COUNT ref=%d port=%d" % (len(ref_fields), len(port_fields)))
        print("ONLY_IN_REFERENCE=%d %s" % (len(only_ref), json.dumps(only_ref)[:600]))
        print("ONLY_IN_PORT=%d %s" % (len(only_port), json.dumps(only_port)[:600]))

    ref_answer = answer("ref/metadata current", REF_ORIGIN + "/metadata", ref, host, WORKSPACE_FIELDS)
    port_answer = answer("port/metadata current", PORT_ORIGIN + "/metadata", port, None, WORKSPACE_FIELDS)
    if isinstance(ref_answer, dict) and isinstance(port_answer, dict):
        mismatched = [
            key
            for key in sorted(set(ref_answer) & set(port_answer))
            if type(ref_answer[key]) is not type(port_answer[key])
        ]
        print("VALUE_TYPE_MISMATCHES=%s" % json.dumps(mismatched))
        print("REF_NULLS=%s PORT_NULLS=%s" % (
            json.dumps([k for k, v in (ref_answer or {}).items() if v is None]),
            json.dumps([k for k, v in (port_answer or {}).items() if v is None]),
        ))

    _, census_after = post(REF_ORIGIN + "/metadata", ref, host, CENSUS)
    print("REF_CENSUS_AFTER=%s" % census_after[:90])
    print("CURRENT_WORKSPACE_RC=0")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
