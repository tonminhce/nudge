#!/usr/bin/env python3
"""Do the roots the differ calls "no reference counterpart" actually answer on the reference?

Introspection is one denominator; a live document is another. Each root is asked both ways on the
plane the port serves it from, with a payload that cannot write (invalid by construction).
"""
import json
import urllib.error
import urllib.request

TOK = json.load(open('/tmp/ci-ref-token.json'))['token']
HOST = json.load(open('/tmp/nudge-ref-creds.json'))['origin'].split('//', 1)[1]


def ask(origin, query):
    req = urllib.request.Request('http://127.0.0.1:3001' + origin,
                                 data=json.dumps({'query': query}).encode(), method='POST')
    req.add_header('Content-Type', 'application/json')
    req.add_header('Host', HOST)
    req.add_header('Authorization', 'Bearer ' + TOK)
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return resp.status, json.loads(resp.read().decode())
    except urllib.error.HTTPError as err:
        raw = err.read().decode('utf8', 'replace')
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {'_raw': raw[:160]}


DOCS = [
    ('core', 'search', '{ search(filter: {ilike: "zz"}, first: 1) { totalCount } }'),
    ('core', 'search-type', '{ __type(name: "SearchResultConnection") { name kind fieldCount: fields { name } } }'),
    ('core', 'search-type-plain', '{ __type(name: "SearchResultConnection") { name kind fields { name } } }'),
    ('core', 'currentWorkspace', '{ currentWorkspace { id } }'),
    ('core', 'recordPermissions', '{ recordPermissions(input: {objectName: "person", recordIds: ["00000000-0000-0000-0000-000000000000"]}) { entityId } }'),
    ('core', 'createFileUpload', 'mutation { createFileUpload(input: {fileName: "x", mimeType: "zz/zz", fileSize: -1}) { id } }'),
    ('core', 'abortFileUpload', 'mutation { abortFileUpload(uploadId: "00000000-0000-0000-0000-000000000000") }'),
    ('core', 'completeFileUpload', 'mutation { completeFileUpload(input: {uploadId: "00000000-0000-0000-0000-000000000000", id: "00000000-0000-0000-0000-000000000000"}) { id } }'),
    ('metadata', 'search', '{ search(filter: {ilike: "zz"}, first: 1) { totalCount } }'),
    ('metadata', 'currentWorkspace', '{ currentWorkspace { id } }'),
    ('metadata', 'createFileUpload', 'mutation { createFileUpload(input: {fileName: "x", mimeType: "zz/zz", fileSize: -1}) { id } }'),
    ('metadata', 'abortFileUpload', 'mutation { abortFileUpload(uploadId: "00000000-0000-0000-0000-000000000000") }'),
]
out = []
for plane, name, doc in DOCS:
    origin = '/graphql' if plane == 'core' else '/metadata'
    status, body = ask(origin, doc)
    errs = [e.get('message') for e in body.get('errors') or []]
    data = body.get('data')
    row = {'plane': plane, 'root': name, 'status': status,
           'errors': [m[:150] for m in errs[:2]],
           'dataKeys': list((data or {}).keys())}
    out.append(row)
    print('%-8s %-22s http=%s data=%s err=%s' % (
        plane, name, status, row['dataKeys'] or '-', (errs[0][:110] if errs else '-')))
json.dump(out, open('ci-hidden-roots.json', 'w'), indent=1)
