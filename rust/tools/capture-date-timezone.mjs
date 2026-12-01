import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'reference';
const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const THEME = process.env.CAPTURE_THEME ?? 'light';
const TZ = process.env.CAPTURE_TZ ?? '';
const ROW = process.env.CAPTURE_ROW ?? 'Bob Diaz';
const COLUMNS = (process.env.CAPTURE_COLUMNS ?? 'Creation date').split(',');
const WAIT_MS = Number(process.env.CAPTURE_SETTLE_MS ?? 12000);

if (!ORIGIN || !OUT) throw new Error('CAPTURE_ORIGIN and CAPTURE_OUT are required');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 90000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try { if (await predicate()) return true; } catch {}
    await delay(400);
  }
  return false;
};

const session = await openSession({
  port: 9700 + (process.pid % 50),
  width: Number(process.env.CAPTURE_WIDTH ?? 1440),
  height: Number(process.env.CAPTURE_HEIGHT ?? 900),
});

const realClick = async (expr) => {
  const point = await session.evaluate(`(() => {
    const el = ${expr};
    if (!el) return null;
    el.scrollIntoView({ block: 'center' });
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) return null;
    return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
  })()`);
  if (!point) return false;
  const { x, y } = JSON.parse(point);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 0 });
  return true;
};

const READ = `(() => {
  const own = (el) => [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join('').replace(/\\s+/g, ' ').trim();
  const ROW = ${JSON.stringify(ROW)};
  const LABELS = ${JSON.stringify(COLUMNS)};
  const px = (n) => Math.round(n * 100) / 100;
  const box = (r) => ({ x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) });
  const leaves = (match) => [...document.querySelectorAll('body *')]
    .filter((el) => match(own(el)))
    .map((el) => ({ el, text: own(el), r: el.getBoundingClientRect() }))
    .filter((c) => c.r.width > 0 && c.r.height > 0);
  const anchor = leaves((t) => t === ROW).sort((a, b) => a.r.width * a.r.height - b.r.width * b.r.height)[0] ?? null;
  const headerFor = (label) => leaves((t) => t.toLowerCase() === label.toLowerCase()).sort((a, b) => a.r.x - b.r.x)[0] ?? null;
  const headers = leaves((t) => t && t.length < 40)
    .filter((c) => !anchor || c.r.bottom <= anchor.r.top + 2)
    .sort((a, b) => a.r.x - b.r.x)
    .map((c) => c.text);
  const rowBand = anchor ? [...document.querySelectorAll('body *')]
    .map((el) => ({ text: own(el), r: el.getBoundingClientRect(), el }))
    .filter((c) => c.text && c.r.width > 0 && c.r.width < 400 && (c.r.y + c.r.height / 2) >= anchor.r.top - 6 && (c.r.y + c.r.height / 2) <= anchor.r.bottom + 6) : [];
  const rowCells = rowBand
    .sort((a, b) => a.r.x - b.r.x)
    .map((c) => ({ text: c.text, rect: box(c.r), cls: String(c.el.getAttribute('class') ?? '').slice(0, 40) }));
  const columns = {};
  for (const label of LABELS) {
    const header = headerFor(label);
    const cell = header
      ? rowBand
          .filter((c) => c.el !== anchor.el && c.r.x >= header.r.x - 24 && c.r.x <= header.r.x + header.r.width + 24)
          .sort((a, b) => a.r.width - b.r.width)[0] ?? null
      : null;
    columns[label] = {
      header: header ? box(header.r) : null,
      cell: cell ? { text: cell.text, rect: box(cell.r), tag: cell.el.tagName.toLowerCase(), cls: String(cell.el.getAttribute('class') ?? '').slice(0, 60) } : null,
    };
  }
  const chain = [];
  for (let node = anchor ? anchor.el : null; node && chain.length < 6; node = node.parentElement) {
    chain.push(node.tagName.toLowerCase() + (node.getAttribute('class') ? '.' + String(node.getAttribute('class')).split(/\\s+/).filter(Boolean).slice(0, 2).join('.') : ''));
  }
  const offsetOf = (zone) => {
    try {
      const parts = new Intl.DateTimeFormat('en-US', {
        timeZone: zone,
        timeZoneName: 'longOffset',
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
        hourCycle: 'h23',
      }).formatToParts(new Date('2026-11-28T16:44:12.635Z'));
      const raw = (parts.find((p) => p.type === 'timeZoneName') ?? {}).value ?? '';
      const wall = parts.filter((p) => p.type !== 'timeZoneName' && p.type !== 'literal').map((p) => p.value).join('');
      return { label: raw, wall };
    } catch (error) {
      return 'ERR ' + error.message;
    }
  };
  const instant = Date.parse('2026-11-28T16:44:12.635Z');
  return JSON.stringify({
    url: location.href,
    headers,
    rowFound: Boolean(anchor),
    anchorChain: chain,
    rowCells,
    columns,
    bodyText: (document.body.innerText ?? '').replace(/\\n+/g, '\\n').slice(0, 900),
    clock: {
      resolvedZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
      browserOffset: -new Date(instant).getTimezoneOffset(),
      hoChiMinh: offsetOf('Asia/Ho_Chi_Minh'),
      tokyo: offsetOf('Asia/Tokyo'),
      newYork: offsetOf('America/New_York'),
      utc: offsetOf('UTC'),
    },
  });
})()`;

try {
  if (TZ) await session.cdp('Emulation.setTimezoneOverride', { timezoneId: TZ });

  if (TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 90000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': ORIGIN,
      'nudge.theme': THEME,
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
    const creds = JSON.parse(readFileSync(CREDS, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 40000);
    await delay(4000);
    const continueExpr = `([...document.querySelectorAll('button,a,div,span,p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await session.evaluate(`Boolean(${continueExpr})`)) {
      await realClick(continueExpr);
      await delay(2500);
    }
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 40000);
    await realClick(`([...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'))`);
    await session.insertText(creds.email);
    await delay(700);
    const submit = `([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
    await realClick(submit);
    await delay(2000);
    if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) {
      await realClick(submit);
      await delay(2000);
    }
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 40000);
    await realClick(`document.querySelector('input[type=password]')`);
    await session.insertText(creds.password);
    await delay(700);
    await realClick(submit);
    await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 90000);
    await delay(3000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  const loaded = await wait(async () => {
    const grid = JSON.parse(await session.evaluate(READ));
    return Object.values(grid.columns).some((c) => c.cell);
  }, WAIT_MS + 60000);
  await session.settle(WAIT_MS);
  const grid = JSON.parse(await session.evaluate(READ));

  const result = {
    target: TARGET,
    origin: ORIGIN,
    route: ROUTE,
    timezoneOverride: TZ || null,
    loaded,
    capturedAt: new Date().toISOString(),
    row: ROW,
    columns: grid.columns,
    headers: grid.headers,
    anchorChain: grid.anchorChain,
    rowCells: grid.rowCells,
    clock: grid.clock,
    bodyText: grid.bodyText,
    url: grid.url,
  };

  writeFileSync(OUT, JSON.stringify(result, null, 2) + '\n');
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${TARGET} tz=${TZ || 'browser-default'} loaded=${loaded} url=${grid.url}`);
  console.log(`  clock=${JSON.stringify(grid.clock)}`);
  console.log(`  anchor=${ROW} chain=${JSON.stringify(grid.anchorChain)}`);
  console.log(`  headers=${JSON.stringify(grid.headers)}`);
  for (const [column, value] of Object.entries(grid.columns)) {
    console.log(`  ${column} -> ${JSON.stringify(value.cell?.text ?? null)} rect=${JSON.stringify(value.cell?.rect ?? null)}`);
  }
  console.log(`  body=${JSON.stringify(grid.bodyText.slice(0, 300))}`);
} finally {
  await session.close();
}
