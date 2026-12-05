#!/usr/bin/env python3
"""Which reference core roots are executable but absent from core __schema?

Field-existence is asked two ways: by name inside a live document (the validating schema) and by
__schema enumeration (the introspection schema the differ builds its denominator from). Payloads are
selections or invalid-by-construction arguments so no leg can write a row.
"""
import json
import re
import urllib.error
import urllib.request

REF = json.load(open('/tmp/ci-ref-token.json'))
HOST = json.load(open('/tmp/nudge-ref-creds.json'))['origin'].split('//', 1)[1]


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
            return err.code, {'_raw': raw[:160]}


NAMES = ['search', 'currentUser', 'currentWorkspace', 'recordPermissions', 'createFileUpload',
         'completeFileUpload', 'abortFileUpload', 'coreWorkflows', 'answerToolCall', 'objects',
         'workflows', 'dashboards', 'people', 'person', 'workflowRuns', 'getToolIndex',
         'gettingStartedWorkflowPreviews', 'uploadAppTarball', 'restoreWorkspaceMember',
         'createWorkspaceMember']
status, body = ask('/graphql', '{ __schema { queryType { fields { name } } } }')
core_q = {f['name'] for f in (((body.get('data') or {}).get('__schema') or {}).get('queryType') or {}).get('fields') or []}
rows = []
print('reference core __schema queryType fields: %d' % len(core_q))
for name in NAMES:
    _, probe = ask('/graphql', '{ %s }' % name)
    msg = ((probe.get('errors') or [{}])[0].get('message') or '')
    absent = bool(re.match(r'Cannot query field "%s" on type "Query"' % re.escape(name), msg))
    ghost = (not absent) and (name not in core_q)
    rows.append({'root': name, 'in_schema': name in core_q, 'executable': not absent,
                 'ghost': ghost, 'firstError': msg[:130]})
    print('%-32s introspectable=%-5s accepted_by_validator=%-5s %s' % (
        name, name in core_q, not absent, '' if not absent else '(absent both ways)' if name not in core_q else ''))
_, mut = ask('/graphql', '{ __schema { mutationType { fields { name } } } }')
core_m = {f['name'] for f in (((mut.get('data') or {}).get('__schema') or {}).get('mutationType') or {}).get('fields') or []}
for name in ['createFileUpload', 'completeFileUpload', 'abortFileUpload', 'answerToolCall', 'coreWorkflows']:
    _, probe = ask('/graphql', 'mutation { %s }' % name)
    msg = ((probe.get('errors') or [{}])[0].get('message') or '')
    absent = bool(re.match(r'Cannot query field "%s" on type "Mutation"' % re.escape(name), msg))
    rows.append({'root': 'mutation:' + name, 'in_schema': name in core_m, 'executable': not absent,
                 'ghost': (not absent) and name not in core_m, 'firstError': msg[:130]})
    print('%-32s introspectable=%-5s accepted_by_validator=%-5s' % ('mutation:' + name, name in core_m, not absent))
json.dump({'coreQueryCount': len(core_q), 'legs': rows}, open('ci-ghost-roots.json', 'w'), indent=1)
