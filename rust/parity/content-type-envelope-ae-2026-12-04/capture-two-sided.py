"""Two-sided capture for the five `error-contentType` rows and the two aged-token legs.

The ledger attributes every `error-contentType` row to `metadata/api.rs`, but the rows themselves
carry `surface: core/error`, and the instrument resolves that anchor once from the source text and
reuses it for every plane. This probe therefore measures both planes on both sides so the writer is
decided by the response header rather than by the anchor: the reference core plane answers a bare
`application/json` while the reference metadata plane answers `application/json; charset=utf-8`.

The aged-token legs are measured with one token per side that is past its own `exp`: the reference
half comes from the chronicle the instrument keeps, the port half is re-signed with the app secret
the port itself boots with. `rust/tools/api-surface-diff.py::is_expired_verdict` closes a leg when
the envelope says `UNAUTHENTICATED` with a message containing "expired", so the message text is
recorded rather than a pass/fail word.

Every document is a validation refusal, so nothing can persist; the row count is captured on both
sides around the run as an independent counter. Tokens are never printed, only their length and
claims.
"""

import base64
import json
import os
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
REF = "http://127.0.0.1:3001"
PORT = os.environ.get("MC_PORT_ORIGIN", "http://127.0.0.1:3093")
REF_CREDS = "/tmp/nudge-ref-creds.json"
LEDGER_CREDS = "/tmp/nudge-ledger-creds.json"
SERVER_ENV = "/tmp/nudge-server-ui-parity.env"
CHRONICLE = "/tmp/nudge-ref-token-chronicle.json"
REF_TOKEN_OUT = "/tmp/mc-ae-ref-token.json"
PORT_TOKEN_OUT = "/tmp/mc-ae-port-token.json"

CORE = {
    "unknown-field-under-connection-node": "query{ people(first:1){ edges { node { id bogusZzz } } } }",
    "missing-required-argument": "mutation{ destroyPerson { id } }",
    "typename-alongside-root-field": "query{ __typename people(first:1){ edges{ node{ id } } } }",
    "page-layout-create-bad-payload": "mutation{ createPerson { id } }",
    "page-layout-destroy-bad-payload": "mutation{ destroyPerson { id } }",
}
METADATA = {
    "unknown-field-under-connection-node": "{ objects(paging:{first:1}){ edges{ node{ id bogusZzz } } } }",
    "missing-required-argument": "query{ getPageLayoutWidget { id } }",
    "typename-alongside-root-field": "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }",
    "page-layout-create-bad-payload": "mutation{ createPageLayout { id } }",
    "page-layout-destroy-bad-payload": "mutation{ destroyPageLayout { id } }",
}
VALID_CORE = "query{ people(first:1){ edges{ node{ id } } } }"
VALID_METADATA = "query{ objects(paging:{first:1}){ edges{ node{ id } } } }"


def claims(token):
    part = token.split(".")[1]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part))


def header_of(token):
    part = token.split(".")[0]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part))


def b64(raw):
    return base64.urlsafe_b64encode(raw).decode().rstrip("=")


def env_value(path, key):
    for line in open(path):
        if line.startswith(key + "="):
            return line.strip().split("=", 1)[1]
    return None


def sign_hs256(secret, signing_input):
    import hmac
    import hashlib

    digest = hmac.new(secret.encode(), signing_input.encode(), hashlib.sha256).digest()
    return signing_input + "." + b64(digest)


def run(cmd):
    return subprocess.run(cmd, capture_output=True, text=True)


def post(base, path, token, document, host=None):
    req = urllib.request.Request(
        base + path,
        data=json.dumps({"query": document}).encode(),
        method="POST",
    )
    req.add_header("Content-Type", "application/json")
    req.add_header("Accept", "application/json")
    if host:
        req.add_header("Host", host)
    if token:
        req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, dict(resp.headers), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, dict(err.headers), err.read().decode("utf-8", "replace")
    except Exception as err:
        return None, {}, "%s: %s" % (type(err).__name__, err)


def head(headers, name):
    for key, value in headers.items():
        if key.lower() == name:
            return value
    return None


def summarise(status, headers, body):
    try:
        parsed = json.loads(body)
    except Exception:
        return {"http": status, "content-type": head(headers, "content-type"),
                "transfer": head(headers, "transfer-encoding"), "body": "non-json len=%d" % len(body)}
    first = (parsed.get("errors") or [{}])[0]
    ext = first.get("extensions") or {}
    return {
        "http": status,
        "content-type": head(headers, "content-type"),
        "transfer": head(headers, "transfer-encoding"),
        "errors": len(parsed.get("errors") or []),
        "data": "null" if parsed.get("data") is None else "object",
        "code": ext.get("code"),
        "subCode": ext.get("subCode"),
        "message": (first.get("message") or "")[:90],
        "hasLocations": "locations" in first,
    }


def census(base, token, host):
    status, headers, body = post(base, "/graphql", token, "query{ people { totalCount } }", host)
    try:
        return "http=%s totalCount=%s" % (
            status, ((json.loads(body).get("data") or {}).get("people") or {}).get("totalCount"))
    except Exception:
        return "http=%s unparsed=%r" % (status, body[:80])


print("CAPTURE_START=%s" % time.strftime("%FT%TZ", time.gmtime()))
print("TIP=%s" % run(["git", "-C", WT, "rev-parse", "--short", "HEAD"]).stdout.strip())
print("healthz_ref=%s" % run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}",
                              REF + "/healthz"]).stdout.strip())
print("healthz_port=%s" % run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}",
                               PORT + "/healthz"]).stdout.strip())

rc = run(["python3", WT + "/rust/tools/mint-reference-token.py", REF_CREDS, REF_TOKEN_OUT])
print("mint_ref_rc=%s stderr=%s" % (rc.returncode, rc.stderr.strip()[:200]))
ref_live = json.load(open(REF_TOKEN_OUT))
ref_token = ref_token_live = ref_live["token"]
ref_host = urllib.parse.urlsplit(ref_live["origin"]).netloc

env = dict(os.environ, NUDGE_PARITY_CREDS=LEDGER_CREDS)
rc = subprocess.run(["python3", WT + "/rust/tools/mint-port-token.py", PORT, PORT_TOKEN_OUT],
                    capture_output=True, text=True, env=env)
print("mint_port_rc=%s stderr=%s" % (rc.returncode, rc.stderr.strip()[:200]))
port_live = json.load(open(PORT_TOKEN_OUT))
port_token = port_live["token"]
print("port_identity email=%s workspaceId=%s" % (port_live.get("email"), port_live.get("workspaceId")))
print("ref_alg=%s port_alg=%s port_len=%d" % (
    header_of(ref_token).get("alg"), header_of(port_token).get("alg"), len(port_token)))
print("signed_root_ref=%s" % census(REF, ref_token, ref_host))
print("signed_root_port=%s" % census(PORT, port_token, None))

chronicle = json.load(open(CHRONICLE))
aged_ref = None
for entry in chronicle:
    token = entry.get("token") if isinstance(entry, dict) else entry
    try:
        if claims(token).get("exp", 0) < int(time.time()):
            aged_ref = token
    except Exception:
        continue
print("aged_ref_found=%s" % bool(aged_ref))
if aged_ref:
    print("aged_ref exp=%s now=%s past=%s" % (
        claims(aged_ref)["exp"], int(time.time()), claims(aged_ref)["exp"] < int(time.time())))

secret = env_value(SERVER_ENV, "APP_SECRET")
cl = dict(claims(port_token))
now = int(time.time())
cl["iat"] = now - 1860
cl["exp"] = now - 60
unsigned = "%s.%s" % (port_token.split(".")[0], b64(json.dumps(cl, separators=(",", ":")).encode()))
aged_port = sign_hs256(secret, unsigned)
print("aged_port_found=%s secret_len=%d exp=%s past=%s" % (
    bool(secret), len(secret or ""), cl["exp"], cl["exp"] < now))

print("census-before ref=%s port=%s" % (
    census(REF, ref_token, ref_host), census(PORT, port_token, None)))

for plane, path in (("core", "/graphql"), ("metadata", "/metadata")):
    docs = CORE if plane == "core" else METADATA
    for name, document in docs.items():
        for side, base, host in (("reference", REF, ref_host), ("port", PORT, None)):
            status, headers, body = post(base, path, ref_token if side == "reference" else port_token,
                                         document, host)
            row = summarise(status, headers, body)
            print("CT %s/%s/%s http=%s content-type=%r transfer=%r errors=%s data=%s code=%r" % (
                plane, side, name, row.get("http"), row.get("content-type"), row.get("transfer"),
                row.get("errors"), row.get("data"), row.get("code")))

for plane, path, live, aged in (("core", "/graphql", ref_token, aged_ref),
                                ("metadata", "/metadata", ref_token, aged_ref)):
    for side, base, host, token in (("reference", REF, ref_host, aged),
                                    ("port", PORT, None, aged_port)):
        if token is None:
            print("AGED %s/%s SKIPPED=no aged token" % (plane, side))
            continue
        document = VALID_CORE if plane == "core" else VALID_METADATA
        status, headers, body = post(base, path, token, document, host)
        row = summarise(status, headers, body)
        verdict = bool(row.get("code") == "UNAUTHENTICATED" and "expired" in (row.get("message") or "").lower())
        print("AGED %s/%s http=%s code=%r subCode=%r message=%r reachedExpiry=%s content-type=%r hasLocations=%s" % (
            plane, side, row.get("http"), row.get("code"), row.get("subCode"), row.get("message"),
            verdict, row.get("content-type"), row.get("hasLocations")))

print("census-after ref=%s port=%s" % (
    census(REF, ref_token, ref_host), census(PORT, port_token, None)))
print("CAPTURE_DONE=%s" % time.strftime("%FT%TZ", time.gmtime()))
