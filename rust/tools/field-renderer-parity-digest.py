#!/usr/bin/env python3
"""Digest one side's captures: cell text per field, editor control shape, panel field rows."""
import json
import sys

side = sys.argv[1] if len(sys.argv) > 1 else "ref"
route = sys.argv[2] if len(sys.argv) > 2 else "people"
base = f"/tmp/fr/cap/{side}/{route}"


def load(p):
    try:
        return json.load(open(p))
    except FileNotFoundError:
        return None
    except Exception as e:  # noqa: BLE001
        return {"__unreadable": str(e)}


grid_doc = load(f"{base}/grid.json") or {}
grid = grid_doc.get("grid") or {}
print(f"== {side}/{route} measuredAt={grid_doc.get('measuredAt')} origin={grid_doc.get('origin')}")
print(f" rootSel={grid.get('rootSel')} headerSel={grid.get('headerSel')} cellSel={grid.get('cellSel')} rowSel={grid.get('rowSel')}")
print(f" headerCount={grid.get('headerCount')} rowCount={grid.get('rowCount')}")
for h in grid.get("headers") or []:
    print(f"  H {h.get('fieldKey')!r} text={h.get('text')!r} attrs={json.dumps(h.get('attrs') or {})[:110]}")
for r in (grid.get("rows") or [])[:2]:
    cells = r.get("cells") if isinstance(r, dict) else r
    cells = cells or []
    print(f" ROW cells={len(cells)}")
    for c in cells:
        st = c.get("style") or {}
        print(
            f"   [{c.get('fieldKey') or c.get('header')}] text={c.get('text')!r} empty={c.get('isEmpty')}"
            f" trunc={c.get('truncated')} fs={st.get('font-size')} ta={st.get('text-align')}"
            f" ws={st.get('white-space')} tov={st.get('text-overflow')}"
        )

edit_doc = load(f"{base}/edit/cells.json") or {}
edits = edit_doc.get("edits") or []
print(f"\n== editors ({len(edits)}) settled={edit_doc.get('settled')} aligned={edit_doc.get('gridAligned')}")
for e in edits:
    after = e.get("afterClick") or {}
    host = after.get("editorHost") or {}
    ctrls = host.get("controls") or []
    chain = [(n.get("tag"), (json.dumps(n.get("attrs") or {}))[:34]) for n in (after.get("activeChain") or [])][:4]
    kinds = [f"{c.get('tag')}:{c.get('type') or c.get('role') or ''}" for c in ctrls][:8]
    print(
        f" col={e.get('header')!r} type={e.get('type')} via={e.get('openedVia')} activeTag={after.get('activeTag')}"
        f" popovers={after.get('popoverCount')} cellCtrls={after.get('cellControlCount')} hostCtrls={len(ctrls)} {kinds}"
    )
    print(f"   before={str((e.get('before') or {}).get('text'))[:40]!r} after={str(after.get('cellText'))[:40]!r} chain={chain}")

panel_doc = load(f"{base}/panel.json") or {}
panel = panel_doc.get("panel") or {}
print(f"\n== panel via={panel_doc.get('panelVia')} rowId={panel.get('rowId')} hint={str((panel_doc.get('rowProbe') or {}).get('hint'))[:24]!r}")
for a in panel_doc.get("attempts") or []:
    print(f"   attempt {a}")
print(f" docControls={panel.get('documentControls')} hostCount={panel.get('hostCount')} fieldRows={panel.get('fieldRowCount')}")
for h in panel.get("hostCandidates") or []:
    print(f"   host {h}")
chosen = panel.get("chosen") or {}
print(f" chosen attrs={json.dumps(chosen.get('attrs') or {}, ensure_ascii=False)[:160]}")
print(f" chosen textLen={len(chosen.get('text') or '')} htmlLen={len(chosen.get('html') or '')}")
for f in (panel.get("fieldRows") or [])[:20]:
    ctl = f.get("control") or {}
    print(f"   FIELD label={str(f.get('label'))[:28]!r} ctl={ctl.get('tag')}:{ctl.get('type') or ctl.get('role')} ph={str(ctl.get('placeholder'))[:20]!r} val={str(ctl.get('value') or ctl.get('text'))[:24]!r}")

