#!/usr/bin/env python3
"""Capture how the reference Twenty /metadata plane answers a root field under the
wrong operation type, plus the authoritative root-name -> operation-kind table.

Read-only: the misplaced-root documents cannot execute (they fail validation), and the
correct-kind mutation control omits the required argument so it also fails before writing.
"""

import json
import os
import sys
import urllib.error
import urllib.request
from collections import OrderedDict

REF_METADATA = os.environ.get("OPERATION_KIND_ORIGIN", "http://127.0.0.1:3001/metadata")
REF_HOST = os.environ.get(
    "OPERATION_KIND_HOST", "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
)
SKIP_INTROSPECTION = os.environ.get("OPERATION_KIND_SKIP_INTROSPECTION") == "1"

ROOT_DOC = (
    "query($n:String!){ __type(name:$n){ name kind fields(includeDeprecated: true)"
    "{ name type { kind name ofType { kind name ofType { kind name } } } } } }"
)

PROBES = OrderedDict(
    [
        (
            "mutation-root-inside-query",
            {
                "query": "query { createOneObject { id } }",
                "note": "the port answers this; the reference declares createOneObject under Mutation only",
            },
        ),
        (
            "query-root-inside-mutation",
            {
                "query": "mutation { getView { id } }",
                "note": "the port answers this; the reference declares getView under Query only",
            },
        ),
        (
            "subscription-root-inside-query",
            {
                "query": "query { onEventSubscription { eventStreamId } }",
                "note": "the port answers this; the reference declares onEventSubscription under Subscription only",
            },
        ),
        (
            "subscription-root-inside-mutation",
            {
                "query": "mutation { exportRecords { id } }",
                "note": "the port answers this; the reference declares exportRecords under Subscription only",
            },
        ),
        (
            "query-root-inside-subscription",
            {
                "query": "subscription { getView { id } }",
                "note": "the reference declares getView under Query only",
            },
        ),
        (
            "mutation-root-inside-subscription",
            {
                "query": "subscription { createOneObject { id } }",
                "note": "the reference declares createOneObject under Mutation only",
            },
        ),
        (
            "control-query-root-under-query",
            {
                "query": "query { getView { id } }",
                "note": "right kind, read-only root",
            },
        ),
        (
            "control-mutation-root-under-mutation",
            {
                "query": "mutation { createOneObject { id } }",
                "note": "right kind; the required data argument is omitted so validation rejects it before any write",
            },
        ),
        (
            "control-subscription-root-under-subscription",
            {
                "query": "subscription { onEventSubscription { eventStreamId } }",
                "note": "right kind, no eventStreamId argument so it stops before the stream opens",
            },
        ),
        (
            "reference-only-subscription-root-event-logs-live",
            {
                "query": "subscription { eventLogsLive { __typename } }",
                "note": "the reference declares this subscription root, the port registers it as a stub only",
            },
        ),
        (
            "reference-only-subscription-root-logic-function-logs",
            {
                "query": "subscription { logicFunctionLogs { __typename } }",
                "note": "same class as eventLogsLive",
            },
        ),
        (
            "reference-only-subscription-root-on-agent-chat-event",
            {
                "query": "subscription { onAgentChatEvent { __typename } }",
                "note": "same class as eventLogsLive",
            },
        ),
        (
            "control-subscription-name-as-query-typename",
            {
                "query": "query { __typename }",
                "note": "baseline: a root that exists under every kind answers normally",
            },
        ),
        (
            "unknown-name-under-query",
            {
                "query": "query { definitlyNotARootField { id } }",
                "note": "baseline wording for a name the reference never declares",
            },
        ),
        (
            "misplaced-root-plus-unknown-argument",
            {
                "query": 'mutation { getView(id: "00000000-0000-0000-0000-000000000000") { id } }',
                "note": "two validation problems in one document: does the reference report only "
                        "the placement or the placement plus the argument?",
            },
        ),
        (
            "misplaced-root-plus-missing-required-argument",
            {
                "query": "query { createOneObject(input: {}) { id } }",
                "note": "placement error alongside a required-argument error",
            },
        ),
        (
            "misplaced-root-plus-unknown-field-in-selection",
            {
                "query": "mutation { getView { definitlyNotAField } }",
                "note": "placement error alongside an unknown sub-field error",
            },
        ),
    ]
)


def post(document, token):
    headers = {
        "Content-Type": "application/json",
        "Host": REF_HOST,
        "Authorization": "Bearer " + token,
    }
    request = urllib.request.Request(
        REF_METADATA, data=json.dumps(document).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf-8", "replace")
        try:
            return error.code, json.loads(raw)
        except ValueError:
            return error.code, {"_raw": raw[:500]}
    except Exception as exc:
        return 0, {"_transport": str(exc)[:300]}


def root_fields(name, token):
    status, body = post({"query": ROOT_DOC, "variables": {"n": name}}, token)
    node = ((body.get("data") or {}).get("__type")) or {}
    out = OrderedDict()
    for field in node.get("fields") or []:
        text = field.get("type") or {}
        rendered = text.get("name")
        if not rendered and text.get("ofType"):
            inner = text["ofType"]
            rendered = (inner.get("name") or (inner.get("ofType") or {}).get("name"))
            if inner.get("kind") == "LIST":
                rendered = "[" + (rendered or "") + "]"
            if text.get("kind") == "NON_NULL":
                rendered = (rendered or "") + "!"
        out[field["name"]] = rendered
    return status, out, body.get("errors")


def main():
    creds_path = sys.argv[1] if len(sys.argv) > 1 else "/tmp/ref-token-creds.json"
    with open(creds_path, "r", encoding="utf-8") as handle:
        token = json.load(handle)["token"]

    results = OrderedDict()
    for case, document in PROBES.items():
        status, body = post({"query": document["query"]}, token)
        results[case] = {
            "request": document["query"],
            "note": document["note"],
            "httpStatus": status,
            "response": body,
        }
        print("%-45s http=%s errors=%s" % (case, status, len(body.get("errors") or [])))

    extra_body_status, extra_body = post(
        {"query": "query { __typename }", "note": "an unexpected request-body parameter"}, token
    )
    results["unexpected-body-parameter"] = {
        "request": 'body {"query":"query { __typename }","note":"..."}',
        "note": "recorded incidentally: the reference validates the request body before the document",
        "httpStatus": extra_body_status,
        "response": extra_body,
    }

    kind_table = OrderedDict()
    if SKIP_INTROSPECTION:
        artifact = OrderedDict(
            [
                ("plane", "metadata"),
                ("reference", REF_METADATA),
                ("referenceHost", REF_HOST or None),
                ("readOnly", True),
                ("probes", results),
                ("note", "the target serves no introspection on /metadata, so the kind table "
                         "comes from the reference capture"),
            ]
        )
        with open(sys.argv[2], "w", encoding="utf-8") as handle:
            json.dump(artifact, handle, indent=1)
            handle.write("\n")
        print("wrote", sys.argv[2])
        return

    for kind in ("Query", "Mutation", "Subscription"):
        status, fields, errors = root_fields(kind, token)
        kind_table[kind] = fields
        print("roots/%-13s http=%s count=%s" % (kind, status, len(fields)))
        if errors:
            kind_table[kind + "Errors"] = errors

    shared = None
    for kind in ("Query", "Mutation", "Subscription"):
        names = set(kind_table[kind])
        shared = names if shared is None else shared & names
    for kind in ("Query", "Mutation", "Subscription"):
        kind_table[kind] = OrderedDict(sorted(kind_table[kind].items()))

    artifact = OrderedDict(
        [
            ("plane", "metadata"),
            ("reference", REF_METADATA),
            ("referenceHost", REF_HOST),
            ("readOnly", True),
            ("probes", results),
            ("referenceRootKinds", kind_table),
            ("namesDeclaredUnderSeveralKinds", sorted(shared)),
        ]
    )
    out_path = sys.argv[2] if len(sys.argv) > 2 else "rust/parity/backend/metadata-operation-kind-2026-12-02.json"
    with open(out_path, "w", encoding="utf-8") as handle:
        json.dump(artifact, handle, indent=1)
        handle.write("\n")
    print("wrote", out_path)


if __name__ == "__main__":
    main()
