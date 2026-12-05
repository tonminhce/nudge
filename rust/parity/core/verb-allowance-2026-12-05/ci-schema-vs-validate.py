#!/usr/bin/env python3
"""Is the schema that answers core __schema the same one that validates a core document?

The differ builds its core denominator from __schema. If a root validates but is not introspectable,
the two are different schema objects and an op-extra row built from __schema alone can be an artifact.
"""
import json
import urllib.error
import urllib.request

REF = json.load(open('/tmp/ci-ref-token.json'))
REF_HOST = json.load(open('/tmp/nudge-ref-creds.json'))['origin'].split('//', 1)[1]
PORT_TOKEN = json.load(open('/tmp/nudge-token-mine.json')).get('token')


def ask(base, query, token, host=None, port_path='/graphql'):
    req = urllib.request.Request(base + port_path, data=json.dumps({'query': query}).encode(), method='POST')
    req.add_header('Content-Type', 'application/json')
    if host:
        req.add_header('Host', host)
    if token:
        req.add_header('Authorization', 'Bearer ' + token)
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return resp.status, json.loads(resp.read().decode())
    except urllib.error.HTTPError as err:
        raw = err.read().decode('utf8', 'replace')
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {'_raw': raw[:160]}


rows = []
LEGS = [
    ('ref', '{ __type(name: "Query") { fields { name } } }', 'search'),
    ('ref', '{ __schema { queryType { fields { name } } } }', 'search'),
    ('ref', '{ search }', 'search'),
    ('ref', '{ __type(name: "SearchResultConnection") { name kind fields { name } } }', 'search'),
    ('port', '{ __schema { queryType { fields { name } } } }', 'search'),
    ('port', '{ search }', 'search'),
    ('port', '{ __type(name: "SearchResultConnection") { name kind fields { name } } }', 'search'),
]
for side, doc, needle in LEGS:
    if side == 'ref':
        status, body = ask('http://127.0.0.1:3001', doc, REF['token'], REF_HOST)
    else:
        status, body = ask('http://127.0.0.1:3000', doc, PORT_TOKEN)
    names = None
    data = body.get('data') or {}
    if '__type' in data:
        names = [f['name'] for f in ((data.get('__type') or {}).get('fields') or [])]
    elif '__schema' in data:
        names = [f['name'] for f in (((data.get('__schema') or {}).get('queryType') or {}).get('fields') or [])]
    errs = [e.get('message') for e in body.get('errors') or []]
    rows.append({'side': side, 'doc': doc[:70], 'status': status, 'count': len(names) if names else None,
                 'has_search': (needle in names) if names else None,
                 'errors': [m[:130] for m in errs[:2]]})
    print('%-4s %-58s http=%s fields=%s search_listed=%s err=%s' % (
        side, doc[:58].replace('\n', ' '), status, len(names) if names is not None else '-',
        ('yes' if names and needle in names else 'no') if names is not None else '-',
        (errs[0][:100] if errs else '-')))
json.dump(rows, open('ci-schema-vs-validate.json', 'w'), indent=1)
