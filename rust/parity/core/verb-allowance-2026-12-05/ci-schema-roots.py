#!/usr/bin/env python3
"""Does the reference's core /graphql __schema list the roots its handler actually serves?

The engine route answers __schema on core, so the introspection denominator may be the engine schema
rather than the framework schema the same URL serves for real documents.
"""
import json
import urllib.request

TOKEN = json.load(open('/tmp/ci-ref-token.json'))
TOKEN = TOKEN.get('token') or TOKEN.get('accessToken')


def gql(query, origin='http://127.0.0.1:3001/graphql'):
    body = json.dumps({'query': query}).encode()
    req = urllib.request.Request(origin, data=body, method='POST')
    req.add_header('Content-Type', 'application/json')
    req.add_header('Authorization', 'Bearer ' + TOKEN)
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read().decode())


OUT = {}
for plane, origin in (('core', 'http://127.0.0.1:3001/graphql'),
                      ('metadata', 'http://127.0.0.1:3001/metadata')):
    for kind in ('Query', 'Mutation'):
        doc = gql('{ __schema { %sType { fields(includeDeprecated: true) { name } } } }' % kind.lower(),
                  origin)
        type_key = kind[0].lower() + kind[1:] + 'Type'
        names = [f['name'] for f in (doc.get('data') or {}).get('__schema', {})
                 .get(type_key, {}).get('fields', [])] if 'errors' not in doc else []
        OUT['%s/%s' % (plane, kind)] = {'count': len(names), 'names': names,
                                        'errors': [e.get('message') for e in doc.get('errors') or []][:2]}
        probe = ['search', 'coreWorkflows', 'answerToolCall', 'currentWorkspace', 'recordPermissions',
                 'people', 'companies', 'person', 'destroyPerson', 'createFileUpload',
                 'completeFileUpload', 'abortFileUpload', 'objects']
        print('%-9s %-9s __schema lists %4d fields; errors=%s; in-list: %s' % (
            plane, kind, len(names), OUT['%s/%s' % (plane, kind)]['errors'],
            ', '.join('%s=%s' % (n, 'yes' if n in names else 'no') for n in probe)))
json.dump(OUT, open('ci-schema-roots.json', 'w'), indent=1)
