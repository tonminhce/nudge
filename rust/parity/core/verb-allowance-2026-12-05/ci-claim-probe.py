#!/usr/bin/env python3
"""Which core-plane roots does the reference engine claim, and which does the framework answer?

Every leg is read-only or invalid by construction (a mutation with its required argument missing, so
the engine refuses it before it can write).
"""
import json
import urllib.error
import urllib.request
from datetime import datetime, timezone

TOKEN = json.load(open('/tmp/ci-ref-token.json'))
TOKEN = TOKEN.get('token') or TOKEN.get('accessToken')
ORIGIN = 'http://127.0.0.1:3001/graphql'

DOCS = {
    'destroy-person-noargs': 'mutation{ destroyPerson }',
    'update-person-noargs': 'mutation{ updateOnePerson { id } }',
    'update-person-empty-data': 'mutation{ updateOnePerson(data:{}){ id } }',
    'create-person-noargs': 'mutation{ createOnePerson { id } }',
    'create-person-empty-input': 'mutation{ createOnePerson(input:{}){ id } }',
    'person-one': 'query{ person(id:"00000000-0000-0000-0000-000000000000"){ id } }',
    'search-root': 'query{ search { id } }',
    'type-introspection': 'query{ __type(name:"Query"){ name } }',
    'schema-introspection': 'query{ __schema { mutationType { name } } }',
    'record-and-extra': 'query{ people { totalCount } currentWorkspace { id } }',
    'record-and-unknown': 'query{ people { totalCount } zzzUnknown { id } }',
    'typename-in-alias': 'query{ t: __typename }',
    'alias-record': 'query{ p: people { totalCount } }',
}


def send(verb, query):
    body = json.dumps({'query': query}).encode()
    req = urllib.request.Request(ORIGIN, data=body, method=verb)
    req.add_header('Content-Type', 'application/json')
    req.add_header('Authorization', 'Bearer ' + TOKEN)
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            return resp.status, resp.headers, resp.read().decode('utf-8', 'replace')
    except urllib.error.HTTPError as err:
        return err.code, err.headers, err.read().decode('utf-8', 'replace')


out = {'capturedAt': int(datetime.now(timezone.utc).timestamp()), 'legs': {}}
for name, query in DOCS.items():
    row = {}
    for verb in ('POST', 'PUT'):
        status, headers, raw = send(verb, query)
        writer = 'engine' if headers.get('content-type') == 'application/json' else 'framework'
        try:
            doc = json.loads(raw)
            msg = (doc.get('errors') or [{}])[0].get('message') or json.dumps(doc)[:80]
        except Exception:
            msg = raw[:80]
        row[verb] = {'http': status, 'bytes': len(raw.encode()), 'writer': writer,
                     'allow': headers.get('allow'), 'message': msg}
        print(f'{name:24}{verb:6} {status} {len(raw):4}b {writer:9} '
              f'allow={headers.get("allow")} {msg[:78]}')
    out['legs'][name] = {'query': query, 'verbs': row}
json.dump(out, open('ci-claim-probe.json', 'w'), indent=1)
