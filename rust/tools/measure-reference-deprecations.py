"""Count the deprecations the RUNNING reference publishes, per plane, from live introspection.

`deprecation-census.py` counts Nest decorators in the source tree. This answers the other question:
what the live schema actually returns for `isDeprecated`/`deprecationReason` on object fields, root
fields, arguments, input fields and enum values - so the port-side gap list is built from wire
evidence rather than declarations that may never be mounted on a plane.

Read-only against the reference: one introspection query per plane, no mutating operation.
"""

import json
import sys
import urllib.error
import urllib.request
from collections import OrderedDict

REF_ORIGIN = "http://127.0.0.1:3001"
REF_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
PLANES = ("/metadata", "/graphql")
ROOTS = ("Query", "Mutation", "Subscription")

BULK = (
    "query T{ __schema { types { kind name "
    "fields(includeDeprecated: true){ name isDeprecated deprecationReason "
    "args(includeDeprecated: true){ name isDeprecated deprecationReason } } "
    "inputFields(includeDeprecated: true){ name isDeprecated deprecationReason } "
    "enumValues(includeDeprecated: true){ name isDeprecated deprecationReason } "
    "} } }"
)


def post(url, token, host):
    req = urllib.request.Request(url, data=json.dumps({"query": BULK}).encode(), method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Host", host)
    req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=120) as resp:
            return json.loads(resp.read().decode()), None
    except urllib.error.HTTPError as err:
        return None, "HTTP %s %s" % (err.code, err.read().decode()[:240])
    except Exception as err:  # noqa: BLE001
        return None, "%s: %s" % (type(err).__name__, err)


def load_token(path):
    data = json.load(open(path))
    for key in ("accessToken", "token", "accessOrWorkspaceAgnosticToken"):
        if isinstance(data.get(key), str) and data[key].count(".") == 2:
            return data[key]
    for value in data.values():
        if isinstance(value, str) and value.count(".") == 2:
            return value
    raise SystemExit("no JWT-shaped field in %s (keys: %s)" % (path, sorted(data)))


def rows_for(node):
    name = node.get("name") or ""
    if name.startswith("__"):
        return
    bucket = "rootFields" if name in ROOTS else "objectFields"
    for field in node.get("fields") or []:
        if field.get("isDeprecated"):
            yield bucket, OrderedDict((("type", name), ("field", field["name"]),
                                       ("reason", field.get("deprecationReason"))))
        for arg in field.get("args") or []:
            if arg.get("isDeprecated"):
                yield "arguments", OrderedDict((("type", name), ("field", field["name"]),
                                                ("arg", arg["name"]),
                                                ("reason", arg.get("deprecationReason"))))
    for value in node.get("inputFields") or []:
        if value.get("isDeprecated"):
            yield "inputFields", OrderedDict((("type", name), ("kind", node.get("kind")),
                                              ("inputField", value["name"]),
                                              ("reason", value.get("deprecationReason"))))
    for value in node.get("enumValues") or []:
        if value.get("isDeprecated"):
            yield "enumValues", OrderedDict((("type", name), ("enumValue", value["name"]),
                                             ("reason", value.get("deprecationReason"))))


def main():
    argv = sys.argv[1:]
    token = load_token(argv[0] if argv else "/tmp/ref-token-creds.json")
    origin = argv[1] if len(argv) > 1 else REF_ORIGIN
    host = argv[2] if len(argv) > 2 else REF_HOST
    planes = argv[3].split(",") if len(argv) > 3 else list(PLANES)
    out = OrderedDict((("referenceOrigin", origin), ("virtualHost", host),
                       ("planes", OrderedDict())))
    for plane in planes:
        payload, error = post(origin + plane, token, host)
        if error or not payload or "data" not in payload:
            out["planes"][plane] = OrderedDict((("error", error or json.dumps(payload)[:240]),))
            continue
        types = payload["data"]["__schema"]["types"]
        buckets = OrderedDict((k, []) for k in
                              ("objectFields", "rootFields", "arguments", "inputFields", "enumValues"))
        for node in types:
            for bucket, row in rows_for(node):
                buckets[bucket].append(row)
        buckets["total"] = sum(len(v) for k, v in buckets.items() if isinstance(v, list))
        out["planes"][plane] = OrderedDict((("typesIntrospected", len(types)), ("deprecations", buckets)))
    json.dump(out, sys.stdout, indent=1)
    print()
    return 0 if out["planes"] and not any("error" in v for v in out["planes"].values()) else 1


if __name__ == "__main__":
    sys.exit(main())
