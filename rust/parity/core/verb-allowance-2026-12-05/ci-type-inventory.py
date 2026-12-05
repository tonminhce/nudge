#!/usr/bin/env python3
"""Is each type behind a core root published by the reference on either plane?

Removal of a port-only root has to leave the type inventory alone, so the answer is captured per plane
before any field is unpublished. Read-only: __schema introspection writes nothing.
"""
import json
import urllib.request

REF = json.load(open('/tmp/ci-ref-token.json'))
HOST = json.load(open('/tmp/nudge-ref-creds.json'))['origin'].split('//', 1)[1]
WANT = [
    'SearchResultConnection',
    'SearchResultEdge',
    'SearchResultPageInfo',
    'Workspace',
    'RecordPermissionsResult',
    'RecordTargetInput',
    'FileUploadTarget',
    'FileWithSignedUrl',
    'ObjectRecordFilterInput',
    'CoreWorkflow',
    'CoreWorkflowConnection',
]


def ask(path, query):
    req = urllib.request.Request('http://127.0.0.1:3001' + path,
                                 data=json.dumps({'query': query}).encode(), method='POST')
    req.add_header('Content-Type', 'application/json')
    req.add_header('Host', HOST)
    req.add_header('Authorization', 'Bearer ' + REF['token'])
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode())


out = {}
for plane, path in (('core', '/graphql'), ('metadata', '/metadata')):
    types = ask(path, 'query{ __schema { types { name kind } } }')
    names = {entry['name']: entry['kind'] for entry in types['data']['__schema']['types']}
    roots = ask(path, 'query{ __schema { queryType { fields { name } } '
                      'mutationType { fields { name } } } }')
    q = [f['name'] for f in roots['data']['__schema']['queryType']['fields']]
    m = [f['name'] for f in roots['data']['__schema']['mutationType']['fields']]
    out[plane] = {
        'typeCount': len(names),
        'queryRootCount': len(q),
        'mutationRootCount': len(m),
        'wanted': {name: {'kind': names.get(name), 'published': name in names} for name in WANT},
        'roots': {name: {'query': name in q, 'mutation': name in m}
                  for name in ('search', 'currentWorkspace', 'recordPermissions',
                               'coreWorkflows', 'createFileUpload', 'completeFileUpload')},
    }

json.dump(out, open('rust/parity/core/verb-allowance-2026-12-05/ci-type-inventory.json', 'w'),
          indent=1, sort_keys=True)
for plane in ('core', 'metadata'):
    d = out[plane]
    print(plane, 'types=%s query=%s mutation=%s' % (d['typeCount'], d['queryRootCount'],
                                                    d['mutationRootCount']))
    print('  roots:', {k: v for k, v in d['roots'].items() if v['query'] or v['mutation']} or 'none')
    print('  published wanted:', sorted(n for n, v in d['wanted'].items() if v['published']))
    print('  absent wanted:', sorted(n for n, v in d['wanted'].items() if not v['published']))
