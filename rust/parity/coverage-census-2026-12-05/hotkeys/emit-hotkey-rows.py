#!/usr/bin/env python3
"""KS-1 instrument: score the hotkey tier as ledger rows, offline, so a batch can fail on regression.

Why this file exists: the tier had no scored row family (`grep -icE 'hotkey|shortcut'
rust/tools/measure-batch-ledger.sh` = 0) and the port's own shortcut table is a DOCUMENTATION table, not
the registration table - so reading only `SHORTCUT_GROUPS` finds 8 rows while the actual bindings live in
`HotkeySpec::parse(...)` call sites and raw `add_event_listener_with_callback("keydown", ...)` bodies.
An instrument that reads one of the sources silently drops the others.

Sources read (all tracked, no server needed):
  PORT      rust/crates/front-app/src/**/*.rs
              (a) HotkeySpec::parse("<combo>")             -> bound handler
              (b) add_event_listener_with_callback("keydown" -> raw bound handler (invisible to (a))
              (c) SHORTCUT_GROUPS rows                      -> documented in the help modal
              (d) attr:aria-keyshortcuts="..."              -> the tokens the AT reads (invisible to (a)-(c))
  REFERENCE ref-hotkey-registry-2026-12-06.json  (unique combos + the chunk that registered each)
            README.md                          (the shipped dialog's rendered glyphs, per group)

Output: one `| KS-<n> | STATE | ... |` row per combo, plus `#`-keyed rows for the cross-source claims that
belong to no single combo (the dialog-vs-registry, modal-vs-dialog, aria, alternate-mismatch, invisible-
mechanism and artifact-freshness legs). Grammar is the six-cell form the batch tally counts.

Per-combo state rule, measured against the reference's own two surfaces (the registry it registers and the
help dialog it teaches - these DISAGREE, so neither alone is the contract):

  unbound                       -> OPEN        the port has no binding for a combo the reference registers
  bound, taught by the dialog   -> CLOSED iff the port modal lists it, else OPEN-DOC
  bound, NOT taught             -> CLOSED iff the port modal omits it too, else OPEN-SCOPE

The middle leg is parity of the VISIBLE surface; the third is parity of the BEHAVIOUR. Demanding a modal
row for a chord the reference dialog never shows would make the port teach keys its reference does not,
which is a divergence in the other direction - so the split keys on `dlg["glyphs"]`. A combo whose dialog
leg could not be read (`dialog_seen` false) falls back to the strict leg: an unreadable artifact must not
silently close rows, the same way a dead reference token must not silently produce an empty capture.

Exit contract (shared with the MO/PR/AI/AB legs, implemented in ../parity_row_contract.py): 0 = nothing
moved against the published rows, 1 = a row the ledger scored CLOSED is open in this measurement, 2 = the
leg could not judge (ledger unreadable). Rows already open in the ledger are NOT a failure.

Numbering starts at KS-2 because KS-1a..KS-1l are the census findings carried in `ledger-rows.md` as
narrative; this instrument now scores the surviving claims quantitatively and the legacy table is demoted
to history beside it.

Usage: python3 rust/parity/coverage-census-2026-12-05/hotkeys/emit-hotkey-rows.py [--json <out>]
Author-only: --check (judge without writing), --ledger <path> (compare against another ledger copy).
"""
import json
import re
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = next(p for p in [HERE.parents[3], HERE.parents[2]] if (p / "rust" / "tools").is_dir())
sys.path.insert(0, str(HERE.parent))  # the contract module sits one level up, beside ledger-rows.md
import parity_row_contract as contract  # noqa: E402  (not a package import: these run by path)
LEDGER = REPO / "rust/parity/coverage-census-2026-12-05/ledger-rows.md"
if "--ledger" in sys.argv:
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
SRC = REPO / "rust" / "crates" / "front-app" / "src"
REF_REGISTRY = HERE / "ref-hotkey-registry-2026-12-06.json"
README = HERE / "README.md"
# Ids must be STABLE across batches or a diff shows every row as added+removed. Combos (and the `#`-keyed
# cross-source claims) are therefore mapped once, and the map is tracked here; a new key takes the next
# number, an old one keeps its own.
ID_MAP = HERE / "hotkey-row-ids.json"
TEST_MOD = re.compile(r"^\s*mod tests\s*\{", re.M)
PARSE = re.compile(r'HotkeySpec::parse\(\s*"([^"]+)"')
RAW = re.compile(r'add_event_listener_with_callback\(\s*"keydown"')
DOC = re.compile(r'\(\s*"([^"]{2,40})",\s*"([^"]{1,12})"\s*\)')
ARIA = re.compile(r'attr:aria-keyshortcuts="([^"]+)"')
# The README reference-dialog table: | `Lte` | `Weq9zb` | `Mod+K`, `Shift+F` |. The header row's first cell
# (`array`) is 5 letters and the port mechanism table starts with `(a)`, so neither matches this shape.
DIALOG_ROW = re.compile(r"^\|\s*`([A-Za-z]{3})`\s*\|\s*`([A-Za-z0-9]{6,10})`\s*\|\s*([^|]+?)\s*\|", re.M)
GLYPH_TOKEN = re.compile(r"`([^`]+)`")
# `meta+k`, `Meta+k`, `Mod+K` and `Ctrl+k` name one binding; the reference bundle, the dialog table and the
# port modal each use their own spelling.
GLYPH = {"⌘": "meta+", "⇧": "shift+", "⌫": "backspace", "↑": "arrowup",
         "↓": "arrowdown", "↵": "enter", "→": "arrowright", "←": "arrowleft"}
WORD_ALIAS = {"esc": "escape", "return": "enter", "del": "delete", "bs": "backspace"}
MOD_ORDER = ["ctrl", "meta", "shift", "alt"]
# The combos the "open the shortcut dialog" action can be bound to, on either side.
HELP_ALTS = ("shift+?", "meta+?", "shift+/")


def norm(combo):
    c = str(combo).strip()
    for glyph, name in GLYPH.items():
        c = c.replace(glyph, name)
    c = re.sub(r"(?i)\bmod\b", "meta", c).lower()
    parts = [WORD_ALIAS.get(p, p) for p in (q.strip() for q in c.split("+"))]
    mods = [p for p in parts if p in MOD_ORDER]
    key = "+".join(p for p in parts if p not in MOD_ORDER)
    if not key:
        return None
    return "+".join([m for m in MOD_ORDER if m in mods] + [key])


def expand(spec):
    """`"ArrowDown, j"` registers two combos for one action, and the help modal writes an alternate as
    `"↓ / j"`. Only the SPACED slash is an alternate separator: a bare `⇧/` is the slash key itself."""
    out = set()
    for piece in str(spec).split(","):
        for alt in re.split(r"\s+/\s+", piece):
            n = norm(alt)
            if n:
                out.add(n)
    return out


def line_of(text, pos):
    return text[:pos].count(chr(10)) + 1


def rel(path):
    try:
        return str(Path(path).relative_to(REPO))
    except ValueError:
        return str(path)


def cell(text):
    return str(text).replace("|", "\\|").strip()


def port_sources():
    bound, raw, doc, aria = {}, {}, {}, {}
    modal = {"rows": 0, "groups": 0, "titles": [], "anchor": "(no SHORTCUT_GROUPS block)"}
    for f in sorted(SRC.rglob("*.rs")):
        text = f.read_text(encoding="utf8", errors="replace")
        body = text[: TEST_MOD.search(text).start()] if TEST_MOD.search(text) else text
        for m in PARSE.finditer(body):
            for c in expand(m.group(1)):
                bound.setdefault(c, []).append(f"{rel(f)}:{line_of(text, m.start())}")
        for m in RAW.finditer(body):
            raw.setdefault(f.stem, []).append(f"{rel(f)}:{line_of(text, m.start())}")
        for m in ARIA.finditer(body):
            for c in expand(m.group(1).replace(" ", ", ")):
                aria.setdefault(c, []).append(f"{rel(f)}:{line_of(text, m.start())}")
        grp = re.search(r"SHORTCUT_GROUPS[^{]*\{(.*?)\n\];", text, re.S)
        if grp:
            modal = {"rows": 0, "titles": re.findall(r'\btitle:\s*"([^"]*)"', grp.group(1)),
                     "anchor": f"{rel(f)}:{line_of(text, grp.start())}"}
            modal["groups"] = len(modal["titles"])
            for m in DOC.finditer(grp.group(1)):
                modal["rows"] += 1
                for c in expand(m.group(2)):
                    doc.setdefault(c, []).append(m.group(1))
    return bound, raw, doc, aria, modal


def reference_dialog():
    """The shipped dialog's rendered glyphs, from the tracked census table in README.md. The bundle itself is
    not stored in-repo, so this table is the only tracked witness of what the reference SHOWS a user."""
    rows = []
    if README.exists():
        text = README.read_text(encoding="utf8", errors="replace")
        for m in DIALOG_ROW.finditer(text):
            glyphs = [g for g in (norm(t) for t in GLYPH_TOKEN.findall(m.group(3))) if g]
            hashed_id = (bool(re.fullmatch(r"[A-Za-z0-9+/]{6,8}", m.group(2)))
                         and bool(re.search(r"[0-9+/]", m.group(2))))
            rows.append({"group": m.group(1), "heading": m.group(2), "glyphs": glyphs,
                         "hashed": hashed_id,
                         "anchor": f"{rel(README)}:{line_of(text, m.start())}"})
    glyphs = {g for r in rows for g in r["glyphs"]}
    tokens = sum(len(r["glyphs"]) for r in rows)
    return {"glyphs": glyphs, "tokens": tokens, "groups": len(rows), "rows": rows,
            "hashed": sum(1 for r in rows if r["hashed"]),
            "anchor": rows[0]["anchor"] if rows else f"{rel(README)} (no dialog table parsed)"}


def registry_shell_combos(reg):
    """Combos the reference's shell index chunk registered - the ones a user reaches from the record table.
    Restricted this way because the registry also holds combos from unrelated widgets (tab height, text
    input), and treating all of them as index-surface gaps is the false divergence this leg prevents."""
    by_chunk = reg.get("combosByChunk") or {}
    return {c for c, chunks in by_chunk.items() if any("index-" in str(ch) for ch in chunks)}


def git_age(path):
    """Epoch of the last commit touching `path` (one call, so a directory arg is cheap too), or the file
    mtime for an untracked capture."""
    p = Path(path) if isinstance(path, str) else path
    try:
        out = subprocess.run(["git", "-C", str(REPO), "log", "-1", "--format=%ct", "--", rel(p)],
                             capture_output=True, text=True, timeout=20)
        if out.stdout.strip():
            return int(out.stdout.strip())
    except Exception:
        pass
    return int(p.stat().st_mtime) if p.exists() else None


def newest_source_age():
    return git_age(SRC)


def named(items, limit=4):
    items = list(items)
    if not items:
        return "none"
    shown = ", ".join(f"`{i}`" for i in items[:limit])
    return shown + (f" (+{len(items) - limit} more)" if len(items) > limit else "")


def counted(n, word, plural=None):
    return f"{n} {word if n == 1 else (plural or word + 's')}"


def leg_guard(broken, name, fn, fallback):
    """A leg that throws must not kill the instrument: the ledger would keep its stale block and a batch
    would read the old counts as current. Report it as KS_LEG_BROKEN and judge the leg as unable."""
    try:
        return fn()
    except Exception as exc:
        broken.append(name)
        print(f"KS_LEG_BROKEN={name} {type(exc).__name__}: {exc} - an unreadable leg is not a code verdict")
        return fallback


def main():
    out_json = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    check = "--check" in sys.argv
    broken = []

    reg = leg_guard(broken, "registry",
                    lambda: json.load(open(REF_REGISTRY, encoding="utf8")),
                    {"uniqueCombos": [], "combosByChunk": {}})
    ref_combos = leg_guard(broken, "registry-combos",
                           lambda: {norm(c) for c in reg["uniqueCombos"]} - {None}, set())
    shell_combos = leg_guard(broken, "shell-combos", lambda: {norm(c) for c in registry_shell_combos(reg)} - {None}, set())
    bound, raw, doc, aria, modal = leg_guard(broken, "port-sources", port_sources, ({}, {}, {}, {}, {"rows": 0, "groups": 0, "titles": [], "anchor": "(leg broken)"}))
    dlg = leg_guard(broken, "reference-dialog", reference_dialog,
                    {"glyphs": set(), "tokens": 0, "groups": 0, "rows": [], "hashed": 0,
                     "anchor": "(leg broken)"})

    ids = json.load(open(ID_MAP, encoding="utf8")) if ID_MAP.exists() else {}
    next_id = max([1] + [int(v) for v in ids.values()]) + 1
    combos = sorted(ref_combos | set(bound))
    claims = ["#dialog-glyph-never-registered", "#modal-vs-dialog-shape", "#aria-advertises-unbound",
              "#help-open-alternate", "#shell-combo-never-shown", "#parser-blind-to-raw-listener",
              "#reference-artifact-age", "#dialog-label-text-untracked", "#leg-unreadable"]
    new_keys = [k for k in combos + claims if k not in ids]
    for k in new_keys:
        ids[k] = next_id
        next_id += 1

    rows = []
    dialog_seen = bool(dlg["glyphs"])
    for combo in combos:
        where = bound.get(combo, [])
        documented = doc.get(combo)
        if combo in ref_combos and where:
            taught = dialog_seen and combo in dlg["glyphs"]
            if taught:
                state = "CLOSED" if documented else "OPEN-DOC"
                note = ("the port binds it and lists it in the help modal" if documented
                        else "bound in code, but the reference dialog teaches it and the help modal does not")
            else:
                state = "CLOSED" if not documented else "OPEN-SCOPE"
                note = ("the port binds it; the reference dialog never teaches it, so the help modal omits "
                        "it too - the binding is the parity surface here" if not documented
                        else "the help modal lists a combo the reference dialog never teaches")
            anchor = where[0]
        elif combo in ref_combos:
            state, note = "OPEN", "the reference registers it, the port has no `HotkeySpec::parse` binding"
            anchor = rel(REF_REGISTRY)
        else:
            state, note = ("OPEN-PORT",
                           "the port binds it through parse, the reference registry has no such combo")
            anchor = where[0]
        rows.append({
            "id": f"KS-{ids[combo]}", "key": combo, "state": state, "note": note,
            "reference": f"registry {'lists' if combo in ref_combos else 'has'} `{combo}`"
                         + (f"; dialog {'shows' if combo in dlg['glyphs'] else 'omits'} it" if ref_combos else ""),
            "port": f"bind {', '.join(where[:2]) or '(none)'}, modal label "
                    f"{', '.join(documented or []) or '(not listed)'}, aria "
                    f"{named(aria.get(combo, []), 2)}",
            "anchor": anchor,
        })

    # ---- cross-source claims: each is one measurement the per-combo rows cannot express ------------------
    dialog_only = sorted(dlg["glyphs"] - ref_combos)
    rows.append({"id": f"KS-{ids['#dialog-glyph-never-registered']}", "key": "#dialog-glyph-never-registered",
                 "state": "OPEN" if dialog_only else "CLOSED",
                 "note": ("the reference dialog renders "
                          + (f"{counted(len(dialog_only), 'glyph')} that the bundle registry this instrument "
                             f"reads never registers ({named(dialog_only)}) - either the dialog teaches a key "
                             "the shipped registration enumeration does not carry, or the enumeration missed "
                             "a site; both readings keep the combo rows above from closing it"
                             if dialog_only else
                             "every glyph the dialog renders is also a registry combo")),
                 "reference": f"dialog {dlg['tokens']} glyphs / {dlg['groups']} groups, "
                              f"registry {len(ref_combos)} combos",
                 "port": f"modal {modal['rows']} rows / {modal['groups']} groups, "
                         f"{len(bound)} combos bound",
                 "anchor": dlg["anchor"]})

    port_extra = sorted(set(doc) - dlg["glyphs"])
    ref_extra = sorted(dlg["glyphs"] - set(doc))
    both_clear = not (port_extra or ref_extra)
    rows.append({"id": f"KS-{ids['#modal-vs-dialog-shape']}", "key": "#modal-vs-dialog-shape",
                 "state": "CLOSED" if both_clear else "OPEN-SCOPE",
                 "note": ("the port help modal teaches the same combo vocabulary the reference dialog renders"
                          if both_clear else
                          f"the two help surfaces teach different key sets: "
                          f"{counted(len(port_extra), 'combo')} the port modal lists that the reference dialog "
                          f"never renders ({named(port_extra, 4)}), and {counted(len(ref_extra), 'combo')} the "
                          f"reference renders that the port modal omits ({named(ref_extra, 4)}) - so a modal "
                          "row is not evidence about the other side's modal"),
                 "reference": f"{counted(dlg['groups'], 'group')} / {counted(dlg['tokens'], 'glyph', 'glyphs')} "
                              f"({named(sorted(dlg['glyphs']), 4)})",
                 "port": f"{counted(modal['groups'], 'group')} / {counted(modal['rows'], 'row')} "
                         f"({named(sorted(doc), 4)})",
                 "anchor": f"{modal['anchor']} + {dlg['anchor']}"})

    aria_only = sorted(set(aria) - set(bound))
    rows.append({"id": f"KS-{ids['#aria-advertises-unbound']}", "key": "#aria-advertises-unbound",
                 "state": "OPEN" if aria_only else "CLOSED",
                 "note": (("tokens in the port's own `aria-keyshortcuts` with no `HotkeySpec::parse` site: "
                           f"{named(aria_only)} - assistive tech is told a shortcut exists that the parser "
                           "cannot find bound") if aria_only
                          else "every aria-advertised token has a parse-site binding"),
                 "reference": f"dialog shows {named(sorted(dlg['glyphs']), 4)}; the bundle has no "
                              f"aria-keyshortcuts leg in this census",
                 "port": f"{len(aria)} aria tokens, {len(aria_only)} unbound",
                 "anchor": aria[aria_only[0]][0] if aria_only else rel(SRC)})

    ref_alt = sorted(c for c in HELP_ALTS if c in ref_combos)
    port_alt = sorted(c for c in HELP_ALTS if c in bound or c in doc)
    rows.append({"id": f"KS-{ids['#help-open-alternate']}", "key": "#help-open-alternate",
                 "state": "CLOSED" if ref_alt == port_alt else "OPEN-ALT",
                 "note": ("both sides accept the same alternates for the shortcut dialog"
                          if ref_alt == port_alt else
                          f"the reference accepts {named(ref_alt)} where the port installs {named(port_alt)} - "
                          "an alternate the port does not accept is a dead key for a user who learned it on "
                          "the reference"),
                 "reference": f"registers {named(ref_alt)}",
                 "port": f"binds/lists {named(port_alt)}",
                 "anchor": f"{rel(REF_REGISTRY)} + {modal['anchor']}"})

    hidden = sorted(shell_combos - dlg["glyphs"])
    rows.append({"id": f"KS-{ids['#shell-combo-never-shown']}", "key": "#shell-combo-never-shown",
                 "state": "OPEN" if hidden else "CLOSED",
                 "note": (("the reference's own shell chunk registers combos its dialog never lists: "
                           f"{named(hidden)} - undiscoverable on the reference, so a port row that only lists "
                           "what its modal shows is not the whole behaviour") if hidden
                          else "every shell-registered combo is listed in the dialog"),
                 "reference": f"{len(shell_combos)} shell combos, {len(hidden)} absent from the dialog",
                 "port": f"modal lists {counted(len(doc), 'combo')} across {counted(modal['rows'], 'row')}: "
                         f"{named(sorted(doc), 4)}",
                 "anchor": f"{rel(REF_REGISTRY)} + {dlg['anchor']}"})

    parse_files = {Path(site.split(":")[0]).stem for sites in bound.values() for site in sites}
    raw_unpaired = sorted(f for f in raw if f not in parse_files)
    rows.append({"id": f"KS-{ids['#parser-blind-to-raw-listener']}", "key": "#parser-blind-to-raw-listener",
                 "state": "OPEN" if raw_unpaired else "CLOSED",
                 "note": (("files with a raw keydown listener and no parse site: "
                           f"{named(raw_unpaired)} - whatever they bind is invisible to a `HotkeySpec::parse` "
                           "census, so a combo this instrument reports as unbound may be bound by hand")
                          if raw_unpaired else
                          "every raw keydown listener file also declares parse sites"),
                 "reference": f"{reg.get('registrationSites', 0)} registration sites across "
                              f"{reg.get('chunksScanned', 0)} chunks scanned",
                 "port": f"{len(raw)} raw listener files, {len(raw_unpaired)} with no parse site",
                 "anchor": raw[raw_unpaired[0]][0] if raw_unpaired else rel(SRC)})

    reg_age, src_age = git_age(REF_REGISTRY), newest_source_age()
    stale = bool(reg_age and src_age and src_age > reg_age)
    span = f"{max((src_age - reg_age) // 3600, 1)}h" if stale else "0h"
    rows.append({"id": f"KS-{ids['#reference-artifact-age']}", "key": "#reference-artifact-age",
                 "state": "CEILING" if stale else "CLOSED",
                 "note": (("the reference registry was committed "
                           f"{span} before the last commit touching the port front-end sources - the CLOSED "
                           "rows in this region are then claims about a reference state that is no longer "
                           "current, so they need a re-capture rather than a code fix") if stale else
                          "the reference artifact is at least as new as the last commit touching the port "
                          "sources, so the comparisons in this region are contemporaneous"),
                 "reference": f"registry last committed {time.strftime('%Y-%m-%d', time.localtime(reg_age)) if reg_age else 'unknown'}",
                 "port": f"sources last committed "
                         f"{time.strftime('%Y-%m-%d', time.localtime(src_age)) if src_age else 'unknown'}",
                 "anchor": rel(REF_REGISTRY)})

    ref_titles = {r["heading"] for r in dlg["rows"] if not r["hashed"]}
    readable = len(ref_titles)
    titles_equal = ref_titles == set(modal["titles"])
    rows.append({"id": f"KS-{ids['#dialog-label-text-untracked']}", "key": "#dialog-label-text-untracked",
                 "state": "CEILING" if (dlg["groups"] and not readable) else ("CLOSED" if titles_equal else "OPEN"),
                 "note": (("the reference dialog's group headings are recorded as hashed message ids "
                           f"({counted(dlg['hashed'], 'hashed id')} of {counted(dlg['groups'], 'heading')}) and "
                           "the tracked capture has no decoded English text, so the label half of help-modal "
                           "parity cannot be judged offline - closing it needs a catalog fetch or a browser "
                           "snapshot of the opened dialog, not a port-side change")
                          if dlg["groups"] and not readable else
                          ("the decoded dialog headings and the port modal titles name the same groups"
                           if titles_equal else
                           f"the decoded dialog headings ({named(sorted(ref_titles))}) are not the port's "
                           f"titles ({named(sorted(modal['titles']))})")),
                 "reference": f"{counted(dlg['hashed'], 'hashed id')}, {counted(readable, 'decoded heading')}",
                 "port": f"titles {named(modal['titles'], 4)}",
                 "anchor": f"{dlg['anchor']} + {modal['anchor']}"})

    rows.append({"id": f"KS-{ids['#leg-unreadable']}", "key": "#leg-unreadable",
                 "state": "CEILING" if broken else "CLOSED",
                 "note": (("legs that could not be read this run: "
                           f"{named(broken)} - the rows above are then computed from a partial input set, so "
                           "a CLOSED-to-OPEN movement in the same run is an artifact gap, not a code verdict")
                          if broken else "every input this instrument reads was parseable this run"),
                 "reference": f"registry {'readable' if not broken else 'unreadable'}, "
                              f"dialog table {counted(dlg['groups'], 'group')} parsed",
                 "port": f"{counted(len(bound), 'combo')} bound, {counted(len(aria), 'aria token')}, "
                         f"{counted(modal['rows'], 'modal row')}",
                 "anchor": rel(HERE)})

    if broken:
        # Print nothing: a partial input set would rewrite the region with fewer rows than the last complete
        # measurement, and the ledger would lose the other rows with no marker inside the file explaining it.
        print(f"KS_ROWS_SUPPRESSED=1 legs_broken={len(broken)} - the published region is left untouched")
    else:
        for r in rows:
            print(f"| {r['id']} | {r['state']} | {cell(r['note'])} | reference {cell(r['reference'])} | "
                  f"port {cell(r['port'])} | {cell(r['anchor'])} |")
    print(f"KS_TALLY rows={len(rows)} combos={len(combos)} CLOSED={sum(1 for r in rows if r['state'] == 'CLOSED')} "
          f"OPEN={sum(1 for r in rows if r['state'] == 'OPEN')} "
          f"OPEN-DOC={sum(1 for r in rows if r['state'] == 'OPEN-DOC')} "
          f"OPEN-PORT={sum(1 for r in rows if r['state'] == 'OPEN-PORT')} "
          f"OPEN-ALT={sum(1 for r in rows if r['state'] == 'OPEN-ALT')} "
          f"OPEN-SCOPE={sum(1 for r in rows if r['state'] == 'OPEN-SCOPE')} "
          f"CEILING={sum(1 for r in rows if r['state'] == 'CEILING')} "
          f"raw_listener_files={len(raw)} ref_registry_combos={len(ref_combos)} aria_tokens={len(aria)}")
    print(f"KS_XCHECK dialog_groups={dlg['groups']} dialog_tokens={dlg['tokens']} "
          f"dialog_unique={len(dlg['glyphs'])} dialog_hashed={dlg['hashed']} "
          f"modal_groups={modal['groups']} modal_rows={modal['rows']} modal_titles={len(modal['titles'])} "
          f"dialog_only={len(dialog_only)} aria_unbound={len(aria_only)} shell_combos={len(shell_combos)} "
          f"shell_hidden={len(hidden)} ref_alt={ref_alt} port_alt={port_alt} stale_artifact={int(stale)} "
          f"legs_broken={len(broken)}{'(' + ','.join(broken) + ')' if broken else ''}")
    print(f"KS_IDS map={'would_create' if new_keys and check else 'created'} new={len(new_keys)} "
          f"path={rel(ID_MAP)}")
    if new_keys and not check:
        json.dump(ids, open(ID_MAP, "w", encoding="utf8"), indent=2, sort_keys=True)
    if out_json:
        json.dump({"reference": rel(REF_REGISTRY), "dialog": rel(README),
                   "tally": {"combos": len(combos), "aria_tokens": len(aria)}, "rows": rows},
                  open(out_json, "w", encoding="utf8"), indent=2)
    # A lost binding is a regression, not an observation: fail only when a row the published ledger scored
    # CLOSED is open now. `--check` never enters this decision.
    verdict = contract.exit_code(rows, "KS", LEDGER, sys.stderr,
                                 owned={f"KS-{v}" for v in ids.values()})
    # A missing artifact outranks a movement reading: measured on the f4 flip, with the registry renamed away
    # the leg reported closed_to_open=7 against a ledger that had not changed, which a batch would publish as a
    # red code verdict. rc 2 is the "environment event" branch in measure-batch-ledger.sh.
    return 2 if broken else verdict


sys.exit(main())
