"""Capture the reference/port declared output type for the 15 Select-typed record fields.

usage: capture-enum-field-types.py <token-json> <base-url> <host-header|-> <out-json>
"""

import json
import sys
import urllib.error
import urllib.request

FIELDS = [
    ("Task", "status"),
    ("CallRecording", "status"),
    ("CallRecording", "recordingRequestStatus"),
    ("WorkflowRun", "status"),
    ("MessageCampaign", "status"),
    ("WorkspaceMember", "dateFormat"),
    ("WorkspaceMember", "timeFormat"),
    ("WorkspaceMember", "numberFormat"),
    ("Blocklist", "scope"),
    ("MessageParticipant", "role"),
    ("Attachment", "fileCategory"),
    ("AgentChatThread", "conversationType"),
    ("CalendarEventParticipant", "responseStatus"),
    ("MessageChannelMessageAssociation", "direction"),
    ("Opportunity", "stage"),
]

DEPTH = "kind name ofType{kind name ofType{kind name ofType{kind name ofType{kind name}}}}"

TYPES = sorted({obj for obj, _ in FIELDS})


def main():
    token = json.load(open(sys.argv[1]))
    base = sys.argv[2]
    host = sys.argv[3]
    out_path = sys.argv[4]
    rows = {}
    for obj in TYPES:
        query = (
            '{ __type(name: "%s") { name kind fields(includeDeprecated: true) '
            "{ name type { %s } } } }" % (obj, DEPTH)
        )
        headers = {
            "Content-Type": "application/json",
            "Authorization": "Bearer " + token["token"],
        }
        if host and host != "-":
            headers["Host"] = host
        req = urllib.request.Request(
            base + "/graphql",
            data=json.dumps({"query": query}).encode(),
            headers=headers,
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=180) as resp:
                payload = json.loads(resp.read().decode())
        except urllib.error.HTTPError as err:
            rows[obj] = {"_http": err.code, "_body": err.read()[:600].decode("utf8", "replace")}
            continue
        if payload.get("errors"):
            rows[obj] = {"_errors": payload["errors"]}
            continue
        t = (payload.get("data") or {}).get("__type")
        if not t:
            rows[obj] = {"_missing": True}
            continue
        rows[obj] = {f["name"]: f["type"] for f in t.get("fields") or []}

    def render(chain):
        parts = []
        while chain:
            parts.append({"kind": chain.get("kind"), "name": chain.get("name")})
            chain = chain.get("ofType")
        return parts

    def graphql_name(chain):
        name = None
        suffix = ""
        while chain:
            kind = chain.get("kind")
            if chain.get("name"):
                name = chain["name"]
            if kind == "LIST":
                name = "[" + (name or "") + "]"
                suffix = ""
            elif kind == "NON_NULL":
                suffix = "!"
            chain = chain.get("ofType")
        return (name or "") + suffix

    verdict = []
    for obj, field in FIELDS:
        entry = rows.get(obj) or {}
        chain = entry.get(field)
        verdict.append(
            {
                "object": obj,
                "field": field,
                "type_chain": render(chain) if chain else None,
                "type_name": graphql_name(chain) if chain else None,
                "non_null": bool(chain and chain.get("kind") == "NON_NULL"),
                "object_error": entry.get("_errors") or entry.get("_http") or entry.get("_missing"),
            }
        )

    json.dump(
        {"base": base, "fields": verdict, "raw_types": rows},
        open(out_path, "w"),
        indent=2,
    )
    for v in verdict:
        print(
            "%s.%s -> %s (nonNull=%s)" % (v["object"], v["field"], v["type_name"], v["non_null"])
        )


if __name__ == "__main__":
    main()
