import { mkdirSync, writeFileSync } from 'node:fs';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const creds = JSON.parse(
  await import('node:fs/promises').then((fs) => fs.readFile('/tmp/cr-ref-token.json', 'utf8')),
);
const base = process.env.PARITY_BASE ?? creds.origin;
const route = '/objects/people';
const theme = process.env.PARITY_THEME ?? 'light';
const OUT = new URL('.', import.meta.url).pathname;
const stem = `probe-ref-${theme}`;

const snapBody = `
  const attrs = (node) => Object.fromEntries([...node.attributes]
    .filter((a) => a.name.startsWith('data-') || ['role','tabindex','aria-label','aria-haspopup','aria-expanded','aria-live','draggable'].includes(a.name))
    .map((a) => [a.name, a.value.slice(0,70)]));
  const style = (node) => { const s = getComputedStyle(node); return {
    position: s.position, inset: s.inset, zIndex: s.zIndex, width: s.width, height: s.height,
    display: s.display, overflow: s.overflow, opacity: s.opacity, transform: s.transform,
    transition: s.transition, background: s.backgroundColor, backdropFilter: s.backdropFilter,
    border: s.border, borderRadius: s.borderRadius, boxShadow: s.boxShadow, padding: s.padding,
    cursor: s.cursor, color: s.color, font: s.fontFamily + ' ' + s.fontSize + ' ' + s.fontWeight,
    gap: s.gap, minHeight: s.minHeight, maxHeight: s.maxHeight, filter: s.filter,
  }; };
  const box = (node) => { const r = node.getBoundingClientRect(); return { x: +r.x.toFixed(2), y: +r.y.toFixed(2), w: +r.width.toFixed(2), h: +r.height.toFixed(2) }; };
  const snap = (node) => ({ tag: node.tagName.toLowerCase(), cls: (typeof node.className === 'string' ? node.className : '').trim().split(/\\s+/).slice(0,4).join('.'), attrs: attrs(node), box: box(node), style: style(node), text: (node.textContent ?? '').trim().replace(/\\s+/g,' ').slice(0,60) });
  const tree = (node, depth) => { if (!node || depth < 0) return null; return { ...snap(node), children: [...node.children].slice(0,14).map((c) => tree(c, depth - 1)) }; };
`;

const toolbarProbe = `(() => {${snapBody}
  const buttons = [...document.querySelectorAll('button, [role="button"]')]
    .filter((n) => /filter|sort|options|create/i.test((n.textContent ?? '')))
    .map((n) => ({ ...snap(n), chain: (() => { const c = []; let p = n; for (let d = 0; d < 3 && p; d += 1) { c.push(snap(p)); p = p.parentElement; } return c; })() }));
  return { buttons, viewport: { w: innerWidth, h: innerHeight }, scroll: { x: scrollX, y: scrollY } };
})()`;

const layersProbe = `(() => {${snapBody}
  const layers = [...document.body.children].map((n) => ({ ...snap(n), kids: n.children.length }));
  const dialogs = [...document.querySelectorAll('[role="dialog"], [data-floating-ui-strategy], [data-side]')].map((n) => tree(n, 3));
  return { layers, dialogs };
})()`;

const fullTreeProbe = `(() => {${snapBody}
  const node = document.querySelector('[role="dialog"]');
  return node ? tree(node, 7) : null;
})()`;

const mutations = [];
let tracking = false;
const session = await openSession({ port: 9371, width: 1440, height: 900 });
session.onMessage((m) => {
  if (!tracking || m.method !== 'Network.requestWillBeSent') return;
  const req = m.params.request;
  if (!/graphql|metadata|rest/i.test(req.url ?? '')) return;
  if (!/mutation/i.test(req.postData ?? '')) return;
  mutations.push({ url: (req.url ?? '').replace(/^http:\/\/[^/]+/, ''), body: (req.postData ?? '').slice(0, 300) });
});

const out = { theme, base, route, capturedAt: new Date().toISOString(), steps: [] };

await session.goto(`${base}/welcome`);
await session.wait('document.readyState === "complete"', 30000);
await session.evaluate(`(() => { document.cookie = 'accessToken=' + ${JSON.stringify(creds.token)} + '; path=/; max-age=3600'; return true; })()`);
await session.storage({
  theme: JSON.stringify({ lightOrDarkMode: theme.toUpperCase(), primaryMode: theme.toUpperCase() }),
  colorScheme: theme.toUpperCase(),
}).catch(() => {});
await session.goto(`${base}${route}`);
await session.settle(9000);
await session.wait('document.querySelectorAll("tr, .record-table-row, [role=row]").length > 0', 60000);

out.toolbar = await session.evaluate(toolbarProbe);
writeFileSync(`${OUT}${stem}-00-toolbar.json`, JSON.stringify(out.toolbar, null, 1));

const filter = out.toolbar.buttons.find((b) => /^filter$/i.test(b.text ?? '') || /Filter/.test(b.text));
const shot = async (name) => writeFileSync(`${OUT}${name}`, await session.tab.screenshot());
await shot(`${stem}-00-idle.png`);

tracking = true;
if (filter) {
  const x = filter.box.x + filter.box.w / 2;
  const y = filter.box.y + filter.box.h / 2;
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none', buttons: 0 });
  await session.settle(400);
  await shot(`${stem}-01-toolbar-hover.png`);
  await session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
  await session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });
  await session.wait('Boolean(document.querySelector(\'[role="dialog"]\'))', 20000);
  await session.settle(1500);
  out.steps.push({ action: 'click-filter', layers: await session.evaluate(layersProbe) });
  out.fullTree = await session.evaluate(fullTreeProbe);
  await shot(`${stem}-02-filter-open.png`);
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await session.cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await session.settle(1200);
  out.steps.push({ action: 'escape', layers: await session.evaluate(layersProbe) });
  await shot(`${stem}-03-after-escape.png`);
}
out.mutations = mutations;
writeFileSync(`${OUT}${stem}.json`, JSON.stringify(out, null, 1));
console.log(JSON.stringify({ buttons: out.toolbar.buttons.map((b) => ({ t: b.text, box: b.box })), dialog: Boolean(out.fullTree), mutations: mutations.length }, null, 1));
await session.cdp('Browser.close').catch(() => {});
