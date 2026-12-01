import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'port';
const OUT = process.env.CAPTURE_OUT;
const ORIGIN = process.env.CAPTURE_ORIGIN ?? 'http://127.0.0.1:3000';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE ?? '/tmp/nudge-token-mine.json';
const PLURAL = process.env.CAPTURE_OBJECT ?? 'opportunities';
const VIEW_ID = process.env.CAPTURE_VIEW_ID ?? '';
const THEME = process.env.CAPTURE_THEME ?? 'light';
const MAX_LANES = Number(process.env.CAPTURE_LANES ?? 3);

if (!OUT) throw new Error('CAPTURE_OUT is required');
mkdirSync(dirname(OUT), { recursive: true });

const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
const token = seeded.accessToken ?? seeded.token;
if (!token) throw new Error('token file has no accessToken/token');
if (!seeded.workspaceId) throw new Error('token file has no workspaceId');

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
  'nudge.workspaceId': seeded.workspaceId,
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
      metrics: { maxWidth: s.maxWidth, boxSizing: s.boxSizing, borderTopWidth: s.borderTopWidth, borderStyle: s.borderStyle },
      children: [...el.children].slice(0, 8).map((c) => tree(c, depth + 1)).filter(Boolean),
    };
  };
  const cardProps = ['display', 'gap', 'padding', 'background-color', 'border', 'border-radius', 'color', 'cursor', 'box-shadow', 'align-items', 'flex-direction', 'min-height', 'width'];
  const laneProps = ['display', 'flex-direction', 'padding', 'background-color', 'border-left', 'border-right', 'min-width', 'max-width', 'width', 'position', 'overflow'];
  const headerProps = ['display', 'height', 'align-items', 'justify-content', 'padding', 'gap', 'font-size', 'font-weight', 'color', 'background-color'];
  const chipProps = ['box-sizing', 'block-size', 'height', 'padding', 'gap', 'border-radius', 'border-width', 'border-style', 'border-color', 'background-color', 'color', 'font-size', 'font-weight', 'overflow'];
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
        laneChip: (() => {
          const el = lane.querySelector('.record-kanban-header-option');
          return el ? { text: el.textContent.trim(), attr: el.getAttribute('style'), dataTag: el.getAttribute('data-tag'), box: box(el), style: styleOf(el, chipProps) } : null;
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

const cardAppear = await session.evaluate(`(() => new Promise((resolve) => {
  const lane = [...document.querySelectorAll('.record-kanban-column, [data-record-board-column-id]')]
    .find((candidate) => candidate.querySelector('.record-kanban-load-more'));
  if (!lane) { resolve({ error: 'no lane offers load-more, so the appear-on-fetch path is not exercised' }); return; }
  const button = lane.querySelector('.record-kanban-load-more');
  const laneKey = lane.getAttribute('data-kanban-value') ?? lane.getAttribute('data-record-board-column-id');
  const laneAt = () => document.querySelector('.record-kanban-column[data-kanban-value="' + laneKey + '"]') ?? lane;
  const before = lane.querySelectorAll('.record-kanban-card').length;
  button.click();
  const startedAt = performance.now();
  const frames = [];
  const step = () => {
    const card = laneAt().querySelectorAll('.record-kanban-card')[before];
    const elapsed = Math.round(performance.now() - startedAt);
    if (card) {
      const cs = getComputedStyle(card);
      frames.push({ t: elapsed, opacity: cs.opacity, transform: cs.transform, animationName: cs.animationName, animationDuration: cs.animationDuration, transitionDuration: cs.transitionDuration });
    }
    if (elapsed < 1200) { requestAnimationFrame(step); return; }
    const settled = frames.find((frame) => frame.opacity === '1' && frame.transform === 'none');
    resolve({
      cardsBefore: before,
      framesSampled: frames.length,
      firstCardDelayMs: frames.length ? frames[0].t : null,
      settledAfterMs: settled ? settled.t : null,
      opacityRamp: [0, 60, 120, 200, 400].map((target) => {
        const frame = frames.find((candidate) => candidate.t >= target);
        return frame ? { t: frame.t, opacity: frame.opacity, transform: frame.transform } : null;
      }),
      style: frames.length ? { animationName: frames[0].animationName, animationDuration: frames[0].animationDuration, transitionDuration: frames[0].transitionDuration } : null,
    });
  };
  requestAnimationFrame(step);
}))()`);

writeFileSync(OUT, JSON.stringify({ target: TARGET, origin: ORIGIN, ready, capturedAt: new Date().toISOString(), measure, cardAppear }, null, 2));
const png = await session.tab.screenshot();
if (png) writeFileSync(OUT.replace(/\.json$/, '.png'), png);
await session.close();

const summary = measure.lanes.map((lane, i) => `lane${i} value=${lane.value} w=${lane.box?.w} cards=${lane.cardCount} cardH=${lane.cardHeights.join('/')} headerH=${lane.header?.box?.h}`);
console.log(`CAPTURE_OK target=${TARGET} theme=${THEME} lanes=${measure.lanes.length}`);
summary.forEach((line) => console.log('  ' + line));
console.log('  out=' + OUT + (png ? ' ' + OUT.replace(/\.json$/, '.png') : ''));
