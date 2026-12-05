#!/usr/bin/env python3
"""Which transport does the shipped front post the three metadata-plane roots to?

The reference publishes recordPermissions, createFileUpload and completeFileUpload on /metadata only:
measured in ref-three-roots.json (core 116 Query / 418 Mutation roots, `__type` null for every family
type, and the exact `Cannot query field` refusals). Dropping them from the port's core surface moves the
front's call sites too, and those files belong to another lane.

This script is the fold-order gate. For each operation document it finds the send site, resolves the
`RequestOptions` that site uses (one hop through an options-builder function, which is how the upload
flows are written), and reports the bound `Endpoint` as file:line. Test-module lines are excluded because
they assert the builder's field rather than send a request. It exits non-zero while any of the three
still rides Endpoint::Core.
"""
import json
import re
import subprocess
import sys

DOCS = ['recordPermissions', 'createFileUpload', 'completeFileUpload']
CONST_DECL = re.compile(r'const\s+([A-Z0-9_]{6,})\s*:')
FN_HEAD = re.compile(r'^\s*(?:pub(?:\(crate\))?\s+)?(?:async\s+)?fn\s+(\w+)')
ENDPOINT = re.compile(r'Endpoint::(\w+)')

root = subprocess.run(['git', 'rev-parse', '--show-toplevel'],
                      capture_output=True, text=True).stdout.strip()
search = [root + '/rust/crates/front-core/src', root + '/rust/crates/front-app/src']
tip = subprocess.run(['git', 'rev-parse', '--short', 'HEAD'],
                     capture_output=True, text=True).stdout.strip()
paths = subprocess.run(['grep', '-rl', 'Endpoint::'] + search,
                       capture_output=True, text=True).stdout.split()
hits = {}
for path in paths:
    try:
        hits[path] = open(path).read().splitlines()
    except OSError:
        continue


def rel(path):
    return path.replace(root + '/', '')


def test_start(lines):
    for index, text in enumerate(lines):
        if '#[cfg(test)]' in text or re.match(r'^\s*mod tests\b', text):
            return index
    return len(lines)


def functions(lines):
    found = {}
    for index, text in enumerate(lines):
        head = FN_HEAD.match(text)
        if not head:
            continue
        depth = 0
        opened = False
        for cursor in range(index, len(lines)):
            depth += lines[cursor].count('{') - lines[cursor].count('}')
            if '{' in lines[cursor]:
                opened = True
            if opened and depth <= 0:
                found[head.group(1)] = (index + 1, cursor + 1)
                break
    return found


def enclosing(funcs, line_no):
    for name, (start, end) in funcs.items():
        if start <= line_no <= end:
            return name
    return None


def resolve_endpoint(lines, funcs, name, seen=()):
    start, end = funcs[name]
    body = '\n'.join(lines[start - 1:end])
    if ENDPOINT.search(body):
        for offset in range(start, end + 1):
            match = ENDPOINT.search(lines[offset - 1])
            if match:
                return match.group(1), offset
    for callee in re.findall(r'\b(\w*options\w*)\s*\(', body):
        if callee in funcs and callee not in seen:
            nested = resolve_endpoint(lines, funcs, callee, seen + (callee,))
            if nested:
                return nested
    return None


rc = 0
sites = []
print('worktree tip = %s' % tip)
for doc in DOCS:
    print('\n== %s ==' % doc)
    for path, lines in sorted(hits.items()):
        cut = test_start(lines)
        funcs = functions(lines)
        for decl_index, text in enumerate(lines[:cut]):
            decl = CONST_DECL.search(text)
            if not decl or doc not in text:
                continue
            const = decl.group(1)
            print('  document  %s:%d  (%s)' % (rel(path), decl_index + 1, const))
            for index in range(cut):
                line_no = index + 1
                if const not in lines[index] or line_no == decl_index + 1:
                    continue
                owner = enclosing(funcs, line_no)
                resolved = resolve_endpoint(lines, funcs, owner) if owner else None
                if resolved is None:
                    print('  send      %s:%d in fn %s -> Endpoint unresolved' % (
                        rel(path), line_no, owner))
                    continue
                endpoint, bound_line = resolved
                record = {'file': rel(path), 'document': const, 'sendLine': line_no,
                          'fn': owner, 'endpoint': endpoint, 'boundLine': bound_line}
                sites.append(record)
                note = '   <-- still core-bound' if endpoint == 'Core' else ''
                print('  send      %s:%d in fn %s -> Endpoint::%s at %s:%d%s' % (
                    rel(path), line_no, owner, endpoint, rel(path), bound_line, note))
                if endpoint == 'Core':
                    rc = 1

core_sites = [s for s in sites if s['endpoint'] == 'Core']
print('\n%s' % json.dumps({'tip': tip, 'sendSites': len(sites),
                           'coreBound': len(core_sites),
                           'coreBoundSites': ['%s:%d' % (s['file'], s['boundLine'])
                                              for s in core_sites]}))
print('\n%s' % ('FOLD ORDER REQUIRED: repoint the sites above to the /metadata carrier before or with '
                'the core drop, otherwise the upload and record-merge flows answer a validation refusal.'
                if rc else
                'OK: no measured front send site still posts these roots to Endpoint::Core.'))
sys.exit(rc)
