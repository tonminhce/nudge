// Two-sided chord-behaviour capture: dispatches each candidate key chord as a real CDP key event and
// records the DOM delta it produced, on the port and on the reference, inside one run per side.
//
//   node capture-chords.mjs --mode nudge    --base http://127.0.0.1:3095 --creds /tmp/nudge-parity-creds.json    --screen people-table --out /tmp/ks/port-people-table.json
//   node capture-chords.mjs --mode reference --base http://127.0.0.1:3001  --creds /tmp/nudge-ref-creds.json      --screen people-table --out /tmp/ks/ref-people-table.json
//
// An inventory of key names is not a chord. A leg is only evidence when the same run shows the event being
// consumed (defaultPrevented read at the last bubble listener) AND a counted DOM change attributable to it.
// The reference is read-only: a non-GET fetch/XHR spy runs for the whole session and its tally is written
// into the artifact, so a chord that would have mutated the reference is visible rather than silent.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
    return pairs;
  }, []),
);

const MODE = args.mode;
const BASE = args.base;
const SCREEN = args.screen;
const OUT = resolve(process.cwd(), args.out);
const CREDS = args.creds ?? (MODE === 'reference' ? '/tmp/nudge-ref-creds.json' : '/tmp/nudge-parity-creds.json');
const TOKEN_FILE = args.tokenfile ?? '/tmp/ref-token-ks.json';
const SETTLE = Number(args.settle ?? 900);
// A targeted re-measure of a few chords (post-fix verification) must not require replaying the whole tier.
const CHORD_FILTER = args.chords ? args.chords.split(',').map((name) => name.trim()).filter(Boolean) : null;
if (!MODE || !BASE || !SCREEN || !OUT) {
  throw new Error('usage: --mode nudge|reference --base URL --screen NAME --out FILE [--creds FILE] [--port N]');
}

const log = [];
const say = (msg) => {
  log.push(msg);
  console.log(msg);
};

// ---------------------------------------------------------------- chord battery

const KEY_DESCRIPTORS = {
  x: ['KeyX', 88],
  a: ['KeyA', 65],
  j: ['KeyJ', 74],
  k: ['KeyK', 75],
  o: ['KeyO', 79],
  f: ['KeyF', 70],
  '/': ['Slash', 191],
  '?': ['Slash', 191],
  '*': ['Digit8', 56],
  Enter: ['Enter', 13],
  Escape: ['Escape', 27],
  Delete: ['Delete', 46],
  Backspace: ['Backspace', 8],
  Tab: ['Tab', 9],
  ' ': ['Space', 32],
  ArrowDown: ['ArrowDown', 40],
  ArrowUp: ['ArrowUp', 38],
  ArrowLeft: ['ArrowLeft', 37],
  ArrowRight: ['ArrowRight', 39],
};

// name -> {key, code, vk, mods, mutates, primed}
// `primed` legs run after one ArrowDown so the grid's own focus model owns the precondition; without it a
// navigation chord has no subject and its silence would read as "unbound" instead of "nothing to act on".
function chord(name, opts = {}) {
  const parts = name.split('+');
  const head = parts[parts.length - 1];
  const keyName = head === 'space' ? ' ' : head;
  const [code, vk] = KEY_DESCRIPTORS[keyName] ?? ['Key' + keyName.toUpperCase(), keyName.toUpperCase().charCodeAt(0)];
  let mods = 0;
  if (name.includes('shift')) mods |= 8;
  if (name.includes('ctrl')) mods |= 2;
  if (name.includes('meta')) mods |= 4;
  return {
    name,
    key: keyName,
    code,
    vk,
    mods,
    printable: keyName.length === 1,
    mutates: Boolean(opts.mutates),
    skip: opts.skip ?? null,
    label: opts.label ?? null,
  };
}

const GRID_CHORDS = [
  'j', 'k', 'ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight', 'x', 'shift+x', 'ctrl+a', 'meta+a',
  'Enter', 'space', 'shift+Enter', 'ctrl+Enter', 'meta+Enter', 'Delete', 'Tab', 'shift+Tab', 'Backspace', 'Escape',
].map((n) => chord(n));

const GLOBAL_CHORDS = [
  '/', '@', 'ctrl+k', 'meta+k', 'ctrl+o', 'meta+o', 'ctrl+j', 'meta+j', 'shift+?', 'meta+?', '*', 'shift+f',
].map((n) => chord(n, { mutates: n === 'shift+f' }));

const SCREENS = {
  'people-table': {
    route: '/objects/people',
    ready: "document.querySelectorAll('[data-selectable-id], .record-table-row').length > 0",
    chords: [...GRID_CHORDS, ...GLOBAL_CHORDS],
    primedChords: ['j', 'k', 'ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight', 'x', 'shift+x', 'ctrl+a', 'meta+a', 'Enter', 'space', 'shift+Enter', 'ctrl+Enter', 'meta+Enter', 'Delete'],
    // Every chord this run scored as consumed-but-unchanged on the reference, or unbound on the port:
    // re-tested with the table itself focused, so the verdict names a binding gap rather than a focus model.
    focusChords: ['j', 'k', 'ArrowDown', 'ArrowUp', 'x', 'shift+x', 'ctrl+a', 'meta+a', 'Enter', 'space', 'shift+Enter', 'ctrl+Enter', 'meta+Enter', 'Delete'],
  },
  'command-menu': {
    route: '/objects/people',
    open: 'meta+k',
    ready: "document.querySelectorAll('[role=\"dialog\"], [role=\"listbox\"], [role=\"option\"], input[placeholder*=\"Search\" i], .t-command-input').length > 0",
    chords: ['Escape', 'Backspace', 'ArrowDown', 'ArrowUp', 'Enter', 'Tab', 'shift+Tab', 'meta+k', '@', '/'].map((n) => chord(n)),
    primedChords: [],
  },
  'record-panel': {
    route: '/objects/people',
    open: 'row-activation',
    ready: "document.querySelectorAll('aside, [role=\"dialog\"], [aria-modal=\"true\"]').length > 0",
    chords: ['Escape', 'ctrl+o', 'meta+o', 'ctrl+j', 'meta+j', 'Tab', 'shift+Tab', '/', '@', 'meta+k', 'j', 'ArrowDown', 'Delete', 'Backspace'].map((n) => chord(n)),
    primedChords: [],
  },
  'shortcuts-dialog': {
    route: '/objects/people',
    open: 'shift+?',
    ready: "([...document.querySelectorAll('h1,h2,h3,h4,h5,h6')].some((h) => /keyboard shortcuts/i.test(h.textContent ?? '')))",
    chords: ['Escape', 'Tab', 'shift+Tab', 'shift+?', 'meta+?'].map((n) => chord(n)),
    primedChords: [],
  },
};

const screen = SCREENS[SCREEN];
if (!screen) throw new Error(`unknown screen ${SCREEN}; known: ${Object.keys(SCREENS).join(', ')}`);

// ---------------------------------------------------------------- snapshot

const SNAP = `(() => {
  const reference = ${JSON.stringify(MODE === 'reference')};
  const text = (node) => (node ? (node.innerText ?? node.textContent ?? '').replace(/\\s+/g, ' ').trim() : '');
  const cls = (node) => (node && node.className && typeof node.className === 'string' ? node.className : '');
  const rowSel = reference ? '[data-selectable-id]' : '.record-table-row';
  const rows = [...document.querySelectorAll(rowSel)];
  const checkedRows = rows.filter((row) => {
    const box = row.querySelector('input[type="checkbox"]');
    return box ? box.checked : row.getAttribute('aria-selected') === 'true';
  }).length;
  const focusedRow = reference
    ? rows.findIndex((row) => row.dataset.focused === 'true' || row.getAttribute('aria-selected') === 'true')
    : rows.findIndex((row) => row === document.activeElement || row.contains(document.activeElement));
  const active = document.activeElement;
  const groups = [...document.querySelectorAll('[role="group"]')].map((group) => ({
    heading: text(group.querySelector('h1,h2,h3,h4,h5,h6')),
    rows: [...group.children]
      .filter((node) => !/^h[1-6]$/i.test(node.tagName))
      .map((row) => {
        const chips = [...row.querySelectorAll('[role="img"]')].map((chip) => ({
          aria: chip.getAttribute('aria-label') ?? '',
          glyphs: [...chip.querySelectorAll('kbd')].map((kbd) => text(kbd)).filter(Boolean),
          own: text(chip),
        }));
        const keyPart = chips.map((chip) => chip.glyphs.join('')).join(' or ');
        const whole = text(row);
        // The chord is removed by the chip's own rendered text, not by a suffix match: a port chord whose
        // glyphs are separate flex items reads "⌘ K" in innerText while the reference reads "⌘K", and a
        // suffix rule silently leaves the glyphs inside the label - which is then reported as a divergence
        // between the two apps rather than between the two snapshots.
        let label = whole;
        for (const chip of chips) {
          if (chip.own && label.includes(chip.own)) label = label.replace(chip.own, ' ');
        }
        label = label.replace(/\s+/g, ' ').trim();
        if (!label) label = keyPart && whole.endsWith(keyPart) ? whole.slice(0, -keyPart.length).trim() : whole;
        return {
          label,
          chips,
        };
      }),
  }));
  const bodyText = document.body?.innerText ?? '';
  const selectedMatch = bodyText.match(/([0-9]+)[^0-9a-zA-Z]+selected/i);
  const seen = (window.__ksSeen ?? []);
  const last = seen[seen.length - 1] ?? null;
  return JSON.stringify({
    url: location.pathname + location.search,
    rows: rows.length,
    checkedRows,
    pageChecked: document.querySelectorAll('input[type=checkbox]:checked').length,
    focusedRow,
    activeTag: active ? active.tagName : '',
    activeCls: active ? cls(active).slice(0, 50) : '',
    activeText: text(active).slice(0, 40),
    dialogRole: document.querySelectorAll('[role="dialog"], [aria-modal="true"]').length,
    options: document.querySelectorAll('[role="option"], [role="menuitem"]').length,
    lists: document.querySelectorAll('[role="listbox"], [role="menu"]').length,
    asides: document.querySelectorAll('aside').length,
    inputs: document.querySelectorAll('input, textarea').length,
    focusedIsInput: /^(INPUT|TEXTAREA)$/.test(active ? active.tagName : ''),
    kbdCount: document.querySelectorAll('kbd').length,
    groups,
    selectedLabel: selectedMatch ? Number(selectedMatch[1]) : 0,
    bodyLen: bodyText.length,
    errorAlert: reference
      ? [...document.querySelectorAll('[role="alert"]')].map((n) => text(n).slice(0, 60)).filter(Boolean).slice(0, 3)
      : [],
    panelText: text(document.querySelector('aside') ?? null).slice(0, 60),
    headingTexts: [...document.querySelectorAll('h1,h2,h3,h4,h5,h6')].map((h) => text(h)).filter(Boolean).slice(0, 10),
    writes: (window.__ksWrites ?? []),
    lastEvent: last,
    seenCount: seen.length,
  });
})()`;

const CENSUS = `(() => {
  const reference = ${JSON.stringify(MODE === 'reference')};
  const counts = {};
  const probe = [
    '[data-selectable-id]', '.record-table-row', '[data-focused="true"]', '[role="dialog"]', '[role="group"]',
    '[role="option"]', '[role="listbox"]', '[role="img"]', 'kbd', 'aside', '[aria-modal="true"]', 'input',
    '[data-scope]', '[data-testid]', '[draggable="true"]', 'table', 'tr', 'td',
  ];
  for (const sel of probe) counts[sel] = document.querySelectorAll(sel).length;
  const dataAttrs = new Set();
  for (const node of document.querySelectorAll('body *')) {
    for (const attr of node.getAttributeNames ? node.getAttributeNames() : []) {
      if (attr.startsWith('data-')) dataAttrs.add(attr);
    }
    if (dataAttrs.size > 60) break;
  }
  return JSON.stringify({
    counts,
    dataAttrs: [...dataAttrs].sort(),
    testids: [...new Set([...document.querySelectorAll('[data-testid]')].map((n) => n.getAttribute('data-testid')))].sort().slice(0, 60),
    scopes: [...new Set([...document.querySelectorAll('[data-scope]')].map((n) => n.getAttribute('data-scope')))].sort().slice(0, 60),
    wasm: performance.getEntriesByType('resource').map((e) => e.name).filter((n) => n.endsWith('.wasm')).join(','),
    bundleHints: performance.getEntriesByType('resource').map((e) => e.name.split('/').pop()).filter((n) => /index|Dialog|SidePanel|TabList|useCombined/.test(n)).slice(0, 25),
    reference,
  });
})()`;

// ---------------------------------------------------------------- run

const session = await openSession({
  port: Number(args.port ?? 9581),
  width: 1440,
  height: 900,
});
const { evaluate, cdp: send } = session;

async function snap() {
  return JSON.parse(await evaluate(SNAP));
}

// The counted fields that define "the screen is in the state the leg is meant to start from". A leg whose
// pre-state differs from the captured baseline measures the chord on top of leftover UI, so the difference
// is recorded as data and the scorer decides what it means. `focusedRow` is deliberately absent: a primed
// navigation leg starts on a row the previous leg's prime focused, which is the precondition being tested,
// not contamination - measured on the port, that is the only field a reset leaves behind.
const BASELINE_FIELDS = ['url', 'dialogRole', 'rows', 'checkedRows', 'inputs', 'asides'];

let baseline = null;

function startClean(state) {
  if (!baseline || !state) return true;
  return BASELINE_FIELDS.every((key) => JSON.stringify(baseline[key]) === JSON.stringify(state[key]));
}

function diff(before, after) {
  const changed = {};
  for (const key of Object.keys(after)) {
    if (key === 'writes' || key === 'lastEvent' || key === 'seenCount') continue;
    const a = JSON.stringify(before[key]);
    const b = JSON.stringify(after[key]);
    if (a !== b) changed[key] = { before: before[key], after: after[key] };
  }
  return changed;
}

async function press(spec) {
  const base = {
    key: spec.key,
    code: spec.code,
    windowsVirtualKeyCode: spec.vk,
    nativeVirtualKeyCode: spec.vk,
    modifiers: spec.mods,
  };
  const text = spec.printable ? spec.key : undefined;
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...(text ? { text, unmodifiedText: text } : {}), ...base });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...base });
}

async function installProbes() {
  await evaluate(`(() => {
    window.__ksSeen = [];
    window.__ksWrites = [];
    const describe = (event) => ({
      key: event.key,
      code: event.code,
      mods: (event.ctrlKey ? 'C' : '') + (event.metaKey ? 'M' : '') + (event.shiftKey ? 'S' : '') + (event.altKey ? 'A' : ''),
      target: event.target ? event.target.tagName + '.' + String(typeof event.target.className === 'string' ? event.target.className : '').slice(0, 24) : '',
      prevented: event.defaultPrevented,
      bubbled: false,
    });
    // Capture phase on window is the first listener in the path, so an application handler that calls
    // stopPropagation on document or on the focused node cannot hide the event. defaultPrevented is only
    // final once the whole path has run, so the record is re-read on a later task.
    window.addEventListener('keydown', (event) => {
      const rec = describe(event);
      window.__ksSeen.push(rec);
      setTimeout(() => { rec.prevented = event.defaultPrevented; }, 0);
    }, true);
    window.addEventListener('keydown', (event) => {
      const rec = window.__ksSeen[window.__ksSeen.length - 1];
      if (rec && rec.key === event.key) rec.bubbled = true;
    });
    const label = (url, body) => {
      if (typeof body !== 'string' || !body.length || body.length > 4000) return '';
      let parsed;
      try {
        parsed = JSON.parse(body);
      } catch {
        return 'unparsed';
      }
      const query = typeof parsed.query === 'string' ? parsed.query : '';
      const named = query.match(/(mutation|query|subscription)\\s+([A-Za-z0-9_]+)/);
      const root = query.match(/\\bmutation\\b[^{]*\\{\\s*([A-Za-z_][A-Za-z0-9_]*)/);
      return parsed.operationName
        || (named ? named[1].toLowerCase() + ':' + named[2] : '')
        || (root ? 'mutation:' + root[1] : query ? (root ? '' : 'query') : 'body');
    };
    const recordWrite = (method, url, body) => {
      if (!/^(POST|PUT|PATCH|DELETE)$/i.test(method)) return;
      const path = String(url).replace(/^https?:\\/\\/[^/]+/, '').slice(0, 80);
      const op = label(url, body);
      window.__ksWrites.push(method.toUpperCase() + ' ' + path + (op ? ' op=' + op : ''));
    };
    const originalFetch = window.fetch;
    window.fetch = function (input, init) {
      const method = (init && init.method) || (input && input.method) || 'GET';
      const body = (init && init.body) || (input && input.body);
      recordWrite(method, (input && input.url) || input || '', typeof body === 'string' ? body : null);
      return originalFetch.apply(this, arguments);
    };
    const open = XMLHttpRequest.prototype.open;
    XMLHttpRequest.prototype.open = function (method, url) {
      this.__ksTarget = { method, url };
      return open.apply(this, arguments);
    };
    const originalSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.send = function (body) {
      if (this.__ksTarget) recordWrite(this.__ksTarget.method, this.__ksTarget.url, typeof body === 'string' ? body : null);
      return originalSend.apply(this, arguments);
    };
    const sendBeacon = navigator.sendBeacon ? navigator.sendBeacon.bind(navigator) : null;
    if (sendBeacon) navigator.sendBeacon = (url, data) => { recordWrite('POST', url, null); return sendBeacon(url, data); };
    return true;
  })()`);
}

async function signIn() {
  const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
  const setField = (selector, value) => evaluate(`(() => {
    const node = document.querySelector(${JSON.stringify(selector)});
    if (!node) return false;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(node, ${JSON.stringify(value)});
    node.dispatchEvent(new Event('input', { bubbles: true }));
    node.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  })()`);
  const clickButton = (pattern) => evaluate(`(() => {
    const hit = [...document.querySelectorAll('button,[role="button"]')].find((b) => new RegExp(${JSON.stringify(pattern)}, 'i').test((b.textContent ?? '') + ' ' + (b.getAttribute('aria-label') ?? '')));
    if (!hit) return 'none';
    hit.click();
    return (hit.textContent ?? '').trim().slice(0, 24);
  })()`);
  // Leptos mounts the form and attaches its input listeners in separate passes, so a value set the moment
  // the node appears can be dropped. Each attempt settles after the mount and re-verifies the route.
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    await session.goto(`${BASE}/welcome`);
    await session.settle(attempt === 1 ? 6000 : 4000);
    await session.wait('Boolean(document.querySelector("input"))', 30000);
    await session.settle(1500);
    const emailSelector = MODE === 'reference'
      ? 'input[type="email"], input[placeholder*="Email" i], input'
      : 'input[placeholder*="Email" i], input';
    const filledEmail = await setField(emailSelector, creds.email);
    const clicked1 = await clickButton('continue|sign in|next');
    await session.settle(2500);
    const hasPassword = await session.wait('Boolean(document.querySelector("input[type=\\"password\\"]"))', 15000);
    const filledPassword = hasPassword ? await setField('input[type="password"]', creds.password) : false;
    const clicked2 = hasPassword ? await clickButton('sign in|log in|continue') : 'skipped';
    const left = await session.wait("!location.pathname.startsWith('/welcome')", 30000);
    const path = await evaluate('location.pathname');
    const alerts = await evaluate('JSON.stringify([...document.querySelectorAll("[role=\\"alert\\"]")].map((n) => (n.textContent ?? "").trim().slice(0, 50)).filter(Boolean).slice(0, 3))');
    say(`sign_in attempt=${attempt} emailSet=${filledEmail} click1=${clicked1} password=${hasPassword} click2=${clicked2} left=${left} path=${path} alerts=${alerts}`);
    if (left) {
      await session.settle(3500);
      return;
    }
  }
  throw new Error('sign-in did not leave /welcome after 3 attempts');
}

async function resetToScreen() {
  await session.goto(`${BASE}${screen.route}`);
  await session.wait(screen.ready, 45000);
  await session.settle(2000);
  await installProbes();
}

async function openScreen() {
  if (!screen.open) return;
  if (screen.open === 'row-activation') {
    const clicked = await evaluate(`(() => {
      const reference = ${JSON.stringify(MODE === 'reference')};
      const row = document.querySelector(reference ? '[data-selectable-id]' : '.record-table-row');
      if (!row) return 'no-row';
      const target = row.querySelector('[role="gridcell"], td, div') ?? row;
      const rect = target.getBoundingClientRect();
      target.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: rect.x + 6, clientY: rect.y + 6 }));
      target.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, clientX: rect.x + 6, clientY: rect.y + 6 }));
      target.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: rect.x + 6, clientY: rect.y + 6 }));
      target.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, clientX: rect.x + 6, clientY: rect.y + 6 }));
      return 'clicked';
    })()`);
    say(`panel_open ${clicked}`);
    const opened = await session.wait(screen.ready, 20000);
    say(`panel_ready ${opened}`);
    await session.settle(2500);
    return;
  }
  // Readiness is measured as the surface appearing, not as a selector list: the reference's menu markup is
  // hashed, and a `ready=false` wait that times out leaves every later leg of the screen unverified.
  const inputsBefore = await evaluate('document.querySelectorAll("input").length');
  await press(chord(screen.open));
  await session.settle(1800);
  const opened = await session.wait(`document.querySelectorAll("input").length > ${inputsBefore}`, 12000);
  const ready = await session.wait(screen.ready, 100);
  say(`screen_open ${screen.open} inputs=${inputsBefore}->${await evaluate('document.querySelectorAll("input").length')} appeared=${opened} ready=${ready}`);
  await session.settle(1200);
  await installProbes();
}

async function focusGrid() {
  // A single click hands the table DOM focus without activating a row. The reference's navigation chords
  // are consumed with no counted change when the chord is dispatched at document.body, so this separates
  // "the port has no binding" from "both sides bind it, from a focused grid".
  const clicked = await evaluate(`(() => {
    const reference = ${JSON.stringify(MODE === 'reference')};
    const row = document.querySelector(reference ? '[data-selectable-id]' : '.record-table-row');
    if (!row) return 'no-row';
    const target = row.querySelector('[role="gridcell"], td, div') ?? row;
    const rect = target.getBoundingClientRect();
    target.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: rect.x + 6, clientY: rect.y + 6 }));
    target.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, clientX: rect.x + 6, clientY: rect.y + 6 }));
    target.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: rect.x + 6, clientY: rect.y + 6 }));
    target.focus?.();
    return 'clicked';
  })()`);
  await session.settle(700);
  return clicked;
}

async function runLeg(spec, kind = 'raw') {
  const primed = kind === 'primed';
  const before = await snap();
  let prime = null;
  if (primed) {
    await press(chord('ArrowDown'));
    await session.settle(700);
    prime = await snap();
  } else if (kind === 'gridfocus') {
    await focusGrid();
    prime = await snap();
  }
  const seenBefore = await evaluate('(window.__ksSeen ?? []).length');
  if (spec.mutates && MODE === 'reference') {
    return {
      chord: spec.name,
      leg: kind,
      verdict: 'SKIPPED-READ-ONLY',
      reason: 'the chord acts on record data; the reference is read-only',
      before,
    };
  }
  if (spec.skip) {
    return { chord: spec.name, leg: kind, verdict: spec.verdict ?? 'SKIPPED', reason: spec.skip, before };
  }
  await press(spec);
  await session.settle(SETTLE);
  const after = await snap();
  const events = await evaluate(`JSON.stringify((window.__ksSeen ?? []).slice(${seenBefore}))`);
  const observed = JSON.parse(events);
  const delta = diff(primed || kind === 'gridfocus' ? prime : before, after);
  return {
    chord: spec.name,
    leg: kind,
    before: primed || kind === 'gridfocus' ? prime : before,
    after,
    prime: primed ? 'ArrowDown' : kind === 'gridfocus' ? 'row-click' : 'none',
    cleanStart: startClean(before),
    observed: observed.slice(0, 4),
    consumed: observed.some((e) => e.prevented),
    bubbled: observed.some((e) => e.bubbled),
    reachedPage: observed.length > 0,
    delta,
    deltaKeys: Object.keys(delta),
    writesAdded: after.writes.length - (primed || kind === 'gridfocus' ? prime : before).writes.length,
  };
}

mkdirSync(dirname(OUT), { recursive: true });
const artifact = {
  mode: MODE,
  base: BASE,
  screen: SCREEN,
  route: screen.route,
  capturedAt: new Date().toISOString(),
  settleMs: SETTLE,
  tokenProbe: null,
  census: null,
  legs: [],
  log,
};

try {
  if (MODE === 'reference') {
    try {
      const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
      const res = await fetch(`${BASE}/metadata`, {
        method: 'POST',
        headers: { 'content-type': 'application/json', authorization: `Bearer ${seeded.token}` },
        body: JSON.stringify({ query: 'query { __schema { queryType { fields { name } } } }' }),
      });
      const body = await res.json();
      artifact.tokenProbe = {
        http: res.status,
        countable_fields: body?.data?.__schema?.queryType?.fields?.length ?? 0,
        errors: Boolean(body?.errors),
        mintedAt: seeded.mintedAt ?? 'unknown',
      };
      say(`token_probe http=${res.status} fields=${artifact.tokenProbe.countable_fields} errors=${artifact.tokenProbe.errors}`);
    } catch (error) {
      artifact.tokenProbe = { error: error.message };
      say(`token_probe FAILED ${error.message}`);
    }
  }

  await signIn();
  await resetToScreen();
  await openScreen();
  artifact.census = JSON.parse(await evaluate(CENSUS));
  say(`census rows=${artifact.census.counts['[data-selectable-id]'] || artifact.census.counts['.record-table-row']} dialogs=${artifact.census.counts['[role="dialog"]']} groups=${artifact.census.counts['[role="group"]']}`);

  const initial = await snap();
  artifact.initial = initial;
  baseline = initial;
  say(`initial url=${initial.url} rows=${initial.rows} checked=${initial.checkedRows} focused=${initial.focusedRow} dialog=${initial.dialogRole}`);
  // A well-formed capture over an empty page exits 0, so the render is asserted before any leg is recorded.
  if (initial.rows === 0) {
    throw new Error(`NO_ROWS on ${MODE} ${screen.route} bodyLen=${initial.bodyLen} alerts=${JSON.stringify(initial.errorAlert)}`);
  }
  if (MODE === 'reference' && initial.errorAlert && initial.errorAlert.length) {
    throw new Error(`ERROR_ALERT on ${MODE} ${SCREEN}: ${JSON.stringify(initial.errorAlert)}`);
  }

  const ensureClean = async (name) => {
    if (startClean(await snap())) return;
    await press(chord('Escape'));
    await session.settle(600);
    if (!startClean(await snap())) {
      await resetToScreen();
      await openScreen();
      say(`RESET ${name} reload`);
      const reloaded = await snap();
      say(`RESET_VERIFY ${name} clean=${startClean(reloaded)} url=${reloaded.url} dialog=${reloaded.dialogRole} checked=${reloaded.checkedRows}`);
    } else {
      say(`RESET ${name} escape`);
    }
  };

  const chordList = CHORD_FILTER ? screen.chords.filter((spec) => CHORD_FILTER.includes(spec.name)) : screen.chords;
  say(`chord_filter=${CHORD_FILTER ? CHORD_FILTER.join('|') : 'off'} selected=${chordList.length} of ${screen.chords.length}`);
  for (const spec of chordList) {
    const raw = await runLeg(spec, 'raw');
    artifact.legs.push(raw);
    say(`LEG ${raw.chord} raw consumed=${raw.consumed ?? '-'} delta=${(raw.deltaKeys ?? []).slice(0, 6).join(',') || 'none'}`);
    // A select chord leaves its own selection on the page, which the next leg would then measure from.
    await ensureClean(raw.chord);
    if (screen.primedChords?.includes(raw.chord)) {
      const primed = await runLeg(spec, 'primed');
      artifact.legs.push(primed);
      say(`LEG ${primed.chord} primed consumed=${primed.consumed ?? '-'} delta=${(primed.deltaKeys ?? []).slice(0, 6).join(',') || 'none'}`);
      await ensureClean(raw.chord);
    }
    if (screen.focusChords?.includes(raw.chord)) {
      const grounded = await runLeg(spec, 'gridfocus');
      artifact.legs.push(grounded);
      say(`LEG ${grounded.chord} gridfocus consumed=${grounded.consumed ?? '-'} delta=${(grounded.deltaKeys ?? []).slice(0, 6).join(',') || 'none'}`);
      await ensureClean(raw.chord);
    }
  }

  artifact.writes = await evaluate('JSON.stringify(window.__ksWrites ?? [])').then((s) => JSON.parse(s));
  say(`writes_total=${artifact.writes.length}`);
  writeFileSync(OUT, JSON.stringify(artifact, null, 2));
  say(`WROTE ${OUT} legs=${artifact.legs.length}`);
} catch (error) {
  say(`CAPTURE_FAILED ${error.message}`);
  writeFileSync(OUT, JSON.stringify({ ...artifact, failed: error.message }, null, 2));
  process.exitCode = 1;
} finally {
  await session.close?.();
}
