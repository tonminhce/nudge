#!/usr/bin/env python3
"""Does the reference change frame once signUpInWorkspace carries invite arguments?

Anonymous, every payload invalid by construction (a random hash/token no invitation
owns, an empty string), and the reference's row census is taken before and after.
"""

import json
import pathlib
import subprocess
import urllib.error
import urllib.request
import uuid

HOST = "ws-17jjf9u2w16ju9hkk0noxopgi"
BASE = "http://127.0.0.1:3001/metadata"
OUT = pathlib.Path("rust/parity/meta-converge-2/signUpInWorkspace")
SELECTION = "{ loginToken { token } }"
EMAIL = "parity-invite-%s@example.invalid" % uuid.uuid4().hex[:8]
STRONG = "abcdefgh"

DOCS = {
    "invite-hash-bogus": 'mutation { signUpInWorkspace(email: "%s", password: "%s", workspaceInviteHash: "bogushash") %s }' % (EMAIL, STRONG, SELECTION),
    "invite-hash-empty": 'mutation { signUpInWorkspace(email: "%s", password: "%s", workspaceInviteHash: "") %s }' % (EMAIL, STRONG, SELECTION),
    "personal-token-bogus": 'mutation { signUpInWorkspace(email: "%s", password: "%s", workspacePersonalInviteToken: "bogus-token") %s }' % (EMAIL, STRONG, SELECTION),
    "both-invite-args": 'mutation { signUpInWorkspace(email: "%s", password: "%s", workspaceInviteHash: "bogushash", workspacePersonalInviteToken: "bogus-token") %s }' % (EMAIL, STRONG, SELECTION),
    "workspace-id-nil": 'mutation { signUpInWorkspace(email: "%s", password: "%s", workspaceId: "00000000-0000-4000-8000-000000000000") %s }' % (EMAIL, STRONG, SELECTION),
    "captcha-token": 'mutation { signUpInWorkspace(email: "%s", password: "%s", captchaToken: "bogus-captcha") %s }' % (EMAIL, STRONG, SELECTION),
    "email-empty": 'mutation { signUpInWorkspace(email: "", password: "%s") %s }' % (STRONG, SELECTION),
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
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")
    except Exception as e:
        return "ERR", json.dumps({"fetchError": str(e)})


def main():
    before = census()
    print("CENSUS before=%s" % before)
    frames = {"email": EMAIL, "census": {"before": before}, "legs": {}}
    for name, document in DOCS.items():
        status, text = post(document)
        try:
            body = json.loads(text)
        except ValueError:
            body = {"raw": text[:400]}
        errs = body.get("errors") or []
        summary = " + ".join(
            "%s|%s|%s"
            % ((e.get("extensions") or {}).get("code"), (e.get("extensions") or {}).get("subCode"), e.get("message"))
            for e in errs
        )
        print("LEG %-22s status=%s data=%s err=%s" % (name, status, body.get("data") is not None, summary))
        frames["legs"][name] = {"status": status, "document": document, "body": body}
    after = census()
    print("CENSUS after=%s changed=%s" % (after, before != after))
    frames["census"]["after"] = after
    frames["census"]["changed"] = before != after
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "reference-invite-legs.json").write_text(json.dumps(frames, indent=2, sort_keys=True) + "\n")
    print("WROTE %s" % (OUT / "reference-invite-legs.json"))


main()
