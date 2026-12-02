import json
import os
import socket
import sys
import threading
import time
import urllib.error
import urllib.request

APP = os.environ.get("NUDGE_APP_URL", "http://127.0.0.1:3041")
OUT = os.path.join(os.path.dirname(__file__), "port-metadata-event-frames.json")
STREAM_MS = int(os.environ.get("NUDGE_META_STREAM_SECONDS", "12"))

SUBSCRIPTION = """subscription OnEventSubscription($eventStreamId: String!) {
  onEventSubscription(eventStreamId: $eventStreamId) {
    eventStreamId
    metadataEvents {
      metadataName
      type
      recordId
      properties { updatedFields before after diff }
      updatedCollectionHash
    }
    objectRecordEventsWithQueryIds {
      objectRecordEvent { action objectNameSingular recordId properties { updatedFields before after diff } }
      queryIds
    }
    queueJobEvents { jobId state }
  }
}"""


def post(path, query, variables=None, token=None, timeout=60):
    host, _, port = APP.split("//", 1)[1].partition(":")
    port = int(port) if port else 80
    body = json.dumps({"query": query, "variables": variables or {}})
    headers = {
        "content-type": "application/json",
        "content-length": str(len(body)),
        "host": f"{host}:{port}",
    }
    if token:
        headers["authorization"] = f"Bearer {token}"
    conn = socket.create_connection((host, port), timeout=timeout)
    request = f"POST {path} HTTP/1.1\r\n"
    for key, value in headers.items():
        request += f"{key}: {value}\r\n"
    request += "\r\n"
    conn.sendall((request + body).encode())
    data = b""
    while b"\r\n\r\n" not in data:
        chunk = conn.recv(65536)
        if not chunk:
            break
        data += chunk
    head, _, rest = data.partition(b"\r\n\r\n")
    status = int(head.split(b"\r\n", 1)[0].split(b" ")[1])
    if b"chunked" in head.lower():
        payload = b""
        buffer = rest
        while True:
            while b"\r\n" not in buffer:
                more = conn.recv(65536)
                if not more:
                    break
                buffer += more
            size_hex, _, buffer = buffer.partition(b"\r\n")
            size = int(size_hex.strip().split(b";")[0], 16)
            if size == 0:
                break
            while len(buffer) < size + 2:
                more = conn.recv(65536)
                if not more:
                    break
                buffer += more
            payload += buffer[:size]
            buffer = buffer[size + 2:]
        conn.close()
        return status, json.loads(payload.decode())
    conn.settimeout(timeout)
    try:
        while True:
            chunk = conn.recv(65536)
            if not chunk:
                break
            data += chunk
    except socket.timeout:
        pass
    conn.close()
    _, _, payload = data.partition(b"\r\n\r\n")
    try:
        return status, json.loads(payload.decode())
    except json.JSONDecodeError:
        return status, {"raw": payload.decode("utf-8", "replace")[:4000]}


def stream(path, query, variables, token, seconds, sink):
    host, _, port = APP.split("//", 1)[1].partition(":")
    port = int(port) if port else 80
    body = json.dumps({"query": query, "variables": variables})
    request = (
        f"POST {path} HTTP/1.1\r\nhost: {host}:{port}\r\n"
        f"authorization: Bearer {token}\r\ncontent-type: application/json\r\n"
        f"accept: text/event-stream\r\ncontent-length: {len(body)}\r\n\r\n{body}"
    )
    conn = socket.create_connection((host, port), timeout=seconds + 5)
    conn.sendall(request.encode())
    conn.settimeout(seconds)
    buffer = ""
    try:
        while True:
            chunk = conn.recv(65536)
            if not chunk:
                break
            buffer += chunk.decode("utf-8", "replace")
            while "\r\n\r\n" in buffer:
                frame, _, buffer = buffer.partition("\r\n\r\n")
                sink.append(frame)
    except socket.timeout:
        pass
    finally:
        conn.close()


def main():
    email = f"meta-event-{int(time.time())}@example.com"
    sign_status, sign_body = post(
        "/graphql",
        """mutation SignUp($email: String!, $workspace: WorkspaceInput!) {
  signUp(user: {email: $email}, workspace: $workspace, preventAutoLogin: false) {
    result { authTokens { accessToken } }
  }
}""",
        {"email": email, "workspace": {"displayName": "MetaEvent Lane", "handle": "meta-event"}},
    )
    token = (((sign_body.get("data") or {}).get("signUp") or {}).get("result") or {}).get(
        "authTokens", {}
    ).get("accessToken")
    if not token:
        print(json.dumps({"step": "signUp", "status": sign_status, "body": sign_body})[:1500])
        return 1

    frames = []
    worker = threading.Thread(
        target=stream,
        args=("/metadata", SUBSCRIPTION, {"eventStreamId": "lane-meta-events"}, token, STREAM_MS, frames),
    )
    worker.start()
    time.sleep(2)

    _, objects = post(
        "/metadata",
        "query { objects(paging: { first: 100 }, filter: {}) { edges { node { id nameSingular namePlural } } } }",
        token=token,
    )
    edges = (((objects.get("data") or {}).get("objects") or {}).get("edges") or [])
    people_id = next(
        (
            edge["node"]["id"]
            for edge in edges
            if edge["node"].get("namePlural") == "people"
        ),
        edges[0]["node"]["id"] if edges else None,
    )

    _, created = post(
        "/metadata",
        "mutation ($i: CreateViewInput!) { createView(input: $i) { id name } }",
        {"i": {"objectMetadataId": people_id, "name": "Shape view", "icon": "IconList", "type": "TABLE", "visibility": "WORKSPACE"}},
        token,
    )
    view_id = (((created.get("data") or {}).get("createView") or {}) or {}).get("id")
    time.sleep(1)

    _, renamed = post(
        "/metadata",
        "mutation ($i: UpdateViewInput!) { updateView(input: $i) { id name icon } }",
        {"i": {"id": view_id, "name": "Renamed view", "icon": "IconTable"}},
        token,
    )
    time.sleep(1)
    _, noop = post(
        "/metadata",
        "mutation ($i: UpdateViewInput!) { updateView(input: $i) { id name } }",
        {"i": {"id": view_id, "name": "Renamed view"}},
        token,
    )
    time.sleep(1)
    _, destroyed = post(
        "/metadata",
        "mutation ($i: DestroyViewInput!) { destroyView(input: $i) { id } }",
        {"i": {"id": view_id}},
        token,
    )
    worker.join(timeout=STREAM_MS + 4)

    payloads = []
    for frame in frames:
        for line in frame.split("\r\n"):
            if line.startswith("data: "):
                try:
                    payloads.append(json.loads(line[6:]))
                except json.JSONDecodeError:
                    payloads.append({"raw": line[6:]})

    events = []
    for payload in payloads:
        for event in (
            ((payload.get("data") or {}).get("onEventSubscription") or {}).get("metadataEvents")
            or []
        ):
            events.append(event)

    summary = {
        "app": APP,
        "workspaceCreated": bool(token),
        "objectCount": len(edges),
        "peopleObjectId": people_id,
        "mutations": {
            "createView": created.get("data") or created.get("errors"),
            "updateView": renamed.get("data") or renamed.get("errors"),
            "noopUpdateView": noop.get("data") or noop.get("errors"),
            "destroyView": destroyed.get("data") or destroyed.get("errors"),
        },
        "sseFrames": len(frames),
        "metadataEvents": events,
        "propertyKeyOrder": [list((event.get("properties") or {}).keys()) for event in events],
    }
    with open(OUT, "w") as handle:
        json.dump({"summary": summary, "rawFrames": frames}, handle, indent=1)
    print(json.dumps(summary, indent=1)[:3000])
    return 0


if __name__ == "__main__":
    sys.exit(main())
