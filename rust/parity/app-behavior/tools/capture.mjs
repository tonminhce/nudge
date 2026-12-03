// app-behavior lane (task #216): two-sided, repeated capture of the app-behavior layer.
// Reference = Twenty 2.61.0 at ws-…localhost:3001 (READ-ONLY, login only, no record mutations).
// Port = nudge-server built from main tip, served on a private NODE_PORT, seeded with a parity token.
// This file only READS the live DOM/styles/animations and writes artifacts under its --out dir.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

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

const SIDE = args.side; // ref | port
const THEME = args.theme ?? 'light';
const OUT = args.out ?? join(HERE, '..', 'captures');
const LABEL = args.label ?? `${SIDE}-${THEME}`;
const REPS = Number(args.reps ?? 5);
const WIDTH = Number(args.width ?? 1440);
const HEIGHT = Number(args.height ?? 900);
const CDP_PORT = Number(args.port ?? 9600 + (process.pid % 120));
const ORIGIN = (SIDE === 'port'
  ? args.origin ?? 'http://127.0.0.1:3060'
  : args.origin ?? JSON.parse(readFileSync(args.creds ?? '/tmp/nudge-ref-creds.json', 'utf8')).origin).replace(/\/$/, '');
const CREDS = args.creds ?? '/tmp/nudge-ref-creds.json';
const TOKEN = args.token ?? '/tmp/nudge-token-app-behavior.json';
const ONLY = (args.behaviors ?? '').split(',').filter(Boolean);
const SHOT = args.screenshots !== 'off';

mkdirSync(OUT, { recursive: true });
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const median = (a) => (a.length ? a.slice().sort((x, y) => x - y)[Math.floor((a.length - 1) / 2)] : null);
const spread = (a) => {
  const nums = a.filter((v) => typeof v === 'number' && Number.isFinite(v));
  if (!nums.length) return null;
  const sorted = nums.slice().sort((x, y) => x - y);
  const mean = nums.reduce((s, v) => s + v, 0) / nums.length;
  const sd = Math.sqrt(nums.reduce((s, v) => s + (v - mean) ** 2, 0) / nums.length);
  return { min: sorted[0], median: median(sorted), max: sorted[sorted.length - 1], mean: Math.round(mean * 100) / 100, sd: Math.round(sd * 100) / 100, n: nums.length };
};

// ---- page-side helpers installed once (window.__P) --------------------------------
const HELPERS = `(() => {
  const PX = (n) => Math.round(n * 100) / 100;
  const box = (el) => { if (!el) return null; const r = el.getBoundingClientRect(); return { x: PX(r.x), y: PX(r.y), w: PX(r.width), h: PX(r.height) }; };
  const pick = (el, props) => { if (!el) return null; const s = getComputedStyle(el); const o = {}; for (const p of props) o[p] = s.getPropertyValue(p); return o; };
  const STYLE = ['position','z-index','border-radius','border-top-width','border-top-color','border-left-width','background-color','box-shadow','backdrop-filter','padding','gap','width','height','max-height','transform','transition-property','transition-duration','transition-timing-function','animation-name','animation-duration','animation-timing-function','opacity','overflow','overflow-y','display','flex-direction','top','left','right','bottom','cursor','outline-width','outline-color','outline-style','outline-offset','color','font-size','font-weight','font-family'];
  const visible = (el) => { if (!el) return false; const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return r.width > 30 && r.height > 30 && s.visibility !== 'hidden' && s.display !== 'none' && parseFloat(s.opacity) > 0.02; };
  const anims = (el) => el ? el.getAnimations({ subtree: true }).slice(0, 8).map((a) => { const t = a.effect && a.effect.getTiming ? a.effect.getTiming() : {}; return { state: a.playState, target: (a.effect && a.effect.target ? a.effect.target.className || a.effect.target.tagName : '').toString().slice(0, 30), duration: t.duration ?? null, easing: t.easing ?? null, fill: t.fill ?? null, iterations: t.iterations ?? null }; }) : [];
  const resolve = (sel) => {
    // sel: comma list of CSS selectors; return first visible match, else largest recent body child.
    const all = sel.split(',').map((s) => s.trim()).filter(Boolean).flatMap((s) => [...document.querySelectorAll(s)]);
    const vis = all.filter(visible);
    if (vis.length) return vis[vis.length - 1];
    if (all.length) return all[all.length - 1];
    return null;
  };
  const node = (el) => el ? { tag: el.tagName.toLowerCase(), role: el.getAttribute('role'), aria: el.getAttribute('aria-label'), cls: (el.getAttribute('class') || '').split(/\\s+/).slice(0, 4).join(' '), testid: el.getAttribute('data-testid'), state: el.getAttribute('data-state'), rect: box(el), style: pick(el, STYLE), anims: anims(el) } : null;
  window.__P = {
    resolve, visible, box, pick, anims,
    facet(sel) {
      const root = resolve(sel);
      if (!root) return { found: false, sel };
      const s = getComputedStyle(root);
      const rect = root.getBoundingClientRect();
      // backdrop: fixed, near-full-viewport, painted, not ancestor of root
      const bd = [...document.querySelectorAll('div,aside')].filter((el) => {
        const cs = getComputedStyle(el); const r = el.getBoundingClientRect();
        return (cs.position === 'fixed' || cs.position === 'absolute') && r.width >= innerWidth * 0.95 && r.height >= innerHeight * 0.95
          && el !== root && !el.contains(root) && (cs.backgroundColor !== 'rgba(0, 0, 0, 0)' || cs.backdropFilter !== 'none');
      })[0] || null;
      const itemSel = '[role="option"],[role="menuitem"],[role="menuitemradio"],[data-dropdown-item],.t-menu-item,.command-menu-section-item,li,a[href^="/"]';
      const items = [...root.querySelectorAll(itemSel)].filter(visible).slice(0, 4).map((el) => { const r = el.getBoundingClientRect(); const cs = getComputedStyle(el); return { text: (el.innerText || el.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 40), rect: box(el), style: pick(el, ['height','padding','gap','align-items','border-radius','background-color','color','font-size','font-weight','transition-duration','transition-timing-function']) }; });
      const active = document.activeElement;
      const innerW = innerWidth, innerH = innerHeight;
      const areaFrac = (rect.width * rect.height) / (innerW * innerH);
      return {
        found: true, sel, root: node(root),
        panelStyleKeys: { radius: s.borderRadius, shadow: s.boxShadow.slice(0, 90), bg: s.backgroundColor, transition: [s.transitionProperty, s.transitionDuration, s.transitionTimingFunction].join(' / '), transform: s.transform, position: s.position, zIndex: s.zIndex, width: s.width, height: s.height },
        areaFrac: Math.round(areaFrac * 1000) / 1000,
        backdrop: node(bd),
        itemCount: root.querySelectorAll(itemSel).length,
        items,
        focus: active ? { tag: active.tagName.toLowerCase(), cls: (active.getAttribute('class') || '').slice(0, 40), testid: active.getAttribute('data-testid'), inside: root.contains(active), style: pick(active, ['outline-width','outline-color','outline-style','outline-offset','box-shadow']) } : null,
        animsAll: anims(root),
        viewport: { w: innerW, h: innerH, dpr: devicePixelRatio, scheme: document.documentElement.className, bodyBg: getComputedStyle(document.body).backgroundColor },
        inertCount: document.querySelectorAll('[inert]').length,
        bodyOverflow: getComputedStyle(document.body).overflow,
      };
    },
    state(sel) {
      const root = resolve(sel);
      if (!root) return { mounted: false };
      const r = root.getBoundingClientRect(); const s = getComputedStyle(root);
      return { mounted: true, w: PX(r.width), h: PX(r.height), x: PX(r.x), opacity: s.opacity, transform: s.transform, vis: s.visibility, disp: s.display };
    },
    toastScan() {
      const sel = '.t-toast-viewport,[data-globally-prevent-click-outside][aria-label="Notifications"],.t-toast,[aria-label="Notifications"][role="region"]';
      const els = [...document.querySelectorAll(sel)];
      return { viewport: els.length, items: [...document.querySelectorAll('.t-toast-item,.t-toast')].length, sample: els.slice(0, 2).map((el) => { const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return { cls: (el.getAttribute('class') || '').slice(0, 40), rect: box(el), pos: s.position, transition: [s.transitionProperty, s.transitionDuration, s.transitionTimingFunction].join(' / '), anims: anims(el) }; }) };
    },
  };
  return 'helpers-ok';
})()`;

// ---- node-side helpers -------------------------------------------------------------
let session;
const ev = async (expr) => {
  const r = await session.cdp('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error('eval: ' + (r.exceptionDetails.exception?.description || r.exceptionDetails.text));
  return r.result.value;
};
const findTrigger = (matcher, sel) => `(() => {
  ${sel ? `let nodes=[...document.querySelectorAll(${JSON.stringify(sel)})];` : `const rx=new RegExp(${JSON.stringify(matcher)},'i'); let nodes=[...document.querySelectorAll('button,[role="button"],a,th,[data-testid]')].filter((el)=>{const l=(el.getAttribute('aria-label')||el.textContent||'').replace(/\\s+/g,' ').trim();return l.length<60&&rx.test(l);});`}
  nodes=nodes.filter((el)=>{const r=el.getBoundingClientRect();return r.width>4&&r.height>4&&r.y<innerHeight;});
  const area=(el)=>{const r=el.getBoundingClientRect();return r.width*r.height;};
  const n=nodes.sort((a,b)=>area(a)-area(b))[0]; if(!n) return null;
  n.scrollIntoView({block:'center',inline:'center'}); const r=n.getBoundingClientRect();
  return JSON.stringify({label:(n.getAttribute('aria-label')||n.textContent||'').replace(/\\s+/g,' ').trim().slice(0,40),x:r.x+r.width/2,y:r.y+r.height/2});
})()`;
const clickPt = async (raw) => {
  if (!raw) return null;
  const { label, x, y } = JSON.parse(raw);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1, buttons: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1, buttons: 0 });
  return label;
};
const click = async (desc) => clickPt(await ev(desc));
const pointOf = (elExpr) => `(() => { const el = ${elExpr}; if (!el) return null; const r = el.getBoundingClientRect(); return JSON.stringify({ label: (el.textContent || el.getAttribute('aria-label') || '').trim().slice(0, 40), x: r.x + r.width / 2, y: r.y + r.height / 2 }); })()`;
const clickRaw = async (elExpr) => clickPt(await ev(pointOf(elExpr)));
const key = async ({ key: k, code, vk, modifiers = 0, text }) => {
  for (const type of ['keyDown', 'keyUp']) {
    await session.cdp('Input.dispatchKeyEvent', { type, key: k, code, text: type === 'keyDown' ? text : undefined, unmodifiedText: type === 'keyDown' ? text : undefined, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, modifiers });
  }
};
const cmdK = async () => { await key({ key: 'k', code: 'KeyK', vk: 75, modifiers: 4, text: 'k' }); };
const esc = async () => { await key({ key: 'Escape', code: 'Escape', vk: 27 }); };
// Click the record-name cell ("Bob Diaz") wherever it renders (leaf element, any tag).
const clickRecordName = async () => {
  const pt = await ev(`(() => { const el=[...document.querySelectorAll('td,th,div,span,a,button,[role="gridcell"],[role="row"] *')].find((e)=>/Bob Diaz/.test(e.innerText||'')&&e.querySelectorAll('*').length<=1); if(!el) return null; el.scrollIntoView({block:'center'}); const r=el.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2}); })()`);
  return clickPt(pt);
};

async function sampleOpen(sel, maxMs = 1600) {
  const timeline = [];
  const t0 = Date.now();
  let stable = 0, last = null;
  while (Date.now() - t0 < maxMs) {
    const st = await ev(`__P.state(${JSON.stringify(sel)})`);
    const dt = Date.now() - t0;
    timeline.push({ dt, ...st });
    if (st.mounted && st.vis !== 'hidden' && st.disp !== 'none') {
      const sig = `${st.w},${st.h},${st.opacity},${st.transform}`;
      if (sig === last) { stable += 1; if (stable >= 3) return { settleMs: dt, timeline }; } else { stable = 0; }
      last = sig;
    }
    await delay(24);
  }
  return { settleMs: null, timeline, capped: true };
}
async function sampleClose(sel, maxMs = 1600) {
  const timeline = [];
  const t0 = Date.now();
  while (Date.now() - t0 < maxMs) {
    const st = await ev(`__P.state(${JSON.stringify(sel)})`);
    const dt = Date.now() - t0;
    timeline.push({ dt, ...st });
    if (!st.mounted || parseFloat(st.opacity) < 0.02 || st.disp === 'none' || st.vis === 'hidden' || st.w <= 1) {
      return { removedMs: dt, gone: true, timeline };
    }
    await delay(24);
  }
  return { removedMs: null, gone: false, timeline, capped: true };
}

async function waitForRows(maxMs = 30000) {
  const t0 = Date.now();
  while (Date.now() - t0 < maxMs) {
    const ok = await ev(`(() => { const rows=[...document.querySelectorAll('tr,[role="row"],[class*="record-table-row"]')]; const hasText=rows.some((r)=>/Bob Diaz|Diaz/i.test(r.innerText||'')); const anyLeaf=[...document.querySelectorAll('*')].some((e)=>/Bob Diaz/.test(e.textContent||'')&&!e.children.length); return (hasText||anyLeaf); })()`);
    if (ok) return true;
    await delay(300);
  }
  return false;
}

async function reset(page) {
  await esc(); await delay(180); await esc(); await delay(180);
  await session.goto(`${ORIGIN}${page}`);
  await session.wait('Boolean(document.querySelector("table,[class*=record],input"))', 45000).catch(() => {});
  await waitForRows();
  await delay(900);
  await ev(HELPERS); // a full navigation wipes window.__P
}

async function probe(name, cfg, page = '/objects/people') {
  const reps = [];
  for (let i = 0; i < REPS; i += 1) {
    await reset(page);
    if (cfg.before) await cfg.before();
    // OPEN + enter timing
    await cfg.trigger();
    const open = cfg.sel ? await sampleOpen(cfg.sel) : { settleMs: null };
    const facet = cfg.sel ? JSON.parse(await ev(`JSON.stringify(__P.facet(${JSON.stringify(cfg.sel)}))`)) : null;
    if (cfg.afterOpen) await cfg.afterOpen();
    if (SHOT && i === 0) {
      const png = await session.tab.screenshot();
      writeFileSync(join(OUT, `${LABEL}--${name}.png`), png);
    }
    // CLOSE + exit timing
    let close = null;
    if (cfg.close && cfg.sel) { await cfg.close(); close = await sampleClose(cfg.sel); }
    const toast = facet ? await ev('__P.toastScan()') : null;
    reps.push({ open, facet, close, toast });
    await esc(); await delay(250);
  }
  const facets = reps.map((r) => r.facet).filter(Boolean);
  const agg = {
    reps,
    settleMs: spread(reps.map((r) => r.open?.settleMs)),
    removedMs: spread(reps.map((r) => r.close?.removedMs ?? null)),
    rect: facets.length ? { w: spread(facets.map((f) => f.root?.rect?.w)), h: spread(facets.map((f) => f.root?.rect?.h)), x: spread(facets.map((f) => f.root?.rect?.x)), y: spread(facets.map((f) => f.root?.rect?.y)) } : null,
    presentCount: facets.filter((f) => f.found).length,
  };
  return agg;
}

// ---- behavior definitions ----------------------------------------------------------
const CMD_SEL = '.command-menu-panel,[data-testid="command-menu"],aside[role="dialog"],[role="dialog"]';
const PANEL_SEL = '.record-side-panel,[data-side-panel],aside[role="dialog"]';
const BEHAVIORS = {
  'command-menu': { sel: CMD_SEL, trigger: async () => { await cmdK(); await delay(120); }, close: async () => { await esc(); } },
  'side-panel': { sel: PANEL_SEL, trigger: async () => { await clickRecordName(); await delay(250); }, close: async () => { await esc(); } },
  'add-column-dialog': { sel: '[role="dialog"],.t-dialog-popup,.command-menu-filter-popup', trigger: async () => { const pt = await ev(findTrigger('Add column', null)); await clickPt(pt); }, close: async () => { await esc(); } },
  'toast-inapp': {
    sel: null,
    trigger: async () => { await clickRecordName(); await delay(700); const dot = await ev(findTrigger('more options|Options|dots', '.side-panel-options-menu button,.side-panel-icon-button,[aria-label="More options"],button[aria-haspopup]')); await clickPt(dot); await delay(500); const cp = await ev(findTrigger('copy.{0,8}link|copy record|share')); await clickPt(cp); },
    afterOpen: async () => { await delay(700); },
    close: null,
  },
  'focus-cursor': {
    sel: null,
    trigger: async () => { const pt = await ev(findTrigger('Search', '.global-search,[aria-label="Search"],button')); await clickPt(pt); await delay(400); const btn = await ev('(()=>{const b=document.querySelector(".global-search,button");if(!b)return null;b.focus();const cs=getComputedStyle(b);return JSON.stringify({label:(b.getAttribute("aria-label")||b.textContent||"").trim().slice(0,30),focusRing:{outlineWidth:cs.outlineWidth,outlineStyle:cs.outlineStyle,outlineColor:cs.outlineColor,outlineOffset:cs.outlineOffset,boxShadow:cs.boxShadow.slice(0,120),cursor:cs.cursor,transition:[cs.transitionProperty,cs.transitionDuration].join(" / ")},anim:b.getAnimations({subtree:true}).length});})()'); reps_focus.push(btn ? JSON.parse(btn) : null); },
    close: null,
  },
  'drag-column': {
    sel: null,
    trigger: async () => { const hdr = await ev('(()=>{const h=[...document.querySelectorAll("th,[role=columnheader],[class*=column-header] , [class*=header-cell]")].find((e)=>/^name$/i.test((e.innerText||"").trim()));if(!h)return null;const r=h.getBoundingClientRect();return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2,w:r.width});})()'); if (!hdr) { drag_last = 'no-header'; return; }
      const { x, y } = JSON.parse(hdr);
      const cs = await ev(`(()=>{const h=[...document.querySelectorAll("th,[role=columnheader],[class*=column-header],[class*=header-cell]")].find((e)=>/^name$/i.test((e.innerText||'').trim()));const s=h?getComputedStyle(h):null;return s?JSON.stringify({cursor:s.cursor,userSelect:s.userSelect,transition:[s.transitionProperty,s.transitionDuration].join(' / ')}):null;})()`);
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1 });
      for (let step = 1; step <= 8; step += 1) { await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x + step * 40, y: y + 4, buttons: 1 }); await delay(60); }
      const mid = await ev('(()=>{const g=[...document.querySelectorAll("[class*=drag],[class*=ghost],[class*=placeholder],[class*=drop],[data-dragging],.column-placeholder")].filter((e)=>{const r=e.getBoundingClientRect();return r.width>20&&r.height>10;}).slice(0,4).map((e)=>{const r=e.getBoundingClientRect();const s=getComputedStyle(e);return{cls:(e.getAttribute("class")||"").split(/\\s+/).slice(0,3).join(" "),rect:{x:Math.round(r.x),y:Math.round(r.y),w:Math.round(r.width),h:Math.round(r.height)},opacity:s.opacity,shadow:s.boxShadow.slice(0,60),border:s.borderLeftWidth+" "+s.borderLeftColor,bg:s.backgroundColor};});return JSON.stringify(g);})()');
      drag_last = { headerCss: cs ? JSON.parse(cs) : null, ghosts: mid ? JSON.parse(mid) : [] };
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: x + 320, y: y + 4, button: 'left', buttons: 0 }); },
    close: null,
  },
};
let reps_focus = [];
let drag_last = null;

// ---- auth --------------------------------------------------------------------------
async function auth() {
  await session.goto(`${ORIGIN}/welcome`);
  await session.wait('document.readyState === "complete"', 40000);
  await delay(1500);
  await ev(`try{localStorage.setItem('nudge.theme',${JSON.stringify(THEME)});}catch(e){}`);
  if (SIDE === 'port') {
    const seeded = JSON.parse(readFileSync(TOKEN, 'utf8'));
    await session.storage({ 'nudge.token': seeded.token, 'nudge.workspaceId': seeded.workspaceId, 'nudge.serverUrl': seeded.origin ?? ORIGIN, 'nudge.theme': THEME });
    await session.goto(`${ORIGIN}/objects/people`);
    await session.wait('Boolean(document.querySelector("table,[class*=record],input,.global-search"))', 90000);
    await waitForRows();
    await delay(2000);
  } else {
    const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
    const gate = '([...document.querySelectorAll("button,a,div,span,p")].filter((e)=>/^continue$/i.test((e.textContent||"").trim())).sort((a,b)=>a.children.length-b.children.length)[0])';
    if (await ev(`Boolean(${gate})`)) await clickRaw(gate);
    await delay(1800);
    await session.wait('Boolean(document.querySelector("input"))', 40000);
    await clickRaw('([...document.querySelectorAll("input")].find((i)=>/email/i.test(i.placeholder||""))||document.querySelector("input"))');
    await session.insertText(creds.email); await delay(700);
    await clickRaw('([...document.querySelectorAll("button")].find((b)=>/sign in|continue|next/i.test(b.textContent||"")))'); await delay(1500);
    await session.wait('Boolean(document.querySelector("input[type=password]"))', 40000);
    await clickRaw('document.querySelector("input[type=password]")');
    await session.insertText(creds.password); await delay(700);
    await clickRaw('([...document.querySelectorAll("button")].find((b)=>/sign in|continue|next/i.test(b.textContent||"")))');
    await session.wait('!location.pathname.startsWith("/welcome")', 90000);
    await delay(3000);
    await session.goto(`${ORIGIN}/objects/people`);
    await session.wait('Boolean(document.querySelector("table,[class*=record],input"))', 90000);
    await delay(4000);
  }
}

const meta = { side: SIDE, theme: THEME, origin: ORIGIN, viewport: { w: WIDTH, h: HEIGHT, dpr: 2 }, reps: REPS, capturedAt: new Date().toISOString(), chrome: 'Chrome for Testing (CDP)' };
try {
  session = await openSession({ width: WIDTH, height: HEIGHT, port: CDP_PORT });
  await session.cdp('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: THEME }] });
  process.stdout.write('[step] auth...\n');
  await auth();
  process.stdout.write('[step] authed ' + (await ev('location.pathname')) + '\n');
  await ev(HELPERS);
  meta.scheme = await ev('document.documentElement.className + "|" + getComputedStyle(document.body).backgroundColor');
  meta.authedUrl = await ev('location.href');
  meta.hasRecord = await ev('Boolean([...(document.querySelectorAll("[class*=record-table-row],tr,td,td a,a[href]")||[])].find((e)=>/Bob Diaz/.test(e.innerText||"")))');

  const names = ONLY.length ? ONLY : Object.keys(BEHAVIORS);
  const out = { meta, behaviors: {} };
  for (const name of names) {
    const cfg = BEHAVIORS[name];
    if (!cfg) continue;
    try {
      if (name === 'focus-cursor') { reps_focus = []; const agg = await probe(name, cfg); agg.samples = reps_focus; out.behaviors[name] = agg; }
      else if (name === 'drag-column') { drag_last = null; const agg = await probe(name, cfg); agg.drag = drag_last; out.behaviors[name] = agg; }
      else if (name === 'toast-inapp') { const agg = await probe(name, cfg); out.behaviors[name] = agg; }
      else { out.behaviors[name] = await probe(name, cfg); }
      const b = out.behaviors[name];
      process.stdout.write(`${name.padEnd(18)} present=${b.reps.filter((r)=>r.facet&&r.facet.found).length}/${REPS} settle=${JSON.stringify(b.settleMs)} removed=${JSON.stringify(b.removedMs)} rectW=${JSON.stringify(b.rect?.w)}\n`);
    } catch (e) { out.behaviors[name] = { error: e.message }; process.stdout.write(`${name.padEnd(18)} ERROR ${e.message}\n`); }
  }
  writeFileSync(join(OUT, `${LABEL}.json`), JSON.stringify(out, null, 2));
  process.stdout.write(`\nwrote ${join(OUT, `${LABEL}.json`)}\nscheme=${meta.scheme} authed=${meta.authedUrl} hasRecord=${meta.hasRecord}\n`);
} catch (e) {
  process.stderr.write('CAPTURE_FAILED ' + (e.stack || e.message || e) + '\n');
  process.exitCode = 1;
} finally {
  try { await session?.close(); } catch {}
}
