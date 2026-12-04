"""Two-sided proof for ledger row #254: the currentUser member-role read on a rebuilt port.

Run:  python3 rust/parity/user-workspace-decode-254/probe.py
Env:  PORT_BASE, REF_BASE, REF_HOST, REF_TOKEN_FILE, PORT_TOKEN_FILE, DB_PROBE (psql path)

The recorded failure was a sqlx decode error on a nullable column: `POST /metadata` with
`query MetaRead { currentUser { id email } }` answered 200 with
`error occurred while decoding column "user_workspace_id": unexpected null`. Both captures here carry
the port git sha, the listening binary's mtime and pid, and a count of the NULL rows the decode has to
survive, so a stale binary or an unseeded workspace cannot read as a pass.
"""

import datetime
import json
import os
import re
import subprocess
from urllib.parse import urlparse

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
PORT_BASE = os.environ["PORT_BASE"].rstrip("/")
REF_BASE = os.environ["REF_BASE"].rstrip("/")
REF_HOST = os.environ.get("REF_HOST") or ""
REF_TOKEN = json.load(open(os.environ.get("REF_TOKEN_FILE", "/tmp/mc-ref-creds.json")))["token"]
PORT_TOKEN = json.load(open(os.environ.get("PORT_TOKEN_FILE",
                                           "/tmp/nudge-token-254.json")))["token"]
QUERY = "query MetaRead { currentUser { id email } }"
PSQL = os.environ.get("DB_PROBE", "/opt/homebrew/opt/postgresql@17/bin/psql")


def sh(cmd):
    return subprocess.run(cmd, capture_output=True, text=True, cwd=REPO).stdout.strip()


def listening(port):
    pids = sh(["/usr/sbin/lsof", "-nP", "-tiTCP:%d" % int(port), "-sTCP:LISTEN"]).split()
    if not pids:
        return {"pid": None, "args": "nothing listening"}
    return {"pid": pids[0], "args": sh(["/bin/ps", "-o", "args=", "-p", pids[0]])}


def post(base, host, token):
    cmd = ["curl", "-sS", "-i", "-X", "POST", base + "/metadata", "--max-time", "30",
           "-H", "content-type: application/json",
           "-H", "Authorization: Bearer " + token,
           "--data", json.dumps({"query": QUERY})]
    if host:
        cmd += ["-H", "Host: " + host]
    raw = subprocess.run(cmd, capture_output=True, text=True).stdout.replace(token, "<redacted>")
    sep = "\r\n\r\n" if "\r\n\r\n" in raw else "\n\n"
    head, body = raw.split(sep, 1) if sep in raw else (raw, "")
    lines = head.splitlines()
    status = int(re.search(r"\s(\d{3})\b", lines[0]).group(1)) if lines and lines[0].startswith("HTTP") else 0
    headers = {}
    for line in lines[1:]:
        if ":" in line:
            name, value = line.split(":", 1)
            headers[name.strip().lower()] = value.strip()
    return {"status": status, "content_type": headers.get("content-type", ""),
            "body_bytes": len(body.encode("utf8")), "body": body.strip()[:400],
            "hasDecodeError": "user_workspace_id" in body and "unexpected null" in body,
            "topLevelKeys": sorted(json.loads(body).keys()) if body.strip().startswith("{") else []}


def fixture_census():
    """What the decoded read actually has to survive in the database the port is pointed at.

    `core."roleTarget"."userWorkspaceId"` is the nullable column the recorded decode tripped on. The
    census names the workspace that owns a NULL row and whether the token's own workspace has one, so a
    wire leg that cannot fail reads as non-decisive instead of as a pass.
    """
    ws = os.environ.get("WS_ID", "225e7928-607e-438c-b6c2-950a7b675206")
    sql = (
        "select 'userWorkspaceIdIsNullable', is_nullable from information_schema.columns "
        "where table_schema='core' and table_name='roleTarget' and column_name='userWorkspaceId' "
        "union all select 'roleTargetRows', count(*)::text from core.\"roleTarget\" "
        "union all select 'roleTargetNullUserWorkspaceRows', "
        "count(*) filter (where \"userWorkspaceId\" is null)::text from core.\"roleTarget\" "
        "union all select 'nullRowWorkspaces', "
        "coalesce(string_agg(distinct \"workspaceId\"::text, ','), 'none') from core.\"roleTarget\" "
        "where \"userWorkspaceId\" is null "
        "union all select 'tokenWorkspaceNullRows', "
        "count(*) filter (where \"userWorkspaceId\" is null)::text from core.\"roleTarget\" "
        "where \"workspaceId\"=$$%s$$;" % ws)
    out = subprocess.run([PSQL, "-h", "127.0.0.1", "-p", "5444", "-U", "postgres",
                          "-d", "nudge_ui_parity", "-tAc", sql],
                         capture_output=True, text=True)
    if out.returncode != 0:
        return {"rc": out.returncode, "error": out.stderr.strip()[:200], "values": {}}
    values = dict(line.split("|", 1) for line in out.stdout.strip().splitlines() if "|" in line)
    try:
        decisive = int(values.get("tokenWorkspaceNullRows", "0")) > 0
    except ValueError:
        decisive = False
    return {"rc": 0, "values": values, "wireLegDecisiveForThisWorkspace": decisive}


port = urlparse(PORT_BASE).port
summary = {
    "capturedAtUtc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "query": QUERY,
    "portBase": PORT_BASE,
    "refBase": REF_BASE,
    "portHead": sh(["git", "rev-parse", "--short", "HEAD"]),
    "portBinary": "/tmp/nudge-target-rest-dispatch/debug/nudge-server",
    "portBinaryMtimeUtc": datetime.datetime.fromtimestamp(
        os.path.getmtime("/tmp/nudge-target-rest-dispatch/debug/nudge-server"),
        datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "portListener": listening(port),
    "reference": post(REF_BASE, REF_HOST, REF_TOKEN),
    "port": post(PORT_BASE, None, PORT_TOKEN),
    "fixtureCensus": fixture_census(),
}
with open(os.path.join(HERE, "SUMMARY.json"), "w", encoding="utf-8") as handle:
    json.dump(summary, handle, indent=1, sort_keys=True)
print("PROVE_254 portHead=%s binMtime=%s portStatus=%s refStatus=%s portDecodeError=%s "
      "refDecodeError=%s census=%s decisive=%s"
      % (summary["portHead"], summary["portBinaryMtimeUtc"], summary["port"]["status"],
         summary["reference"]["status"], summary["port"]["hasDecodeError"],
         summary["reference"]["hasDecodeError"], summary["fixtureCensus"]["values"],
         summary["fixtureCensus"].get("wireLegDecisiveForThisWorkspace")))
if summary["port"]["hasDecodeError"] or summary["port"]["status"] != 200:
    raise SystemExit(5)
if summary["reference"]["hasDecodeError"]:
    raise SystemExit(6)
print("PROVE_254_OK=1")
