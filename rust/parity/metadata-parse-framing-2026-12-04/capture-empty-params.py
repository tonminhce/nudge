"""The empty/typed parameter legs, measured before the pin is allowed to assert them.

`variables` and `extensions` arrive from a form as text and from a JSON body as a value, so the
question this file answers is what the reference does with each: an empty form value, a null, an
array, a number, a boolean. The port's guard reads `if !value.is_empty()` for form values, which is
only correct if the reference lets an empty value through.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3095"
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
PORT_TOKEN = json.load(open("/tmp/mc-ae-port-token.json"))["token"]
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc
FORM = "application/x-www-form-urlencoded"
DOC = "query=query%7B__typename%7D"

LEGS = [
    ("form-empty-variables", FORM, (DOC + "&variables=").encode()),
    ("form-empty-operation-name", FORM, (DOC + "&operationName=").encode()),
    ("form-empty-query", FORM, (DOC + "&query=").encode()),
    ("json-null-variables", "application/json", b'{"query":"query{ __typename }","variables":null}'),
    ("json-empty-object-variables", "application/json", b'{"query":"query{ __typename }","variables":{}}'),
    ("json-number-variables", "application/json", b'{"query":"query{ __typename }","variables":123}'),
    ("json-bool-extensions", "application/json", b'{"query":"query{ __typename }","extensions":true}'),
    ("json-array-extensions", "application/json", b'{"query":"query{ __typename }","extensions":[]}'),
    ("json-null-extensions", "application/json", b'{"query":"query{ __typename }","extensions":null}'),
    ("json-empty-string-extensions", "application/json", b'{"query":"query{ __typename }","extensions":""}'),
]


def probe(base, token, host, media, raw):
    headers = {"Origin": base, "Content-Type": media, "Authorization": "Bearer " + token}
    if host:
        headers["Host"] = host
    req = urllib.request.Request(base + "/metadata", data=raw, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, list(resp.headers.items()), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, list(err.headers.items()), err.read().decode("utf-8", "replace")


for name, media, raw in LEGS:
    for label, base, token, host in (
        ("ref ", REF, REF_TOKEN["token"], REF_HOST),
        ("port", PORT, PORT_TOKEN, None),
    ):
        status, pairs, body = probe(base, token, host, media, raw)
        kept = {
            k.lower(): v
            for k, v in pairs
            if k.lower() in ("content-type", "content-length", "allow")
        }
        print("PARAM %s %s http=%s %s body=%s" % (name, label, status, kept, body[:200]))
