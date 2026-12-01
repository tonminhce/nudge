"""Dump the reference declared field types for the shapes the Nudge handlers must match."""

import json
import urllib.request

REF = json.load(open("/tmp/ref-token-creds.json"))
HOST = REF["origin"].split("://", 1)[1]


def gq(endpoint, query):
    req = urllib.request.Request(
        "http://127.0.0.1:3001" + endpoint,
        data=json.dumps({"query": query}).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + REF["token"],
            "Host": HOST,
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=120) as r:
        return json.loads(r.read())


def flat(t):
    parts = []
    while t:
        parts.append({"kind": t.get("kind"), "name": t.get("name")})
        t = t.get("ofType")
    return parts


FIELDS = (
    "fields(includeDeprecated:true){name args{name type{kind name ofType{kind name "
    "ofType{kind name}}}} type{kind name ofType{kind name ofType{kind name "
    "ofType{kind name ofType{kind name}}}}}}"
)

METADATA_TYPES = [
    "View",
    "ViewField",
    "ViewGroup",
    "ViewFilter",
    "ViewFilterGroup",
    "ViewSort",
    "Object",
    "ObjectConnection",
    "ObjectEdge",
    "PageInfo",
    "Field",
    "Index",
    "IndexField",
    "SearchField",
    "PageLayout",
    "PageLayoutTab",
    "PageLayoutWidget",
    "NavigationMenuItem",
    "CommandMenuItem",
    "FrontComponent",
    "LogicFunction",
    "ConnectedAccountPublicDTO",
    "Application",
    "ApplicationRegistration",
    "MinimalMetadata",
    "MinimalObjectMetadata",
    "MinimalView",
    "CollectionHash",
    "CheckUserExist",
    "Analytics",
]

CORE_TYPES = [
    "WorkspaceMember",
    "PersonConnection",
    "PersonEdge",
    "FullName",
    "Actor",
    "CompanyConnection",
    "CompanyEdge",
    "TaskConnection",
    "OpportunityConnection",
    "TimelineActivityConnection",
    "AgentMessageConnection",
    "AgentMessageReactionConnection",
    "AgentChatThreadParticipantConnection",
    "BlocklistConnection",
]

schema = {}
for name in METADATA_TYPES:
    d = gq("/metadata", "{__type(name:\"%s\"){kind name %s enumValues{name}}}" % (name, FIELDS))
    schema["metadata:" + name] = (d.get("data") or {}).get("__type")
for name in CORE_TYPES:
    d = gq("/graphql", "{__type(name:\"%s\"){kind name %s enumValues{name}}}" % (name, FIELDS))
    schema["core:" + name] = (d.get("data") or {}).get("__type")

simple = {}
for key, t in schema.items():
    if not t:
        simple[key] = None
        continue
    simple[key] = {
        "kind": t.get("kind"),
        "fields": {
            f["name"]: {"args": [a["name"] for a in f.get("args") or []], "type": flat(f["type"])}
            for f in t.get("fields") or []
        },
        "enumValues": [e["name"] for e in t.get("enumValues") or []],
    }

json.dump(simple, open("/tmp/ref-schema.json", "w"), indent=1, sort_keys=True)
missing = [k for k, v in simple.items() if v is None]
print("types dumped:", len(simple), "missing:", missing)
