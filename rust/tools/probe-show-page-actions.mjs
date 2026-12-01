import { readFileSync } from 'node:fs';

import { openSession } from '/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/show-page-parity/rust/tools/ui-parity-cdp.mjs';

const ORIGIN = process.env.PROBE_ORIGIN ?? 'http://127.0.0.1:3010';
const seeded = JSON.parse(readFileSync(process.env.PROBE_TOKEN_FILE ?? '/tmp/nudge-token-3010.json', 'utf8'));
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const wait = async (s, p, ms = 60000) => { const d = Date.now() + ms; while (Date.now() < d) { try { if (await s.evaluate(`Boolean(${p})`)) return true; } catch {} await delay(200); } return false; };

const PANEL = 'document.querySelector("[data-side-panel]")';
const MENU = 'document.querySelector("[data-side-panel] .side-panel-options-menu")';
const title = () => `(${PANEL}?.querySelector(".side-panel-title-value")?.textContent ?? "").trim()`;
const rowByText = (text) => `([...document.querySelectorAll('[role=row] span, td span')].filter((n) => (n.textContent ?? '').trim() === ${JSON.stringify(text)})[0])`;

const session = await openSession({ port: 9743, width: 1440, height: 900 });
const out = [];
const read = async (label, expr) => out.push({ [label]: await session.evaluate(String(expr)) });
try {
  await session.goto(`${ORIGIN}/welcome`);
  await wait(session, 'document.querySelector("#root") && document.querySelector("#root").children.length > 0', 90000);
  await session.storage({ 'nudge.token': seeded.token, 'nudge.workspaceId': seeded.workspaceId, 'nudge.serverUrl': ORIGIN, 'nudge.theme': 'light' });
  await session.goto(`${ORIGIN}/objects/people`);
  await wait(session, rowByText('Bob Diaz'), 90000);
  await session.evaluate(`${rowByText('Bob Diaz')}.click()`);
  await wait(session, PANEL, 15000);
  await session.settle(2000);
  await read('titleFirstOpen', `${title()}`);
  await read('expandHref', `(${PANEL}.querySelector('[aria-label="Expand record"]')?.getAttribute("href")) ?? null`);

  const other = await session.evaluate(`(() => {
    const rows = [...document.querySelectorAll('[role=row]')].filter((r) => r.querySelector('[role=gridcell]')).map((r) => (r.innerText ?? "").split(String.fromCharCode(10))[0].trim()).filter((t) => t && t !== "Bob Diaz");
    return rows[0] ?? null;
  })()`);
  await read('secondRow', JSON.stringify(other));
  if (other) {
    await session.evaluate(`${rowByText(other)}.click()`);
    await wait(session, `${title()} === ${JSON.stringify(other)}`, 15000);
    await read('titleSecondOpen', `${title()}`);
  }

  await session.evaluate(`${PANEL}.querySelector('[aria-label=Options]').click()`);
  await read('menuOpened', await wait(session, MENU, 4000));
  await read('menuItems', `JSON.stringify([...document.querySelectorAll('[data-side-panel] .side-panel-options-menu [role=menuitem]')].map((el) => [el.textContent.trim(), el.disabled, Boolean(el.querySelector("svg"))]))`);
  await read('menuGeometry', `(() => { const m = ${MENU}; const b = ${PANEL}.querySelector('[aria-label=Options]'); const mr = m.getBoundingClientRect(); const br = b.getBoundingClientRect(); return JSON.stringify({ w: Math.round(mr.width), h: Math.round(mr.height), right: Math.round(mr.right), bottom: Math.round(mr.bottom), buttonTop: Math.round(br.top), gapBelowPanel: Math.round(900 - mr.bottom) }); })()`);

  if (other) {
    await session.evaluate(`([...document.querySelectorAll('[data-side-panel] .side-panel-options-menu [role=menuitem]')].filter((el) => el.textContent.includes("Previous record"))[0]).click()`);
    await read('titleAfterPrevious', await wait(session, `${title()} === "Bob Diaz"`, 12000) && `${title()}`);
    await read('menuClosedAfterAction', !(await session.evaluate(`Boolean(${MENU})`)));

    await session.evaluate(`${PANEL}.querySelector('[aria-label=Options]').click()`);
    await wait(session, MENU, 4000);
    await session.evaluate(`(() => { window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })); return true; })()`);
    await session.settle(600);
    await read('menuClosedOnEscape', !(await session.evaluate(`Boolean(${MENU})`)));
    await read('panelStillOpenAfterEscape', await session.evaluate(`Boolean(${PANEL}) && ${PANEL}.getAttribute("data-state")`));
  }

  await session.evaluate(`${PANEL}.querySelector('[aria-label="Expand record"]').click()`);
  await read('routeAfterExpand', await wait(session, 'location.pathname.startsWith("/object/person/")', 12000) && 'location.pathname');

  await session.goto(`${ORIGIN}/objects/people`);
  await wait(session, rowByText('Bob Diaz'), 60000);
  await session.settle(1500);
  await session.evaluate(`${rowByText('Bob Diaz')}.click()`);
  await wait(session, PANEL, 15000);
  await session.settle(1500);
  await session.evaluate(`${PANEL}.querySelector('[aria-label="Close side panel"]').click()`);
  await read('panelStateAfterClose', await session.evaluate(`(${PANEL}?.getAttribute("data-state")) ?? "unmounted"`));
  await read('routeAfterClose', 'location.pathname');
} finally {
  console.log(JSON.stringify(out, null, 1));
  await session.close();
}
