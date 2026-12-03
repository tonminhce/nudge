#!/usr/bin/env python3
"""#168 two-sided capture: the view and viewField node keys on `/metadata`.

Read-only queries on both sides. Usage:

  python3 rust/parity/meta-converge/probe-168-view-viewfield-keys.py OUT.json \
      reference /tmp/mc-ref-token.json http://127.0.0.1:3001 \
      port /tmp/mc-port-token.json http://127.0.0.1:3051

A token file whose `origin` carries a `.localhost:` host is treated as the
reference app origin and replayed as the `Host` header against 127.0.0.1.
"""

import json
import sys
import urllib.error
import urllib.request

VIEW_KEYS = [
    "id",
    "workspaceId",
    "isSystemSideEffect",
    "objectMetadataId",
    "universalIdentifier",
    "createdAt",
    "updatedAt",
    "name",
    "key",
    "position",
    "icon",
]

VIEW_FIELD_KEYS = [
    "id",
    "workspaceId",
    "applicationId",
    "universalIdentifier",
    "isSystemSideEffect",
    "isCanonical",
    "isVisible",
    "isActive",
    "isOverridden",
    "aggregateOperation",
    "createdAt",
    "updatedAt",
    "deletedAt",
    "position",
    "size",
    "fieldMetadataId",
    "viewId",
    "viewFieldGroupId",
    "relationTargetFieldMetadataId",
]

FLAT = "query{ getViews(viewTypes:[TABLE]){ %s } }" % " ".join(VIEW_KEYS)
NESTED = "query{ getViews(viewTypes:[TABLE]){ id viewFields{ %s } } }" % " ".join(VIEW_FIELD_KEYS)
PORT_ONLY = ["isModified", "defaultViewType", "overrideLayout", "viewType", "totalItems"]
DOCS = [
    ("view-flat", FLAT),
    ("viewfield-nested", NESTED),
    ("view-port-only", "query{ getViews(viewTypes:[TABLE]){ %s } }" % " ".join(PORT_ONLY)),
]


def post(url, headers, query):
    body = json.dumps({"query": query}).encode()
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode()
        try:
            return error.code, json.loads(raw)
        except ValueError:
            return error.code, {"raw": raw[:400]}


def side(label, token_path, base_url):
    auth = json.load(open(token_path))
    headers = {"content-type": "application/json", "authorization": "Bearer " + auth["token"]}
    origin = auth.get("origin") or ""
    if ".localhost:" in origin:
        host = origin.split("://", 1)[1]
        headers["host"] = host
        base_url = "http://127.0.0.1:%s" % host.split(".localhost:")[1]

    rows = []
    for name, query in DOCS:
        http, body = post(base_url + "/metadata", headers, query)
        node = first_node(body, name == "view-flat" and ["getViews", "edges", "0"] or None)
        rows.append(
            {
                "side": label,
                "case": name,
                "query": query,
                "http": http,
                "answered": sorted(node.keys()) if isinstance(node, dict) else None,
                "errors": [e.get("message", "")[:160] for e in (body.get("errors") or [])],
                "body": body,
            }
        )
    return rows


def first_node(body, _unused=None):
    views = (body.get("data") or {}).get("getViews") or []
    if not views:
        return None
    node = views[0]
    fields = node.get("viewFields") or []
    if fields:
        nested = {k: v for k, v in fields[0].items() if k != "id"}
        if nested:
            return nested
    return node


def main():
    args = sys.argv[1:]
    out_path, sides = args[0], args[1:]
    rows = []
    for i in range(0, len(sides), 3):
        rows.extend(side(sides[i], sides[i + 1], sides[i + 2]))
    json.dump(rows, open(out_path, "w"), indent=1)

    for case in ("view-flat", "viewfield-nested", "view-port-only"):
        wanted = (
            VIEW_KEYS
            if case == "view-flat"
            else PORT_ONLY
            if case == "view-port-only"
            else VIEW_FIELD_KEYS
        )
        by_side = {r["side"]: r for r in rows if r["case"] == case}
        print("## %s" % case)
        for label, row in by_side.items():
            answered = row["answered"] or []
            missing = [k for k in wanted if k not in answered]
            extra = [k for k in answered if k not in wanted]
            print(
                "%-10s http=%s answered=%d missing=%s extra=%s errors=%d"
                % (label, row["http"], len(answered), missing or "-", extra or "-", len(row["errors"]))
            )
            for message in row["errors"][:3]:
                print("             error: %s" % message)
        if {"reference", "port"} <= set(by_side):
            ref = set(by_side["reference"]["answered"] or [])
            port = set(by_side["port"]["answered"] or [])
            print("delta ref-only=%s port-only=%s" % (sorted(ref - port) or "-", sorted(port - ref) or "-"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
