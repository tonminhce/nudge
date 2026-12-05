#!/usr/bin/env python3
"""Round two of the reference MCP capture: the gate's ORDER and the mcp arg shapes.

Round one (capture-reference-mcp-frames.py) proved the refusal exists and that a
validation error outranks it. This round measures the three things the port's
registry and stub dispatch must reproduce exactly:

(a) the introspection frame of `McpServerTool` (kind, name, field order) - the
    field ORDER differs from the port's alphabetical registry on purpose, so only
    the set is comparable; the recorded order here is the reference's declaration
    order and is kept for the report, not pinned.
(b) the validation messages that mention the new type: a bare `tools`, a scalar
    with a selection, and a near-miss field name (which tests whether the
    reference appends a "Did you mean" suggestion).
(c) the argument shape of every mcp root, plus the two mutations whose gate state
    round one left unobserved because validation fired first.
(d) the unauthenticated frame for `mcpServers`, which decides whether the port's
    gate has to run before or after the auth requirement.

Payloads stay invalid by construction: the create probe carries a zero
`applicationId` (a foreign key that cannot resolve) so even if the reference let
it past the gate no row can be written, and the row census around it proves that.

Usage: python3 capture-reference-mcp-validation.py <token-file> <out-dir>
"""
import json
import pathlib
import sys
import urllib.error
import urllib.request

ZERO = "00000000-0000-0000-0000-000000000000"
URL = "http://127.0.0.1:3001/metadata"


def post(host, token, query):
    headers = {"content-type": "application/json"}
    if host:
        headers["host"] = host
    if token:
        headers["authorization"] = "Bearer " + token
    req = urllib.request.Request(
        URL, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=45) as response:
            return json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        try:
            return json.loads(raw)
        except json.JSONDecodeError:
            return {"httpError": error.code, "body": raw[:300]}


def brief(answer):
    out = {}
    if "errors" in answer:
        out["errors"] = [
            {
                "message": e.get("message"),
                "extensions": {
                    k: v
                    for k, v in (e.get("extensions") or {}).items()
                    if k in ("code", "subCode", "userFriendlyMessage")
                },
            }
            for e in answer["errors"]
        ]
    if "data" in answer:
        out["data"] = answer["data"]
    if "httpError" in answer:
        out["httpError"] = answer["httpError"]
    return out


def main():
    cred = json.load(open(sys.argv[1]))
    out_dir = pathlib.Path(sys.argv[2])
    out_dir.mkdir(parents=True, exist_ok=True)
    host = cred["origin"].split("://", 1)[1]
    token = cred["token"]

    def call(query):
        return brief(post(host, token, query))

    # (a) the type frame, order included
    kind = call(
        '{ __type(name: "McpServerTool") { kind name specifiedByURL fields {'
        " name type { kind name ofType { kind name ofType { kind name } } }"
        " } interfaces { name } } }"
    )
    (out_dir / "ref-mcpserver-tool-kind.json").write_text(json.dumps(kind, indent=1) + "\n")

    # (b) validation messages that name the new type
    validations = {}
    for key, document in {
        "tools_bare": "query { mcpServers { tools } }",
        "tools_scalar_selection": "query { mcpServers { tools { name { x } } } }",
        "tools_near_miss": "query { mcpServers { tools { nam } } }",
        "tools_unknown_deep": "query { mcpServers { tools { zzzq } } }",
        "server_near_miss": "query { mcpServers { labl } }",
        "tool_input_schema_deep": "query { mcpServers { tools { inputSchema { x } } } }",
    }.items():
        validations[key] = {"document": document, "answer": call(document)}
    (out_dir / "ref-mcp-validation-frames.json").write_text(
        json.dumps(validations, indent=1) + "\n"
    )

    # (c) argument shape of the mcp roots straight from the reference's own schema
    shapes = {}
    for root_type in ("Query", "Mutation"):
        shapes[root_type] = brief(
            post(
                host,
                token,
                '{ __type(name: "%s") { fields { name args { name type { kind name ofType {'
                " kind name ofType { kind name } } } defaultValue } } } }" % root_type,
            )
        )
    mcp_shapes = {}
    for root_type, node in shapes.items():
        for field in ((node.get("data") or {}).get("__type") or {}).get("fields") or []:
            if "mcp" in field["name"].lower():
                mcp_shapes[root_type + "." + field["name"]] = field.get("args")
    (out_dir / "ref-mcp-arg-shapes.json").write_text(json.dumps(mcp_shapes, indent=1) + "\n")

    # create/update with well-formed shapes but values that cannot resolve
    gates = {}
    for key, document in {
        "create_valid_shape": (
            'mutation { createMcpServer(input: {name: "parity-probe", label: "parity probe",'
            ' url: "http://127.0.0.1:9/mcp", applicationId: "%s"}) { id } }' % ZERO
        ),
        "update_valid_shape": (
            'mutation { updateMcpServer(input: {id: "%s", updates: {label: "x"}}) { id } }' % ZERO
        ),
    }.items():
        gates[key] = {"document": document, "answer": call(document)}

    # (d) the gate with no credential at all
    gates["mcpServers_no_token"] = {
        "document": "query { mcpServers { id } }",
        "answer": brief(post(host, None, "query { mcpServers { id } }")),
    }
    (out_dir / "ref-mcp-gate-order-frames.json").write_text(json.dumps(gates, indent=1) + "\n")

    print("kind:", json.dumps(kind)[:180])
    print("tools_bare:", json.dumps(validations["tools_bare"]["answer"])[:200])
    print("near_miss:", json.dumps(validations["tools_near_miss"]["answer"])[:200])
    print("no_token:", json.dumps(gates["mcpServers_no_token"]["answer"])[:200])
    print("create:", json.dumps(gates["create_valid_shape"]["answer"])[:220])
    return 0


if __name__ == "__main__":
    sys.exit(main())
