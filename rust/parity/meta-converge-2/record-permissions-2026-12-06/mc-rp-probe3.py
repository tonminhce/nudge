"""Third read-only reference probe: what the reference answers for a REAL object/record pair.

The first two passes only covered random (unresolvable) ids. This one reads a company row the reference
already has and asks `recordPermissions` about it, which is the leg the coverage-census rows are written
against. Queries only - no mutation touches the read-only host.
"""

import json
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open("/tmp/mc-rp-ref-token.json"))
SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
QUERY = "query RP($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS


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


out = open("/tmp/mc-rp-probe3.txt", "w")


def record(leg, status, text):
    out.write("LEG %s http=%s\nBODY %s\n\n" % (leg, status, text))
    print("LEG %s http=%s bytes=%s" % (leg, status, len(text)))


for shape in ("companies { edges { node { id } } }",
              "companies(first:2) { edges { node { id } } }",
              "companies(paging:{first:2}) { edges { node { id } } }",
              "companies(limit:2) { edges { node { id } } }"):
    record("core-" + shape.split()[1].strip("{}"), *ask("/graphql", {"query": "query{ %s }" % shape}))

record("objects-200", *ask("/metadata", {"query": "query{ objects(paging:{first:200}){ edges{ node{ id nameSingular } } } }"},
                           origin=TOKEN["origin"]))
out.close()

blocks = {}
for b in open('/tmp/mc-rp-probe3.txt').read().split('\n\n'):
    if b.startswith('LEG '):
        blocks[b.split()[1]] = b.split('BODY ', 1)[1]

company_id = None
try:
    doc = json.loads(blocks['objects-200'])
    for edge in doc['data']['objects']['edges']:
        if edge['node'].get('nameSingular') == 'company':
            company_id = edge['node']['id']
except Exception as err:
    print('objects-parse=%r' % (err,))
print('COMPANY_OBJECT=%s' % company_id)

record_id = None
for key, body in blocks.items():
    if not key.startswith('core-'):
        continue
    try:
        doc = json.loads(body)
    except Exception:
        continue
    edges = ((doc.get('data') or {}).get('companies') or {}).get('edges') or []
    if edges:
        record_id = edges[0]['node']['id']
        print('RECORD_FROM=%s' % key)
        break
print('COMPANY_RECORD=%s' % record_id)

if company_id and record_id:
    status, text = ask("/metadata", {"query": QUERY, "variables": {"targets": [
        {"objectMetadataId": company_id, "recordId": record_id}]}}, origin=TOKEN["origin"])
    with open('/tmp/mc-rp-probe3.txt', 'a') as fh:
        fh.write("LEG real-pair http=%s\nBODY %s\n" % (status, text))
    print("LEG real-pair http=%s\nBODY %s" % (status, text))
else:
    print("REAL_PAIR=SKIPPED")
