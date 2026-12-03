#!/usr/bin/env python3
"""Two-plane answer capture for the implemented AI roots (tracker #196).

Two probe modes:

  --exec full      arguments are well-formed and point at ids that do not exist, so each
                   resolver runs and fails its own gate. Used against the port. The AI row
                   counts are snapshotted before and after so any persisted row is visible.
  --exec declared  no runnable argument set: required args are omitted, or the selection
                   names a field that cannot exist. The document is rejected in the GraphQL
                   validation phase, so no resolver body ever executes. Used against the
                   read-only reference: it still distinguishes "root not published on this
                   plane" (Cannot query field) from "root published, document rejected".

  --exec quoted    same documents, but each enum literal is sent as a quoted string, which GraphQL
                   validation rejects. Used to compare the rejection wording between the two sides.

Usage: python3 probe-ai-roots.py <creds.json> <out.json> [--exec full|declared|quoted] [--roots a,b] [plane ...]
"""
import json
import sys
import urllib.error
import urllib.request
import uuid

MISSING = "e0000000-0000-4000-8000-000000000000"

# root -> (operation, full args, selection, stub default, declared-mode arguments+selection)
ROOTS = {
    "chatThread": (
        "query",
        'id: "%s"' % MISSING,
        "__typename id",
        {"__typename": "AgentChatThread"},
        "{ __nuke }",
    ),
    "createChatThread": (
        "mutation",
        'channelId: "%s"' % uuid.uuid4(),
        "__typename id",
        {"__typename": "AgentChatThread"},
        "{ __nuke }",
    ),
    "openDirectMessage": ("mutation", 'workspaceMemberId: "%s"' % MISSING, "", "", ""),
    "sendChatMessage": (
        "mutation",
        'threadId: "%s", messageId: "%s", text: "probe"' % (uuid.uuid4(), uuid.uuid4()),
        "__typename",
        {"__typename": "SendChatMessageResult"},
        "",
    ),
    "retryChatMessage": (
        "mutation",
        'threadId: "%s"' % uuid.uuid4(),
        "__typename",
        {"__typename": "SendChatMessageResult"},
        "",
    ),
    "stopAgentChatStream": ("mutation", 'threadId: "%s"' % uuid.uuid4(), "", False, ""),
    "runAgent": (
        "mutation",
        'input: { agentUniversalIdentifier: "%s", messages: [{ role: user, content: "x" }] }'
        % uuid.uuid4(),
        "__typename",
        {"__typename": "RunAgentResult"},
        "(input: {}) { __nuke }",
    ),
    "generate": (
        "mutation",
        'input: { input: [{ role: user, content: "x" }] }',
        "__typename",
        {"__typename": "GenerateResult"},
        "(input: {}) { __nuke }",
    ),
    "stopGenerate": ("mutation", 'input: { runId: "%s" }' % uuid.uuid4(), "", False, "(input: {})"),
}

COUNTS = "query { agentChatThreads { totalCount } agentMessages { totalCount } agentTurns { totalCount } }"


def split(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[-1], host
    return origin, None


def post(base, token, plane, query, host=None):
    body = {"query": query}
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    if host:
        headers["host"] = host
    request = urllib.request.Request(
        base + plane, data=json.dumps(body).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        try:
            return error.code, json.loads(error.read().decode())
        except Exception:
            return error.code, {"_raw": "unparseable"}
    except Exception as error:
        return 0, {"_transport": str(error)[:200]}


def classify(root, stub, body):
    errors = body.get("errors") or []
    data = body.get("data")
    node = (data or {}).get(root) if isinstance(data, dict) else None
    messages = " | ".join((error.get("message") or "") for error in errors)
    return {
        "stubAnswer": not errors and node is not None and _is_stub(node, stub),
        "publishedOnPlane": ('Cannot query field "%s"' % root) not in messages,
        "dataNode": node,
        "errors": [
            {
                "message": (error.get("message") or "")[:200],
                "code": (error.get("extensions") or {}).get("code"),
                "subCode": (error.get("extensions") or {}).get("subCode"),
                "keys": sorted((error.get("extensions") or {}).keys()),
            }
            for error in errors
        ],
        "keys": sorted(body.keys()),
    }


def _is_stub(node, stub):
    if node == stub:
        return True
    if isinstance(stub, dict) and isinstance(node, dict):
        return node.get("__typename") == stub.get("__typename") and all(
            value is None for key, value in node.items() if key != "__typename"
        )
    return False


def build_query(root, mode):
    operation, full_args, fields, _stub, declared = ROOTS[root]
    if mode == "declared":
        head = ("%s %s" % (root, declared)) if declared else root
    else:
        head = "%s(%s)" % (root, full_args)
        if mode == "quoted":
            head = head.replace("role: user", 'role: "user"')
        if fields:
            head += " { %s }" % fields
    return "%s { %s }" % (operation, head)


def main():
    args = [a for a in sys.argv[1:]]
    mode = "full"
    if "--exec" in args:
        index = args.index("--exec")
        mode = args[index + 1]
        del args[index : index + 2]
    wanted = None
    if "--roots" in args:
        index = args.index("--roots")
        wanted = args[index + 1].split(",")
        del args[index : index + 2]
    creds_path = args[0] if args else "/tmp/mc196-pre-token.json"
    out_path = args[1] if len(args) > 1 else "rust/parity/meta-converge/probe-ai-roots.json"
    planes = args[2:] or ["/metadata", "/graphql"]
    roots = wanted or list(ROOTS)

    creds = json.load(open(creds_path))
    base, host = split(creds["origin"])
    token = creds["token"]
    result = {
        "mode": mode,
        "roots": roots,
        "creds": creds_path,
        "origin": creds["origin"],
        "workspaceId": creds.get("workspaceId"),
        "planes": {},
    }
    for plane in planes:
        _st, counts_before = post(base, token, plane, COUNTS, host)
        verdicts = {}
        for root in roots:
            stub = ROOTS[root][3]
            query = build_query(root, mode)
            status, body = post(base, token, plane, query, host)
            verdict = classify(root, stub, body)
            verdict["http"] = status
            verdict["query"] = query
            verdict["stubDefault"] = stub
            verdict["raw"] = body
            verdicts[root] = verdict
        _st, counts_after = post(base, token, plane, COUNTS, host)
        result["planes"][plane] = {
            "countsBefore": counts_before,
            "countsAfter": counts_after,
            "wroteRows": counts_before != counts_after,
            "roots": verdicts,
        }
    json.dump(result, open(out_path, "w"), indent=1, sort_keys=True)

    for plane, leg in result["planes"].items():
        print("== %s (wroteRows=%s)" % (plane, leg["wroteRows"]))
        for root, verdict in leg["roots"].items():
            print(
                "  %-21s http=%s published=%s stub=%s errors=%s data=%s"
                % (
                    root,
                    verdict["http"],
                    verdict["publishedOnPlane"],
                    verdict["stubAnswer"],
                    json.dumps(verdict["errors"])[:130],
                    json.dumps(verdict["dataNode"])[:50],
                )
            )
    print("wrote", out_path)


if __name__ == "__main__":
    main()
