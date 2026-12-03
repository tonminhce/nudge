#!/usr/bin/env python3
"""Existence probe for the AI runtime roots the 04173dd4 handover left unregistered.

Read-only by construction: every probe sends a mutation with an EMPTY selection and no
arguments, so the reference can only answer a validation refusal. Nothing can be written,
and the AI row counts are snapshotted before and after to prove it.

Usage:
  python3 rust/parity/toolcall-seam/capture-sibling-roots.py reference
  python3 rust/parity/toolcall-seam/capture-sibling-roots.py port <origin> <token>
"""

import json
import sys
import urllib.error
import urllib.request

CORE_ONLY = ["answerToolCall"]
# The reference refuses these three on core, but the port's CORE_ROOT_FIELDS keeps serving them.
PORT_EXTRA_ON_CORE = [
    "createFileUpload",
    "completeFileUpload",
    "abortFileUpload",
]
METADATA_ONLY = [
    "createChatThread",
    "openDirectMessage",
    "sendChatMessage",
    "retryChatMessage",
    "stopAgentChatStream",
    "runAgent",
    "generate",
    "stopGenerate",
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


def post(url, token, host, query):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(
        url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        try:
            return error.code, json.loads(raw)
        except Exception:
            return error.code, {"_raw": raw[:300]}
    except Exception as error:
        return 0, {"_transport": str(error)[:200]}


def read_counts(origin, token, host):
    snapshot = {}
    for label, query in COUNTS.items():
        status, body = post(origin + "/graphql", token, host, query)
        snapshot[label] = {
            "http": status,
            "totalCount": (((body.get("data") or {}).get(label) or {}).get("totalCount")),
            "errors": [e.get("message") for e in (body.get("errors") or [])],
        }
    return snapshot


def verdict(body):
    errors = body.get("errors") or []
    if not errors:
        return "EXECUTED", json.dumps(body.get("data"))[:120]
    first = errors[0]
    message = first.get("message") or ""
    absent = message.startswith("Cannot query field")
    code = (first.get("extensions") or {}).get("code")
    return ("ABSENT" if absent else "PRESENT"), "%s | %s" % (code, message[:110])


def main():
    side = sys.argv[1]
    if side == "reference":
        creds = json.load(open("/tmp/ref-token-creds.json"))
        origin, host = loopback(creds["origin"])
        token = creds["token"]
    else:
        origin, token = sys.argv[2], sys.argv[3]
        host = None

    out = {"side": side, "origin": origin, "planes": {}}
    out["counts"] = read_counts(origin, token, host)

    for plane in ("graphql", "metadata"):
        rows = {}
        for root in CORE_ONLY + METADATA_ONLY + PORT_EXTRA_ON_CORE:
            query = "mutation { %s }" % root
            status, body = post(
                "%s/%s" % (origin, plane), token, host, query
            )
            state, detail = verdict(body)
            rows[root] = {"http": status, "state": state, "detail": detail}
        out["planes"][plane] = rows

    out["countsAfter"] = read_counts(origin, token, host)

    path = "/tmp/toolcall-seam-roots-%s.json" % side
    json.dump(out, open(path, "w"), indent=1, sort_keys=True)
    print(path)
    for plane, rows in out["planes"].items():
        print("--- /%s" % plane)
        for root, row in rows.items():
            print("  %-22s %-8s %s" % (root, row["state"], row["detail"]))


if __name__ == "__main__":
    main()
