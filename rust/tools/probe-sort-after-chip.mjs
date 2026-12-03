import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const ORIGIN = process.env.PROBE_ORIGIN;
const TOKEN_FILE = process.env.PROBE_TOKEN_FILE;
const OUT = process.env.PROBE_OUT;
const ROUTE = process.env.PROBE_ROUTE ?? '/objects/people';
const CHIP = process.env.PROBE_CHIP ?? '[data-testid="workspace-dropdown"], [class*="workspace-switcher"]';
const CREDS = process.env.PROBE_CREDS ?? '/tmp/nudge-ref-creds.json';

if (!ORIGIN || !OUT) throw new Error('PROBE_ORIGIN and PROBE_OUT are required; PROBE_TOKEN_FILE=none drives the reference sign-in flow');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const session = await openSession({ port: 9880 + (process.pid % 40), width: 1440, height: 900 });

const px = (n) => Math.round(n * 100) / 100;
const DUMP = `(() => {
  const px = (n) => Math.round(n * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const describe = (el) => { const r = el.getBoundingClientRect(); const s = getComputedStyle(el); const p = el.parentElement; const ps = p ? getComputedStyle(p) : null; const pr = p ? p.getBoundingClientRect() : null; return { cls: String(el.className).slice(0, 80), tag: el.tagName, role: el.getAttribute('role'), state: el.getAttribute('data-state'), side: el.getAttribute('data-side'), align: el.getAttribute('data-align'), text: (el.innerText ?? '').trim().slice(0, 40).replace(/\\n+/g, ' '), x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height), display: s.display, visibility: s.visibility, opacity: s.opacity, pointer: s.pointerEvents, zIndex: s.zIndex, clientW: el.clientWidth, scrollW: el.scrollWidth, parent: p ? { cls: String(p.className).slice(0, 60), tag: p.tagName, x: px(pr.x), y: px(pr.y), w: px(pr.width), h: px(pr.height), position: ps.position, transform: ps.transform.slice(0, 48), styleW: p.style.width, styleH: p.style.height, styleT: p.style.transform } : null }; };
const named = [...document.querySelectorAll('.t-popover-content, [class*="popover-content"], [role="dialog"], [role="menu"], [data-popup-open], [data-floating-ui-focusable], .t-menu-root, .t-menu-content')];
const anchored = [...document.querySelectorAll('body *')].filter((el) => getComputedStyle(el).position === 'fixed');
const seen = new Set();
const candidates = [...named, ...anchored].filter((el) => { const k = el.tagName + '|' + String(el.className).slice(0, 40) + '|' + el.getBoundingClientRect().x + '|' + el.getBoundingClientRect().y; if (seen.has(k)) return false; seen.add(k); return true; });
const popups = candidates
    .filter((el) => el.getBoundingClientRect().width >= 80 && el.getBoundingClientRect().height >= 40)
    .map(describe);
  const bodyTail = [...document.body.children].slice(-8).map((el) => ({ tag: el.tagName, cls: String(el.className).slice(0, 60), kids: el.childElementCount, ...box(el) }));
  return { popups, bodyTail };
})()`;

const centerOf = (selector, textMatch) => `(() => {
  const nodes = [...document.querySelectorAll(${JSON.stringify(selector)})];
  const wanted = ${JSON.stringify(textMatch ?? null)};
  const el = wanted ? nodes.find((n) => (n.innerText ?? '').trim() === wanted) : nodes[0];
  if (!el) return null;
  const r = el.getBoundingClientRect();
  return { x: r.x + r.width / 2, y: r.y + r.height / 2, rect: { x: r.x, y: r.y, w: r.width, h: r.height } };
})()`;

async function click(selector, textMatch) {
  const spot = await session.evaluate(centerOf(selector, textMatch));
  if (!spot) return null;
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: spot.x, y: spot.y });
  await delay(140);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: spot.x, y: spot.y, button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: spot.x, y: spot.y, button: 'left', buttons: 0, clickCount: 1 });
  return spot;
}

async function clickByText(label) {
  const present = await wait(`(() => [...document.querySelectorAll('button, a, div, span, p')].some((n) => (n.textContent ?? '').trim().toLowerCase() === ${JSON.stringify(label.toLowerCase())}))()`, 40000);
  if (!present) return null;
  const spot = await session.evaluate(`(() => {
    const nodes = [...document.querySelectorAll('button, a, div, span, p')]
      .filter((n) => (n.textContent ?? '').trim().toLowerCase() === ${JSON.stringify(label.toLowerCase())})
      .sort((a, b) => a.children.length - b.children.length);
    const el = nodes[0];
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2, tag: el.tagName, count: nodes.length };
  })()`);
  if (!spot) return null;
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: spot.x, y: spot.y });
  await delay(140);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: spot.x, y: spot.y, button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: spot.x, y: spot.y, button: 'left', buttons: 0, clickCount: 1 });
  return spot;
}

async function pressEscape() {
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27, key: 'Escape', code: 'Escape' });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27, key: 'Escape', code: 'Escape' });
}

async function pressEnter() {
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13, key: 'Enter', code: 'Enter' });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13, key: 'Enter', code: 'Enter' });
}

const SORT_TRIGGER = process.env.PROBE_SORT_TRIGGER ?? '.record-index-toolbar-actions button, [class*="toolbar"] button';
const LABEL = process.env.PROBE_LABEL ?? 'Sort';
const seeded = TOKEN_FILE !== 'none' && existsSync(TOKEN_FILE) ? JSON.parse(readFileSync(TOKEN_FILE, 'utf8')) : null;
const result = { origin: ORIGIN, route: ROUTE, auth: seeded ? 'seeded-token' : 'reference-continue', capturedAt: new Date().toISOString(), steps: [] };

async function wait(predicateSource, ms, step = 400) {
  const deadline = Date.now() + ms;
  while (Date.now() < deadline) {
    if (await session.evaluate(predicateSource)) return true;
    await delay(step);
  }
  return false;
}

function record(name, extra) {
  result.steps.push({ name, ...extra });
  console.log(name, JSON.stringify(extra.dump?.popups?.map((p) => [p.cls.slice(0, 30), p.x, p.y]) ?? []), extra.spot ? `trigger ${Math.round(extra.spot.x)},${Math.round(extra.spot.y)}` : '');
}

try {
  await session.goto(`${ORIGIN}/welcome`);
  if (seeded) {
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': seeded.origin ?? ORIGIN,
      'nudge.theme': 'light',
    });
    if (seeded.refreshToken) {
      await session.storage({ 'nudge.refreshToken': seeded.refreshToken });
    }
    await session.goto(`${ORIGIN}${ROUTE}`);
    await session.settle(Number(process.env.PROBE_SETTLE ?? 7000));
  } else {
    const creds = existsSync(CREDS) ? JSON.parse(readFileSync(CREDS, 'utf8')) : null;
    if (!creds) throw new Error(`reference sign-in needs a creds handle at ${CREDS}`);
    await wait('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)', 45000);
    const continued = await clickByText('Continue');
    result.continueClicked = continued;
    await wait(`Boolean(document.querySelector('input'))`, 40000);
    const emailBox = await session.evaluate(`(() => {
      const el = [...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '') || /email/i.test(i.type ?? '')) ?? document.querySelector('input');
      if (!el) return null;
      const r = el.getBoundingClientRect();
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    })()`);
    if (emailBox) {
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: emailBox.x, y: emailBox.y });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: emailBox.x, y: emailBox.y, button: 'left', clickCount: 1 });
      await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: emailBox.x, y: emailBox.y, button: 'left', clickCount: 1 });
      await delay(400);
      await session.insertText(creds.email);
      await delay(700);
      const submit = await clickByText('Sign in') ?? await clickByText('Continue');
      result.submitOne = submit;
      await delay(2000);
      if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) {
        result.submitRetry = await clickByText('Sign in') ?? await clickByText('Continue');
        await delay(2000);
      }
      const pwBox = await session.evaluate(`(() => {
        const el = document.querySelector('input[type=password]');
        if (!el) return null;
        const r = el.getBoundingClientRect();
        return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
      })()`);
      result.passwordField = pwBox;
      if (pwBox) {
        await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pwBox.x, y: pwBox.y });
        await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: pwBox.x, y: pwBox.y, button: 'left', clickCount: 1 });
        await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pwBox.x, y: pwBox.y, button: 'left', clickCount: 1 });
        await delay(400);
        await session.insertText(creds.password);
        await delay(700);
        result.submitTwo = await clickByText('Sign in') ?? await clickByText('Continue');
      }
    }
    const left = await wait(`!location.pathname.startsWith('/welcome')`, 60000);
    result.signedIn = left;
    await session.goto(`${ORIGIN}${ROUTE}`);
    const indexed = await wait(`Boolean(document.querySelector('.record-index-toolbar-actions button, [class*="toolbar"] button'))`, 90000);
    result.indexToolbarReady = indexed;
    await session.settle(2500);
  }

  record('baseline', { spot: null, dump: await session.evaluate(DUMP) });
  result.toolbarLabels = await session.evaluate(`[...document.querySelectorAll('button')].filter((b) => b.getBoundingClientRect().width > 0).map((b) => (b.innerText ?? '').trim()).filter(Boolean).slice(0, 40)`);
  result.pathname = await session.evaluate('location.pathname');

  const chipSpot = await click(CHIP);
  await delay(800);
  record('chip-open', { spot: chipSpot, dump: await session.evaluate(DUMP) });

  await pressEscape();
  await delay(600);
  record('chip-closed', { spot: null, dump: await session.evaluate(DUMP) });

  const FORCE_RACE = process.env.PROBE_FORCE_RACE === '1';
  const STYLE_ID = 'pa-race-style';
  if (FORCE_RACE) {
    await session.evaluate(`(() => {
      const s = document.createElement('style');
      s.id = ${JSON.stringify(STYLE_ID)};
      s.textContent = '.t-popover-content.record-sort-popover { width: 335px !important; min-width: 335px !important; }';
      document.head.appendChild(s);
      return true;
    })()`);
  }
  const sortSpot = await click(SORT_TRIGGER, LABEL);
  await delay(900);
  record('sort-open', { spot: sortSpot, dump: await session.evaluate(DUMP) });
  if (FORCE_RACE) {
    await session.evaluate(`(() => { const s = document.getElementById(${JSON.stringify(STYLE_ID)}); if (s) s.remove(); return true; })()`);
    await delay(700);
    record('sort-race-resolved', { spot: null, dump: await session.evaluate(DUMP) });
  }

  await pressEnter();
  await delay(400);
  const afterMenuKey = await session.evaluate(DUMP);
  await pressEscape();
  await delay(400);
  record('sort-closed', { spot: null, dump: await session.evaluate(DUMP) });
  result.afterMenuKey = afterMenuKey;

  const isOpen = (p) => p.w > 0 && p.h > 0 && (p.state === null || p.state === 'open' || p.state === 'mounted');
  const visibleAt = (name) => (result.steps.find((s) => s.name === name)?.dump?.popups ?? []).filter(isOpen);
  const sortPopup = visibleAt('sort-open');
  result.verdict = {
    chipTriggerFound: Boolean(chipSpot),
    sortTriggerFound: Boolean(sortSpot),
    openNodesByStep: Object.fromEntries(result.steps.map((s) => [s.name, (s.dump?.popups ?? []).filter(isOpen).length])),
    sortPopupCount: sortPopup.length,
    sortPopupAtOrigin: sortPopup.some((p) => p.x === 0 && p.y === 0),
    sortPopupRect: sortPopup[0] ? { x: sortPopup[0].x, y: sortPopup[0].y, w: sortPopup[0].w, h: sortPopup[0].h, side: sortPopup[0].side, align: sortPopup[0].align } : null,
    stillOpenAfterEscape: visibleAt('sort-closed').map((p) => ({ cls: p.cls.slice(0, 40), state: p.state, x: p.x, y: p.y })),
  };
  writeFileSync(OUT, JSON.stringify(result, null, 1));
  console.log('wrote', OUT, JSON.stringify(result.verdict));
} finally {
  await session.close();
}
