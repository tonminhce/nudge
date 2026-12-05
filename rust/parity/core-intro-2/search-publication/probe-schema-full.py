#!/usr/bin/env python3
"""The reference core plane's complete published universe, read-only.

BLOCK A asks which core operations the port refuses and whether the `introspection` row is closed.
A named-subset probe cannot answer the second half of that, so this leg takes the whole `__schema`
answer from the live reference: every published type with its kind, and every root field name on
Query and Mutation. That is the denominator the port's own spec table has to be diffed against, and
it is the evidence for the `type-extra` family the differ has no leg for.
"""
import json
import urllib.error
import urllib.request

REF = json.load(open('/tmp/ci-ref-token.json'))
HOST = json.load(open('/tmp/nudge-ref-creds.json'))['origin'].split('//', 1)[1]
OUT = 'rust/parity/core-intro-2/search-publication/ref-core-schema-full.json'


def ask(query, path='/graphql'):
    req = urllib.request.Request('http://127.0.0.1:3001' + path,
                                 data=json.dumps({'query': query}).encode(), method='POST')
    req.add_header('Content-Type', 'application/json')
    req.add_header('Host', HOST)
    req.add_header('Authorization', 'Bearer ' + REF['token'])
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, json.loads(resp.read().decode())
    except urllib.error.HTTPError as err:
        raw = err.read().decode('utf8', 'replace')
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {'_raw': raw[:200]}


out = {}
status, body = ask('{ __schema { types { kind name } queryType { name fields { name } } '
                   'mutationType { name fields { name } } } }')
schema = (body.get('data') or {}).get('__schema') or {}
out['types'] = sorted((t.get('name') or '') for t in (schema.get('types') or []))
out['typeKinds'] = {t.get('name'): t.get('kind') for t in (schema.get('types') or [])}
out['queryRoots'] = sorted(f['name'] for f in (schema.get('queryType') or {}).get('fields') or [])
out['mutationRoots'] = sorted(f['name'] for f in (schema.get('mutationType') or {}).get('fields') or [])
out['status'] = status
out['errors'] = [e.get('message', '') for e in (body.get('errors') or [])]
out['typeCount'] = len(out['types'])
out['queryCount'] = len(out['queryRoots'])
out['mutationCount'] = len(out['mutationRoots'])

status, body = ask('{ __schema { types { kind name } } }', '/metadata')
meta = (body.get('data') or {}).get('__schema') or {}
out['metadataTypeCount'] = len(meta.get('types') or [])
out['metadataTypes'] = sorted((t.get('name') or '') for t in (meta.get('types') or []))
out['metadataStatus'] = status

search_family = ['SearchRecord', 'SearchResultConnection', 'SearchResultEdge',
                 'SearchResultPageInfo', 'SearchResultType', 'ObjectRecordFilterInput',
                 'FileUploadTarget', 'FileWithSignedUrl', 'RecordPermissionsInput',
                 'RecordPermissionsResult', 'RecordTargetInput']
out['hiddenOnCore'] = {n: n not in out['types'] for n in search_family}
out['hiddenOnCoreButOnMetadata'] = {n: n in out['metadataTypes'] for n in search_family
                                   if n not in out['types']}
with open(OUT, 'w') as handle:
    json.dump(out, handle, indent=1, sort_keys=True)
print('core types=%s queryRoots=%s mutationRoots=%s status=%s errors=%s' % (
    out['typeCount'], out['queryCount'], out['mutationCount'], out['status'], out['errors']))
print('metadata types=%s status=%s' % (out['metadataTypeCount'], out['metadataStatus']))
for name in search_family:
    print('%-26s hiddenOnCore=%s alsoOnMetadata=%s' % (
        name, out['hiddenOnCore'][name], out['hiddenOnCoreButOnMetadata'].get(name, False)))
