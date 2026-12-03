#!/usr/bin/env python3
"""Read-only reference leg for task #168: the values behind the keys each metadata
GraphQL type accepts.

The accepted/rejected split is already measured (mc-ref-view-graphql-keys.json,
mc-ref-viewfield-graphql-keys.json, mc-ref-family-keys.json). Requesting a rejected
key makes the whole document fail, so this script sends only accepted keys and
records what the reference answers for them on real rows.

Usage: python3 rust/parity/meta-converge/probe-reference-view-values.py \
           /tmp/mc-ref-token.json out.json
"""

import json
import sys
import urllib.error
import urllib.request

VIEW_KEYS = [
    "id",
    "name",
    "key",
    "workspaceId",
    "isSystemSideEffect",
    "universalIdentifier",
    "applicationId",
    "applicationUniversalIdentifier",
    "objectMetadataUniversalIdentifier",
    "createdAt",
    "updatedAt",
    "deletedAt",
    "createdByUserWorkspaceId",
    "isActive",
    "objectMetadataId",
    "overrides",
]

VIEW_FIELD_KEYS = [
    "id",
    "workspaceId",
    "applicationId",
    "universalIdentifier",
    "isSystemSideEffect",
    "isCanonical",
    "isVisible",
    "isOverridden",
    "position",
    "size",
    "aggregateOperation",
    "viewFieldGroupId",
    "relationTargetFieldMetadataId",
    "fieldMetadataId",
    "viewId",
    "isActive",
    "createdAt",
    "updatedAt",
    "deletedAt",
]

NESTED_KEYS = ["id", "workspaceId", "createdAt", "updatedAt"]
NESTED_TYPES = ["viewFilters", "viewFilterGroups", "viewGroups", "viewSorts"]


def main():
    token_path, out_path = sys.argv[1:3]
    auth = json.load(open(token_path))
    host = auth["origin"].split("://", 1)[1]
    url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
    headers = {
        "content-type": "application/json",
        "host": host,
        "authorization": "Bearer " + auth["token"],
    }

    def call(query):
        request = urllib.request.Request(
            url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return json.loads(response.read().decode())
        except urllib.error.HTTPError as error:
            return json.loads(error.read().decode())

    def per_key(root, keys, nested=(), arguments=""):
        """One document per key so a rejected name only costs that key's row."""
        answers = {}
        for key in keys:
            body = call("query{ %s%s{ %s } }" % (root, arguments, key))
            errors = body.get("errors") or []
            if errors:
                answers[key] = {"rejected": errors[0]["message"][:120]}
                continue
            rows = (body.get("data") or {}).get(root) or []
            answers[key] = {"values": [row.get(key) for row in rows[:3]]}
        for child in nested:
            body = call(
                "query{ %s%s{ %s{ %s } } }" % (root, arguments, child, " ".join(NESTED_KEYS))
            )
            errors = body.get("errors") or []
            rows = (body.get("data") or {}).get(root) or []
            nested_rows = [item for row in rows for item in (row.get(child) or [])]
            answers[child] = (
                {"rejected": errors[0]["message"][:120]}
                if errors
                else {"rowCount": len(nested_rows), "first": nested_rows[:2]}
            )
        return answers

    views_root = call("query{ getViews{ id name } }")
    views = (views_root.get("data") or {}).get("getViews") or []
    view_id = next(
        (row["id"] for row in views if row.get("id")),
        None,
    )
    out = {
        "viewIdUsed": view_id,
        "views": per_key("getViews", VIEW_KEYS, NESTED_TYPES),
        "viewFields": per_key(
            "getViewFields", VIEW_FIELD_KEYS, (), '(viewId:"%s")' % view_id if view_id else ""
        ),
    }
    json.dump(out, open(out_path, "w"), indent=1)
    for family in ("views", "viewFields"):
        rejected = [k for k, v in out[family].items() if "rejected" in v]
        answered = {k: v for k, v in out[family].items() if "rejected" not in v}
        print("%s: %d accepted keys probed, %d rejected" % (family, len(answered), len(rejected)))
        for key in list(answered)[:24]:
            print("   %-40s %s" % (key, json.dumps(answered[key])[:120]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
