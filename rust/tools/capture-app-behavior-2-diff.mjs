#!/usr/bin/env node
// Turns the two-sided captures written by capture-app-behavior-2.mjs into numeric deltas.
// Read-only over the capture tree: writes <scenario>/<scenario>-summary.txt, <scenario>/<scenario>-compare.json
// and _INDEX.txt. Never touches product code.
import { execSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync, readdirSync } from 'node:fs';
import { join, dirname, basename } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const args = {};
for (let i = 0; i < argv.length; i += 1) {
  if (argv[i].startsWith('--')) {
    const k = argv[i].slice(2);
    args[k] = argv[i + 1] && !argv[i + 1].startsWith('--') ? argv[++i] : true;
  }
}
const ROOT = args.root ?? join(HERE, '..', 'parity', 'app-behavior-2');
const SCENARIOS = (args.scenarios ?? 'command-menu,modal,side-panel,drag,focus,toast').split(',').map((s) => s.trim()).filter(Boolean);
const THEMES = (args.themes ?? 'light,dark').split(',').map((s) => s.trim()).filter(Boolean);
const SIDES = ['ref', 'port'];

// Properties that decide the visual answer for an overlay, per the capture brief.
const KEY_PROPS = [
  'position', 'z-index', 'inset', 'top', 'right', 'bottom', 'left',
  'width', 'height', 'max-width', 'max-height', 'min-width', 'min-height',
  'margin', 'padding', 'gap', 'display', 'flex-direction', 'align-items', 'justify-content',
  'border', 'border-radius', 'box-shadow', 'background-color', 'background', 'color',
  'font-size', 'font-weight', 'line-height', 'opacity', 'transform', 'filter', 'backdrop-filter',
  'transition-property', 'transition-duration', 'transition-timing-function',
  'animation-name', 'animation-duration', 'animation-timing-function', 'outline-width', 'outline-style',
  'overflow', 'pointer-events', 'cursor',
];

const KEY_ATTRS = ['role', 'aria-modal', 'aria-label', 'aria-labelledby', 'tabindex', 'data-state', 'aria-roledescription', 'data-click-outside-id'];

const r2 = (n) => (typeof n === 'number' ? Math.round(n * 100) / 100 : n);
const parseMaybe = (v) => {
  if (typeof v !== 'string') return v ?? null;
  try {
    return JSON.parse(v);
  } catch {
    return v;
  }
};
const px = (v) => (v === undefined || v === null ? '-' : String(v));
const num = (v) => {  if (v === undefined || v === null) return null;
  const m = String(v).match(/-?\d+(\.\d+)?/);
  return m ? Number(m[0]) : null;
};

const sideFile = (label, theme) => (label === 'port' ? 'port' : 'ref') + '-' + theme;

// Ledger #262: a numeric pair only means something when both legs record when they were taken and which
// checkout they were taken from. Without it a stale capture reads exactly like an improvement.
const SKEW_LIMIT_S = 6 * 3600;

function provOf(obj) {
  const m = (obj && obj.meta) || {};
  return { at: m.at ?? null, sha: m.sha ?? null, shaSource: m.shaSource ?? null, origin: m.origin ?? null, tool: m.tool ?? null };
}

let tipCache;
function portTipSha() {
  if (tipCache === undefined) {
    let v = null;
    try {
      const out = execSync('git rev-parse --short=8 HEAD', { cwd: HERE, encoding: 'utf8' }).trim();
      if (/^[0-9a-f]{7,8}$/.test(out)) v = out;
    } catch (e) {
      v = null;
    }
    tipCache = v;
  }
  return tipCache;
}

function provVerdict(ref, port) {
  const tip = portTipSha();
  const reasons = [];
  if (!ref.at || !port.at || !port.sha) reasons.push('PROVENANCE_MISSING');
  if (port.sha && tip && port.sha !== tip) reasons.push('STALE_PORT_SHA');
  if (ref.sha && port.sha && ref.sha !== port.sha) reasons.push('LEG_SHA_DISAGREE');
  const a = Date.parse(ref.at || '');
  const b = Date.parse(port.at || '');
  const skewS = Number.isFinite(a) && Number.isFinite(b) ? Math.round(Math.abs(b - a) / 1000) : null;
  if (skewS !== null && skewS > SKEW_LIMIT_S) reasons.push('PAIR_SKEW');
  let verdict = reasons[0] || 'UNVERIFIED';
  if (!reasons.length && tip && port.sha === tip) verdict = 'FRESH';
  return { ref, port, portTipSha: tip, skewS, reasons, verdict };
}

function provLine(p) {
  const leg = (x) => `sha=${x.sha || '-'} at=${x.at || '-'} origin=${x.origin || '-'}`;
  return `provenance: ref{${leg(p.ref)}} port{${leg(p.port)}} tip=${p.portTipSha || '-'} skew=${p.skewS ?? '-'}s verdict=${p.verdict}${p.verdict === 'FRESH' ? '' : ' (' + (p.reasons.join(',') || 'tip sha unavailable') + ')'}`;
}


function load(scenario, file) {
  const p = join(ROOT, scenario, file);
  if (!existsSync(p)) return null;
  try {
    return JSON.parse(readFileSync(p, 'utf8'));
  } catch (e) {
    return { __error: `${e.message}` };
  }
}

function bestRep(reps) {
  // Prefer the rep whose opened step actually found the overlay; ties fall back to the first.
  const usable = (reps || []).filter((r) => (r.steps || []).some((s) => s.label === 'opened' && s.found));
  return usable[0] || (reps || [])[0] || null;
}

function firstStep(rep, label) {
  return ((rep && rep.steps) || []).find((s) => s.label === label) || null;
}

// Ops that are not record/view/settings writes: subscription plumbing, telemetry and the auth handshake.
const NON_DATA_OPS = /^(AddQueryToEventStream|RemoveQueryFromEventStream|OnEventSubscription|TrackAnalytics|CheckUserExists|GetLoginTokenFromCredentials|getAuthTokensFromLoginToken|EmailPasswordResetLink|SignIn|SignUp|RevakeToken|RevokeToken|logout)/i;
const READ_OP = /^(find|get|aggregate|search|count|is|has|check|view|resolve|core|m|public|object|remote)/i;

function classifyOp(op) {
  if (NON_DATA_OPS.test(op)) return 'auth-or-telemetry';
  if (READ_OP.test(op)) return 'read';
  return 'candidate-write';
}

const UNITLESS_PROPS = new Set(['z-index', 'opacity', 'font-weight', 'order', 'flex-grow', 'flex-shrink', 'zoom']);
// A unitless property must never be reported with a px suffix.
const deltaText = (prop, d) => (d === null || d === undefined ? '' : ` delta=${d}${UNITLESS_PROPS.has(prop) ? '' : 'px'}`);

// Nodes are only comparable across sides when they carry the same visible text: hashed class names differ by construction.
// The tag is tried first but is not required - Twenty renders a label in a div where the port renders a span, and that
// difference belongs in the report as a finding, not as a lost pairing.
function matchNodes(refNodes, portNodes) {
  const used = new Set();
  const portByTagText = new Map();
  const portByText = new Map();
  for (const n of portNodes || []) {
    const t = n.text || '';
    if (!t) continue;
    const tk = `${n.tag}|${t}`;
    if (!portByTagText.has(tk)) portByTagText.set(tk, n);
    if (!portByText.has(t)) portByText.set(t, n);
  }
  const pairs = [];
  for (const n of refNodes || []) {
    const t = n.text || '';
    if (!t) continue;
    const exact = portByTagText.get(`${n.tag}|${t}`);
    const loose = exact ? null : portByText.get(t);
    const m = exact || loose;
    if (!m || used.has(m)) continue;
    used.add(m);
    let diff = 0;
    let checked = 0;
    const props = [];
    for (const p of KEY_PROPS) {
      const a = px((n.style || {})[p]);
      const b = px((m.style || {})[p]);
      if (a === '-' && b === '-') continue;
      checked += 1;
      const na = num(a);
      const nb = num(b);
      const equal = a === b || (na !== null && nb !== null && na === nb);
      if (!equal) {
        diff += 1;
        props.push({ prop: p, ref: a, port: b, deltaPx: na !== null && nb !== null ? r2(nb - na) : null });
      }
    }
    pairs.push({ label: t.slice(0, 24), refTag: n.tag, portTag: m.tag, tagMatches: Boolean(exact), refCls: n.cls, portCls: m.cls, checked, diff, props: props.slice(0, 10), rectDelta: n.rect && m.rect ? { x: r2(m.rect.x - n.rect.x), y: r2(m.rect.y - n.rect.y), w: r2(m.rect.w - n.rect.w), h: r2(m.rect.h - n.rect.h) } : null });
  }
  return pairs;
}

function treeShape(dom) {
  const nodes = dom && Array.isArray(dom.nodes) ? dom.nodes : null;
  if (!nodes || !nodes.length) return null;
  const tags = {};
  let maxDepth = 0;
  let interactive = 0;
  let textNodes = 0;
  for (const n of nodes) {
    tags[n.tag] = (tags[n.tag] || 0) + 1;
    if (typeof n.d === 'number' && n.d > maxDepth) maxDepth = n.d;
    if (['button', 'a', 'input', 'select', 'textarea'].includes(n.tag) || (n.attrs && n.attrs.tabindex === '0')) interactive += 1;
    if (n.text && n.text.trim()) textNodes += 1;
  }
  return { count: nodes.length, maxDepth, interactive, textNodes, tags };
}

function sideBlock(scenario, side, theme) {
  const sum = load(scenario, `${side}-${theme}-dom-summary.json`);
  const tim = load(scenario, `${side}-${theme}-timing.json`);
  const wire = load(scenario, `${side}-${theme}-wire.json`);
  const out = { side, theme, present: Boolean(sum), files: {}, prov: provOf(sum) };
  for (const [k, v] of Object.entries({ sum, tim, wire })) out.files[k] = `${side}-${theme}-${k === 'sum' ? 'dom-summary' : k}.json`;
  if (!sum) return out;
  const rep = bestRep(sum.steps);
  out.rep = rep ? rep.rep : null;
  out.repError = rep ? rep.error || null : null;
  out.trigger = rep ? rep.trigger : null;
  out.appearedMs = rep ? rep.appearedMs : null;
  out.settle = rep ? rep.settle || null : null;
  out.waitDiag = rep ? rep.waitDiag || null : null;
  out.firstDetectedMs = rep ? rep.firstDetectedMs ?? null : null;
  out.settleGateMs = rep ? rep.settleGateMs ?? null : null;
  out.triggerMs = rep ? rep.triggerMs ?? null : null;
  out.closeHow = rep ? rep.closeHow : null;
  out.topNode = rep ? rep.topNode || null : null;
  out.newNodeCount = rep ? rep.newNodeCount ?? ((rep.newNodes || []).length) : null;
  out.headerOrderBefore = parseMaybe(rep ? rep.headerOrderBefore ?? (rep.trigger && rep.trigger.headerOrderBefore) : null);
  out.headerOrderAfter = parseMaybe(rep ? rep.headerOrderAfter : null);
  out.sel = sum.sel;
  out.route = sum.route || null;
  out.routes = sum.routes || null;
  out.shapeCounts = sum.landedShapeCounts || null;
  out.timingPath = sum.timingPath || null;
  out.recordMode = sum.recordMode || null;
  out.routeOk = sum.routeOk !== false;
  out.landedUrls = sum.landedUrls || null;
  out.offRoute = sum.offRoute || null;
  out.capSources = [...new Set((sum.steps || []).map((s) => s.capSource).filter(Boolean))];
  out.behindList = rep ? rep.behindList || null : null;
  for (const label of ['opened', 'closing', 'closed']) {
    const st = firstStep(rep, label);
    out[label] = st ? { found: st.found, nodeCount: st.nodeCount, rect: st.rect, attrs: st.attrs, style: st.style, focus: st.focus ? { tag: st.focus.tag, cls: st.focus.cls, attrs: st.focus.attrs, insideOverlay: st.focus.insideOverlay, ring: st.focus.ring } : null, transition: st.transition } : null;
  }
  const dom = load(scenario, `${side}-${theme}-dom-opened.json`);
  out.shape = treeShape(dom);
  out.nodes = dom && Array.isArray(dom.nodes)
    ? dom.nodes.map((n) => ({ tag: n.tag, cls: n.cls, text: (n.text || '').replace(/\s+/g, ' ').trim(), d: n.d, rect: n.rect, style: n.style }))
    : [];
  const t = ((tim && tim.timing) || []).find((x) => x.rep === (out.rep ?? 0)) || ((tim && tim.timing) || [])[0] || null;
  out.timing = t;
  out.wireCount = 0;
  out.wireOps = [];
  out.wireMutations = [];
  if (wire && Array.isArray(wire.wire)) {
    for (const w of wire.wire) {
      const entries = w.entries || [];
      out.wireCount += entries.length;
      for (const e of entries) {
        for (const op of e.ops || []) {
          out.wireOps.push(op);
          if (classifyOp(op) === 'candidate-write') out.wireMutations.push({ op, phase: e.phase, path: e.path });
        }
      }
    }
    out.wireOps = [...new Set(out.wireOps)];
  }
  return out;
}

function diffStyle(a, b) {
  const rows = [];
  const keys = new Set([...Object.keys((a && a.style) || {}), ...Object.keys((b && b.style) || {})]);
  let same = 0;
  let compared = 0;
  for (const k of KEY_PROPS) {
    if (!keys.has(k)) continue;
    const va = px(((a && a.style) || {})[k]);
    const vb = px(((b && b.style) || {})[k]);
    compared += 1;
    if (va === vb) {
      same += 1;
      continue;
    }
    // A raw string mismatch on a length is only a delta if the numbers differ.
    const na = num(va);
    const nb = num(vb);
    if (na !== null && nb !== null && na === nb) {
      same += 1;
      continue;
    }
    rows.push({ prop: k, ref: va, port: vb, deltaPx: na !== null && nb !== null ? r2(nb - na) : null });
  }
  return { compared, same, differing: rows };
}

function diffAttrs(a, b) {
  const rows = [];
  for (const k of KEY_ATTRS) {
    const va = (a && a.attrs && a.attrs[k]);
    const vb = (b && b.attrs && b.attrs[k]);
    if (va === undefined && vb === undefined) continue;
    if (String(va ?? '') === String(vb ?? '')) continue;
    rows.push({ attr: k, ref: va ?? null, port: vb ?? null });
  }
  return rows;
}

function delta(refV, portV) {
  const a = num(refV);
  const b = num(portV);
  if (a === null || b === null) return null;
  return r2(b - a);
}

function worse(refV, portV, unit) {
  const a = num(refV);
  const b = num(portV);
  if (a === null || b === null) return 'unknown';
  if (a === b) return 'equal';
  return (b > a ? 'port' : 'ref') + ' ' + (unit === 'ms' ? 'later' : 'bigger');
}

function focusBlock(scenario, side, theme) {
  const trail = load(scenario, `${side}-${theme}-focus-trail.json`);
  if (!trail) return null;
  const rep = (trail.reps || []).find((r) => (r.trail || []).length) || (trail.reps || [])[0] || {};
  const steps = (rep.trail || []).map((t) => ({
    step: t.kind || t.step,
    hop: t.hop,
    tag: (t.focus || {}).tag,
    cls: (t.focus || {}).cls,
    role: t.focus && t.focus.attrs ? t.focus.attrs.role : undefined,
    outline: t.focus && t.focus.ring ? `${t.focus.ring.outlineWidth} ${t.focus.ring.outlineStyle} ${t.focus.ring.outlineColor}` : null,
    roving: t.roving ? { total: t.roving.total, zero: t.roving.zeroCount, minus1: t.roving.minusOneCount, active: t.roving.activeInRoot } : null,
  }));
  return { side, theme, prov: provOf(trail), initial: rep.initialFocus ? `${rep.initialFocus.tag}.${rep.initialFocus.cls || ''}` : null, tableContract: rep.tableContract || null, landedUrl: rep.landedUrl || null, landedRoute: rep.landedRoute || null, steps };
}

function linesForFocus(scenario, theme) {
  const ref = focusBlock(scenario, 'ref', theme);
  const port = focusBlock(scenario, 'port', theme);
  const L = [`# ${scenario} / ${theme} (keyboard trail)`];
  if (!ref || !port) {
    L.push(`Two-sided: ${ref ? 'reference captured' : 'BLOCKED: ref leg missing'} / ${port ? 'port captured' : 'BLOCKED: port leg missing'}`);
    const fMissing = provVerdict((ref && ref.prov) || {}, (port && port.prov) || {});
    L.push(provLine(fMissing));
    return { L, json: { scenario, theme, kind: 'focus', provenance: fMissing, ref: Boolean(ref), port: Boolean(port) } };
  }
  const focusProv = provVerdict(ref.prov || {}, port.prov || {});
  L.push(provLine(focusProv));
  const fr = load('focus', `ref-${theme}-dom-summary.json`) || {};
  const fp = load('focus', `port-${theme}-dom-summary.json`) || {};
  const focusRoute = fr.route || fp.route || '/objects/people';
  const focusOff = (u) => (u === focusRoute ? 'ON-ROUTE' : `OFF-ROUTE ${JSON.stringify(u)}`);
  L.push(`landed url: expected=${focusRoute} ref=${focusOff(ref.landedRoute)} port=${focusOff(port.landedRoute)}`);
  L.push('timing: focus legs sample hop destinations after a 200 ms settle per keypress, so they carry no open/exit latency - the evidence here is the order, not the milliseconds.');
  const n = Math.max(ref.steps.length, port.steps.length);
  let sameTag = 0;
  let sameExact = 0;
  const rows = [];
  for (let i = 0; i < n; i += 1) {
    const a = ref.steps[i];
    const b = port.steps[i];
    const an = a ? `${a.step || `tab${i + 1}`}:${a.tag}${a.cls ? '.' + a.cls : ''}` : '-';
    const bn = b ? `${b.step || `tab${i + 1}`}:${b.tag}${b.cls ? '.' + b.cls : ''}` : '-';
    // Equality on the whole string can never hold: the reference build hashes its class names.
    // Same tag at the same hop is the claim the evidence can actually support.
    const tagMatch = Boolean(a && b && a.tag === b.tag && (a.step || `tab${i + 1}`) === (b.step || `tab${i + 1}`));
    if (tagMatch) sameTag += 1;
    if (an === bn) sameExact += 1;
    rows.push({ hop: i + 1, ref: an, port: bn, tagMatch, exactMatch: an === bn });
    L.push(`${i + 1}. ref=${an} | port=${bn}${tagMatch ? '' : '   <-- DIFFERENT ELEMENT TYPE AT THIS HOP'}`);
  }
  L.push('');
  L.push(`initial focus: ref=${ref.initial} port=${port.initial}`);
  L.push(`trail length: ref=${ref.steps.length} port=${port.steps.length} delta=${port.steps.length - ref.steps.length}`);
  L.push(`same element type at the same hop: ${sameTag}/${n}`);
  L.push(`identical tag+class at the same hop: ${sameExact}/${n} (0 is expected: the reference classes are hashed)`);
  L.push('');
  L.push('table contract (what each side exposes to keyboard a11y):');
  const tc = ['roleRows', 'roleCells', 'grid', 'tabbable', 'tabbableMinus1', 'dragHandles', 'rows', 'cells'];
  for (const k of tc) {
    const a = ref.tableContract ? ref.tableContract[k] : undefined;
    const b = port.tableContract ? port.tableContract[k] : undefined;
    if (a === undefined && b === undefined) continue;
    const av = Array.isArray(a) ? a.length : a;
    const bv = Array.isArray(b) ? b.length : b;
    L.push(`- ${k}: ref=${JSON.stringify(a ?? null)} port=${JSON.stringify(b ?? null)}${JSON.stringify(av) === JSON.stringify(bv) ? '  equal' : '  delta=' + (Number(bv) - Number(av))}`);
  }
  L.push(`aria-activedescendant: ref=${JSON.stringify((ref.tableContract || {}).ariaActive || null)} port=${JSON.stringify((port.tableContract || {}).ariaActive || null)}`);
  L.push(`handles tabindex: ref=${JSON.stringify((ref.tableContract || {}).handlesTabindex || null)} port=${JSON.stringify((port.tableContract || {}).handlesTabindex || null)}`);
  L.push('');
  L.push('roving inside the modal:');
  for (const [label, blk] of [['ref', ref], ['port', port]]) {
    const rv = blk.steps.find((s) => s.roving);
    L.push(`  ${label}: ${rv ? JSON.stringify(rv.roving) + ` (first sampled at ${rv.step} hop ${rv.hop})` : 'no roving sample captured'}`);
  }
  L.push('');
  L.push('focus ring on the first 3 stops:');
  for (const [label, blk] of [['ref', ref], ['port', port]]) {
    L.push(`  ${label}: ${JSON.stringify(blk.steps.slice(0, 3).map((s) => s.outline))}`);
  }
  return {
    L,
    json: {
      scenario,
      theme,
      kind: 'focus',
      provenance: focusProv,
      trailLength: { ref: ref.steps.length, port: port.steps.length },
      matchingHops: { tagMatch: sameTag, exact: sameExact, total: n },
      route: { expected: focusRoute, refOk: ref.landedRoute === focusRoute, portOk: port.landedRoute === focusRoute, refLandedUrls: [ref.landedUrl], portLandedUrls: [port.landedUrl] },
      totalHops: n,
      initial: { ref: ref.initial, port: port.initial },
      rows,
      tableContract: { ref: ref.tableContract, port: port.tableContract },
    },
  };
}

function linesFor(scenario, theme) {
  if (scenario === 'focus') return linesForFocus(scenario, theme);
  const ref = sideBlock(scenario, 'ref', theme);
  const port = sideBlock(scenario, 'port', theme);
  const L = [];
  L.push(`# ${scenario} / ${theme}`);
  L.push(`selector: ref=${ref.sel || 'MISSING'} | port=${port.sel || 'MISSING'}`);
  const pairProv = provVerdict(ref.prov, port.prov);
  L.push(provLine(pairProv));
  if (!ref.present || !port.present) {
    L.push('');
    L.push(`Two-sided: ${ref.present ? 'reference captured' : 'BLOCKED: reference leg missing (' + scenario + '/ref-' + theme + '-dom-summary.json)'} / ${port.present ? 'port captured' : 'BLOCKED: port leg missing (' + scenario + '/port-' + theme + '-dom-summary.json)'}`);
    const pvMissing = provVerdict(ref.prov, port.prov);
    L.push(provLine(pvMissing));
    return { L, json: { scenario, theme, provenance: pvMissing, ref: { present: ref.present }, port: { present: port.present } } };
  }

  const ro = ref.opened;
  const po = port.opened;
  // A leg that produced files but never resolved the overlay is not a capture: report it as blocked
  // instead of diffing an empty subtree, and show the page state recorded at the time.
  const refOk = Boolean(ro && ro.found);
  const portOk = Boolean(po && po.found);
  if (!refOk || !portOk) {
    L.push('');
    for (const [label, blk, ok] of [['reference', ref, refOk], ['port', port, portOk]]) {
      if (ok) {
        L.push(`${label}: captured (${scenario}/${label === 'port' ? 'port' : 'ref'}-${theme}-dom-summary.json)`);
        continue;
      }
      L.push(`${label}: BLOCKED: overlay ${JSON.stringify(blk.sel)} never resolved (${scenario}/${sideFile(label, theme)}-dom-summary.json)`);
      const repErr = blk.repError;
      if (repErr) L.push(`  rep error: ${repErr}`);
      const wd = blk.waitDiag;
      if (wd) {
        L.push(`  page path at failure: ${wd.path}`);
        L.push(`  overlay-ish roots present: ${JSON.stringify(wd.regions)}`);
        L.push(`  inputs: ${JSON.stringify(wd.inputs)}`);
        L.push(`  controls: ${JSON.stringify(wd.buttons)}`);
        L.push(`  body text: ${JSON.stringify(wd.bodyText)}`);
      } else {
        L.push('  no waitDiag recorded for this rep (the leg predates the diagnostic, or the trigger itself errored)');
      }
    }
    L.push('');
    L.push(`Two-sided: NO (${refOk ? 'reference ok' : 'reference blocked'} / ${portOk ? 'port ok' : 'port blocked'})`);
    const pvBlocked = provVerdict(ref.prov, port.prov);
    L.push(provLine(pvBlocked));
    return { L, json: { scenario, theme, provenance: pvBlocked, blocked: { ref: refOk ? null : 'overlay never resolved', port: portOk ? null : 'overlay never resolved' }, ref: { present: ref.present, resolved: refOk, waitDiag: ref.waitDiag, repError: ref.repError }, port: { present: port.present, resolved: portOk, waitDiag: port.waitDiag, repError: port.repError } } };
  }

  L.push(`trigger: ref=${JSON.stringify(ref.trigger)} | port=${JSON.stringify(port.trigger)}`);
  L.push(`closed by: ref=${JSON.stringify(ref.closeHow)} | port=${JSON.stringify(port.closeHow)}`);
  L.push(`landed url: legal=${JSON.stringify(ref.routes || port.routes || null)} ref=${ref.routeOk ? 'ON-ROUTE' : `OFF-ROUTE ${JSON.stringify(ref.offRoute)}`} port=${port.routeOk ? 'ON-ROUTE' : `OFF-ROUTE ${JSON.stringify(port.offRoute)}`}`);
  L.push(`landed shapes: ref=${JSON.stringify(ref.shapeCounts)} port=${JSON.stringify(port.shapeCounts)} | recordMode ref=${ref.recordMode || '-'} port=${port.recordMode || '-'} | timing ${ref.timingPath || '-'}`);
  if (ref.behindList || port.behindList) L.push(`behind the panel: ref=${JSON.stringify(ref.behindList)} port=${JSON.stringify(port.behindList)} (handles>0 = the index is still mounted, so the panel is an overlay; rows is a port-side spelling and reads 0 on the reference even at rest)`);
  if (ref.capSources.length || port.capSources.length) L.push(`overlay resolved from: ref=${JSON.stringify(ref.capSources)} port=${JSON.stringify(port.capSources)} (fallback = the pinned selector missed and the panel was found structurally)`);
  L.push('');
  L.push('## Node / geometry (opened step)');
  const nc = [ro && ro.nodeCount, po && po.nodeCount];
  L.push(`node count: ref=${nc[0] ?? '-'} port=${nc[1] ?? '-'} delta=${(nc[0] ?? null) !== null && (nc[1] ?? null) !== null ? nc[1] - nc[0] : '-'} (${nc[0] > nc[1] ? 'ref bigger' : nc[1] > nc[0] ? 'port bigger' : 'equal'})`);
  for (const key of ['x', 'y', 'w', 'h']) {
    const a = ro && ro.rect ? ro.rect[key] : null;
    const b = po && po.rect ? po.rect[key] : null;
    L.push(`rect.${key}: ref=${a ?? '-'} port=${b ?? '-'} delta=${a !== null && b !== null ? r2(b - a) : '-'}px ${a !== null && b !== null ? worse(a, b, 'px') : ''}`.trim());
  }
  if (ref.settle || port.settle) L.push(`snapshot taken once the box and its subtree stopped changing: ref=${ref.settle ? `${ref.settle.settledMs}ms stable=${ref.settle.stable} nodes=${ref.settle.nodes ?? '-'}` : '-'} port=${port.settle ? `${port.settle.settledMs}ms stable=${port.settle.stable} nodes=${port.settle.nodes ?? '-'}` : '-'}`);
  if (ref.topNode || port.topNode) {
    L.push(`drag ghost: ref=${ref.topNode ? `${ref.topNode.tag}.${ref.topNode.cls} ${ref.topNode.rect.w}x${ref.topNode.rect.h} @${ref.topNode.rect.x},${ref.topNode.rect.y} z=${ref.topNode.z} op=${ref.topNode.op}` : '-'} port=${port.topNode ? `${port.topNode.tag}.${port.topNode.cls} ${port.topNode.rect.w}x${port.topNode.rect.h} @${port.topNode.rect.x},${port.topNode.rect.y} z=${port.topNode.z} op=${port.topNode.op}` : '-'}`);
    // The mechanism is the finding: a newly inserted portal clone and an in-place restyle are different implementations.
    L.push(`ghost mechanism: ref=${ref.topNode ? (ref.topNode.isNew ? 'NEW node inserted (tier ' + ref.topNode.tier + ')' : 'EXISTING node restyled in place (tier ' + ref.topNode.tier + ', moved=' + ref.topNode.moved + 'px)') : '-'} | port=${port.topNode ? (port.topNode.isNew ? 'NEW node inserted (tier ' + port.topNode.tier + ')' : 'EXISTING node restyled in place (tier ' + port.topNode.tier + ', moved=' + port.topNode.moved + 'px)') : '-'}`);
    L.push(`new overlay candidates seen: ref=${ref.newNodeCount ?? '-'} port=${port.newNodeCount ?? '-'}`);
    L.push(`read-only check (column order before == after): ref=${JSON.stringify(ref.headerOrderBefore)} -> ${JSON.stringify(ref.headerOrderAfter)} ${JSON.stringify(ref.headerOrderBefore) === JSON.stringify(ref.headerOrderAfter) ? 'UNCHANGED' : 'CHANGED'} | port=${JSON.stringify(port.headerOrderBefore)} -> ${JSON.stringify(port.headerOrderAfter)} ${JSON.stringify(port.headerOrderAfter) === JSON.stringify(port.headerOrderBefore) ? 'UNCHANGED' : 'CHANGED'}`);
    L.push(`ghost first observable at: ref=${ref.firstDetectedMs ?? '-'}ms after the drag input sequence ended (harness settle gate ${ref.settleGateMs ?? '-'}ms, drag input dispatched over ${ref.triggerMs ?? '-'}ms) | port=${port.firstDetectedMs ?? '-'}ms (gate ${port.settleGateMs ?? '-'}ms, input ${port.triggerMs ?? '-'}ms)`);
  }
  L.push('');
  L.push('## Subtree shape (dom-opened)');
  const rs = ref.shape || {};
  const ps = port.shape || {};
  L.push(`nodes: ref=${rs.count ?? '-'} port=${ps.count ?? '-'} delta=${rs.count != null && ps.count != null ? ps.count - rs.count : '-'}`);
  L.push(`max depth: ref=${rs.maxDepth ?? '-'} port=${ps.maxDepth ?? '-'} delta=${rs.maxDepth != null && ps.maxDepth != null ? ps.maxDepth - rs.maxDepth : '-'}`);
  L.push(`interactive nodes: ref=${rs.interactive ?? '-'} port=${ps.interactive ?? '-'} delta=${rs.interactive != null && ps.interactive != null ? ps.interactive - rs.interactive : '-'}`);
  L.push(`non-empty text nodes: ref=${rs.textNodes ?? '-'} port=${ps.textNodes ?? '-'}`);
  const tagKeys = [...new Set([...Object.keys(rs.tags || {}), ...Object.keys(ps.tags || {})])].sort();
  L.push('tag histogram (ref vs port): ' + tagKeys.map((k) => `${k} ${rs.tags && rs.tags[k] || 0}/${ps.tags && ps.tags[k] || 0}`).join(', '));
  L.push('');
  L.push('## Attributes (opened root)');
  const at = diffAttrs(ro, po);
  if (!at.length) L.push('all compared attributes agree: ' + KEY_ATTRS.filter((k) => (ro && ro.attrs && ro.attrs[k] !== undefined) || (po && po.attrs && po.attrs[k] !== undefined)).join(', '));
  for (const row of at) L.push(`- ${row.attr}: ref=${JSON.stringify(row.ref)} port=${JSON.stringify(row.port)}`);
  L.push('');
  L.push('## Computed style (opened root)');
  const st = diffStyle(ro, po);
  L.push(`compared ${st.compared} decision properties, ${st.same} agree, ${st.differing.length} differ`);
  for (const row of st.differing) L.push(`- ${row.prop}: ref="${row.ref}" port="${row.port}"${deltaText(row.prop, row.deltaPx)}`);
  L.push('');
  L.push('## Per-node style diff (nodes paired by visible text)');
  const pairs = matchNodes(ref.nodes, port.nodes);
  const identical = pairs.filter((p) => p.diff === 0).length;
  const tagMismatch = pairs.filter((p) => !p.tagMatches).length;
  L.push(`paired nodes: ${pairs.length} (ref subtree ${ref.nodes.length}, port subtree ${port.nodes.length}); ${identical} fully agree on the ${KEY_PROPS.length} decision properties; ${tagMismatch} paired across a different tag`);
  for (const p of pairs.slice(0, 14)) {
    L.push(`- "${p.label}" <${p.refTag}${p.tagMatches ? '' : ' vs <' + p.portTag}> ref.${(p.refCls || '').split(/\s+/)[0] || '-'} vs port.${(p.portCls || '').split(/\s+/)[0] || '-'}: ${p.diff}/${p.checked} props differ${p.rectDelta && (p.rectDelta.x || p.rectDelta.y || p.rectDelta.w || p.rectDelta.h) ? ` | rect dx=${p.rectDelta.x} dy=${p.rectDelta.y} dw=${p.rectDelta.w} dh=${p.rectDelta.h}` : ''}`);
    for (const d of p.props.slice(0, 6)) L.push(`    ${d.prop}: ref="${d.ref}" port="${d.port}"${deltaText(d.prop, d.deltaPx)}`);
  }
  L.push('');
  L.push('## Timing');
  const rt = ref.timing || {};
  const pt = port.timing || {};
  const enter = ['ref', 'port'].map((s) => ((s === 'ref' ? rt : pt).open || {}).enterWindowMs);
  const exit = ['ref', 'port'].map((s) => ((s === 'ref' ? rt : pt).exit || {}).lastVisualChangeMs);
  const gone = ['ref', 'port'].map((s) => ((s === 'ref' ? rt : pt).exit || {}).goneMs);
  const sample = ['ref', 'port'].map((s) => ((s === 'ref' ? rt : pt).open || {}).sampleIntervalMedianMs);
  L.push(`appeared (trigger -> overlay measurable): ref=${ref.appearedMs ?? '-'}ms port=${port.appearedMs ?? '-'}ms${ref.firstDetectedMs != null || port.firstDetectedMs != null ? ` (first detection tick: ref=${ref.firstDetectedMs ?? '-'}ms port=${port.firstDetectedMs ?? '-'}ms; the drag leg keeps polling to a ${ref.settleGateMs ?? '-'}ms/${port.settleGateMs ?? '-'}ms settle gate, so appearedMs is detection latency, not render latency)` : ''}`);
  L.push(`enter (first->last visual change): ref=${enter[0] ?? '-'}ms port=${enter[1] ?? '-'}ms delta=${enter[0] != null && enter[1] != null ? r2(enter[1] - enter[0]) : '-'}ms ${enter[0] != null && enter[1] != null ? worse(enter[0], enter[1], 'ms') : ''}`);
  L.push(`exit (last visual change after close): ref=${exit[0] ?? '-'}ms port=${exit[1] ?? '-'}ms delta=${exit[0] != null && exit[1] != null ? r2(exit[1] - exit[0]) : '-'}ms ${exit[0] != null && exit[1] != null ? worse(exit[0], exit[1], 'ms') : ''}`);
  L.push(`node removed from DOM at: ref=${gone[0] ?? '-'}ms port=${gone[1] ?? '-'}ms (0 = unmounted immediately, null = still mounted when the wait ended)`);
  L.push(`transition (opened root): ref=${JSON.stringify(ro && ro.transition)} port=${JSON.stringify(po && po.transition)}`);
  L.push(`style sampling: ref median=${sample[0] ?? '-'}ms port=${sample[1] ?? '-'}ms (<=16ms required)`);
  L.push(`mutations: ref open=${(rt.open || {}).mutationCount ?? '-'} close=${(rt.exit || {}).mutationCount ?? '-'} | port open=${(pt.open || {}).mutationCount ?? '-'} close=${(pt.exit || {}).mutationCount ?? '-'}`);
  L.push(`style events: ref=${JSON.stringify((rt.open || {}).styleEventNames || [])} port=${JSON.stringify((pt.open || {}).styleEventNames || [])}`);
  L.push('');
  L.push('## Focus on open');
  const fdesc = (o) => (o && o.focus ? `${o.focus.tag}.${o.focus.cls || ''}${o.focus.kind ? ` <${o.focus.kind}>` : ''} (insideOverlay=${JSON.stringify(o.focus.insideOverlay)}, outline=${o.focus.ring ? o.focus.ring.outlineWidth + ' ' + o.focus.ring.outlineStyle : '-'})` : '-');
  L.push(`ref focus target: ${fdesc(ro)}`);
  L.push(`port focus target: ${fdesc(po)}`);
  const kind = (o) => (o && o.focus ? o.focus.kind || o.focus.tag : null);
  const sameKind = ro && ro.focus && po && po.focus ? (kind(ro) === kind(po) ? 'YES' : 'NO') : 'unknown';
  L.push(`same focused control kind: ${sameKind}${kind(ro) ? ` (ref=${kind(ro)} port=${kind(po)})` : ''}`);
  if (kind(ro) && kind(ro) === kind(po)) L.push('  note: class strings differ because the reference build is hashed; not a parity signal');
  L.push('');
  L.push('## Wire');
  L.push(`ref requests=${ref.wireCount} ops=${JSON.stringify(ref.wireOps.slice(0, 12))}`);
  L.push(`port requests=${port.wireCount} ops=${JSON.stringify(port.wireOps.slice(0, 12))}`);
  L.push(`non-read ops seen: ref=${JSON.stringify(ref.wireMutations)} port=${JSON.stringify(port.wireMutations)} (empty proves the scenario committed no write)`);
  L.push('');
  L.push('## Pixel');
  for (const side of SIDES) {
    const png = `${scenario}/${side}-${theme}--${scenario}--opened.png`;
    const full = `${scenario}/${side}-${theme}--${scenario}--opened-full.png`;
    const boxes = `${scenario}/${side}-${theme}-dom-opened-boxes.csv`;
    const size = existsSync(join(ROOT, png)) ? readFileSync(join(ROOT, png)).length : null;
    const fullSize = existsSync(join(ROOT, full)) ? readFileSync(join(ROOT, full)).length : null;
    const boxRows = existsSync(join(ROOT, boxes)) ? readFileSync(join(ROOT, boxes), 'utf8').trim().split('\n').length - 1 : null;
    L.push(`${side}: crop=${size ?? 'MISSING'}B full=${fullSize ?? 'MISSING'}B bbox rows=${boxRows ?? 'MISSING'}`);
  }
  return {
    L,
    json: {
      scenario,
      theme,
      provenance: pairProv,
      nodeCount: { ref: ro && ro.nodeCount, port: po && po.nodeCount },
      rect: { ref: ro && ro.rect, port: po && po.rect },
      attrs: at,
      style: st,
      timing: {
        enterMs: { ref: enter[0], port: enter[1], delta: enter[0] != null && enter[1] != null ? r2(enter[1] - enter[0]) : null },
        exitMs: { ref: exit[0], port: exit[1], delta: exit[0] != null && exit[1] != null ? r2(exit[1] - exit[0]) : null },
        sampleMedianMs: { ref: sample[0], port: sample[1] },
        transition: { ref: ro && ro.transition, port: po && po.transition },
      },
      wire: { refOps: ref.wireOps, portOps: port.wireOps, refMutations: ref.wireMutations, portMutations: port.wireMutations },
      topNode: { ref: ref.topNode, port: port.topNode },
      route: {
        expected: ref.route || port.route || null,
        legal: ref.routes || port.routes || null,
        recordMode: { ref: ref.recordMode, port: port.recordMode },
        timingPath: ref.timingPath || port.timingPath || null,
        refShapes: ref.shapeCounts,
        portShapes: port.shapeCounts,
        refOk: ref.routeOk,
        portOk: port.routeOk,
        refLandedUrls: ref.landedUrls,
        portLandedUrls: port.landedUrls,
        refOffRoute: ref.offRoute,
        portOffRoute: port.offRoute,
        refCapSources: ref.capSources,
        portCapSources: port.capSources,
      },
    },
  };
}

function main() {
  if (!existsSync(ROOT)) {
    process.stdout.write(`no capture root at ${ROOT}\n`);
    return;
  }
  const index = [];
  const all = [];
  const provRows = [];
  for (const scenario of SCENARIOS) {
    const perScenario = [];
    for (const theme of THEMES) {
      const { L, json } = linesFor(scenario, theme);
      const pv = json.provenance || null;
      provRows.push(`${scenario}/${theme}: ${pv ? pv.verdict : 'NO-PROVENANCE-BLOCK'}`
        + (pv && pv.verdict !== 'FRESH' ? ` (${(pv.reasons || []).join(',') || 'none'})` : '')
        + (pv ? ` ref.sha=${(pv.ref || {}).sha || '-'} port.sha=${(pv.port || {}).sha || '-'} port.origin=${(pv.port || {}).origin || '-'} skew=${pv.skewS ?? '-'}s` : ''));
      writeFileSync(join(ROOT, scenario, `${scenario}-${theme}-summary.txt`), L.join('\n') + '\n');
      writeFileSync(join(ROOT, scenario, `${scenario}-${theme}-compare.json`), JSON.stringify(json, null, 2));
      all.push(json);
      perScenario.push(L.join('\n'));
      index.push(`${scenario}/${theme}: ${L.filter((l) => l.startsWith('node count')).join(' ') || 'no data'} | ${L.filter((l) => l.startsWith('enter (')).join(' ') || ''} | ${L.filter((l) => l.startsWith('Two-sided')).join(' ') || 'both legs present'}`);
      process.stdout.write(L.join('\n') + '\n\n');
    }
    writeFileSync(join(ROOT, scenario, 'summary.txt'), perScenario.join('\n\n') + '\n');
  }
  writeFileSync(join(ROOT, '_INDEX.txt'), index.join('\n') + '\n');
  writeFileSync(join(ROOT, '_compare.json'), JSON.stringify(all, null, 2));
  const verdicts = {};
  for (const row of provRows) {
    const v = row.split(': ')[1].split(' ')[0];
    verdicts[v] = (verdicts[v] || 0) + 1;
  }
  writeFileSync(join(ROOT, '_PROVENANCE.txt'), [
    `port tip at measure time: ${portTipSha() || 'UNRESOLVED (git rev-parse failed in this checkout)'}`,
    'FRESH = the port leg is stamped with the checkout being measured; STALE_PORT_SHA = the capture predates this checkout;',
    'PROVENANCE_MISSING = a leg carries no at/sha (the tool revision that did not stamp); PAIR_SKEW = legs taken more than',
    `${SKEW_LIMIT_S / 3600}h apart; LEG_SHA_DISAGREE = the two legs came from different checkouts.`,
    '',
    ...provRows,
    '',
    `counts: ${Object.entries(verdicts).map(([k, v]) => `${k}=${v}`).join(' ')}`,
  ].join('\n') + '\n');
  process.stdout.write('provenance: ' + Object.entries(verdicts).map(([k, v]) => `${k}=${v}`).join(' ') + ` (tip ${portTipSha() || 'unresolved'})\n`);
  process.stdout.write('wrote ' + join(ROOT, '_INDEX.txt') + '\n');
  const stray = readdirSync(ROOT).filter((f) => !SCENARIOS.includes(basename(f, '.txt')) && !f.startsWith('_') && f !== 'README.md' && !f.endsWith('.md'));
  if (stray.length) process.stdout.write('note: capture dirs not in the scenario list: ' + stray.join(', ') + '\n');
}

main();
