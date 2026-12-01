#!/usr/bin/env python3
"""Report pixel mismatch ratios for the drawer column bands of the objects plane."""

import importlib.util
import json
import os

_MODULE_SPEC = importlib.util.spec_from_file_location(
    "compare_objects_plane_pixels",
    os.path.join(os.path.dirname(__file__), "compare-objects-plane-pixels.py"),
)
_pixels_module = importlib.util.module_from_spec(_MODULE_SPEC)
assert _MODULE_SPEC and _MODULE_SPEC.loader
_MODULE_SPEC.loader.exec_module(_pixels_module)

DRAWER_WIDTH = 220
DESKTOP_REGIONS = [
    ("drawer-all", 0, 0, DRAWER_WIDTH, 700),
    ("drawer-header-band", 0, 0, DRAWER_WIDTH, 48),
    ("drawer-tab-strip", 0, 48, DRAWER_WIDTH, 88),
    ("drawer-content-gap", 0, 88, DRAWER_WIDTH, 96),
    ("drawer-section-1", 0, 96, DRAWER_WIDTH, 124),
    ("drawer-row-1", 0, 124, DRAWER_WIDTH, 154),
    ("drawer-section-2", 0, 154, DRAWER_WIDTH, 198),
    ("drawer-rows-rest", 0, 198, DRAWER_WIDTH, 700),
    ("drawer-edge", 212, 0, DRAWER_WIDTH, 700),
]


def _band_contains(regions, name, y):
    return any(item[0] == name and item[2] <= y < item[4] for item in regions)


def main() -> int:
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("reference")
    parser.add_argument("nudge")
    parser.add_argument("--tolerance", type=int, default=8)
    parser.add_argument("--json-out")
    args = parser.parse_args()

    ref_width, ref_height, ref_pixels = _pixels_module.read_png(args.reference)
    nudge_width, nudge_height, nudge_pixels = _pixels_module.read_png(args.nudge)
    if (ref_width, ref_height) != (nudge_width, nudge_height):
        raise SystemExit(
            f"size mismatch: reference {ref_width}x{ref_height} vs nudge {nudge_width}x{nudge_height}"
        )

    channels = 4 if len(ref_pixels) == ref_width * ref_height * 4 else 3
    regions = [
        region for region in DESKTOP_REGIONS if region[4] <= ref_height and region[3] <= ref_width
    ]
    banded = [name for name, _, _, _, _ in regions if name != "drawer-edge"]
    totals = {name: 0 for name, _, _, _, _ in regions}
    sizes = {name: (x2 - x1) * (y2 - y1) for name, x1, y1, x2, y2 in regions}
    overall = 0
    column = 0

    for y in range(ref_height):
        active = [name for name in banded if _band_contains(regions, name, y)]
        row_start = y * ref_width
        for x in range(ref_width):
            base = (row_start + x) * channels
            different = (
                abs(ref_pixels[base] - nudge_pixels[base]) > args.tolerance
                or abs(ref_pixels[base + 1] - nudge_pixels[base + 1]) > args.tolerance
                or abs(ref_pixels[base + 2] - nudge_pixels[base + 2]) > args.tolerance
            )
            if not different:
                continue
            overall += 1
            if x >= DRAWER_WIDTH:
                continue
            column += 1
            for name in active:
                totals[name] += 1
            if x >= 212:
                totals["drawer-edge"] += 1

    report = {
        "size": [ref_width, ref_height],
        "tolerance": args.tolerance,
        "drawerColumnMismatch": column,
        "drawerColumnPixels": DRAWER_WIDTH * ref_height,
        "drawerColumnRatio": round(column / (DRAWER_WIDTH * ref_height), 6),
        "outsideDrawerMismatch": overall - column,
        "outsideDrawerRatio": round((overall - column) / ((ref_width - DRAWER_WIDTH) * ref_height), 6),
        "frameMismatch": overall,
        "framePixels": ref_width * ref_height,
        "frameRatio": round(overall / (ref_width * ref_height), 6),
        "regions": [
            {
                "name": name,
                "rect": [x1, y1, x2, y2],
                "mismatchedPixels": totals[name],
                "regionPixels": sizes[name],
                "mismatchRatio": round(totals[name] / sizes[name], 6),
            }
            for name, x1, y1, x2, y2 in regions
        ],
    }
    text = json.dumps(report, indent=2)
    print(text)
    if args.json_out:
        with open(args.json_out, "w") as handle:
            handle.write(text + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
