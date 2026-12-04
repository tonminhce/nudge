import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'reference';
const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';

if (!ORIGIN || !OUT) throw new Error('CAPTURE_ORIGIN and CAPTURE_OUT are required');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 60000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      if (await predicate()) return true;
    } catch {}
    await delay(250);
  }
  return false;
};

const realClick = async (session, expr) => {
  const pt = await session.evaluate(`(() => {
    const el = ${expr};
    if (!el) return null;
    el.scrollIntoView({ block: 'center' });
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) return null;
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
  })()`);
  if (!pt) return false;
  const { x, y } = JSON.parse(pt);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
  return true;
};

const key = async (session, name, keyCode) => {
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: name, code: name, windowsVirtualKeyCode: keyCode });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: name, code: name, windowsVirtualKeyCode: keyCode });
};

const PROBE = `(() => {
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const clsOf = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 4);
  const desc = (el) => el ? {
    tag: el.tagName.toLowerCase(), cls: clsOf(el), ariaLabel: el.getAttribute('aria-label'),
    role: el.getAttribute('role'), tabindex: el.getAttribute('tabindex'),
    placeholder: el.getAttribute('placeholder'), text: (el.textContent ?? '').trim().slice(0, 28),
    rect: box(el), disabled: el.hasAttribute('disabled'),
  } : null;
  const active = document.activeElement;
  const all = [...document.querySelectorAll('[data-dropdown-item], [data-dropdown-option-item], [role="option"], .record-column-add-option')];
  const popovers = [...document.querySelectorAll('[role="dialog"]')].map((el) => ({
    cls: clsOf(el), ariaLabel: el.getAttribute('aria-label'), rect: box(el),
    visible: box(el).w > 0 && box(el).h > 0,
  }));
  const panel = document.querySelector('[data-side-panel]');
  const panelShell = document.querySelector('.record-side-panel-shell, .record-side-panel');
  return JSON.stringify({
    url: location.pathname + location.search + location.hash,
    focus: desc(active),
    focusInPanel: panel ? panel.contains(active) : false,
    options: all.map((el, i) => ({ i, tabindex: el.getAttribute('tabindex'), text: (el.textContent ?? '').trim().slice(0, 22) })),
    itemTabindexTally: {
      zero: all.filter((el) => el.getAttribute('tabindex') === '0').length,
      minus1: all.filter((el) => el.getAttribute('tabindex') === '-1').length,
      none: all.filter((el) => el.getAttribute('tabindex') === null).length,
    },
    tabbableIndexes: all.map((el, i) => el.getAttribute('tabindex') === '0' ? i : -1).filter((i) => i >= 0),
    dialogs: popovers,
    sidePanel: panel ? {
      cls: clsOf(panel), present: true, rect: box(panel),
      style: (() => { const s = getComputedStyle(panel); return { position: s.position, inset: s.inset, zIndex: s.zIndex, width: s.width, height: s.height }; })(),
      dataState: panel.getAttribute('data-state'),
      shellCls: panelShell ? clsOf(panelShell) : [],
      ariaModal: panel.getAttribute('aria-modal'),
      inert: panel.hasAttribute('inert'),
    } : { present: false },
    closeControls: [...document.querySelectorAll('[aria-label]')]
      .filter((el) => /close side panel/i.test(el.getAttribute('aria-label') ?? '') && box(el).w > 0)
      .map((el) => ({ tag: el.tagName.toLowerCase(), rect: box(el), cls: clsOf(el) })),
    listRowsVisible: [...document.querySelectorAll('.record-table-row, .table-row, tr, [role="row"]')]
      .filter((el) => { const r = el.getBoundingClientRect(); return r.height > 20 && r.height < 80; }).length,
  });
})()`;

const ADD_COLUMN_TRIGGER = `([...document.querySelectorAll('[aria-label], button, [role="button"]')]
  .find((el) => (/add column/i.test(el.getAttribute('aria-label') ?? '') || /^add column$/i.test((el.textContent ?? '').trim()))
    && el.getBoundingClientRect().width > 0))`;

const ROW = `(() => { const row = [...document.querySelectorAll('.record-table-row, .table-row, tr, [role="row"], [data-record-id], [data-selectable-id]')].find((el) => { const r = el.getBoundingClientRect(); return r.height > 20 && r.height < 80; }); if (!row) return null; const link = row.querySelector('a'); return link ?? row; })()`;

const CLOSE_BUTTON = `([...document.querySelectorAll('[aria-label]')].find((el) => /close side panel/i.test(el.getAttribute('aria-label') ?? '') && el.getBoundingClientRect().width > 0))`;

const session = await openSession({
  port: 9640 + (process.pid % 60),
  width: Number(process.env.CAPTURE_WIDTH ?? 1440),
  height: Number(process.env.CAPTURE_HEIGHT ?? 900),
});

try {
  if (TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 60000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': ORIGIN,
      'nudge.theme': 'light',
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
    const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 30000);
    await delay(4000);
    await realClick(session, `([...document.querySelectorAll('button,a,div,span,p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`);
    await delay(2500);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 40000);
    await realClick(session, `([...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'))`);
    await session.insertText(creds.email);
    await delay(700);
    const submit = `([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
    await realClick(session, submit);
    await delay(2000);
    if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) {
      await realClick(session, submit);
      await delay(2000);
    }
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 40000);
    await realClick(session, `document.querySelector('input[type=password]')`);
    await session.insertText(creds.password);
    await delay(700);
    await realClick(session, submit);
    await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 60000);
    await delay(3000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  await wait(async () => await session.evaluate('Boolean(document.querySelector("button"))'), 90000);
  await wait(
    async () => await session.evaluate(`Boolean([...document.querySelectorAll(".record-table-row, .table-row, tr, [role=\\"row\\"]")].find((el) => { const r = el.getBoundingClientRect(); return r.height > 20 && r.height < 80; }))`),
    90000,
  );
  await session.settle(4000);

  const trail = {};
  trail.idle = JSON.parse(await session.evaluate(PROBE));

  trail.addTrigger = await realClick(session, ADD_COLUMN_TRIGGER);
  await delay(1200);
  trail.open = JSON.parse(await session.evaluate(PROBE));

  await key(session, 'ArrowUp', 38);
  await delay(450);
  trail.upFromSearch = JSON.parse(await session.evaluate(PROBE));
  await key(session, 'Escape', 27);
  await delay(600);
  await realClick(session, ADD_COLUMN_TRIGGER);
  await delay(1100);
  trail.reopen = JSON.parse(await session.evaluate(PROBE));

  for (const [name, n] of [['down1', 1], ['down2', 2], ['down3', 3]]) {
    await key(session, 'ArrowDown', 40);
    await delay(350);
    trail[name] = JSON.parse(await session.evaluate(PROBE));
    if (n < 3) continue;
  }
  await key(session, 'ArrowUp', 38);
  await delay(350);
  trail.up1 = JSON.parse(await session.evaluate(PROBE));

  const walk = async (name, code, steps) => {
    const trailSteps = [];
    for (let i = 0; i < steps; i += 1) {
      await key(session, name, code);
      await delay(420);
      const s = JSON.parse(await session.evaluate(PROBE));
      trailSteps.push({ press: i + 1, tabbable: s.tabbableIndexes, focus: s.focus ? s.focus.text : null });
    }
    return trailSteps;
  };

  trail.walkDown = await walk('ArrowDown', 40, 20);
  trail.walkUp = await walk('ArrowUp', 38, 20);
  trail.atEnd = JSON.parse(await session.evaluate(PROBE));
  await key(session, 'ArrowDown', 40);
  await delay(450);
  trail.downBoundary = JSON.parse(await session.evaluate(PROBE));
  await key(session, 'ArrowDown', 40);
  await delay(450);
  trail.downBoundary2 = JSON.parse(await session.evaluate(PROBE));

  const footer = JSON.parse(await session.evaluate(`(() => {
    const el = [...document.querySelectorAll('[tabindex]')].find((e) => /^customize fields$/i.test((e.textContent ?? '').trim()));
    if (!el) return 'null';
    const r = el.getBoundingClientRect();
    const chain = [];
    let cur = el;
    for (let i = 0; i < 4 && cur; i += 1) {
      chain.push({ tag: cur.tagName.toLowerCase(), cls: (cur.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 3), tabindex: cur.getAttribute('tabindex'), role: cur.getAttribute('role'), aria: cur.getAttribute('aria-label') });
      cur = cur.parentElement;
    }
    return JSON.stringify({ outer: el.outerHTML.slice(0, 260), rect: { x: r.x, y: r.y, w: r.width, h: r.height }, chain });
  })()`));

  const triggerProbe = JSON.parse(await session.evaluate(`(() => {
    const el = [...document.querySelectorAll('[aria-label], button, [role="button"]')].find((e) => /add column/i.test(e.getAttribute('aria-label') ?? '') && e.getBoundingClientRect().width > 0);
    if (!el) return 'null';
    const chain = [];
    let cur = el;
    for (let i = 0; i < 3 && cur; i += 1) {
      chain.push({ tag: cur.tagName.toLowerCase(), cls: (cur.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 3), tabindex: cur.getAttribute('tabindex'), role: cur.getAttribute('role'), aria: cur.getAttribute('aria-label') });
      cur = cur.parentElement;
    }
    return JSON.stringify({ outer: el.outerHTML.slice(0, 260), chain });
  })()`));

  await key(session, 'Escape', 27);
  await delay(700);
  trail.afterEscape = JSON.parse(await session.evaluate(PROBE));

  trail.rowClicked = await realClick(session, ROW);
  await delay(1800);
  trail.panelOpen = JSON.parse(await session.evaluate(PROBE));

  await key(session, 'Escape', 27);
  await delay(1400);
  trail.panelEscape = JSON.parse(await session.evaluate(PROBE));

  trail.rowClickedAgain = await realClick(session, ROW);
  await delay(1600);
  trail.panelOpenAgain = JSON.parse(await session.evaluate(PROBE));
  trail.closeClicked = await realClick(session, CLOSE_BUTTON);
  await delay(1400);
  trail.panelClosedByButton = JSON.parse(await session.evaluate(PROBE));

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    footerItem: footer,
    addColumnTrigger: triggerProbe,
    ...trail,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  const line = (stage) => {
    const s = result[stage];
    if (!s) return `${stage.padEnd(20)} MISSING`;
    return `${stage.padEnd(20)} url=${s.url} focus=${s.focus ? `${s.focus.tag} "${s.focus.text || s.focus.ariaLabel || s.focus.placeholder || ''}" tabindex=${s.focus.tabindex}` : 'null'}`
      + ` tally=${JSON.stringify(s.itemTabindexTally)} tabbable=${JSON.stringify(s.tabbableIndexes)}`
      + ` panel=${s.sidePanel.present ? `${s.sidePanel.dataState} w=${s.sidePanel.rect.w}` : 'absent'}`
      + ` dialogs=${s.dialogs.length} rows=${s.listRowsVisible}`;
  };
  for (const stage of ['idle', 'open', 'upFromSearch', 'reopen', 'down1', 'down2', 'down3', 'up1', 'atEnd', 'downBoundary', 'downBoundary2', 'afterEscape', 'panelOpen', 'panelEscape', 'panelOpenAgain', 'panelClosedByButton']) {
    console.log(line(stage));
  }
  console.log('walkDown       :', JSON.stringify(result.walkDown));
  console.log('walkUp         :', JSON.stringify(result.walkUp));
  console.log('footer item    :', JSON.stringify(result.footerItem));
  console.log('add col trigger:', JSON.stringify(result.addColumnTrigger));
  console.log('clicks:', JSON.stringify({ addTrigger: result.addTrigger, rowClicked: result.rowClicked, rowClickedAgain: result.rowClickedAgain, closeClicked: result.closeClicked }));
} finally {
  await session.close();
}
