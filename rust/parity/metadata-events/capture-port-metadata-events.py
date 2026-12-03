"""Capture one real metadata mutation on the port and store the whole durable trail.

The reference side of this row lives in reference-metadata-events-<day>.json and is a
contract capture: the read-only rule forbids the same mutation there, so the frame half of
this artifact stays ONE-SIDED and is corroborated by the reference's declared types.

Inputs come from the environment: CAPTURE_ORIGIN, NUDGE_PORT_CREDS (JSON with origin, email,
password), CAPTURE_DB_URL, CAPTURE_REDIS_URL, CAPTURE_REDIS_CLI_PORT. No token, password or
connection string is written to the artifact; the writer refuses if one leaks into the body.
"""

import json
import os
import re
import subprocess
import threading
import time
import urllib.error
import urllib.request
import uuid

DAY = os.environ.get("CAPTURE_DAY", "2026-12-03")
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "port-metadata-events-%s.json" % DAY)
ORIGIN = os.environ.get("CAPTURE_ORIGIN", "http://127.0.0.1:3061").rstrip("/")
CREDS_FILE = os.environ.get("NUDGE_PORT_CREDS", "/tmp/nudge-parity-creds.json")
DB_URL = os.environ.get("CAPTURE_DB_URL", "")
REDIS_URL = os.environ.get("CAPTURE_REDIS_URL", "")
REDIS_CLI_PORT = os.environ.get("CAPTURE_REDIS_CLI_PORT", "6380")
REDIS_DB = (re.search(r"/(\d+)$", REDIS_URL) or [None, None])[1]

VIEWS_BEFORE = "query { getViews(viewTypes: [TABLE]) { id key } }"
CREATE_VIEW = (
    "mutation CreateView($input: CreateViewInput!) { createView(input: $input) { "
    "id name key type visibility objectMetadataId } }"
)
DESTROY_VIEW = 'mutation DestroyView($id: String!) { destroyView(id: $id) }'
SUBSCRIPTION = (
    "subscription OnEventSubscription($eventStreamId: String!) { onEventSubscription("
    "eventStreamId: $eventStreamId) { eventStreamId metadataEvents { type metadataName "
    "recordId updatedCollectionHash properties } queueJobEvents { jobId state } } }"
)

token = None


def gql(document, variables=None, bearer=True, timeout=60):
    global token
    body = json.dumps({"query": document, "variables": variables or {}}).encode()
    headers = {"Content-Type": "application/json", "Origin": ORIGIN}
    if bearer and token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(ORIGIN + "/metadata", data=body, headers=headers)
    started = time.time()
    status = None
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            status = response.status
            payload = json.loads(response.read())
    except urllib.error.HTTPError as failure:
        status = failure.code
        payload = json.loads(failure.read())
    return {
        "elapsedMs": round((time.time() - started) * 1000),
        "status": status,
        "body": payload,
    }


def sign_in():
    with open(CREDS_FILE) as handle:
        creds = json.load(handle)
    answer = gql(
        "mutation { signIn(email: %s, password: %s) { availableWorkspaces { "
        "availableWorkspacesForSignIn { id name loginToken } } } }"
        % (json.dumps(creds["email"]), json.dumps(creds["password"])),
        bearer=False,
    )
    errors = answer["body"].get("errors") or []
    if errors:
        raise SystemExit("sign-in failed: " + json.dumps(errors)[:300])
    pool = answer["body"]["data"]["signIn"]["availableWorkspaces"][
        "availableWorkspacesForSignIn"
    ]
    workspace = next(
        (w for w in pool if w["id"] == creds.get("workspaceId")),
        pool[0],
    )
    answer = gql(
        "mutation { getAuthTokensFromLoginToken(loginToken: %s, origin: %s) { "
        "tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (json.dumps(workspace["loginToken"]), json.dumps(ORIGIN)),
        bearer=False,
    )
    errors = answer["body"].get("errors") or []
    if errors:
        raise SystemExit("token exchange failed: " + json.dumps(errors)[:300])
    access = answer["body"]["data"]["getAuthTokensFromLoginToken"]["tokens"][
        "accessOrWorkspaceAgnosticToken"
    ]["token"]
    return access, workspace["id"]


def subscribe(event_stream_id, lines, stop):
    collected = []
    headers = {}
    body = json.dumps(
        {
            "query": SUBSCRIPTION,
            "variables": {"eventStreamId": event_stream_id},
        }
    ).encode()
    request = urllib.request.Request(
        ORIGIN + "/metadata", data=body, headers={
            "Content-Type": "application/json",
            "Accept": "text/event-stream",
            "Authorization": "Bearer " + token,
            "Origin": ORIGIN,
        }
    )
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            headers = {k.lower(): v for k, v in response.headers.items()}
            while not stop.is_set() and len(collected) < lines:
                raw = response.readline()
                if not raw:
                    break
                collected.append(raw.decode("utf-8", "replace").rstrip("\r\n"))
    except Exception as exc:
        collected.append("error: %r" % (exc,))
    return {"headers": headers, "lines": collected}


def psql(sql):
    if not DB_URL:
        return {"skipped": "CAPTURE_DB_URL is unset"}
    answer = subprocess.run(
        ["psql", DB_URL, "-tA", "-c", sql],
        capture_output=True,
        text=True,
        timeout=60,
    )
    return {
        "rc": answer.returncode,
        "rows": [line for line in answer.stdout.splitlines() if line.strip()],
        "stderr": answer.stderr.strip()[:400],
    }


def redis_cli(*args):
    if not REDIS_CLI_PORT:
        return {"skipped": "CAPTURE_REDIS_CLI_PORT is unset"}
    target = ["redis-cli", "-p", REDIS_CLI_PORT]
    if REDIS_DB:
        target += ["-n", REDIS_DB]
    answer = subprocess.run(target + list(args), capture_output=True, text=True, timeout=30)
    return answer.stdout.strip()


def redis_shape(collection_token_key, delivery_ids):
    keys = []
    scan = subprocess.run(
        ["redis-cli", "-p", REDIS_CLI_PORT, "-n", REDIS_DB or "0", "--scan", "--pattern",
         "nudge:webhook:delivery:v1*"],
        capture_output=True,
        text=True,
        timeout=30,
    )
    for line in scan.stdout.splitlines():
        keys.append(line.strip())
    shapes = {}
    for key in sorted(set(keys))[:40]:
        shapes[key] = {
            "type": redis_cli("TYPE", key),
            "size": redis_cli("HLEN", key) if redis_cli("TYPE", key) == "hash" else None,
            "members": redis_cli("HKEYS", key)[:600] if redis_cli("TYPE", key) == "hash" else None,
        }
    return {
        "collectionTokenKey": collection_token_key,
        "collectionTokenPresent": redis_cli("EXISTS", collection_token_key) == "1",
        "webhookDeliveryKeys": sorted(set(keys)),
        "webhookDeliveryShapes": shapes,
        "receipts": {
            delivery_id: {
                "exists": redis_cli("EXISTS", "nudge:webhook:delivery:v1:receipt:%s" % delivery_id),
                "ttl": redis_cli("PTTL", "nudge:webhook:delivery:v1:receipt:%s" % delivery_id),
            }
            for delivery_id in delivery_ids
        },
    }


def frames_of(lines):
    frames = []
    for line in lines:
        if not line.startswith("data: "):
            continue
        raw = line[len("data: "):]
        try:
            frames.append(json.loads(raw))
        except json.JSONDecodeError:
            frames.append({"unparsed": raw[:400]})
    return frames


def metadata_frames(frames):
    events = []
    for frame in frames:
        node = (frame.get("data") or {}).get("onEventSubscription") or {}
        for event in node.get("metadataEvents") or []:
            events.append(
                {
                    "keys": list(event),
                    "type": event.get("type"),
                    "metadataName": event.get("metadataName"),
                    "recordId": event.get("recordId"),
                    "hasUpdatedCollectionHash": "updatedCollectionHash" in event,
                    "propertiesKeys": sorted(event.get("properties") or {}),
                }
            )
    return events


def main():
    global token
    token, workspace_id = sign_in()
    event_stream_id = "meta-events-port-%s" % uuid.uuid4().hex[:12]
    stop = threading.Event()
    RESULT = {}
    worker = threading.Thread(
        target=lambda: RESULT.update(subscription=subscribe(event_stream_id, 60, stop))
    )
    worker.daemon = True
    worker.start()
    time.sleep(2)

    before = gql(VIEWS_BEFORE)["body"].get("data", {}).get("getViews") or []
    created = gql(
        CREATE_VIEW,
        {
            "input": {
                "name": "Lane durability capture %s" % event_stream_id,
                "key": "LANE_DURABILITY_%s" % event_stream_id[-6:].upper(),
                "type": "TABLE",
                "visibility": "WORKSPACE",
                "objectMetadataNameSingular": "company",
            }
        },
    )
    time.sleep(6)
    stop.set()
    worker.join(timeout=10)

    node = ((created["body"].get("data") or {}).get("createView")) or {}
    view_id = node.get("id")
    token_key = "flatViewMaps:%s:hash" % workspace_id
    outbox = psql(
        "SELECT status, \"eventName\", \"metadataName\", payload->'events'->0->>'recordId', "
        "\"createdAt\" FROM core.\"databaseEvent\" WHERE \"workspaceId\" = '%s' "
        "AND \"metadataName\" = 'view' ORDER BY \"createdAt\" DESC LIMIT 5" % workspace_id
    )
    queue = psql(
        "SELECT status, name, queue, payload->>'name', payload->'events'->0->>'metadataName', "
        "\"maxAttempts\", \"isSystemJob\" FROM core.\"queueJob\" "
        "WHERE name IN ('webhook-metadata-event-batch', 'webhook-record-event-batch') "
        "AND payload->>'workspaceId' = '%s' ORDER BY \"createdAt\" DESC LIMIT 5" % workspace_id
    )
    destroyed = gql(DESTROY_VIEW, {"id": view_id}) if view_id else {"skipped": "no view id"}
    time.sleep(2)
    after = gql(VIEWS_BEFORE)["body"].get("data", {}).get("getViews") or []

    subscription = RESULT.get("subscription") or {}
    frames = frames_of(subscription.get("lines") or [])
    emitted = metadata_frames(frames)
    artifact = {
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "plane": "port",
        "origin": ORIGIN,
        "workspaceId": workspace_id,
        "eventStreamId": event_stream_id,
        "operation": {
            "mutation": "createView",
            "viewId": view_id,
            "status": created.get("status"),
            "errors": (created["body"].get("errors") or [])[:2],
            "returnedKeys": sorted(node),
            "elapsedMs": created.get("elapsedMs"),
            "viewsBefore": len(before) if isinstance(before, list) else None,
            "viewsAfterDestroy": len(after) if isinstance(after, list) else None,
            "destroyStatus": destroyed.get("status"),
        },
        "subscription": {
            "responseHeaders": subscription.get("headers"),
            "dataLines": [
                line for line in (subscription.get("lines") or []) if line.startswith("data: ")
            ][:12],
            "frames": frames[:12],
            "metadataEvents": emitted,
        },
        "durable": {
            "outboxColumns": [
                "status", "eventName", "metadataName", "recordId", "createdAt"
            ],
            "outboxRows": outbox,
            "queueColumns": [
                "status", "name", "queue", "jobName", "eventMetadataName", "maxAttempts",
                "isSystemJob",
            ],
            "queueRows": queue,
        },
        "redis": redis_shape(token_key, []),
    }
    text = json.dumps(artifact, indent=2, sort_keys=True)
    if token and token in text:
        raise SystemExit("refusing to write an artifact that contains the access token")
    for secret in (DB_URL, REDIS_URL):
        if secret and secret in text:
            raise SystemExit("refusing to write an artifact that contains a connection string")
    with open(OUT, "w") as handle:
        handle.write(text + "\n")
    print(json.dumps({
        "out": OUT,
        "viewId": view_id,
        "metadataEvents": len(emitted),
        "outboxRows": len(outbox.get("rows") or []),
        "queueRows": len(queue.get("rows") or []),
        "webhookKeys": len(artifact["redis"]["webhookDeliveryKeys"]),
    }, sort_keys=True))


if __name__ == "__main__":
    main()
