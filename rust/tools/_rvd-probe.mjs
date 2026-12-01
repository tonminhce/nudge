import { readFileSync } from 'node:fs';
import { openSession } from './ui-parity-cdp.mjs';

const ORIGIN = process.env.PROBE_ORIGIN;
const ROUTE = process.env.PROBE_ROUTE ?? '/objects/people';
const creds = JSON.parse(readFileSync(process.env.PROBE_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
const QUERY = process.env.PROBE_QUERY ?? 'footer';

const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const wait = async (fn, ms = 60000, label = 'x') => {
  const start = Date.now();
  while (Date.now() - start < ms) {
    try { if (await fn()) return true; } catch {}
    await delay(300);
  }
  throw new Error('timeout ' + label);
};

const session = await openSession({ port: 9600 + (process.pid % 60) });
try {
  await session.cdp('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'light' }] });
  if (process.env.PROBE_TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(process.env.PROBE_TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 120000, 'mount');
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': seeded.origin ?? ORIGIN,
      'nudge.theme': 'light',
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
  await session.goto(`${ORIGIN}/welcome`);
  await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 40000, 'load');
  await delay(4000);
  await session.clickText('^continue$').catch(() => {});
  await delay(2500);
  await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 60000, 'email');
  await session.fill('input', creds.email);
  await delay(700);
  await session.clickText('sign in|continue');
  await delay(2500);
  await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 60000, 'pw');
  await session.fill('input[type=password]', creds.password);
  await delay(700);
  await session.clickText('sign in|log in|continue');
  await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 120000, 'auth');
  await delay(3000);
  await session.goto(`${ORIGIN}${ROUTE}`);
  }
  await wait(async () => await session.evaluate('Boolean(document.querySelector(".record-table-column-field-0, .record-header-cell"))'), 120000, 'grid');
  await delay(3500);
  if (process.env.PROBE_AGG === '1') {
    const cellSel = process.env.PROBE_TARGET === 'nudge' ? '.record-table-aggregates .record-aggregate-cell' : '.footer-cell.record-table-column-field-0';
    const before = await session.evaluate(`(() => {
      const el = document.querySelector(${JSON.stringify(cellSel)});
      if (!el) return 'NO_CELL';
      const r = el.getBoundingClientRect();
      return JSON.stringify({ x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height), expanded: el.getAttribute('aria-expanded'), cls: String(el.getAttribute('class')) });
    })()`);
    console.log('cell before:', before);
    const box = JSON.parse(before);
    const x = box.x + box.w / 2;
    const y = box.y + box.h / 2;
    console.log('elementFromPoint:', await session.evaluate(`(() => { const el = document.elementFromPoint(${x}, ${y}); return el ? el.tagName.toLowerCase() + '.' + String(el.getAttribute('class') ?? '') : 'NONE'; })()`));
    for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
      await session.cdp('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: type === 'mousePressed' ? 1 : 1, buttons: type === 'mouseReleased' ? 0 : 1 });
    }
    await delay(1200);
    console.log('after real click, expanded=', await session.evaluate(`document.querySelector(${JSON.stringify(cellSel)})?.getAttribute('aria-expanded')`));
    if (process.env.PROBE_TARGET === 'nudge') {
      await session.evaluate(`document.querySelector(${JSON.stringify(cellSel)})?.click()`);
      await delay(1200);
    }
    const after = await session.evaluate(`(() => {
      const el = document.querySelector(${JSON.stringify(cellSel)});
      const menus = [...document.querySelectorAll('*')].filter((n) => /menu/i.test(String(n.getAttribute('class') ?? '')) || n.getAttribute('role') === 'menu');
      const fmt = (n) => { const r = n.getBoundingClientRect(); const s = getComputedStyle(n); return n.tagName.toLowerCase() + '.' + String(n.getAttribute('class') ?? '').slice(0, 60) + ' @' + Math.round(r.x) + ',' + Math.round(r.y) + ' ' + Math.round(r.width) + 'x' + Math.round(r.height) + ' pos=' + s.position + ' vis=' + s.visibility + ' disp=' + s.display + ' z=' + s.zIndex + ' text=' + (n.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 50); };
      return JSON.stringify({ expanded: el?.getAttribute('aria-expanded'), menuCount: menus.length, menus: menus.slice(0, 12).map(fmt), bodyEnd: (document.body.innerText ?? '').replace(/\\s+/g, ' ').slice(-160) }, null, 1);
    })()`);
    console.log('after click:', after);
    const chainDump = await session.evaluate(`(() => {
      const leaves = [...document.querySelectorAll('*')].filter((n) => [...n.childNodes].filter((c) => c.nodeType === 3).map((c) => c.textContent.trim()).join('') === 'Count');
      const leaf = leaves.sort((a, b) => a.getBoundingClientRect().width - b.getBoundingClientRect().width)[0];
      if (!leaf) return 'NO_COUNT_LEAF';
      const fmt = (el) => { const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return el.tagName.toLowerCase() + '.' + String(el.getAttribute('class') ?? '').trim().replace(/\\s+/g, '.').slice(0, 70) + ' @' + Math.round(r.x) + ',' + Math.round(r.y) + ' ' + Math.round(r.width) + 'x' + Math.round(r.height) + ' pos=' + s.position + ' disp=' + s.display + ' z=' + s.zIndex + ' bg=' + s.backgroundColor + ' radius=' + s.borderRadius + ' shadow=' + s.boxShadow.slice(0, 40) + ' pad=' + s.padding + ' h=' + s.height + ' fs=' + s.fontSize; };
      const out = [];
      let node = leaf;
      for (let i = 0; i < 7 && node && node !== document.body; i += 1) { out.push(fmt(node)); node = node.parentElement; }
      return out.join('\\n');
    })()`);
    console.log('--- Count leaf ancestors ---\n' + chainDump);
    const png = await session.tab.screenshot();
    const { writeFileSync } = await import('node:fs');
    writeFileSync('/tmp/rvd/agg-click-' + (process.env.PROBE_TARGET ?? 'ref') + '.png', png);
  }
  const out = await session.evaluate(`(() => {
    const fmt = (el) => {
      const r = el.getBoundingClientRect();
      const s = getComputedStyle(el);
      return el.tagName.toLowerCase() + '.' + String(el.getAttribute('class') ?? '').trim().replace(/\\s+/g, '.').slice(0, 90)
        + ' | ' + [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join('').slice(0, 24)
        + ' | ' + Math.round(r.x) + ',' + Math.round(r.y) + ' ' + Math.round(r.width) + 'x' + Math.round(r.height)
        + ' | pos=' + s.position + ' z=' + s.zIndex + ' bg=' + s.backgroundColor + ' bd=' + s.borderBottomWidth + ' ' + s.borderBottomColor;
    };
    const needle = ${JSON.stringify(QUERY)}.toLowerCase();
    const hits = [...document.querySelectorAll('*')].filter((el) => (String(el.getAttribute('class') ?? '') + ' ' + (el.textContent ?? '')).toLowerCase().includes(needle) && el.getBoundingClientRect().height > 0);
    const slim = hits.filter((el) => el.children.length <= 12).slice(0, 40).map(fmt);
    const calc = [...document.querySelectorAll('*')].filter((n) => (n.textContent ?? '').trim() === 'Calculate').sort((a, b) => a.children.length - b.children.length)[0];
    const chain = [];
    let node = calc;
    for (let i = 0; i < 6 && node; i += 1) { chain.push(fmt(node)); node = node.parentElement; }
    const count = [...document.querySelectorAll('*')].filter((n) => /^All\\s/.test((n.textContent ?? '').trim()) && n.children.length === 0).map(fmt);
    return { slim, chain, count };
  })()`);
  console.log('--- hits ---');
  console.log(out.slim.join('\n'));
  console.log('--- Calculate chain ---');
  console.log(out.chain.join('\n'));
  console.log('--- view label leaves ---');
  console.log(out.count.join('\n'));
} finally {
  await session.close();
}
