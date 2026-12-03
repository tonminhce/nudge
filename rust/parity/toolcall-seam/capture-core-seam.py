#!/usr/bin/env python3
"""Two-sided capture of the core-plane answerToolCall registration seam (#203).

Legs:
  reference  http://127.0.0.1:3001  (STRICTLY READ-ONLY: every probe below either
             introspects or sends a payload that cannot mutate rows, and the AI row
             counts are snapshotted before and after to prove it)
  port       the nudge-server built from feature/toolcall-seam

Usage:
  python3 rust/parity/toolcall-seam/capture-core-seam.py reference
  python3 rust/parity/toolcall-seam/capture-core-seam.py port <origin> <token>
"""

import json
import sys
import urllib.error
import urllib.request

CASES = [
    (
        "core-executes-the-measured-input-object",
        'mutation { answerToolCall(input: {threadId: '
        '"00000000-0000-0000-0000-000000000000", toolCallId: "call-1", '
        'response: {selectedOptionIndices: [1]}}) { streamId } }',
        None,
    ),
    (
        "core-rejects-flat-arguments",
        'mutation { answerToolCall(threadId: "00000000-0000-0000-0000-000000000000", '
        'toolCallId: "call-1", response: {selectedOptionIndices: [1]}) { streamId } }',
        None,
    ),
    (
        "core-rejects-a-missing-input",
        "mutation { answerToolCall { streamId } }",
        None,
    ),
    (
        "core-rejects-an-unknown-input-field",
        'mutation { answerToolCall(input: {threadId: '
        '"00000000-0000-0000-0000-000000000000", toolCallId: "call-1", '
        'response: {}, bogus: 1}) { streamId } }',
        None,
    ),
    (
        "core-answers-a-variable-supplied-input",
        "mutation Answer($input: AnswerToolCallInput!) { answerToolCall(input: $input) "
        "{ streamId } }",
        {
            "input": {
                "threadId": "00000000-0000-0000-0000-000000000000",
                "toolCallId": "call-1",
                "response": {"selectedOptionIndices": [1]},
            }
        },
    ),
    (
        "core-rejects-the-root-on-a-query-operation",
        'query { answerToolCall(input: {threadId: '
        '"00000000-0000-0000-0000-000000000000", toolCallId: "call-1", '
        'response: {selectedOptionIndices: [1]}}) { streamId } }',
        None,
    ),
    (
        "core-rejects-an-unknown-selection-on-the-result",
        'mutation { answerToolCall(input: {threadId: '
        '"00000000-0000-0000-0000-000000000000", toolCallId: "call-1", '
        'response: {selectedOptionIndices: [1]}}) { bogusField } }',
        None,
    ),
    (
        "core-mutation-typename-view",
        "mutation { __typename }",
        None,
    ),
    (
        "core-query-typename-view",
        "query { __typename }",
        None,
    ),
    (
        "core-mutation-introspection-view",
        '{ __type(name: "Mutation") { fields { name } } }',
        None,
    ),
    (
        "core-input-type-introspection-view",
        '{ __type(name: "AnswerToolCallInput") { name kind } }',
        None,
    ),
    (
        "core-result-type-introspection-view",
        '{ __type(name: "AnswerToolCallResult") { name kind } }',
        None,
    ),
]

# Three separate single-root documents: the port's core plane refuses a multi-root query
# (tracked at UI_PARITY.md:5060), so one combined query would read as an absence of rows.
COUNTS = {
    "agentChatThreads": "{ agentChatThreads { totalCount } }",
    "agentMessages": "{ agentMessages { totalCount } }",
    "agentTurns": "{ agentTurns { totalCount } }",
}


def loopback(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[-1], host
    return origin, None


def post(url, token, host, query, variables):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    payload = {"query": query}
    if variables is not None:
        payload["variables"] = variables
    request = urllib.request.Request(
        url, data=json.dumps(payload).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        try:
            return error.code, json.loads(raw)
        except Exception:
            return error.code, {"_raw": raw[:400]}
    except Exception as error:
        return 0, {"_transport": str(error)[:200]}


def shape(body):
    errors = body.get("errors") or []
    return {
        "data": body.get("data"),
        "errors": [
            {
                "code": (e.get("extensions") or {}).get("code"),
                "subCode": (e.get("extensions") or {}).get("subCode"),
                "userFriendlyMessage": (e.get("extensions") or {}).get(
                    "userFriendlyMessage"
                ),
                "message": e.get("message"),
                "locations": e.get("locations"),
                "extensionKeys": sorted((e.get("extensions") or {}).keys()),
            }
            for e in errors
        ],
    }


def read_counts(origin, token, host):
    snapshot = {}
    for label, query in COUNTS.items():
        status, body = post(origin + "/graphql", token, host, query, None)
        snapshot[label] = {
            "http": status,
            "totalCount": (((body.get("data") or {}).get(label) or {}).get("totalCount")),
            "errors": [e.get("message") for e in (body.get("errors") or [])],
        }
    return snapshot


def mutation_names(body):
    fields = (((body.get("data") or {}).get("__type") or {}).get("fields")) or []
    return sorted(f["name"] for f in fields)


def main():
    side = sys.argv[1]
    if side == "reference":
        creds = json.load(open("/tmp/ref-token-creds.json"))
        origin, host = loopback(creds["origin"])
        token = creds["token"]
    else:
        origin, token = sys.argv[2], sys.argv[3]
        host = None

    out = {"plane": "core /graphql", "side": side, "origin": origin, "cases": {}}

    out["counts"] = read_counts(origin, token, host)

    for name, query, variables in CASES:
        status, body = post(origin + "/graphql", token, host, query, variables)
        entry = {"http": status}
        entry.update(shape(body))
        if name == "core-mutation-introspection-view":
            names = mutation_names(body)
            entry["mutationFieldCount"] = len(names)
            entry["answerToolCallDeclared"] = "answerToolCall" in names
            entry["createFileUploadDeclared"] = "createFileUpload" in names
        out["cases"][name] = entry

    out["countsAfter"] = read_counts(origin, token, host)

    path = "/tmp/toolcall-seam-%s.json" % side
    json.dump(out, open(path, "w"), indent=1, sort_keys=True)
    print(path)
    for name, entry in out["cases"].items():
        codes = [e["code"] or "?" for e in entry["errors"]]
        messages = [
            (e["message"] or "")[:70].replace("\n", " ") for e in entry["errors"][:1]
        ]
        print(
            "%-46s http=%s data=%s codes=%s %s"
            % (
                name,
                entry["http"],
                "null" if entry["data"] is None else "obj",
                codes,
                messages,
            )
        )


if __name__ == "__main__":
    main()
