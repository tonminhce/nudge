// Diff two capture JSONs (reference vs port) for one theme into a per-behavior table.
// Usage: node diff.mjs --ref <ref.json> --port <port.json> --out <pair.json> --md <pair.md> --theme light
import { readFileSync, writeFileSync } from 'node:fs';

const args = Object.fromEntries(process.argv.slice(2).reduce((pairs, token, index, list) => {
  if (token.startsWith('--')) {
    const eq = token.indexOf('=');
    if (eq >= 0) pairs.push([token.slice(2, eq), token.slice(eq + 1)]);
    else { const next = list[index + 1]; pairs.push([token.slice(2), next && !next.startsWith('--') ? next : 'true']); }
  }
  return pairs;
}, []));
const ref = JSON.parse(readFileSync(args.ref, 'utf8'));
const port = JSON.parse(readFileSync(args.port, 'utf8'));
const THEME = args.theme ?? '?';

const num = (s) => (s && typeof s.median === 'number' ? s.median : null);
const px = (v) => (v === null || v === undefined ? 'n/a' : `${Math.round(v * 100) / 100}px`);
const ms = (s) => (s && typeof s.median === 'number' ? `${s.median}ms [${s.min}–${s.max}, sd ${s.sd}]` : (s && s.n ? 'n/a' : 'n/a'));
const str = (v) => (v === null || v === undefined ? 'n/a' : String(v));
const firstFacet = (b) => (b && b.reps ? (b.reps.map((r) => r.facet).find((f) => f && f.found) || null) : null);

function cmpPanel(name, R, P) {
  const rows = [];
  const push = (k, rv, pv, kind) => {
    let delta = null;
    if (kind === 'px' && typeof rv === 'number' && typeof pv === 'number') delta = Math.round((pv - rv) * 100) / 100;
    rows.push({ key: k, ref: rv, port: pv, kind, delta });
  };
  const rf = firstFacet(R), pf = firstFacet(P);
  push('present', `${R?.reps?.filter((r) => r.facet && r.facet.found).length ?? 0}/${R?.reps?.length ?? 0}`, `${P?.reps?.filter((r) => r.facet && r.facet.found).length ?? 0}/${P?.reps?.length ?? 0}`, 'count');
  push('enter settle ms', ms(R?.settleMs), ms(P?.settleMs), 'ms');
  push('exit removed ms', ms(R?.removedMs), ms(P?.removedMs), 'ms');
  push('rect w px', px(num(R?.rect?.w)), px(num(P?.rect?.w)), 'num');
  push('rect h px', px(num(R?.rect?.h)), px(num(P?.rect?.h)), 'num');
  push('rect x px', px(num(R?.rect?.x)), px(num(P?.rect?.x)), 'num');
  const rk = rf?.panelStyleKeys ?? {}, pk = pf?.panelStyleKeys ?? {};
  push('radius', str(rk.radius), str(pk.radius), 'str');
  push('background', str(rk.bg), str(pk.bg), 'str');
  push('box-shadow', str(rk.shadow), str(pk.shadow), 'str');
  push('position', str(rk.position), str(pk.position), 'str');
  push('z-index', str(rk.zIndex), str(pk.zIndex), 'str');
  push('panel transition', str(rk.transition), str(pk.transition), 'str');
  push('panel transform', str(rk.transform), str(pk.transform), 'str');
  const rback = rf?.backdrop?.style ?? {}, pback = pf?.backdrop?.style ?? {};
  push('backdrop present', rf?.backdrop ? 'yes' : 'no', pf?.backdrop ? 'yes' : 'no', 'str');
  push('backdrop bg', str(rback['background-color']), str(pback['background-color']), 'str');
  push('backdrop transition', str(rback['transition-duration']), str(pback['transition-duration']), 'str');
  const rA = (rf?.animsAll || []).map((a) => `${a.target || '?'}:${a.duration ?? '?'}ms/${a.easing}`).slice(0, 3).join(', ');
  const pA = (pf?.animsAll || []).map((a) => `${a.target || '?'}:${a.duration ?? '?'}ms/${a.easing}`).slice(0, 3).join(', ');
  push('active animations', rA || 'none', pA || 'none', 'str');
  push('focus inside', rf?.focus ? (rf.focus.inside ? 'yes:' + rf.focus.tag : 'no:' + rf.focus.tag) : 'none', pf?.focus ? (pf.focus.inside ? 'yes:' + pf.focus.tag : 'no:' + pf.focus.tag) : 'none', 'str');
  push('itemCount', R?.reps?.[0]?.facet?.itemCount ?? null, P?.reps?.[0]?.facet?.itemCount ?? null, 'num');
  const r0 = rf?.items?.[0]?.style ?? {}, p0 = pf?.items?.[0]?.style ?? {};
  push('item radius', str(r0['border-radius']), str(p0['border-radius']), 'str');
  push('item height', px(rf?.items?.[0]?.rect?.h), px(pf?.items?.[0]?.rect?.h), 'num');
  return { behavior: name, rows };
}

function cmpFocus(name, R, P) {
  const rr = (R?.samples || []).filter(Boolean)[0] || {};
  const pr = (P?.samples || []).filter(Boolean)[0] || {};
  const rows = [];
  const push = (k, a, b) => rows.push({ key: k, ref: str(a), port: str(b) });
  push('outline-width', rr.focusRing?.outlineWidth, pr.focusRing?.outlineWidth);
  push('outline-style', rr.focusRing?.outlineStyle, pr.focusRing?.outlineStyle);
  push('outline-color', rr.focusRing?.outlineColor, pr.focusRing?.outlineColor);
  push('outline-offset', rr.focusRing?.outlineOffset, pr.focusRing?.outlineOffset);
  push('box-shadow', (rr.focusRing?.boxShadow || '').slice(0, 90), (pr.focusRing?.boxShadow || '').slice(0, 90));
  push('cursor', rr.focusRing?.cursor, pr.focusRing?.cursor);
  push('transition', rr.focusRing?.transition, pr.focusRing?.transition);
  return { behavior: name, rows };
}

function cmpDrag(name, R, P) {
  const rd = R?.drag || {}, pd = P?.drag || {};
  const rows = [];
  const push = (k, a, b) => rows.push({ key: k, ref: str(a), port: str(b) });
  push('header found', rd.headerCss ? 'yes' : (rd === 'no-header' ? 'no' : '?'), pd.headerCss ? 'yes' : (pd === 'no-header' ? 'no' : '?'));
  push('header cursor', rd.headerCss?.cursor, pd.headerCss?.cursor);
  push('header user-select', rd.headerCss?.userSelect, pd.headerCss?.userSelect);
  push('drag ghosts count', (rd.ghosts || []).length, (pd.ghosts || []).length);
  push('ghost0 class', rd.ghosts?.[0]?.cls, pd.ghosts?.[0]?.cls);
  push('ghost0 rect', JSON.stringify(rd.ghosts?.[0]?.rect), JSON.stringify(pd.ghosts?.[0]?.rect));
  push('ghost0 transition', rd.headerCss?.transition, pd.headerCss?.transition);
  return { behavior: name, rows };
}

function cmpToast(name, R, P) {
  const rows = [];
  const push = (k, a, b) => rows.push({ key: k, ref: str(a), port: str(b) });
  const rf = R?.reps?.find((r) => r.toast)?.toast, pf = P?.reps?.find((r) => r.toast)?.toast;
  push('toast viewport nodes', rf?.viewport ?? 0, pf?.viewport ?? 0);
  push('toast item nodes', rf?.items ?? 0, pf?.items ?? 0);
  push('viewport position', rf?.sample?.[0]?.pos, pf?.sample?.[0]?.pos);
  push('viewport transition', rf?.sample?.[0]?.transition, pf?.sample?.[0]?.transition);
  return { behavior: name, rows };
}

const PANELS = ['command-menu', 'side-panel', 'add-column-dialog'];
const FOCUS = ['focus-cursor'];
const DRAG = ['drag-column'];
const TOAST = ['toast-inapp'];

const all = new Set([...Object.keys(ref.behaviors || {}), ...Object.keys(port.behaviors || {})]);
const sections = [];
for (const name of all) {
  const R = (ref.behaviors || {})[name];
  const P = (port.behaviors || {})[name];
  let sec;
  if (PANELS.includes(name)) sec = cmpPanel(name, R, P);
  else if (FOCUS.includes(name)) sec = cmpFocus(name, R, P);
  else if (DRAG.includes(name)) sec = cmpDrag(name, R, P);
  else if (TOAST.includes(name)) sec = cmpToast(name, R, P);
  else sec = cmpPanel(name, R, P);
  sections.push(sec);
}

writeFileSync(args.out ?? `${args.theme}-pair.json`, JSON.stringify({ theme: THEME, ref: ref.meta, port: port.meta, sections }, null, 2));

if (args.md) {
  let md = `# app-behavior pair — theme: ${THEME}\n\n`;
  md += `- reference: ${ref.meta.origin} scheme=${ref.meta.scheme}\n- port: ${port.meta.origin} scheme=${port.meta.scheme}\n- reps=${ref.meta.reps} viewport=${JSON.stringify(ref.meta.viewport)}\n\n`;
  for (const sec of sections) {
    md += `## ${sec.behavior}\n\n| property | reference | port | Δ |\n|---|---|---|---|\n`;
    for (const r of sec.rows) md += `| ${r.key} | ${r.ref} | ${r.port} | ${r.delta !== undefined && r.delta !== null ? r.delta : (String(r.ref) === String(r.port) ? '=' : '≠')} |\n`;
    md += `\n`;
  }
  writeFileSync(args.md, md);
}
const outName = args.out ?? `${args.theme}-pair.json`;
console.log(`wrote ${outName}${args.md ? ' + ' + args.md : ''}`);
for (const sec of sections) {
  console.log(`\n### ${sec.behavior}`);
  for (const r of sec.rows) console.log(`  ${r.key.padEnd(20)} ref=${r.ref} | port=${r.port}`);
}
