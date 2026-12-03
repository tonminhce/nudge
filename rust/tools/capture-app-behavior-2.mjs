// Lane app-behavior-2 (parity ledger task #216): two-sided evidence captures for the
// app-behavior layer that the ledger has no measurement for: modal open/close, toast,
// record side panel open, record-row/column drag, and focus flow.
//
// Reference = Twenty 2.61.0 (read-only DB: no mutation may be committed - drag cancels with
// Escape, dialogs close with Escape, the auth-page toast uses an unknown email).
// Port = the running nudge-server (:3000) serving its trunk bundle; no build is run here.
//
// This script only READS live DOM/styles/animations/network and writes artifacts under --out.
//
// Usage:
//   node rust/tools/capture-app-behavior-2.mjs --mode recon   --side ref|port [--theme light]
//   node rust/tools/capture-app-behavior-2.mjs --mode capture --side ref|port \
//        --theme light|dark --scenarios modal,toast,side-panel,drag,focus --reps 5
import { execSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { openSession } from './ui-parity-cdp.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));

function resolvePortSha() {
  if (process.env.LANE_SHA) return { sha: process.env.LANE_SHA, shaSource: 'env:LANE_SHA' };
  try {
    const out = execSync('git rev-parse --short=8 HEAD', { cwd: HERE, encoding: 'utf8' }).trim();
    if (/^[0-9a-f]{7,8}$/.test(out)) return { sha: out, shaSource: 'git:rev-parse' };
  } catch (e) {
    return { sha: null, shaSource: 'git-error:' + String(e && e.message).slice(0, 60) };
  }
  return { sha: null, shaSource: 'unresolved' };
}
const PORT_SHA = resolvePortSha();

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) {
      const eq = token.indexOf('=');
      if (eq >= 0) pairs.push([token.slice(2, eq), token.slice(eq + 1)]);
      else {
        const next = list[index + 1];
        pairs.push([token.slice(2), next && !next.startsWith('--') ? next : 'true']);
      }
    }
    return pairs;
  }, []),
);

const MODE = args.mode ?? 'capture';
const SIDE = args.side;
if (SIDE !== 'ref' && SIDE !== 'port') throw new Error('--side must be ref or port');
const THEME = args.theme ?? 'light';
const REPS = Number(args.reps ?? 5);
const WIDTH = Number(args.width ?? 1440);
const HEIGHT = Number(args.height ?? 900);
const CDP_PORT = Number(args.port ?? 9700 + (process.pid % 90));
const ROOT = args.out ?? join(HERE, '..', 'parity', 'app-behavior-2');
const REF_CREDS = args.creds ?? '/tmp/nudge-ref-creds.json';
const PORT_TOKEN = args.token ?? '/tmp/beh-port-token.json';
const SCENARIOS = (args.scenarios ?? 'command-menu,modal,side-panel,drag,focus,toast')
  .split(',')
  .map((s) => s.trim())
  .filter(Boolean);

// ---- in-page helper bundle (installed once per document) ---------------------------
function installHelpers() {
  const STYLE_PROPS = [
    'position', 'z-index', 'inset', 'top', 'right', 'bottom', 'left',
    'width', 'height', 'max-width', 'max-height', 'min-width', 'min-height',
    'margin', 'padding', 'gap', 'display', 'flex-direction', 'align-items', 'justify-content',
    'border-radius', 'border-top-width', 'border-top-color', 'border-top-style',
    'border-left-width', 'border-left-color', 'border-left-style', 'outline-width',
    'outline-style', 'outline-color', 'outline-offset', 'box-shadow', 'background-color',
    'background-image', 'color', 'font-family', 'font-size', 'font-weight', 'line-height',
    'opacity', 'transform', 'transform-origin', 'filter', 'backdrop-filter', 'visibility',
    'overflow', 'overflow-y', 'cursor', 'pointer-events',
    'transition-property', 'transition-duration', 'transition-delay', 'transition-timing-function',
    'animation-name', 'animation-duration', 'animation-delay', 'animation-timing-function',
    'animation-fill-mode', 'animation-play-state',
  ];
  const ATTRS = [
    'id', 'class', 'role', 'tabindex', 'aria-label', 'aria-labelledby', 'aria-describedby',
    'aria-expanded', 'aria-selected', 'aria-checked', 'aria-hidden', 'aria-live', 'aria-atomic',
    'aria-activedescendant', 'aria-roledescription', 'aria-haspopup', 'aria-modal', 'aria-orientation',
    'aria-level', 'aria-valuetext', 'data-testid', 'data-state', 'data-side-panel',
    'data-click-outside-id', 'data-page-surface', 'data-record-show-page-body', 'data-align',
    'data-dropdown-content', 'data-globally-prevent-click-outside', 'data-radix-popper-content-wrapper',
    'data-nudge-overlay', 'data-paused', 'draggable', 'inert', 'disabled', 'open', 'placeholder',
    'href', 'src', 'type', 'contenteditable',
  ];
  const PX = (n) => Math.round(n * 100) / 100;
  const box = (el) => {
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { x: PX(r.x), y: PX(r.y), w: PX(r.width), h: PX(r.height) };
  };
  const styles = (el) => {
    const s = getComputedStyle(el);
    const o = {};
    for (const p of STYLE_PROPS) {
      const v = s.getPropertyValue(p);
      if (v === '' || v === 'none' || v === 'normal' || v === 'auto' || v === '0px' || v === 'rgba(0, 0, 0, 0)') {
        o[p] = v;
        continue;
      }
      o[p] = v;
    }
    return o;
  };
  const anims = (el) => {
    if (!el.getAnimations) return [];
    return el.getAnimations({ subtree: false }).slice(0, 6).map((a) => {
      const t = a.effect && a.effect.getTiming ? a.effect.getTiming() : {};
      return {
        name: a.animationName || null,
        state: a.playState,
        duration: t.duration ?? null,
        easing: t.easing ?? null,
        fill: t.fill ?? null,
        iterations: t.iterations ?? null,
        delay: t.delay ?? null,
      };
    });
  };
  const attrs = (el) => {
    const o = {};
    for (const a of ATTRS) {
      const v = el.getAttribute(a);
      if (v !== null && v !== undefined) o[a] = v.length > 120 ? v.slice(0, 120) : v;
    }
    return o;
  };
  const textOf = (el) => {
    const own = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent).join(' ');
    return (own || el.textContent || '').replace(/\s+/g, ' ').trim().slice(0, 60);
  };
  const VISIBLE = (el) => {
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    return r.width > 1 && r.height > 1 && s.display !== 'none' && s.visibility !== 'hidden';
  };
  const pickOne = (sel) => {
    for (const part of String(sel).split(',')) {
      const list = [...document.querySelectorAll(part.trim())].filter(VISIBLE);
      if (list.length) return list[list.length - 1];
    }
    for (const part of String(sel).split(',')) {
      const list = [...document.querySelectorAll(part.trim())];
      if (list.length) return list[list.length - 1];
    }
    return null;
  };
  const serialize = (root, cap) => {
    const limit = cap || 900;
    const flat = [];
    const index = new Map();
    const walk = (el, parentIdx, depth) => {
      // The overlay can detach between the presence probe and the serialize pass, and the children
      // list is live, so a missing node must end the walk instead of throwing away the whole rep.
      if (!el || !el.getBoundingClientRect) return;
      if (flat.length >= limit) return;
      const idx = flat.length;
      const r = el.getBoundingClientRect();
      const s = getComputedStyle(el);
      flat.push({
        i: idx,
        p: parentIdx,
        d: depth,
        tag: el.tagName.toLowerCase(),
        attrs: attrs(el),
        cls: (el.getAttribute('class') || '').toString().trim().split(/\s+/).slice(0, 5).join(' '),
        text: el.children.length === 0 ? textOf(el) : '',
        rect: { x: PX(r.x), y: PX(r.y), w: PX(r.width), h: PX(r.height) },
        vis: s.display !== 'none' && s.visibility !== 'hidden' && parseFloat(s.opacity) > 0.01,
        style: styles(el),
        anims: anims(el),
      });
      index.set(el, idx);
      for (const child of el.children) walk(child, idx, depth + 1);
    };
    walk(root, -1, 0);
    return flat;
  };
  const focusInfo = () => {
    const a = document.activeElement;
    if (!a) return { tag: null };
    const s = getComputedStyle(a);
    const chain = [];
    let n = a;
    for (let i = 0; i < 6 && n && n !== document.body; i += 1) {
      chain.push({
        tag: n.tagName.toLowerCase(),
        cls: (n.getAttribute('class') || '').toString().trim().split(/\s+/)[0],
        role: n.getAttribute('role'),
        testid: n.getAttribute('data-testid'),
      });
      n = n.parentElement;
    }
    return {
      tag: a.tagName.toLowerCase(),
      attrs: attrs(a),
      // The whitelisted attrs carry no field identity for a bare <input>, and class names cannot be
      // compared across a hashed build, so the focused control has to describe itself.
      kind: (() => {
        const ph = (a.getAttribute && a.getAttribute('placeholder')) || '';
        const ty = a.tagName === 'INPUT' ? a.type || 'text' : '';
        return `${a.tagName.toLowerCase()}${ty ? `[type=${ty}]` : ''}${ph ? `[placeholder=${ph.slice(0, 40)}]` : ''}`;
      })(),
      cls: (a.getAttribute('class') || '').toString().slice(0, 90),
      text: textOf(a).slice(0, 40),
      insideOverlay: null,
      ring: {
        outlineWidth: s.outlineWidth,
        outlineStyle: s.outlineStyle,
        outlineColor: s.outlineColor,
        outlineOffset: s.outlineOffset,
        boxShadow: s.boxShadow.slice(0, 160),
      },
      transition: [s.transitionProperty, s.transitionDuration, s.transitionTimingFunction].join(' / '),
      chain,
    };
  };
  const roving = (sel) => {
    const root = sel ? pickOne(sel) : document.body;
    if (!root) return null;
    const items = [...root.querySelectorAll('[tabindex],[role=menuitem],[role=option],[role=gridcell],[role=row],[role=columnheader],[role=button],a[href],button,input,textarea,[data-dropdown-item]')];
    return {
      rootTag: root.tagName.toLowerCase(),
      rootRole: root.getAttribute('role'),
      ariaActivedescendant: root.getAttribute('aria-activedescendant'),
      count: items.length,
      tabindexes: items.slice(0, 60).map((el) => ({
        tag: el.tagName.toLowerCase(),
        role: el.getAttribute('role'),
        tabindex: el.getAttribute('tabindex'),
        text: textOf(el).slice(0, 28),
        focused: el === document.activeElement || el.contains(document.activeElement),
        rect: box(el),
      })),
      zeroCount: items.filter((el) => el.getAttribute('tabindex') === '0').length,
      minusOneCount: items.filter((el) => el.getAttribute('tabindex') === '-1').length,
      activeInRoot: root.contains(document.activeElement),
    };
  };

  // ---- timing recorder: MutationObserver + per-frame style sampling -----------------
  const REC = { on: false, t0: 0, frames: [], muts: [], styleEvents: [], sel: null, timer: null, raf: null, lastKey: null };
  const readState = () => {
    const el = REC.sel ? pickOne(REC.sel) : document.body;
    if (!el) return { t: PX(performance.now() - REC.t0), mounted: false };
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    return {
      t: PX(performance.now() - REC.t0),
      mounted: true,
      w: PX(r.width),
      h: PX(r.height),
      x: PX(r.x),
      y: PX(r.y),
      opacity: s.opacity,
      transform: s.transform,
      disp: s.display,
      vis: s.visibility,
      anim: el.getAnimations && el.getAnimations({ subtree: true }).length,
    };
  };
  const pushFrame = (kind) => {
    const st = readState();
    st.src = kind;
    REC.frames.push(st);
  };
  const loopRaf = () => {
    if (!REC.on) return;
    pushFrame('raf');
    REC.raf = requestAnimationFrame(loopRaf);
  };
  window.__Q = {
    installVersion: 3,
    box,
    styles,
    pickOne,
    focusInfo,
    roving,
    serialize,
    visible: VISIBLE,
    textOf,
    countAll: (sel) => String(sel).split(',').reduce((n, p) => n + document.querySelectorAll(p.trim()).length, 0),
    tagCapture(sel) {
      const el = pickOne(sel);
      if (!el) return { tagged: false };
      document.querySelectorAll('[data-qcapture]').forEach((n) => n.removeAttribute('data-qcapture'));
      el.setAttribute('data-qcapture', '1');
      const r = el.getBoundingClientRect();
      return { tagged: true, tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') || '').toString().slice(0, 60), rect: box(el) };
    },
    untagCapture() { document.querySelectorAll('[data-qcapture]').forEach((n) => n.removeAttribute('data-qcapture')); return 'untagged'; },
    info(sel) {
      const el = pickOne(sel);
      if (!el) return { found: false, sel };
      const r = el.getBoundingClientRect();
      const s = getComputedStyle(el);
      return {
        found: true,
        sel,
        tag: el.tagName.toLowerCase(),
        cls: (el.getAttribute('class') || '').toString().slice(0, 90),
        attrs: attrs(el),
        rect: { x: PX(r.x), y: PX(r.y), w: PX(r.width), h: PX(r.height) },
        style: styles(el),
        anims: anims(el),
        descendants: el.querySelectorAll('*').length,
        inOverlayRoot: null,
        viewport: { w: innerWidth, h: innerHeight, dpr: devicePixelRatio, bg: getComputedStyle(document.body).backgroundColor },
        panelTransition: [s.transitionProperty, s.transitionDuration, s.transitionTimingFunction].join(' / '),
      };
    },
    startRecording(sel) {
      REC.on = true;
      REC.sel = sel || null;
      REC.t0 = performance.now();
      REC.frames = [];
      REC.muts = [];
      REC.styleEvents = [];
      REC.lastKey = null;
      REC.mo = new MutationObserver((records) => {
        if (!REC.on) return;
        const t = PX(performance.now() - REC.t0);
        for (const r of records.slice(0, 40)) {
          const tgt = r.target.nodeType === 1 ? r.target : r.target.parentElement;
          REC.muts.push({
            t,
            type: r.type,
            attr: r.attributeName || null,
            tag: tgt ? tgt.tagName.toLowerCase() : null,
            cls: tgt ? (tgt.getAttribute('class') || '').toString().slice(0, 40) : null,
            added: r.addedNodes ? r.addedNodes.length : 0,
            removed: r.removedNodes ? r.removedNodes.length : 0,
          });
        }
      });
      REC.mo.observe(document.documentElement, {
        childList: true,
        subtree: true,
        attributes: true,
        attributeFilter: ['style', 'class', 'data-state', 'aria-hidden', 'tabindex', 'aria-activedescendant'],
      });
      const onStyleEvent = (e) => {
        if (!REC.on) return;
        REC.styleEvents.push({
          t: PX(performance.now() - REC.t0),
          type: e.type,
          prop: e.propertyName || e.animationName || null,
          tag: e.target && e.target.tagName ? e.target.tagName.toLowerCase() : null,
          cls: e.target && e.target.getAttribute ? (e.target.getAttribute('class') || '').toString().slice(0, 40) : null,
        });
      };
      REC.handlers = [
        ['transitionrun', onStyleEvent],
        ['transitionend', onStyleEvent],
        ['transitioncancel', onStyleEvent],
        ['animationstart', onStyleEvent],
        ['animationend', onStyleEvent],
        ['animationcancel', onStyleEvent],
      ];
      for (const [type, fn] of REC.handlers) document.addEventListener(type, fn, true);
      REC.timer = setInterval(() => {
        if (REC.on) pushFrame('interval');
      }, 8);
      loopRaf();
      return 'recording';
    },
    stopRecording() {
      if (!REC.on) return { already: true };
      REC.on = false;
      clearInterval(REC.timer);
      cancelAnimationFrame(REC.raf);
      try {
        REC.mo.disconnect();
      } catch {}
      for (const [type, fn] of REC.handlers || []) document.removeEventListener(type, fn, true);
      const frames = REC.frames;
      let last = null;
      let changed = null;
      for (const f of frames) {
        const key = `${f.mounted},${f.w},${f.h},${f.x},${f.y},${f.opacity},${f.transform},${f.disp},${f.vis},${f.anim}`;
        if (last !== null && key !== last) changed = f.t;
        last = key;
      }
      const deltas = [];
      for (let i = 1; i < frames.length; i += 1) deltas.push(frames[i].t - frames[i - 1].t);
      deltas.sort((a, b) => a - b);
      return {
        frames,
        mutations: REC.muts,
        styleEvents: REC.styleEvents,
        firstMutationMs: REC.muts.length ? REC.muts[0].t : null,
        lastMutationMs: REC.muts.length ? REC.muts[REC.muts.length - 1].t : null,
        firstStyleEventMs: REC.styleEvents.length ? REC.styleEvents[0].t : null,
        lastStyleEventMs: REC.styleEvents.length ? REC.styleEvents[REC.styleEvents.length - 1].t : null,
        lastFrameChangeMs: changed,
        sampleCount: frames.length,
        sampleIntervalMedianMs: deltas.length ? PX(deltas[Math.floor(deltas.length / 2)]) : null,
        sampleIntervalMaxMs: deltas.length ? PX(deltas[deltas.length - 1]) : null,
        wallT0: Date.now() - PX(performance.now()),
      };
    },
    domProbe() {
      const groups = {
        overlays: ['[role=dialog]', '.t-dialog-popup', '[data-side-panel]', '.record-side-panel', '.command-menu-panel', '[data-dropdown-content]', '[aria-modal="true"]', '.t-toast-viewport', '[aria-label="Notifications"]']
          .map((sel) => ({ sel, total: document.querySelectorAll(sel).length, visible: [...document.querySelectorAll(sel)].filter(VISIBLE).length })),
        dragTargets: [...document.querySelectorAll('[draggable],[aria-roledescription="draggable"],[data-dnd],.record-table-row,[role=row],[role=columnheader],th')]
          .slice(0, 40)
          .map((el) => ({
            tag: el.tagName.toLowerCase(),
            cls: (el.getAttribute('class') || '').toString().split(/\s+/).slice(0, 3).join(' '),
            role: el.getAttribute('role'),
            roledesc: el.getAttribute('aria-roledescription'),
            draggable: el.getAttribute('draggable'),
            tabindex: el.getAttribute('tabindex'),
            text: textOf(el).slice(0, 24),
            cursor: getComputedStyle(el).cursor,
            rect: box(el),
          })),
        triggers: [...document.querySelectorAll('button,[role=button],a[href],[data-testid],[aria-label]')]
          .filter(VISIBLE)
          .slice(0, 220)
          .map((el) => ({
            tag: el.tagName.toLowerCase(),
            label: (el.getAttribute('aria-label') || textOf(el) || '').slice(0, 42),
            testid: el.getAttribute('data-testid'),
            cls: (el.getAttribute('class') || '').toString().split(/\s+/)[0],
            rect: box(el),
          })),
        table: (() => {
          const grid = document.querySelector('[role=grid],[role=treegrid],table');
          const rows = [...document.querySelectorAll('[role=row],tr,.record-table-row')];
          return {
            gridRole: grid ? grid.getAttribute('role') || grid.tagName.toLowerCase() : null,
            gridActive: grid ? grid.getAttribute('aria-activedescendant') : null,
            rowCount: rows.length,
            rowSample: rows.slice(0, 3).map((r) => ({ role: r.getAttribute('role'), cls: (r.getAttribute('class') || '').toString().slice(0, 50), tabindex: r.getAttribute('tabindex'), text: textOf(r).slice(0, 40) })),
            cellTabindexes: [...document.querySelectorAll('[role=gridcell],td')].slice(0, 12).map((c) => ({ tabindex: c.getAttribute('tabindex'), role: c.getAttribute('role'), text: textOf(c).slice(0, 20) })),
          };
        })(),
        firstRowCells: [...document.querySelectorAll('tr,[role=row]')].slice(1, 2).flatMap((r) =>
          [...r.children].slice(0, 8).map((c) => ({ tag: c.tagName.toLowerCase(), cls: (c.getAttribute('class') || '').toString().slice(0, 60), role: c.getAttribute('role'), text: textOf(c).slice(0, 30), link: !!c.querySelector('a') })),
        ),
      };
      return {
        url: location.href,
        pathname: location.pathname,
        scheme: document.documentElement.className + '|' + getComputedStyle(document.body).backgroundColor,
        focus: focusInfo(),
        lsKeys: Object.keys(localStorage).slice(0, 40),
        lsAuthKeys: Object.keys(localStorage).filter((k) => /token|auth|theme|workspace/i.test(k)),
        cookieNames: document.cookie.split(';').map((c) => c.split('=')[0].trim()).slice(0, 20),
        ...groups,
      };
    },
  };
  return 'helpers-ok';
}
const INSTALL = `(${installHelpers.toString()})()`;

// ---- node-side session wrapper ----------------------------------------------------
let session;
let evFailSeq = 0;
async function ev(expr) {
  const r = await session.cdp('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) {
    // A bare "SyntaxError: Unexpected end of input" says which call failed but not what was sent,
    // and the payloads that embed credentials must stay out of committed output, so the full
    // expression goes to a scratch file outside the repo and only a digest is thrown.
    evFailSeq += 1;
    const dump = `/tmp/ev-fail-${SIDE}-${THEME}-${evFailSeq}.js`;
    try { writeFileSync(dump, expr); } catch { /* digest still helps without the dump */ }
    throw new Error(`eval: ${r.exceptionDetails.exception?.description || r.exceptionDetails.text} | exprLen=${expr.length} head=${JSON.stringify(expr.slice(0, 70))} dump=${dump}`);
  }
  return r.result.value;
}
const q = async (fnBody, arg) => ev(`window.__Q.${fnBody}${arg === undefined ? '()' : `(${JSON.stringify(arg)})`}`);
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const median = (a) => (a.length ? a.slice().sort((x, y) => x - y)[Math.floor((a.length - 1) / 2)] : null);
// The landed url is the only proof that a rep measured the route it was asked for; an
// unrecorded redirect otherwise shows up as a silently empty overlay sample.
const hrefNow = async () => {
  try {
    return await ev('location.href');
  } catch {
    return null;
  }
};
const pathnameOf = (u) => {
  try {
    return new URL(u).pathname;
  } catch {
    return null;
  }
};
const expectedRoute = (cfg) => cfg.route || cfg.page || '/objects/people';
// Both sides sync the record route when a side panel opens, so a behavior's expected route is a
// shape, not a literal: the record id segment is collapsed to `:id` before comparison.
const shapeOf = (p) => (p ? p.replace(/\/[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}(?=\/|$)/gi, '/:id') : null);
function spread(nums) {
  const v = nums.filter((n) => typeof n === 'number' && Number.isFinite(n));
  if (!v.length) return null;
  const s = v.slice().sort((a, b) => a - b);
  const mean = s.reduce((x, y) => x + y, 0) / s.length;
  const sd = Math.sqrt(s.reduce((acc, x) => acc + (x - mean) ** 2, 0) / s.length);
  return { min: s[0], median: median(s), max: s[s.length - 1], mean: Math.round(mean * 100) / 100, sd: Math.round(sd * 100) / 100, n: s.length };
}

// wire log
const netReq = new Map();
const finished = [];
let wireEnabled = true;
function attachWire() {
  session.onMessage((m) => {
    if (!wireEnabled || !m || !m.method) return;
    if (m.method === 'Network.requestWillBeSent') {
      const p = m.params;
      if (!p || !p.request) return;
      netReq.set(p.requestId, {
        method: p.request.method,
        url: p.request.url,
        postData: p.request.postData || null,
        reqSnippet: p.request.postData ? String(p.request.postData).slice(0, 400) : null,
        type: p.type,
        wall: p.wallTime ? Math.round(p.wallTime * 1000) : Date.now(),
        status: null,
        mimeType: null,
        respLen: null,
        respSnippet: null,
      });
    } else if (m.method === 'Network.responseReceived') {
      const e = netReq.get(m.params.requestId);
      if (e) {
        e.status = m.params.response.status;
        e.mimeType = m.params.response.mimeType;
      }
    } else if (m.method === 'Network.loadingFinished') {
      if (netReq.has(m.params.requestId)) {
        finished.push(m.params.requestId);
        drainWireSoon();
      }
    } else if (m.method === 'Network.loadingFailed') {
      netReq.delete(m.params.requestId);
    }
  });
}
let drainTimer = null;
function drainWireSoon() {
  if (drainTimer) return;
  drainTimer = setTimeout(() => {
    drainTimer = null;
    drainWire().catch(() => {});
  }, 120);
}
function interesting(url) {
  return /\/graphql|\/metadata|\/rest\/|\/api\/|\/auth\/|\/client-config/.test(url);
}
async function drainWire() {
  while (finished.length) {
    const id = finished.shift();
    const e = netReq.get(id);
    if (!e) continue;
    try {
      const body = await session.cdp('Network.getResponseBody', { requestId: id });
      const text = body.base64Encoded ? Buffer.from(body.body, 'base64').toString('utf8') : body.body;
      e.respLen = text.length;
      e.respSnippet = text.slice(0, 700);
      // A side-panel verdict is only meaningful in the mode the app itself reports, and that value is
      // one field of a currentUser response, so lift it from the full body instead of the 700-char tip.
      const mode = [...new Set([...text.matchAll(/openRecordIn\\?["']?\s*:\s*\\?["']([A-Z_ ]{3,24})/g)].map((m) => m[1]))];
      if (mode.length) e.recordMode = mode.join('|');
      try {
        const parsed = JSON.parse(text);
        const keys = Object.keys(parsed.data || parsed);
        e.respTopKeys = keys.slice(0, 12);
        e.errorCodes = [...new Set((parsed.errors || []).map((x) => x.extensions && x.extensions.code || x.message).filter(Boolean))].slice(0, 6);
      } catch {
        e.respTopKeys = null;
      }
    } catch {
      e.respSnippet = null;
    }
  }
}
function wireSnapshot(phases) {
  const out = [];
  for (const e of netReq.values()) {
    if (!interesting(e.url)) continue;
    let ops = [];
    if (e.postData) {
      try {
        const parsed = JSON.parse(e.postData);
        const list = Array.isArray(parsed) ? parsed : [parsed];
        ops = list.map((x) => x.operationName || (String(x.query || '').match(/\b(?:query|mutation|subscription)\s+([A-Za-z0-9_]+)/) || [])[1] || null).filter(Boolean);
      } catch {
        ops = [(String(e.postData).match(/\b(?:query|mutation|subscription)\b/) || [])[0] || null].filter(Boolean);
      }
    }
    const phase = (phases || []).find((p) => e.wall >= p.from && e.wall < p.to);
    out.push({
      method: e.method,
      path: e.url.replace(/^https?:\/\/[^/]+/, ''),
      status: e.status,
      ops,
      reqBytes: e.postData ? e.postData.length : 0,
      reqSnippet: e.reqSnippet,
      respLen: e.respLen,
      respTopKeys: e.respTopKeys,
      errorCodes: e.errorCodes,
      respSnippet: e.respSnippet,
      recordMode: e.recordMode ?? null,
      phase: phase ? phase.label : null,
      wall: e.wall,
    });
  }
  out.sort((a, b) => a.wall - b.wall);
  netReq.clear();
  return out;
}

// ---- input helpers ----------------------------------------------------------------
async function clickPt(x, y) {
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1, buttons: 1 });
  await delay(60);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1, buttons: 0 });
}
async function clickSel(sel) {
  const found = await ev(`(() => { const el = window.__Q.pickOne(${JSON.stringify(sel)}); if (!el) return null; el.scrollIntoView({block:'center',inline:'center'}); const r = el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2,label:(el.getAttribute('aria-label')||el.textContent||'').replace(/\\s+/g,' ').trim().slice(0,40)}); })()`);
  if (!found) return null;
  const { x, y, label } = JSON.parse(found);
  await clickPt(x, y);
  return label;
}
async function key(k, code, vk, modifiers = 0, text) {
  for (const type of ['keyDown', 'keyUp']) {
    await session.cdp('Input.dispatchKeyEvent', {
      type,
      key: k,
      code,
      text: type === 'keyDown' ? text : undefined,
      unmodifiedText: type === 'keyDown' ? text : undefined,
      windowsVirtualKeyCode: vk,
      nativeVirtualKeyCode: vk,
      modifiers,
    });
  }
}
const pressEscape = () => key('Escape', 'Escape', 27);const pressTab = () => key('Tab', 'Tab', 9);
const pressEnter = () => key('Enter', 'Enter', 13, 0, '\r');
const arrow = (dir) => {
  const map = { Up: ['ArrowUp', 'ArrowUp', 38], Down: ['ArrowDown', 'ArrowDown', 40], Right: ['ArrowRight', 'ArrowRight', 39], Left: ['ArrowLeft', 'ArrowLeft', 37] };
  const [k, c, v] = map[dir];
  return key(k, c, v);
};
const pressSpace = () => key(' ', 'Space', 32, 0, ' ');

// Click the record-name cell wherever it renders (leaf-ish element whose text matches).
async function clickRecordName(name) {
  const found = await ev(`(() => {
    const rx = new RegExp(${JSON.stringify(name)}, 'i');
    const cands = [...document.querySelectorAll('[data-testid="editable-cell-display-mode"],.record-table-cell,td,[role=gridcell],[role=row] *,a[href]')]
      .filter((e) => rx.test(e.innerText || '') && e.querySelectorAll('*').length <= 4);
    const el = cands.sort((a, b) => a.innerText.length - b.innerText.length || a.querySelectorAll('*').length - b.querySelectorAll('*').length)[0];
    if (!el) return null;
    el.scrollIntoView({ block: 'center', inline: 'center' });
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return null;
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2, tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') || '').toString().slice(0, 40) });
  })()`);
  if (!found) return null;
  const { x, y, tag, cls } = JSON.parse(found);
  await clickPt(x, y);
  return `${tag}.${cls}`;
}

async function waitFor(predicate, ms = 15000, stepMs = 60) {
  const t0 = Date.now();
  while (Date.now() - t0 < ms) {
    if (await ev(`Boolean(${predicate})`)) return true;
    await delay(stepMs);
  }
  return false;
}

const READY_PRED = 'Boolean(document.querySelector("table,[role=grid],[class*=record],input"))';
// Both sides stamp this on the sortable column header, so it is the shared "table hydrated" signal.
const TABLE_READY = '[aria-roledescription="draggable"]';

// ---- auth / seeding ---------------------------------------------------------------
async function gotoPeople() {
  await session.goto(`${ORIGIN}/objects/people`);
  await waitFor('Boolean(document.querySelector("table,[role=grid],[class*=record-table],[class*=record-index],input"))', 60000);
  await delay(2500);
  await ev(INSTALL);
  await waitFor('Boolean(window.__Q)', 5000);
}

const ORIGIN = (SIDE === 'port'
  ? args.origin ?? JSON.parse(readFileSync(PORT_TOKEN, 'utf8')).origin
  : args.origin ?? JSON.parse(readFileSync(REF_CREDS, 'utf8')).origin).replace(/\/$/, '');

async function authRef() {
  const creds = JSON.parse(readFileSync(REF_CREDS, 'utf8'));
  await session.goto(`${ORIGIN}/welcome`);
  await waitFor('document.readyState === "complete"', 40000);
  await delay(1500);
  await ev(`try{localStorage.setItem('themeMode',${JSON.stringify(THEME)});localStorage.setItem('nudge.theme',${JSON.stringify(THEME)});}catch(e){}`);
  const gate = '([...document.querySelectorAll("button,a,div,span,p,input")].filter((e)=>/^continue$/i.test((e.textContent||"").trim())).sort((a,b)=>a.children.length-b.children.length)[0])';
  await ev(INSTALL);
  if (await ev(`Boolean(${gate})`)) {
    const pt = await ev(`(() => { const el = ${gate}; el.scrollIntoView({block:'center'}); const r = el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()`);
    const { x, y } = JSON.parse(pt);
    await clickPt(x, y);
  }
  await delay(1800);
  await waitFor('Boolean(document.querySelector("input"))', 40000);
  await ev(INSTALL);
  const emailInput = '([...document.querySelectorAll("input")].find((i)=>/email/i.test(i.placeholder||i.type||""))||document.querySelector("input"))';
  const pt = await ev(`(() => { const el = ${emailInput}; if(!el) return null; const r = el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()`);
  if (pt) {
    const { x, y } = JSON.parse(pt);
    await clickPt(x, y);
  }
  await session.insertText(creds.email);
  await delay(700);
  await ev(`(() => { const b=[...document.querySelectorAll("button")].find((x)=>/sign in|continue|next|log in/i.test(x.textContent||"")); if(b) b.click(); })()`);
  await delay(1600);
  await waitFor('Boolean(document.querySelector("input[type=password]"))', 40000);
  const ppt = await ev('(() => { const el=document.querySelector("input[type=password]"); if(!el) return null; const r=el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()');
  if (ppt) {
    const { x, y } = JSON.parse(ppt);
    await clickPt(x, y);
  }
  await session.insertText(creds.password);
  await delay(700);
  await ev(`(() => { const b=[...document.querySelectorAll("button")].find((x)=>/sign in|continue|next|log in/i.test(x.textContent||"")); if(b) b.click(); })()`);
  const ok = await waitFor('!location.pathname.startsWith("/welcome")', 90000);
  await delay(3500);
  return { loginOk: ok };
}

async function authPort() {
  const seeded = JSON.parse(readFileSync(PORT_TOKEN, 'utf8'));
  await session.goto(`${ORIGIN}/welcome`);
  await waitFor('document.readyState === "complete"', 40000);
  await session.storage({
    'nudge.token': seeded.token,
    'nudge.workspaceId': seeded.workspaceId,
    'nudge.serverUrl': seeded.origin ?? ORIGIN,
    'nudge.theme': THEME,
  });
  await session.goto(`${ORIGIN}/objects/people`);
  await waitFor(READY_PRED, 90000);
  await delay(2500);
  await ev(INSTALL);
  return { loginOk: true };
}

// ---- recon ------------------------------------------------------------------------
async function recon() {
  mkdirSync(join(ROOT, '_recon'), { recursive: true });
  if (SIDE === 'port') await authPort();
  else await authRef();
  await ev(INSTALL);
  await gotoPeople();
  const peopleUrl = await hrefNow();
  const people = await q('domProbe');
  const rowTexts = await ev('JSON.stringify([...document.querySelectorAll("tr,[role=\\"row\\"]")].slice(0,6).map((r)=>r.innerText.replace(/\\s+/g," ").trim().slice(0,60)))');
  await session.goto(`${ORIGIN}/welcome`);
  await delay(2500);
  await ev(INSTALL);
  const welcome = await q('domProbe');
  const out = { meta: { side: SIDE, theme: THEME, origin: ORIGIN, viewport: { w: WIDTH, h: HEIGHT, dpr: 2 }, at: new Date().toISOString() }, landedUrls: { people: peopleUrl, welcome: await hrefNow() }, peopleRows: JSON.parse(rowTexts), people, welcome };
  const file = join(ROOT, '_recon', `${SIDE}-${THEME}-recon.json`);
  writeFileSync(file, JSON.stringify(out, null, 2));
  process.stdout.write(`wrote ${file}\n`);
  process.stdout.write(`people: scheme=${people.scheme} focus=${JSON.stringify(people.focus && people.focus.tag)} gridRole=${people.table.gridRole} rows=${people.table.rowCount}\n`);
  process.stdout.write(`dragTargets: ${people.dragTargets.length} -> ${people.dragTargets.slice(0, 6).map((d) => `${d.tag}.${d.cls}[roledesc=${d.roledesc},draggable=${d.draggable},cursor=${d.cursor}]`).join(' ')}\n`);
  process.stdout.write(`triggers(with label): ${people.triggers.filter((t) => t.label).slice(0, 40).map((t) => t.label).join(' | ')}\n`);
  process.stdout.write(`welcome: ${welcome.pathname} triggers: ${welcome.triggers.filter((t) => t.label).slice(0, 20).map((t) => t.label).join(' | ')}\n`);
  process.stdout.write(`lsAuthKeys ${JSON.stringify(welcome.lsAuthKeys)}\n`);
}

// ---- interactive probe: find the real selectors/triggers per scenario --------------
async function overlayRoots() {
  const raw = await ev(`(() => {
    const sels = ['[role=dialog]','[aria-modal="true"]','.t-dialog-popup','[data-dropdown-content]','[data-side-panel]','.record-side-panel','.command-menu-panel','.t-toast-viewport','[aria-label="Notifications"]','[class*=popup]','[class*=overlay]','[class*=dialog]','[class*=toast]','[class*=side-panel]'];
    const hits = sels.map((sel) => ({ sel, total: document.querySelectorAll(sel).length, nodes: [...document.querySelectorAll(sel)].slice(0,4).map((el) => { const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return { tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class')||'').toString().slice(0,70), role: el.getAttribute('role'), testid: el.getAttribute('data-testid'), state: el.getAttribute('data-state'), rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }, z: s.zIndex, pos: s.position, op: s.opacity, disp: s.display, children: el.children.length, nodes: el.querySelectorAll('*').length }; }) }));
    const bodyKids = [...document.body.children].map((el) => { const r = el.getBoundingClientRect(); return { tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class')||'').toString().slice(0,50), role: el.getAttribute('role'), rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }, children: el.children.length, nodes: el.querySelectorAll('*').length }; });
    return JSON.stringify({ hits: hits.filter((h) => h.total > 0), bodyKids, focus: window.__Q.focusInfo() });
  })()`);
  return JSON.parse(raw);
}

async function probe() {
  mkdirSync(join(ROOT, '_recon'), { recursive: true });
  const out = { meta: { side: SIDE, theme: THEME, origin: ORIGIN, at: new Date().toISOString() }, steps: {} };
  await gotoPeople();

  out.steps.tableContract = JSON.parse(await ev(`(() => {
    const rowSel = ['[data-testid^="row-id-"]','[role=row]','tr','.record-table-row'];
    const cellSel = ['[role=cell]','[role=gridcell]','td','.record-table-cell','[data-testid="editable-cell-display-mode"]','[class*=record-table-cell]'];
    const grab = (sels) => sels.map((sel) => ({ sel, n: document.querySelectorAll(sel).length })).filter((x) => x.n);
    const firstRow = [...document.querySelectorAll('[data-testid^="row-id-"],[role=row],tr,.record-table-row')].find((r) => /Bob Diaz/.test(r.innerText || '')) || null;
    return JSON.stringify({
      rows: grab(rowSel), cells: grab(cellSel),
      grid: grab(['[role=grid]','[role=treegrid]','table']),
      rowAttrs: firstRow ? { tag: firstRow.tagName.toLowerCase(), cls: (firstRow.getAttribute('class')||'').slice(0,60), role: firstRow.getAttribute('role'), tabindex: firstRow.getAttribute('tabindex'), testid: firstRow.getAttribute('data-testid'), children: [...firstRow.children].slice(0,9).map((c) => ({ tag: c.tagName.toLowerCase(), cls: (c.getAttribute('class')||'').toString().split(/\\s+/).slice(0,2).join(' '), role: c.getAttribute('role'), tabindex: c.getAttribute('tabindex'), testid: c.getAttribute('data-testid'), text: (c.innerText||'').replace(/\\s+/g,' ').trim().slice(0,20), cursor: getComputedStyle(c).cursor, rect: { w: Math.round(c.getBoundingClientRect().width), h: Math.round(c.getBoundingClientRect().height), x: Math.round(c.getBoundingClientRect().x) } })) } : null,
      tabindexNodes: [...document.querySelectorAll('[tabindex]')].slice(0, 40).map((el) => ({ tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class')||'').toString().split(/\\s+/)[0], role: el.getAttribute('role'), tabindex: el.getAttribute('tabindex'), text: (el.getAttribute('aria-label')||el.innerText||'').replace(/\\s+/g,' ').trim().slice(0,26) })),
      dragHandles: [...document.querySelectorAll('[aria-roledescription="draggable"]')].slice(0,4).map((el) => ({ tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class')||'').toString().slice(0,50), role: el.getAttribute('role'), tabindex: el.getAttribute('tabindex'), describedby: el.getAttribute('aria-describedby'), rect: { x: Math.round(el.getBoundingClientRect().x), y: Math.round(el.getBoundingClientRect().y), w: Math.round(el.getBoundingClientRect().width), h: Math.round(el.getBoundingClientRect().height) }, cursor: getComputedStyle(el).cursor, transition: [getComputedStyle(el).transitionProperty, getComputedStyle(el).transitionDuration].join(' / ') })),
      cellDrag: [...document.querySelectorAll('.cell-drag,[class*=cell-drag]')].slice(0,3).map((el) => ({ cls: (el.getAttribute('class')||'').toString().slice(0,40), role: el.getAttribute('role'), cursor: getComputedStyle(el).cursor, rect: { x: Math.round(el.getBoundingClientRect().x), w: Math.round(el.getBoundingClientRect().width), h: Math.round(el.getBoundingClientRect().height) } })),
    });
  })()`));

  // modal: Add column
  const addCol = await clickSel('button[aria-label="Add column"],[aria-label="Add column"],.record-table-column-add-column-button');
  await delay(700);
  out.steps.modal = { clicked: addCol, ...(await overlayRoots()) };
  out.steps.modal.sample = JSON.parse(await ev(`(() => { const el=document.querySelector('[role=dialog],[data-dropdown-content],.t-dialog-popup,[class*=popup]'); if(!el) return 'null'; const nodes=[...el.querySelectorAll('*')].slice(0,25).map((n)=>({tag:n.tagName.toLowerCase(),cls:(n.getAttribute('class')||'').toString().split(/\\s+/).slice(0,2).join(' '),role:n.getAttribute('role'),tabindex:n.getAttribute('tabindex'),text:(n.innerText||'').replace(/\\s+/g,' ').trim().slice(0,26)})); return JSON.stringify({cls:(el.getAttribute('class')||'').slice(0,60),role:el.getAttribute('role'),nodes}); })()`));
  await pressEscape();
  await delay(500);
  out.steps.modalClosed = await overlayRoots();

  // side panel: click record name
  const sp = await clickRecordName('Bob Diaz');
  await delay(1200);
  out.steps.sidePanel = { clicked: sp, ...(await overlayRoots()) };
  out.steps.sidePanel.panel = JSON.parse(await ev(`(() => { const el=document.querySelector('[data-side-panel],.record-side-panel,[role=dialog]'); if(!el) return 'null'; const items=[...el.querySelectorAll("button,[role=\\"menuitem\\"],[aria-label]")].slice(0,25).map((b)=>({tag:b.tagName.toLowerCase(),cls:(b.getAttribute('class')||'').toString().split(/\\s+/).slice(0,2).join(' '),label:(b.getAttribute('aria-label')||b.innerText||'').replace(/\\s+/g,' ').trim().slice(0,32),rect:{x:Math.round(b.getBoundingClientRect().x),y:Math.round(b.getBoundingClientRect().y),w:Math.round(b.getBoundingClientRect().width)}})); return JSON.stringify({tag:el.tagName.toLowerCase(),cls:(el.getAttribute('class')||'').toString().slice(0,70),attrs:{'data-side-panel':el.getAttribute('data-side-panel'),'data-click-outside-id':el.getAttribute('data-click-outside-id'),role:el.getAttribute('role'),'aria-label':el.getAttribute('aria-label'),tabindex:el.getAttribute('tabindex')},rect:(()=>{const r=el.getBoundingClientRect();return{x:Math.round(r.x),y:Math.round(r.y),w:Math.round(r.width),h:Math.round(r.height)};})(),items}); })()`));
  // options menu inside the side panel
  const opt = await clickSel('button[aria-label="Options"],[aria-label="Options"]');
  await delay(700);
  out.steps.sidePanelOptions = { clicked: opt, ...(await overlayRoots()) };
  out.steps.sidePanelOptions.menuItems = JSON.parse(await ev(`JSON.stringify([...document.querySelectorAll('[role=menuitem],[role=option],[role=menuitemradio]')].slice(0,20).map((m)=>({tag:m.tagName.toLowerCase(),text:(m.innerText||'').replace(/\\s+/g,' ').trim().slice(0,34),role:m.getAttribute('role'),tabindex:m.getAttribute('tabindex'),cls:(m.getAttribute('class')||'').toString().split(/\\s+/)[0]})))`));
  await pressEscape();
  await delay(300);
  await pressEscape();
  await delay(700);
  out.steps.afterPanelEscape = await overlayRoots();

  // drag: pointer down on the first draggable header, move, sample, escape
  const handle = await ev(`(() => { const el=document.querySelector('[aria-roledescription="draggable"]'); if(!el) return null; el.scrollIntoView({block:'center',inline:'center'}); const r=el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2,w:r.width,h:r.height,cursor:getComputedStyle(el).cursor}); })()`);
  if (handle) {
    const h = JSON.parse(handle);
    await ev('window.__Q.startRecording(null)');
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: h.x, y: h.y });
    await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: h.x, y: h.y, button: 'left', buttons: 1 });
    for (let i = 1; i <= 8; i += 1) {
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: h.x + i * 30, y: h.y + 4, buttons: 1 });
      await delay(50);
    }
    await delay(200);
    out.steps.drag = { handle: h, ...(await overlayRoots()) };
    out.steps.drag.ghosts = JSON.parse(await ev(`JSON.stringify([...document.querySelectorAll('[class*=drag],[data-dragging],[class*=clone],[class*=ghost],[class*=placeholder]')].slice(0,10).map((el)=>{const r=el.getBoundingClientRect();const s=getComputedStyle(el);return{tag:el.tagName.toLowerCase(),cls:(el.getAttribute('class')||'').toString().split(/\\s+/).slice(0,3).join(' '),role:el.getAttribute('role'),rect:{x:Math.round(r.x),y:Math.round(r.y),w:Math.round(r.width),h:Math.round(r.height)},op:s.opacity,shadow:s.boxShadow.slice(0,60),z:s.zIndex,pos:s.position,anim:s.animationName+' '+s.animationDuration};}))`));
    out.steps.drag.body = await ev('JSON.stringify({cls:document.body.className,rects:[...document.body.children].map((e)=>({tag:e.tagName.toLowerCase(),cls:(e.getAttribute("class")||"").toString().split(/\\s+/)[0],nodes:e.querySelectorAll("*").length}))})');
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: h.x, y: h.y + 4, buttons: 1 });
    await delay(80);
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: h.x, y: h.y + 4, button: 'left', buttons: 0 });
    await delay(400);
    out.steps.drag.released = JSON.parse(await ev('JSON.stringify(window.__Q.stopRecording())'));
    out.steps.drag.headerOrder = await ev(`JSON.stringify([...document.querySelectorAll('[aria-roledescription="draggable"]')].map((el)=>(el.innerText||'').replace(/\\s+/g,' ').trim().slice(0,16)))`);
  }

  // focus flow
  await resetTo('/objects/people');
  const focusTrail = [];
  const ROVING_SEL = '[aria-roledescription="draggable"]';
  focusTrail.push({ step: 'initial', focus: JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())')) });
  for (let i = 0; i < 4; i += 1) {
    await pressTab();
    await delay(260);
    const focus = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
    const roving = JSON.parse(await ev(`JSON.stringify(window.__Q.roving(${JSON.stringify(ROVING_SEL)}))`));
    focusTrail.push({ step: 'tab' + (i + 1), focus, rovingActive: roving ? roving.activeInRoot : null });
  }
  await ev(`(() => { const el=document.querySelector('[aria-roledescription="draggable"]'); if(el) el.focus(); })()`);
  await delay(200);
  focusTrail.push({ step: 'focusedHeader', focus: JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())')) });
  for (const k of ['Space', 'ArrowRight', 'Escape']) {
    if (k === 'Space') await pressSpace(); else if (k === 'Escape') await pressEscape(); else await arrow('Right');
    await delay(320);
    focusTrail.push({ step: 'key-' + k, focus: JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())')), dragNodes: await ev('document.querySelectorAll("[class*=drag],[class*=clone]").length') });
  }
  out.steps.focus = focusTrail;

  // toast candidates: auth-page forgot-password flow
  await session.cdp('Network.clearBrowserCookies').catch(() => {});
  await session.goto(`${ORIGIN}/welcome`);
  await delay(2500);
  await ev(INSTALL);
  const toastProbe = { path: await ev('location.pathname') };
  if (/welcome|sign-in/.test(toastProbe.path)) {
    const em = await ev(`(() => { const el=[...document.querySelectorAll("input")].find((i)=>/email/i.test(i.placeholder||i.type||""))||document.querySelector("input"); if(!el) return null; const r=el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()`);
    if (em) {
      const p = JSON.parse(em);
      await clickPt(p.x, p.y);
      await session.insertText('no-such-user-216b@nowhere.test');
      await delay(400);
      await ev('(() => { const b=[...document.querySelectorAll("button")].find((x)=>/continue|next/i.test(x.textContent||"")); if(b) b.click(); })()');
      await delay(2500);
      toastProbe.afterContinue = { path: await ev('location.pathname'), ...(await overlayRoots()) };
      await ev('(() => { const b=[...document.querySelectorAll("button,a")].find((x)=>/forgot/i.test(x.textContent||"")); if(b) b.click(); })()');
      await delay(1800);
      toastProbe.forgot = await overlayRoots();
      toastProbe.toastNodes = JSON.parse(await ev(`JSON.stringify([...document.querySelectorAll('.t-toast-item,.t-toast,[class*=toast]')].slice(0,6).map((el)=>{const r=el.getBoundingClientRect();const s=getComputedStyle(el);return{tag:el.tagName.toLowerCase(),cls:(el.getAttribute('class')||'').toString().slice(0,60),role:el.getAttribute('role'),text:(el.innerText||'').replace(/\\s+/g,' ').trim().slice(0,60),rect:{x:Math.round(r.x),y:Math.round(r.y),w:Math.round(r.width),h:Math.round(r.height)},op:s.opacity,transition:[s.transitionProperty,s.transitionDuration,s.transitionTimingFunction].join(' / '),anim:s.animationName+' '+s.animationDuration};}))`));
    }
  }
  out.steps.toastAuthPath = toastProbe;

  const file = join(ROOT, '_recon', `${SIDE}-${THEME}-probe.json`);
  writeFileSync(file, JSON.stringify(out, null, 2));
  process.stdout.write('wrote ' + file + '\n');
  process.stdout.write('modal roots: ' + JSON.stringify((out.steps.modal.hits || []).map((h) => `${h.sel}=${h.total}`)) + '\n');
  process.stdout.write('side panel: ' + JSON.stringify(out.steps.sidePanel.panel && out.steps.sidePanel.panel.attrs) + '\n');
  process.stdout.write('panel items: ' + JSON.stringify((out.steps.sidePanel.panel?.items || []).slice(0, 10).map((i) => i.label)) + '\n');
  process.stdout.write('menu items: ' + JSON.stringify((out.steps.sidePanelOptions.menuItems || []).map((i) => i.text)) + '\n');
  process.stdout.write('drag ghosts: ' + JSON.stringify((out.steps.drag?.ghosts || []).slice(0, 4).map((g) => `${g.cls} ${g.rect.w}x${g.rect.h}`)) + '\n');
  process.stdout.write('toast: ' + JSON.stringify((toastProbe.toastNodes || []).slice(0, 3).map((t) => t.cls + '|' + t.text)) + '\n');
  process.stdout.write('tableContract: ' + JSON.stringify(out.steps.tableContract.rows) + ' ' + JSON.stringify(out.steps.tableContract.cells) + '\n');
}

// ---- capture: two-sided legs per scenario -----------------------------------------
const INSTALL_MARK = `(() => {
  window.__Q.markPre = () => { let i = 0; for (const el of document.querySelectorAll('*')) el.setAttribute('data-qpre', String(i++)); return i; };
  // Baseline the geometry/style of every marked node so a drag that restyles an existing cell (no portal) is still detectable.
  window.__Q.snapPre = () => {
    const snap = {};
    for (const el of document.querySelectorAll('[data-qpre]')) {
      const s = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      snap[el.getAttribute('data-qpre')] = { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height), tr: s.transform, op: s.opacity, z: s.zIndex, pos: s.position, sh: s.boxShadow.slice(0, 40) };
    }
    window.__Q._snap = snap;
    return Object.keys(snap).length;
  };
  window.__Q.tagNew = (hintArg) => {
    const needle = String(hintArg || '').trim();
    const dragCls = /drag|clone|ghost|placeholder|drop|dragging|over/i;
    const snap = window.__Q._snap || {};
    const out = [];
    for (const el of document.querySelectorAll('body *')) {
      const key = el.getAttribute('data-qpre');
      const s = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      const cls = (el.getAttribute('class') || '').toString().slice(0, 60);
      const znum0 = parseInt(s.zIndex, 10);
      let isNew = false;
      let moved = 0;
      let styleChanged = false;
      if (key === null) {
        isNew = true;
        if (!((s.position === 'fixed' || s.position === 'absolute') && (r.width >= 20 || el.children.length > 0))) continue;
      } else {
        const b = snap[key];
        if (!b) continue;
        moved = Math.max(Math.abs(Math.round(r.x) - b.x), Math.abs(Math.round(r.y) - b.y));
        styleChanged = s.transform !== b.tr || s.opacity !== b.op || s.zIndex !== b.z || s.boxShadow.slice(0, 40) !== b.sh;
        if (!styleChanged && moved < 2) continue;
        if (r.width < 4 && r.height < 4) continue;
      }
      const znum = Number.isFinite(znum0) ? znum0 : 0;
      out.push({
        el,
        isNew,
        moved,
        styleChanged,
        tag: el.tagName.toLowerCase(),
        cls,
        text: (el.innerText || '').replace(/\s+/g, ' ').trim().slice(0, 40),
        role: el.getAttribute('role'),
        rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
        pos: s.position,
        z: s.zIndex,
        op: s.opacity,
        transform: s.transform,
        shadow: s.boxShadow.slice(0, 60),
        area: r.width * r.height,
        znum,
        kids: el.querySelectorAll('*').length,
      });
    }
    out.forEach((o) => {
      o.dragish = dragCls.test(o.cls) ? 1 : 0;
      o.hintHit = needle && o.text && o.text.indexOf(needle) >= 0 ? 1 : 0;
      // A portal clone wins over a restyled in-place cell; inside that group the strongest visual change wins.
      o.tier = (o.isNew && o.hintHit && o.dragish ? 6 : o.isNew && o.hintHit ? 5 : o.isNew && o.dragish ? 4 : o.hintHit && o.dragish && o.styleChanged ? 3 : o.hintHit && o.styleChanged ? 2 : o.dragish && o.styleChanged ? 1 : 0);
    });
    out.sort((a, b) => (b.tier - a.tier) || (b.moved - a.moved) || (b.znum - a.znum) || (a.area - b.area) || (b.kids - a.kids));
    const plain = [];
    out.forEach((o, idx) => {
      o.el.setAttribute('data-qnew', idx === 0 ? 'top' : 'other');
      plain.push({ tag: o.tag, cls: o.cls, role: o.role, text: o.text, rect: o.rect, pos: o.pos, z: o.z, op: o.op, transform: o.transform, shadow: o.shadow, area: Math.round(o.area), kids: o.kids, isNew: o.isNew, moved: o.moved, styleChanged: o.styleChanged, dragish: o.dragish, hintHit: o.hintHit, tier: o.tier, rank: idx === 0 ? 'top' : 'other' });
    });
    return plain;
  };
  window.__Q.clearMarks = () => { document.querySelectorAll('[data-qnew],[data-qpre]').forEach((el) => { el.removeAttribute('data-qnew'); el.removeAttribute('data-qpre'); }); return 'cleared'; };
  return 'mark-ok';
})()`;

const SEL = {
  modal: '[role=dialog]',
  'side-panel': '[data-side-panel]',
  toast: '[role=region][aria-label="Notifications"]',
  drag: '[data-qnew="top"]',
  'command-menu': '.command-menu-panel,[data-testid="command-menu"],[data-testid="command-menu-search"]',
};

const STYLE_CSV_PROPS = [
  'position', 'z-index', 'inset', 'top', 'left', 'right', 'bottom', 'width', 'height',
  'border-radius', 'box-shadow', 'background-color', 'color', 'font-size', 'font-weight',
  'opacity', 'transform', 'transition-property', 'transition-duration', 'transition-timing-function',
  'animation-name', 'animation-duration', 'animation-timing-function', 'outline-width', 'outline-style',
  'outline-color', 'outline-offset', 'backdrop-filter', 'cursor', 'padding', 'gap', 'display',
];

function writeBoxesCsv(path, nodes) {
  const head = ['i', 'parent', 'depth', 'tag', 'cls', 'role', 'tabindex', 'aria_label', 'x', 'y', 'w', 'h'];
  const rows = [head.join(',')];
  for (const n of nodes) {
    rows.push([
      n.i, n.p, n.d, n.tag, JSON.stringify(n.cls), JSON.stringify(n.attrs.role ?? ''), n.attrs.tabindex ?? '',
      JSON.stringify(n.attrs['aria-label'] ?? ''), n.rect.x, n.rect.y, n.rect.w, n.rect.h,
    ].join(','));
  }
  writeFileSync(path, rows.join('\n') + '\n');
}

function writeStyleCsv(path, nodes) {
  const rows = [['i', 'parent', 'tag', 'cls', 'x', 'y', 'w', 'h', ...STYLE_CSV_PROPS].join(',')];
  for (const n of nodes) {
    rows.push([
      n.i, n.p, n.tag, JSON.stringify(n.cls), n.rect.x, n.rect.y, n.rect.w, n.rect.h,
      ...STYLE_CSV_PROPS.map((p) => JSON.stringify(n.style[p] ?? '')),
    ].join(','));
  }
  writeFileSync(path, rows.join('\n') + '\n');
}

async function grabStep(sel, label) {
  const info = JSON.parse(await ev(`JSON.stringify(window.__Q.info(${JSON.stringify(sel)}))`));
  const focus = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
  let nodes = [];
  if (info.found) {
    nodes = JSON.parse(await ev(`JSON.stringify(window.__Q.serialize(window.__Q.pickOne(${JSON.stringify(sel)}), 700))`));
  }
  return { label, at: Date.now(), found: info.found, root: info, focus, nodeCount: nodes.length, nodes };
}

async function shoot(dir, prefix, step) {
  if (!step.found) return null;
  const r = step.root.rect;
  const x = Math.max(0, Math.round(r.x - 10));
  const y = Math.max(0, Math.round(r.y - 10));
  const width = Math.max(1, Math.min(WIDTH - x, Math.round(r.w + 20)));
  const height = Math.max(1, Math.min(HEIGHT - y, Math.round(r.h + 20)));
  const clip = await session.cdp('Page.captureScreenshot', { format: 'png', clip: { x, y, width, height, scale: 1 } });
  writeFileSync(join(dir, `${prefix}--${step.label}.png`), Buffer.from(clip.data, 'base64'));
  const full = await session.cdp('Page.captureScreenshot', { format: 'png' });
  writeFileSync(join(dir, `${prefix}--${step.label}-full.png`), Buffer.from(full.data, 'base64'));
  writeBoxesCsv(join(dir, `${prefix}--${step.label}-boxes.csv`), step.nodes);
  writeStyleCsv(join(dir, `${prefix}--${step.label}-style.csv`), step.nodes);
  return { clip: { x, y, width, height } };
}

async function recordOpen(sel, phases) {
  const from = Date.now();
  await ev(`window.__Q.startRecording(${JSON.stringify(sel)})`);
  phases.push({ label: 'open:start', from: from - 1, to: from });
}
async function recordStop(sel, phases, label) {
  const rec = JSON.parse(await ev('JSON.stringify(window.__Q.stopRecording())'));
  phases.push({ label: label + ':recorded', from: phases[phases.length - 1].to, to: Date.now() });
  return rec;
}

async function waitForSel(sel, ms = 6000) {
  const t0 = Date.now();
  while (Date.now() - t0 < ms) {
    const ok = await ev(`(() => { const el = window.__Q.pickOne(${JSON.stringify(sel)}); if (!el) return false; const r = el.getBoundingClientRect(); return r.width > 2 && r.height > 2; })()`);
    if (ok) return Date.now() - t0;
    await delay(16);
  }
  return null;
}
// Geometry has to be sampled once the enter transition has finished, otherwise a width animation
// (the side panel runs transition: width 0.3s) is reported as a size delta between the two sides.
// The subtree count is part of the same wait: an overlay whose content is still arriving reports a
// node count that depends on how busy the server was, not on what the app renders.
// Returns the ms spent waiting and whether both the box and the content stopped changing.
async function waitSettled(sel, ms = 4000) {
  const read = () => ev(`(() => { const el = window.__Q.pickOne(${JSON.stringify(sel)}); if (!el) return null; const r = el.getBoundingClientRect(); return [Math.round(r.x * 2) / 2, Math.round(r.y * 2) / 2, Math.round(r.width * 2) / 2, Math.round(r.height * 2) / 2, el.querySelectorAll('*').length]; })()`);
  const t0 = Date.now();
  let prev = await read();
  let stable = 0;
  while (Date.now() - t0 < ms) {
    await delay(60);
    const now = await read();
    if (!now || !prev) { prev = now; continue; }
    if (now.join(',') === prev.join(',')) {
      stable += 1;
      if (stable >= 2) return { settledMs: Date.now() - t0, stable: true, nodes: now[4] };
    } else {
      stable = 0;
    }
    prev = now;
  }
  return { settledMs: Date.now() - t0, stable: false, nodes: prev ? prev[4] : null };
}

async function waitForGone(sel, ms = 6000) {
  const t0 = Date.now();
  let closing = null;
  while (Date.now() - t0 < ms) {
    const st = JSON.parse(await ev(`(() => { const el = window.__Q.pickOne(${JSON.stringify(sel)}); if (!el) return JSON.stringify({ m: false }); const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return JSON.stringify({ m: true, w: Math.round(r.width), op: s.opacity, disp: s.display, anim: el.getAnimations ? el.getAnimations({ subtree: true }).length : 0 }); })()`));
    if (!st.m || st.w <= 1 || parseFloat(st.op) < 0.02 || st.disp === 'none') return { goneMs: Date.now() - t0, closing };
    if (!closing) closing = st;
    await delay(16);
  }
  return { goneMs: null, closing, capped: true };
}

// A widget that renders under a different role or hashed class on one side is still the same widget;
// resolve it through the node that took focus, or through the generic overlay roles, and record which
// route resolved it so the pair is auditable. Returns found:false plus a positioned-node inventory when
// nothing appeared at all, which is the difference between a selector gap and a missing behavior.
async function resolveOverlayFallback() {
  const raw = await ev(`(() => {
    const vis = (el) => { const r = el.getBoundingClientRect(); return r.width > 8 && r.height > 8; };
    const ae = document.activeElement;
    const focus = ae ? ae.tagName.toLowerCase() + '.' + String(ae.getAttribute('class') || '').slice(0, 24) : null;
    let hit = null, how = null;
    if (ae && /^(INPUT|TEXTAREA)$/.test(ae.tagName)) {
      // Both apps mount overlays as a direct child of body, so the portal root is the panel whether or
      // not it is itself positioned; a positioned ancestor alone misses a container that only offsets.
      for (let n = ae.parentElement; n && n !== document.documentElement; n = n.parentElement) {
        const s = getComputedStyle(n);
        const anchored = n.parentElement === document.body;
        if ((anchored && vis(n)) || ((s.position === 'fixed' || s.position === 'absolute') && vis(n))) {
          hit = n;
          how = anchored ? 'portal-root-of-focused-input' : 'focused-input-ancestor';
          break;
        }
      }
    }
    if (!hit) {
      for (const sel of ['[role=dialog]', '[role=listbox]', '[class*=command-menu]', '[class*=menu-panel]']) {
        const el = [...document.querySelectorAll(sel)].find(vis);
        if (el) { hit = el; how = 'selector:' + sel; break; }
      }
    }
    const inventory = [...document.querySelectorAll('body *')]
      .filter((el) => { const s = getComputedStyle(el); const r = el.getBoundingClientRect(); return (s.position === 'fixed' || s.position === 'absolute') && r.width > 60 && r.height > 40 && s.visibility !== 'hidden' && parseFloat(s.opacity) > 0.02; })
      .slice(0, 8)
      .map((el) => { const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return { tag: el.tagName.toLowerCase(), cls: String(el.getAttribute('class') || '').slice(0, 44), role: el.getAttribute('role'), text: (el.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 48), rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }, z: s.zIndex, kids: el.querySelectorAll('*').length }; });
    if (!hit) return JSON.stringify({ found: false, focus, inventory });
    hit.setAttribute('data-qcapture', 'fb');
    const r = hit.getBoundingClientRect();
    const s = getComputedStyle(hit);
    return JSON.stringify({
      found: true, how, focus, inventory,
      tag: hit.tagName.toLowerCase(), cls: String(hit.getAttribute('class') || '').slice(0, 60), role: hit.getAttribute('role'),
      rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
      transition: [s.transitionProperty, s.transitionDuration, s.transitionTimingFunction].join(' / '),
      animation: s.animationName + ' ' + s.animationDuration,
    });
  })()`);
  return JSON.parse(raw);
}

async function resetTo(page, readySel) {
  await pressEscape();
  await delay(100);
  await pressEscape();
  await delay(100);
  await session.goto(`${ORIGIN}${page}`);
  await waitFor(READY_PRED, 45000);
  // The toast leg deliberately signs out, so a later scenario can bounce to /welcome; re-seed instead of capturing the sign-in page.
  let reauth = 'none';
  if (await ev('location.pathname === "/welcome" || /Continue|Sign in|Log in/i.test((document.body.innerText || "").slice(0, 400))')) {
    reauth = SIDE;
    if (SIDE === 'port') await authPort();
    else await authRef();
    await session.goto(`${ORIGIN}${page}`);
    await waitFor(READY_PRED, 45000);
  }
  await ev(INSTALL);
  await ev(INSTALL_MARK);
  // The table hydrates after first paint; triggering before the column handles exist loses the rep.
  const readyMs = readySel ? await waitForSel(readySel, 25000) : 0;
  await delay(1500);
  await ev(INSTALL);
  await ev(INSTALL_MARK);
  // An expired session renders "Something went wrong", which would otherwise pass for an empty overlay.
  const banner = await ev('(() => { const t = (document.body.innerText || "").replace(/\\s+/g, " "); const m = t.match(/Token has expired|Something went wrong|Unauthorized|Please log in/i); return m ? m[0] : null; })()');
  if (banner) throw new Error(`SESSION_INVALID:${banner} — re-mint the token before this leg`);
  return { readySel: readySel || null, readyMs, reauth };
}

async function gotoAuthFresh() {
  await session.cdp('Network.clearBrowserCookies').catch(() => {});
  await ev("try{localStorage.clear();}catch(e){}").catch(() => {});
  await session.goto(`${ORIGIN}/welcome`);
  await waitFor('document.readyState === "complete"', 40000);
  await delay(2000);
  await ev(INSTALL);
  await ev(INSTALL_MARK);
}

// -- trigger implementations --------------------------------------------------------
const ADD_COLUMN_SEL = '[aria-label="Add column"],.record-table-column-add-column-button,[data-testid*=add-column],[class*=add-column]';
// The palette opens on a chord; which chord is app state, not a guess, so both masks are tried
// and the one that actually grew the panel is the one recorded for the rep.
async function triggerCommandMenu() {
  const count = () => ev(`document.querySelectorAll(${JSON.stringify(SEL['command-menu'])}).length`);
  // A palette that renders under hashed classes never grows the pinned selector, so the chord is
  // credited when it moves focus into a text field; the leg then resolves the root structurally.
  const focusInput = () => ev(`/^(INPUT|TEXTAREA)$/.test((document.activeElement || {}).tagName || '')`);
  const before = await count();
  const beforeFocus = await focusInput();
  const tried = [];
  for (const mods of [4, 2]) {
    await key('k', 'KeyK', 75, mods, 'k');
    await delay(220);
    const n = await count();
    const f = await focusInput();
    tried.push({ mods, n, focusInput: f });
    if (n > before) return { ok: true, how: mods === 4 ? 'meta+k' : 'ctrl+k', before, tried };
    if (f && !beforeFocus) return { ok: true, how: `${mods === 4 ? 'meta' : 'ctrl'}+k:focus-signal`, before, tried };
  }
  // The reference styles with hashed emotion classes and its chord listener needs page focus, so
  // fall back to the semantic trigger the app itself renders and record which one opened the panel.
  const clicked = await ev(`(() => {
    const rx = /^(search|command menu|open command menu)/i;
    const cands = [...document.querySelectorAll('button,a,[role=button],[aria-label]')]
      .filter((el) => rx.test((el.getAttribute('aria-label') || '') + ' ' + (el.innerText || '').replace(/\\s+/g, ' ').trim()))
      .filter((el) => el.querySelectorAll('*').length <= 6);
    const el = cands[0];
    if (!el) return null;
    el.scrollIntoView({ block: 'center' });
    const r = el.getBoundingClientRect();
    el.click();
    return JSON.stringify({ label: ((el.getAttribute('aria-label') || '') + ' ' + (el.innerText || '')).replace(/\\s+/g, ' ').trim().slice(0, 40), x: Math.round(r.x), y: Math.round(r.y) });
  })()`);
  await delay(300);
  const n = await count();
  if (n > before) return { ok: true, how: 'trigger-click', before, tried, clicked, n };
  return { ok: false, how: 'no-panel', before, tried, clicked, n, url: await hrefNow() };
}
async function triggerAddColumn() {
  const up = await waitForSel(ADD_COLUMN_SEL, 15000);
  if (up === null) return { error: 'NO_ADD_COLUMN_BUTTON' };
  return clickSel(ADD_COLUMN_SEL);
}
async function triggerRecordName() {
  // The name cell is virtualised: retry until a row carrying the seeded record is actually painted.
  for (let attempt = 0; attempt < 12; attempt += 1) {
    const hit = await clickRecordName('Bob Diaz');
    if (hit) return hit;
    await delay(500);
  }
  return { error: 'NO_RECORD_NAME_CELL' };
}
async function triggerToastPath() {
  const mark = await ev(`(() => {
    const el = [...document.querySelectorAll('input')].find((i) => /email/i.test((i.placeholder || '') + ' ' + (i.type || ''))) || document.querySelector('input');
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
  })()`);
  if (!mark) return 'NO_EMAIL_INPUT';
  const p = JSON.parse(mark);
  // A fixed address hits the reset rate limit after a few runs and the toast stops appearing,
  // which looks like a missing overlay rather than a throttled request.
  const email = `no-such-user-${Date.now().toString(36)}@nowhere.test`;
  await clickPt(p.x, p.y);
  await session.insertText(email);
  await delay(500);
  await ev('(() => { const b = [...document.querySelectorAll("button")].find((x) => /continue|next/i.test(x.textContent || "")); if (b) b.click(); return b ? "continue" : null; })()');
  await delay(2200);
  await ev('(() => { const b = [...document.querySelectorAll("button,a")].find((x) => /forgot/i.test(x.textContent || "")); if (b) b.click(); return b ? "forgot" : null; })()');
  return { trigger: 'email+continue+forgot', email };
}
// Column order read from the real header row (the drag clone is excluded so a mid-drag sample stays honest).
async function headerOrder() {
  const raw = await ev(`JSON.stringify([...document.querySelectorAll('[aria-roledescription="draggable"]')]
    .filter((el) => !el.closest('.record-column-drag-clone') && getComputedStyle(el).position !== 'fixed')
    .map((el) => (el.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 18)))`);
  return JSON.parse(raw);
}
let lastDrag = null;
async function triggerDrag() {
  const up = await waitForSel(TABLE_READY, 20000);
  const handle = await ev(`(() => {
    const el = document.querySelector('[aria-roledescription="draggable"]');
    if (!el) return null;
    el.scrollIntoView({ block: 'center', inline: 'center' });
    const r = el.getBoundingClientRect();
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width, h: r.height, cursor: getComputedStyle(el).cursor });
  })()`);
  if (!handle) {
    const diag = JSON.parse(await ev(`JSON.stringify((() => {
      const q = (s) => [...document.querySelectorAll(s)];
      return {
        url: location.pathname,
        roleDesc: q('[aria-roledescription]').slice(0, 6).map((e) => e.getAttribute('aria-roledescription') + ':' + (e.getAttribute('class') || '').toString().slice(0, 30)),
        draggableAttr: q('[draggable]').length,
        headerCells: q('[class*=header-cell],[class*=headerCell],th,[role=columnheader]').length,
        table: q('[class*=record-table],[role=grid],table').length,
        rows: q('[role=row],[class*=record-table-row],[data-testid^="row-id-"]').length,
        bodyText: (document.body.innerText || '').replace(/\\s+/g, ' ').slice(0, 160),
      };
    })())`));
    return { error: 'NO_DRAGGABLE_HANDLE', up, diag };
  }
  const h = JSON.parse(handle);
  const hint = await ev(`(() => { const el = document.querySelector('[aria-roledescription="draggable"]'); return el ? (el.innerText || '').replace(/\s+/g, ' ').trim().slice(0, 24) : ''; })()`);
  await ev('window.__Q.markPre()');
  await ev('window.__Q.snapPre()');
  lastDrag = h;
  lastDrag.hint = hint || '';
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: h.x, y: h.y });
  await delay(80);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: h.x, y: h.y, button: 'left', clickCount: 1, buttons: 1 });
  for (let i = 1; i <= 6; i += 1) {
    await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: h.x + i * 26, y: h.y + 4, buttons: 1 });
    await delay(40);
  }
  return {
    ok: true,
    point: h,
    target: { x: h.x + 6 * 26, y: h.y + 4 },
    up,
    handleCount: await ev(`document.querySelectorAll('[aria-roledescription="draggable"]').length`),
  };
}
async function releaseDrag(point, backToOrigin) {
  if (!point) return;
  const tx = backToOrigin ? point.x : point.x;
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: tx, y: point.y + 4, buttons: 1 });
  await delay(60);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: tx, y: point.y + 4, button: 'left', buttons: 0 });
}

const SCENARIOS_CFG = {
  'command-menu': {
    page: '/objects/people',
    sel: SEL['command-menu'],
    trigger: triggerCommandMenu,
    close: async () => pressEscape(),
  },
  modal: {
    page: '/objects/people',
    sel: SEL.modal,
    trigger: triggerAddColumn,
    close: async () => { await pressEscape(); return 'escape-pressed'; },
  },
  'side-panel': {
    page: '/objects/people',
    sel: SEL['side-panel'],
    // Both sides answer workspaceMember.openRecordIn = SIDE_PANEL, and the two implementations express
    // that mode differently: the reference keeps the index route and puts the record in a `?panel=`
    // query, the port renders the panel on the record route. Both shapes are the requested behavior,
    // so the guard accepts the set and the tally says which one each rep produced.
    routes: ['/objects/people', '/objects/people/:id'],
    trigger: triggerRecordName,
    close: async () => { await pressEscape(); return 'escape-pressed'; },
  },
  toast: {
    page: '/welcome',
    fresh: true,
    sel: SEL.toast,
    trigger: triggerToastPath,
    close: async () => {
      const clicked = await ev(`(() => {
        const root = document.querySelector('[data-qcapture="1"]') || document.querySelector(${JSON.stringify(SEL.toast)});
        if (!root) return 'no-root';
        const b = [...root.querySelectorAll('button,[role=button],[aria-label]')].find((x) => /dismiss|close/i.test((x.getAttribute('aria-label') || '') + ' ' + (x.textContent || '')));
        if (!b) return 'no-dismiss-button';
        b.click();
        return 'dismiss-clicked';
      })()`);
      if (clicked !== 'dismiss-clicked') {
        return 'auto-dismiss-watch';
      }
      return clicked;
    },
    dismissFallback: true,
  },
  drag: {
    page: '/objects/people',
    sel: SEL.drag,
    trigger: triggerDrag,
    close: async () => {
      if (!lastDrag) return 'no-drag-anchor';
      // Escape cancels the drag before the drop, so no view write is committed on the read-only reference.
      await pressEscape();
      await delay(120);
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: lastDrag.x, y: lastDrag.y + 4, buttons: 1 });
      await delay(80);
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: lastDrag.x, y: lastDrag.y + 4, button: 'left', buttons: 0 });
      await delay(120);
      return 'escape-cancel-then-release-at-origin';
    },
  },
  focus: {
    page: '/objects/people',
    sel: null,
  },
};

async function runOverlayRep(name, cfg, dir, prefix, rep) {
  const phases = [];
  const steps = [];
  const r = { rep, phases, steps };
  const ready = await resetTo(cfg.page || '/objects/people', cfg.fresh ? null : TABLE_READY);
  r.ready = ready;
  if (cfg.fresh) await gotoAuthFresh();
  r.urlBeforeTrigger = await hrefNow();
  if (name === 'drag') await ev('window.__Q.markPre()');
  await recordOpen(cfg.sel, phases);
  const from = Date.now();
  if (name === 'drag') r.headerOrderBefore = await headerOrder();
  const tTrig = Date.now();
  const trig = await cfg.trigger();
  r.trigger = trig;
  r.triggerMs = Date.now() - tTrig;
  let appearedMs = null;
  let capSel = cfg.sel;
  if (name === 'drag') {
    const t0 = Date.now();
    let tagged = [];
    let k = 0;
    let firstDetectedMs = null;
    // Keep the pointer jittering: the drag layer only publishes its preview while a drag event is live.
    while (Date.now() - t0 < 2500) {
      k += 1;
      const bx = lastDrag ? lastDrag.x + (k % 2 ? 12 : -12) : 0;
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: bx, y: (lastDrag ? lastDrag.y : 0) + 4, buttons: 1 }).catch(() => {});
      tagged = JSON.parse(await ev(`JSON.stringify(window.__Q.tagNew(${JSON.stringify((lastDrag && lastDrag.hint) || '')}))`));
      const top = tagged[0];
      // Record the first tick that saw a candidate at all. The 1200ms settle gate below is a harness choice,
      // so without this the reference (which restyles in place and never reaches tier>=4) would report the gate as latency.
      if (top && top.tier >= 1 && firstDetectedMs === null) firstDetectedMs = Date.now() - t0;
      if (top && top.tier >= 4) break;
      // No portal clone showed up: settle for the strongest restyled in-place node once the drag has had time to start.
      if (top && top.tier >= 1 && Date.now() - t0 > 1200) break;
      await delay(16);
    }
    r.newNodes = tagged;
    r.topNode = tagged[0] || null;
    r.settleGateMs = Date.now() - t0;
    r.firstDetectedMs = firstDetectedMs;
    appearedMs = firstDetectedMs === null ? Date.now() - t0 : firstDetectedMs;
    capSel = tagged.length ? SEL.drag : cfg.sel;
  } else {
    appearedMs = await waitForSel(cfg.sel, name === 'toast' ? 12000 : 6000);
    if (appearedMs === null) {
      // Record why the overlay never showed, so a failed leg is evidence rather than a silent 0.
      r.waitDiag = JSON.parse(await ev(`JSON.stringify((() => ({
        path: location.pathname,
        regions: [...document.querySelectorAll('[role=region],[role=alert],[role=status],[role=dialog]')].map((e) => (e.getAttribute('aria-label') || e.getAttribute('role') || '') + ':' + Math.round(e.getBoundingClientRect().height)),
        buttons: [...document.querySelectorAll('button,a')].map((b) => (b.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 24)).filter(Boolean).slice(0, 20),
        inputs: [...document.querySelectorAll('input')].map((i) => (i.placeholder || i.type || '') + '=' + String(i.value || '').slice(0, 30)).slice(0, 8),
        bodyText: (document.body.innerText || '').replace(/\\s+/g, ' ').slice(0, 400),
      }))())`));
    }
    const tagged = JSON.parse(await ev(`JSON.stringify(window.__Q.tagCapture(${JSON.stringify(cfg.sel)}))`));
    r.tagged = tagged;
    capSel = tagged.tagged ? '[data-qcapture="1"]' : cfg.sel;
    r.capSource = tagged.tagged ? 'primary' : null;
    if (!tagged.tagged) {
      // The reference's palette container is neither fixed nor absolute, so a selector miss is not proof
      // that nothing rendered. Resolve the overlay structurally and label the leg as fallback-sourced.
      const fb = await resolveOverlayFallback();
      r.fallback = { found: fb.found, how: fb.how || null, focus: fb.focus || null, inventory: fb.inventory || [] };
      if (fb.found) {
        capSel = '[data-qcapture="fb"]';
        r.capSource = 'fallback:' + fb.how;
        if (appearedMs === null) appearedMs = await waitForSel(capSel, 1500);
      }
    }
  }
  r.appearedMs = appearedMs;
  r.capSel = capSel;
  if (name === 'drag') {
    // The ghost tracks the pointer by design, so waiting for a stable box would only burn the timeout.
    await delay(120);
  } else {
    r.settle = await waitSettled(capSel, 4000);
  }
  const opened = await grabStep(capSel, 'opened');
  if (rep === 0) await shoot(dir, `${prefix}--${name}`, opened);
  steps.push(opened);
  r.landedUrl = await hrefNow();
  r.landedRoute = pathnameOf(r.landedUrl);
  if (name === 'side-panel') {
    // A pathname difference alone cannot tell a panel-over-list from a full-page record, and both sides
    // answer openRecordIn=SIDE_PANEL, so record what is still on screen behind the panel. `role=row` is
    // a port-side spelling (the reference's index exposes none even at rest), so the cross-side signal is
    // the draggable column handles, which both apps render.
    r.behindList = JSON.parse(await ev('JSON.stringify((() => ({ rows: document.querySelectorAll("[role=row]").length, grid: document.querySelectorAll("[role=grid],[role=table]").length, handles: document.querySelectorAll(\'[aria-roledescription="draggable"]\').length, search: location.search.slice(0, 80) }))())'));
  }
  if (name === 'drag') {
    r.midDragInventory = JSON.parse(await ev(`JSON.stringify([...document.querySelectorAll('[data-qnew],[class*="drag-clone"],[class*="drop-slot"],[class*="drag-select"],[class*="dragging"]')].slice(0, 10).map((el) => { const b = el.getBoundingClientRect(); const st = getComputedStyle(el); return { tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') || '').toString().slice(0, 60), qnew: el.getAttribute('data-qnew'), rect: { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height) }, pos: st.position, z: st.zIndex, opacity: st.opacity, transform: st.transform, shadow: st.boxShadow.slice(0, 80), transition: [st.transitionProperty, st.transitionDuration, st.transitionTimingFunction].join(' / '), anim: st.animationName + ' ' + st.animationDuration }; }))`));
    r.bodyClassMidDrag = await ev('document.body.className');
  }
  const openRec = await recordStop(capSel, phases, 'open');
  r.open = { appearedMs, ...summaryOfTiming(openRec) };
  r.rawOpenFrames = openRec.frames;
  r.rawOpenMutations = openRec.mutations;
  r.rawOpenStyleEvents = openRec.styleEvents;
  phases.push({ label: 'open:window', from, to: Date.now() });

  if (cfg.close) {
    await recordOpen(capSel, phases);
    const cfrom = Date.now();
    const how = await cfg.close();
    r.closeHow = how;
    await delay(24);
    const closing = await grabStep(capSel, 'closing');
    if (rep === 0) await shoot(dir, `${prefix}--${name}`, closing);
    steps.push(closing);
    const gone = await waitForGone(capSel, name === 'toast' ? 14000 : 6000);
    const closeRec = await recordStop(capSel, phases, 'close');
    r.exit = { goneMs: gone.goneMs, closingState: gone.closing, ...summaryOfTiming(closeRec) };
    r.rawCloseFrames = closeRec.frames;
    r.rawCloseStyleEvents = closeRec.styleEvents;
    phases.push({ label: 'close:window', from: cfrom, to: Date.now() });
    await delay(250);
    const closed = await grabStep(capSel, 'closed');
    steps.push(closed);
    if (rep === 0) {
      const full = await session.cdp('Page.captureScreenshot', { format: 'png' });
      writeFileSync(join(dir, `${prefix}--${name}--closed-full.png`), Buffer.from(full.data, 'base64'));
    }
  }
  r.landedUrlAfterClose = await hrefNow();
  if (name === 'drag') {
    r.headerOrderAfter = await headerOrder();
    r.midDragStyle = JSON.parse(await ev(`JSON.stringify([...document.querySelectorAll('[data-qnew="1"],[class*=drag-clone],[class*=drop-slot]')].slice(0, 8).map((el) => {
      const b = el.getBoundingClientRect();
      const s = getComputedStyle(el);
      return { tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') || '').toString().slice(0, 60), rect: { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height) }, pos: s.position, z: s.zIndex, opacity: s.opacity, transform: s.transform, shadow: s.boxShadow.slice(0, 80), transition: [s.transitionProperty, s.transitionDuration, s.transitionTimingFunction].join(' / ') };
    }))`));
    await ev('window.__Q.clearMarks()');
  }
  await drainWire();
  r.wire = wireSnapshot(phases);
  return r;
}

const FOCUS_KEYS = ['Tab', 'Tab', 'Tab', 'Tab', 'Tab', 'Tab'];
async function runFocusRep(dir, prefix, rep) {
  const phases = [];
  const trail = [];
  const r = { rep, phases, trail };
  r.ready = await resetTo('/objects/people', TABLE_READY);
  r.initialFocus = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
  r.tableContract = JSON.parse(await ev(`(() => {
    const q = (s) => [...document.querySelectorAll(s)];
    return JSON.stringify({
      roleRows: q('[role=row]').length, roleCells: q('[role=cell],[role=gridcell]').length,
      grid: q('[role=grid],[role=treegrid]').length, ariaActive: q('[aria-activedescendant]').map((e) => e.getAttribute('aria-activedescendant')),
      tabbable: q('[tabindex="0"]').length, tabbableMinus1: q('[tabindex="-1"]').length,
      dragHandles: q('[aria-roledescription="draggable"]').length,
      handlesTabindex: q('[aria-roledescription="draggable"]').slice(0, 8).map((e) => e.getAttribute('tabindex')),
      rowTabindex: q('.record-table-row,[data-testid^="row-id-"]').slice(0, 3).map((e) => ({ cls: (e.getAttribute('class') || '').toString().split(/\\s+/)[0], tabindex: e.getAttribute('tabindex'), role: e.getAttribute('role') })),
      describedby: q('[aria-describedby]').slice(0, 6).map((e) => ({ cls: (e.getAttribute('class') || '').toString().split(/\\s+/)[0], id: e.getAttribute('aria-describedby') })),
    });
  })()`));

  // a) tab order
  for (let i = 0; i < FOCUS_KEYS.length; i += 1) {
    await pressTab();
    await delay(200);
    const f = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
    trail.push({ kind: 'tab', hop: i + 1, focus: f });
    if (rep === 0) await shootFocus(dir, prefix, 'tab' + (i + 1), f);
  }

  // b) keyboard drag on a focused column handle (space pickup, arrows, escape cancel)
  const handleOk = await ev(`(() => { const el = document.querySelector('[aria-roledescription="draggable"]'); if (!el) return false; el.focus(); return document.activeElement === el; })()`);
  if (handleOk) {
    await recordOpen(null, phases);
    const f0 = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
    trail.push({ kind: 'handle-focus', hop: 0, focus: f0 });
    if (rep === 0) await shootFocus(dir, prefix, 'handle-focus', f0);
    await pressSpace();
    await delay(350);
    const f1 = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
    const dragNodes = JSON.parse(await ev(`JSON.stringify([...document.querySelectorAll('[class*=drag]')].slice(0, 6).map((el) => { const r2 = el.getBoundingClientRect(); const s = getComputedStyle(el); return { cls: (el.getAttribute("class") || "").toString().split(/\\s+/)[0], rect: { x: Math.round(r2.x), y: Math.round(r2.y), w: Math.round(r2.width), h: Math.round(r2.height) }, op: s.opacity, z: s.zIndex, pos: s.position }; }))`));
    trail.push({ kind: 'space', hop: 1, focus: f1, dragNodes });
    await arrow('Right');
    await delay(300);
    await arrow('Right');
    await delay(300);
    const f2 = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
    trail.push({ kind: 'arrow-right-x2', hop: 2, focus: f2 });
    const krec = await recordStop(null, phases, 'keyboard-drag');
    r.keyboardDragTiming = summaryOfTiming(krec);
    r.keyboardDragOrder = await ev(`JSON.stringify([...document.querySelectorAll('[aria-roledescription="draggable"]')].map((el) => (el.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 18)))`);
    await pressEscape();
    await delay(200);
    await ev('window.__Q.clearMarks()');
  }

  // c) focus trap inside a modal
  const modalOpen = await clickSel('[aria-label="Add column"],.record-table-column-add-column-button');
  const appeared = await waitForSel(SEL.modal, 4000);
  if (appeared !== null) {
    const fm = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
    const rv = JSON.parse(await ev(`JSON.stringify(window.__Q.roving(${JSON.stringify(SEL.modal)}))`));
    trail.push({ kind: 'modal-open', focus: fm, roving: rv });
    for (let i = 0; i < 3; i += 1) {
      await arrow('Down');
      await delay(220);
      trail.push({ kind: 'modal-arrow-down', hop: i + 1, focus: JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())')), roving: JSON.parse(await ev(`JSON.stringify(window.__Q.roving(${JSON.stringify(SEL.modal)}))`)) });
    }
    if (rep === 0) await shoot(dir, `${prefix}--focus`, await grabStep(SEL.modal, 'modal-focus'));
    await pressEscape();
    await delay(400);
  }
  r.modalOpenLabel = modalOpen;

  // d) side panel focus on open + tab trail
  await clickRecordName('Bob Diaz');
  const spAppeared = await waitForSel(SEL['side-panel'], 4000);
  if (spAppeared !== null) {
    await recordOpen(SEL['side-panel'], phases);
    const fp = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
    trail.push({ kind: 'panel-open', focus: fp, roving: JSON.parse(await ev(`JSON.stringify(window.__Q.roving(${JSON.stringify(SEL['side-panel'])}))`)) });
    if (rep === 0) await shootFocus(dir, prefix, 'panel-open', fp);
    await pressTab();
    await delay(200);
    trail.push({ kind: 'panel-tab', focus: JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())')) });
    await pressEscape();
    await delay(300);
    const rec = await recordStop(SEL['side-panel'], phases, 'panel-close');
    r.panelExit = summaryOfTiming(rec);
  }
  r.landedUrl = await hrefNow();
  r.landedRoute = pathnameOf(r.landedUrl);
  await drainWire();
  r.wire = wireSnapshot(phases);
  return r;
}

async function shootFocus(dir, prefix, label, focus) {
  const rect = await ev(`(() => { const el = document.activeElement; if (!el) return null; const r = el.getBoundingClientRect(); return JSON.stringify({ x: r.x, y: r.y, w: r.width, h: r.height }); })()`);
  if (!rect) return;
  const b = JSON.parse(rect);
  if (b.w < 1 || b.h < 1) return;
  const x = Math.max(0, Math.round(b.x - 14));
  const y = Math.max(0, Math.round(b.y - 14));
  const width = Math.max(1, Math.min(WIDTH - x, Math.round(b.w + 28)));
  const height = Math.max(1, Math.min(HEIGHT - y, Math.round(b.h + 28)));
  const png = await session.cdp('Page.captureScreenshot', { format: 'png', clip: { x, y, width, height, scale: 1 } });
  writeFileSync(join(dir, `${prefix}--focus--${label}.png`), Buffer.from(png.data, 'base64'));
  void focus;
}

async function capture() {
  const dir = join(ROOT, '_raw');
  mkdirSync(dir, { recursive: true });
  const out = { meta: metaBlock(), scenarios: {} };
  for (const name of SCENARIOS) {
    const cfg = SCENARIOS_CFG[name];
    if (!cfg) {
      out.scenarios[name] = { error: 'unknown scenario' };
      continue;
    }
    const sdir = join(ROOT, name);
    mkdirSync(sdir, { recursive: true });
    const prefix = `${SIDE}-${THEME}`;
    // A leg that fails part way through must not leave last run's files behind: the differ reads
    // dom-opened.json unconditionally, so a stale snapshot would silently pose as this leg's evidence.
    for (const f of readdirSync(sdir)) {
      if (f.startsWith(`${prefix}-`) || f.startsWith(`${prefix}--`)) rmSync(join(sdir, f), { force: true });
    }
    const reps = [];
    for (let i = 0; i < REPS; i += 1) {
      try {
        const rep = name === 'focus' ? await runFocusRep(sdir, prefix, i) : await runOverlayRep(name, cfg, sdir, prefix, i);
        if (i > 0) {
          for (const s of rep.steps || []) s.nodes = undefined;
          rep.rawOpenFrames = undefined;
          rep.rawCloseFrames = undefined;
        }
        reps.push(rep);
      } catch (e) {
        reps.push({ rep: i, error: String(e.message || e) });
      }
    }
    const route = expectedRoute(cfg);
    const legal = (cfg.routes || [route]).map(shapeOf);
    const landedShapes = reps.map((x) => shapeOf(x.landedRoute) || null);
    const landedShapeCounts = {};
    for (const s of landedShapes) {
      const k = s === null ? 'unrecorded' : s;
      landedShapeCounts[k] = (landedShapeCounts[k] || 0) + 1;
    }
    const offRoute = reps.filter((x) => !legal.includes(shapeOf(x.landedRoute))).map((x) => ({ rep: x.rep, landed: shapeOf(x.landedRoute) || null, raw: x.landedRoute || null, url: x.landedUrl || null, error: x.error || null }));
    out.scenarios[name] = {
      page: cfg.page || '/objects/people',
      route,
      routes: legal,
      landedShapeCounts,
      sel: cfg.sel,
      landedUrls: reps.map((x) => x.landedUrl || null),
      landedRoutes: reps.map((x) => shapeOf(x.landedRoute) || null),
      landedPathnames: reps.map((x) => x.landedRoute || null),
      routesAtRest: reps.map((x) => shapeOf(pathnameOf(x.urlBeforeTrigger)) || null),
      routeOk: offRoute.length === 0,
      offRoute,
      // Say plainly which legs carry millisecond evidence: the focus rep samples destinations after a
      // 200 ms settle per keypress, so it has no open/exit latency to compare against the other five.
      timingPath: name === 'focus' ? 'focus-hops-only, floor=200ms/keypress' : 'open/exit-frames',
      reps,
    };
    const found = reps.filter((x) => (name === 'focus' ? x.initialFocus && x.trail.length : x.steps && x.steps.some((s) => s.label === 'opened' && s.found))).length;
    process.stdout.write(`${name.padEnd(12)} found=${found}/${REPS} routes=${legal.join('|')} shapes=${JSON.stringify(landedShapeCounts)} routeOk=${offRoute.length === 0 ? 'yes' : `NO landed=${JSON.stringify(offRoute.map((o) => o.landed))}`} enter=${JSON.stringify(spread(reps.map((x) => x.open?.lastVisualChangeMs)))} exit=${JSON.stringify(spread(reps.map((x) => x.exit?.lastVisualChangeMs)))} nodes=${JSON.stringify(spread(reps.map((x) => x.steps?.[0]?.nodeCount)))} sampleMs=${JSON.stringify(spread(reps.map((x) => x.open?.sampleIntervalMedianMs)))}\n`);
  }
  // The mode is what makes a route difference interpretable, so it is recorded per leg next to the
  // origin and rep count rather than being inferred later from a query string.
  const modes = [...new Set(Object.values(out.scenarios).flatMap((sc) => (sc.reps || []).flatMap((rp) => (rp.wire || []).map((w) => w.recordMode).filter(Boolean))))];
  out.meta.recordMode = modes.length === 1 ? modes[0] : modes.length ? modes : null;
  const file = join(dir, `${SIDE}-${THEME}-capture.json`);  writeFileSync(file, JSON.stringify(out, null, 2));
  // per-scenario split artifacts
  for (const [name, sc] of Object.entries(out.scenarios)) {
    const sdir = join(ROOT, name);
    const steps = [];
    const timing = [];
    const wire = [];
    for (const rep of sc.reps) {
      steps.push({ rep: rep.rep, error: rep.error, appearedMs: rep.appearedMs, landedUrl: rep.landedUrl || null, landedRoute: rep.landedRoute || null, urlBeforeTrigger: rep.urlBeforeTrigger || null, landedUrlAfterClose: rep.landedUrlAfterClose || null, capSource: rep.capSource || null, behindList: rep.behindList || null, settle: rep.settle, waitDiag: rep.waitDiag, firstDetectedMs: rep.firstDetectedMs, settleGateMs: rep.settleGateMs, triggerMs: rep.triggerMs, trigger: rep.trigger, closeHow: rep.closeHow, topNode: rep.topNode, newNodeCount: (rep.newNodes || []).length, headerOrderBefore: rep.headerOrderBefore, headerOrderAfter: rep.headerOrderAfter, ready: rep.ready, steps: (rep.steps || []).map((s) => ({ label: s.label, found: s.found, nodeCount: s.nodeCount, rect: s.root && s.root.rect, attrs: s.root && s.root.attrs, focus: s.focus, transition: s.root && s.root.panelTransition, style: s.root && s.root.style })) });
      timing.push({ rep: rep.rep, open: rep.open, exit: rep.exit, trail: rep.trail ? rep.trail.length : null, keyboardDragTiming: rep.keyboardDragTiming, panelExit: rep.panelExit });
      wire.push({ rep: rep.rep, phases: rep.phases, entries: rep.wire });
      if (rep.rep === 0 && rep.steps) {
        const opened = rep.steps.find((s) => s.label === 'opened');
        if (opened && opened.nodes && opened.nodes.length) {
          writeFileSync(join(sdir, `${SIDE}-${THEME}-dom-opened.json`), JSON.stringify({ meta: metaBlock(), scenario: name, sel: sc.sel, nodeCount: opened.nodes.length, root: opened.root, focus: opened.focus, nodes: opened.nodes }, null, 2));
          writeStyleCsv(join(sdir, `${SIDE}-${THEME}-dom-opened-style.csv`), opened.nodes);
          writeBoxesCsv(join(sdir, `${SIDE}-${THEME}-dom-opened-boxes.csv`), opened.nodes);
        }
        const closing = rep.steps.find((s) => s.label === 'closing');
        if (closing) writeFileSync(join(sdir, `${SIDE}-${THEME}-dom-closing.json`), JSON.stringify({ meta: metaBlock(), scenario: name, nodeCount: closing.nodeCount, root: closing.root, nodes: (closing.nodes || []).slice(0, 400) }, null, 2));
        const closed = rep.steps.find((s) => s.label === 'closed');
        if (closed) writeFileSync(join(sdir, `${SIDE}-${THEME}-dom-closed.json`), JSON.stringify({ meta: metaBlock(), scenario: name, nodeCount: closed.nodeCount, found: closed.found, root: closed.root }, null, 2));
      }
      if (rep.rawOpenFrames) {
        writeFileSync(join(sdir, `${SIDE}-${THEME}-frames-opened.json`), JSON.stringify({ rep: rep.rep, frames: rep.rawOpenFrames, mutations: rep.rawOpenMutations, styleEvents: rep.rawOpenStyleEvents }, null, 2));
      }
    }
    if (name === 'focus') {
      writeFileSync(join(sdir, `${SIDE}-${THEME}-focus-trail.json`), JSON.stringify({ meta: metaBlock(), reps: sc.reps.map((r) => ({ rep: r.rep, initialFocus: r.initialFocus, tableContract: r.tableContract, trail: r.trail, keyboardDragOrder: r.keyboardDragOrder, landedUrl: r.landedUrl || null, landedRoute: r.landedRoute || null })) }, null, 2));
    }
    writeFileSync(join(sdir, `${SIDE}-${THEME}-dom-summary.json`), JSON.stringify({ meta: metaBlock(), scenario: name, sel: sc.sel, route: sc.route, routes: sc.routes, landedShapeCounts: sc.landedShapeCounts, timingPath: sc.timingPath, recordMode: out.meta.recordMode ?? null, routeOk: sc.routeOk, offRoute: sc.offRoute, landedUrls: sc.landedUrls, steps }, null, 2));
    writeFileSync(join(sdir, `${SIDE}-${THEME}-timing.json`), JSON.stringify({ meta: metaBlock(), scenario: name, timing }, null, 2));
    writeFileSync(join(sdir, `${SIDE}-${THEME}-wire.json`), JSON.stringify({ meta: metaBlock(), scenario: name, wire }, null, 2));
  }
  process.stdout.write(`wrote ${file} (${Math.round(JSON.stringify(out).length / 1024)} KB)\n`);
  const bad = Object.entries(out.scenarios).filter(([, sc]) => sc.routeOk === false);
  if (bad.length) {
    for (const [n, sc] of bad) {
      process.stdout.write(`ROUTE_MISMATCH ${n} legal=${(sc.routes || [sc.route]).join('|')} rejected=${sc.offRoute.length}/${sc.reps.length} landed=${JSON.stringify(sc.offRoute.map((o) => o.landed))} errors=${JSON.stringify(sc.reps.filter((x) => x.error).map((x) => `${x.rep}:${x.error}`))}\n`);
    }
    process.exitCode = 1;
  }
}

function summaryOfTiming(rec) {
  const frames = rec.frames || [];
  let firstChange = null;
  let last = null;
  let changed = null;
  for (const f of frames) {
    const key = `${f.mounted},${f.w},${f.h},${f.x},${f.y},${f.opacity},${f.transform},${f.disp},${f.vis},${f.anim}`;
    if (last !== null && key !== last && firstChange === null) firstChange = f.t;
    if (last !== null && key !== last) changed = f.t;
    last = key;
  }
  return {
    firstDomMutationMs: rec.firstMutationMs,
    lastDomMutationMs: rec.lastMutationMs,
    firstStyleEventMs: rec.firstStyleEventMs,
    lastStyleEventMs: rec.lastStyleEventMs,
    firstVisualChangeMs: firstChange,
    lastVisualChangeMs: changed,
    enterWindowMs: firstChange !== null && changed !== null ? Math.round((changed - firstChange) * 100) / 100 : null,
    sampleCount: frames.length,
    sampleIntervalMedianMs: rec.sampleIntervalMedianMs,
    sampleIntervalMaxMs: rec.sampleIntervalMaxMs,
    mutationCount: (rec.mutations || []).length,
    styleEventCount: (rec.styleEvents || []).length,
    styleEventNames: [...new Set((rec.styleEvents || []).map((e) => `${e.type}:${e.prop}`))].slice(0, 12),
  };
}

function metaBlock() {
  return { side: SIDE, theme: THEME, origin: ORIGIN, viewport: { w: WIDTH, h: HEIGHT, dpr: 2 }, reps: REPS, at: new Date().toISOString(), tool: 'capture-app-behavior-2.mjs', sha: PORT_SHA.sha, shaSource: PORT_SHA.shaSource, chrome: 'Chrome for Testing (CDP)' };
}

async function applyTheme() {
  const before = await ev('document.documentElement.className + "|" + getComputedStyle(document.body).backgroundColor');
  await ev(`(() => { try { localStorage.setItem('themeMode', ${JSON.stringify(THEME === 'dark' ? 'DARK' : 'LIGHT')}); localStorage.setItem('nudge.theme', ${JSON.stringify(THEME)}); } catch (e) { return 'ls-error'; } return 'set'; })()`);
  await session.reload();
  await waitFor(READY_PRED, 45000);
  await delay(1800);
  await ev(INSTALL);
  await ev(INSTALL_MARK);
  const after = await ev('document.documentElement.className + "|" + getComputedStyle(document.body).backgroundColor');
  return { before, after, applied: before !== after || THEME === 'light' };
}

async function main() {
  session = await openSession({ width: WIDTH, height: HEIGHT, port: CDP_PORT });
  await session.cdp('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: THEME }] });
  await session.cdp('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await session.cdp('Page.bringToFront').catch(() => {});
  attachWire();
  if (SIDE === 'port') await authPort();
  else await authRef();
  await ev(INSTALL);
  await ev(INSTALL_MARK);
  await gotoPeople();
  if (MODE === 'recon') return recon();
  if (MODE === 'probe') return probe();
  metaBlock().themeApplied = true;
  const themeState = await applyTheme();
  if (MODE === 'themecheck') {
    process.stdout.write(JSON.stringify(themeState) + '\n');
    return;
  }
  await capture();
}

main()
  .catch((e) => {
    process.stderr.write('CAPTURE_FAILED ' + (e.stack || e.message || e) + '\n');
    process.exitCode = 1;
  })
  .finally(async () => {
    try {
      await session?.close();
    } catch {}
  });
