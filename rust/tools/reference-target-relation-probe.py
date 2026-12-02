#!/usr/bin/env python3
"""Capture how the reference models morph-relation target fields on record join types.

The API-surface differ reports 77 core/dto rows where the port declares a `target`
relation (and aggregates over it) on the seven *Target / join types, while the
reference leg lists the enumerated target* components instead. This tool answers the
question the differ cannot: does the reference expose a `target` field at all, and
does its aggregate builder emit count*/percentage* over it?

Read-only: introspection plus plain selection-set queries on core /graphql. No
mutation is ever sent. Reference token comes from a local file (values not copied
into the artifact).
"""

import json
import os
import urllib.request
from datetime import datetime, timezone

BASE = os.environ.get("REF_ORIGIN", "http://127.0.0.1:3001")
TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/sub-ref-token.json")
OUT = os.path.join(
    os.path.dirname(os.path.abspath(__file__)),
    "..",
    "parity",
    "backend",
    "reference-target-relations-2026-12-02.json",
)

JOIN_TYPES = [
    "NoteTarget",
    "TaskTarget",
    "Attachment",
    "TimelineActivity",
    "MessageThreadTarget",
    "CalendarEventTarget",
    "AgentChatThreadTarget",
]

FRAGMENT = """
fragment T on __Type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
"""


def label(node):
    if not node:
        return "?"
    kind = node.get("kind")
    inner = node.get("ofType")
    if kind == "NON_NULL":
        return label(inner) + "!"
    if kind == "LIST":
        return "[" + label(inner) + "]"
    return node.get("name") or "?"


def post(query, token, host):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(BASE + "/graphql", data=body, method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Authorization", "Bearer " + token)
    if host:
        req.add_header("Host", host)
    try:
        with urllib.request.urlopen(req, timeout=40) as res:
            raw = res.read().decode("utf-8", "replace")
            return {"status": res.status, "body": json.loads(raw)}
    except urllib.error.HTTPError as exc:
        raw = exc.read().decode("utf-8", "replace")
        try:
            parsed = json.loads(raw)
        except ValueError:
            parsed = raw
        return {"status": exc.code, "body": parsed}


def shape_probe(token, host):
    rows = []
    for name in JOIN_TYPES + [t + "Connection" for t in JOIN_TYPES]:
        q = (
            FRAGMENT
            + 'query { __type(name: "%s") { name kind fields { name args { name } type { ...T } } } }'
            % name
        )
        res = post(q, token, host)
        fields = (res.get("body", {}).get("data") or {}).get("__type")
        rows.append(
            {
                "type": name,
                "status": res["status"],
                "fields": (
                    [{"name": f["name"], "type": label(f["type"])} for f in fields["fields"]]
                    if fields
                    else None
                ),
                "error": (res.get("body", {}) or {}).get("errors"),
            }
        )
    return rows


def acceptance_probe(token, host):
    docs = {
        "target_on_noteTargets": "{ noteTargets { edges { node { id target { __typename } } } } }",
        "target_aggregate_on_noteTargets": "{ noteTargets { countEmptyTarget } }",
        "targetPerson_aggregate_on_noteTargets": "{ noteTargets { countEmptyTargetPerson } }",
        "targetCompany_on_noteTargets": "{ noteTargets { edges { node { id targetCompany { id name } } } } }",
    }
    return {name: post(doc, token, host) for name, doc in docs.items()}


def main():
    with open(TOKEN_FILE) as fh:
        data = json.load(fh)
    token = data["accessToken"] or data["token"]
    host = (data.get("origin") or "").replace("http://", "").split(":")[0]
    shapes = shape_probe(token, host)
    live = acceptance_probe(token, host)

    join_shapes = [r for r in shapes if r["type"] in JOIN_TYPES]
    connection_shapes = [r for r in shapes if r["type"].endswith("Connection")]
    summary = {
        "joinTypesWithATargetField": sorted(
            r["type"] for r in join_shapes if any(f["name"] == "target" for f in (r["fields"] or []))
        ),
        "joinTypesWithTargetComponents": {
            r["type"]: sorted(f["name"] for f in (r["fields"] or []) if f["name"].startswith("target"))
            for r in join_shapes
        },
        "connectionTypesWithTargetAggregate": sorted(
            r["type"]
            for r in connection_shapes
            if any(f["name"] == "countEmptyTarget" for f in (r["fields"] or []))
        ),
        "connectionTargetAggregateNames": {
            r["type"]: sorted(
                f["name"]
                for f in (r["fields"] or [])
                if f["name"].startswith(("count", "percentage")) and "Target" in f["name"]
            )
            for r in connection_shapes
        },
        "introspectionAvailable": any(r["fields"] for r in shapes),
        "acceptance": {
            name: {
                "status": res["status"],
                "errors": (res["body"] or {}).get("errors"),
                "dataKeys": list(((res["body"] or {}).get("data") or {}).keys()),
            }
            for name, res in live.items()
        },
    }

    artifact = {
        "capturedAt": datetime.now(timezone.utc).isoformat(),
        "reference": BASE,
        "readOnly": True,
        "credentials": "access token from a local file; values not stored",
        "workspaceId": data.get("workspaceId"),
        "introspectionShapes": shapes,
        "acceptanceProbes": live,
        "summary": summary,
    }
    with open(OUT, "w") as fh:
        json.dump(artifact, fh, indent=2, ensure_ascii=False)
    print("wrote", os.path.normpath(OUT))
    print(json.dumps(summary, indent=2)[:2600])


if __name__ == "__main__":
    main()
