import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const MODE = process.env.PARITY_MODE ?? 'reference';
const LEG = process.env.PARITY_LEG ?? 'popover';
const theme = process.env.PARITY_THEME ?? 'light';
const credsPath =
  MODE === 'reference'
    ? process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json'
    : process.env.NUDGE_PORT_CREDS ?? '/tmp/record-drag-port-creds.json';
const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
const origin = creds.origin;
const route = process.env.PARITY_ROUTE ?? '/objects/people';
const OUT = new URL('.', import.meta.url).pathname;
const stem = `${MODE}-2026-12-03-${LEG}-${theme}`;

const SNAP = `
  const px = (n) => Math.round(Number(n) * 100) / 100;
  const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
  const KEYS = ['display','position','top','left','inset','transform','zIndex','width','height','minWidth','maxWidth','padding','margin','gap','flexDirection','overflow','borderRadius','cornerShape','borderBottom','borderRight','backgroundColor','color','fontFamily','fontSize','fontWeight','opacity','boxShadow','backdropFilter','outline','cursor','transitionProperty','transitionDuration','transitionTimingFunction','userSelect','willChange','pointerEvents','visibility','whiteSpace','textOverflow','filter','touchAction','listStyle','flex','alignItems','justifyContent'];
  const style = (el) => { const s = getComputedStyle(el); const o = {}; for (const k of KEYS) o[k] = s[k]; return o; };
  const pseudo = (el) => { const out = {}; for (const side of ['::before','::after']) { const s = getComputedStyle(el, side); if (!s.content || s.content === 'none') continue; out[side] = { content: s.content, width: s.width, height: s.height, background: s.backgroundColor, position: s.position, left: s.left, opacity: s.opacity, transform: s.transform, borderRadius: s.borderRadius, transitionDuration: s.transitionDuration, transitionTimingFunction: s.transitionTimingFunction }; } return Object.keys(out).length ? out : null; };
  const attrs = (el) => { const o = {}; for (const a of el.attributes) { if (a.name === 'style') continue; o[a.name] = a.value.slice(0, 70); } return o; };
  const cls = (el) => (el.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean);
  const node = (el, depth) => { if (!el) return null; const out = { tag: el.tagName.toLowerCase(), cls: cls(el).slice(0, 5), attrs: attrs(el), rect: box(el), style: style(el), pseudo: pseudo(el), text: el.children.length === 0 ? (el.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 48) : undefined }; if (depth > 0) out.children = [...el.children].slice(0, 18).map((c) => node(c, depth - 1)); return out; };
`;

const popoverTreeProbe = `(() => {${SNAP}
  const positioners = [...document.querySelectorAll('[data-floating-ui-viewport], [data-floating-ui-strategy], .t-popover-positioner')]
    .filter((el) => el.getBoundingClientRect().width > 0)
    .map((el) => node(el, 9));
  const dialogs = [...document.querySelectorAll('[role="dialog"], [role="listbox"], [role="menu"]')]
    .filter((el) => el.getBoundingClientRect().width > 0 && el.getBoundingClientRect().height > 40)
    .map((el) => node(el, 9));
  const active = document.activeElement;
  return { positioners, dialogs, focus: active ? { tag: active.tagName.toLowerCase(), cls: cls(active), attrs: attrs(active), rect: box(active) } : null };
})()`;

const toolbarProbe = `(() => {${SNAP}
  const buttons = [...document.querySelectorAll('button, [role="button"]')]
    .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.top < 120; })
    .map((el) => ({ ...node(el, 2), text: (el.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 30) }));
  return buttons;
})()`;

const ROWS = `const rows = [...document.querySelectorAll('.table-row, tr, [role="row"]')]
    .filter((el) => el.getBoundingClientRect().height > 20 && el.getBoundingClientRect().height < 60);`;

const rowTreeProbe = `(() => {${SNAP}
  ${ROWS}
  const head = document.querySelector('.table-head, thead, [data-testid="table-head"], [role="row"]');
  const first = rows[0];
  const cellsOf = (row) => row ? [...row.children].map((cell) => ({ tag: cell.tagName.toLowerCase(), cls: cls(cell), rect: box(cell), cursor: getComputedStyle(cell).cursor, attrs: attrs(cell) })) : null;
  const grid = getComputedStyle(document.querySelector('[style*="grid-template"], .table-row, table') ?? document.body);
  return {
    rowCount: rows.length,
    order: rows.slice(0, 12).map((row) => (row.getAttribute('data-selectable-id') ?? row.getAttribute('data-record-id') ?? row.textContent ?? '').trim().slice(0, 18)),
    head: head ? node(head, 6) : null,
    firstRow: first ? node(first, 6) : null,
    firstRowCells: cellsOf(first),
    rowsStyle: first ? style(first) : null,
    dropTargets: [...document.querySelectorAll('[data-orientation]')].map((el) => ({ cls: cls(el), attrs: attrs(el), rect: box(el), pseudo: pseudo(el), style: style(el) })).slice(0, 14),
    overlays: [...document.querySelectorAll('[class*="overlay"], [data-dnd-dragging]')].filter((el) => el.getBoundingClientRect().width > 0).map((el) => node(el, 3)).slice(0, 8),
    gridTemplateColumns: grid.gridTemplateColumns,
    dragCells: [...document.querySelectorAll('[class*="drag"], [data-dnd-sortable-handle], [draggable]')].map((el) => node(el, 3)).slice(0, 20),
  };
})()`;

const resizeProbe = `(() => {${SNAP}
  const handles = [...document.querySelectorAll('th *, [role=columnheader] *')].filter((el) => {
    const s = getComputedStyle(el);
    return /col-resize|ew-resize|resize/.test(s.cursor);
  }).map((el) => node(el, 3));
  const headCells = [...document.querySelectorAll('th, [role=columnheader]')].map((el) => ({ ...node(el, 1) }));
  const styleAttrs = [...document.querySelectorAll('[style]')].filter((el) => /grid-template-columns|--record-columns/.test(el.getAttribute('style') ?? '')).map((el) => ({ tag: el.tagName.toLowerCase(), cls: cls(el), style: el.getAttribute('style').slice(0, 300) }));
  return { handles, headCells, styleAttrs };
})()`;

const liveRegionProbe = `(() => {${SNAP}
  return {
    regions: [...document.querySelectorAll('[aria-live], [role="status"], [id^="dnd-kit-description"]')].map((el) => ({ id: el.id, tag: el.tagName.toLowerCase(), role: el.getAttribute('role'), live: el.getAttribute('aria-live'), text: (el.textContent ?? '').trim().slice(0, 200), rect: box(el) })),
    grabbing: [...document.querySelectorAll('[data-dnd-dragging], [aria-grabbed="true"], [aria-pressed="true"]')].map((el) => node(el, 2)),
  };
})()`;

const mutations = [];
let tracking = false;
const session = await openSession({ port: 9381, width: 1440, height: 900 });
session.onMessage((message) => {
  if (!tracking || message.method !== 'Network.requestWillBeSent') return;
  const request = message.params.request;
  if (!/graphql|metadata|rest/i.test(request.url ?? '')) return;
  if (!/mutation/i.test(request.postData ?? '')) return;
  mutations.push({ url: (request.url ?? '').replace(/^http:\/\/[^/]+/, ''), body: (request.postData ?? '').slice(0, 400) });
});

const shot = async (name) => writeFileSync(`${OUT}${name}`, await session.tab.screenshot());
const press = (x, y) => session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
const move = (x, y, button = 'left', buttons = 1) => session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button, buttons });
const release = (x, y) => session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });
const key = async (value) => {
  const map = {
    Escape: { key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 },
    Space: { key: ' ', code: 'Space', windowsVirtualKeyCode: 32, nativeVirtualKeyCode: 32, text: ' ' },
    ArrowDown: { key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40, nativeVirtualKeyCode: 40 },
    ArrowRight: { key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39, nativeVirtualKeyCode: 39 },
  };
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', ...map[value] });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', ...map[value] });
};

const out = { mode: MODE, leg: LEG, theme, origin, route, capturedAt: new Date().toISOString(), steps: [] };

await session.goto(`${origin}/welcome`);
await session.wait('document.readyState === "complete"', 40000);
if (MODE === 'nudge') {
  const seeded = JSON.parse(readFileSync(process.env.NUDGE_TOKEN_FILE ?? '/tmp/record-drag-port-token.json', 'utf8'));
  await session.storage({
    'nudge.token': seeded.token,
    'nudge.workspaceId': seeded.workspaceId,
    'nudge.serverUrl': origin,
    'nudge.theme': theme,
  });
} else {
  await session.storage({
    theme: JSON.stringify({ lightOrDarkMode: theme.toUpperCase(), primaryMode: theme.toUpperCase() }),
    colorScheme: theme.toUpperCase(),
  }).catch(() => {});
}
await session.goto(`${origin}${route}`);
await session.settle(MODE === 'nudge' ? 8000 : 6000);
const signedIn = await session.wait('Boolean(document.querySelector("tr, [role=row], .record-table-row"))', 20000);
if (!signedIn) {
  out.steps.push({ action: 'form-login' });
  await session.goto(`${origin}/welcome`);
  await session.wait('Boolean(document.querySelector("input"))', 40000);
  await session.focus('input[autocomplete="email"], input[type="email"], input');
  await session.insertText(creds.email);
  await session.settle(500);
  await session.clickText('continue|sign in|log in|next');
  if (await session.wait('Boolean(document.querySelector("input[type=password]"))', 25000)) {
    await session.focus('input[type=password]');
    await session.insertText(creds.password);
    await session.settle(500);
    await session.clickText('sign in|log in|continue');
  }
  await session.wait('Boolean(location.pathname && !location.pathname.startsWith("/welcome"))', 60000);
  await session.goto(`${origin}${route}`);
  await session.settle(8000);
  await session.wait('Boolean(document.querySelector("tr, [role=row], .record-table-row"))', 60000);
}
await session.settle(4000);
out.viewport = await session.evaluate('JSON.stringify({ w: innerWidth, h: innerHeight, dpr: devicePixelRatio })');
await shot(`${stem}-00-idle.png`);

if (LEG === 'popover') {
  out.toolbar = await session.evaluate(toolbarProbe);
  const trigger = out.toolbar.find((b) => /^filter$/i.test(b.text ?? ''));
  if (!trigger) throw new Error('FILTER_TRIGGER_MISSING ' + JSON.stringify(out.toolbar.map((b) => b.text)));
  out.trigger = trigger;
  const x = trigger.rect.x + trigger.rect.w / 2;
  const y = trigger.rect.y + trigger.rect.h / 2;
  await move(x, y, 'none', 0);
  await session.settle(400);
  out.steps.push({ action: 'hover-trigger', toolbar: await session.evaluate(toolbarProbe) });
  await shot(`${stem}-01-trigger-hover.png`);
  tracking = true;
  await press(x, y);
  await release(x, y);
  await session.wait('Boolean([...document.querySelectorAll("[role=listbox],[role=dialog]")].some((el) => el.getBoundingClientRect().height > 40))', 25000);
  await session.settle(120);
  out.steps.push({ action: 'click-open-during', tree: await session.evaluate(popoverTreeProbe) });
  await session.settle(900);
  out.steps.push({ action: 'click-open-settled', tree: await session.evaluate(popoverTreeProbe) });
  await shot(`${stem}-02-open.png`);
  await key('Escape');
  await session.settle(700);
  out.steps.push({ action: 'after-escape', tree: await session.evaluate(popoverTreeProbe), focus: await session.evaluate('document.activeElement.tagName') });
  await shot(`${stem}-03-after-escape.png`);
}

if (LEG === 'rowdrag') {
  out.rowsBefore = await session.evaluate(rowTreeProbe);
  const handle = await session.evaluate(`(() => {${SNAP}
    const rows = [...document.querySelectorAll('.table-row, tr, [role="row"]')]
      .filter((el) => el.getBoundingClientRect().height > 20 && el.getBoundingClientRect().height < 60);
    for (const row of rows.slice(0, 4)) {
      for (const cell of row.children) {
        const cand = [...cell.querySelectorAll('*')].find((el) => getComputedStyle(el).cursor === 'grab')
          ?? (getComputedStyle(cell).cursor === 'grab' ? cell : null);
        if (!cand) continue;
        const r = cand.getBoundingClientRect();
        if (r.width === 0) continue;
        return JSON.stringify({
          rowY: Math.round(row.getBoundingClientRect().y),
          rowH: Math.round(row.getBoundingClientRect().height),
          x: Math.round(r.x + r.width / 2),
          y: Math.round(r.y + r.height / 2),
          w: Math.round(r.width),
          h: Math.round(r.height),
          tag: cand.tagName.toLowerCase(),
          cls: cls(cand),
          cellCls: cls(cell),
          cellCursor: getComputedStyle(cell).cursor,
          cellRect: box(cell),
          icon: [...cand.querySelectorAll('*')].map((el) => ({ tag: el.tagName.toLowerCase(), cls: cls(el), opacity: getComputedStyle(el).opacity, rect: box(el) })),
        });
      }
    }
    return null;
  })()`);
  if (!handle) {
    out.diagnostic = await session.evaluate(`(() => {${SNAP}
      const rows = [...document.querySelectorAll('.table-row, tr, [role="row"]')].slice(0, 3).map((el) => node(el, 4));
      const grabs = [...document.querySelectorAll('*')].filter((el) => getComputedStyle(el).cursor === 'grab').slice(0, 6).map((el) => ({ tag: el.tagName.toLowerCase(), cls: cls(el), rect: box(el) }));
      const counts = {
        tableRow: document.querySelectorAll('.table-row').length,
        tr: document.querySelectorAll('tr').length,
        roleRow: document.querySelectorAll('[role="row"]').length,
        cell: document.querySelectorAll('.table-cell').length,
        input: document.querySelectorAll('input').length,
      };
      return { path: location.pathname, counts, rows, grabs, body: (document.body.textContent ?? '').replace(/\\s+/g, ' ').slice(0, 260) };
    })()`);
    writeFileSync(`${OUT}${stem}.json`, JSON.stringify(out, null, 1));
    await shot(`${stem}-diag.png`);
    throw new Error('ROW_HANDLE_MISSING');
  }

  out.handle = JSON.parse(handle);
  const from = { x: out.handle.x, y: out.handle.y };
  const to = { x: out.handle.x, y: out.handle.y + 66 };
  await move(from.x, from.y, 'none', 0);
  await session.settle(500);
  out.steps.push({ action: 'hover-row', rows: await session.evaluate(rowTreeProbe) });
  await shot(`${stem}-01-row-hover.png`);
  tracking = true;
  await press(from.x, from.y);
  for (let step = 1; step <= 10; step += 1) {
    await move(from.x, from.y + Math.round((6 * step) / 10));
    await session.settle(60);
  }
  out.steps.push({ action: 'drag-6px', rows: await session.evaluate(rowTreeProbe), live: await session.evaluate(liveRegionProbe) });
  await shot(`${stem}-02-drag-near.png`);
  for (let step = 1; step <= 10; step += 1) {
    await move(from.x, from.y + 6 + Math.round((to.y - from.y - 6) * step / 10));
    await session.settle(60);
  }
  await session.settle(500);
  out.steps.push({ action: 'drag-over-row2', rows: await session.evaluate(rowTreeProbe), live: await session.evaluate(liveRegionProbe) });
  await shot(`${stem}-03-drag-over.png`);
  await key('Escape');
  await session.settle(800);
  await move(from.x, from.y, 'none', 0);
  out.steps.push({ action: 'escape-cancel', rows: await session.evaluate(rowTreeProbe), live: await session.evaluate(liveRegionProbe) });
  await shot(`${stem}-04-after-escape.png`);
}

if (LEG === 'resize') {
  out.resize = await session.evaluate(resizeProbe);
  const headCells = await session.evaluate(`(() => {
    const cells = [...document.querySelectorAll('th, [role=columnheader], .table-head .table-cell, .table-head > *')].filter((el) => el.getBoundingClientRect().width > 0);
    return JSON.stringify(cells.slice(0, 14).map((el) => { const r = el.getBoundingClientRect(); return { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height), cls: (el.getAttribute('class') ?? '').split(/\\s+/).slice(0,4).join(' '), text: (el.textContent ?? '').trim().slice(0, 18) }; }));
  })()`);
  out.headCells = JSON.parse(headCells);
  const handleFacts = await session.evaluate(`(() => {${SNAP}
    const handles = [...document.querySelectorAll('[class*="cursor-col-resize"]')].map((el) => node(el, 2));
    const track = [...document.querySelectorAll('[class*="drag-and-drop"], [class*="cell-drag"]')].map((el) => ({ cls: cls(el), rect: box(el), cursor: getComputedStyle(el).cursor }));
    const templates = [...document.querySelectorAll('[style]')].map((el) => el.getAttribute('style') ?? '').filter((s) => /grid-template-columns|width/.test(s)).slice(0, 6);
    return { handles, track, templates };
  })()`);
  out.handles = handleFacts;
  const target = out.headCells.find((c) => c.w > 100) ?? out.headCells[1];
  const anchor = { x: target.x + target.w - 2, y: target.y + Math.round(target.h / 2) };
  await move(anchor.x, anchor.y, 'none', 0);
  await session.settle(600);
  out.steps.push({ action: 'hover-seam', probe: await session.evaluate(resizeProbe), handles: await session.evaluate(`(() => {${SNAP}
    return [...document.querySelectorAll('[class*="cursor-col-resize"]')].slice(0, 4).map((el) => ({ cls: cls(el), attrs: attrs(el), rect: box(el), cursor: getComputedStyle(el).cursor, pseudo: pseudo(el) }));
  })()`) });
  await shot(`${stem}-01-handle-hover.png`);
  const before = await session.evaluate(resizeProbe);
  tracking = true;
  await press(anchor.x, anchor.y);
  await move(anchor.x + 6, anchor.y);
  await session.settle(400);
  out.steps.push({ action: 'mid-drag', probe: await session.evaluate(resizeProbe), handles: await session.evaluate(`(() => {${SNAP}
    return [...document.querySelectorAll('[class*="cursor-col-resize"]')].slice(0, 4).map((el) => ({ cls: cls(el), attrs: attrs(el), rect: box(el), cursor: getComputedStyle(el).cursor, pseudo: pseudo(el) }));
  })()`) });
  await shot(`${stem}-02-mid-drag.png`);
  await move(anchor.x, anchor.y);
  await session.settle(300);
  await release(anchor.x, anchor.y);
  await session.settle(900);
  out.steps.push({ action: 'after-zero-delta-release', probe: await session.evaluate(resizeProbe) });
  out.before = before;
  await shot(`${stem}-03-after-release.png`);
}

out.mutations = mutations;
mkdirSync(OUT, { recursive: true });
writeFileSync(`${OUT}${stem}.json`, JSON.stringify(out, null, 1));
console.log(`${LEG}-${MODE}-${theme}: ${JSON.stringify({ steps: out.steps.map((s) => s.action), mutations: mutations.length })}`);
await session.cdp('Browser.close').catch(() => {});
