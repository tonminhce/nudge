#!/usr/bin/env python3
"""Reference verb probe for the seven roots the port claims on its core plane.

Read-only: every document is a query or a mutation whose field the reference does not declare on
that plane, so nothing can be written.
"""
import json
import sys
import urllib.error
import urllib.request
from datetime import datetime, timezone

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 3001
CREDS = json.load(open('/tmp/ci-ref-token.json'))
TOKEN = CREDS.get('token') or CREDS.get('accessToken')

DOCS = {
    'currentWorkspace': 'query{ currentWorkspace { id } }',
    'recordPermissions': 'query{ recordPermissions { id } }',
    'coreWorkflows': 'query{ coreWorkflows { id } }',
    'answerToolCall': 'mutation{ answerToolCall(toolCallId: "x", answer: "y") }',
    'createFileUpload': 'mutation{ createFileUpload(filename: "x", size: 1, fileFolder: ATTACHMENTS) { mimeType } }',
    'completeFileUpload': 'mutation{ completeFileUpload(fileId: "no-such-file") { id } }',
    'abortFileUpload': 'mutation{ abortFileUpload(fileId: "no-such-file") }',
    'typename-only': 'query{ __typename }',
    'unknown-root': 'query{ zzzUnknownRoot { a } }',
    'record-root': 'query{ people(first: 1) { totalCount } }',
}
VERBS = ['POST', 'PUT', 'PATCH', 'DELETE', 'TRACE']
PLANES = {'core': f'http://127.0.0.1:{PORT}/graphql',
          'metadata': f'http://127.0.0.1:{PORT}/metadata'}


def send(origin, verb, query):
    body = json.dumps({'query': query}).encode()
    req = urllib.request.Request(origin, data=body, method=verb)
    req.add_header('Content-Type', 'application/json')
    req.add_header('Authorization', 'Bearer ' + TOKEN)
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            return resp.status, resp.headers, resp.read().decode('utf-8', 'replace')
    except urllib.error.HTTPError as err:
        return err.code, err.headers, err.read().decode('utf-8', 'replace')


out = {'capturedAt': int(datetime.now(timezone.utc).timestamp()),
       'target': f'http://127.0.0.1:{PORT}', 'legs': {}}
for plane, origin in PLANES.items():
    for name, query in DOCS.items():
        row = {}
        for verb in VERBS:
            status, headers, raw = send(origin, verb, query)
            try:
                doc = json.loads(raw)
                msg = (doc.get('errors') or [{}])[0].get('message') or json.dumps(doc)[:70]
            except Exception:
                msg = raw[:70]
            row[verb] = {'http': status,
                         'bytes': len(raw.encode()),
                         'contentType': headers.get('content-type'),
                         'allow': headers.get('allow'),
                         'contentLength': headers.get('content-length'),
                         'etag': headers.get('etag'),
                         'message': msg}
            print(f'{plane:8}/{name:18}{verb:7} {status} '
                  f'{headers.get("content-type")!r:38} allow={headers.get("allow")} '
                  f'{msg[:64]}')
        out['legs'][plane + '/' + name] = row
json.dump(out, open('ci-extras-verbs.json', 'w'), indent=1)
