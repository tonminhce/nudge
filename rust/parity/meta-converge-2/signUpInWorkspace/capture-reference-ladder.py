#!/usr/bin/env python3
"""Read-only reference ladder capture for the signUpInWorkspace root.

Anonymous by construction: the root is public on the reference, so no bearer and
no cookie are sent. Every payload is refused at the argument-validation stage or
at the port's sign-up gate, and the reference's row census is taken before and
after to prove nothing was written.
"""

import json
import pathlib
import subprocess
import urllib.error
import urllib.request
import uuid

HOST = "ws-17jjf9u2w16ju9hkk0noxopgi"
BASE = "http://127.0.0.1:3001/metadata"
ORIGIN = "http://%s" % HOST.replace("ws-", "app-")
OUT = pathlib.Path("rust/parity/meta-converge-2/signUpInWorkspace")
PROBE_EMAIL = "parity-ladder-%s@example.invalid" % uuid.uuid4().hex[:8]

SELECTION = "{ loginToken { token expiresAt } workspace { id workspaceUrls { subdomainUrl } } }"

LEGS = {
    "malformed-email": 'mutation { signUpInWorkspace(email: "not-an-email", password: "x") %s }' % SELECTION,
    "empty-password": 'mutation { signUpInWorkspace(email: "%s", password: "") %s }' % (PROBE_EMAIL, SELECTION),
    "short-password": 'mutation { signUpInWorkspace(email: "%s", password: "x") %s }' % (PROBE_EMAIL, SELECTION),
    "omitted-args": "mutation { signUpInWorkspace %s }" % SELECTION,
    "wellformed-args": 'mutation { signUpInWorkspace(email: "%s", password: "ParityProbe!1") %s }' % (PROBE_EMAIL, SELECTION),
    "unknown-arg": 'mutation { signUpInWorkspace(email: "%s", password: "x", workspaceDisplayName: "y") %s }' % (PROBE_EMAIL, SELECTION),
    "unknown-selection-field": 'mutation { signUpInWorkspace(email: "%s", password: "x") { bogusField } }' % PROBE_EMAIL,
}


def census():
    cmd = [
        "docker", "exec", "infra-db-1", "psql", "-U", "postgres", "-d", "twenty_ref",
        "-Atc",
        "SELECT coalesce(sum(x.c),0) FROM (SELECT count(*) c FROM core.\"user\" "
        "UNION ALL SELECT count(*) FROM core.\"workspace\" "
        "UNION ALL SELECT count(*) FROM core.\"userWorkspace\" "
        "UNION ALL SELECT count(*) FROM core.\"userSession\" "
        "UNION ALL SELECT count(*) FROM core.\"appToken\") x",
    ]
    out = subprocess.run(cmd, capture_output=True, text=True)
    return out.stdout.strip() or "ERROR:%s" % out.stderr.strip()[:80]


def post(document):
    body = json.dumps({"operationName": None, "query": document, "variables": {}}).encode()
    req = urllib.request.Request(
        BASE,
        data=body,
        headers={
            "Content-Type": "application/json",
            "Accept": "application/graphql-response+json, application/json",
            "Host": HOST,
            "Origin": ORIGIN,
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, r.headers.get_content_type(), r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get_content_type(), e.read().decode("utf-8", "replace")
    except Exception as e:
        return "ERR", "", json.dumps({"fetchError": str(e)})


def main():
    health = post("query { __typename }")
    print("HEALTH status=%s" % health[0])
    before = census()
    print("CENSUS before=%s" % before)
    frames = {"probeEmail": PROBE_EMAIL, "host": HOST, "legs": {}}
    for name, document in LEGS.items():
        status, ctype, text = post(document)
        try:
            body = json.loads(text)
        except ValueError:
            body = {"raw": text[:600]}
        codes = "|".join(
            "%s|%s|%s"
            % (e.get("extensions", {}).get("code"), e.get("extensions", {}).get("subCode"), e.get("message"))
            for e in body.get("errors", [])
        )
        print("LEG %s status=%s ctype=%s data=%s err=%s" % (name, status, ctype, "data" in body and body.get("data") is not None, codes))
        frames["legs"][name] = {
            "status": status,
            "contentType": ctype,
            "document": document,
            "body": body,
        }
    after = census()
    print("CENSUS after=%s changed=%s" % (after, before != after))
    frames["census"] = {"before": before, "after": after, "changed": before != after}
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "reference-ladder.json").write_text(json.dumps(frames, indent=2, sort_keys=True) + "\n")
    print("WROTE %s" % (OUT / "reference-ladder.json"))


main()
