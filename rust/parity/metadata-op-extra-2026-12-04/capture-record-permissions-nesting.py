"""Pair the `recordPermissions` nesting contract, reference against port, with real ids per side.

`README.md` section 4 says four of the six `op-extra` rows close by moving a caller to the metadata
plane. The caller in `front-app/src/record_merge.rs:29` asks for

    recordPermissions(targets: $targets) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } }

so the fold only works if the port's `/metadata` resolves that nested selection the way the reference's
does. `legs-metadata-plane-answers.txt` shows three legs diverging, all by the same missing message.

Each side resolves its own `objectMetadataId` from its `/metadata` `objects` root and its own `recordId`
from its core plane, so no leg depends on the other side's data. Queries only, plus an
`objectRecordCounts` census before and after on both sides.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request
import uuid

REF = "http://127.0.0.1:3001"
PORT = os.environ.get("MC_PORT_ORIGIN", "http://127.0.0.1:3097")
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-az-ref-token.json")))
PORT_TOKEN = json.load(open(os.environ.get("MC_PORT_TOKEN_FILE", "/tmp/mc-az-port-token.json")))
BOGUS = str(uuid.uuid4())

SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
LEAF = "objectMetadataId recordId permissions"

CORE_QUERY = "query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS


def headers(token, origin, host):
    return {
        "Content-Type": "application/json",
        "Origin": origin,
        "Host": host,
        "Authorization": "Bearer " + token["token"],
    }


def lower(hdrs):
    return {k.lower(): v for k, v in hdrs.items()}


def post(url, path, payload, hdrs):
    raw = json.dumps(payload).encode()
    request = urllib.request.Request(url + path, data=raw, headers=hdrs, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=180) as resp:
            return resp.status, lower(resp.headers), resp.read(60_000)
    except urllib.error.HTTPError as err:
        return err.code, lower(err.headers), err.read(60_000)


def ask(url, query, hdrs, variables=None, path="/metadata"):
    payload = {"query": query}
    if variables is not None:
        payload["variables"] = variables
    return post(url, path, payload, hdrs)


def doc_of(doc):
    try:
        return json.loads(doc)
    except Exception:
        return {}


def shape(status, hdr, doc):
    parsed = doc_of(doc)
    data = parsed.get("data")
    errors = parsed.get("errors") or []
    codes = ",".join(
        "%s/%s" % ((e.get("extensions") or {}).get("code"), (e.get("extensions") or {}).get("subCode"))
        for e in errors
    )
    msgs = " || ".join(str(e.get("message"))[:150] for e in errors)
    if isinstance(data, dict):
        keys = []
        for key, value in data.items():
            if isinstance(value, dict):
                keys.append("%s{%s}" % (key, ",".join(sorted(value))))
            elif isinstance(value, list):
                inner = sorted(value[0]) if value and isinstance(value[0], dict) else ""
                detail = ""
                if value and isinstance(value[0], dict):
                    perms = value[0].get("permissions")
                    if isinstance(perms, dict):
                        detail = ",permissions{%s}" % ",".join(
                            "%s=%s" % (k, v) for k, v in sorted(perms.items())
                        )
                    elif perms is not None:
                        detail = ",permissions=%s" % type(perms).__name__
                keys.append("%s[%d]{%s%s}" % (key, len(value), inner, detail))
            else:
                keys.append("%s=%s" % (key, type(value).__name__))
        data_shape = " ".join(keys)
    else:
        data_shape = "data=%r" % (data,)
    return "http=%s ct=%s len=%s data:%s errors=%d codes=[%s] msgs=%s" % (
        status,
        hdr.get("content-type", "-"),
        len(doc),
        data_shape,
        len(errors),
        codes,
        msgs,
    )


def census(url, hdrs):
    _, _, doc = ask(url, "query{ objectRecordCounts{ objectNamePlural totalCount } }", hdrs)
    rows = (doc_of(doc).get("data") or {}).get("objectRecordCounts")
    if not isinstance(rows, list):
        return "unavailable"
    return "objects=%d records=%d" % (len(rows), sum(int(r["totalCount"]) for r in rows))


def connection_or_list(node):
    if isinstance(node, dict):
        edges = node.get("edges") or []
        return [e.get("node") for e in edges if isinstance(e, dict)]
    if isinstance(node, list):
        return [r for r in node if isinstance(r, dict)]
    return []


def resolve_object(url, hdrs):
    for query in (
        "query{ objects{ edges{ node{ id pluralName } } } }",
        "query{ objects{ id pluralName } }",
        "query{ objects{ edges{ node{ id namePlural } } } }",
    ):
        _, _, doc = ask(url, query, hdrs)
        rows = connection_or_list((doc_of(doc).get("data") or {}).get("objects"))
        for row in rows:
            name = row.get("pluralName") or row.get("namePlural")
            if row.get("id") and name:
                return str(row["id"]), str(name)
    return "unresolved", "companies"


def resolve_record(url, hdrs, plural):
    for query in (
        "query{ %s{ edges{ node{ id } } } }" % plural,
        "query{ %s(limit: 1){ edges{ node{ id } } } }" % plural,
        "query{ %s{ id } }" % plural,
    ):
        _, _, doc = ask(url, query, hdrs, path="/graphql")
        for row in connection_or_list((doc_of(doc).get("data") or {}).get(plural)):
            if row.get("id"):
                return str(row["id"]), query
    return "unresolved", "none"


for label, url, hdrs in (
    ("ref", REF, headers(REF_TOKEN, REF, urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc)),
    ("port", PORT, headers(PORT_TOKEN, PORT, urllib.parse.urlsplit(PORT_TOKEN["origin"]).netloc)),
):
    print("CENSUS_%s_BEFORE=%s" % (label.upper(), census(url, hdrs)))
    obj_id, plural = resolve_object(url, hdrs)
    rec_id, rec_query = resolve_record(url, hdrs, plural)
    print("RESOLVE_%s object=%s plural=%s record=%s via=%s" % (label.upper(), obj_id, plural, rec_id, rec_query))

    legs = (
        ("rp-leaf-no-subfields", "query{ recordPermissions(targets: []) { %s } }" % LEAF, None),
        ("rp-empty-list-sub", "query{ recordPermissions(targets: []) { %s } }" % SUBS, None),
        ("rp-bogus-subfield", "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { notAFlag } } }", None),
        ("rp-unknown-pair-sub", CORE_QUERY, {"targets": [{"objectMetadataId": BOGUS, "recordId": BOGUS}]}),
        (
            "rp-real-pair-sub",
            CORE_QUERY,
            {"targets": [{"objectMetadataId": obj_id, "recordId": rec_id}]},
        ),
    )
    for name, query, variables in legs:
        status, hdr, doc = ask(url, query, hdrs, variables)
        print("side=%s plane=metadata leg=%s %s" % (label, name, shape(status, hdr, doc)))
    if label == "port":
        for name, query, variables in legs[3:]:
            status, hdr, doc = ask(url, query, hdrs, variables, path="/graphql")
            print("side=port plane=core leg=%s %s" % (name, shape(status, hdr, doc)))
    print("CENSUS_%s_AFTER=%s" % (label.upper(), census(url, hdrs)))
