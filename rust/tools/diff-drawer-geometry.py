#!/usr/bin/env python3
"""Print an aligned geometry table for captures made by measure-drawer-geometry.mjs."""

import json


KEYS = [
    ("padding", "pad"),
    ("gap", "gap"),
    ("height", "h"),
    ("borderRadius", "radius"),
    ("fontSize", "font"),
    ("fontWeight", "weight"),
]


def rows(path):
    with open(path) as handle:
        report = json.load(handle)
    drawer = report.get("drawer") or {}
    drawer_rect = drawer.get("rect") or {}
    drawer_style = report.get("drawerStyles") or {}
    drawer_props = " ".join(
        f"{name}={drawer_style.get(key)}" for key, name in KEYS if drawer_style.get(key)
    )
    print(
        f"{path}\n  drawer: x={drawer_rect.get('x')} y={drawer_rect.get('y')} "
        f"w={drawer_rect.get('w')} h={drawer_rect.get('h')} padding={drawer_style.get('padding')} "
        f"justify={drawer_style.get('justifyContent')} borderRight={drawer_style.get('borderRight')} "
        f"bg={drawer_style.get('backgroundColor')}"
    )
    print(f"  drawer style props: {drawer_props}")
    out = []
    for row in report.get("navRows") or report.get("clickables") or []:
        rect = row.get("rect") or {}
        style = row.get("style") or {}
        icon = (row.get("icon") or {}).get("rect") or {}
        label = row.get("labelEl") or {}
        props = " ".join(f"{label_}={style.get(key)}" for key, label_ in KEYS if style.get(key))
        out.append(
            {
                "y": rect.get("y"),
                "line": (
                    f"  {str(row.get('cls') or row.get('tag')):<28} "
                    f"{(row.get('text') or row.get('aria') or '')[:22]:<22} "
                    f"x={rect.get('x')} y={rect.get('y')} w={rect.get('w')} h={rect.get('h')} "
                    f"icon=({icon.get('x')},{icon.get('y')},{icon.get('w')}) "
                    f"label=({(label.get('rect') or {}).get('x')},{(label.get('rect') or {}).get('y')}) "
                    f"[{label.get('font')}] {props}"
                ),
            }
        )
    for entry in sorted(out, key=lambda item: (item["y"] is None, item["y"])):
        print(entry["line"])
    return report


def main() -> int:
    import argparse

    parser = argparse.ArgumentParser()
    parser.add_argument("captures", nargs="+")
    args = parser.parse_args()
    for path in args.captures:
        rows(path)
        print()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
