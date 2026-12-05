"""Full response bodies for the `POST /metadata` payload refusals, both sides.

`capture-parse-legs.py` establishes the status split; this file records the bytes so the port's
refusal can be written against the reference's actual envelope rather than against a guess. The
reference's answer to `{}` is a GraphQL envelope with `code: BAD_REQUEST`, while its answer to a body
that is not JSON at all is a framework HTTP exception with `statusCode` - two different shapes for two
different layers, which is why the port cannot copy one body and be right in both cases.

The GET-without-query legs are included because the port has a separate refusal for them
(`metadata/api.rs:123`) and the row only measures POST, so the GET behaviour is recorded rather than
changed.
"""

import json
import os
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
REF = "http://127.0.0.1:3001"
PORT = os.environ.get("MC_PORT_ORIGIN", "http://127.0.0.1:3095")
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
PORT_TOKEN = json.load(open("/tmp/mc-ae-port-token.json"))["token"]
HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

LEGS = [
    ("post-empty-object", "POST", "/metadata", b"{}"),
    ("post-empty-json-string", "POST", "/metadata", b'""'),
    ("post-not-json", "POST", "/metadata", b'{"query": '),
    ("post-two-operations", "POST", "/metadata",
     json.dumps({"query": "query A{ __typename } query B{ __typename }"}).encode()),
    ("get-without-query", "GET", "/metadata", None),
    ("post-empty-object-core", "POST", "/graphql", b"{}"),
]


def go(base, method, path, raw, token, host=None):
    req = urllib.request.Request(base + path, data=raw, method=method)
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


def header(headers, name):
    for key, value in headers.items():
        if key.lower() == name:
            return value
    return None


print("CAPTURE_START=%s" % time.strftime("%FT%TZ", time.gmtime()))
print("TIP=%s" % subprocess.run(["git", "-C", WT, "rev-parse", "--short", "HEAD"],
                                capture_output=True, text=True).stdout.strip())
print("healthz_ref=%s healthz_port=%s" % (
    subprocess.run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}", REF + "/healthz"],
                   capture_output=True, text=True).stdout.strip(),
    subprocess.run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}", PORT + "/healthz"],
                   capture_output=True, text=True).stdout.strip()))
for name, method, path, raw in LEGS:
    for side, base, token, host in (
        ("reference", REF, REF_TOKEN["token"], HOST),
        ("port", PORT, PORT_TOKEN, None),
    ):
        status, headers, body = go(base, method, path, raw, token, host)
        print("BODY %s/%s http=%s len=%s ct=%r body=%s" % (
            name, side, status, header(headers, "content-length"),
            header(headers, "content-type"), body.replace("\n", " ")[:260]))
print("CAPTURE_DONE=%s" % time.strftime("%FT%TZ", time.gmtime()))
