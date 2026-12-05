#!/usr/bin/env python3
"""Does the reference EXECUTE recordPermissions on /metadata, and which family types does core publish?

The three `core/*` `op-extra` rows can only be closed by dropping the port's core registrations if the
roots stay served on `/metadata`. Declaring a root is not serving it: the port's metadata plane carries
`recordPermissions` in `STUB_ROOTS`, whose responder answers a declared default rather than computing
permissions. This probe captures what the reference actually returns for a valid-but-nonexistent target,
which is a query and therefore cannot persist rows (the accepted-mutation battery did).

Type list is a `__type` census on both planes so the delete set is measured, not inferred from the port's
own table.
"""
import json
import urllib.error
import urllib.request

REF = json.load(open('/tmp/ci-ref-token.json'))
HOST = json.load(open('/tmp/nudge-ref-creds.json'))['origin'].split('//', 1)[1]
OUT = 'rust/parity/core-intro-2/three-roots/ref-family-and-execution.json'

PLANES = {'core': '/graphql', 'metadata': '/metadata'}
TYPES = ['RecordPermissionsResult', 'RecordTargetInput', 'RecordPermissionsDTO', 'ObjectRecordsPermissions',
         'FileUploadTarget', 'FileWithSignedUrl', 'FileFolder', 'Upload']
NIL = '00000000-0000-0000-0000-000000000000'
EXEC = {
    'recordPermissions-valid-absent-target': (
        'query{ recordPermissions(targets: [{objectMetadataId: "%s", recordId: "%s"}])'
        ' { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }'
        % (NIL, NIL)
    ),
    'recordPermissions-empty-targets': 'query{ recordPermissions(targets: []) { objectMetadataId } }',
}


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


out = {'planes': {}}
for plane, path in PLANES.items():
    block = {'types': {}, 'execution': {}, 'roots': {}}
    for name in TYPES:
        status, body = ask('{ __type(name: "%s") { kind name } }' % name, path)
        block['types'][name] = {'status': status, 'type': (body.get('data') or {}).get('__type'),
                                'errors': [e.get('message', '') for e in (body.get('errors') or [])]}
    for label, doc in EXEC.items():
        status, body = ask(doc, path)
        block['execution'][label] = {'doc': doc, 'status': status, 'body': body}
    for kind in ('Query', 'Mutation'):
        status, body = ask('{ __type(name: "%s") { fields { name } } }' % kind, path)
        fields = [f.get('name') for f in (((body.get('data') or {}).get('__type') or {}).get('fields') or [])]
        block['roots'][kind] = {'status': status, 'count': len(fields),
                                'trio': [n for n in fields if n in
                                         ('recordPermissions', 'createFileUpload', 'completeFileUpload')]}
    out['planes'][plane] = block

with open(OUT, 'w') as handle:
    json.dump(out, handle, indent=1, sort_keys=True)

for plane in PLANES:
    b = out['planes'][plane]
    print('== %s ==' % plane)
    for kind, leg in sorted(b['roots'].items()):
        print('  roots %-9s count=%s trioPublished=%s' % (kind, leg['count'], leg['trio']))
    for name, leg in sorted(b['types'].items()):
        print('  type  %-26s %s' % (name, json.dumps(leg['type'])))
    for label, leg in sorted(b['execution'].items()):
        print('  exec  %-38s status=%s body=%s' % (label, leg['status'], json.dumps(leg['body'])[:220]))
