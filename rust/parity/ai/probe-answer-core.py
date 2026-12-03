#!/usr/bin/env python3
"""Probe the core-plane /graphql contract for answerToolCall on one origin.

Read-only: every case either fails validation, fails the resolver's own input
checks, or names a thread id that does not exist, so the reference workspace is
never written. Usage:

    python3 probe-answer-core.py ORIGIN TOKEN_FILE HOST_TEMPLATE OUT.json

TOKEN_FILE is a JSON object holding an access token; it is read, never printed.
"""
import json
import sys
import urllib.error
import urllib.request
import uuid

CASES = [
    (
        "lit-unknown-thread",
        'mutation { answerToolCall(input: {threadId: "__TID__", toolCallId: "call-1", '
        'response: {selectedOptionIndices: [1]}}) { streamId } }',
        None,
    ),
    (
        "var-input",
        "mutation ($input: AnswerToolCallInput!) { answerToolCall(input: $input) { streamId } }",
        lambda: {
            "input": {
                "threadId": str(uuid.uuid4()),
                "toolCallId": "call-1",
                "response": {"selectedOptionIndices": [1]},
            }
        },
    ),
    ("missing-input", "mutation { answerToolCall { streamId } }", None),
    ("no-subfields", 'mutation { answerToolCall(input: {threadId: "__TID__", '
                     'toolCallId: "call-1", response: {}}) }', None),
    ("bogus-subfield", 'mutation { answerToolCall(input: {threadId: "__TID__", '
                       'toolCallId: "call-1", response: {}}) { bogus } }', None),
    ("flat-args", 'mutation { answerToolCall(threadId: "__TID__", toolCallId: "call-1", '
                  'response: {}) { streamId } }', None),
    ("query-kind", 'query { answerToolCall(input: {threadId: "__TID__", toolCallId: "call-1", '
                   'response: {}}) { streamId } }', None),
    ("null-input", "mutation { answerToolCall(input: null) { streamId } }", None),
    ("non-uuid-thread", 'mutation { answerToolCall(input: {threadId: "not-a-uuid", '
                        'toolCallId: "call-1", response: {}}) { streamId } }', None),
    ("empty-tool-call-id", 'mutation { answerToolCall(input: {threadId: "__TID__", '
                           'toolCallId: "", response: {}}) { streamId } }', None),
    ("non-object-response", 'mutation { answerToolCall(input: {threadId: "__TID__", '
                            'toolCallId: "call-1", response: "x"}) { streamId } }', None),
    ("number-thread-id", 'mutation { answerToolCall(input: {threadId: 5, toolCallId: "call-1", '
                         'response: {}}) { streamId } }', None),
    ("three-violations", 'mutation { answerToolCall(input: {threadId: "nope", toolCallId: "", '
                         'response: "x"}) { streamId } }', None),
]



def post(origin, token, host, body):
    request = urllib.request.Request(
        origin + "/graphql",
        data=json.dumps(body).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + token,
            "Host": host,
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=45) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        payload = error.read().decode()
        try:
            return error.code, json.loads(payload)
        except ValueError:
            return error.code, {"raw": payload[:400]}


def shape(body):
    errors = body.get("errors") or []
    return {
        "data": body.get("data"),
        "errors": [
            {
                "message": error.get("message"),
                "code": (error.get("extensions") or {}).get("code"),
                "subCode": (error.get("extensions") or {}).get("subCode"),
                "extensionKeys": sorted((error.get("extensions") or {}).keys()),
                "locations": error.get("locations"),
            }
            for error in errors
        ],
    }


def main():
    origin, token_file, host_template, out_path = sys.argv[1:5]
    token = json.load(open(token_file)).get("token")
    host = host_template.replace("{workspace}", json.load(open(token_file)).get("workspaceId", ""))
    results = {}
    for name, query, variables in CASES:
        thread_id = str(uuid.uuid4())
        body = {"query": query.replace("__TID__", thread_id)}
        if variables is not None:
            body["variables"] = variables()
        status, payload = post(origin, token, host, body)
        results[name] = {"http": status, **shape(payload)}
    for name, document in (
        ("mutationFields", '{ __schema { mutationType { fields { name } } } }'),
        ("answerToolCallInput", '{ __type(name: "AnswerToolCallInput") { name } }'),
        ("answerToolCallResult", '{ __type(name: "AnswerToolCallResult") { name } }'),
    ):
        status, payload = post(origin, token, host, {"query": document})
        results["introspection:" + name] = {"http": status, **shape(payload)}
    _, schema_body = post(
        origin, token, host, {"query": '{ __schema { mutationType { fields { name } } } }'}
    )
    mutation_fields = (
        ((schema_body.get("data") or {}).get("__schema") or {})
        .get("mutationType")
    ) or {}
    mutation_fields = mutation_fields.get("fields") or []
    _, input_body = post(
        origin, token, host, {"query": '{ __type(name: "AnswerToolCallInput") { name } }'}
    )
    _, result_body = post(
        origin, token, host, {"query": '{ __type(name: "AnswerToolCallResult") { name } }'}
    )
    results["introspection"] = {
        "http": 200,
        "mutationFieldCount": len(mutation_fields),
        "mutationHasAnswerToolCall": any(
            field.get("name") == "answerToolCall" for field in mutation_fields
        ),
        "mutationHasCreateFileUpload": any(
            field.get("name") == "createFileUpload" for field in mutation_fields
        ),
        "AnswerToolCallInput": (input_body.get("data") or {}).get("__type"),
        "AnswerToolCallResult": (result_body.get("data") or {}).get("__type"),
        "errors": shape(schema_body)["errors"],
    }
    json.dump(
        {"origin": origin, "plane": "core /graphql", "cases": results},
        open(out_path, "w"),
        indent=1,
        sort_keys=True,
    )
    print("cases", len(results))


if __name__ == "__main__":
    main()
