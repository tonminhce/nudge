import json
import os
import sys
import urllib.error
import urllib.request

BASE = os.environ.get("REF_ORIGIN", "http://127.0.0.1:3001")
TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/sub-ref-token.json")
OUT = os.path.join(
    os.path.dirname(__file__),
    "reference-metadata-subscription-shape-2026-12-02.json",
)

TYPE_LABEL = (
    "fragment T on __Type { kind name ofType { kind name ofType { kind name ofType {"
    " kind name ofType { kind name } } } } }"
)

INTROSPECTION = [
    (
        "event-subscription",
        TYPE_LABEL
        + " query { __type(name: \"EventSubscription\") { name kind fields { name"
        " type { ...T } } } }",
    ),
    (
        "metadata-event-union",
        TYPE_LABEL
        + " query { __type(name: \"MetadataEvent\") { name kind description"
        " possibleTypes { name } fields { name type { ...T } } } }",
    ),
    (
        "metadata-event",
        TYPE_LABEL
        + " query { __type(name: \"MetadataEventCreated\") { name kind possibleTypes {"
        " name } inputFields { name } fields { name type { ...T } } } }",
    ),
    (
        "metadata-event-properties",
        TYPE_LABEL
        + " query { __type(name: \"MetadataEventProperties\") { name kind fields {"
        " name type { ...T } } } }",
    ),
    (
        "metadata-event-updated",
        TYPE_LABEL
        + " query { __type(name: \"MetadataEventUpdated\") { name kind fields {"
        " name type { ...T } } } }",
    ),
    (
        "metadata-event-diff",
        TYPE_LABEL
        + " query { __type(name: \"MetadataEventDiff\") { name kind fields {"
        " name type { ...T } } } }",
    ),
    (
        "subscription-root",
        TYPE_LABEL
        + " query { __schema { subscriptionType { name fields { name args { name"
        " type { ...T } } type { ...T } } } } }",
    ),
]


def label(node):
    if not node:
        return "?"
    if node.get("kind") == "NON_NULL":
        return label(node.get("ofType")) + "!"
    if node.get("kind") == "LIST":
        return "[" + label(node.get("ofType")) + "]"
    return node.get("name") or "?"


def post(path, query, token=None, host=None):
    req = urllib.request.Request(
        BASE + path, data=json.dumps({"query": query}).encode(), method="POST"
    )
    req.add_header("Content-Type", "application/json")
    if token:
        req.add_header("Authorization", "Bearer " + token)
    if host:
        req.add_header("Host", host)
    rec = {"path": path, "query": query.strip()[:120]}
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            rec["status"] = resp.status
            rec["contentType"] = resp.headers.get("content-type")
            body = resp.read().decode()
    except urllib.error.HTTPError as exc:
        rec["status"] = exc.code
        rec["contentType"] = exc.headers.get("content-type")
        body = exc.read().decode()
    except Exception as exc:
        rec["status"] = None
        rec["error"] = repr(exc)
        return rec
    try:
        rec["body"] = json.loads(body)
    except json.JSONDecodeError:
        rec["body"] = body[:2000]
    return rec


def sse_open(path, payload, token, host, lines=12, seconds=20):
    req = urllib.request.Request(
        BASE + path, data=json.dumps(payload).encode(), method="POST"
    )
    req.add_header("Content-Type", "application/json")
    req.add_header("Accept", "text/event-stream")
    req.add_header("Authorization", "Bearer " + token)
    if host:
        req.add_header("Host", host)
    captured = []
    headers = {}
    try:
        with urllib.request.urlopen(req, timeout=seconds) as resp:
            headers = {k.lower(): v for k, v in resp.headers.items()}
            deadline = __import__("time").time() + seconds
            while len(captured) < lines and __import__("time").time() < deadline:
                raw = resp.readline()
                if not raw:
                    break
                captured.append(raw.decode("utf-8", "replace").rstrip("\r\n"))
    except Exception as exc:
        return {"error": repr(exc), "headers": headers, "lines": captured}
    return {"headers": headers, "lines": captured}


def main():
    if not os.path.exists(TOKEN_FILE):
        print("no reference token in", TOKEN_FILE)
        return 1
    state = json.load(open(TOKEN_FILE))
    token = state.get("accessToken") or state.get("token")
    host = (state.get("origin") or "").split("//", 1)[-1].split("/", 1)[0] or None

    alive = post("/metadata", "query { __typename }", token, host)
    rows = []
    if alive.get("status") == 200:
        for name, query in INTROSPECTION:
            rows.append(dict(label=name, **post("/metadata", query, token, host)))

    stream = None
    if alive.get("status") == 200:
        stream = sse_open(
            "/metadata",
            {
                "query": (
                    "subscription OnEventSubscription($eventStreamId: String!) {"
                    " onEventSubscription(eventStreamId: $eventStreamId) {"
                    " eventStreamId metadataEvents { metadataName type recordId"
                    " properties { updatedFields before after diff }"
                    " updatedCollectionHash } } }"
                ),
                "variables": {"eventStreamId": "lane-meta-event-shape-read-only"},
            },
            token,
            host,
        )

    shape = {}
    for row in rows:
        data = (row.get("body") or {}).get("data") if isinstance(row.get("body"), dict) else None
        info = (data or {}).get("__type")
        schema = (data or {}).get("__schema")
        if row["label"] == "subscription-root":
            fields = (((schema or {}).get("subscriptionType") or {}).get("fields") or [])
            shape["subscriptionRootFields"] = [
                "{}({}): {}".format(
                    f["name"],
                    ", ".join(
                        "{}: {}".format(a["name"], label(a.get("type")))
                        for a in f.get("args") or []
                    ),
                    label(f.get("type")),
                )
                for f in fields
            ]
        elif info:
            shape[row["label"]] = {
                "name": info.get("name"),
                "kind": info.get("kind"),
                "possibleTypes": [t.get("name") for t in info.get("possibleTypes") or []],
                "fields": [
                    "{}: {}".format(f["name"], label(f.get("type")))
                    for f in info.get("fields") or []
                ],
            }

    out = {
        "capturedAt": __import__("datetime").datetime.now(__import__("datetime").timezone.utc).isoformat(),
        "reference": BASE + (" with Host " + host if host else ""),
        "readOnly": True,
        "credentials": "access token read from a /tmp state file; values not stored here",
        "liveness": alive,
        "introspection": rows,
        "shape": shape,
        "sseFirstLines": stream,
        "note": (
            "opening the subscription performs no mutation, so only the initial frame is"
            " observable; an updated frame with a real diff requires a write"
        ),
    }
    text = json.dumps(out, indent=1)
    if "Bearer" in text or (token and token in text):
        print("refusing to write: credential leaked into the artifact")
        return 2
    with open(OUT, "w") as fh:
        fh.write(text + "\n")
    print("wrote", OUT)
    print(json.dumps(shape, indent=1)[:2500])
    print("sse:", json.dumps(stream)[:800])
    return 0


if __name__ == "__main__":
    sys.exit(main())
