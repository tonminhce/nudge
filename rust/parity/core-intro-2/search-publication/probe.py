#!/usr/bin/env python3
"""Is the reference core `search` root published, typed, and executed?

The ledger's surviving core row says the port PUBLISHES `search` on /graphql where the reference
does not. This probe separates the three things a row can mean: publication (does __schema report the
root), type reachability (does __type resolve the return type), and execution (does a valid document
answer). Every leg is a read-only query with a term that matches nothing, so no leg can write a row.
"""
import json
import urllib.error
import urllib.request

REF = json.load(open('/tmp/ci-ref-token.json'))
HOST = json.load(open('/tmp/nudge-ref-creds.json'))['origin'].split('//', 1)[1]
OUT = 'rust/parity/core-intro-2/search-publication/ref-core-search.json'
out = {}


def ask(path, query):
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


status, body = ask('/graphql', '{ __schema { queryType { fields { name } } } }')
q_fields = [f['name'] for f in
            (((body.get('data') or {}).get('__schema') or {}).get('queryType') or {}).get('fields') or []]
out['publishedQueryRootCount'] = len(q_fields)
out['searchPublishedOnCore'] = 'search' in q_fields

status, body = ask('/graphql', '{ __type(name: "Query") { name fields { name } } }')
out['typeQueryHasSearch'] = any(f['name'] == 'search' for f in
                                ((((body.get('data') or {}).get('__type') or {}).get('fields')) or []))

status, body = ask('/graphql', '{ __type(name: "SearchResultConnection") { kind name '
                               'fields { name type { kind name ofType { kind name } } } } }')
out['connectionType'] = body

status, body = ask('/graphql', '{ __schema { types { name } } }')
names = [t['name'] for t in (((body.get('data') or {}).get('__schema') or {}).get('types') or [])]
out['connectionTypeInSchemaTypes'] = 'SearchResultConnection' in names

conn_fields = [f['name'] for f in
               ((((out['connectionType'].get('data') or {}).get('__type') or {}).get('fields')) or [])]
sel = 'totalCount edges { cursor node { __typename } } pageInfo { hasNextPage }'
doc = '{ search(searchInput: "zz-never-seeded", limit: 1) { %s } }' % sel
status, body = ask('/graphql', doc)
out['execution'] = {'doc': doc, 'selection': conn_fields, 'status': status, 'body': body}

lean = '{ search(searchInput: "zz-never-seeded", limit: 1) { edges { node { __typename } } ' \
       'pageInfo { hasNextPage } } }'
status, body = ask('/graphql', lean)
out['leanExecution'] = {'doc': lean, 'status': status, 'body': body}

status, body = ask('/metadata', doc)
out['metadataExecution'] = {'status': status, 'body': body}

with open(OUT, 'w') as handle:
    json.dump(out, handle, indent=1, sort_keys=True)
print('searchPublishedOnCore=%s connectionInTypes=%s connFields=%s' % (
    out['searchPublishedOnCore'], out['connectionTypeInSchemaTypes'], conn_fields))
print('exec_status=%s exec_errors=%s' % (
    out['execution']['status'],
    [e.get('message', '')[:70] for e in (out['execution']['body'].get('errors') or [])][:3]))
print('exec_data=%s' % json.dumps(out['execution']['body'].get('data'))[:160])
print('meta_exec_status=%s meta_exec=%s' % (
    out['metadataExecution']['status'],
    json.dumps(out['metadataExecution']['body'])[:160]))
