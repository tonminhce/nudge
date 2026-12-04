// Command-menu two-sided capture, emitting the recapture tool's artifact schema exactly
// (capture-app-behavior-2.mjs shapes) so capture-app-behavior-2-diff.mjs consumes it unchanged.
// Reference = Twenty 2.61.0 at :3001 behind the workspace virtual host (read-only: the
// capture only opens/closes UI, never posts data). Port = nudge front on :3041.
// The command menu on the reference is the right-docked side panel (Cmd+K), not a floating dialog.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

import { openSession } from './ui-parity-cdp.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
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

const SIDE = args.side;
if (SIDE !== 'ref' && SIDE !== 'port') throw new Error('--side must be ref or port');
const THEME = args.theme ?? 'light';
const REPS = Number(args.reps ?? 2);
const WIDTH = Number(args.width ?? 1440);
const HEIGHT = Number(args.height ?? 900);
const OUT = args.out ?? join(HERE, '..', 'parity', 'app-behavior-2', 'command-menu');
const REF_CREDS = args.creds ?? '/tmp/nudge-ref-creds.json';
const PORT_TOKEN = args.token ?? '/tmp/appbeh2-port-token.json';
const ORIGIN = (SIDE === 'port'
  ? args.origin ?? JSON.parse(readFileSync(PORT_TOKEN, 'utf8')).origin
  : args.origin ?? JSON.parse(readFileSync(REF_CREDS, 'utf8')).origin).replace(/\/$/, '');
const PAGE = '/objects/people';
const NAME = 'command-menu';
// The reference styles the palette with hashed emotion classes and renders it as the right
// side panel (<aside> hosting the side-panel-focus input); the port ships a stable
// .command-menu-panel. Detection stays structural so both sides resolve the same overlay.
const SEL = '.command-menu-panel,[data-testid="command-menu"],aside:has([data-testid="side-panel-focus"]),[role=listbox],[role=dialog][data-state="open"],[class*=command-menu],[class*=command][role=dialog],[data-dropdown-content]';
const ROUTE = '/objects/people';

const PX = (n) => Math.round(n * 100) / 100;
const shapeOf = (p) => (p || '').replace(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi, ':id');
const pathnameOf = (u) => { try { return new URL(u).pathname; } catch { return u || null; } };

// ---- node-side session wrapper -----------------------------------------------------
let session;
let evFailSeq = 0;
async function ev(expr) {
  const r = await session.cdp('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) {
    evFailSeq += 1;
    const dump = `/tmp/appbeh2-cm-ev-fail-${SIDE}-${THEME}-${evFailSeq}.js`;
    try { writeFileSync(dump, expr); } catch { /* digest still thrown */ }
    throw new Error(`eval: ${r.exceptionDetails.exception?.description || r.exceptionDetails.text} | exprLen=${expr.length} dump=${dump}`);
  }
  return r.result.value;
}
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const median = (a) => (a.length ? a.slice().sort((x, y) => x - y)[Math.floor((a.length - 1) / 2)] : null);
const spread = (a) => ({ min: Math.min(...a), med: median(a.filter((x) => x != null)), max: Math.max(...a) });
const waitFor = async (predicate, timeoutMs) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await ev(`Boolean(${predicate})`)) return true;
    await delay(200);
  }
  return false;
};
const hrefNow = async () => { try { return await ev('location.href'); } catch { return null; } };

// ---- wire ---------------------------------------------------------------------------
session = await openSession({ width: WIDTH, height: HEIGHT, port: 9740 + (process.pid % 40) });
const netReq = new Map();
const finished = [];
session.onMessage((msg) => {
  if (msg.method === 'Network.requestWillBeSent') {
    const p = msg.params;
    netReq.set(p.requestId, { id: p.requestId, url: p.request.url, method: p.request.method, postData: p.request.postData || null, wall: Date.now(), status: null });
  } else if (msg.method === 'Network.loadingFinished') {
    if (netReq.has(msg.params.requestId)) finished.push(msg.params.requestId);
  } else if (msg.method === 'Network.responseReceived') {
    const e = netReq.get(msg.params.requestId);
    if (e) e.status = msg.params.response.status;
  } else if (msg.method === 'Network.loadingFailed') {
    netReq.delete(msg.params.requestId);
  }
});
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
      respLen: e.respLen,
      respTopKeys: e.respTopKeys,
      errorCodes: e.errorCodes,
      phase: phase ? phase.label : null,
      wall: e.wall,
    });
  }
  out.sort((a, b) => a.wall - b.wall);
  netReq.clear();
  return out;
}

// ---- in-page helpers (recapture-tool schema) ----------------------------------------
function installHelpers() {
  const PX = (n) => Math.round(n * 100) / 100;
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
  const box = (el) => {
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { x: PX(r.x), y: PX(r.y), w: PX(r.width), h: PX(r.height) };
  };
  const styles = (el) => {
    const s = getComputedStyle(el);
    const o = {};
    for (const p of STYLE_PROPS) o[p] = s.getPropertyValue(p);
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
    const walk = (el, parentIdx, depth) => {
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
  const REC = { on: false, t0: 0, frames: [], muts: [], styleEvents: [], sel: null, timer: null, raf: null };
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
    focusInfo,
    pickOne: (sel) => pickOne(sel),
    serialize: (sel, cap) => { const el = pickOne(sel); return el ? serialize(el, cap) : []; },
    tagCapture(sel) {
      const el = pickOne(sel);
      if (!el) return { tagged: false };
      document.querySelectorAll('[data-qcapture]').forEach((n) => n.removeAttribute('data-qcapture'));
      el.setAttribute('data-qcapture', '1');
      const r = el.getBoundingClientRect();
      return { tagged: true, tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') || '').toString().slice(0, 60), rect: box(el) };
    },
    startRecording(sel) {
      REC.on = true;
      REC.sel = sel || null;
      REC.t0 = performance.now();
      REC.frames = [];
      REC.muts = [];
      REC.styleEvents = [];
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
      try { REC.mo.disconnect(); } catch {}
      for (const [type, fn] of REC.handlers || []) document.removeEventListener(type, fn, true);
      const frames = REC.frames;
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
        sampleCount: frames.length,
        sampleIntervalMedianMs: deltas.length ? PX(deltas[Math.floor(deltas.length / 2)]) : null,
        sampleIntervalMaxMs: deltas.length ? PX(deltas[deltas.length - 1]) : null,
        wallT0: Date.now() - PX(performance.now()),
      };
    },
    // Structural probe used only to decide whether the palette is open and where it sits.
    paletteProbe(sel) {
      const el = pickOne(sel);
      if (!el) return { found: false };
      const r = el.getBoundingClientRect();
      return { found: true, tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') || '').toString().slice(0, 80), testid: el.getAttribute('data-testid'), rect: box(el), nodes: el.querySelectorAll('*').length };
    },
    waitDiag() {
      return {
        path: location.pathname,
        regions: [...document.querySelectorAll('[role=region],[role=alert],[role=status],[role=dialog],[role=listbox]')].map((e) => (e.getAttribute('aria-label') || e.getAttribute('role') || '') + ':' + Math.round(e.getBoundingClientRect().height)),
        buttons: [...document.querySelectorAll('button,a')].map((b) => (b.innerText || '').replace(/\s+/g, ' ').trim().slice(0, 24)).filter(Boolean).slice(0, 20),
        inputs: [...document.querySelectorAll('input')].map((i) => (i.placeholder || i.type || '') + '=' + String(i.value || '').slice(0, 30)).slice(0, 8),
        focus: focusInfo(),
        bodyText: (document.body.innerText || '').replace(/\s+/g, ' ').slice(0, 400),
      };
    },
  };
  return 'helpers-ok';
}
const INSTALL = `(${installHelpers.toString()})()`;

// ---- CSV writers --------------------------------------------------------------------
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

// ---- input helpers ------------------------------------------------------------------
async function clickPt(x, y) {
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
  await delay(40);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });
}
async function pressChord(mods) {
  const down = mods === 4
    ? { type: 'keyDown', modifiers: 4, windowsVirtualKeyCode: 91, nativeVirtualKeyCode: 91, key: 'Meta', code: 'MetaLeft' }
    : { type: 'keyDown', modifiers: 2, windowsVirtualKeyCode: 17, nativeVirtualKeyCode: 17, key: 'Control', code: 'ControlLeft' };
  await session.cdp('Input.dispatchKeyEvent', down);
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', modifiers: mods, key: 'k', code: 'KeyK', windowsVirtualKeyCode: 75, nativeVirtualKeyCode: 75 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', modifiers: mods, key: 'k', code: 'KeyK', windowsVirtualKeyCode: 75, nativeVirtualKeyCode: 75 });
  await session.cdp('Input.dispatchKeyEvent', mods === 4
    ? { type: 'keyUp', key: 'Meta', code: 'MetaLeft', windowsVirtualKeyCode: 91, nativeVirtualKeyCode: 91 }
    : { type: 'keyUp', key: 'Control', code: 'ControlLeft', windowsVirtualKeyCode: 17, nativeVirtualKeyCode: 17 });
}
async function pressEscape() {
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 });
}

// ---- auth / reset -------------------------------------------------------------------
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
  await session.goto(`${ORIGIN}${PAGE}`);
  await waitFor('document.readyState === "complete"', 45000);
  await delay(2500);
}

async function authRef() {
  const creds = JSON.parse(readFileSync(REF_CREDS, 'utf8'));
  await session.goto(`${ORIGIN}/welcome`);
  await waitFor('document.readyState === "complete"', 40000);
  await delay(1500);
  await ev(`try{localStorage.setItem('themeMode',${JSON.stringify(THEME === 'dark' ? 'DARK' : 'LIGHT')});localStorage.setItem('nudge.theme',${JSON.stringify(THEME)});}catch(e){}`);
  const gate = '([...document.querySelectorAll("button,a,div,span,p,input")].filter((e)=>/^continue$/i.test((e.textContent||"").trim())).sort((a,b)=>a.children.length-b.children.length)[0])';
  if (await ev(`Boolean(${gate})`)) {
    const pt = JSON.parse(await ev(`(() => { const el = ${gate}; el.scrollIntoView({block:'center'}); const r = el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()`));
    await clickPt(pt.x, pt.y);
  }
  await delay(1800);
  await waitFor('Boolean(document.querySelector("input"))', 40000);
  const ept = JSON.parse(await ev(`(() => { const el = [...document.querySelectorAll("input")].find((i)=>/email/i.test(i.placeholder||i.type||""))||document.querySelector("input"); if(!el) return null; const r = el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()`));
  if (ept) await clickPt(ept.x, ept.y);
  await session.insertText(creds.email);
  await delay(700);
  await ev(`(() => { const b=[...document.querySelectorAll("button")].find((x)=>/sign in|continue|next|log in/i.test(x.textContent||"")); if(b) b.click(); })()`);
  await delay(1600);
  await waitFor('Boolean(document.querySelector("input[type=password]"))', 40000);
  const ppt = JSON.parse(await ev('(() => { const el=document.querySelector("input[type=password]"); if(!el) return null; const r=el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()'));
  if (ppt) await clickPt(ppt.x, ppt.y);
  await session.insertText(creds.password);
  await delay(700);
  await ev(`(() => { const b=[...document.querySelectorAll("button")].find((x)=>/sign in|continue|next|log in/i.test(x.textContent||"")); if(b) b.click(); })()`);
  await waitFor('!location.pathname.startsWith("/welcome")', 90000);
  await delay(3500);
  await session.goto(`${ORIGIN}${PAGE}`);
  await waitFor('document.readyState === "complete"', 45000);
  await delay(2500);
}

async function resetTo() {
  await pressEscape();
  await delay(100);
  await pressEscape();
  await delay(100);
  await session.goto(`${ORIGIN}${PAGE}`);
  await waitFor('document.readyState === "complete"', 45000);
  const banner = await ev('(() => { const t = (document.body.innerText || "").replace(/\\s+/g, " "); const m = t.match(/Token has expired|Something went wrong|Unauthorized|Please log in/i); return m ? m[0] : null; })()');
  if (banner) throw new Error(`SESSION_INVALID:${banner} — re-mint the token before this leg`);
  await waitFor('document.querySelectorAll("button").length > 3', 30000);
  await delay(1200);
  await ev(INSTALL);
  return true;
}

// ---- capture helpers ----------------------------------------------------------------
async function waitForSel(sel, ms = 6000) {
  const t0 = Date.now();
  while (Date.now() - t0 < ms) {
    const ok = await ev(`(() => { const el = window.__Q.pickOne(${JSON.stringify(sel)}); if (!el) return false; const r = el.getBoundingClientRect(); return r.width > 2 && r.height > 2; })()`);
    if (ok) return Date.now() - t0;
    await delay(16);
  }
  return null;
}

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

async function grabStep(sel, label) {
  const info = JSON.parse(await ev(`JSON.stringify(window.__Q.info(${JSON.stringify(sel)}))`));
  const focus = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
  let nodes = [];
  if (info.found) {
    nodes = JSON.parse(await ev(`JSON.stringify(window.__Q.serialize(${JSON.stringify(sel)}, 700))`));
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

// The reference styles the palette with hashed classes, so the trigger tries the chord first
// (both platform modifiers) and only falls back to the ranked semantic button.
async function triggerCommandMenu() {
  const focus = JSON.parse(await ev('JSON.stringify(window.__Q.focusInfo())'));
  const inventory = [];
  for (const mods of [4, 2]) {
    await pressChord(mods);
    await delay(220);
    const p = JSON.parse(await ev(`JSON.stringify(window.__Q.paletteProbe(${JSON.stringify(SEL)}))`));
    inventory.push({ mods, found: p.found, tag: p.tag || null, cls: p.cls || null });
    if (p.found) return { found: true, how: mods === 4 ? 'meta+k' : 'ctrl+k', focus, inventory, probe: p };
  }
  const clicked = JSON.parse(await ev(`(() => {
    const rx = /command menu|open command menu|search/i;
    const rank = (el) => (/command menu/i.test(el.getAttribute('aria-label') || '') ? 0 : 1);
    const cands = [...document.querySelectorAll('button,a,[role=button],[aria-label]')]
      .filter((el) => rx.test(((el.getAttribute('aria-label') || '') + ' ' + (el.innerText || '')).replace(/\\s+/g, ' ').trim()))
      .filter((el) => el.querySelectorAll('*').length <= 6)
      .sort((a, b) => rank(a) - rank(b));
    const el = cands[0];
    if (!el) return JSON.stringify(null);
    el.scrollIntoView({ block: 'center' });
    const r = el.getBoundingClientRect();
    return JSON.stringify({ label: ((el.getAttribute('aria-label') || '') + ' ' + (el.innerText || '')).replace(/\\s+/g, ' ').trim().slice(0, 40), x: Math.round(r.x + r.width / 2), y: Math.round(r.y + r.height / 2) });
  })()`));
  if (clicked) await clickPt(clicked.x, clicked.y);
  await delay(400);
  const p = JSON.parse(await ev(`JSON.stringify(window.__Q.paletteProbe(${JSON.stringify(SEL)}))`));
  inventory.push({ click: clicked, found: p.found, tag: p.tag || null, cls: p.cls || null });
  if (p.found) return { found: true, how: 'trigger-click', focus, inventory, probe: p };
  return { found: false, how: 'no-panel', focus, inventory, probe: p };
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

// ---- rep flow -----------------------------------------------------------------------
async function runRep(rep) {
  const phases = [];
  const steps = [];
  const r = { rep, phases, steps };
  r.ready = await resetTo();
  r.urlBeforeTrigger = await hrefNow();
  await ev(`window.__Q.startRecording(${JSON.stringify(SEL)})`);
  const from = Date.now();
  phases.push({ label: 'open:start', from: from - 1, to: from });
  const tTrig = Date.now();
  const trig = await triggerCommandMenu();
  r.trigger = trig;
  r.triggerMs = Date.now() - tTrig;
  const appearedMs = await waitForSel(SEL, 6000);
  if (appearedMs === null) {
    r.waitDiag = JSON.parse(await ev('JSON.stringify(window.__Q.waitDiag())'));
  }
  r.appearedMs = appearedMs;
  const tagged = JSON.parse(await ev(`JSON.stringify(window.__Q.tagCapture(${JSON.stringify(SEL)}))`));
  r.tagged = tagged;
  let capSel = SEL;
  r.capSource = null;
  if (tagged.tagged) {
    capSel = '[data-qcapture="1"]';
    r.capSource = 'primary';
  } else {
    // The pinned selector can miss while the palette is still open under other markup;
    // the probe already resolved the same overlay structurally, so capture through it.
    const probe = JSON.parse(await ev(`JSON.stringify(window.__Q.paletteProbe(${JSON.stringify(SEL)}))`));
    if (probe.found) {
      capSel = `${probe.tag}${probe.testid ? `[data-testid="${probe.testid}"]` : ''}`;
      r.capSource = 'fallback:palette-probe';
    }
  }
  r.capSel = capSel;
  r.settle = await waitSettled(capSel, 4000);
  const opened = await grabStep(capSel, 'opened');
  if (rep === 0) await shoot(OUT, `${SIDE}-${THEME}--${NAME}`, opened);
  steps.push(opened);
  r.landedUrl = await hrefNow();
  r.landedRoute = pathnameOf(r.landedUrl);
  const openRec = JSON.parse(await ev('JSON.stringify(window.__Q.stopRecording())'));
  phases.push({ label: 'open:recorded', from: phases[phases.length - 1].to, to: Date.now() });
  r.open = { appearedMs, ...summaryOfTiming(openRec) };
  phases.push({ label: 'open:window', from, to: Date.now() });

  await ev(`window.__Q.startRecording(${JSON.stringify(capSel)})`);
  const cfrom = Date.now();
  phases.push({ label: 'close:start', from: cfrom - 1, to: cfrom });
  await pressEscape();
  r.closeHow = 'escape';
  await delay(24);
  const closing = await grabStep(capSel, 'closing');
  if (rep === 0) await shoot(OUT, `${SIDE}-${THEME}--${NAME}`, closing);
  steps.push(closing);
  const gone = await waitForGone(capSel, 6000);
  const closeRec = JSON.parse(await ev('JSON.stringify(window.__Q.stopRecording())'));
  phases.push({ label: 'close:recorded', from: phases[phases.length - 1].to, to: Date.now() });
  r.exit = { goneMs: gone.goneMs, closingState: gone.closing, ...summaryOfTiming(closeRec) };
  phases.push({ label: 'close:window', from: cfrom, to: Date.now() });
  await delay(250);
  const closed = await grabStep(capSel, 'closed');
  steps.push(closed);
  r.landedUrlAfterClose = await hrefNow();
  await drainWire();
  r.wire = wireSnapshot(phases);
  return r;
}

// ---- main ---------------------------------------------------------------------------
function metaBlock() {
  return { side: SIDE, theme: THEME, origin: ORIGIN, viewport: { w: WIDTH, h: HEIGHT, dpr: 2 }, reps: REPS, at: new Date().toISOString(), tool: 'appbeh2-command-menu-capture.mjs', sha: process.env.LANE_SHA ?? null, chrome: 'Chrome for Testing (CDP)' };
}

mkdirSync(OUT, { recursive: true });
if (SIDE === 'port') await authPort(); else await authRef();

const reps = [];
for (let rep = 0; rep < REPS; rep += 1) {
  const r = await runRep(rep);
  reps.push(r);
  process.stdout.write(`${NAME.padEnd(14)} rep ${r.rep}: ${r.steps[0].found ? 'found' : 'BLOCKED'} route=${shapeOf(r.landedRoute)} appearedMs=${r.appearedMs ?? '-'} enter=${r.open.lastVisualChangeMs ?? '-'}ms exit=${r.exit.lastVisualChangeMs ?? '-'}ms nodes=${r.steps[0].nodeCount}\n`);
}

const landedShapeCounts = {};
for (const rp of reps) {
  const k = shapeOf(rp.landedRoute) || 'null';
  landedShapeCounts[k] = (landedShapeCounts[k] || 0) + 1;
}
const offRoute = reps.filter((x) => shapeOf(x.landedRoute) !== ROUTE).map((x) => ({ rep: x.rep, landed: shapeOf(x.landedRoute) || null, raw: x.landedRoute || null, url: x.landedUrl || null, error: x.error || null }));
const routeOk = offRoute.length === 0;
const found = reps.filter((x) => x.steps[0].found).length;
const modes = [...new Set(reps.flatMap((rp) => (rp.wire || []).map((w) => w.recordMode).filter(Boolean)))];
const recordMode = modes.length === 1 ? modes[0] : modes.length ? modes : null;

const stepsOut = reps.map((rep) => ({
  rep: rep.rep,
  error: rep.error ?? null,
  appearedMs: rep.appearedMs ?? null,
  landedUrl: rep.landedUrl || null,
  landedRoute: rep.landedRoute || null,
  urlBeforeTrigger: rep.urlBeforeTrigger || null,
  landedUrlAfterClose: rep.landedUrlAfterClose || null,
  capSource: rep.capSource || null,
  capSel: rep.capSel || null,
  settle: rep.settle,
  waitDiag: rep.waitDiag ?? null,
  triggerMs: rep.triggerMs ?? null,
  trigger: rep.trigger ? { found: rep.trigger.found, how: rep.trigger.how, focus: rep.trigger.focus, inventory: rep.trigger.inventory } : null,
  closeHow: rep.closeHow ?? null,
  tagged: rep.tagged ?? null,
  ready: rep.ready ?? null,
  steps: (rep.steps || []).map((s) => ({ label: s.label, found: s.found, nodeCount: s.nodeCount, rect: s.root && s.root.rect, attrs: s.root && s.root.attrs, focus: s.focus, transition: s.root && s.root.panelTransition, style: s.root && s.root.style })),
}));
const timing = reps.map((rep) => ({ rep: rep.rep, open: rep.open, exit: rep.exit }));
const wire = reps.map((rep) => ({ rep: rep.rep, phases: rep.phases, entries: rep.wire }));

const openedStep = reps.find((x) => x.steps[0].found)?.steps[0] || reps[0].steps[0];
writeFileSync(join(OUT, `${SIDE}-${THEME}-dom-summary.json`), JSON.stringify({ meta: metaBlock(), scenario: NAME, sel: SEL, route: ROUTE, routes: [ROUTE], landedShapeCounts, timingPath: 'open/exit-frames', recordMode, routeOk, offRoute, landedUrls: reps.map((x) => x.landedUrl || null), steps: stepsOut }, null, 2));
writeFileSync(join(OUT, `${SIDE}-${THEME}-timing.json`), JSON.stringify({ meta: metaBlock(), scenario: NAME, timing }, null, 2));
writeFileSync(join(OUT, `${SIDE}-${THEME}-wire.json`), JSON.stringify({ meta: metaBlock(), scenario: NAME, wire }, null, 2));
const closingRep = reps.find((x) => x.steps[1]);
const closedRep = reps.find((x) => x.steps[2]);
writeFileSync(join(OUT, `${SIDE}-${THEME}-dom-opened.json`), JSON.stringify({ meta: metaBlock(), scenario: NAME, sel: SEL, nodeCount: openedStep.nodeCount, root: openedStep.root, focus: openedStep.focus, nodes: openedStep.nodes }, null, 2));
if (closingRep) writeFileSync(join(OUT, `${SIDE}-${THEME}-dom-closing.json`), JSON.stringify({ meta: metaBlock(), scenario: NAME, nodeCount: closingRep.steps[1].nodeCount, root: closingRep.steps[1].root, nodes: (closingRep.steps[1].nodes || []).slice(0, 400) }, null, 2));
if (closedRep) writeFileSync(join(OUT, `${SIDE}-${THEME}-dom-closed.json`), JSON.stringify({ meta: metaBlock(), scenario: NAME, nodeCount: closedRep.steps[2].nodeCount, found: closedRep.steps[2].found, root: closedRep.steps[2].root }, null, 2));

process.stdout.write(`${NAME.padEnd(14)} found=${found}/${REPS} route=${ROUTE} shapes=${JSON.stringify(landedShapeCounts)} routeOk=${routeOk ? 'yes' : `NO landed=${JSON.stringify(offRoute.map((o) => o.landed))}`} enter=${JSON.stringify(spread(reps.map((x) => x.open.lastVisualChangeMs)))} exit=${JSON.stringify(spread(reps.map((x) => x.exit.lastVisualChangeMs)))} nodes=${JSON.stringify(spread(reps.map((x) => x.steps[0].nodeCount)))} sampleMs=${JSON.stringify(spread(reps.map((x) => x.open.sampleIntervalMedianMs)))}\n`);
if (!routeOk) {
  process.stdout.write(`ROUTE_MISMATCH ${NAME} legal=${ROUTE} rejected=${offRoute.length}/${reps.length} landed=${JSON.stringify(offRoute.map((o) => o.landed))} errors=${JSON.stringify(reps.filter((x) => x.error).map((x) => `${x.rep}:${x.error}`))}\n`);
  process.exitCode = 2;
}
await session.cdp('Browser.close', {});
process.exit(process.exitCode || 0);
