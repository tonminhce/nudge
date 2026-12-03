#!/usr/bin/env python3
"""Capture the /metadata answer for every AI root this lane re-routed into crate::ai::dispatch.

The routing change is only observable on the wire: while a root sits behind the stub responder it
answers its declared default with no errors, and once it reaches ai::dispatch the same document is
answered by the AI module's own gate. Every case here is therefore an invalid-by-construction
payload, so it can neither write a thread row nor start a run on either side:

  * the chat family passes a non-UUID id, which ai::chat::argument_uuid rejects before any lookup;
  * createChatThread passes a channelId no workspace owns, which assert_channel_supported answers
    CHAT_CHANNEL_NOT_FOUND instead of reaching create_thread_row;
  * the agent family passes input:{}, which fails after the flag gate on the port and fails the
    reference's required-field validation, so neither side runs a generation.

chatThread is included as the invariant: it already reached ai::dispatch, so its answer must not
move between the two port builds. agentRuns, aiChatUsage and onAgentChatEvent are the controls that
must keep answering exactly as before, because they have no ai::dispatch arm. The subscription
control also records the response framing, since metadata/api.rs answers it outside dispatch.

runAgent, generate and stopGenerate get a second, port-only pass with a payload that satisfies the
declared input object. Their first pass is answered by the HTTP-edge input validation on both
builds, which hides the routing change; the second pass reaches the handler, where runAgent and
generate stop inside the AI module's own guards and stopGenerate publishes on a run channel nothing
subscribes to. That pass is never sent to the reference, which is read-only.

Usage:
  python3 rust/parity/ai/probe-routing-2026-12-03.py <out.json> \
      <label> <token-file> <origin> [<label> <token-file> <origin> ...]
"""

import json
import sys
import urllib.error
import urllib.request

CHANNEL = "11111111-1111-1111-1111-111111111111"

RUN_ID = "11111111-1111-1111-1111-111111111111"

# (name, document, port_only). The three agent roots are input-validated at the HTTP edge before any
# root handler runs, so the payload above cannot distinguish the stub responder from the AI module on
# either build. These port-only variants satisfy the declared input object so the answer comes from
# the handler itself: runAgent and generate stop inside the AI module's own argument guards, and
# stopGenerate publishes to a run channel no process is listening on. They are never sent to the
# reference, which is read-only.
CASES = [
    ("chatThread", 'query { chatThread(id: "not-a-uuid") { __typename } }', False),
    (
        "createChatThread",
        'mutation { createChatThread(channelId: "%s") { __typename } }' % CHANNEL,
        False,
    ),
    ("openDirectMessage", 'mutation { openDirectMessage(workspaceMemberId: "not-a-uuid") }', False),
    (
        "sendChatMessage",
        'mutation { sendChatMessage(threadId: "not-a-uuid", text: "probe", '
        'messageId: "not-a-uuid") { __typename } }',
        False,
    ),
    (
        "retryChatMessage",
        'mutation { retryChatMessage(threadId: "not-a-uuid") { __typename } }',
        False,
    ),
    ("stopAgentChatStream", 'mutation { stopAgentChatStream(threadId: "not-a-uuid") }', False),
    ("runAgent", "mutation { runAgent(input: {}) { __typename } }", False),
    ("generate", "mutation { generate(input: {}) { __typename } }", False),
    ("stopGenerate", "mutation { stopGenerate(input: {}) }", False),
    ("agentRuns", "query { agentRuns { __typename } }", False),
    ("aiChatUsage", "query { aiChatUsage { __typename } }", False),
    ("onAgentChatEvent", "subscription { onAgentChatEvent { __typename } }", False),
    (
        "runAgent-input",
        'mutation { runAgent(input: {agentUniversalIdentifier: "%s", input: []}) { __typename } }'
        % RUN_ID,
        True,
    ),
    ("generate-input", "mutation { generate(input: {input: []}) { __typename } }", True),
    ("stopGenerate-input", 'mutation { stopGenerate(input: {runId: "not-a-uuid"}) }', True),
]

ROUTED = [
    "createChatThread",
    "openDirectMessage",
    "sendChatMessage",
    "retryChatMessage",
    "stopAgentChatStream",
    "runAgent-input",
    "generate-input",
    "stopGenerate-input",
]


def request_target(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        port = host.split(":", 1)[1] if ":" in host else "80"
        return f"http://127.0.0.1:{port}", host
    return origin, None


def post(url, token, host, document):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    body = json.dumps({"query": document}).encode()
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            content_type = response.headers.get("content-type")
            if content_type and "json" not in content_type:
                return response.status, {
                    "_contentType": content_type,
                    "_note": "non-JSON framing, body not read",
                }
            return response.status, decode(content_type, response.read(4096))
    except urllib.error.HTTPError as error:
        return error.code, decode(error.headers.get("content-type"), error.read()[:400])
    except Exception as error:  # transport failure is a result, not a crash
        return 0, {"_transport": str(error)[:300]}


def decode(content_type, raw):
    text = raw.decode("utf8", "replace")
    try:
        return json.loads(text)
    except Exception:
        return {"_contentType": content_type, "_body": text[:400]}


def stub_shape(name, body):
    node = ((body.get("data") or {}).get(name))
    if not isinstance(node, dict):
        return node is not None and not node
    return list(node.keys()) == ["__typename"]


def main():
    out_path = sys.argv[1]
    sides = []
    argv = sys.argv[2:]
    for index in range(0, len(argv), 3):
        label, token_file, origin = argv[index : index + 3]
        with open(token_file) as handle:
            token = json.load(handle)["token"]
        base, host = request_target(origin)
        rows = {}
        for name, document, port_only in CASES:
            if port_only and label.startswith("reference"):
                continue
            status, body = post(base + "/metadata", token, host, document)
            root = name.replace("-input", "")
            rows[name] = {
                "document": document,
                "portOnly": port_only,
                "http": status,
                "body": body,
                "dataIsNull": (body.get("data") is None) if "data" in body else None,
                "isStubTypenameOnly": stub_shape(root, body),
            }
        sides.append({"label": label, "origin": origin, "cases": rows})

    report = {"sides": sides, "comparison": {}}
    if len(sides) >= 2:
        before, after = sides[0], sides[1]
        for name, _, _ in CASES:
            if name not in before["cases"] or name not in after["cases"]:
                continue
            report["comparison"][name] = {
                "beforeWasStubOnly": before["cases"][name]["isStubTypenameOnly"],
                "afterAnswersErrors": bool(after["cases"][name]["body"].get("errors")),
                "moved": before["cases"][name]["body"] != after["cases"][name]["body"],
                "expectedToMove": name in ROUTED,
            }

    with open(out_path, "w") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)

    for side in sides:
        print("%s %s" % (side["label"], side["origin"]))
        for name, _, _ in CASES:
            row = side["cases"].get(name)
            if row is None:
                continue
            codes = [
                (error.get("extensions") or {}).get("code") or error.get("code")
                for error in (row["body"].get("errors") or [])
            ]
            print(
                "  %-20s http=%-3s stubOnly=%-5s errors=%s%s"
                % (
                    name,
                    row["http"],
                    row["isStubTypenameOnly"],
                    ",".join(str(code) for code in codes) or "-",
                    "" if not codes else " | " + str(row["body"]["errors"][0].get("message"))[:70],
                )
            )
    if len(sides) >= 2:
        unexpected = [
            name
            for name, row in report["comparison"].items()
            if row["moved"] != row["expectedToMove"]
        ]
        print("moved_but_not_expected_or_vice_versa=%s" % (unexpected or "none"))


if __name__ == "__main__":
    main()
