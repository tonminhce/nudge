import base64
import json
import os
import subprocess
import sys
import threading
import time
import uuid

HOST = os.environ.get("NUDGE_META_HOST", "127.0.0.1")
PORT = int(os.environ.get("NUDGE_META_PORT", "3041"))
DATABASE_URL = os.environ.get("PG_DATABASE_URL") or os.environ.get("NUDGE_TEST_DATABASE_URL")
OUT = os.path.join(os.path.dirname(__file__), "port-queue-job-frames.json")
STREAM_SECONDS = int(os.environ.get("NUDGE_QUEUE_STREAM_SECONDS", "30"))
STREAM_ID = "lane-queue-job-shape-port"
QUEUE = "webhook-queue"
JOB_NAME = "webhook-metadata-event-batch"

SUBSCRIPTION = (
    "subscription OnEventSubscription($eventStreamId: String!) { onEventSubscription("
    "eventStreamId: $eventStreamId) { eventStreamId queueJobEvents { jobId state"
    " attemptsMade failedReason progress enqueuedAt startedAt finishedAt }"
    " metadataEvents { metadataName type } } }"
)


def request(path, body, token=None):
    import http.client

    conn = http.client.HTTPConnection(HOST, PORT, timeout=120)
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    conn.request("POST", path, json.dumps(body), headers)
    res = conn.getresponse()
    raw = res.read().decode("utf-8", "replace")
    status = res.status
    conn.close()
    try:
        return status, json.loads(raw)
    except json.JSONDecodeError:
        return status, {"raw": raw[:1500]}


def listen(frames, ready):
    import http.client

    conn = http.client.HTTPConnection(HOST, PORT, timeout=STREAM_SECONDS + 10)
    body = json.dumps({"query": SUBSCRIPTION, "variables": {"eventStreamId": STREAM_ID}})
    conn.request(
        "POST",
        "/metadata",
        body,
        {
            "content-type": "application/json",
            "accept": "text/event-stream",
            "authorization": "Bearer " + TOKEN,
        },
    )
    res = conn.getresponse()
    ready.append((res.status, res.getheader("content-type")))
    deadline = time.time() + STREAM_SECONDS
    while time.time() < deadline:
        line = res.readline()
        if not line:
            break
        text = line.decode("utf-8", "replace").rstrip("\r\n")
        if text:
            frames.append(text)
    conn.close()


def sql(statement):
    proc = subprocess.run(
        ["psql", DATABASE_URL, "-tAc", statement],
        capture_output=True,
        text=True,
        timeout=60,
    )
    if proc.returncode != 0:
        raise RuntimeError("psql failed: " + proc.stderr.strip()[:400])
    return proc.stdout.strip()


def enqueue(job_id, workspace_id, user_workspace_id, broadcast):
    payload = json.dumps(
        {
            "name": "metadata.view.created",
            "workspaceId": workspace_id,
            "userId": user_workspace_id,
            "apiKeyId": None,
            "events": [],
        }
    )
    broadcast_sql = "NULL" if broadcast is None else "'" + json.dumps(broadcast) + "'"
    statement = (
        "INSERT INTO core.\"queueJob\" (id, queue, name, payload, status, attempts,"
        " \"maxAttempts\", priority, \"backoffType\", \"backoffDelayMilliseconds\","
        " \"backoffJitter\", \"dedupeKey\", \"isSystemJob\", \"workspaceId\","
        " \"applicationUniversalIdentifier\", \"broadcastTo\", \"groupKey\", \"runAt\","
        " \"createdAt\", \"updatedAt\") VALUES ('"
        + job_id
        + "', '"
        + QUEUE
        + "', '"
        + JOB_NAME
        + "', '"
        + payload
        + "'::jsonb, 'waiting', 0, 3, 5, NULL, NULL, NULL, NULL, false, '"
        + workspace_id
        + "', NULL, "
        + broadcast_sql
        + ", NULL, now(), now(), now()) RETURNING id"
    )
    return sql(statement)


def claim_state(job_id):
    row = sql(
        "SELECT status || '|' || attempts::text || '|' || coalesce(\"failedReason\", '-')"
        " FROM core.\"queueJob\" WHERE id = '" + job_id + "'"
    )
    if not row:
        return None
    status, attempts, reason = row.split("|")
    return {"status": status, "attempts": int(attempts), "failedReason": None if reason == "-" else reason}


def job_events(frames):
    events = []
    for line in frames:
        if not line.startswith("data:"):
            continue
        try:
            payload = json.loads(line[5:].strip())
        except json.JSONDecodeError:
            continue
        for event in (((payload.get("data") or {}).get("onEventSubscription") or {})
                      .get("queueJobEvents") or []):
            events.append(event)
    return events


TYPE_FRAG = (
    "fragment T on __Type { kind name ofType { kind name ofType { kind name ofType {"
    " kind name } } } }"
)


def type_shape(name, token):
    query = (
        TYPE_FRAG
        + ' query { __type(name: "%s") { name kind enumValues { name } inputFields { name }'
        " fields { name type { ...T } } } }" % name
    )
    _, body = request("/metadata", {"query": query}, token)
    info = (body.get("data") or {}).get("__type") or {}
    if not info:
        return {"queried": name, "exists": False, "raw": body}

    def label(node):
        if not node:
            return "?"
        if node.get("kind") == "NON_NULL":
            return label(node.get("ofType")) + "!"
        if node.get("kind") == "LIST":
            return "[" + label(node.get("ofType")) + "]"
        return node.get("name") or "?"

    return {
        "queried": name,
        "exists": True,
        "kind": info.get("kind"),
        "enumValues": [value["name"] for value in info.get("enumValues") or []],
        "fields": [
            "%s: %s" % (field["name"], label(field.get("type")))
            for field in info.get("fields") or []
        ],
    }


def decode_claim(token, name):
    payload = token.split(".")[1]
    payload += "=" * (-len(payload) % 4)
    body = json.loads(base64.urlsafe_b64decode(payload).decode("utf-8"))
    return body.get(name)


def main():
    global TOKEN
    if not DATABASE_URL:
        print("PG_DATABASE_URL is not exported")
        return 1

    email = f"queue-job-{int(time.time())}@example.com"
    status, signup = request(
        "/auth/sign-up",
        {
            "email": email,
            "password": "QueueJobLane!1",
            "workspaceDisplayName": "Queue Job Lane",
            "locale": "en",
        },
    )
    token = signup.get("accessToken")
    workspace_id = signup.get("workspaceId")
    if not token:
        print("sign-up did not return a token:", status, json.dumps(signup)[:400])
        return 1
    TOKEN = token
    user_workspace_id = decode_claim(token, "userWorkspaceId")
    for value in (workspace_id, user_workspace_id):
        uuid.UUID(str(value))

    frames = []
    ready = []
    shapes = {name: type_shape(name, token) for name in ("JobStatus", "JobState")}
    worker = threading.Thread(target=listen, args=(frames, ready), daemon=True)
    worker.start()
    time.sleep(3)

    addressed = str(uuid.uuid4())
    enqueue(
        addressed,
        workspace_id,
        user_workspace_id,
        {"workspaceId": workspace_id, "userWorkspaceId": user_workspace_id},
    )
    time.sleep(6)

    unaddressed = str(uuid.uuid4())
    enqueue(unaddressed, workspace_id, user_workspace_id, None)
    time.sleep(6)

    worker.join(timeout=STREAM_SECONDS + 5)
    events = job_events(frames)
    addressed_events = [e for e in events if e.get("jobId") == addressed]
    unaddressed_events = [e for e in events if e.get("jobId") == unaddressed]

    out = {
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "origin": f"http://{HOST}:{PORT}",
        "workspaceId": workspace_id,
        "userWorkspaceId": user_workspace_id,
        "streamOpen": ready,
        "portTypes": shapes,
        "queue": QUEUE,
        "queueConsumerEnv": os.environ.get("NUDGE_QUEUE_CONSUMER"),
        "jobName": JOB_NAME,
        "addressedJob": {
            "id": addressed,
            "finalRow": claim_state(addressed),
            "frames": addressed_events,
            "states": [e.get("state") for e in addressed_events],
            "keyOrder": [list(e.keys()) for e in addressed_events],
        },
        "unaddressedJob": {
            "id": unaddressed,
            "finalRow": claim_state(unaddressed),
            "frames": unaddressed_events,
        },
        "frames": frames,
    }
    if TOKEN and TOKEN in json.dumps(out):
        print("refusing to write: token in artifact")
        return 2
    with open(OUT, "w") as handle:
        json.dump(out, handle, indent=1)

    print(json.dumps(
        {
            "streamOpen": ready,
            "portTypes": shapes,
            "addressed": out["addressedJob"],
            "unaddressed": out["unaddressedJob"],
        },
        indent=1,
    )[:2600])
    return 0


TOKEN = None

if __name__ == "__main__":
    sys.exit(main())
