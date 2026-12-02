#!/usr/bin/env python3
"""Pair each /metadata argument behaviour probe with the stored reference answer.

Usage: python3 rust/tools/compare-metadata-args-parity.py <reference-inputs-json> <port-origin> <port-token-file> <out-json>
The reference leg is read from the captured artifact; only read-only queries are
sent to the port.
"""

import json
import sys
import urllib.error
import urllib.request

PAIRS = [
    ("objects default page size", "ref-objects-omitted", 'query{ objects{ edges{ node{ id } } } }'),
    ("objects paging first 1", "ref-objects-first1", 'query{ objects(paging:{first:1}){ edges{ node{ id } } } }'),
    ("fields default page size", "ref-fields-omitted", 'query{ fields{ edges{ node{ id } } } }'),
    ("fields paging first 1", "ref-fields-first1", 'query{ fields(paging:{first:1}){ edges{ node{ id } } } }'),
    ("objects filter isActive true", "ref-objects-active-true", 'query{ objects(filter:{isActive:{is:true}}){ edges{ node{ id } } } }'),
    ("objects filter isActive false", "ref-objects-active-false", 'query{ objects(filter:{isActive:{is:false}}){ edges{ node{ id } } } }'),
    ("fields filter null rejected", "ref-fields-filter-null-2026-12-02", 'query{ fields(filter:null){ edges{ node{ id } } } }'),
    ("objects filter null rejected", "ref-objects-filter-null-2026-12-02", 'query{ objects(filter:null){ edges{ node{ id } } } }'),
    ("updateManyObjects inputs required", "ref-updateManyObjects-noargs", 'mutation{ updateManyObjects{ id } }'),
]


def send(origin, token, document):
    request = urllib.request.Request(
        f"{origin}/metadata",
        data=json.dumps({"query": document}).encode(),
        method="POST",
        headers={"Content-Type": "application/json", "Authorization": f"Bearer {token}"},
    )
    try:
        with urllib.request.urlopen(request, timeout=45) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        return error.code, json.loads(error.read() or b"{}")


def shape(payload):
    data = payload.get("data") or {}
    edges = 0
    for value in data.values():
        if isinstance(value, dict) and isinstance(value.get("edges"), list):
            edges = len(value["edges"])
    errors = [entry.get("message", "") for entry in payload.get("errors") or []]
    return edges, errors


def main():
    inputs_path, origin, token_file, out_path = sys.argv[1:5]
    artifact = json.load(open(inputs_path))
    captured = {}
    for section in ("cases", "documents"):
        for entry in artifact.get(section, []):
            if isinstance(entry, dict) and entry.get("name"):
                captured.setdefault(entry["name"], entry)
    token = json.load(open(token_file)).get("token", "")
    rows = []
    for label, reference_name, document in PAIRS:
        reference = captured.get(reference_name, {})
        reference_response = reference.get("response", {})
        reference_edges, reference_errors = shape(reference_response)
        port_http, port_payload = send(origin, token, document)
        port_edges, port_errors = shape(port_payload)
        rows.append(
            {
                "label": label,
                "request": document,
                "reference": {
                    "name": reference_name,
                    "http": reference.get("http"),
                    "edgeCount": reference_edges,
                    "messages": reference_errors,
                    "codes": [entry.get("extensions", {}).get("code") for entry in reference_response.get("errors") or []],
                },
                "port": {
                    "http": port_http,
                    "edgeCount": port_edges,
                    "messages": port_errors,
                    "codes": [entry.get("extensions", {}).get("code") for entry in port_payload.get("errors") or []],
                    "extensionKeys": sorted(
                        {key for entry in port_payload.get("errors") or [] for key in (entry.get("extensions") or {})}
                    ),
                },
            }
        )
        verdict = "MATCH" if (reference_edges, [m[:40] for m in reference_errors]) == (port_edges, [m[:40] for m in port_errors]) else "DIFF"
        print(f"{verdict} {label}: ref edges={reference_edges} {reference_errors[:1]} | port edges={port_edges} {port_errors[:1]}")
    json.dump({"origin": origin, "rows": rows}, open(out_path, "w"), indent=2, ensure_ascii=False)
    print("artifact:", out_path)


if __name__ == "__main__":
    main()
