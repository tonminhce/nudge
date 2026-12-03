#!/usr/bin/env python3
"""Baseline capture of the CORE plane on the build already served by :3000 (main).

Proves the before-state of seam #203 over the real HTTP route, so the lane's after-state
(port-core-seam.json, served from feature/toolcall-seam on a private port) is comparable
against the same legs. Read-only: every probe is a refusal, an unresolvable id, or __typename.

Usage: python3 rust/parity/toolcall-seam/capture-main-baseline.py
Requires a live token file at /tmp/toolcall-seam-3000-token.json (minted through
/auth/login-token + /auth/tokens against workspace 225e7928-607e-438c-b6c2-950a7b675206).
"""

import json
import urllib.error
import urllib.request

ORIGIN = "http://127.0.0.1:3000"
LEGS = [
    ("baseline-mutation-typename", "mutation { __typename }"),
    ("baseline-query-typename", "query { __typename }"),
    ("baseline-answer-root-on-core", "mutation { answerToolCall { streamId } }"),
    ("baseline-chat-sibling-on-core", "mutation { createChatThread { id } }"),
    ("baseline-stop-sibling-on-core", "mutation { stopAgentChatStream(threadId: \"00000000-0000-0000-0000-000000000000\") { id } }"),
    ("baseline-upload-root-on-core", "mutation { abortFileUpload(fileId: \"00000000-0000-0000-0000-000000000000\") }"),
]
# Single-root documents: the port's core plane refuses a multi-root query (UI_PARITY.md:5060).
COUNTS = {
    "agentChatThreads": "{ agentChatThreads { totalCount } }",
    "agentMessages": "{ agentMessages { totalCount } }",
    "agentTurns": "{ agentTurns { totalCount } }",
}


def read_counts(token):
    snapshot = {}
    for label, query in COUNTS.items():
        status, body = post("/graphql", {"query": query}, token)
        snapshot[label] = {
            "http": status,
            "totalCount": (((body.get("data") or {}).get(label) or {}).get("totalCount")),
            "errors": [e.get("message") for e in (body.get("errors") or [])],
        }
    return snapshot


def post(path, body, token=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(
        ORIGIN + path, data=json.dumps(body).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        return error.code, json.loads(error.read().decode("utf8", "replace"))


def main():
    creds = json.load(open("/tmp/toolcall-seam-3000-token.json"))
    token = creds["token"]
    out = {"side": "port", "build": "main as served by :3000", "origin": ORIGIN, "cases": {}}
    out["counts"] = read_counts(token)
    for name, query in LEGS:
        status, body = post("/graphql", {"query": query}, token)
        out["cases"][name] = {
            "http": status,
            "query": query,
            "data": body.get("data"),
            "errors": [
                {
                    "code": (e.get("extensions") or {}).get("code"),
                    "message": e.get("message"),
                    "locations": e.get("locations"),
                }
                for e in (body.get("errors") or [])
            ],
        }
    out["countsAfter"] = read_counts(token)
    path = "/tmp/toolcall-seam-main-baseline.json"
    json.dump(out, open(path, "w"), indent=1, sort_keys=True)
    print(path)
    for name, case in out["cases"].items():
        print("%-32s data=%s %s" % (name, json.dumps(case["data"])[:40],
              [e["message"][:78] for e in case["errors"]]))
    print("read-only:", out["counts"] == out["countsAfter"])


if __name__ == "__main__":
    main()
