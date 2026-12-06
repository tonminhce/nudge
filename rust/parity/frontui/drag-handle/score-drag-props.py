#!/usr/bin/env python3
"""Score the CC-11 property-vs-attribute census and the CC-13 region breakdown.

Reads two probe-drag-and-focus.mjs artifacts (port + reference) and prints one KEY=value line per
claim so the ledger can cite the log instead of re-deriving numbers from JSON.

  python3 score-drag-props.py --port dragfocus3-port.json --reference dragfocus3-reference.json
"""
import argparse
import json
import re


def routes(artifact):
    return artifact["surfaces"]


def row(label, side, route, pairs):
    print(f"{label}|{side}|{route}|" + " ".join(f"{k}={v}" for k, v in pairs))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", required=True)
    ap.add_argument("--reference", required=True)
    args = ap.parse_args()

    arts = {}
    for side, path in (("port", args.port), ("reference", args.reference)):
        with open(path, encoding="utf-8") as handle:
            arts[side] = json.load(handle)
        print(f"ARTIFACT|{side}|path={path}|capturedAt={arts[side].get('capturedAt')}|origin={arts[side].get('origin')}")

    routes_seen = [r for r in routes(arts["reference"]) if r in routes(arts["port"])]
    print(f"ROUTES_COMPARED={','.join(routes_seen) if routes_seen else 'none'}")
    skipped = sorted(set(routes(arts["port"])) ^ set(routes(arts["reference"])))
    if skipped:
        print(f"ROUTES_ONLY_ON_ONE_SIDE={','.join(skipped)}")

    for route in routes_seen:
        for side in ("port", "reference"):
            s = routes(arts[side])[route]
            t = s.get("dragPropsTally", {})
            c = s.get("counts", {})
            sh = s.get("shape", {})
            row(
                "DRAGPROPS",
                side,
                route,
                [
                    ("propTrue", t.get("propTrue")),
                    ("attrTrue", t.get("attrTrue")),
                    ("attrPresent", t.get("attrPresent")),
                    ("propTrueNoAttr", t.get("propTrueNoAttr")),
                    ("cellDragAttr", t.get("cellDragAttrNodes")),
                    ("cellDragClass", t.get("cellDragClassNodes")),
                    ("roleButton", t.get("roleButtons")),
                    ("roleButtonDrag", t.get("roleButtonsDraggable")),
                    ("roleButtonTabbable", t.get("roleButtonsTabbable")),
                    ("dndHandles", t.get("dndHandles")),
                    ("dndHandlesDraggable", t.get("dndHandlesDraggable")),
                ],
            )
            row(
                "FOCUS",
                side,
                route,
                [
                    ("focusables", c.get("focusables")),
                    ("reach", c.get("focusablesReachable")),
                    ("tabindex", c.get("explicitTabindex")),
                    ("neg", c.get("negativeTabindex")),
                    ("negReach", c.get("negativeTabindexReachable")),
                    ("menu", f"{c.get('menuNodes')}/{c.get('menuNodesReachable')}reach"),
                    ("menuInert", c.get("menuInert")),
                    ("dialogInert", c.get("dialogInert")),
                    ("headerCells", sh.get("headerCells")),
                    ("rows", sh.get("rows")),
                    ("nameAnchors", sh.get("nameAnchors")),
                    ("rowGrips", sh.get("rowGrips")),
                    ("cells", sh.get("cells")),
                ],
            )
            rf = s.get("regionFocus", {}) or {}
            rr = s.get("regionFocusReachable", {}) or {}
            rt = s.get("regionTabindexReachable", {}) or {}
            rd = s.get("regionDrag", {}) or {}
            # Every blocked focusable, classified by the gate that blocks it. `focusBlockedCount` is the
            # residue the tabindex-only gateTally could not account for.
            fg = s.get("focusGateTally", {}) or {}
            print(
                f"REASON|{side}|{route}|focusables={c.get('focusables')}"
                f"|reachable={c.get('focusablesReachable')}|blocked={s.get('focusBlockedCount')}"
                f"|byHiddenInert={sum(v for k, v in fg.items() if k != 'css-invisible')}"
                f"|byCss={fg.get('css-invisible', 0)}"
            )
            for gate in sorted(fg, key=lambda g: -fg[g]):
                print(f"GATE|{side}|{route}|{gate}={fg[gate]}")
            for region in sorted(set(rf) | set(rr) | set(rt) | set(rd)):
                row(
                    "REGION",
                    side,
                    route,
                    [
                        ("name", region),
                        ("focus", rf.get(region, 0)),
                        ("focusReach", rr.get(region, 0)),
                        ("tabindexReach", rt.get(region, 0)),
                        ("dragNodes", rd.get(region, 0)),
                    ],
                )
            titles = sh.get("columnTitles") or []
            print(f"COLUMNS|{side}|{route}|n={len(titles)}|{json.dumps(titles, ensure_ascii=False)}")

        # Two-sided comparison on the same route, same expression.
        p = routes(arts["port"])[route]
        r = routes(arts["reference"])[route]
        pt, rt = p.get("dragPropsTally", {}), r.get("dragPropsTally", {})
        row(
            "DIFF",
            "port-vs-reference",
            route,
            [
                ("propTrue", f"{pt.get('propTrue')}vs{rt.get('propTrue')}"),
                ("attrPresent", f"{pt.get('attrPresent')}vs{rt.get('attrPresent')}"),
                ("cellDragAttr", f"{pt.get('cellDragAttrNodes')}vs{rt.get('cellDragAttrNodes')}"),
                ("cellDragClass", f"{pt.get('cellDragClassNodes')}vs{rt.get('cellDragClassNodes')}"),
                ("roleButton", f"{pt.get('roleButtons')}vs{rt.get('roleButtons')}"),
                ("roleButtonDrag", f"{pt.get('roleButtonsDraggable')}vs{rt.get('roleButtonsDraggable')}"),
                ("dndHandles", f"{pt.get('dndHandles')}vs{rt.get('dndHandles')}"),
                ("rows", f"{p.get('shape', {}).get('rows')}vs{r.get('shape', {}).get('rows')}"),
                ("nameAnchors", f"{p.get('shape', {}).get('nameAnchors')}vs{r.get('shape', {}).get('nameAnchors')}"),
                ("rowGrips", f"{p.get('shape', {}).get('rowGrips')}vs{r.get('shape', {}).get('rowGrips')}"),
                ("reachFocus", f"{p['counts'].get('focusablesReachable')}vs{r['counts'].get('focusablesReachable')}"),
                ("blocked", f"{p.get('focusBlockedCount')}vs{r.get('focusBlockedCount')}"),
                (
                    "byGate",
                    f"{sum(v for k, v in (p.get('focusGateTally') or {}).items() if k != 'css-invisible')}"
                    f"vs{sum(v for k, v in (r.get('focusGateTally') or {}).items() if k != 'css-invisible')}",
                ),
            ],
        )
        rp, rr = p.get("regionFocusReachable", {}) or {}, r.get("regionFocusReachable", {}) or {}
        for region in sorted(set(rp) | set(rr)):
            a, b = rp.get(region, 0), rr.get(region, 0)
            flag = "MATCH" if a == b else "DELTA"
            print(f"REGIONDIFF|{route}|{region}|port={a}|reference={b}|{flag}")

        # Per-column normalisation: the surfaces render different column counts, so a raw gap is not a
        # divergence claim until divided by the shape each page actually rendered.
        for side, s in (("port", p), ("reference", r)):
            sh = s.get("shape", {})
            cols = sh.get("headerCells") or 0
            reach = s.get("counts", {}).get("focusablesReachable") or 0
            print(
                f"NORM|{side}|{route}|cols={cols}|rows={sh.get('rows')}|reach={reach}"
                f"|per_col={(round(reach / cols, 3) if cols else 'n/a')}"
            )

    # Node identity for the draggable affordance, so a row can name WHICH node carries it.
    for side in ("port", "reference"):
        for route in routes_seen:
            for node in routes(arts[side])[route].get("dragProps", [])[:12]:
                cls = re.sub(r"\s+", " ", node.get("cls") or "")[:52]
                print(
                    f"NODE|{side}|{route}|{node.get('tag')}|region={node.get('region')}"
                    f"|prop={node.get('draggableProp')}|attr={node.get('draggableAttr')}"
                    f"|role={node.get('role')}|roledesc={node.get('roledescription')}"
                    f"|tabindex={node.get('tabindex')}|reach={node.get('reachable')}|cls={cls}"
                )


if __name__ == "__main__":
    main()
