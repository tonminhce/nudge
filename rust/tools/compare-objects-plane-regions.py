#!/usr/bin/env python3
"""Report pixel mismatch ratios per region for same-size objects-plane captures."""

import argparse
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

DESKTOP_REGIONS = [
    ("band-app-bar", 0, 0, 1440, 48),
    ("band-toolbar", 0, 48, 1440, 88),
    ("band-grid-head", 0, 88, 1440, 121),
    ("band-row-1", 0, 121, 1440, 154),
    ("band-add-new", 0, 154, 1440, 186),
    ("band-aggregates", 0, 186, 1440, 218),
    ("band-body", 0, 218, 1440, 700),
    ("col-left-chrome", 0, 88, 220, 218),
    ("col-drag-checkbox", 220, 88, 261, 218),
    ("col-name", 261, 88, 471, 218),
    ("col-emails", 471, 88, 621, 218),
    ("col-created-by", 621, 88, 771, 218),
    ("col-company", 771, 88, 921, 218),
    ("col-phones", 921, 88, 1071, 218),
    ("col-creation-date", 1071, 88, 1221, 218),
    ("col-job-title", 1221, 88, 1371, 218),
    ("col-right-edge", 1371, 88, 1440, 218),
]


def main() -> int:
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
        region
        for region in DESKTOP_REGIONS
        if region[4] <= ref_height and region[3] <= ref_width
    ]
    totals = {name: 0 for name, _, _, _, _ in regions}
    sizes = {name: (x2 - x1) * (y2 - y1) for name, x1, y1, x2, y2 in regions}
    columns = [region for region in regions if region[0].startswith("col-")]
    column_at_x = [None] * ref_width
    for name, x1, _, x2, _ in columns:
        for x in range(min(x1, ref_width), min(x2, ref_width)):
            column_at_x[x] = name
    overall = 0

    for y in range(ref_height):
        active_bands = [
            name
            for name, _, y1, _, y2 in regions
            if name.startswith("band-") and y1 <= y < y2
        ]
        band_columns = (
            [name for name, _, y1, _, y2 in regions if name.startswith("col-") and y1 <= y < y2]
            if active_bands
            else []
        )
        row_start = y * ref_width
        for x in range(ref_width):
            base = (row_start + x) * channels
            red = ref_pixels[base]
            green = ref_pixels[base + 1]
            blue = ref_pixels[base + 2]
            different = (
                abs(red - nudge_pixels[base]) > args.tolerance
                or abs(green - nudge_pixels[base + 1]) > args.tolerance
                or abs(blue - nudge_pixels[base + 2]) > args.tolerance
            )
            if not different:
                continue
            overall += 1
            for name in active_bands:
                totals[name] += 1
            column = column_at_x[x]
            if column and column in band_columns:
                totals[column] += 1

    report = {
        "size": [ref_width, ref_height],
        "tolerance": args.tolerance,
        "overallMismatchRatio": round(overall / (ref_width * ref_height), 6),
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
