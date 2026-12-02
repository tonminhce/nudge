import json
import urllib.request

ref = json.load(open('/tmp/ref-token-creds.json'))
port = json.load(open('/tmp/nudge-token-mine.json'))
port_token = port.get('token') or port.get('accessToken')
HOST = 'ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001'


def post(url, token, host, query):
    req = urllib.request.Request(url, data=json.dumps({'query': query}).encode(), method='POST')
    req.add_header('content-type', 'application/json')
    req.add_header('authorization', 'Bearer ' + token)
    if host:
        req.add_header('host', host)
    try:
        with urllib.request.urlopen(req, timeout=30) as res:
            return res.status, json.loads(res.read().decode())
    except urllib.error.HTTPError as err:
        return err.code, json.loads(err.read().decode())


def one(url, token, host, doc):
    st, body = post(url, token, host, doc)
    errs = [{'message': e.get('message'),
             'code': (e.get('extensions') or {}).get('code')} for e in (body.get('errors') or [])]
    return {'request': doc, 'http': st, 'errors': errs,
            'data': (body.get('data') if not errs else None)}


REF_M = 'http://127.0.0.1:3001/metadata'
REF_C = 'http://127.0.0.1:3001/graphql'
PORT_M = 'http://127.0.0.1:3000/metadata'
PORT_C = 'http://127.0.0.1:3000/graphql'

out = {
    'measuredAt': '2026-12-02',
    'purpose': ('independent live spot-check of two claims published by rust/tools/api-surface-diff.py '
                'in api-surface-diff-2026-12-02.json; reference is read-only'),
    'metadataOperationPlacement': [
        one(REF_M, ref['token'], HOST, 'mutation { getView { id } }'),
        one(PORT_M, port_token, None, 'mutation { getView { id } }'),
        one(REF_M, ref['token'], HOST, 'query { getView { id: "x" } }'),
    ],
    'coreScalarForeignKey': {
        'introspection': [
            one(REF_C, ref['token'], HOST, '{ __type(name: "Person") { name fields { name } } }'),
            one(PORT_C, port_token, None, '{ __type(name: "Person") { name fields { name } } }'),
        ],
        'live': [
            one(REF_C, ref['token'], HOST, '{ people { edges { node { id companyId } } } }'),
            one(PORT_C, port_token, None, '{ people { edges { node { id companyId } } } }'),
        ],
    },
}

for block in out['coreScalarForeignKey']['introspection']:
    t = ((block.get('data') or {}).get('__type') or {})
    block['fieldCount'] = len(t.get('fields') or [])
    block['hasCompanyId'] = any(f['name'] == 'companyId' for f in (t.get('fields') or []))

with open('rust/parity/backend/surface-claims-spotcheck-2026-12-02.json', 'w') as handle:
    json.dump(out, handle, indent=1, sort_keys=True)

refi, porti = out['coreScalarForeignKey']['introspection']
print('placement: reference=%s port=%s' % (
    out['metadataOperationPlacement'][0]['errors'], out['metadataOperationPlacement'][1]['errors']))
print('Person companyId: reference declared=%s (%d fields) | port declared=%s (%d fields)' % (
    refi['hasCompanyId'], refi['fieldCount'], porti['hasCompanyId'], porti['fieldCount']))
print('live values: reference=%s port=%s' % (
    json.dumps(out['coreScalarForeignKey']['live'][0].get('data')),
    json.dumps(out['coreScalarForeignKey']['live'][1].get('data'))))
