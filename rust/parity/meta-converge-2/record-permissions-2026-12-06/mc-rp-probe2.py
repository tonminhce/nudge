"""Second read-only reference probe: the real object/record pair and the cap refusal, fresh token.

The first pass (`/tmp/mc-rp-probe.py`) fixed the ordering, dedupe, coercion and anonymous frames but
guessed the core-plane record root, so `findManyCompanies` answered Cannot query field. This pass reads
the record id from a root the reference actually publishes.
"""

import json
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open("/tmp/mc-rp-ref-token.json"))
SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
QUERY = "query RP($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS
import uuid
A = str(uuid.uuid4())


def headers(token=True, origin=None):
    out = {"Content-Type": "application/json", "Host": urllib.parse.urlsplit(TOKEN["origin"]).netloc}
    if origin:
        out["Origin"] = origin
    if token:
        out["Authorization"] = "Bearer " + TOKEN["token"]
    return out


def ask(path, body, token=True, origin=None):
    data = json.dumps(body).encode()
    request = urllib.request.Request(REF + path, data=data, headers=headers(token, origin), method="POST")
    try:
        with urllib.request.urlopen(request, timeout=120) as resp:
            return resp.status, resp.read(200_000).decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read(200_000).decode("utf-8", "replace")


out = open("/tmp/mc-rp-probe2.txt", "w")


def record(leg, status, text):
    out.write("LEG %s http=%s\nBODY %s\n\n" % (leg, status, text))
    print("LEG %s http=%s bytes=%s" % (leg, status, len(text)))


record("query-roots", *ask("/graphql", {"query": "query{ __schema{ queryFields{ name } } }"}))
record("objects-singular", *ask("/metadata", {"query": "query{ objects(filter:{}){ edges{ node{ id nameSingular } } } }"},
                                origin=TOKEN["origin"]))
record("cap-101", *ask("/metadata", {"query": QUERY, "variables": {"targets": [
    {"objectMetadataId": A, "recordId": str(uuid.uuid4())} for _ in range(101)]}}, origin=TOKEN["origin"]))
out.close()

doc = json.loads([b for b in open('/tmp/mc-rp-probe2.txt').read().split('\n\n')
                  if b.startswith('LEG query-roots')][0].split('BODY ', 1)[1])
names = [f["name"] for f in doc["data"]["__schema"]["queryFields"]]
print("CORE_QUERY_ROOTS=%s" % len(names))
print("RECORD_LIKE=%s" % " ".join(n for n in names if n.lower().startswith(("compan", "person", "findmany")) ))
