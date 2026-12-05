"""Why the ledger's aged-token leg says `port reachedExpiry=False` when the port really does say expired.

`rust/tools/api-surface-diff.py::mint_expired_token` (line 5105) takes `APP_SECRET` from
`NUDGE_SERVER_ENV`, which defaults to `/tmp/nudge-server.env`, and forges an HS256 token keyed by
`sha256(secret + workspaceId + "ACCESS")`. The server that answers the leg is booted with the parity
env, so if the two secrets differ the signature check in `auth/jwt_service.rs:264` fails and the
refusal is "Token invalid." - a message the verdict predicate does not match - and the `exp` check at
`auth/jwt_service.rs:175` is never reached.

This probe replays the minter's construction verbatim against both env files, so the difference
between the two answers is only which secret signed it. It compares nothing but the message, and no
document writes: the payload is a signed-root read.

Lengths and claim fields only; the secret and the tokens are never printed.
"""

import base64
import hashlib
import hmac
import json
import os
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
from collections import OrderedDict

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
PORT = os.environ.get("MC_PORT_ORIGIN", "http://127.0.0.1:3095")
ENVS = ["/tmp/nudge-server.env", "/tmp/nudge-server-ui-parity.env"]
PORT_TOKEN_FILE = os.environ.get("MC_PORT_TOKEN_FILE", "/tmp/mc-ae-port-token.json")
DOCS = {
    "core": "/graphql",
    "metadata": "/metadata",
}
QUERY = "query{ people(first:1){ edges{ node{ id } } } }"
META_QUERY = "query{ objects(paging:{first:1}){ edges{ node{ id } } } }"


def b64(raw):
    return base64.urlsafe_b64encode(raw).decode().rstrip("=")


def claims(token):
    part = token.split(".")[1]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part))


def env_value(path, key):
    if not os.path.exists(path):
        return None
    for line in open(path):
        if line.startswith(key + "="):
            return line.strip().split("=", 1)[1].strip('"')
    return None


def mint_expired(secret, live, workspace=None):
    """The differ's construction, replayed: same claim set, same key derivation, same header."""
    token = live["token"]
    body = workspace or live.get("workspaceId") or claims(token).get("workspaceId")
    c = claims(token)
    now = int(time.time())
    iat = int(c.get("iat") or now - 3600)
    exp = int(c.get("exp") or iat + 3600)
    lifetime = max(60, exp - iat)
    payload_map = OrderedDict()
    for key_name, value in (
        ("sub", c.get("sub") or c.get("userId")),
        ("workspaceId", body),
        ("userId", c.get("userId") or c.get("sub")),
        ("userWorkspaceId", c.get("userWorkspaceId")),
        ("authProvider", c.get("authProvider") or "password"),
        ("type", "ACCESS"),
        ("iat", iat),
        ("nbf", iat - lifetime),
        ("exp", iat - lifetime),
    ):
        if value is not None:
            payload_map[key_name] = value
    header = b64(json.dumps({"alg": "HS256", "typ": "JWT"}, separators=(",", ":")).encode())
    payload = b64(json.dumps(payload_map, separators=(",", ":")).encode())
    key = hashlib.sha256((secret + str(body) + "ACCESS").encode()).hexdigest().encode()
    sig = b64(hmac.new(key, (header + "." + payload).encode(), hashlib.sha256).digest())
    return header + "." + payload + "." + sig


def post(path, token, document):
    req = urllib.request.Request(PORT + path, data=json.dumps({"query": document}).encode(), method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Accept", "application/json")
    req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, dict(resp.headers), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, dict(err.headers), err.read().decode("utf-8", "replace")


def report(label, token):
    for plane, path in DOCS.items():
        status, headers, body = post(path, token, QUERY if plane == "core" else META_QUERY)
        try:
            first = (json.loads(body).get("errors") or [{}])[0]
            ext = first.get("extensions") or {}
            code = ext.get("code")
            message = (first.get("message") or "")[:70]
        except Exception:
            code = None
            message = body[:70]
        reached = bool(code == "UNAUTHENTICATED" and "expired" in message.lower())
        print("FORGED %s/%s http=%s code=%r message=%r reachedExpiry=%s" % (label, plane, status, code, message, reached))


print("PROBE_START=%s" % time.strftime("%FT%TZ", time.gmtime()))
print("port=%s tip=%s" % (PORT, subprocess.run(["git", "-C", WT, "rev-parse", "--short", "HEAD"],
                                               capture_output=True, text=True).stdout.strip()))
live = json.load(open(PORT_TOKEN_FILE))


def header_alg(token):
    part = token.split(".")[0]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part)).get("alg")


print("live_token alg=%s len=%d workspaceId=%s" % (
    header_alg(live["token"]), len(live["token"]), live.get("workspaceId")))

for path in ENVS:
    secret = env_value(path, "APP_SECRET")
    label = os.path.basename(path)
    print("ENV %s exists=%s secret_len=%s same_as_parity=%s" % (
        label, os.path.exists(path), len(secret or ""),
        secret == env_value("/tmp/nudge-server-ui-parity.env", "APP_SECRET")))
    if not secret:
        continue
    report(label, mint_expired(secret, live))

print("PROBE_DONE=%s" % time.strftime("%FT%TZ", time.gmtime()))
