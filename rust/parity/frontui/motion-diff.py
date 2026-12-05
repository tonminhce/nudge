#!/usr/bin/env python3
"""Two-sided motion-tier differ for the front-ui ledger.

Reads the reference and port artifacts written by tools/capture-motion-tokens.mjs and emits a
`GENERATED motion-parity-diff` table: one row per measured divergence, with the port's own CSS
file:line. A surface whose fingerprint repeats another capture's fingerprint is reported as
NOT_DISTINCT, a surface the port capture never produced is NOT_MEASURED — never as equal.
"""

import glob
import hashlib
import json
import os
import re
import sys

RUST = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CSS_GLOBS = [
    'crates/front-app/assets/*.css',
    'crates/front-ui/theme/generated/*.css',
    'crates/front-ui/assets/*.css',
]
MOTION_PROPS = ('transitionProperty', 'transitionDuration', 'transitionTimingFunction',
                'transitionDelay', 'animationName', 'animationDuration',
                'animationTimingFunction', 'animationIterationCount')
TOKEN_PROPS = ('tokenFast', 'tokenNormal', 'tokenInstant')

# Labels that pair two different components across the sides: on the reference `Probes` is the
# record-detail panel (`div._panel_*`, transition `height, opacity`), on the port it is the drawer
# nav item (`a.drawer-item`, `background, color, gap`). Same text, different element — its property
# rows are reported as `collision`, never as a divergence the port has to fix.
COLLISION_LABELS = ('Probes',)


def element_id(desc):
    """`button#drawer-tab.is-active#Home` -> `Home`. The label is the stable half: the reference
    hangs a header transition on a `div` and the port on the `button` inside it, so a tag-qualified
    id cannot pair them and a real duration difference disappears. The tag difference is reported
    on its own row (`animated_node_tag`) instead of silently un-pairing the two."""
    parts = (desc or '').split('#')
    text = parts[-1].strip() if len(parts) > 1 else ''
    return text or (parts[0].strip() or '?')


def rows_by_element(surface):
    out = {}
    for row in surface.get('rows', []):
        out.setdefault(element_id(row.get('desc')), []).append(row)
    return out


def fingerprint(surface):
    payload = json.dumps(
        sorted((element_id(r.get('desc')),
                tuple(str(r.get(p)) for p in MOTION_PROPS)) for r in surface.get('rows', [])),
        ensure_ascii=False)
    return hashlib.sha256(payload.encode()).hexdigest()[:12]


def css_index():
    """class -> (file, line) of the rule block and of its motion declarations."""
    rules = []
    for pattern in CSS_GLOBS:
        for path in sorted(glob.glob(os.path.join(RUST, pattern))):
            rel = os.path.relpath(path, RUST)
            with open(rel if os.path.isabs(rel) else path, encoding='utf8') as handle:
                line_no = 0
                selector = None
                for raw in handle:
                    line_no += 1
                    line = raw.strip()
                    if line.endswith('{') and '{' in line:
                        selector = line[:-1].strip()
                    if re.search(r'transition|animation|--t-animation-duration', line):
                        classes = set(re.findall(r'\.([A-Za-z0-9_-]+)', selector or ''))
                        for cls in classes:
                            rules.append((cls, rel, line_no, line, selector))
    return rules


def locate(rules, selector_class, measured):
    """Find the declaration in the port that produces the measured value."""
    cls = (selector_class or '').split('.')[0]
    hits = [r for r in rules if r[0] == cls]
    if not hits:
        return 'unlocated'
    digits = re.findall(r'[\d.]+s|[\d.]+|-?\w*(?:ease|linear|steps|cubic)[\w()-]*', measured or '')
    best = None
    for hit in hits:
        overlap = sum(1 for d in digits if d in hit[3])
        if best is None or overlap > best[0]:
            best = (overlap, hit)
    _, hit = best
    _, rel, line_no, _, selector = hit
    return f'{rel}:{line_no} ({selector})' if selector else f'{rel}:{line_no}'


def same_number(a, b):
    try:
        return float(str(a).strip().rstrip('s')) == float(str(b).strip().rstrip('s'))
    except (TypeError, ValueError):
        return False


def label_map(surface):
    """Label-only view: the reference hangs a transition on a div where the port hangs the same
    transition on the button inside it, so the tag-qualified id cannot pair them."""
    out = {}
    for row in surface.get('rows', []):
        desc = row.get('desc') or ''
        label = element_id(desc)
        entry = out.setdefault(label, {'tags': set(), 'cls': None})
        entry['tags'].add(desc.split('#')[0].strip() or '?')
        if entry['cls'] is None:
            entry['cls'] = row.get('selectorClass')
    return out


def compare(ref_surface, port_surface, rules):
    """Pair by (tag, label, transitionProperty) and compare the value multiset, so an icon button
    with no label cannot be matched to the wrong element on the other side."""
    ref_rows = rows_by_element(ref_surface)
    port_rows = rows_by_element(port_surface)
    divergences = []
    cosmetic = []
    ambiguous = []
    for element in sorted(set(ref_rows) & set(port_rows)):
        by_prop_ref = {}
        for row in ref_rows[element]:
            by_prop_ref.setdefault(row.get('transitionProperty'), []).append(row)
        by_prop_port = {}
        for row in port_rows[element]:
            by_prop_port.setdefault(row.get('transitionProperty'), []).append(row)
        if len(ref_rows[element]) > 1 or len(port_rows[element]) > 1:
            ambiguous.append(element)
        for prop, ref_group in by_prop_ref.items():
            port_group = by_prop_port.get(prop)
            if port_group is None:
                divergences.append({
                    'element': element, 'prop': 'transitionProperty', 'kind': 'measured',
                    'reference': prop, 'port': 'absent',
                    'selectorClass': port_rows[element][0].get('selectorClass'),
                    'location': locate(rules, port_rows[element][0].get('selectorClass'), ''),
                })
                continue
            for field in MOTION_PROPS[1:] + TOKEN_PROPS:
                ref_vals = sorted(str(r.get(field)) for r in ref_group)
                port_vals = sorted(str(r.get(field)) for r in port_group)
                if ref_vals == port_vals:
                    continue
                if field in ('tokenFast', 'tokenNormal', 'tokenInstant') and len(ref_vals) == len(port_vals) and all(
                        same_number(a, b) for a, b in zip(ref_vals, port_vals)):
                    cosmetic.append({
                        'element': element, 'prop': field, 'kind': 'cosmetic',
                        'reference': ref_vals[0], 'port': port_vals[0],
                        'selectorClass': port_group[0].get('selectorClass'),
                        'location': locate(rules, port_group[0].get('selectorClass'), field),
                    })
                    continue
                if field in ('transitionDuration', 'animationDuration') and len(ref_vals) == len(port_vals) and all(
                        same_number(a, b) for a, b in zip(ref_vals, port_vals)):
                    continue
                if set(ref_vals) == set(port_vals):
                    divergences.append({
                        'element': f'{element} [{prop}]',
                        'prop': field,
                        'kind': 'measured',
                        'reference': f'{ref_vals[0]} (x{len(ref_group)})',
                        'port': f'{port_vals[0]} (x{len(port_group)})',
                        'selectorClass': port_group[0].get('selectorClass'),
                        'location': locate(rules, port_group[0].get('selectorClass'),
                                          f'{port_vals[0]} {prop}'),
                    })
                    continue
                divergences.append({
                    'element': f'{element} [{prop}]',
                    'prop': field,
                    'kind': 'measured',
                    'reference': ', '.join(ref_vals),
                    'port': ', '.join(port_vals),
                    'selectorClass': port_group[0].get('selectorClass'),
                    'location': locate(rules, port_group[0].get('selectorClass'),
                                       f'{port_vals[0]} {prop}'),
                })
        for prop, port_group in by_prop_port.items():
            if prop in by_prop_ref:
                continue
            divergences.append({
                'element': f'{element} [{prop}]',
                'prop': 'transitionProperty',
                'kind': 'measured',
                'reference': 'absent',
                'port': f'{prop} (x{len(port_group)})',
                'selectorClass': port_group[0].get('selectorClass'),
                'location': locate(rules, port_group[0].get('selectorClass'), prop),
            })
    ref_ids = set(ref_rows)
    port_ids = set(port_rows)
    for d in divergences:
        if any(str(d['element']).startswith(label) for label in COLLISION_LABELS):
            d['kind'] = 'collision'
    shared = len(ref_ids & port_ids)
    ref_only = sorted(ref_ids - port_ids)
    port_only = sorted(port_ids - ref_ids)
    return (divergences, cosmetic, shared, len(ref_rows), len(port_rows), ambiguous,
            ref_only, port_only)


def main():
    ref_path, port_path, out_path = sys.argv[1], sys.argv[2], sys.argv[3]
    ref = json.load(open(ref_path))
    port = json.load(open(port_path))
    rules = css_index()
    surfaces = sorted(set(ref['surfaces']) | set(port['surfaces']))
    ref_fps, port_fps = {}, {}
    for name in ref['surfaces']:
        ref_fps[name] = fingerprint(ref['surfaces'][name])
    for name in port['surfaces']:
        port_fps[name] = fingerprint(port['surfaces'][name])
    fps = {f'#{k}': v for k, v in ref_fps.items()} | {f'@{k}': v for k, v in port_fps.items()}
    ref_dupes, port_dupes = {}, {}
    for name, value in ref_fps.items():
        ref_dupes.setdefault(value, []).append(name)
    for name, value in port_fps.items():
        port_dupes.setdefault(value, []).append(name)
    repeated = ([f'reference:{",".join(v)}' for v in ref_dupes.values() if len(v) > 1]
                + [f'port:{",".join(v)}' for v in port_dupes.values() if len(v) > 1])

    lines = ['<!-- BEGIN GENERATED motion-parity-diff -->',
             '',
             f'Reference capture: `{os.path.basename(ref_path)}` mode={ref.get("mode")} '
             f'origin={ref.get("origin")} at={ref.get("capturedAt")}',
             f'Port capture: `{os.path.basename(port_path)}` mode={port.get("mode")} '
             f'origin={port.get("origin")} at={port.get("capturedAt")}',
             f'Surface fingerprints: {len(fps)} captures, intra-side repeats='
             f'{repeated or "none"} (a zero-difference surface only PASSes when its fingerprint is '
             f'unique among its own side\'s captures)',
             '',
             '| surface | scenario | kind | family | reference | port | port file:line |',
             '| --- | --- | --- | --- | --- | --- | --- |']

    summary = []
    for name in surfaces:
        r_surface, p_surface = ref['surfaces'].get(name), port['surfaces'].get(name)
        if r_surface is None or p_surface is None:
            side = 'reference' if p_surface is None else 'port'
            lines.append(f'| {name} | motion-scan | NOT_MEASURED | motion-surface-missing | '
                         f'{"present" if r_surface else "—"} | {"present" if p_surface else "—"} | '
                         f'unmeasured: only the {side} capture produced this surface |')
            summary.append((name, 'NOT_MEASURED', 0))
            continue
        (divs, cosmetic, shared, ref_n, port_n, ambiguous,
         ref_only, port_only) = compare(r_surface, p_surface, rules)
        ref_labels, port_labels = label_map(r_surface), label_map(p_surface)
        shared_l = set(ref_labels) & set(port_labels)
        ref_only_l = sorted(set(ref_labels) - set(port_labels))
        port_only_l = sorted(set(port_labels) - set(ref_labels))
        tag_mismatch = sorted(l for l in shared_l if ref_labels[l]['tags'] != port_labels[l]['tags'])
        cov = []
        if ref_only_l or port_only_l:
            sample = ('port-only: ' + ', '.join(port_only_l[:4]) if port_only_l
                      else 'reference-only: ' + ', '.join(ref_only_l[:4]))
            if len(port_only_l) > 4 or len(ref_only_l) > 4:
                sample += ', ...'
            cov.append({'element': 'animated-element set (label-paired)',
                        'prop': 'animated_element_set', 'kind': 'measured',
                        'reference': f'{len(shared_l) + len(ref_only_l)} labels, '
                                     f'{len(ref_only_l)} unmatched',
                        'port': f'{len(shared_l) + len(port_only_l)} labels, '
                                f'{len(port_only_l)} unmatched',
                        'location': sample})
        if tag_mismatch:
            first = tag_mismatch[0]
            cov.append({'element': f'{len(tag_mismatch)} animated nodes change tag',
                        'prop': 'animated_node_tag', 'kind': 'measured',
                        'reference': '; '.join(f'{l}: ' + '/'.join(sorted(ref_labels[l]['tags']))
                                               for l in tag_mismatch[:3]),
                        'port': '; '.join(f'{l}: ' + '/'.join(sorted(port_labels[l]['tags']))
                                          for l in tag_mismatch[:3]),
                        'location': locate(rules, port_labels[first]['cls'], first)})
        divs = cov + divs
        for d in divs:
            lines.append(f'| {name} | {d["element"]} | {d["kind"]} | motion-{re.sub("_", "-", d["prop"])} | '
                         f'{d["reference"]} | {d["port"]} | {d["location"]} |')
        if cosmetic:
            sample = ', '.join(sorted({f'{c["prop"]}: {c["reference"]} vs {c["port"]}'
                                       for c in cosmetic}))
            lines.append(f'| {name} | {len(cosmetic)} token reads | cosmetic | motion-token-format | '
                         f'{sample} | same seconds, different literal | '
                         f'{cosmetic[0]["location"]} |')
        if shared == 0:
            lines.append(f'| {name} | motion-scan | NOT_MEASURED | motion-no-shared-elements | '
                         f'{ref_n} rows | {port_n} rows | unmeasured: no element id is shared |')
            summary.append((name, 'NOT_MEASURED', 0))
        elif not divs:
            distinct = (len(ref_dupes[ref_fps[name]]) == 1
                        and len(port_dupes[port_fps[name]]) == 1)
            collisions = [f'reference:{",".join(ref_dupes[ref_fps[name]])}'
                          if not len(ref_dupes[ref_fps[name]]) == 1 else None]
            collisions += [f'port:{",".join(port_dupes[port_fps[name]])}'
                           if not len(port_dupes[port_fps[name]]) == 1 else None]
            collisions = [c for c in collisions if c]
            lines.append(f'| {name} | motion-scan | {"PASS_DISTINCT" if distinct else "NOT_DISTINCT"} | '
                         f'motion-all-props | {shared} shared elements x '
                         f'{len(MOTION_PROPS) + len(TOKEN_PROPS)} props equal | same | '
                         f'ref fingerprint {ref_fps[name]}, port fingerprint {port_fps[name]}, '
                         f'{"unique within each side" if distinct else "; ".join(collisions)} |')
            summary.append((name, 'PASS' if distinct else 'NOT_DISTINCT', 0))
        else:
            summary.append((name, 'DIFF', len(divs)))
    lines += ['', '| surface | verdict | divergences |', '| --- | --- | --- |']
    for name, verdict, count in summary:
        lines.append(f'| {name} | {verdict} | {count} |')
    lines += ['', f'CAPTURE_TOTALS reference_surfaces={len(ref["surfaces"])} '
                  f'port_surfaces={len(port["surfaces"])} shared={len(set(ref["surfaces"]) & set(port["surfaces"]))}',
              '<!-- END GENERATED motion-parity-diff -->']
    with open(out_path, 'w', encoding='utf8') as handle:
        handle.write('\n'.join(lines) + '\n')
    print('\n'.join(lines))


if __name__ == '__main__':
    main()
