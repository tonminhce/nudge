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

const PROBE = `(() => {
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const clsOf = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean).slice(0, 4);
  const ring = (el) => {
    if (!el) return null;
    const s = getComputedStyle(el);
    return { outline: s.outline, outlineWidth: s.outlineWidth, outlineStyle: s.outlineStyle, outlineColor: s.outlineColor, outlineOffset: s.outlineOffset, boxShadow: s.boxShadow.slice(0, 60) };
  };
  const active = document.activeElement;
  const overlays = [...document.querySelectorAll('[role="dialog"], [role="listbox"], [role="menu"], [data-side-panel], [data-floating-ui-viewport]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0; })
    .map((el) => ({ tag: el.tagName.toLowerCase(), role: el.getAttribute('role'), cls: clsOf(el), text: (el.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 40), rect: box(el) }));
  const rows = [...document.querySelectorAll('.record-table-row, .table-row, tr, [role="row"], [data-record-id], [data-selectable-id]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.height > 20 && r.height < 80; });
  return JSON.stringify({
    url: location.pathname + location.search,
    active: active ? { tag: active.tagName.toLowerCase(), cls: clsOf(active), ariaLabel: active.getAttribute('aria-label'), text: (active.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 30), rect: box(active), ring: ring(active) } : null,
    overlays,
    rowCount: rows.length,
    selectedLabel: (document.body.textContent ?? '').includes('selected') ? (document.body.textContent.match(/\\d+ selected/) || [''])[0] : '',
  });
})()`;

const press = async (session, key, code, keyCode, modifiers = 0) => {
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers });
  await delay(700);
};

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
    async () => await session.evaluate(`Boolean([...document.querySelectorAll(".record-table-row, .table-row, tr, [role=\\"row\\"], [data-selectable-id]")].find((el) => { const r = el.getBoundingClientRect(); return r.height > 20 && r.height < 80; }))`),
    90000,
  );
  await session.settle(4000);

  const steps = [];
  const record = async (name) => {
    steps.push({ name, state: JSON.parse(await session.evaluate(PROBE)) });
    console.log(name.padEnd(18), JSON.stringify(steps[steps.length - 1].state.active?.cls), 'overlays=', steps[steps.length - 1].state.overlays.length, 'url=', steps[steps.length - 1].state.url);
  };

  await record('initial');

  await press(session, 'k', 'KeyK', 75, 4);
  await record('mod+k');
  await press(session, 'Escape', 'Escape', 27);
  await record('after-escape');

  await press(session, 'f', 'KeyF', 70, 0);
  await record('press-f');
  await press(session, 'Escape', 'Escape', 27);

  await press(session, 'ArrowDown', 'ArrowDown', 40);
  await record('arrow-down');
  await press(session, 'Enter', 'Enter', 13);
  await record('enter');
  await press(session, 'Escape', 'Escape', 27);
  await record('after-enter-escape');

  await press(session, '?', 'Slash', 191, 8);
  await record('shift-slash');
  await press(session, 'Escape', 'Escape', 27);
  await record('after-shortcut-dialog-escape');

  const focusTrail = [];
  for (let index = 0; index < 4; index += 1) {
    await press(session, 'Tab', 'Tab', 9);
    const state = JSON.parse(await session.evaluate(PROBE));
    focusTrail.push(state.active);
  }
  steps.push({ name: 'tab-trail', state: focusTrail });

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    steps,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${TARGET} wrote ${OUT}`);
  console.log('tab trail:', JSON.stringify(focusTrail.map((entry) => entry && `${entry.tag}.${(entry.cls || []).join('.')}`)));
} finally {
  await session.close();
}
