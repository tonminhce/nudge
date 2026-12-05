#!/usr/bin/env python3
"""Does an undeclared root name reach the resolver, and with which HTTP status?

The coordinator's question #3 is a transport question: if the reference answers a root it never
declared with 400-level status, the port's `Cannot query field` refusal is a transport bug. If it
answers 200 with a GraphQL error frame, the name belongs in the op-extra table instead and the only
fix is a name comparison. Both planes are probed because the port's two dispatchers refuse
differently, and the row census is printed before and after so a probe that silently created
something cannot be read as a read-only leg.
"""

import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
REF_TOKEN_FILE = "/tmp/mc-av-ref-token.json"
CENSUS = "query { objectRecordCounts { totalCount } }"
DOCS = [
    ("undeclared-query-root", "query { zzzUndeclaredQueryRoot }"),
    ("undeclared-mutation-root", "mutation { zzzUndeclaredMutationRoot }"),
    ("undeclared-root-with-args", 'mutation { zzzUndeclaredRoot(input: {id: "x"}) }'),
    ("declared-root-typed-wrong", "query { revokeApiKey }"),
]


def reference_host(origin):
    return origin.split("://", 1)[1].split(":3001")[0]


def send(url, body, bearer, host, read_limit=400):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if bearer:
        headers["Authorization"] = "Bearer " + bearer
    request = urllib.request.Request(url + "/metadata", data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=45) as res:
            return res.status, res.headers, res.read(read_limit)
    except urllib.error.HTTPError as error:
        return error.code, error.headers, error.read(read_limit)
    except Exception as error:  # noqa: BLE001
        return "ERR", {}, str(error).encode()[:200]


def main():
    with open(REF_TOKEN_FILE) as handle:
        creds = json.load(handle)
    token, host = creds["token"], reference_host(creds["origin"])

    _, _, raw = send(REF, json.dumps({"query": CENSUS}).encode(), token, host, 65536)
    rows = (json.loads(raw).get("data") or {}).get("objectRecordCounts") or []
    print("CENSUS_BEFORE=%d" % sum(row.get("totalCount") or 0 for row in rows))

    for name, document in DOCS:
        status, headers, body = send(
            REF, json.dumps({"query": document}).encode(), token, host, 400)
        try:
            frame = json.loads(body)
        except ValueError:
            frame = {}
        errors = frame.get("errors") or []
        identities = " ; ".join(
            "%s|%s|%s"
            % (
                (error.get("extensions") or {}).get("code"),
                str((error.get("extensions") or {}).get("subCode")),
                error.get("message"),
            )
            for error in errors[:2]
        )
        print(
            "LEG %s http=%s ctype=%s dataKeys=%s errCount=%d err=%s"
            % (
                name,
                status,
                headers.get("Content-Type"),
                sorted((frame.get("data") or {}).keys()) if frame.get("data") else None,
                len(errors),
                identities,
            )
        )
        print("  RAW=%s" % body.decode("utf-8", "replace").replace("\n", " ")[:300])

    _, _, raw = send(REF, json.dumps({"query": CENSUS}).encode(), token, host, 65536)
    rows = (json.loads(raw).get("data") or {}).get("objectRecordCounts") or []
    print("CENSUS_AFTER=%d" % sum(row.get("totalCount") or 0 for row in rows))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
