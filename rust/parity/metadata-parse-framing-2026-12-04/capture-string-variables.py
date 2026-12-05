"""Does the reference JSON-parse a `variables` value that arrives as a string?

The green mutant in the flip suite changed the `Value::Null` arm of `unaccepted_type_word` and no leg
moved, because serde turns a JSON `null` into `Option::None`, so that arm is unreachable. It left a
neighbouring question open: in a urlencoded body, `variables` can only ever arrive as a **string**, and
the port refuses any string with `Expected "variables" param to be empty or an object, but given string.`
If the reference instead parses that string as JSON and proceeds, the port is wrong for every form body
that carries variables. Legs are invalid by construction (a query-less document, an unparseable string),
so nothing can persist, and the same values go through the GET query-parameter path for comparison.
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

Q = "query{ __typename }"
FORMS = (
    ("form-variables-object", "query=%s&variables=%%7B%%22a%%22%%3A1%%7D" % urllib.parse.quote(Q)),
    ("form-variables-null", "query=%s&variables=null" % urllib.parse.quote(Q)),
    ("form-variables-unparseable", "query=%s&variables=notjson" % urllib.parse.quote(Q)),
    ("form-variables-empty", "query=%s&variables=" % urllib.parse.quote(Q)),
    ("form-extensions-object", "query=%s&extensions=%%7B%%22a%%22%%3A1%%7D" % urllib.parse.quote(Q)),
    ("form-variables-array", "query=%s&variables=%%5B1%%5D" % urllib.parse.quote(Q)),
)
GETS = (
    ("get-variables-object", "/metadata?query=%s&variables=%%7B%%22a%%22%%3A1%%7D" % urllib.parse.quote(Q)),
    ("get-variables-null", "/metadata?query=%s&variables=null" % urllib.parse.quote(Q)),
    ("get-variables-unparseable", "/metadata?query=%s&variables=notjson" % urllib.parse.quote(Q)),
)


def probe(base, path, token, host, method, raw=None, media=None):
    headers = {"Origin": base}
    if token:
        headers["Authorization"] = "Bearer " + token
    if media:
        headers["Content-Type"] = media
    if host:
        headers["Host"] = host
    req = urllib.request.Request(base + path, data=raw, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            pairs = list(resp.headers.items())
            return resp.status, pairs, resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, list(err.headers.items()), err.read().decode("utf-8", "replace")


for name, form in FORMS:
    for label, base, token, host in (
        ("ref ", REF, REF_TOKEN["token"], REF_HOST),
        ("port", PORT, PORT_TOKEN, None),
    ):
        status, pairs, body = probe(
            base, "/metadata", token, host, "POST", form.encode(), "application/x-www-form-urlencoded"
        )
        kept = {k.lower(): v for k, v in pairs if k.lower() in ("content-type", "content-length", "allow")}
        print("FORMVAR %s %s http=%s %s bytes=%d body=%s" % (name, label, status, kept, len(body), body[:170].replace("\n", " ")))

for name, path in GETS:
    for label, base, token, host in (
        ("ref ", REF, REF_TOKEN["token"], REF_HOST),
        ("port", PORT, PORT_TOKEN, None),
    ):
        status, pairs, body = probe(base, path, token, host, "GET")
        kept = {k.lower(): v for k, v in pairs if k.lower() in ("content-type", "content-length", "allow")}
        print("GETVAR %s %s http=%s %s bytes=%d body=%s" % (name, label, status, kept, len(body), body[:170].replace("\n", " ")))
