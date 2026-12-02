#!/usr/bin/env python3
"""Third read-only leg: mistyped / unknown argument answers on the reference /metadata."""
import json
import urllib.request

REF = "http://127.0.0.1:3001/metadata"
HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
TOKEN_FILE = "/tmp/ref-token-creds.json"
OUT = "rust/parity/backend/metadata-args-2026-12-02-inputs.json"

PROBES = [
    ("objects-paging-scalar", 'query{ objects(paging:5){ totalCount } }', {}),
    ("objects-filter-scalar", 'query{ objects(filter:5){ totalCount } }', {}),
    ("objects-filter-unknown-key", 'query{ objects(filter:{nope:1}){ totalCount } }', {}),
    ("fields-paging-scalar", 'query{ fields(paging:5){ totalCount } }', {}),
    ("fields-unknown-arg", 'query{ fields(nonsense:1){ totalCount } }', {}),
    ("fields-unknown-key-hidden", 'query{ fields(filter:{nope:1}){ totalCount } }', {}),
    ("objects-unknown-arg", 'query{ objects(nonsense:1){ totalCount } }', {}),
    ("webhook-unknown-arg", 'query{ webhook(nope:1){ url } }', {}),
    ("updateManyObjects-scalar", 'mutation{ updateManyObjects(inputs:5){ id } }', {}),
    ("createOneRole-unknown-input-key",
     'mutation{ createOneRole(createRoleInput:{nope:1}){ role { id } } }', {}),
    ("updateWorkspaceMemberRole-partial",
     'mutation{ updateWorkspaceMemberRole(workspaceMemberId:"00000000-0000-0000-0000-000000000000"){ id } }', {}),
    ("deleteView-wrong-type", 'mutation{ deleteView(id:5) }', {}),
    ("deleteView-var-mismatch",
     'mutation D($id: UUID!){ deleteView(id:$id) }', {"id": "00000000-0000-0000-0000-000000000000"}),
    ("agentRuns-limit-string", 'query{ agentRuns(limit:"x"){ id } }', {}),
    ("appKeyValue-scalar-scope", 'query{ appKeyValue(key:1){ value } }', {}),
]


def post(query, variables):
    token = json.load(open(TOKEN_FILE))["token"]
    body = json.dumps({"query": query, "variables": variables}).encode()
    req = urllib.request.Request(
        REF,
        data=body,
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + token,
            "host": HOST,
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, json.loads(resp.read().decode())
    except urllib.error.HTTPError as exc:
        raw = exc.read().decode()
        try:
            return exc.code, json.loads(raw)
        except ValueError:
            return exc.code, {"raw": raw[:2000]}


def main():
    artifact = json.load(open(OUT))
    docs = {d["name"]: d for d in artifact["documents"]}
    for probe_id, query, variables in PROBES:
        status, payload = post(query, variables)
        errors = payload.get("errors") or []
        docs[probe_id] = {
            "name": probe_id,
            "http": status,
            "request": {"query": query, "variables": variables},
            "response": payload,
        }
        print(
            probe_id,
            status,
            json.dumps([e.get("message") for e in errors], ensure_ascii=False)[:220],
        )
    artifact["documents"] = [docs[k] for k in sorted(docs)]
    with open(OUT, "w") as handle:
        json.dump(artifact, handle, indent=2, sort_keys=True)
        handle.write("\n")


if __name__ == "__main__":
    main()
