#!/usr/bin/env python3
"""Flip suite for the front-ui CC-4..CC-9 pins (2026-12-06 round).

Breaks exactly one requirement per leg, requires rc!=0 AND a `test result:` line AND the named FAILED, then
restores byte-identically. `recompiled=` is stamped per leg because a cached test binary fakes a green
flip verdict. Two legs were redesigned after their first pass could not bite: a `.clone()` inserted between
`on_activate` and `.run(` breaks the needle the pin greps, and a whole-file `include_str!` contains-assert is
self-satisfied by the test's own literal, so the title pin's wiring arm is sliced to the page-builder region.

usage: python3 flip-cc4-9-pins.py [leg-name-prefix ...]
  With no arguments every base leg and every flip runs. Named prefixes select single legs, which is how a
  flip added after an earlier pass was proved without replaying the whole suite.
  (writes /tmp/fui-flips.log unless FUI_FLIP_LOG is set)"""
import hashlib
import os
import subprocess
import sys
import time

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui/rust"
CR = os.path.join(WT, "crates")
LOG = os.environ.get("FUI_FLIP_LOG", "/tmp/fui-flips.log")
OUT = "/tmp/fui-flip-out"
SNAP = "/tmp/fui-flip-snap"
for d in (OUT, SNAP):
    os.makedirs(d, exist_ok=True)

env = dict(os.environ)
env["CARGO_TARGET_DIR"] = "/tmp/nudge-target-front-ui"

logf = open(LOG, "w")


def emit(line):
    print(line, flush=True)
    logf.write(line + "\n")
    logf.flush()


def md5(path):
    return hashlib.md5(open(path, "rb").read()).hexdigest()


def cargo(label, filt):
    out = os.path.join(OUT, label + ".log")
    emit("HB|%s|%s" % (label, time.strftime("%H:%M:%S", time.gmtime())))
    with open(out, "w") as fh:
        rc = subprocess.run(
            ["cargo", "test", "-j", "1", "-p", "nudge-front-app", "--bins", "--",
             "--test-threads=1", filt],
            cwd=WT, env=env, stdout=fh, stderr=subprocess.STDOUT).returncode
    body = open(out, errors="replace").read()
    res = [l for l in body.splitlines() if l.startswith("test result:")]
    failed = [l.split()[1] for l in body.splitlines()
              if l.startswith("test ") and l.rstrip().endswith("FAILED")]
    err = [l for l in body.splitlines() if l.startswith("error")][:3]
    comp = "yes" if "Compiling nudge-front-app" in body else "NO"
    emit("LEG|%s|filt=%s|rc=%d|recompiled=%s|results=%s|failed=%s|errs=%s"
         % (label, filt, rc, comp, res[0] if res else "NO_TEST_RESULT_LINE",
            ",".join(failed) or "none", " || ".join(err) or "none"))
    return rc, res, failed


FILTERS = [
    "the_record_index_title_names_the_view_and_the_object",
    "a_row_click_does_not_open_the_record_panel",
    "the_command_menu_carries_no_listbox_or_option_roles",
    "the_communication_section_needs_no_connected_accounts_flag",
    "section_gating_keeps_profile_experience_communication_and_community_open",
    "settings_nav_groups_render_in_reference_order",
    "the_reference_spells_the_panel_value_with_the_record_route",
    "either_object_spelling_resolves_the_panel_record",
]

# name, file, old, new, filter, requirement being broken
FLIPS = [
    ("f1-title-collapse", "front-app/src/record_index.rs",
     '    if view_name.is_empty() || view_name == label_plural {\n        label_plural.to_string()\n    } else {\n        format!("{view_name} - {label_plural}")\n    }',
     '    format!("{view_name} - {label_plural}")',
     "the_record_index_title_names_the_view_and_the_object",
     "a view named after the object must collapse to the bare object label"),
    ("f1b-title-collapse-empty", "front-app/src/record_index.rs",
     "    if view_name.is_empty() || view_name == label_plural {",
     "    if view_name == label_plural {",
     "the_record_index_title_names_the_view_and_the_object",
     "an unselected view name must collapse to the bare object label"),
    ("f5-aria-autocomplete", "front-app/src/command_menu.rs",
     '                            placeholder="Type anything..."',
     '                            aria-autocomplete="list"\n                            placeholder="Type anything..."',
     "the_command_menu_carries_no_listbox_or_option_roles",
     "the reference input declares no aria-autocomplete"),
    ("f6-aria-controls", "front-app/src/command_menu.rs",
     '                            placeholder="Type anything..."',
     '                            aria-controls="command-menu-results"\n                            placeholder="Type anything..."',
     "the_command_menu_carries_no_listbox_or_option_roles",
     "the reference input declares no aria-controls"),
    ("f7-aria-activedescendant", "front-app/src/command_menu.rs",
     '                            placeholder="Type anything..."',
     '                            aria-activedescendant=""\n                            placeholder="Type anything..."',
     "the_command_menu_carries_no_listbox_or_option_roles",
     "the reference input declares no aria-activedescendant"),
    ("f8-comm-flag", "front-core/src/access_context.rs",
     "            Self::Communication | Self::Community => None,",
     "            Self::Communication => Some(PermissionFlag::ConnectedAccounts),\n            Self::Community => None,",
     "the_communication_section_needs_no_connected_accounts_flag",
     "the reference serves /settings/communications with no CONNECTED_ACCOUNTS flag"),
    ("f9-comm-slug", "front-core/src/access_context.rs",
     '            Self::Communication => "communications",',
     '            Self::Communication => "communication",',
     "the_communication_section_needs_no_connected_accounts_flag",
     "the section slug is the reference's plural /communications"),
    ("f10-panel-singular-route", "front-app/src/side_panel.rs",
     '        Some("objects") => "objects",\n        Some("object") => "object",',
     '        Some("objects") => "objects",',
     "the_reference_spells_the_panel_value_with_the_record_route",
     "the panel value may name the singular record route"),
    ("f11-panel-object-spelling", "front-app/src/side_panel.rs",
     "        .find(|object| object.name_plural == name || object.name_singular == name)",
     "        .find(|object| object.name_plural == name)",
     "either_object_spelling_resolves_the_panel_record",
     "the reference's singular object name in the panel value resolves"),
    ("g1-title-callsite", "front-app/src/record_index.rs",
     "record_index_document_title(&view_label.get(), &label)",
     "record_index_document_title(&view_label.get(), label.as_ref())",
     "the_record_index_title_names_the_view_and_the_object", "first",
     "the PageTitle call site wires the measured view/object pair"),
    ("g2-row-click-activates", "front-app/src/record_index.rs",
     "            on:click=move |_| {\n                if row_drag.suppress_click.get_untracked() {",
     "            on:click=move |_| {\n                on_activate.run(String::new());\n                if row_drag.suppress_click.get_untracked() {",
     "a_row_click_does_not_open_the_record_panel", "first",
     "the row click itself must not activate the record surface"),
    ("g3-row-click-drops-drag-guard", "front-app/src/record_index.rs",
     "            on:click=move |_| {\n                if row_drag.suppress_click.get_untracked() {\n                    row_drag.suppress_click.set(false);\n                }\n            }",
     "            on:click=move |_| {}",
     "a_row_click_does_not_open_the_record_panel", "first",
     "the row click still consumes the click a row drag leaves suppressed"),
    ("g4-keydown-activation-gone", "front-app/src/record_index.rs",
     "                    on_activate.run(keyboard_show_path.clone());",
     "                    let _ = &keyboard_show_path;",
     "a_row_click_does_not_open_the_record_panel", "first",
     "keyboard activation on the row still opens the record"),
    ("g5-section-group-role-back", "front-app/src/command_menu.rs",
     '<div class="command-menu-section">',
     '<div class="command-menu-section" role="group" aria-label=section.label>',
     "the_command_menu_carries_no_listbox_or_option_roles", "first",
     "the reference's result sections expose no group node in the accessibility tree"),
]

selected = [a for a in sys.argv[1:]]
if selected:
    FLIPS = [s for s in FLIPS if any(s[0].startswith(p) for p in selected)]
    FILTERS = sorted({s[4] for s in FLIPS})

emit("FUI_FLIPS_START filters=%d flips=%d" % (len(FILTERS), len(FLIPS)))
base_rc = 0
for filt in FILTERS:
    rc, res, failed = cargo("base-" + filt[:34], filt)
    if rc != 0 or not res:
        base_rc += 1
        emit("BASE_NOT_GREEN|%s|rc=%d" % (filt, rc))
emit("BASE_LEGS_DONE|non_green=%d" % base_rc)
if base_rc:
    emit("FUI_FLIPS_ABORTED_BASE")
    sys.exit(4)

for spec in FLIPS:
    name, rel, old, new, filt, why = spec[0], spec[1], spec[2], spec[3], spec[4], spec[5]
    mode = spec[6] if len(spec) > 6 else "first"
    path = os.path.join(CR, rel)
    orig = os.path.join(SNAP, name + ".orig")
    subprocess.run(["cp", path, orig])
    pre = md5(path)
    src = open(path).read()
    n = src.count(old)
    if n == 0:
        emit("FLIP|%s|ANCHOR=MISSING|why=%s" % (name, why))
        continue
    edited = src.replace(old, new) if mode == "all" else src.replace(old, new, 1)
    open(path, "w").write(edited)
    emit("FLIP|%s|anchor_count=%d|occurrences_replaced=%d|why=%s"
         % (name, n, edited.count(new) - src.count(new), why))
    rc, res, failed = cargo("flip-" + name, filt)
    bit = rc != 0 and bool(res) and filt in ",".join(failed)
    subprocess.run(["cp", orig, path])
    post = md5(path)
    emit("VERDICT|%s|bite=%s|rc=%d|failed=%s|restored=%s"
         % (name, "yes" if bit else "NO", rc, ",".join(failed) or "none",
            "yes" if post == pre else "NO_MISMATCH"))

emit("FUI_FLIPS_DONE")
