import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'port';
const OUT = process.env.CAPTURE_OUT;
const ORIGIN = process.env.CAPTURE_ORIGIN ?? 'http://127.0.0.1:3000';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE ?? '/tmp/nudge-kanban-port-token.json';
const PLURAL = process.env.CAPTURE_OBJECT ?? 'opportunities';
const VIEW_ID = process.env.CAPTURE_VIEW_ID ?? '';
const THEME = process.env.CAPTURE_THEME ?? 'light';
const MAX_LANES = Number(process.env.CAPTURE_LANES ?? 3);

if (!OUT) throw new Error('CAPTURE_OUT is required');
mkdirSync(dirname(OUT), { recursive: true });

const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
const token = seeded.accessToken ?? seeded.token;
if (!token) throw new Error('token file has no accessToken/token');

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 60000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try { if (await predicate()) return true; } catch {}
    await delay(250);
  }
  return false;
};

const session = await openSession({
  port: 9700 + (process.pid % 60),
  width: Number(process.env.CAPTURE_WIDTH ?? 1440),
  height: Number(process.env.CAPTURE_HEIGHT ?? 900),
});

await session.goto(ORIGIN + '/welcome');
await wait(async () => (await session.evaluate('document.readyState')) === 'complete');
await session.storage({
  'nudge.token': token,
  'nudge.workspaceId': seeded.workspaceId ?? 'aa77ebe9-93b9-421f-9b26-90f16b9043af',
  'nudge.serverUrl': ORIGIN,
  'nudge.theme': THEME,
  [`nudge.viewId.${PLURAL}`]: VIEW_ID,
  [`nudge.view.${PLURAL}`]: 'kanban',
});
await session.goto(ORIGIN + `/objects/${PLURAL}`);
const ready = await wait(async () => Boolean(await session.evaluate(
  `Boolean(document.querySelector('.record-kanban .record-kanban-column, [data-record-board-column-id]'))`,
)));

const measure = await session.evaluate(`(() => {
  const px = (n) => Math.round(n * 100) / 100;
  const box = (el) => { if (!el) return null; const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const styleOf = (el, props) => { const s = getComputedStyle(el); const out = {}; for (const p of props) out[p] = s.getPropertyValue(p); return out; };
  const tree = (el, depth) => {
    if (!el || depth > 6) return null;
    const s = getComputedStyle(el);
    const text = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ').trim();
    return {
      tag: el.tagName.toLowerCase(),
      cls: (el.getAttribute('class') ?? '').slice(0, 90),
      text: text.slice(0, 40),
      box: box(el),
      font: { size: s.fontSize, weight: s.fontWeight, color: s.color },
      boxStyle: { bg: s.backgroundColor, border: s.border, radius: s.borderRadius, pad: s.padding, gap: s.gap, display: s.display },
      children: [...el.children].slice(0, 8).map((c) => tree(c, depth + 1)).filter(Boolean),
    };
  };
  const cardProps = ['display', 'gap', 'padding', 'background-color', 'border', 'border-radius', 'color', 'cursor', 'box-shadow', 'align-items', 'flex-direction', 'min-height', 'width'];
  const laneProps = ['display', 'flex-direction', 'padding', 'background-color', 'border-left', 'border-right', 'min-width', 'max-width', 'width', 'position', 'overflow'];
  const headerProps = ['display', 'height', 'align-items', 'justify-content', 'padding', 'gap', 'font-size', 'font-weight', 'color', 'background-color'];
  const board = document.querySelector('.record-kanban') || document.querySelector('[data-record-board-column-id]')?.parentElement?.parentElement || null;
  if (!board) return { error: 'no board node found', url: location.href };
  const lanes = [...board.querySelectorAll(':scope > section, [data-record-board-column-id]')].slice(0, ${MAX_LANES});
  return {
    url: location.href,
    title: document.title,
    theme: document.documentElement.getAttribute('data-theme') ?? document.body.getAttribute('data-theme') ?? null,
    board: { box: box(board), style: styleOf(board, ['display', 'flex-direction', 'min-height', 'overflow-x', 'background-color']) },
    boardTree: tree(board, 0),
    headerRow: (() => {
      const first = lanes[0];
      if (!first) return null;
      const row = first.closest('div')?.parentElement === board ? first.parentElement : null;
      return row ? { box: box(row), style: styleOf(row, ['display', 'height', 'position', 'z-index', 'overflow']) } : null;
    })(),
    lanes: lanes.map((lane) => {
      const header = lane.querySelector('header, .record-kanban-header') || lane.firstElementChild;
      const cards = lane.querySelector('.record-kanban-cards') || null;
      const cardNodes = [...(cards ? cards.querySelectorAll(':scope > a, :scope > div[data-record-id], :scope > *') : [])];
      return {
        value: lane.getAttribute('data-kanban-value') ?? lane.getAttribute('data-record-board-column-id'),
        box: box(lane),
        style: styleOf(lane, laneProps),
        header: header ? { box: box(header), style: styleOf(header, headerProps), tree: tree(header, 0) } : null,
        countBadge: (() => {
          const el = lane.querySelector('.record-kanban-count');
          return el ? { text: el.textContent.trim(), box: box(el), style: styleOf(el, ['font-size', 'font-weight', 'color', 'background-color', 'border', 'border-radius', 'padding']) } : null;
        })(),
        cardsNode: cards ? { box: box(cards), style: styleOf(cards, ['display', 'flex', 'flex-direction', 'gap', 'padding-bottom']) } : null,
        cardCount: cardNodes.length,
        card: cardNodes[0] ? { box: box(cardNodes[0]), style: styleOf(cardNodes[0], cardProps), tree: tree(cardNodes[0], 0) } : null,
        cardHeights: cardNodes.slice(0, 4).map((c) => box(c)?.h ?? null),
        loadMore: (() => {
          const el = lane.querySelector('.record-kanban-load-more');
          return el ? { text: el.textContent.trim(), box: box(el), style: styleOf(el, ['height', 'padding', 'border', 'border-radius', 'font-size', 'display']) } : null;
        })(),
        sentinel: cards ? cards.querySelectorAll(':scope > div').length : 0,
        newButton: cardNodes.filter((n) => /new/i.test(n.textContent ?? '')).length,
      };
    }),
  };
})()`);

if (measure.error) {
  await session.close();
  throw new Error(measure.error + ' at ' + measure.url + ' ready=' + ready);
}

writeFileSync(OUT, JSON.stringify({ target: TARGET, origin: ORIGIN, ready, capturedAt: new Date().toISOString(), measure }, null, 2));
const png = await session.screenshot();
if (png) writeFileSync(OUT.replace(/\.json$/, '.png'), png);
await session.close();

const summary = measure.lanes.map((lane, i) => `lane${i} value=${lane.value} w=${lane.box?.w} cards=${lane.cardCount} cardH=${lane.cardHeights.join('/')} headerH=${lane.header?.box?.h}`);
console.log(`CAPTURE_OK target=${TARGET} theme=${THEME} lanes=${measure.lanes.length}`);
summary.forEach((line) => console.log('  ' + line));
console.log('  out=' + OUT + (png ? ' ' + OUT.replace(/\.json$/, '.png') : ''));
