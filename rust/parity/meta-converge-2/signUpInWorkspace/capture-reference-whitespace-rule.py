#!/usr/bin/env python3
"""Whitespace vs empty for signUpInWorkspace's email and password.

Decides whether the port's refusal should key on an empty string or a trimmed one,
which is the difference between `checked_argument_text` and a literal check.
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
EMAIL = "parity-ws-%s@example.invalid" % uuid.uuid4().hex[:8]

CASES = {
    "email-whitespace": ('mutation { signUpInWorkspace(email: "   ", password: "abcdefgh") %s }' % SELECTION, "   ", "abcdefgh"),
    "password-whitespace": ('mutation { signUpInWorkspace(email: "%s", password: "   ") %s }' % (EMAIL, SELECTION), EMAIL, "   "),
    "password-eight-spaces": ('mutation { signUpInWorkspace(email: "%s", password: "        ") %s }' % (EMAIL, SELECTION), EMAIL, "        "),
    "password-tabs-newline": ('mutation { signUpInWorkspace(email: "%s", password: "abcd\\tef\\ngh") %s }' % (EMAIL, SELECTION), EMAIL, "abcd\tef\ngh"),
    "password-equals-50": ('mutation { signUpInWorkspace(email: "%s", password: "%s") %s }' % (EMAIL, "A" * 50, SELECTION), EMAIL, "A" * 50),
    "password-51": ('mutation { signUpInWorkspace(email: "%s", password: "%s") %s }' % (EMAIL, "A" * 51, SELECTION), EMAIL, "A" * 51),
    "email-two-at-signs": ('mutation { signUpInWorkspace(email: "a@@b.co", password: "abcdefgh") %s }' % SELECTION, "a@@b.co", "abcdefgh"),
    "email-uppercase-domain": ('mutation { signUpInWorkspace(email: "A@B.CO", password: "abcdefgh") %s }' % SELECTION, "A@B.CO", "abcdefgh"),
}


def census():
    cmd = [
        "docker", "exec", "infra-db-1", "psql", "-U", "postgres", "-d", "twenty_ref", "-Atc",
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
        BASE, data=body,
        headers={"Content-Type": "application/json",
                 "Accept": "application/graphql-response+json, application/json", "Host": HOST},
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
    frames = {"email": EMAIL, "census": {"before": before}, "legs": {}}
    for name, (document, email, password) in CASES.items():
        status, text = post(document)
        try:
            body = json.loads(text)
        except ValueError:
            body = {"raw": text[:400]}
        first = (body.get("errors") or [{}])[0]
        ext = first.get("extensions", {})
        print(
            "CASE %-24s email=%-12r pw=%-14r status=%s code=%s subCode=%s msg=%s friendly=%s"
            % (name, email, password[:10] if password else password, status, ext.get("code"),
               ext.get("subCode"), first.get("message"), (ext.get("userFriendlyMessage") or "")[:28])
        )
        frames["legs"][name] = {
            "status": status,
            "email": email,
            "passwordLength": len(password),
            "code": ext.get("code"),
            "subCode": ext.get("subCode"),
            "message": first.get("message"),
            "userFriendlyMessage": ext.get("userFriendlyMessage"),
            "errorCount": len(body.get("errors") or []),
        }
    after = census()
    print("CENSUS after=%s changed=%s" % (after, before != after))
    frames["census"].update({"after": after, "changed": before != after})
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "reference-whitespace-rule.json").write_text(json.dumps(frames, indent=2, sort_keys=True) + "\n")
    print("WROTE %s" % (OUT / "reference-whitespace-rule.json"))


main()
