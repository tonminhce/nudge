#!/usr/bin/env python3
"""Probe the port for the operations the reference stub routes issue.

Usage: python3 rust/parity/frontend/probe-port-ops.py [origin] [token-file]

Writes a JSON report of each operation name, the plane it was tried on, and the
first line of the server answer. Never prints tokens.
"""

import json
import os
import subprocess
import sys
import urllib.request

ORIGIN = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3000"
TOKEN_FILE = sys.argv[2] if len(sys.argv) > 2 else "/tmp/stub-port-token.json"
OUT = os.environ.get("PROBE_OUT", "/tmp/port-ops-probe.json")

CORE = "/graphql"
METADATA = "/metadata"

OPS = [
    ("coreWorkflows", CORE,
     'query GetCoreWorkflows($first: Int, $orderBy: CoreWorkflowOrderByField, $orderByDirection: CoreWorkflowOrderByDirection, $filter: CoreWorkflowFilterInput) { coreWorkflows(first: $first, orderBy: $orderBy, orderByDirection: $orderByDirection, filter: $filter) { edges { node { id name statuses workspaceWorkflowId isSystem visibility canChangeVisibility updatedAt } } totalCount } }',
     {"first": 60, "orderBy": "UPDATED_AT", "orderByDirection": "DESC",
      "filter": {"logicalOperator": "AND", "rules": [{"fieldKey": "IS_SYSTEM", "operand": "IS", "value": "false", "timezone": None}]}}),
    ("coreWorkflowById", CORE,
     'query GetCoreWorkflow($coreWorkflowId: UUID!) { coreWorkflow: coreWorkflowById(coreWorkflowId: $coreWorkflowId) { id name statuses lastPublishedCoreWorkflowVersionId applicationId workspaceWorkflowId visibility canChangeVisibility createdAt updatedAt } }',
     {"coreWorkflowId": "00000000-0000-4000-8000-000000000001"}),
    ("coreWorkflowVersionsByCoreWorkflowId", CORE,
     'query GetCoreWorkflowVersions($coreWorkflowId: UUID!) { coreWorkflowVersions: coreWorkflowVersionsByCoreWorkflowId(coreWorkflowId: $coreWorkflowId) { id label status coreWorkflowId createdAt } }',
     {"coreWorkflowId": "00000000-0000-4000-8000-000000000001"}),
    ("coreWorkflowRunInsights", CORE,
     'query GetCoreWorkflowRunInsights($coreWorkflowId: UUID!, $timeZone: String!) { coreWorkflowRunInsights(coreWorkflowId: $coreWorkflowId, timeZone: $timeZone) { coreWorkflowId runCount failedRunCount isRunCountLowerBound averageDurationInMs dailyRunCounts { day completedRunCount failedRunCount otherRunCount } recentFailedRuns { id name createdAt errorMessage } } }',
     {"coreWorkflowId": "00000000-0000-4000-8000-000000000001", "timeZone": "Asia/Saigon"}),
    ("findManyAgents", METADATA,
     'query FindManyAgents { findManyAgents { id name label description icon avatarColor avatarShape prompt modelId responseFormat roleId isSystem isActive modelConfiguration triggers applicationId createdAt updatedAt } }',
     {}),
    ("aiChatUsage", METADATA,
     'query GetAiChatUsage { aiChatUsage { limitValue consumedValue periodEnd kind } aiChatUserCreditsUsage { limitValue consumedValue periodEnd } }',
     {}),
    ("findApplicationRegistrationByClientId", METADATA,
     'query FindApplicationRegistrationByClientId($clientId: String!) { findApplicationRegistrationByClientId(clientId: $clientId) { id clientId name } }',
     {"clientId": "00000000-0000-0000-0000-000000000000"}),
    ("getPageLayout", CORE,
     'query FindOnePageLayoutType($id: UUID!) { getPageLayout(id: $id) { id type } }',
     {"id": "00000000-0000-4000-8000-000000000001"}),
    ("currentUser", CORE,
     'query CurrentUser { currentUser { id } }', {}),
    ("minimalMetadata", METADATA,
     'query FindMinimalMetadata { minimalMetadata { objectMetadataItems { id nameSingular namePlural } } }', {}),
]


def token():
    if os.path.exists(TOKEN_FILE):
        return json.load(open(TOKEN_FILE))["token"]
    raise SystemExit("no token file; run rust/tools/mint-port-token.py first")


def gql(plane, query, variables):
    body = json.dumps({"query": query, "variables": variables}).encode()
    request = urllib.request.Request(
        ORIGIN + plane,
        data=body,
        headers={"Content-Type": "application/json",
                 "Authorization": "Bearer " + token()},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            payload = json.load(response)
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf-8", "replace")
        try:
            payload = json.loads(raw)
        except Exception:
            payload = {"httpStatus": error.code, "raw": raw[:400]}
    return payload


def summarise(plane, query, variables):
    payload = gql(plane, query, variables)
    errors = payload.get("errors") or []
    messages = [e.get("message", "") for e in errors]
    data = payload.get("data")
    if data is None and not messages:
        messages = [json.dumps(payload)[:200]]
    return {"errors": messages[:3],
            "dataKeys": sorted(data.keys()) if isinstance(data, dict) else None,
            "data": data if isinstance(data, dict) else None}


report = {}
for name, plane, query, variables in OPS:
    report[name] = {"plane": plane, **summarise(plane, query, variables)}
    state = "MISSING" if any("is not defined" in m or "Cannot query" in m for m in report[name]["errors"]) else \
        ("ERROR" if report[name]["errors"] else "OK")
    print(f"{name:42s} {plane:10s} {state}")
    for message in report[name]["errors"][:1]:
        print(f"    {message[:180]}")

json.dump(report, open(OUT, "w"), indent=1)
print("wrote", OUT)
