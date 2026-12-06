#!/usr/bin/env python3
"""Score the two /welcome structure censuses against each other (UI-25).

Usage: python3 rust/parity/frontui/score-body-census.py <port.json> <ref.json>

The claim under test is a body-node deficit (port 31 vs reference 36, div -8). A count cannot say whether
the port renders less, so this prints three readings: the mount curve (a reference page still mounting
understates itself), the per-tag body histogram, and a landmark table keyed on the nodes that carry text,
a role, an href or a form control - the parts a user can see. What is left after the landmarks agree is
anonymous wrapper depth, which is attributed by the BODY-to-FORM chain instead of being filed as a gap.
"""
import json
import re
import sys

LABEL = re.compile(r"[^a-z0-9 ]+")


def norm(text):
    return LABEL.sub(" ", (text or "").lower()).strip()[:40]


def is_landmark(row):
    if row["tag"].upper() in ("FORM", "INPUT", "BUTTON", "A", "NOSCRIPT", "SELECT", "TEXTAREA", "H1", "H2", "IMG"):
        return True
    return bool(row["text"])


def load(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def chain_to_form(outline):
    """Tag path from BODY down to the FORM, so wrapper depth is stated rather than implied."""
    stack = []
    for row in outline:
        del stack[row["depth"]:]
        stack.append(row["tag"].upper())
        if row["tag"].upper() == "FORM":
            return "/".join(stack)
    return "NO-FORM"


def with_paths(side):
    """Attach a BODY-rooted tag path to each outline row so an unpaired node names its ancestors."""
    stack = []
    for row in side["outline"]:
        del stack[row["depth"]:]
        stack.append(row["tag"].upper())
        row["path"] = "/".join(stack)
    return side


def shared_tokens(p_land, r_land):
    """Tokens that exist in the copy on BOTH sides.

    The two origins serve different workspace names, so the heading and the avatar initial differ by the
    fixture, not by the renderer. Keying on the shared vocabulary keeps that a name difference instead of
    turning it into two unpaired nodes - the side-agnostic-selector rule the UI tier is scored on.
    """
    def words(rows):
        return {token for row in rows for token in norm(row["text"]).split() if len(token) > 1}
    return words(p_land) & words(r_land)


def landmark_key(row, keep=None):
    text = norm(row["text"])
    if keep is not None:
        text = " ".join(token for token in text.split() if token in keep)
    return (row["tag"].upper(), text)


def geometry(row):
    return "%d,%d %dx%d" % (row["x"], row["y"], row["w"], row["h"])


def main():
    if len(sys.argv) != 3:
        print("usage: score-body-census.py <port.json> <ref.json>")
        return 2
    port, ref = (with_paths(load(p)) for p in sys.argv[1:3])
    print("SIDES port=%s ref=%s" % (port["base"], ref["base"]))
    print("VIEWPORT port=%sx%s ref=%sx%s" % (port["viewport"]["width"], port["viewport"]["height"],
                                             ref["viewport"]["width"], ref["viewport"]["height"]))

    for label, side in (("port", port), ("ref", ref)):
        curve = " ".join("%d:%d" % (s["atMs"], s["body"]) for s in side["samples"])
        print("MOUNT %s curve=%s firstBodyAboveShell=%s finalBody=%s form=%s"
              % (label, curve, side["mount"]["firstBodySample"], side["samples"][-1]["body"],
                 side["samples"][-1]["form"]))
    ref_late = [s["atMs"] for s in ref["samples"] if s["body"] <= 2]
    ref_final = ref["samples"][-1]["body"]
    ref_full = next((s["atMs"] for s in ref["samples"] if s["body"] == ref_final), None)
    if ref_late and ref_final > 2:
        print("LATE_MOUNT ref body<=2 at %s ms, first node above the shell at %s ms, the settled count of %d "
              "reached at %s ms: a reference sample taken before that point measures a partial page, so the "
              "port must not be blamed for the delta - and a fixed settle inside the window is a race, not a "
              "wait"
              % (",".join(str(v) for v in ref_late),
                 next(s["atMs"] for s in ref["samples"] if s["body"] > 2), ref_final, ref_full))

    pb, rb = port["samples"][-1]["bodyHist"], ref["samples"][-1]["bodyHist"]
    print("BODY_TOTAL port=%d ref=%d delta=%d"
          % (port["samples"][-1]["body"], ref["samples"][-1]["body"],
             port["samples"][-1]["body"] - ref["samples"][-1]["body"]))
    print("BODY_HIST " + " | ".join(
        "%s %+d (%d ref vs %d port)" % (tag, pb.get(tag, 0) - rb.get(tag, 0), rb.get(tag, 0), pb.get(tag, 0))
        for tag in sorted(set(pb) | set(rb), key=lambda t: (-(rb.get(t, 0) - pb.get(t, 0)), t))))

    p_chain = chain_to_form(port["outline"])
    r_chain = chain_to_form(ref["outline"])
    print("CHAIN_TO_FORM port=%s wrappers=%d" % (p_chain, p_chain.count("/") - 1))
    print("CHAIN_TO_FORM ref =%s wrappers=%d" % (r_chain, r_chain.count("/") - 1))

    p_land = [row for row in port["outline"] if is_landmark(row)]
    r_land = [row for row in ref["outline"] if is_landmark(row)]
    keep = shared_tokens(p_land, r_land)
    p_index, r_index = {}, {}
    for row in p_land:
        p_index.setdefault(landmark_key(row, keep), []).append(row)
    for row in r_land:
        r_index.setdefault(landmark_key(row, keep), []).append(row)
    keys = sorted(set(p_index) | set(r_index))
    missing = 0
    bundler = 0
    geometry_diffs = 0
    for tag, text in keys:
        p_rows, r_rows = p_index.get((tag, text), []), r_index.get((tag, text), [])
        if len(p_rows) != len(r_rows):
            if tag == "SCRIPT":
                # Trunk injects its wasm loader at the end of <body>; that is a build fact, not a rendered
                # component, so it is counted apart instead of filing a per-page divergence.
                bundler += 1
                print("BUNDLER_NODE %s text=%r port=%d ref=%d" % (tag, text, len(p_rows), len(r_rows)))
            else:
                missing += 1
                print("LANDMARK_MISSING %s text=%r port=%d ref=%d" % (tag, text, len(p_rows), len(r_rows)))
            continue
        for left, right in zip(p_rows, r_rows):
            if geometry(left) != geometry(right):
                geometry_diffs += 1
                print("LANDMARK_GEOMETRY %s text=%r port=%s ref=%s" % (tag, text, geometry(left), geometry(right)))
    print("LANDMARKS port=%d ref=%d kinds=%d real_missing=%d bundler_only=%d geometry_diffs=%d"
          % (len(p_land), len(r_land), len(keys), missing, bundler, geometry_diffs))

    p_anon = sum(1 for r in port["outline"] if r["tag"].upper() == "DIV" and not r["text"])
    r_anon = sum(1 for r in ref["outline"] if r["tag"].upper() == "DIV" and not r["text"])
    print("ANON_DIV port=%d ref=%d delta=%d" % (p_anon, r_anon, p_anon - r_anon))
    # A wrapper that carries no class and no text renders nothing of its own, so an unstyled wrapper in
    # the reference is a code-organisation fact the port does not have to copy.
    def painted(side, label):
        inert = 0
        visible = []
        for row in side["outline"]:
            if row["tag"].upper() != "DIV" or row["text"]:
                continue
            paint = row.get("paint") or {}
            if paint.get("bg", "rgba(0, 0, 0, 0)") not in ("rgba(0, 0, 0, 0)", "transparent") \
                    or paint.get("image") or paint.get("shadow") \
                    or paint.get("border", "0px") not in ("0px", ""):
                visible.append("%s %s %s bg=%s image=%s shadow=%s border=%s"
                               % (label, row["path"], geometry(row), paint.get("bg"),
                                  paint.get("image") or "-", paint.get("shadow") or "-",
                                  paint.get("border")))
            else:
                inert += 1
        return inert, visible

    p_inert, p_visible = painted(port, "PORT")
    r_inert, r_visible = painted(ref, "REF")
    print("ANON_DIV_INERT port=%d ref=%d painted port=%d ref=%d"
          % (p_inert, r_inert, len(p_visible), len(r_visible)))
    for row in p_visible + r_visible:
        print("PAINTED_WRAPPER %s" % row)
    for tag, note in (("SCRIPT", "bundler-injected in <body>, not a rendered component"),
                      ("LINK", "lives in <head>, outside the body census")):
        if pb.get(tag, 0) != rb.get(tag, 0):
            print("TAG_NOTE %s port=%d ref=%d -> %s" % (tag, pb.get(tag, 0), rb.get(tag, 0), note))
    print("VERDICT %s anon_div_delta=%d landmark_geometry_diffs=%d landmark_count_mismatch=%d body_delta=%d"
          % ("landmark-shape-equal" if missing == 0 else "landmark-shape-divergent",
             p_anon - r_anon, geometry_diffs, missing,
             port["samples"][-1]["body"] - ref["samples"][-1]["body"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
