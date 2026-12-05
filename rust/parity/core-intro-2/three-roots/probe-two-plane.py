#!/usr/bin/env python3
"""Which plane serves recordPermissions, createFileUpload and completeFileUpload on the reference?

The three surviving `core/*` `op-extra` rows claim the port publishes roots the reference does not.
The claim needs the reference's own answer on BOTH planes before anything is dropped, because dropping
a core registration only matches the reference if the operation stays reachable on `/metadata` - if it
does not, the port loses capability, which is a regression rather than a fix.

Every mutation document here is invalid by construction: a no-argument form fails at validation before
any resolver runs, and the bad-enum form fails on the `FileFolder` value. A reference mutation that is
ACCEPTED writes rows (the earlier battery persisted four people), so nothing in this file can execute.
"""
import json
import urllib.error
import urllib.request

REF = json.load(open('/tmp/ci-ref-token.json'))
HOST = json.load(open('/tmp/nudge-ref-creds.json'))['origin'].split('//', 1)[1]
OUT = 'rust/parity/core-intro-2/three-roots/ref-three-roots.json'

PLANES = {'core': '/graphql', 'metadata': '/metadata'}
NO_ARG = {
    'recordPermissions': 'query { recordPermissions { canUpdate } }',
    'createFileUpload': 'mutation { createFileUpload { id } }',
    'completeFileUpload': 'mutation { completeFileUpload { id } }',
}
BAD_ENUM = {
    'createFileUpload': 'mutation { createFileUpload(filename: "zz", size: 1, '
                        'fileFolder: ZZ_NEVER_A_FOLDER) { id } }',
    'completeFileUpload': 'mutation { completeFileUpload(fileId: "zz-never-a-uuid") { id } }',
}
TYPES = ['RecordPermissionsResult', 'RecordTargetInput', 'FileWithSignedUrl', 'FileUploadTarget',
         'FileFolder', 'Upload']
out = {'planes': {}}


def ask(query, path):
    req = urllib.request.Request('http://127.0.0.1:3001' + path,
                                 data=json.dumps({'query': query}).encode(), method='POST')
    req.add_header('Content-Type', 'application/json')
    req.add_header('Host', HOST)
    req.add_header('Authorization', 'Bearer ' + REF['token'])
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return resp.status, json.loads(resp.read().decode())
    except urllib.error.HTTPError as err:
        raw = err.read().decode('utf8', 'replace')
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {'_raw': raw[:240]}
    except Exception as exc:  # noqa: BLE001 - a dead reference is a result, not a crash
        return 0, {'_connect': str(exc)[:160]}


for plane, path in PLANES.items():
    block = {'rootFields': {}, 'validation': {}, 'types': {}}
    for kind, root in (('Query', 'recordPermissions'),
                       ('Mutation', 'createFileUpload'),
                       ('Mutation', 'completeFileUpload')):
        status, body = ask('{ __type(name: "%s") { fields { name type { kind name ofType { kind name } } } } }' % kind, path)
        fields = ((body.get('data') or {}).get('__type') or {}).get('fields') or []
        hit = [f for f in fields if f.get('name') == root]
        block['rootFields']['%s.%s' % (kind, root)] = {
            'status': status,
            'declared': bool(hit),
            'fieldCount': len(fields),
            'returnType': hit[0].get('type') if hit else None,
        }
    for name, doc in NO_ARG.items():
        status, body = ask(doc, path)
        block['validation']['no-arg:' + name] = {
            'doc': doc, 'status': status,
            'errors': [e.get('message', '') for e in (body.get('errors') or [])],
            'hasData': (body.get('data') is not None),
        }
    for name, doc in BAD_ENUM.items():
        status, body = ask(doc, path)
        block['validation']['bad-enum:' + name] = {
            'doc': doc, 'status': status,
            'errors': [e.get('message', '') for e in (body.get('errors') or [])],
            'hasData': (body.get('data') is not None),
        }
    for name in TYPES:
        status, body = ask('{ __type(name: "%s") { kind name } }' % name, path)
        block['types'][name] = (body.get('data') or {}).get('__type')
    out['planes'][plane] = block

with open(OUT, 'w') as handle:
    json.dump(out, handle, indent=1, sort_keys=True)

for plane in PLANES:
    b = out['planes'][plane]
    print('== %s ==' % plane)
    for key, leg in sorted(b['rootFields'].items()):
        print('  %-34s declared=%s fields=%s type=%s' % (
            key, leg['declared'], leg['fieldCount'], json.dumps(leg['returnType'])[:52]))
    for key, leg in sorted(b['validation'].items()):
        print('  %-30s status=%s data=%s errors=%s' % (
            key, leg['status'], leg['hasData'], [e[:64] for e in leg['errors']]))
    for key, val in sorted(b['types'].items()):
        print('  type %-24s %s' % (key, json.dumps(val)))
