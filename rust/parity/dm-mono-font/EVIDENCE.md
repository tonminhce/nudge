# DM Mono vendoring — AI settings-leaf code tokens

Closes open task 3 of the "Live settings-leaf measurement (2026-12-01,
settings-leaves-rest lane)" section in `rust/UI_PARITY.md`.

## Problem

The AI settings leaf renders its code block through a Monaco-style editor whose
tokens use `font-family: "DM Mono", Menlo, Monaco, "Courier New", monospace`
(`crates/front-app/assets/settings-leaf.css:1856` and `:1868`, driven by the
`--t-code-font-family` token = `DM Mono`, `crates/front-ui/src/tokens/generated.rs:250`).
Only Inter was vendored (`assets/fonts/inter-400/500/600.woff2`), so on this port
the tokens fell back to the system monospace. The reference glyph box for a code
token measures `h:16` while the fallback measured `h:14` (~1px shorter box, near
identical monospaced advance).

## Source of the font

Twenty declares DM Mono via `@fontsource/dm-mono` (package.json `^5.2.7`);
`twenty-front/src/index.tsx` imports `400.css` and `500.css`. The pinned
`twenty-2610` checkout has no `node_modules`, so the exact bytes were taken from
the running reference app (plain read-only `GET` of the static asset — nothing
written to the reference). Reference `@font-face` block (from
`http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/assets/index-CU0Df6zP.css`):

```
font-family: DM Mono; font-style: normal; font-display: swap; font-weight: 400 | 500
src: dm-mono-latin-ext-*.woff2, dm-mono-latin-*.woff2
```

Vendored the **latin** subset at both weights, matching the repo's existing
convention (our `inter-400.woff2` is byte-identical to the reference's
`inter-latin-400-normal.woff2`, sha `8909904ab6…`):

| file | reference source URL | bytes | sha256 |
|---|---|---|---|
| `assets/fonts/dm-mono-400.woff2` | `/assets/dm-mono-latin-400-normal-4GdczIuU.woff2` | 14820 | `e1896b13b2b1bb112fac2f9571bd6c40e118746e77a4511edbf43fbb41bf3e1e` |
| `assets/fonts/dm-mono-500.woff2` | `/assets/dm-mono-latin-500-normal-DRMDZjhP.woff2` | 14988 | `9964608a849396bd00c4bfd7034afe03486469dcf20b4f6b8cbdfdd310369951` |

## Change

`crates/front-app/assets/style.css:4-5` — two `@font-face` rules added next to
the Inter declarations, family name `"DM Mono"`, weights 400 and 500,
`font-style: normal`, `font-display: swap`, exactly mirroring the reference.
No Rust source touched; `--t-code-font-family` (already `DM Mono`) resolves to
the new family by name (quotes/case irrelevant to font matching).

## Measurement (headless Chrome for Testing 158, same engine both sides)

`capture.mjs` renders a token span `font: 400 12px/18px "DM Mono", Menlo, Monaco,
"Courier New", monospace` over `"mcpServers"` in three states; the reference
target is `reference-live-probe.json` (read-only on-origin probe).

| state | glyph box h | run width | advance/char |
|---|---|---|---|
| reference (live) | **16** | 86.406 | 7.201 |
| after — vendored DM Mono | **16** | 86.406 | 7.201 |
| before — fallback (no @font-face) | 14 | 86.703 | 7.225 |

The vendored bytes are sha-identical to the reference's, so `after` reproduces the
reference token exactly: box height 14 → 16, advance 7.20px/char. `perCharWidthDMMono`
in `capture.json` confirms monospaced 7.203px for `{ " m p S` (reference single-char
`{` = 7.203).

## Method note / open

The `after`/`before` numbers come from a self-contained page that loads the exact
vendored woff2 bytes and the exact token style copied from the reference capture —
not from a rebuilt WASM bundle. A full `trunk build` was not run because this
worktree's `rust/target` is cold (asset-only change; the wasm binary is unchanged)
and a cold WASM compile is costly. Trunk emits these two `@font-face` lines
verminified and copies `assets/fonts` verbatim (`index.html:81` `copy-dir`), so
the served bundle equals the page measured here. A live app end-to-end capture on
the rebuilt bundle can re-confirm if desired.
