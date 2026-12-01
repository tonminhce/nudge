#!/usr/bin/env python3
"""Split an objects-plane pixel diff into measured bands and columns."""

import argparse
import importlib.util
import json
from pathlib import Path


def load_pixels():
    spec = importlib.util.spec_from_file_location(
        "compare_objects_plane_pixels",
        Path(__file__).resolve().parent / "compare-objects-plane-pixels.py",
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BANDS = [
    ("header-band", 0, 52),
    ("view-toolbar-band", 52, 95),
    ("grid-head-row", 95, 129),
    ("data-row", 129, 164),
    ("add-new-row", 164, 199),
    ("grid-body-empty", 199, 289),
    ("mobile-nav-pill", 289, 344),
    ("bottom-strip", 344, 356),
]

COLUMNS = [
    ("left-rail", 0, 96),
    ("content", 96, 741),
    ("right-edge", 741, 756),
]


def band_of(y: int) -> str:
    for name, low, high in BANDS:
        if low <= y < high:
            return name
    return "outside"


def column_of(x: int) -> str:
    for name, low, high in COLUMNS:
        if low <= x < high:
            return name
    return "outside"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference")
    parser.add_argument("nudge")
    parser.add_argument("--tolerance", type=int, default=8)
    parser.add_argument("--top", type=int, default=18)
    args = parser.parse_args()

    pixels = load_pixels()
    ref_w, ref_h, ref = pixels.read_png(args.reference)
    nud_w, nud_h, nud = pixels.read_png(args.nudge)
    if (ref_w, ref_h) != (nud_w, nud_h):
        print(
            json.dumps(
                {
                    "error": "size mismatch",
                    "reference": [ref_w, ref_h],
                    "nudge": [nud_w, nud_h],
                }
            )
        )
        return 1

    ref_channels = 4 if len(ref) == ref_w * ref_h * 4 else 3
    nud_channels = 4 if len(nud) == nud_w * nud_h * 4 else 3
    bands = {name: 0 for name, _, _ in BANDS}
    columns = {name: 0 for name, _, _ in COLUMNS}
    regions: dict[str, int] = {}
    total = 0

    for y in range(ref_h):
        ref_row = y * ref_w * ref_channels
        nud_row = y * nud_w * nud_channels
        row_band = band_of(y)
        for x in range(ref_w):
            a = ref_row + x * ref_channels
            b = nud_row + x * nud_channels
            if (
                abs(ref[a] - nud[b]) > args.tolerance
                or abs(ref[a + 1] - nud[b + 1]) > args.tolerance
                or abs(ref[a + 2] - nud[b + 2]) > args.tolerance
            ):
                total += 1
                bands[row_band] = bands.get(row_band, 0) + 1
                column = column_of(x)
                columns[column] = columns.get(column, 0) + 1
                region = f"{row_band}/{column}"
                regions[region] = regions.get(region, 0) + 1

    def share(count: int) -> float:
        return round(count / total, 4) if total else 0.0

    report = {
        "size": [ref_w, ref_h],
        "tolerance": args.tolerance,
        "differentPixels": total,
        "differentRatio": round(total / (ref_w * ref_h), 6),
        "bands": {
            name: {"pixels": count, "share": share(count)}
            for name, count in sorted(bands.items(), key=lambda kv: -kv[1])
        },
        "columns": {
            name: {"pixels": count, "share": share(count)}
            for name, count in sorted(columns.items(), key=lambda kv: -kv[1])
        },
        "regions": dict(sorted(regions.items(), key=lambda kv: -kv[1])[: args.top]),
    }
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
