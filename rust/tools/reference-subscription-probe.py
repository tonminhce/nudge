import json
import os
import sys
import urllib.error
import urllib.request

BASE = os.environ.get("REF_ORIGIN", "http://127.0.0.1:3001")
TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/sub-ref-token.json")
OUT = os.path.join(os.path.dirname(__file__), "..", "parity", "backend",
                   "subscription-refusal-reference-2026-12-02.json")

CREDENTIAL_LESS = [
    ("/graphql", "subscription { bogusZzz { id } }"),
    ("/graphql", "{ __schema { subscriptionType { name } } }"),
    ("/metadata", "subscription { eventLogsLive { id } }"),
    ("/metadata", "subscription { bogusZzz { id } }"),
    ("/metadata", "{ __schema { subscriptionType { name } } }"),
]

AUTHED = [
    ("/graphql", "subscription { bogusZzz { id } }"),
    ("/graphql", "subscription { eventLogsLive(table: PEOPLE) { id } }"),
    ("/graphql", "{ __schema { subscriptionType { name } } }"),
    ("/metadata", "subscription { eventLogsLive(table: PEOPLE) { __typename } }"),
    ("/metadata", "subscription { eventLogsLive(table: PEOPLE) { id } }"),
    ("/metadata", "subscription { bogusZzz { id } }"),
    ("/metadata", "{ __schema { subscriptionType { name } } }"),
]

SHAPE = [
    ("subscription-type", "/metadata",
     "fragment T on __Type { kind name ofType { kind name ofType { kind name"
     " ofType { kind name ofType { kind name } } } } }\n"
     "query { __schema { subscriptionType { name fields { name description"
     " args { name defaultValue type { ...T } } type { ...T } } } } }"),
    ("event-log-record", "/metadata",
     'fragment T on __Type { kind name ofType { kind name ofType { kind name } } }\n'
     'query { __type(name: "EventLogRecord") { name kind fields { name type { ...T } } } }'),
    ("event-log-table", "/metadata",
     'query { __type(name: "EventLogTable") { name kind enumValues { name } } }'),
    ("core-subscription-type", "/graphql",
     "query { __schema { subscriptionType { name } } }"),
]


def post(path, query, token=None, host=None):
    req = urllib.request.Request(BASE + path,
                                 data=json.dumps({"query": query}).encode(),
                                 method="POST")
    req.add_header("Content-Type", "application/json")
    if token:
        req.add_header("Authorization", "Bearer " + token)
    if host:
        req.add_header("Host", host)
    rec = {"path": path, "query": query}
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            rec["status"] = resp.status
            rec["ct"] = resp.headers.get("content-type")
            body = resp.read().decode()
    except urllib.error.HTTPError as exc:
        rec["status"] = exc.code
        rec["ct"] = exc.headers.get("content-type")
        body = exc.read().decode()
    except Exception as exc:
        rec["status"] = None
        rec["error"] = repr(exc)
        return rec
    try:
        rec["body"] = json.loads(body)
    except json.JSONDecodeError:
        rec["body"] = body[:2500]
    return rec


def type_label(node):
    if not node:
        return "?"
    if node.get("kind") == "NON_NULL":
        return type_label(node.get("ofType")) + "!"
    if node.get("kind") == "LIST":
        return "[" + type_label(node.get("ofType")) + "]"
    return node.get("name") or "?"


def row_body(rows, label):
    for row in rows:
        if row.get("label") == label:
            return row.get("body")
    return None


def summary(shape_rows):
    out = {}
    sub = row_body(shape_rows, "subscription-type") or {}
    fields = (((sub.get("data") or {}).get("__schema") or {})
              .get("subscriptionType") or {}).get("fields") or []
    out["metadataSubscriptionFields"] = [
        "{}({}):{}".format(
            f["name"],
            ", ".join("{}: {}".format(a["name"], type_label(a.get("type"))) for a in f.get("args") or []),
            type_label(f.get("type")),
        )
        for f in fields
    ]
    table = (row_body(shape_rows, "event-log-table") or {}).get("data", {}).get("__type") or {}
    out["metadataEventLogTable"] = [v["name"] for v in table.get("enumValues") or []]
    record = (row_body(shape_rows, "event-log-record") or {}).get("data", {}).get("__type") or {}
    out["metadataEventLogRecordFields"] = [
        "{}: {}".format(f["name"], type_label(f.get("type"))) for f in record.get("fields") or []
    ]
    core = (row_body(shape_rows, "core-subscription-type") or {}).get("data", {}).get("__schema")
    out["coreGraphqlSubscriptionType"] = (core or {}).get("subscriptionType")
    return out


def main():
    token = None
    host = None
    if os.path.exists(TOKEN_FILE):
        state = json.load(open(TOKEN_FILE))
        token = state.get("accessToken")
        host = (state.get("origin") or "").split("//", 1)[-1].split("/", 1)[0] or None
    if not token and "--authed" in sys.argv:
        print("no access token in", TOKEN_FILE,
              "- mint one with renewToken(appToken:) on /metadata first")
        return 1

    credless = [post(p, q) for p, q in CREDENTIAL_LESS]
    out = {
        "capturedAt": "2026-12-02T16:44Z",
        "reference": BASE + (" with Host " + host if host else ""),
        "readOnly": True,
        "credentials": "access token through renewToken(appToken:) on /metadata; values not stored",
        "credentialLessProbe": credless,
    }
    if token:
        authed = [post(p, q, token, host) for p, q in AUTHED]
        shape = [dict(label=l, **post(p, q, token, host)) for l, p, q in SHAPE]
        out["authenticatedProbe"] = authed
        out["authenticatedShapeProbe"] = shape
        out["summary"] = summary(shape)
        out["coreSubscriptionRefusal"] = next(
            (a["body"] for a in authed if a["path"] == "/graphql" and "bogusZzz" in a["query"]), None)
    with open(OUT, "w") as fh:
        json.dump(out, fh, indent=1)
    print("wrote", OUT, "token_present", bool(token), "bearer_in_body", "Bearer" in json.dumps(out))
    if token:
        print(json.dumps(out["summary"], indent=1)[:1200])
    return 0


if __name__ == "__main__":
    sys.exit(main())
