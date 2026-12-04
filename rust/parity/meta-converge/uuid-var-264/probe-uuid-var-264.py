"""Two-sided capture of the variable-type-acceptance contract for getPageLayout on /metadata.

Row #264: the port serves a document that declares $id: UUID! for a root whose ARG_SPECS entry
declares String! (selection.rs:5233) all the way through to NOT_FOUND, while the reference rejects
it with GRAPHQL_VALIDATION_FAILED, two locations, and NO data key. Every case here is a read-only
query against a not-a-uuid value, so no row can be written on either side.

usage: probe-uuid-var-264.py <out-prefix> <ref-token-path> <port-token-path> <port-base>
Token files are 0600 JSON {token, origin}; the origin (scheme stripped) becomes the reference Host
header. Token values are never written to the capture or printed.
"""

import json
import re
import sys
import urllib.error
import urllib.request
from datetime import date, timezone

NOW = date.today().isoformat()
CHECKED = ["http", "code", "subCode", "extensionKeys", "messageCount", "firstMessage",
           "locations", "dataKeyPresent", "dataValue"]

CASES = [
    ("literal-not-a-uuid",
     'query{getPageLayout(id:"not-a-uuid"){id}}', None),
    ("string-var-not-a-uuid",
     'query($id: String!){getPageLayout(id:$id){id}}', {"id": "not-a-uuid"}),
    ("uuid-var-not-a-uuid",
     'query($id: UUID!){getPageLayout(id:$id){id}}', {"id": "not-a-uuid"}),
    ("uuid-var-null",
     'query($id: UUID!){getPageLayout(id:$id){id}}', {"id": None}),
    ("uuid-var-absent",
     'query($id: UUID!){getPageLayout(id:$id){id}}', {}),
    ("int-var-at-string-position",
     'query($id: Int!){getPageLayout(id:$id){id}}', {"id": 5}),
    ("list-var-at-scalar-position",
     'query($id: [String!]!){getPageLayout(id:$id){id}}', {"id": ["not-a-uuid"]}),
]


def post(base, headers, query, variables):
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    request = urllib.request.Request(
        base + "/metadata",
        data=json.dumps(body).encode(),
        headers={**headers, "Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=25) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()
    except Exception as error:  # noqa: BLE001 - a transport failure is still a row
        return 0, json.dumps({"unreachable": str(error)}).encode()


def token_of(path):
    data = json.load(open(path))
    token = data.get("token") or data.get("accessToken")
    origin = data.get("origin") or ""
    return token, re.sub(r"^https?://", "", origin)


def summarize(http, body):
    out = {key: None for key in CHECKED}
    out["http"] = http
    try:
        payload = json.loads(body)
    except Exception:  # noqa: BLE001
        out["firstMessage"] = body.decode("utf8", "replace")[:200]
        return out
    errors = payload.get("errors") or []
    out["messageCount"] = len(errors)
    if errors:
        first = errors[0]
        out["firstMessage"] = first.get("message")
        out["locations"] = first.get("locations")
        extensions = first.get("extensions") or {}
        out["code"] = extensions.get("code")
        out["subCode"] = extensions.get("subCode")
        out["extensionKeys"] = sorted(extensions.keys())
    if "data" in payload:
        out["dataKeyPresent"] = True
        out["dataValue"] = payload["data"]
    else:
        out["dataKeyPresent"] = False
    return out


def main():
    prefix, ref_token_path, port_token_path, port_base = sys.argv[1:5]
    ref_token, ref_host = token_of(ref_token_path)
    port_token, _ = token_of(port_token_path)
    ref_headers = {"Host": ref_host, "Authorization": "Bearer " + ref_token}
    port_headers = {"Authorization": "Bearer " + port_token}
    ref_base = "http://127.0.0.1:3001"

    capture = {"captured": NOW, "utc": None, "note": "read-only queries only",
               "portBase": port_base, "REFERENCE": {}, "PORT": {}}
    capture["utc"] = __import__("datetime").datetime.now(
        timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    lines = [
        f"# captured {NOW}. Reference :3001 (Host {ref_host}) vs port {port_base}.",
        "# Read-only getPageLayout probes; every id is not-a-uuid, so no row can be written.",
    ]

    for label, query, variables in CASES:
        ref_http, ref_body = post(ref_base, ref_headers, query, variables)
        port_http, port_body = post(port_base, port_headers, query, variables)
        ref_sum, port_sum = summarize(ref_http, ref_body), summarize(port_http, port_body)
        capture["REFERENCE"][label] = ref_sum
        capture["PORT"][label] = port_sum

        compare_keys = [k for k in CHECKED if k not in ("locations",)]
        same = all(ref_sum[k] == port_sum[k] for k in compare_keys)
        loc_same = ref_sum["locations"] == port_sum["locations"]
        verdict = "MATCH" if same else "DIFF"
        if same and not loc_same:
            verdict = "MATCH-BUT-LOCATIONS"
        lines.append(f"== {label} /metadata [{verdict}]")
        lines.append(f"  ref  {json.dumps({k: ref_sum[k] for k in CHECKED}, sort_keys=True)}")
        lines.append(f"  port {json.dumps({k: port_sum[k] for k in CHECKED}, sort_keys=True)}")
        if not loc_same:
            lines.append(f"  locations differ: ref={ref_sum['locations']} port={port_sum['locations']}")

    json.dump(capture, open(f"{prefix}.json", "w"), indent=2, sort_keys=True)
    open(f"{prefix}.txt", "w").write("\n".join(lines) + "\n")
    matched = sum(
        1 for label, _, _ in CASES
        if all(capture["REFERENCE"][label][k] == capture["PORT"][label][k]
               for k in CHECKED if k != "locations"))
    print(f"cases={len(CASES)} matched={matched} (locations ignored in the match count)")


if __name__ == "__main__":
    main()
