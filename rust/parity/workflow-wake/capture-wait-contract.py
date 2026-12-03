#!/usr/bin/env python3
"""Two-sided capture of the WAIT / wake-up contract: the reference and the port, same documents.

Everything sent is a read. No mutation, no provision, and the reference database is never touched.

  python3 capture-wait-contract.py <ref-token-file> <port-token-file> <out-json>

The reference answers on 127.0.0.1:3001 behind the app-origin Host header. The port answers on
127.0.0.1:3000, the server of the current batch.
"""

import json
import sys
import urllib.error
import urllib.request

REF = {"label": "reference", "base": "http://127.0.0.1:3001",
       "host": "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"}
PORT = {"label": "port", "base": "http://127.0.0.1:3000", "host": None}

DOCUMENTS = {
    "workflow-run-read": {
        "plane": "/graphql",
        "query": (
            "query WorkflowRuns { workflowRuns(first: 3) { edges { node { id name status "
            "state stepLogs startedAt endedAt enqueuedAt coreWorkflowVersionId } } } }"
        ),
    },
    "workflow-run-status-enum": {
        "plane": "/graphql",
        "query": (
            "query T { __type(name: \"WorkflowRunStatusEnum\") { kind name enumValues { name } } }"
        ),
    },
    "workflow-run-shape": {
        "plane": "/graphql",
        "query": (
            "query T { __type(name: \"WorkflowRun\") { kind name fields { name "
            "type { kind name ofType { kind name } } } } }"
        ),
    },
    "workflow-action-type-enum": {
        "plane": "/metadata",
        "query": (
            "query T { __type(name: \"WorkflowActionType\") { kind name enumValues { name } } }"
        ),
    },
    "wake-up-surface": {
        "plane": "/metadata",
        "query": (
            "query T { __schema { types { kind name } } }"
        ),
    },
    "core-wake-up-surface": {
        "plane": "/graphql",
        "query": (
            "query T { __schema { types { kind name } } }"
        ),
    },
    "wake-up-type-on-core": {
        "plane": "/graphql",
        "query": (
            "query T { __type(name: \"PendingWakeUp\") { kind name fields { name } } }"
        ),
    },
}


def send(target, token, path, query):
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if target["host"]:
        headers["host"] = target["host"]
    req = urllib.request.Request(
        target["base"] + path,
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as response:
            return {"status": response.status, "body": json.loads(response.read().decode())}
    except urllib.error.HTTPError as error:
        return {
            "status": error.code,
            "body": error.read()[:500].decode("utf8", "replace"),
        }
    except Exception as error:  # reachability is part of the measurement
        return {"status": None, "error": repr(error)}


def main():
    sides = [(REF, sys.argv[1]), (PORT, sys.argv[2])]
    out = {}

    for target, token_file in sides:
        token = json.load(open(token_file)).get("token") or json.load(open(token_file)).get(
            "accessToken"
        )
        results = {}
        for name, doc in DOCUMENTS.items():
            results[name] = send(target, token, doc["plane"], doc["query"])
        out[target["label"]] = results

    json.dump(out, open(sys.argv[3], "w"), indent=2, sort_keys=True)

    for label, results in out.items():
        for name, response in sorted(results.items()):
            body = response.get("body")
            note = ""
            if isinstance(body, dict):
                if body.get("errors"):
                    note = "errors=" + ";".join(
                        e.get("message", "")[:60] for e in body["errors"][:2]
                    )
                data = body.get("data") or {}
                if "workflowRuns" in data:
                    edges = ((data["workflowRuns"] or {}).get("edges")) or []
                    note = "runs=%s" % len(edges)
                if "__type" in data:
                    note = "type=%s" % ((data["__type"] or {}).get("name"))
                if "__schema" in data:
                    types = ((data["__schema"] or {}).get("types")) or []
                    note = "types=%s wake=%s" % (
                        len(types),
                        [t["name"] for t in types if "wake" in t["name"].lower()],
                    )
            print("%s %-26s status=%s %s" % (label, name, response.get("status"), note))


main()
