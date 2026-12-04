import json
import re
import subprocess
import sys
import urllib.request

REF = "http://127.0.0.1:3001/metadata"
PORT = "http://127.0.0.1:3067/metadata"
DB = "postgresql://postgres:postgres@127.0.0.1:5444/nudge_ui_parity"

QUERIES = [
    (
        "checkWorkspaceInviteHashIsValid",
        'query{ checkWorkspaceInviteHashIsValid(inviteHash: "doesnotexist123"){ isValid } }',
    ),
    (
        "checkWorkspaceInviteHashIsValid",
        'query{ checkWorkspaceInviteHashIsValid(inviteHash: "nope-nope"){ isValid } }',
    ),
    (
        "findWorkspaceFromInviteHash",
        'query{ findWorkspaceFromInviteHash(inviteHash: "doesnotexist123"){ id displayName } }',
    ),
    (
        "findWorkspaceFromInviteHash",
        'query{ findWorkspaceFromInviteHash(inviteHash: "%s"){ id displayName } }',
    ),
]

SECRET = re.compile(
    r"(twenty-session|sess_[A-Za-z0-9_-]+|\"token\":\"[^\"]{12,}\"|accessToken[^,]{12,})",
)


def mask(text):
    return SECRET.sub("<masked>", text or "")


def post(url, query):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(
        url,
        data=body,
        headers={"content-type": "application/json", "content-length": str(len(body))},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as res:
            return {"http": res.status, "body": mask(res.read().decode("utf-8", "replace"))}
    except urllib.error.HTTPError as err:
        return {
            "http": err.code,
            "body": mask(err.read().decode("utf-8", "replace")),
        }
    except Exception as err:
        return {"http": None, "error": type(err).__name__, "detail": str(err)[:120]}


def psql(sql):
    out = subprocess.run(
        ["psql", DB, "-tAc", sql], capture_output=True, text=True, timeout=30
    )
    return out.stdout.strip()


def main():
    try:
        with urllib.request.urlopen("http://127.0.0.1:3001/healthz", timeout=15) as res:
            ref_health = res.status
    except Exception as err:
        print("reference not reachable: %s" % type(err).__name__)
        return 1
    print("reference healthz: %s" % ref_health)
    hash_sql = 'SELECT "inviteHash" FROM core.workspace WHERE id = (SELECT "workspaceId" FROM core.\"userWorkspace\" LIMIT 1)'
    real_hash = psql(hash_sql) or "0" * 32
    rows = []
    for op, query in QUERIES:
        q = query % real_hash if "%s" in query else query
        ref = post(REF, q)
        port = post(PORT, q)
        ref_body = json.loads(ref["body"]) if ref.get("body", "").startswith("{") else {}
        port_body = json.loads(port["body"]) if port.get("body", "").startswith("{") else {}
        ref_msg = (ref_body.get("errors") or [{}])[0].get("message")
        port_msg = (port_body.get("errors") or [{}])[0].get("message")
        same_http = ref["http"] == port["http"]
        same_msg = (ref_msg or json.dumps(ref_body.get("data"))) == (
            port_msg or json.dumps(port_body.get("data"))
        )
        rows.append(
            {
                "op": op,
                "query": q,
                "usesRealPortHash": "%s" in query,
                "reference": ref,
                "port": port,
                "agreement": {
                    "http": same_http,
                    "message": same_msg if "%s" not in query else None,
                    "note": None
                    if "%s" not in query
                    else "the hash belongs to this port's database, so the reference "
                    "cannot resolve it; this leg proves the root returns a workspace on "
                    "the port, not a two-sided shape match",
                },
            }
        )
    out = {"referenceUrl": "http://127.0.0.1:3001 (read-only)", "portUrl": PORT, "rows": rows}
    with open("probe-invite-two-sided.json", "w") as handle:
        json.dump(out, handle, indent=1)
    for row in rows:
        print(
            "%-36s ref=%s port=%s http_ok=%s msg_ok=%s"
            % (
                row["op"] + ("+realhash" if row["usesRealPortHash"] else ""),
                row["reference"]["http"],
                row["port"]["http"],
                row["agreement"]["http"],
                row["agreement"]["message"],
            )
        )
    return 0


sys.exit(main())
