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


PREFERRED = ("people", "companies", "persons", "tasks", "notes")


def record_counts(url, hdrs):
    """`{pluralName: rows}` from the reference's own `objectRecordCounts` root, for candidate ordering.

    `objects` is a paginated connection whose first ten entries are all empty tables on the parity workspace
    (`timelineActivities`, `calendarEvents`, ...), so any pick that is not count-aware resolves an object with
    no rows and the pair leg degrades to the literal string `unresolved`.
    """
    _, _, doc = ask(url, "query{ objectRecordCounts{ objectNamePlural totalCount } }", hdrs)
    rows = (doc_of(doc).get("data") or {}).get("objectRecordCounts")
    if not isinstance(rows, list):
        return {}
    out = {}
    for r in rows:
        try:
            out[str(r.get("objectNamePlural"))] = int(r.get("totalCount") or 0)
        except (TypeError, ValueError):
            continue
    return out


def resolve_objects(url, hdrs):
    """Every `(id, pluralName)` the plane lists, the ones with rows first.

    This used to return `rows[0]` of the un-paginated read, which on the reference is `timelineActivities` - an
    empty table. The row then scored the UUID coercion phase split instead of a real object/record pair, and the
    PR-37 ceiling was filed as a dead token; the token was fine, the pick was not.
    """
    counts = record_counts(url, hdrs)
    for query in (
        # `objects` is a connection with no `first`/`after` - the page size is an argument on `paging`, and the
        # bare read stops at ten entries, all of them empty tables on the reference parity workspace. Measured:
        # bare = 10 edges, `paging:{first:200}` = 38, and only the second contains `companies`.
        "query{ objects(paging: {first: 200}){ edges{ node{ id namePlural } } } }",
        "query{ objects(paging: {first: 200}){ edges{ node{ id pluralName } } } }",
        "query{ objects{ edges{ node{ id namePlural } } } }",
        "query{ objects{ edges{ node{ id pluralName } } } }",
        "query{ objects{ id pluralName } }",
    ):
        _, _, doc = ask(url, query, hdrs)
        rows = connection_or_list((doc_of(doc).get("data") or {}).get("objects"))
        out = []
        for row in rows:
            name = row.get("pluralName") or row.get("namePlural")
            if row.get("id") and name:
                out.append((str(row["id"]), str(name)))
        if out:
            out.sort(key=lambda t: (-counts.get(t[1], 0), t[1].lower() not in PREFERRED, t[1]))
            return out
    return []


def resolve_record(url, hdrs, cands):
    """Walk candidate objects, and try the metadata plane before the core one.

    The record roots for standard objects are served on `/metadata`; `/graphql` was the only plane asked, which
    is the second half of why a real pair was never found.
    """
    for obj_id, plural in cands[:8]:
        for path in ("/metadata", "/graphql"):
            for query in (
                "query{ %s{ edges{ node{ id } } } }" % plural,
                "query{ %s(limit: 1){ edges{ node{ id } } } }" % plural,
                "query{ %s{ id } }" % plural,
            ):
                _, _, doc = ask(url, query, hdrs, path=path)
                for row in connection_or_list((doc_of(doc).get("data") or {}).get(plural)):
                    if row.get("id"):
                        return obj_id, str(row["id"]), "%s+%s" % (query, path)
    return "unresolved", "unresolved", "none"


def host_of(token, base):
    # A port token minted locally carries no `origin`; the reference's does and the container routes by it.
    return urllib.parse.urlsplit(token["origin"]).netloc if token.get("origin") else urllib.parse.urlsplit(base).netloc


for label, url, hdrs in (
    ("ref", REF, headers(REF_TOKEN, REF, host_of(REF_TOKEN, REF))),
    ("port", PORT, headers(PORT_TOKEN, PORT, host_of(PORT_TOKEN, PORT))),
):
    print("CENSUS_%s_BEFORE=%s" % (label.upper(), census(url, hdrs)))
    cands = resolve_objects(url, hdrs)
    obj_id, rec_id, rec_query = resolve_record(url, hdrs, cands)
    plural = dict(cands).get(obj_id, "companies")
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
    # Both sides get a core-plane reading. This loop used to be `if label == "port"`, which left PR-23 and PR-25
    # permanently CEILING: the port's core answer had no same-plane reference counterpart anywhere, so the
    # emitter could not tell a plane split from a behaviour gap even when both servers were up.
    for name, query, variables in legs[3:]:
        status, hdr, doc = ask(url, query, hdrs, variables, path="/graphql")
        print("side=%s plane=core leg=%s %s" % (label, name, shape(status, hdr, doc)))
    print("CENSUS_%s_AFTER=%s" % (label.upper(), census(url, hdrs)))
