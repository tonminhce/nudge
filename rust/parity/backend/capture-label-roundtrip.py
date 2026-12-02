#!/usr/bin/env python3
"""Round-trip the label contract: create a scratch object on the port, read its system field labels.

Nothing is written to the reference; its labels come from the stored capture. The scratch object is
destroyed with the port's own deleteOneObject and the row counts are reported before/after.
"""

import json
import urllib.request

PORT = "http://127.0.0.1:3041"
ART = (
    "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/obj-field-naming/"
    "rust/parity/backend/probe-fields-reference-2026-12-03.json"
)


def post(token, query, mutation=None):
    body = json.dumps({"query": mutation or query}).encode()
    request = urllib.request.Request(
        PORT + "/metadata",
        data=body,
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + token},
        method="POST",
    )
    payload = json.load(urllib.request.urlopen(request, timeout=60))
    if payload.get("errors"):
        print("ERRORS:", json.dumps(payload["errors"])[:400])
    return payload


def main():
    token = json.load(open("/tmp/nudge-token-ofn-3041.json"))["token"]
    before = len(
        (((post(token, "{ objects(paging:{first:1000}){ edges{ node{ id } } } }").get("data") or {})
         .get("objects") or {}).get("edges") or [])
    )
    created = post(
        token,
        None,
        'mutation { createOneObject(input: {object: {nameSingular: "ofnlabel", namePlural: "ofnlabels", '
        'labelSingular: "Ofn label", labelPlural: "Ofn labels"}}) { id nameSingular } }',
    )
    node = (created.get("data") or {}).get("createOneObject") or {}
    object_id = node.get("id")
    print("created:", object_id)
    rows = []
    if object_id:
        fields = post(
            token,
            '{ fields(filter:{objectMetadataId:{eq:"%s"}},paging:{first:300})'
            "{ edges{ node{ name label type isSystem isNullable } } } }" % object_id,
        )
        rows = [e["node"] for e in (((fields.get("data") or {}).get("fields") or {}).get("edges") or [])]
        destroyed = post(
            token,
            None,
            'mutation { deleteOneObject(input:{id:"%s"}) { id nameSingular } }' % object_id,
        )
        print("destroyed:", json.dumps(destroyed.get("data") or destroyed.get("errors"))[:200])
    after = len(
        (((post(token, "{ objects(paging:{first:1000}){ edges{ node{ id } } } }").get("data") or {})
         .get("objects") or {}).get("edges") or [])
    )
    print("objectMetadata-visible objects before:", before, "after:", after)
    reference = json.load(open(ART))["referenceFieldLabels"]
    with open("/tmp/ofn-label-roundtrip.json", "w") as handle:
        json.dump(
            {
                "origin": PORT,
                "reference_labels": reference,
                "port_scratch_labels": sorted(rows, key=lambda r: r["name"]),
                "visible_objects_before": before,
                "visible_objects_after": after,
            },
            handle,
            indent=2,
            sort_keys=True,
        )
    ref_rows = {}
    for group in reference.values():
        if isinstance(group, list):
            for row in group:
                ref_rows[row["name"]] = row["label"]
    for row in sorted(rows, key=lambda r: r["name"]):
        print(
            "  %-14s port=%-14s ref=%-14s %s"
            % (
                row["name"],
                row["label"],
                ref_rows.get(row["name"], "-"),
                "SAME" if ref_rows.get(row["name"]) == row["label"] else "DIFF",
            )
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
