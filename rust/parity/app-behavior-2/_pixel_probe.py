#!/usr/bin/env python3
"""Pixel probe: did the overlay paint anything OUTSIDE its own frame?

The modal capture says the reference root has `overflow: auto` and the port root has
`overflow: visible`, while both DOM subtrees reach ~y=700 from a frame that ends at ~y=383.
Bounding boxes alone cannot tell those two apart: getBoundingClientRect reports layout
position even for clipped children. So this compares the opened screenshot against the
closed screenshot of the same leg and counts changed pixels in a band below the frame.

Pure stdlib (zlib + struct); the PNGs are Chrome's 8-bit RGBA output at dpr 2.

  python3 _pixel_probe.py modal light
"""
import os
import struct
import sys
import zlib

DPR = 2


def decode_png(path):
    data = open(path, 'rb').read()
    if data[:8] != b'\x89PNG\r\n\x1a\n':
        raise SystemExit('%s is not a PNG' % path)
    pos = 8
    idat = []
    w = h = depth = ctype = None
    while pos < len(data):
        ln = struct.unpack('>I', data[pos:pos + 4])[0]
        kind = data[pos + 4:pos + 8]
        chunk = data[pos + 8:pos + 8 + ln]
        if kind == b'IHDR':
            w, h, depth, ctype = struct.unpack('>IIBB', chunk[:10])
        elif kind == b'IDAT':
            idat.append(chunk)
        elif kind == b'IEND':
            break
        pos += 12 + ln
    if depth != 8:
        raise SystemExit('unsupported bit depth %s in %s' % (depth, path))
    chans = {0: 1, 2: 3, 4: 2, 6: 4}.get(ctype)
    if chans is None:
        raise SystemExit('unsupported colour type %s' % ctype)
    raw = zlib.decompress(b''.join(idat))
    stride = w * chans
    out = bytearray(w * h * chans)
    prev = bytearray(stride)
    p = 0
    for y in range(h):
        f = raw[p]
        p += 1
        line = bytearray(raw[p:p + stride])
        p += stride
        if f == 1:
            for i in range(chans, stride):
                line[i] = (line[i] + line[i - chans]) & 255
        elif f == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 255
        elif f == 3:
            for i in range(stride):
                a = line[i - chans] if i >= chans else 0
                line[i] = (line[i] + ((a + prev[i]) >> 1)) & 255
        elif f == 4:
            for i in range(stride):
                a = line[i - chans] if i >= chans else 0
                b = prev[i]
                c = prev[i - chans] if i >= chans else 0
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 255
        elif f != 0:
            raise SystemExit('unknown filter %s' % f)
        out[y * stride:(y + 1) * stride] = line
        prev = line
    return w, h, chans, out


def diff_stats(da, db, wa, ca, band, thresh=24):
    x0, y0, x1, y1 = [int(v * DPR) for v in band]
    x1 = min(x1, wa)
    n = 0
    rows = set()
    cols = set()
    for y in range(y0, y1):
        base = y * wa * ca
        for x in range(x0, x1):
            i = base + x * ca
            if (abs(da[i] - db[i]) > thresh or abs(da[i + 1] - db[i + 1]) > thresh
                    or abs(da[i + 2] - db[i + 2]) > thresh):
                n += 1
                rows.add(y)
                cols.add(x)
    out = {'changed': n, 'band': band, 'area': (band[2] - band[0]) * (band[3] - band[1])}
    if n:
        out['changed_bbox_css_px'] = (min(cols) / DPR, min(rows) / DPR, max(cols) / DPR, max(rows) / DPR)
    return out


def main():
    scenario = sys.argv[1] if len(sys.argv) > 1 else 'modal'
    theme = sys.argv[2] if len(sys.argv) > 2 else 'light'
    here = os.path.dirname(os.path.abspath(__file__))
    d = os.path.join(here, scenario)
    # frame from the opened-step rect in the summary output: ref y=120..376, port y=127..383, x 1232..1432
    bands = {
        'inside-frame': (1234, 130, 1430, 374),
        'below-frame-belt': (1234, 390, 1430, 700),
        'page-control-left-of-frame': (900, 390, 1200, 700),
    }
    for side in ('ref', 'port'):
        op = os.path.join(d, '%s-%s--%s--opened-full.png' % (side, theme, scenario))
        cl = os.path.join(d, '%s-%s--%s--closed-full.png' % (side, theme, scenario))
        if not (os.path.exists(op) and os.path.exists(cl)):
            print('%s: missing frame pair (%s)' % (side, op))
            continue
        wa, ha, ca, da = decode_png(op)
        wb, hb, cb, db = decode_png(cl)
        if (wa, ha, ca) != (wb, hb, cb):
            raise SystemExit('%s frame pair differs in geometry' % side)
        print('== %s / %s / %s   (%dx%d, %d channels)' % (scenario, theme, side, wa, ha, ca))
        for label, band in bands.items():
            st = diff_stats(da, db, wa, ca, band)
            pct = 100.0 * st['changed'] / st['area'] if st['area'] else 0
            extra = ''
            if st.get('changed_bbox_css_px'):
                minx, miny, maxx, maxy = st['changed_bbox_css_px']
                extra = ' changed pixels span x %.0f..%.0f y %.0f..%.0f' % (minx, maxx, miny, maxy)
            print('   %-28s changed=%-7d (%.2f%% of band)%s' % (label, st['changed'], pct, extra))
    return 0


if __name__ == '__main__':
    sys.exit(main())
