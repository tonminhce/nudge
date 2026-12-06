#!/usr/bin/env python3
"""Completion audit for the Twenty 2.61.0 parity port.

Maps every clause of the objective to the evidence that exists, and refuses to call a clause done
without a two-sided capture behind it. Read-only: it reads the PUBLISHED tree and the captured
artifacts, and writes nothing.

    python3 rust/tools/objective-audit.py [ref]        # default: origin/main
"""

import collections
import json
import os
import re
import subprocess
import sys

REF = sys.argv[1] if len(sys.argv) > 1 else "origin/main"
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LEDGER = "rust/UI_PARITY.md"


def sh(*args):
    return subprocess.run(args, capture_output=True, text=True, cwd=REPO).stdout


def published(path):
    return sh("git", "show", "%s:%s" % (REF, path))


def state_of(cell):
    cell = cell.strip().strip("`")
    return cell.split()[0].upper() if cell else ""


def batch_key(path):
    m = re.search(r"batch-([a-z]+)(\d+)", path)
    return (m.group(1), int(m.group(2))) if m else ("", 0)


def main():
    text = published(LEDGER)
    if not text:
        print("cannot read %s from %s" % (LEDGER, REF))
        return 1

    regions = re.findall(
        r"<!-- BEGIN GENERATED ([a-z0-9-]+) -->(.*?)<!-- END GENERATED \1 -->", text, re.S)
    rows = []
    for name, body in regions:
        for line in body.splitlines():
            t = line.strip()
            if not t.startswith("|"):
                continue
            cells = [c.strip().strip("`") for c in t.strip("|").split("|")]
            if len(cells) < 2 or not re.match(r"^(CC|CO|DT|FU|KS|MO|PR|FO|FR|UI|WF)-\d+[a-z]?$", cells[0]):
                continue
            rows.append({"id": cells[0], "state": state_of(cells[1]), "region": name,
                         "note": cells[2] if len(cells) > 2 else "", "text": t})

    open_rows = [r for r in rows if r["state"].startswith(("OPEN", "CEILING"))]
    by_family = collections.Counter(r["id"].split("-")[0] for r in open_rows)

    print("OBJECTIVE AUDIT  ref=%s  head=%s" % (REF, sh("git", "rev-parse", "--short", REF).strip()))
    print("scored rows=%d  open=%d" % (len(rows), len(open_rows)))
    print("open per family: %s" % dict(sorted(by_family.items())))
    print()

    block = re.search(
        r"<!-- BEGIN GENERATED api-surface-diff -->(.*?)<!-- END GENERATED api-surface-diff -->",
        text, re.S).group(1)
    route_extra = len([l for l in block.splitlines() if l.strip().startswith("|") and "route-extra" in l])
    print("ITEM 1 - backend surface")
    for l in block.splitlines():
        t = l.strip()
        if t.startswith("|") and ("/metadata" in t or "core" in t) and "%" in t:
            print("   %s" % t[:140])
    print("   route-extra rows open: %d" % route_extra)
    for fam, label in (("PR", "row-level permission rules"), ("CC", "cross-cutting"),
                       ("DT", "dto type shapes"), ("WF", "workflow tier"),
                       ("CO", "coordinator")):
        print("   %-3s %-26s open=%d" % (fam, label, by_family.get(fam, 0)))
    print()

    print("ITEM 2 - frontend surface (pages, panels, settings, empty states, cell renderers,")
    print("         filter/sort UI, keyboard shortcuts, focus flow)")
    print("   UI family open=%d   KS (hotkeys) open=%d   FO (app behaviour) open=%d"
          % (by_family.get("UI", 0), by_family.get("KS", 0), by_family.get("FO", 0)))
    print()

    print("ITEM 3 - animation parity (transition, duration, easing, icon behavioural state)")
    print("   MO family open=%d" % by_family.get("MO", 0))
    print()

    print("ITEM 4 - app behaviour (modal, toast, side panel, command menu, drag, cursor/focus)")
    print("   FO family open=%d" % by_family.get("FO", 0))
    print()

    art = [p for p in sh("git", "ls-files", "rust/parity").splitlines() if p.endswith((".json", ".md"))]
    gates = [q for q in sh("git", "ls-files", "rust/parity").splitlines()
             if q.endswith("chain.log") and "/batch-" in q]

    gates.sort(key=batch_key)
    if gates:
        log = published(gates[-1])
        print("PUBLISHED GATE - the last batch's chain log, read from the PUBLISHED tree")
        print("   %s" % gates[-1])
        for marker in ("GATE_DONE", "GATE_RED", "HARNESS_RC=0", "HARNESS_DB_STATE=reachable",
                       "HARNESS_REDIS_REFUSALS=0", "HARNESS_DB_LOSS_LINES=0"):
            print("   %-28s %s" % (marker, "yes" if re.search(r"^%s" % re.escape(marker), log, re.M) else "no"))
        print()

    print("CAPTURE INVENTORY: %d tracked parity artifacts under rust/parity/" % len(art))
    for fam, pattern in (("hotkeys", "hotkeys/"), ("motion", "motion/"), ("permissions", "permissions/"),
                         ("app-behaviour", "app-behavior/"), ("dto", "dto-field-parity/"),
                         ("workflow", "workflow/")):
        n = len([p for p in art if pattern in p])
        print("   %-14s %3d artifacts" % (fam, n))
    print()

    clauses = [
        ("REST routes + error contract", ("route-extra", "rest-")),
        ("GraphQL operations", ("root-op-extra", "op-extra")),
        ("permission rules", ("permission",)),
        ("migrations", ("migration",)),
        ("webhooks / events / job queue", ("webhook", "event", "queue")),
        ("workflow: 23 action types", ("action type", "action-type", "action_type")),
        ("workflow: trigger kinds", ("trigger",)),
        ("workflow: Handlebars variables", ("template", "handlebars", "variable")),
        ("AI agents / skills / MCP", ("agent", "skill", "mcp")),
        ("frontend pages / panels / settings", ("empty state", "settings", "panel")),
        ("cell renderers", ("renderer",)),
        ("filter / sort UI", ("filter", "sort")),
        ("keyboard shortcuts", ("hotkey", "shortcut", "chord")),
        ("focus flow", ("focus", "tabindex")),
        ("animation: transition / duration / easing", ("transition", "duration", "easing", "animation")),
        ("icons: colour + behavioural state", ("icon",)),
        ("app behaviour: modal / toast / panel / menu / drag", ("modal", "toast", "command menu", "drag")),
    ]
    print("CLAUSE COVERAGE - every clause the objective names, and what scores it")
    unscored = []
    for label, keys in clauses:
        scored = [r for r in rows if any(k in r["text"].lower() for k in keys)]
        artifacts = [p for p in art if any(k in p.lower() for k in keys)]
        verdict = "SCORED" if scored else "UNSCORED"
        if not scored:
            unscored.append(label)
        print("   %-4s %-46s rows=%-3d artifacts=%-3d" % (verdict, label, len(scored), len(artifacts)))
    if unscored:
        print("   UNSCORED CLAUSES (no ledger row scores them): %s" % ", ".join(unscored))
    print()

    # A row whose LAST measurement could not ask the question is not verified, even when the ledger
    # still scores it CLOSED from an earlier capture. The measure log names those rows as
    # "<FAM>_CEILINGED <id>"; they must be visible in the audit, or a closed claim reads as proof it
    # does not have.
    measure_logs = [q for q in sh("git", "ls-files", "rust/parity").splitlines()
                    if q.endswith(".log") and "/batch-" in q and "measure" in q]
    measure_logs.sort(key=batch_key)
    lost = []
    if measure_logs:
        log = published(measure_logs[-1])
        for line in log.splitlines():
            m = re.match(r"^([A-Z]{2,4})_CEILINGED ([A-Z]{1,4}-\d+[a-z]?):", line)
            if m:
                lost.append((m.group(1), m.group(2)))
    if lost:
        print("LOST READINGS - the last measurement could not ask the question for these rows;")
        print("             a CLOSED state here is an EARLIER capture, not a fresh verification")
        by_family = collections.Counter(f for f, _ in lost)
        print("   %s" % ", ".join("%s=%d" % (f, n) for f, n in sorted(by_family.items())))
        for fam, rid in lost[:12]:
            state = next((r["state"] for r in rows if r["id"] == rid), "?")
            print("   %-8s %-8s ledger state=%s" % (fam, rid, state or "?"))
        if len(lost) > 12:
            print("   ... and %d more" % (len(lost) - 12))
        print()

    verdict = "NOT COMPLETE" if open_rows else "every scored row is closed"
    print("VERDICT: %s (%d rows still open) - no clause may be called done while its rows are open."
          % (verdict, len(open_rows)))
    if unscored:
        print("        %d clause(s) have no scored row at all, so this objective is not auditable yet."
              % len(unscored))
    return 0


if __name__ == "__main__":
    sys.exit(main())
