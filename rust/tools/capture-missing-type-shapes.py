import json
import os
import urllib.request

REF_METADATA = os.environ.get("REF_METADATA", "http://127.0.0.1:3001/metadata")
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
OUT = os.environ.get(
    "OUT_FILE", "rust/parity/metadata-missing-types/ref-type-shapes.json"
)

TYPES = [
    "Webhook",
    "ObjectRecordEvent",
    "ObjectRecordEventProperties",
    "ObjectRecordEventWithQueryIds",
    "MetadataEvent",
    "EventLogPageInfo",
    "EnqueuedJob",
    "PermissionFlag",
    "MarketplaceAppRoleObjectPermission",
    "MarketplaceAppRoleFieldPermission",
    "UpsertRowLevelPermissionRulesResult",
]

QUERY = """
query IntrospectType($name: String!) {
  __type(name: $name) {
    kind
    name
    fields(includeDeprecated: true) {
      name
      description
      args { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } }
      type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
    }
    inputFields { name type { kind name ofType { kind name } } }
    enumValues(includeDeprecated: true) { name }
  }
}
"""


def load_token():
    raw = json.load(open(REF_TOKEN_FILE, encoding="utf-8"))
    if isinstance(raw, str):
        return raw
    for key in ("token", "accessToken", "access_token", "jwt"):
        if key in raw:
            return raw[key]
    raise SystemExit("no token field in %s (keys: %s)" % (REF_TOKEN_FILE, sorted(raw)))


def post(query, variables):
    body = json.dumps({"query": query, "variables": variables}).encode("utf-8")
    req = urllib.request.Request(
        REF_METADATA,
        data=body,
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + load_token(),
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode("utf-8"))


def main():
    out = {"reference": REF_METADATA, "types": {}}
    for name in TYPES:
        payload = post(QUERY, {"name": name})
        entry = payload.get("data", {}).get("__type")
        if entry is None:
            out["types"][name] = {"present": False, "errors": payload.get("errors")}
            continue
        fields = []
        for f in entry.get("fields") or []:
            t = f.get("type") or {}
            fields.append(
                {
                    "name": f.get("name"),
                    "type": render(t),
                    "args": [
                        {"name": a.get("name"), "type": render(a.get("type") or {})}
                        for a in (f.get("args") or [])
                    ],
                }
            )
        out["types"][name] = {
            "present": True,
            "kind": entry.get("kind"),
            "fields": fields,
            "inputFields": [
                {"name": i.get("name"), "type": render(i.get("type") or {})}
                for i in (entry.get("inputFields") or [])
            ],
            "enumValues": [e.get("name") for e in (entry.get("enumValues") or [])],
        }
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=2, sort_keys=True)
    for name, entry in out["types"].items():
        if entry.get("present"):
            print(
                "%-42s %s  fields=%d inputs=%d enums=%d"
                % (
                    name,
                    entry["kind"],
                    len(entry["fields"]),
                    len(entry["inputFields"]),
                    len(entry["enumValues"]),
                )
            )
        else:
            print("%-42s ABSENT (%s)" % (name, entry.get("errors")))
    print("wrote %s" % OUT)


def render(t):
    if not t:
        return "?"
    if t.get("name"):
        return t["name"]
    inner = t.get("ofType")
    if inner:
        return "%s<%s>" % (t.get("kind"), render(inner))
    return t.get("kind") or "?"


if __name__ == "__main__":
    main()
