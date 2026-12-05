#!/usr/bin/env python3
"""Enumerate the reference's keyboard shortcut registry from its shipped bundle.

Reads every /assets/*.js chunk fetched under /tmp/cc-hk/chunks/ and extracts
the `keys:` argument of every `useHotkeys` / `useGlobalHotkeys` /
`useHotkeysOnFocusedElement` call, expands ts-key-enum references (`Key.Enter`,
`Key.Shift+Key.Tab`, …) to their literal values, then merges per unique combo
so a batch can diff the registry against the port's own SHORTCUT_GROUPS.
"""
import json, re, sys, os, collections

KEY_MAP = {
    "Enter": "Enter",
    "Escape": "Escape",
    "Tab": "Tab",
    "Shift": "Shift",
    "Control": "Ctrl",
    "Meta": "Meta",
    "Alt": "Alt",
    "ArrowUp": "ArrowUp",
    "ArrowDown": "ArrowDown",
    "ArrowLeft": "ArrowLeft",
    "ArrowRight": "ArrowRight",
    "Backspace": "Backspace",
    "Delete": "Delete",
    "Space": " ",
}

def expand(token: str) -> str | None:
    """Turn a single combo token into a canonical form.

    Handles:
      - "x"                                    → "x"
      - `Shift+Tab`                            → "Shift+Tab"
      - `${Ot.Key.Control}+${Ot.Key.Enter}`    → "Ctrl+Enter"
      - "ctrl+Enter,meta+Enter"                → split by caller
    """
    token = token.strip()
    if not token:
        return None
    def resolve_enum(m):
        name = m.group(1)
        return KEY_MAP.get(name, name)
    # 1) ${...Key.Name} → canonical name
    t = re.sub(r"\$\{[A-Za-z_$][A-Za-z0-9_$]*\.Key\.([A-Za-z]+)\}", resolve_enum, token)
    # 2) X.Key.Name (bare) → canonical name
    t = re.sub(r"[A-Za-z_$][A-Za-z0-9_$]*\.Key\.([A-Za-z]+)", resolve_enum, t)
    # 3) any remaining ${...} template marker
    t = re.sub(r"\$\{[^}]+\}", "", t)
    t = t.replace("`", "").strip()
    # 4) normalize modifier case (ctrl→Ctrl, meta→Meta, cmd→Meta, shift→Shift, alt→Alt)
    for src, dst in [("meta","Meta"),("cmd","Meta"),("command","Meta"),("super","Meta"),
                     ("ctrl","Ctrl"),("control","Ctrl"),("shift","Shift"),("alt","Alt"),
                     ("option","Alt"),("mod","Mod")]:
        t = re.sub(rf"\b{src}\b", dst, t, flags=re.IGNORECASE)
    # 5) skip noise
    if not t or t in ("keys","e.toLowerCase()","O","Y","*","...") or t.startswith("..."):
        return None
    return t

def canonical(combo: str) -> str:
    parts = [expand(p) for p in combo.split("+")]
    cleaned = [p for p in parts if p]
    if not cleaned or any(len(p) > 20 for p in cleaned):
        return ""
    return "+".join(cleaned)

def main(chunks_dir="/tmp/cc-hk/chunks"):
    if not os.path.isdir(chunks_dir):
        print(f"missing {chunks_dir}", file=sys.stderr); return 2
    per_chunk = collections.Counter()      # chunk -> # registrations
    registry = collections.defaultdict(lambda: {"combos": set(), "chunks": set()})
    total_calls = 0
    key_re = re.compile(r"\bkeys\s*:\s*(\[[^\]]*\]|\"[^\"]*\"|`[^`]*`)")
    for name in sorted(os.listdir(chunks_dir)):
        if not name.endswith(".js"): continue
        with open(os.path.join(chunks_dir, name), "r", encoding="utf-8", errors="ignore") as fh:
            text = fh.read()
        # Only count files that actually import the wrapper or react-hotkeys.
        imports_hotkey = (
            "useGlobalHotkeys-D5FpcE-c" in text
            or "useHotkeysOnFocusedElement-DoQKaZaa" in text
            or "react-hotkeys-hook.esm" in text
        )
        for m in key_re.finditer(text):
            raw = m.group(1)
            # Normalize the raw arg into combo tokens (comma-separated inside an array, or a single string)
            if raw.startswith("["):
                inner = raw[1:-1]
                tokens = re.split(r",(?![^\[]*\])", inner)  # commas not inside nested brackets
            else:
                tokens = [raw]
            for tk in tokens:
                tk = tk.strip().strip('"').strip("'").strip("`")
                if not tk or tk in ("*", "e.toLowerCase()"):
                    continue
                # Split multi-combo strings like "ctrl+Enter,meta+Enter"
                for combo in tk.split(","):
                    c = canonical(combo)
                    if not c: continue
                    registry[c]["combos"].add(c)
                    registry[c]["chunks"].add(name)
                    total_calls += 1
        per_chunk[name] = per_chunk.get(name, 0)
    print(f"bundle: /tmp/cc-hk/chunks")
    print(f"chunks scanned: {sum(1 for n in os.listdir(chunks_dir) if n.endswith('.js'))}")
    print(f"registry total key: sites: {total_calls}")
    print(f"unique combos: {len(registry)}")
    out = {
        "bundle": "reference twenty-ref :3001 assets (2.61.0 shipped)",
        "chunksScanned": sum(1 for n in os.listdir(chunks_dir) if n.endswith(".js")),
        "registrationSites": total_calls,
        "uniqueCombos": sorted(registry.keys()),
        "combosByChunk": {combo: sorted(info["chunks"]) for combo, info in registry.items()},
    }
    with open("/tmp/cc-hk/ref-hotkey-registry.json", "w") as fh:
        json.dump(out, fh, indent=2)
    print(f"\nwrote /tmp/cc-hk/ref-hotkey-registry.json")
    print("\n--- unique combos ---")
    for c in sorted(registry.keys()):
        chunks = sorted(registry[c]["chunks"])
        print(f"  {c:44s} chunks={len(chunks):2d}  sample={chunks[0] if chunks else '-'}")

if __name__ == "__main__":
    sys.exit(main() or 0)
