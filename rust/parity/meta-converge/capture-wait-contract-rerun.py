#!/usr/bin/env python3
"""Re-run of the WAIT / wake-up contract legs on the introspection-answering build (#268 stage 1).

Same seven documents as rust/parity/workflow-wake/capture-wait-contract.py, but the targets
are this lane's reference origin (from the token file) and the lane's port server, and every
leg carries the #262 provenance meta. Everything sent is a read.

  python3 capture-wait-contract-rerun.py <ref-token-file> <port-token-file> <port-base> <out-json>
"""

import datetime
import json
import os
import subprocess
import sys
import urllib.error
import urllib.request
from urllib.parse import urlparse

DOCUMENTS = {
    "workflow-run-read": (
        "/graphql",
        "query WorkflowRuns { workflowRuns(first: 3) { edges { node { id name status "
        "state stepLogs startedAt endedAt enqueuedAt coreWorkflowVersionId } } } }",
    ),
    "workflow-run-status-enum": (
        "/graphql",
        'query T { __type(name: "WorkflowRunStatusEnum") { kind name enumValues { name } } }',
    ),
    "workflow-run-shape": (
        "/graphql",
        'query T { __type(name: "WorkflowRun") { kind name fields { name '
        "type { kind name ofType { kind name } } } } }",
    ),
    "workflow-action-type-enum": (
        "/metadata",
        'query T { __type(name: "WorkflowActionType") { kind name enumValues { name } } }',
    ),
    "wake-up-surface": ("/metadata", "query T { __schema { types { kind name } } }"),
    "core-wake-up-surface": ("/graphql", "query T { __schema { types { kind name } } }"),
    "wake-up-type-on-core": (
        "/graphql",
        'query T { __type(name: "PendingWakeUp") { kind name fields { name } } }',
    ),
}


def port_sha():
    here = os.path.dirname(os.path.abspath(__file__))
    try:
        out = subprocess.run(
            ["git", "rev-parse", "--short=8", "HEAD"],
            cwd=here,
            capture_output=True,
            text=True,
            timeout=10,
        )
        if out.returncode == 0 and out.stdout.strip():
            return out.stdout.strip()
    except Exception:
        pass
    return None


def send(base, host, token, path, query):
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    request = urllib.request.Request(
        base + path,
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    meta = {"at": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")}
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            raw = response.read().decode()
            meta["status"] = response.status
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        meta["status"] = error.code
    except Exception as error:
        return {"error": repr(error), "meta": meta}
    meta["bytes"] = len(raw)
    try:
        body = json.loads(raw)
    except Exception:
        body = raw[:500]
    return {"body": body, "meta": meta}


def capture(base, host, token_file, sha):
    token = json.load(open(token_file)).get("token") or json.load(open(token_file)).get(
        "accessToken"
    )
    out = {}
    for name, (path, query) in DOCUMENTS.items():
        response = send(base, host, token, path, query)
        response["meta"]["sha"] = sha
        out[name] = response
    return out


def note(response):
    body = response.get("body")
    if not isinstance(body, dict):
        return repr(body)[:80]
    if body.get("errors"):
        return "errors=" + ";".join(e.get("message", "")[:60] for e in body["errors"][:2])
    data = body.get("data") or {}
    if "__schema" in data:
        return "types=%d" % len(((data["__schema"] or {}).get("types")) or [])
    if "__type" in data:
        probe = data["__type"]
        if probe:
            return "type=%s enumValues=%s" % (probe.get("name"), len(probe.get("enumValues") or []))
        return "type=null"
    if "workflowRuns" in data:
        return "runs=%d" % len((((data["workflowRuns"] or {}).get("edges")) or []))
    return "data-empty"


def main():
    ref_token, port_token, port_base, out_path = sys.argv[1:5]
    ref_data = json.load(open(ref_token))
    ref_host = urlparse(ref_data.get("origin") or "").netloc
    out = {
        "reference": capture("http://127.0.0.1:3001", ref_host, ref_token, None),
        "port": capture(port_base, None, port_token, port_sha()),
    }
    json.dump(out, open(out_path, "w"), indent=2, sort_keys=True)
    print("PORT_SHA=%s" % out["port"]["wake-up-surface"]["meta"]["sha"])
    for label, results in out.items():
        for name, response in sorted(results.items()):
            print("%-9s %-26s status=%s bytes=%s %s" % (
                label, name, response["meta"].get("status"),
                response["meta"].get("bytes"), note(response)))


main()
