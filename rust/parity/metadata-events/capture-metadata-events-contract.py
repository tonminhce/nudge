import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request

BASE = os.environ.get("CAPTURE_ORIGIN", "http://127.0.0.1:3001")
TOKEN_FILE = os.environ.get("CAPTURE_TOKEN_FILE", "/tmp/meta-events-ref-token.json")
REDIS_PORT = os.environ.get("REDIS_PORT", "6379")
PLANE = os.environ.get("CAPTURE_PLANE", "reference")
DAY = os.environ.get("CAPTURE_DAY", "2026-12-03")
OUT = os.path.join(
    os.path.dirname(__file__),
    "%s-metadata-events-%s.json" % (PLANE, DAY),
)

TYPE_LABEL = (
    "fragment T on __Type { kind name ofType { kind name ofType { kind name ofType {"
    " kind name ofType { kind name } } } } }"
)

FLAT_PREFIX = os.environ.get(
    "FLAT_PREFIX", "engine:workspace:" if PLANE == "reference" else ""
)
FLAT_MAPS = [
    "flatRoleMaps",
    "flatRoleTargetMaps",
    "flatPermissionFlagMaps",
    "flatRolePermissionFlagMaps",
    "flatViewMaps",
    "flatObjectMetadataMaps",
    "flatFieldMetadataMaps",
]

ROOT_QUERIES = [
    ("event-subscription", "EventSubscription", True),
    ("metadata-event", "MetadataEvent", True),
    ("subscription-root", None, True),
    ("role", "Role", True),
]

WALK_PATTERN = re.compile(
    r"^(Metadata|WorkspaceBroadcast|EventSubscription|ObjectRecordEvent|JobStatus"
    r"|QueueJob|Event|Role|GrantedContext|PermissionFlag)"
)
SCALARS = {"String", "Boolean", "Int", "Float", "ID", "UUID", "JSON", "DateTime"}
MAX_WALK_TYPES = 45


def label(node):
    if not node:
        return "?"
    if node.get("kind") == "NON_NULL":
        return label(node.get("ofType")) + "!"
    if node.get("kind") == "LIST":
        return "[" + label(node.get("ofType")) + "]"
    return node.get("name") or "?"


def bare(name):
    return name.replace("!", "").replace("[", "").replace("]", "").strip()


def post(path, query, token=None, host=None):
    req = urllib.request.Request(
        BASE + path, data=json.dumps({"query": query}).encode(), method="POST"
    )
    req.add_header("Content-Type", "application/json")
    if token:
        req.add_header("Authorization", "Bearer " + token)
    if host:
        req.add_header("Host", host)
    rec = {"path": path, "query": query.strip()[:200]}
    try:
        with urllib.request.urlopen(req, timeout=45) as resp:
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


def type_query(name, with_fields):
    sel = "name kind description possibleTypes { name } enumValues { name }"
    if with_fields:
        sel += " fields { name type { ...T } }"
    return TYPE_LABEL + " query { __type(name: \"%s\") { %s } }" % (name, sel)


def flatten(info):
    return {
        "name": info.get("name"),
        "kind": info.get("kind"),
        "description": (info.get("description") or "")[:200] or None,
        "possibleTypes": [t.get("name") for t in info.get("possibleTypes") or []],
        "enumValues": [t.get("name") for t in info.get("enumValues") or []],
        "fields": [
            "{}: {}".format(f["name"], label(f.get("type")))
            for f in info.get("fields") or []
        ],
    }


def sse_open(path, payload, token, host, lines=16, seconds=30):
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
            deadline = time.time() + seconds
            while len(captured) < lines and time.time() < deadline:
                raw = resp.readline()
                if not raw:
                    break
                captured.append(raw.decode("utf-8", "replace").rstrip("\r\n"))
    except Exception as exc:
        return {"error": repr(exc), "headers": headers, "lines": captured}
    return {"headers": headers, "lines": captured}


def redis(*args):
    try:
        out = subprocess.run(
            ["redis-cli", "-p", REDIS_PORT, *args],
            capture_output=True,
            text=True,
            timeout=30,
        )
        return out.stdout.rstrip("\n")
    except Exception as exc:
        return "error: %r" % (exc,)


def redis_shape(workspace):
    keys = {}
    for name in FLAT_MAPS:
        for suffix in ("data", "hash"):
            key = "%s%s:%s:%s" % (FLAT_PREFIX, name, workspace, suffix)
            if suffix == "hash":
                keys[key] = {"type": redis("TYPE", key), "value": redis("GET", key)}
                continue
            fields = redis("HKEYS", key).splitlines()[:1]
            entry = {"type": redis("TYPE", key), "length": redis("HLEN", key)}
            if fields:
                raw = redis("HGET", key, fields[0]).splitlines()
                raw = raw[0] if raw else ""
                try:
                    entry["sample_entry_json_keys"] = sorted(json.loads(raw).keys())
                except Exception:
                    entry["sample_entry_unparsed_length"] = len(raw)
            keys[key] = entry
    return {
        "flatMaps": keys,
        "subscriptionKeys": redis("--scan", "--pattern", "engine:subscriptions:*").splitlines()[:10],
        "eventStreamChannels": redis("PUBSUB", "CHANNELS", "*EVENT_STREAM*").splitlines()[:10],
        "note": (
            "token values, key counts and entry field-name sets only; no record data from"
            " the workspace is copied into this artifact"
        ),
    }


def main():
    if not os.path.exists(TOKEN_FILE):
        print("no access token in", TOKEN_FILE)
        return 1
    state = json.load(open(TOKEN_FILE))
    token = state.get("accessToken") or state.get("token")
    workspace = state.get("workspaceId") or ""
    host = (state.get("origin") or "").split("//", 1)[-1].split("/", 1)[0] or None

    alive = post("/metadata", "query { __typename }", token, host)
    rows = []
    errors = {}
    if alive.get("status") == 200:
        for name, target, fields in ROOT_QUERIES:
            if target is None:
                query = TYPE_LABEL + (
                    " query { __schema { subscriptionType { name fields { name args { name"
                    " type { ...T } defaultValue } type { ...T } } } } }"
                )
            else:
                query = type_query(target, fields)
            rows.append(dict(label=name, **post("/metadata", query, token, host)))

    shape = {}
    queue = []
    for row in rows:
        body = row.get("body") if isinstance(row.get("body"), dict) else {}
        if body.get("errors"):
            errors[row["label"]] = body["errors"]
        data = body.get("data") or {}
        schema = data.get("__schema")
        if row["label"] == "subscription-root" and schema:
            fields = (((schema or {}).get("subscriptionType") or {}).get("fields") or [])
            shape["subscriptionRootFields"] = [
                "{}({}): {}".format(
                    f["name"],
                    ", ".join(
                        "{}: {}{}".format(
                            a["name"],
                            label(a.get("type")),
                            " = " + a["defaultValue"] if a.get("defaultValue") else "",
                        )
                        for a in f.get("args") or []
                    ),
                    label(f.get("type")),
                )
                for f in fields
            ]
            queue.extend("EventSubscription")
        info = data.get("__type")
        if info:
            flat = flatten(info)
            shape[row["label"]] = flat
            queue.extend(flat["possibleTypes"])
            for field in flat["fields"]:
                queue.append(bare(field.split(":", 1)[1]))
            if row["label"] in ("event-subscription", "metadata-event-union"):
                for field in flat["fields"]:
                    queue.append(bare(field.split(":", 1)[1]))

    seen = {k for k in shape}
    walked = 0
    while queue and walked < MAX_WALK_TYPES:
        name = bare(queue.pop(0))
        if not name or name in seen or name in SCALARS or not WALK_PATTERN.match(name):
            continue
        seen.add(name)
        walked += 1
        row = dict(label=name, **post("/metadata", type_query(name, True), token, host))
        body = row.get("body") if isinstance(row.get("body"), dict) else {}
        if body.get("errors"):
            errors[name] = body["errors"]
            continue
        info = (body.get("data") or {}).get("__type")
        if not info:
            continue
        flat = flatten(info)
        shape["type:" + name] = flat
        queue.extend(flat["possibleTypes"])
        for field in flat["fields"]:
            queue.append(bare(field.split(":", 1)[1]))

    stream = None
    if alive.get("status") == 200:
        stream = sse_open(
            "/metadata",
            {
                "query": (
                    "subscription OnEventSubscription($eventStreamId: String!) {"
                    " onEventSubscription(eventStreamId: $eventStreamId) {"
                    " eventStreamId metadataEvents { __typename } } }"
                ),
                "variables": {"eventStreamId": "meta-events-lane-read-only-2026-12-03"},
            },
            token,
            host,
        )

    out = {
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "plane": PLANE,
        "origin": BASE + (" with Host " + host if host else ""),
        "workspaceId": workspace,
        "readOnly": PLANE == "reference",
        "credentials": "access token read from a /tmp state file; values not stored here",
        "redis": REDIS_PORT,
        "liveness": alive,
        "introspection": rows,
        "introspectionErrors": errors,
        "shape": shape,
        "sseFirstLines": stream,
    }
    if workspace and os.environ.get("CAPTURE_REDIS"):
        out["redisShape"] = redis_shape(workspace)
    text = json.dumps(out, indent=1)
    if "Bearer" in text or (token and token in text):
        print("refusing to write: credential leaked into the artifact")
        return 2
    with open(OUT, "w") as fh:
        fh.write(text + "\n")
    print("wrote", OUT, len(text), "bytes")
    print("shape keys:", sorted(shape.keys()))
    print("errors:", sorted(errors.keys()))
    print("union:", json.dumps(shape.get("metadata-event-union"))[:600])
    print("sse:", json.dumps(stream)[:500])
    return 0


if __name__ == "__main__":
    sys.exit(main())
