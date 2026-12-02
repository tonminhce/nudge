import http.client
import json
import os
import sys
import threading
import time

HOST = os.environ.get("NUDGE_META_HOST", "127.0.0.1")
PORT = int(os.environ.get("NUDGE_META_PORT", "3041"))
OUT = os.path.join(os.path.dirname(__file__), "port-metadata-event-frames.json")
STREAM_SECONDS = int(os.environ.get("NUDGE_META_STREAM_SECONDS", "25"))
STREAM_ID = "lane-meta-event-shape-port"

SUBSCRIPTION = (
    "subscription OnEventSubscription($eventStreamId: String!) { onEventSubscription("
    "eventStreamId: $eventStreamId) { eventStreamId metadataEvents { metadataName type"
    " recordId properties { updatedFields before after diff } updatedCollectionHash }"
    " objectRecordEventsWithQueryIds { objectRecordEvent { action objectNameSingular"
    " recordId properties { updatedFields before after diff } } queryIds } queueJobEvents"
    " { jobId state } } }"
)


def request(path, body, token=None):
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


def main():
    global TOKEN
    email = f"meta-event-{int(time.time())}@example.com"
    status, signup = request(
        "/auth/sign-up",
        {
            "email": email,
            "password": "MetaEventLane!1",
            "workspaceDisplayName": "Meta Event Lane",
            "locale": "en",
        },
    )
    token = signup.get("accessToken")
    workspace_id = signup.get("workspaceId")
    if not token:
        print("sign-up did not return a token:", status, json.dumps(signup)[:500])
        return 1
    TOKEN = token

    frames = []
    ready = []
    worker = threading.Thread(target=listen, args=(frames, ready), daemon=True)
    worker.start()
    time.sleep(3)

    _, objects = request(
        "/metadata",
        {"query": "query { objects(paging: { first: 100 }, filter: {}) { edges { node { id"
                   " namePlural } } } }"},
        token,
    )
    edges = [edge.get("node") or {} for edge in
             ((((objects.get("data") or {}).get("objects") or {}).get("edges") or []))]
    people = next((e["id"] for e in edges if e.get("namePlural") == "people"),
                  edges[0]["id"] if edges else None)

    _, created = request(
        "/metadata",
        {"operationName": "CreateView",
         "variables": {"i": {"objectMetadataId": people, "name": "Shape view",
                             "icon": "IconList", "type": "TABLE", "isPrivate": True}},
         "query": "mutation CreateView($i: CreateViewInput!) { createView(input: $i) { id name"
                  " visibility updatedAt } }"},
        token,
    )
    view_id = (((created.get("data") or {}).get("createView") or {}).get("id"))
    time.sleep(2)

    _, renamed = request(
        "/metadata",
        {"operationName": "UpdateView",
         "variables": {"id": view_id, "i": {"name": "Renamed view", "icon": "IconTable"}},
         "query": "mutation UpdateView($id: String!, $i: UpdateViewInput!) { updateView(id: $id,"
                  " input: $i) { id name icon updatedAt } }"},
        token,
    )
    time.sleep(2)
    _, unchanged = request(
        "/metadata",
        {"operationName": "UpdateViewUnchanged",
         "variables": {"id": view_id, "i": {"name": "Renamed view"}},
         "query": "mutation UpdateViewUnchanged($id: String!, $i: UpdateViewInput!) {"
                  " updateView(id: $id, input: $i) { id name updatedAt } }"},
        token,
    )
    time.sleep(2)
    _, destroyed = request(
        "/metadata",
        {"operationName": "DestroyView",
         "variables": {"id": view_id},
         "query": "mutation DestroyView($id: String!) { destroyView(id: $id) }"},
        token,
    )
    worker.join(timeout=STREAM_SECONDS + 5)

    events = []
    for line in frames:
        if not line.startswith("data:"):
            continue
        try:
            payload = json.loads(line[5:].strip())
        except json.JSONDecodeError:
            continue
        for event in (((payload.get("data") or {}).get("onEventSubscription") or {})
                      .get("metadataEvents") or []):
            events.append(event)

    out = {
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "origin": f"http://{HOST}:{PORT}",
        "workspaceId": workspace_id,
        "streamOpen": ready,
        "objectCount": len(edges),
        "mutations": {
            "createView": created,
            "updateView": renamed,
            "updateViewUnchanged": unchanged,
            "destroyView": destroyed,
        },
        "metadataEvents": events,
        "propertyKeyOrder": [list((e.get("properties") or {}).keys()) for e in events],
        "frames": frames,
    }
    if TOKEN and TOKEN in json.dumps(out):
        print("refusing to write: token in artifact")
        return 2
    with open(OUT, "w") as handle:
        json.dump(out, handle, indent=1)
    print(json.dumps({"streamOpen": ready, "events": len(events),
                      "order": out["propertyKeyOrder"],
                      "names": [(e.get("metadataName"), e.get("type")) for e in events]},
                     indent=1)[:1800])
    return 0


TOKEN = None

if __name__ == "__main__":
    sys.exit(main())
