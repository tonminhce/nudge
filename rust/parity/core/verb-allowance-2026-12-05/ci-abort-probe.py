#!/usr/bin/env python3
"""Live reference probe for the abort/create file-upload roots on both planes."""
import json
import sys
import urllib.error
import urllib.request
from datetime import datetime, timezone

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 3001
CREDS = json.load(open('/tmp/ci-ref-token.json'))
TOKEN = CREDS.get('token') or CREDS.get('accessToken')

ORIGINS = {'core': f'http://127.0.0.1:{PORT}/graphql',
           'metadata': f'http://127.0.0.1:{PORT}/metadata'}

LEGS = {
    'abortFileUpload': 'mutation { abortFileUpload(fileId: "no-such-id") }',
    'abortFileUpload-argless': 'mutation { abortFileUpload }',
    'createFileUpload': 'mutation { createFileUpload(filename: "x", size: 1, fileFolder: ATTACHMENTS) }',
    'completeFileUpload': 'mutation { completeFileUpload(fileId: "no-such-id") }',
    'deleteFileUpload': 'mutation { deleteFileUpload(fileId: "no-such-id") }',
    'uploadFile': 'mutation { uploadFile }',
    'fileUploadRoot': 'query { fileUploads { __typename } }',
    'abortFileUpload-select': 'mutation { abortFileUpload(fileId: "x") { __typename } }',
}


def post(origin, query, token):
    body = json.dumps({'query': query}).encode()
    req = urllib.request.Request(origin, data=body, method='POST')
    req.add_header('Content-Type', 'application/json')
    if token:
        req.add_header('Authorization', 'Bearer ' + token)
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            return resp.status, resp.read().decode('utf-8', 'replace')
    except urllib.error.HTTPError as err:
        return err.code, err.read().decode('utf-8', 'replace')


def digest(raw):
    try:
        doc = json.loads(raw)
    except Exception:
        return {'shape': 'non-json', 'head': raw[:90]}
    errs = [e.get('message') for e in doc.get('errors') or []]
    return {'shape': 'data' if 'data' in doc else 'errors',
            'topKeys': sorted(doc),
            'dataKeys': sorted((doc.get('data') or {})),
            'messages': errs[:3],
            'codes': [e.get('extensions', {}).get('code')
                      for e in doc.get('errors') or []][:3]}


out = {'capturedAt': int(datetime.now(timezone.utc).timestamp()),
       'target': f'http://127.0.0.1:{PORT}', 'legs': {}}
for plane, origin in ORIGINS.items():
    for name, query in LEGS.items():
        status, raw = post(origin, query, TOKEN)
        info = digest(raw)
        info['http'] = status
        info['bytes'] = len(raw.encode())
        info['query'] = query
        out['legs'][plane + '/' + name] = info
        print(f'{plane}/{name:26} http={status} {info["shape"]:6} '
              f'{str(info.get("messages"))[:96]}')
json.dump(out, open('ci-abort-probe.json', 'w'), indent=1)
