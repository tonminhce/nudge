#!/usr/bin/env python3
"""Icon comparison: the POPULATION of icons each side renders, and the icon-for-icon verdict.

Pairing must be by the icon AND ITS SLOT, not by geometry alone. The same glyph is used in
several places on a page, and two DIFFERENT components can share a geometry (the building icon is
both the "Company" column header and the "Companies" nav item), so a geometry-only pair compares
the reference's table-column icon with the port's nav-item icon and reports a colour difference
that is a placement difference. The pair key is therefore (owner's accessible text, the icon's
path geometry, the rendered size), and the owner's text is what names the slot.

Population is the point: the clause names "the icon set with its COLOUR and its BEHAVIOURAL
STATE", so this reports the reference's icons, the port's icons, the pairs compared, and the
equal/different split - and names each differing icon with the port side and the reference's
computed values.
"""
import json
import sys
from collections import Counter, defaultdict

CAPS = 'rust/parity/motion-parity/icons/2026-12-06/'
ref = json.load(open(CAPS + 'ref.json'))
port = json.load(open(CAPS + 'port.json'))

surface = sys.argv[1] if len(sys.argv) > 1 else '/objects/people'


def geometry(icon):
    return '|'.join(p.get('d') or '' for p in icon.get('paths') or [])


def slot(icon):
    """The icon's slot: the owning component's text, the geometry and the rendered size."""
    owner = (icon.get('ownerText') or '').strip()
    return (owner, geometry(icon), icon.get('rect', {}).get('w'), icon.get('rect', {}).get('h'))


def paint(icon):
    return (icon.get('fill'), icon.get('stroke'), icon.get('color'))


def rows_of(data):
    entry = (data['surfaces'].get(surface) or {})
    return entry.get('rows') or [] if isinstance(entry, dict) else entry or []


ref_icons = rows_of(ref)
port_icons = rows_of(port)

ref_by = defaultdict(list)
port_by = defaultdict(list)
for icon in ref_icons:
    ref_by[slot(icon)].append(icon)
for icon in port_icons:
    port_by[slot(icon)].append(icon)

compared = sorted(set(ref_by) & set(port_by))
ref_only = sorted(set(ref_by) - set(port_by))
port_only = sorted(set(port_by) - set(ref_by))

print('surface=%s' % surface)
print('  icons the reference renders : %d (%d distinct slots)' % (len(ref_icons), len(ref_by)))
print('  icons the port renders      : %d (%d distinct slots)' % (len(port_icons), len(port_by)))
print('  compared icon-for-icon      : %d' % len(compared))
print('  reference-only slots        : %d' % len(ref_only))
print('  port-only slots             : %d' % len(port_only))

equal = []
different = []
for key in compared:
    r, p = ref_by[key][0], port_by[key][0]
    if paint(r) == paint(p):
        equal.append((r, p))
    else:
        different.append((r, p))

print('  equal (geometry + paint)    : %d' % len(equal))
print('  different                   : %d' % len(different))
print()
for r, p in different:
    print('  DIFF slot text=%r size=%s' % (r.get('ownerText'), r.get('rect', {}).get('w')))
    print('       ref  stroke=%-30s color=%-30s fill=%s' % (r.get('stroke'), r.get('color'), r.get('fill')))
    print('       port stroke=%-30s color=%-30s fill=%s' % (p.get('stroke'), p.get('color'), p.get('fill')))
    print('       ref  owner=%s/%s' % (r.get('ownerTag'), (r.get('ownerCls') or '')[:30]))
    print('       port owner=%s/%s' % (p.get('ownerTag'), (p.get('ownerCls') or '')[:30]))

print()
print('  reference-only slots (the port renders no icon in this slot):')
for key in ref_only:
    i = ref_by[key][0]
    print('    text=%-22r size=%-4s stroke=%-30s owner=%s/%s'
          % (i.get('ownerText'), i.get('rect', {}).get('w'), i.get('stroke'),
             i.get('ownerTag'), (i.get('ownerCls') or '')[:26]))
print('  port-only slots (the reference renders no icon in this slot):')
for key in port_only:
    i = port_by[key][0]
    print('    text=%-22r size=%-4s stroke=%-30s owner=%s/%s'
          % (i.get('ownerText'), i.get('rect', {}).get('w'), i.get('stroke'),
             i.get('ownerTag'), (i.get('ownerCls') or '')[:26]))

# The behavioural state: the same slot's paint under hover and under focus.
print()
print('  BEHAVIOURAL STATE (paint under hover / focus):')
for side, data in (('reference', ref), ('port', port)):
    entry = data['surfaces'].get(surface) or {}
    states = (entry.get('states') or {}) if isinstance(entry, dict) else {}
    base = {slot(i): paint(i) for i in rows_of(data)}
    for phase in ('hover', 'focus'):
        rows = states.get(phase) or []
        if not rows:
            print('    %-10s %-6s (not captured)' % (side, phase))
            continue
        changed = 0
        for icon in rows:
            key = slot(icon)
            if key in base and paint(icon) != base[key]:
                changed += 1
        print('    %-10s %-6s icons=%-3d whose paint CHANGED=%d'
              % (side, phase, len(rows), changed))
