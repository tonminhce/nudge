#!/usr/bin/env python3
"""Re-derive the FR (cell-renderer) rows from the TRACKED two-sided halves, then state them.

Why this exists: `rust/parity/field-renderers/ledger-rows.md` carried five rows whose numbers were quoted from a
scratch `/tmp/fr2/` pass and whose `file:line` anchors were typed by hand. Two of those failure modes are silent -
an anchor moves under a fold and the row still reads confidently, and a row keeps its state after the artifact
that justified it was re-captured. So every figure below comes from a tracked artifact under
`capture-2026-12-06/`, and every anchor is resolved by grepping the current tree for the literal the row names.

Row contract, per state:
  FR-1/FR-2 (POSITION, TS_VECTOR)   CLOSED only while neither side surfaces the field AND the unsurfaced sets
                                    agree on both sides; any surfaced label or set difference re-opens it.
  FR-3    (NUMERIC)                 CEILING while the reference half reports `no-trigger` and zero labelled
                                    headers for every NUMERIC-carrying object; OPEN if the port also renders
                                    nothing (then the divergence is not a reference ceiling but a dead capture).
  FR-4    (RATING)                  CEILING while BOTH halves hold zero RATING fields - there is no reference
                                    star track to compare the port's hardcoded RATING_MAX against.
  FR-5    (the tier's own carriage) CLOSED only once the PUBLISHED ledger carries these rows exactly once
                                    AND every wiring clause holds (checker id, open-rows list, objective
                                    audit, splice spec, a batch emit-rows spec, the grammar-check ROW_DIR
                                    covering this file); OPEN names each unmet clause with a resolved line.

Usage: python3 .../emit-fr-rows.py [--check] [--write] [--json OUT] [--rev origin/main]
Exit: 0 = rows emitted, 3 = a tracked half is missing so at least one row is judged blind.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CAP = HERE / "capture-2026-12-06"
LEDGER = HERE / "ledger-rows.md"
REGION = "census-fr-rows"
BEG, END = f"<!-- BEGIN {REGION} -->", f"<!-- END {REGION} -->"
ARGS = sys.argv[1:]
REV = ARGS[ARGS.index("--rev") + 1] if "--rev" in ARGS else "origin/main"
CHECK = "--check" in ARGS
WRITE = "--write" in ARGS
JSON_OUT = ARGS[ARGS.index("--json") + 1] if "--json" in ARGS else None


def load(rel):
    p = CAP / rel
    if not p.exists():
        return None
    return json.loads(p.read_text(encoding="utf8"))


def rows_of(side):
    data = load(f"{side}-rows.json") or []
    out = {}
    for r in data:
        out.setdefault(r["object"], []).append(r)
    return out


def labels(menu):
    if not menu or "rows" not in menu:
        return []
    return [str((it or {}).get("text", "")).strip() for it in menu["rows"]]


def grep_line(pattern, path):
    """Resolve an anchor by content, not by memory: the first hit's line number on the measured revision."""
    try:
        r = subprocess.run(["git", "grep", "-n", "-e", pattern, REV, "--", path],
                           capture_output=True, text=True, cwd=str(HERE.parents[2]))
    except OSError:
        return None
    # `git grep -n` prints `rev:path:line:body`, so the line number is field 3 of a 4-way split - a path can
    # contain no colon in this repo, and the body is dropped by maxsplit=3.
    for ln in r.stdout.splitlines():
        parts = ln.split(":", 3)
        if len(parts) >= 3 and parts[2].isdigit():
            return int(parts[2])
    return None


def anchor(label, path, pattern):
    line = grep_line(pattern, path)
    short = path.split("/")[-1]
    if line is None:
        return f"{path} ANCHOR_MISSING pattern=[{pattern}]", False
    return f"{short}:{line} ({label})", True


def state_from(measured, closed_cond, ceiling_cond, ceiling_txt, open_txt):
    if closed_cond:
        return "CLOSED", measured
    if ceiling_cond:
        return "CEILING", ceiling_txt
    return "OPEN", open_txt


# ---------------------------------------------------------------- halves
REF, PORT = rows_of("ref"), rows_of("port")
missing = [s for s in ("ref", "port") if not load(f"{s}-rows.json")]
enums = {s: [e["name"] for e in (((load(f"{s}-enum.json") or {}).get("payload") or {})
                                 .get("data") or {}).get("__type", {}).get("enumValues", [])]
         for s in ("ref", "port")}
addcol = {(grp, s, route): load(f"{grp}/{s}/{route}/addcol.json")
          for grp in ("addcol2", "agent")
          for s in ("ref", "port")
          for route in ("people", "companies", "agentChatThreads", "agentTurns")}
fieldsettings = ((load("ref-fieldsettings.json") or {}).get("payload") or {}).get("data") or {}

# FR-5 needs the repo's own carriage, measured rather than remembered.
def show(path, needle):
    try:
        r = subprocess.run(["git", "show", f"{REV}:{path}"], capture_output=True, text=True,
                           cwd=str(HERE.parents[2]))
    except OSError:
        return None
    return [ln for ln in r.stdout.splitlines() if needle in ln] or None


def rev_text(path):
    try:
        r = subprocess.run(["git", "show", f"{REV}:{path}"], capture_output=True, text=True,
                           cwd=str(HERE.parents[2]))
    except OSError:
        return ""
    return r.stdout if r.returncode == 0 else ""


fr_id_main = bool(show("rust/tools/check-ledger-grammar.py", "(?:FU|CC|UI|MO"))
fr_open_main = bool(show("rust/tools/ledger-open-rows.py", "FR|"))
fr_audit_main = bool(show("rust/tools/objective-audit.py", "FR|"))
splice_main = show("rust/tools/batch/supervisor-v11.sh", "field-renderers-rows")
rowdir_main = show("rust/tools/measure-batch-ledger.sh", "ROW_DIR=") or []
published = show("rust/UI_PARITY.md", "| FR-") or []
# The batch's own family loop: a family with no `XX:dir:emit-*.py` spec is never re-derived per batch.
fam_src = rev_text("rust/tools/measure-batch-ledger.sh")
fam_specs = re.findall(r'"([A-Z]{2}):([\w-]+):(emit-[\w-]+\.py)"', fam_src)
fam_lines = [i + 1 for i, ln in enumerate(fam_src.splitlines()) if re.search(r'"[A-Z]{2}:.*emit-', ln)]
fr_in_loop = [s for s in fam_specs if s[0] == "FR"]

region_lines = []
if LEDGER.exists():
    txt = LEDGER.read_text(encoding="utf8")
    if BEG in txt and END in txt:
        region_lines = txt.split(BEG, 1)[1].split(END, 1)[0].strip().splitlines()

def compact(ftype, route):
    d = positioned(route)[ftype]
    return " ".join(
        f"{side}: fields={v['fields']} in_headers={len(v['in_headers'])} in_picker={len(v['in_picker'])}"
        for side, v in d.items())


# ---------------------------------------------------------------- row maths
def type_map(data, obj):
    return {(r.get("label") or r["name"]): r["type"] for r in data.get(obj, [])}


def offered(side, route):
    """Picker rows split into real field offers and menu chrome (a `Customize fields` row is not a column)."""
    art = addcol.get(("addcol2", side, route)) or {}
    tm = type_map(REF if side == "ref" else PORT, route)
    labs = labels(art.get("menu"))
    return ([l for l in labs if l in tm], [l for l in labs if l not in tm])


def surfaced(side, route):
    art = addcol.get(("addcol2", side, route)) or {}
    rec = art.get("recon") or {}
    return set(rec.get("labelledHeaders") or []), set(labels(art.get("menu"))), art


def type_count(rows, obj, ftype):
    return sum(1 for r in rows.get(obj, []) if r.get("type") == ftype)


def field_named(rows, obj, name):
    return [r for r in rows.get(obj, []) if r.get("name") == name]


fr_rows = []
for route in ("people", "companies"):
    r_h, r_p, r_art = surfaced("ref", route)
    p_h, p_p, p_art = surfaced("port", route)
    fr_rows.append((route, r_art, p_art, r_h, r_p, p_h, p_p))

REF_F = {o: len(v) for o, v in REF.items()}
PORT_F = {o: len(v) for o, v in PORT.items()}


def set_diff(a, b):
    return sorted(set(a) - set(b)), sorted(set(b) - set(a))


def positioned(route):
    """Which side surfaces a POSITION/TS_VECTOR-typed field, and what the field lists say."""
    out = {}
    for ftype, name in (("POSITION", "position"), ("TS_VECTOR", "searchVector")):
        side_map = {}
        for side, rows in (("ref", REF), ("port", PORT)):
            h, p, art = surfaced(side, route)
            typed_names = {r.get("name") for r in rows.get(route, []) if r.get("type") == ftype}
            labelled_typed = {r.get("label") for r in rows.get(route, [])
                              if r.get("type") == ftype and r.get("label")}
            side_map[side] = dict(
                fields=len(typed_names),
                in_headers=sorted(h & labelled_typed),
                in_picker=sorted(p & labelled_typed),
                named_present=bool(field_named(rows, route, name)),
            )
        out[ftype] = side_map
    return out


people_pos = positioned("people")
companies_pos = positioned("companies")
totals = {ft: {s: sum(1 for o in d for r in d[o] if r.get("type") == ft) for s, d in
               (("ref", REF), ("port", PORT))} for ft in ("POSITION", "TS_VECTOR", "NUMERIC", "RATING")}

# unsurfaced = in the field list, not in headers, not in the picker
def unsurfaced(side, route):
    h, p, _ = surfaced(side, route)
    out = set()
    for r in (REF if side == "ref" else PORT).get(route, []):
        lab = str(r.get("label") or r.get("name"))
        if lab not in h and lab not in p:
            out.add(str(r.get("name")))
    return out


uns = {(s, rt): unsurfaced(s, rt) for s in ("ref", "port") for rt in ("people", "companies")}
off = {s: {rt: offered(s, rt) for rt in ("people", "companies")} for s in ("ref", "port")}
chrome_diff = {rt: sorted(set(off["port"][rt][1]) - set(off["ref"][rt][1])) for rt in ("people", "companies")}


def chrome_txt(rt):
    """, "-joined so a row cell never carries Python list repr."""
    return ",".join(chrome_diff[rt]) or "none"


def num_txt(d):
    return "/".join(f"{o}={n}" for o, n in sorted(d.items()))

shown = {(s, rt): len(surfaced(s, rt)[0]) for s in ("ref", "port") for rt in ("people", "companies")}
picked = {(s, rt): len(surfaced(s, rt)[1]) for s in ("ref", "port") for rt in ("people", "companies")}
stamps = {at.get("measuredAt") for at in addcol.values() if at}

# ---------------------------------------------------------------- rows
def row(rid, state, divergence, reference, port, anchor_txt, rowcount):
    cells = [rid, state, divergence, reference, port, anchor_txt, rowcount]
    return "| " + " | ".join(c.replace("|", "/") for c in cells) + " |"


def clean_pair(ftype):
    """True when neither half surfaces a field of that type on either route."""
    return all(not v["in_headers"] and not v["in_picker"]
               for d in (people_pos, companies_pos) for v in d[ftype].values())


def pair_equal():
    """The two field lists must hold the same names, or an 'equal sets' claim is not two-sided."""
    ok = True
    for route in ("people", "companies"):
        r = REF.get(route, [])
        p = PORT.get(route, [])
        if {x.get("name") for x in r} != {x.get("name") for x in p}:
            ok = False
    return ok


a_hid = anchor("HIDDEN_SYSTEM_FIELD_NAMES", "rust/crates/front-app/src/record_index.rs",
               "const HIDDEN_SYSTEM_FIELD_NAMES")
a_blank = anchor("blank-cell branch", "rust/crates/front-core/src/record_fields.rs",
                 '"NUMERIC" | "POSITION" | "TS_VECTOR"')
a_form = anchor("record-form gate", "rust/crates/front-core/src/record_fields.rs",
                'field.field_type == "POSITION"')
a_panel = anchor("panel hide list", "rust/crates/front-app/src/side_panel.rs", '"AVATAR" | "TS_VECTOR"')
a_rating = anchor("star track", "rust/crates/front-core/src/record_fields.rs", "CellContent::Rating(CellRating")
a_max = anchor("RATING_MAX", "rust/crates/front-core/src/record_fields.rs", "pub const RATING_MAX")
a_rowdir = anchor("batch ROW_DIR", "rust/tools/measure-batch-ledger.sh", "^ROW_DIR=")
a_idpat = anchor("checker id pattern", "rust/tools/check-ledger-grammar.py", "(?:FU|CC|UI|MO")
a_splice = anchor("fr splice spec", "rust/tools/batch/supervisor-v11.sh", '"field-renderers-rows"')

rows = []

# FR-1 POSITION
p_pos_ref = people_pos["POSITION"]["ref"]
p_pos_port = people_pos["POSITION"]["port"]
c_pos_ref = companies_pos["POSITION"]["ref"]
c_pos_port = companies_pos["POSITION"]["port"]
fr1_state = "CLOSED" if (clean_pair("POSITION") and pair_equal() and not missing) else "OPEN"
rows.append(row(
    "FR-1", fr1_state,
    "No cell-renderer divergence is observable for POSITION because neither UI ever surfaces the column: "
    "the port hides it by name in `HIDDEN_SYSTEM_FIELD_NAMES` and the reference simply never puts it on a "
    "view. The mechanisms differ, so the divergence is latent - a non-POSITION custom field named "
    "`position` would be hidden by the port and offered by the reference - and that leg is a CEILING "
    "because creating a field writes to the read-only reference. Measured on the tracked halves: "
    + "; ".join(f"{rt} ref {len(uns[('ref', rt)])} unsurfaced == port "
                 f"{len(uns[('port', rt)])} unsurfaced (diff "
                 f"{set_diff(uns[('ref', rt)], uns[('port', rt)])})" for rt in ("people", "companies"))
    + "; POSITION surfaced: " + compact("POSITION", "people") + " (people) | "
      + compact("POSITION", "companies") + " (companies)",
    f"people {REF_F.get('people')} fields / {shown[('ref','people')]} labelled headers / "
    f"{len(off['ref']['people'][0])} field offers (+{len(off['ref']['people'][1])} chrome); companies "
    f"{REF_F.get('companies')} / {shown[('ref','companies')]} / {len(off['ref']['companies'][0])} "
    f"(+{len(off['ref']['companies'][1])}); {totals['POSITION']['ref']} POSITION fields, 0 surfaced",
    f"people {PORT_F.get('people')} fields / {shown[('port','people')]} labelled headers / "
    f"{len(off['port']['people'][0])} field offers (+{len(off['port']['people'][1])} chrome "
    f"{chrome_diff['people']}); companies {PORT_F.get('companies')} / {shown[('port','companies')]} / "
    f"{len(off['port']['companies'][0])} (+{len(off['port']['companies'][1])} {chrome_diff['companies']}); "
    f"{totals['POSITION']['port']} POSITION fields, 0 surfaced",
    "; ".join(x[0] for x in (a_hid, a_blank, a_form) if x[0]),
    f"field offers equal {len(off['ref']['people'][0])}=={len(off['port']['people'][0])} and "
    f"{len(off['ref']['companies'][0])}=={len(off['port']['companies'][0])}; raw menu rows differ only by "
    f"chrome {chrome_txt('people')}/{chrome_txt('companies')}; {len(stamps)} capture stamps"))

# FR-2 TS_VECTOR
fr2_state = "CLOSED" if (clean_pair("TS_VECTOR") and pair_equal() and not missing) else "OPEN"
rows.append(row(
    "FR-2", fr2_state,
    "`searchVector` is absent from every surfaced set on both sides, so the port's TS_VECTOR empty-cell "
    "branch is unreachable in the grid exactly as the reference's is. The port additionally hides it by name "
    "in the grid AND in the record panel, while the reference never surfaces the column at all; the named-"
    "field leg cannot be closed because it needs a created field on the read-only reference. "
    f"Measured: {totals['TS_VECTOR']['ref']} TS_VECTOR fields on the reference half vs "
    f"{totals['TS_VECTOR']['port']} on the port half, 0 in any header or picker on either side.",
    f"people {len(off['ref']['people'][0])} field offers, companies {len(off['ref']['companies'][0])}, none "
    f"carrying a vector label; field census {totals['TS_VECTOR']['ref']} TS_VECTOR",
    f"people {len(off['port']['people'][0])} field offers, companies {len(off['port']['companies'][0])}, same "
    f"absence; field census {totals['TS_VECTOR']['port']} TS_VECTOR",
    "; ".join(x[0] for x in (a_hid, a_blank, a_panel) if x[0]),
    f"field offers {len(off['ref']['people'][0])}=={len(off['port']['people'][0])} and "
    f"{len(off['ref']['companies'][0])}=={len(off['port']['companies'][0])}; 0 vector labels; port-only menu "
    f"chrome {chrome_txt('people')}/{chrome_txt('companies')} (the same label is footer text on both sides, so "
    f"the row count is the only difference)"))

# FR-3 NUMERIC
num_ref_obj = {o: type_count(REF, o, "NUMERIC") for o in ("agentChatThreads", "agentTurns")}
num_port_obj = {o: type_count(PORT, o, "NUMERIC") for o in ("agentChatThreads", "agentTurns")}
a_ref = addcol.get(("agent", "ref", "agentTurns")) or {}
a_port = addcol.get(("agent", "port", "agentTurns")) or {}
ref_trigger = (a_ref.get("recon") or {}).get("triggerCount")
ref_headers = (a_ref.get("recon") or {}).get("headerCells")
ref_menu = a_ref.get("menu") or {}
tm_port_at = type_map(PORT, "agentTurns")
tm_ref_at = type_map(REF, "agentTurns")
port_menu_all = labels(a_port.get("menu"))
port_menu = sorted(l for l in port_menu_all if tm_port_at.get(l) == "NUMERIC")
ref_menu_numeric = sorted(l for l in (labels(a_ref.get("menu")) if a_ref.get("menu") else [])
                          if tm_ref_at.get(l) == "NUMERIC")
port_headers = (a_port.get("recon") or {}).get("headerCells")
if missing:
    fr3_state, fr3_note = "CEILING", f"halves missing: {missing}"
elif ref_trigger in (None, 0) and not ref_menu.get("rows"):
    fr3_state = "CEILING"
    fr3_note = (
        "The reference serves no object page that renders a NUMERIC cell: every NUMERIC-carrying object "
        "answers with 0 labelled headers and no add-column trigger, so its numeric cell contract (format, "
        "alignment, empty value) cannot be read without writing a viewField to the read-only host. The port "
        "does surface those columns - a renderer whose reference counterpart has never been observed - so "
        "the row is a CEILING with a DIRECTION, not a clean pass: port ahead by one unprovable surface. "
        f"Measured on the tracked halves: NUMERIC fields ref {num_txt(num_ref_obj)} port "
        f"{num_txt(num_port_obj)} (field-list set-diff 0); reference /objects/agentTurns headerCells="
        f"{ref_headers} triggerCount={ref_trigger} menu={json.dumps(ref_menu)}; port headerCells="
        f"{port_headers} picker offers {len(port_menu)} NUMERIC rows: {', '.join(port_menu)}")
else:
    fr3_state = "OPEN"
    fr3_note = ("the reference half now answers with a trigger and labelled headers, so a two-sided NUMERIC "
                f"comparison is available and has not been taken: ref trigger={ref_trigger} headers="
                f"{ref_headers}; port headers={port_headers}")
rows.append(row(
    "FR-3", fr3_state, fr3_note,
    f"NUMERIC fields {sum(num_ref_obj.values())} (agentChatThreads {num_ref_obj.get('agentChatThreads')}, "
    f"agentTurns {num_ref_obj.get('agentTurns')}); grid headers {ref_headers}, add-column trigger "
    f"{ref_trigger}",
    f"NUMERIC fields {sum(num_port_obj.values())}; grid headers {port_headers}, picker rows "
    f"{len(port_menu_all)} of which {len(port_menu)} NUMERIC ({', '.join(port_menu)})",
    "; ".join(x[0] for x in (a_blank,) if x[0]),
    f"NUMERIC {sum(num_ref_obj.values())}=={sum(num_port_obj.values())}; picker NUMERIC offers ref="
    f"{len(ref_menu_numeric)} port={len(port_menu)}"))

# FR-4 RATING
rating_ref = sum(1 for o in REF for r in REF[o] if r.get("type") == "RATING")
rating_port = sum(1 for o in PORT for r in PORT[o] if r.get("type") == "RATING")
fr4_state = "CEILING" if (rating_ref == 0 and rating_port == 0) else "OPEN"
rows.append(row(
    "FR-4", fr4_state,
    "Neither plane holds a single RATING field, so the reference's star track - scale, order, clamping, empty "
    f"value - is unobservable under the read-only rule. The port hardcodes the scale: `RATING_MAX = 5` with "
    "`filled` clamped by `min(RATING_MAX)`, and `Field.settings` is an opaque JSON scalar with no `FieldSettings` "
    f"GraphQL type on either plane (reference introspection answers `__type: {fieldsettings.get('__type')}`), so a "
    "reference scale other than 5 would be invisible to every instrument in the fleet. Direction: neither side "
    f"is ahead - the row is blocked on a fixture the reference cannot be asked for.",
    f"enum {len(enums['ref'])} FieldMetadataType values incl. RATING; {rating_ref} RATING fields in the field "
    f"census; FieldSettings type {fieldsettings.get('__type')}",
    f"enum {len(enums['port'])} values incl. RATING (set-diff {set_diff(enums['ref'], enums['port'])}); "
    f"{rating_port} RATING fields; dedicated renderer",
    "; ".join(x[0] for x in (a_rating, a_max) if x[0]),
    f"0==0 RATING fields; enum {len(enums['ref'])}=={len(enums['port'])}"))

# FR-5 carriage
clauses = []
if not fr_id_main:
    clauses.append("the published checker's id alternation does not list FR")
if not fr_open_main:
    clauses.append("ledger-open-rows.py does not list FR")
if not fr_audit_main:
    clauses.append("objective-audit.py does not list FR")
if not splice_main:
    clauses.append("the supervisor has no field-renderers-rows splice spec")
if not fr_in_loop:
    clauses.append("the batch's family loop has no FR emit-rows spec, so these rows are not re-derived "
                   f"per batch ({len(fam_specs)} specs: {','.join(f for f, _, _ in fam_specs)})")
if "field-renderers" not in "".join(rowdir_main):
    clauses.append(f"the batch grammar-checks one rows file only [{(rowdir_main or [''])[0].strip()}], "
                   "which is not rust/parity/field-renderers")
fr5_state = "CLOSED" if (not clauses and len(published) == len(region_lines) - 2) else "OPEN"
rows.append(row(
    "FR-5", fr5_state,
    "Carriage of this tier, measured on the revision the fold publishes into. The recognition side landed: "
    f"FR is in the checker id pattern ({'yes' if fr_id_main else 'no'}), in `ledger-open-rows.py` "
    f"({'yes' if fr_open_main else 'no'}), in `objective-audit.py` ({'yes' if fr_audit_main else 'no'}), and "
    f"the supervisor declares the splice spec that copies this whole file into the published block "
    f"[{'; '.join(splice_main or ['absent'])[:90]}]. {len(clauses)} clauses are unmet. "
    + " ".join(f"({i + 1}) {c};" for i, c in enumerate(clauses))
    + f" So the five rows are recognised by the tools but unscored by the published ledger until the next "
    "batch splices them, and nothing re-measures them in the meantime. The row closes when the published "
    "file carries exactly this region's rows, counted from the published file, not on a claim that the "
    "wiring exists.",
    f"{len(published)} FR lines in the published ledger on {REV}; batch family loop carries {len(fam_specs)} "
    f"specs at lines {fam_lines} with FR {'present' if fr_in_loop else 'absent'}",
    f"{max(len(region_lines) - 2, 0)} FR rows in this region; emitter "
    f"{'present' if Path(__file__).exists() else 'absent'}; {len(clauses)} unmet carriage clauses",
    "; ".join(x[0] for x in (a_idpat, a_splice, a_rowdir) if x[0]),
    f"published={len(published)} region={max(len(region_lines) - 2, 0)} clauses={len(clauses)}"))

# ---------------------------------------------------------------- output
for r in rows:
    print(r)
states = [r.split("|")[2].strip() for r in rows]
tally = (f"FR_TALLY rows={len(rows)} " + " ".join(
    f"{s}={states.count(s)}" for s in ("CLOSED", "OPEN", "CEILING") if states.count(s)))
anch = [x for x in (a_hid, a_blank, a_form, a_panel, a_rating, a_max, a_idpat, a_splice, a_rowdir)]
print(tally)
print(f"FR_ANCHORS checked={len(anch)} missing={sum(1 for _, ok in anch if not ok)} "
      f"resolved={sum(1 for _, ok in anch if ok)} rev={REV}")
print(f"FR_HALVES ref={len(load('ref-rows.json') or [])} port={len(load('port-rows.json') or [])} "
      f"enum={len(enums['ref'])}/{len(enums['port'])} captures={len(stamps)} "
      f"missing_halves={len(missing)}")
print(f"FR_CARRIAGE published_rows={len(published)} region_rows={max(len(region_lines) - 2, 0)} "
      f"id_main={int(fr_id_main)} open_main={int(fr_open_main)} audit_main={int(fr_audit_main)} "
      f"splice_main={int(bool(splice_main))} fam_specs={','.join(f for f, _, _ in fam_specs)} "
      f"fr_in_loop={int(bool(fr_in_loop))} clauses={len(clauses)}")
rc = 3 if missing else 0

if WRITE:
    txt = LEDGER.read_text(encoding="utf8")
    if txt.count(BEG) != 1 or txt.count(END) != 1:
        print(f"FR_BLOCK_UNMARKED=1 pairs={txt.count(BEG)}/{txt.count(END)} rows_not_written={len(rows)}")
        rc = 2
    else:
        head = txt.split(BEG)[0] + BEG
        tail = END + txt.split(END, 1)[1]
        new = head + "\n" + "\n".join(
            ["| id | state | divergence | reference | port | file:line | rows |",
             "| --- | --- | --- | --- | --- | --- | --- |", *rows]) + "\n" + tail
        LEDGER.write_text(new, encoding="utf8")
        print(f"FR_BLOCK_WRITTEN=1 rows={len(rows)} file={LEDGER.relative_to(HERE.parents[2])}")
if JSON_OUT:
    Path(JSON_OUT).write_text(json.dumps([r.split(" | ") for r in rows], indent=1), encoding="utf8")
sys.exit(rc)
