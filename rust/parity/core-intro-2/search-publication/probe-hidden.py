#!/usr/bin/env python3
"""Which core types does the reference hide from __schema while still validating against them?

`search` is the row this lane can close without dropping capability: the reference answers a valid
search document on /graphql yet publishes neither the root nor its connection types. This leg fixes
the exact hidden set (root, connection, edge, page-info, filter inputs) and separates that from a root
the reference refuses at validation, because those two need different port behaviour.
"""
import json
import urllib.error
import urllib.request

REF = json.load(open('/tmp/ci-ref-token.json'))
HOST = json.load(open('/tmp/nudge-ref-creds.json'))['origin'].split('//', 1)[1]
OUT = 'rust/parity/core-intro-2/search-publication/ref-hidden-set.json'

TYPES = ['SearchResultConnection', 'SearchResultEdge', 'SearchResultPageInfo', 'SearchRecord',
         'SearchResultType', 'RecordPermissionsResult', 'RecordTargetInput', 'FileUploadTarget',
         'FileWithSignedUrl', 'ObjectRecordFilterInput', 'FilterIs', 'RecordPermissionsInput']
VALIDATOR_KNOWN = {
    'search-valid': '{ search(searchInput: "zz-never-seeded", limit: 1) { edges { node { __typename } } } }',
    'search-bad-arg': '{ search(term: "zz-never-seeded") { __typename } }',
    'search-bad-selection': '{ search(searchInput: "zz-never-seeded", limit: 1) { totalCount } }',
    'recordPermissions': '{ recordPermissions(targets: []) { canUpdate } }',
    'createFileUpload': 'mutation { createFileUpload(filename: "x", size: 1, fileFolder: "IMAGES") { id } }',
}
out = {'typeNames': {}}
for name in TYPES:
    out['typeNames'][name] = {'published': False, 'body': None}


def ask(query, path='/graphql'):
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
            return err.code, {'_raw': raw[:200]}


status, body = ask('{ __schema { types { name } } }')
all_names = {t['name'] for t in (((body.get('data') or {}).get('__schema') or {}).get('types') or [])}
for name in TYPES:
    out['typeNames'][name]['published'] = name in all_names
for name in TYPES:
    status, body = ask('{ __type(name: "%s") { kind name } }' % name)
    out['typeNames'][name]['type_direct'] = (body.get('data') or {}).get('__type')
for label, doc in VALIDATOR_KNOWN.items():
    status, body = ask(doc)
    out.setdefault('validator', {})[label] = {
        'doc': doc, 'status': status,
        'data': body.get('data'),
        'errors': [e.get('message', '') for e in (body.get('errors') or [])],
    }
with open(OUT, 'w') as handle:
    json.dump(out, handle, indent=1, sort_keys=True)
for name in TYPES:
    print('%-26s published=%s __type=%s' % (
        name, out['typeNames'][name]['published'], json.dumps(out['typeNames'][name]['type_direct'])))
for label, leg in out['validator'].items():
    print('%-18s status=%s data=%s errors=%s' % (
        label, leg['status'], json.dumps(leg['data'])[:60], [e[:58] for e in leg['errors']]))
