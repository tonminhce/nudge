"""Age a real port access token instead of re-signing one, then ask both planes what they say.

`rust/tools/api-surface-diff.py::is_expired_verdict` closes an aged-token leg when the envelope is
`UNAUTHENTICATED` with a message containing "expired". The ledger read `port reachedExpiry=False
(code=UNAUTHENTICATED)` for both planes, which is the message the instrument did not recognise - so
the question is what the port actually answers for a token that is past its own `exp`.

The port's access-token lifetime comes from `ACCESS_TOKEN_EXPIRES_IN`
(`crates/core/src/config.rs:84`), so a second server booted with a 20 s lifetime issues a token that
expires on its own. That avoids the alternative: the differ forges a fresh HS256 signature from the
app secret, while the tokens the port really mints are ES256, and a forged signature is refused with
"Token invalid." before the expiry check at `auth/jwt_service.rs:175` is ever reached.

The reference half uses an entry from the chronicle the instrument keeps, which is a token the
reference itself signed and simply outlived. Nothing here writes: the documents are signed-root reads
whose only difference is the token's age, and the people row count is captured around the run.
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
PORT = os.environ.get("MC_SHORT_LIVED_ORIGIN", "http://127.0.0.1:3097")
REF_TOKEN_OUT = "/tmp/mc-ae-ref-token.json"
SHORT_TOKEN_OUT = "/tmp/mc-ae-short-token.json"
CHRONICLE = "/tmp/nudge-ref-token-chronicle.json"
DOCS = {
    "core": ("/graphql", "query{ people(first:1){ edges{ node{ id } } } }"),
    "metadata": ("/metadata", "query{ objects(paging:{first:1}){ edges{ node{ id } } } }"),
}


def claims(token):
    part = token.split(".")[1]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part))


def header_of(token):
    part = token.split(".")[0]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part))


def post(base, path, token, document, host=None):
    req = urllib.request.Request(base + path, data=json.dumps({"query": document}).encode(), method="POST")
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


def leg(plane, side, base, host, token, when):
    path, document = DOCS[plane]
    status, headers, body = post(base, path, token, document, host)
    try:
        parsed = json.loads(body)
        first = (parsed.get("errors") or [{}])[0]
        ext = first.get("extensions") or {}
        code = ext.get("code")
        sub = ext.get("subCode")
        message = (first.get("message") or "")[:90]
        located = "locations" in first
        data = "null" if parsed.get("data") is None else "object"
    except Exception:
        code = sub = None
        message = body[:90]
        located = False
        data = "unparsed"
    verdict = bool(code == "UNAUTHENTICATED" and "expired" in message.lower())
    print("AGED %s/%s/%s http=%s code=%r subCode=%r message=%r reachedExpiry=%s content-type=%r hasLocations=%s data=%s" % (
        plane, side, when, status, code, sub, message, verdict, head(headers, "content-type"), located, data))
    return verdict


def census(base, token, host):
    status, _, body = post(base, "/graphql", token, "query{ people { totalCount } }", host)
    try:
        return "http=%s totalCount=%s" % (status, ((json.loads(body).get("data") or {}).get("people") or {}).get("totalCount"))
    except Exception:
        return "http=%s unparsed=%r" % (status, body[:70])


print("CAPTURE_START=%s" % time.strftime("%FT%TZ", time.gmtime()))
print("TIP=%s" % subprocess.run(["git", "-C", WT, "rev-parse", "--short", "HEAD"],
                                capture_output=True, text=True).stdout.strip())
print("healthz_port_short=%s" % subprocess.run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}",
                                                PORT + "/healthz"], capture_output=True, text=True).stdout.strip())
print("healthz_ref=%s" % subprocess.run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}",
                                         REF + "/healthz"], capture_output=True, text=True).stdout.strip())

env = dict(os.environ, NUDGE_PARITY_CREDS="/tmp/nudge-ledger-creds.json")
rc = subprocess.run(["python3", WT + "/rust/tools/mint-port-token.py", PORT, SHORT_TOKEN_OUT],
                    capture_output=True, text=True, env=env)
print("mint_port_rc=%s stderr=%s" % (rc.returncode, rc.stderr.strip()[:200]))
short = json.load(open(SHORT_TOKEN_OUT))
token = short["token"]
c = claims(token)
print("port_token alg=%s iat=%s exp=%s lifetime=%s workspaceId=%s len=%d" % (
    header_of(token).get("alg"), c.get("iat"), c.get("exp"),
    (c.get("exp", 0) - c.get("iat", 0)), c.get("workspaceId"), len(token)))

ref = json.load(open(REF_TOKEN_OUT)) if os.path.exists(REF_TOKEN_OUT) else None
ref_token = ref["token"] if ref else None
ref_host = urllib.parse.urlsplit(ref["origin"]).netloc if ref else None
aged_ref = None
for entry in json.load(open(CHRONICLE)):
    t = entry.get("token") if isinstance(entry, dict) else entry
    try:
        if claims(t).get("exp", 0) < int(time.time()):
            aged_ref = t
    except Exception:
        continue
print("aged_ref=%s" % ("found exp=%s now=%s" % (claims(aged_ref)["exp"], int(time.time())) if aged_ref else "none"))

print("census-before port=%s ref=%s" % (census(PORT, token, None), census(REF, ref_token, ref_host)))
for plane in DOCS:
    leg(plane, "port", PORT, None, token, "fresh")
if ref_token:
    for plane in DOCS:
        leg(plane, "reference", REF, ref_host, ref_token, "fresh")
if aged_ref:
    for plane in DOCS:
        leg(plane, "reference", REF, ref_host, aged_ref, "naturally-aged")

wait = max(3, int(c.get("exp", 0)) - int(time.time()) + 4)
print("AGING_WAIT_SECONDS=%d" % wait)
time.sleep(wait)
print("now=%s exp=%s past=%s" % (int(time.time()), c.get("exp"), int(time.time()) >= c.get("exp", 0)))
for plane in DOCS:
    leg(plane, "port", PORT, None, token, "naturally-aged")
print("census-after port=%s ref=%s" % (census(PORT, token, None), census(REF, ref_token, ref_host)))
print("CAPTURE_DONE=%s" % time.strftime("%FT%TZ", time.gmtime()))
