#!/usr/bin/env python3
"""Maps the reference's password rule on signUpInWorkspace (read-only).

Each payload carries a well-formed email that owns no row and a password variant.
A rejected password answers the DTO rule; an accepted one reaches the port-level
sign-up gate, so no leg can write a row. Census is taken before and after.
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

PASSWORDS = [
    "x",
    "abcd",
    "1234567",
    "password",
    "abcdefgh",
    "12345678",
    "Password1",
    "abc\ndefgh",
    "Abcdefgh1!",
    "ParityProbe!1",
]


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
    email = "parity-pw-%s@example.invalid" % uuid.uuid4().hex[:8]
    before = census()
    rows = {}
    for password in PASSWORDS:
        document = 'mutation { signUpInWorkspace(email: "%s", password: %s) %s }' % (
            email,
            json.dumps(password),
            SELECTION,
        )
        status, text = post(document)
        try:
            body = json.loads(text)
        except ValueError:
            body = {"raw": text[:400]}
        first = (body.get("errors") or [{}])[0]
        ext = first.get("extensions", {})
        print(
            "PW len=%-2s %-16r status=%s code=%s subCode=%s msg=%s"
            % (
                len(password),
                password,
                status,
                ext.get("code"),
                ext.get("subCode"),
                first.get("message"),
            )
        )
        rows[repr(password)] = {
            "utf16Length": len(password.encode("utf-16-le")) // 2,
            "status": status,
            "code": ext.get("code"),
            "subCode": ext.get("subCode"),
            "message": first.get("message"),
            "userFriendlyMessage": ext.get("userFriendlyMessage"),
        }
    after = census()
    print("CENSUS before=%s after=%s changed=%s" % (before, after, before != after))
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "reference-password-rule.json").write_text(
        json.dumps({"email": email, "census": {"before": before, "after": after}, "passwords": rows}, indent=2, sort_keys=True) + "\n"
    )
    print("WROTE %s" % (OUT / "reference-password-rule.json"))


main()
