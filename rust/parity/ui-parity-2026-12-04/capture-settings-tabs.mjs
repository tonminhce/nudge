import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'reference';
const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const OUT = process.env.CAPTURE_OUT;
const SETTINGS_ROUTE = process.env.CAPTURE_SETTINGS_ROUTE ?? '/settings';
const PATH_FORM = process.env.CAPTURE_PATH_FORM ?? '/settings/ai';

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
  const attrsOf = (el) => { const o = {}; for (const a of el.attributes) { if (a.name === 'style' || a.name === 'class') continue; o[a.name] = a.value.slice(0, 80); } return o; };
  const tabs = [...document.querySelectorAll('a, button, [role="tab"], [data-page-tab]')]
    .filter((el) => {
      const t = (el.textContent ?? '').trim();
      const r = el.getBoundingClientRect();
      return r.width > 0 && r.height > 0 && t.length > 0 && t.length < 40 && r.x < 340;
    })
    .map((el) => {
      const s = getComputedStyle(el);
      return {
        tag: el.tagName.toLowerCase(),
        cls: clsOf(el),
        attrs: attrsOf(el),
        href: el.getAttribute('href'),
        text: (el.textContent ?? '').trim().slice(0, 40),
        rect: box(el),
        fontSize: s.fontSize,
        fontWeight: s.fontWeight,
        background: s.backgroundColor,
        borderRadius: s.borderRadius,
        transition: s.transition,
      };
    });
  const active = [...document.querySelectorAll('[data-active="true"], [aria-selected="true"], [data-state="active"]')]
    .map((el) => ({ tag: el.tagName.toLowerCase(), cls: clsOf(el), attrs: attrsOf(el), text: (el.textContent ?? '').trim().slice(0, 40), rect: box(el) }));
  const surfaces = [...document.querySelectorAll('[data-page-surface]')].map((el) => ({ tag: el.tagName.toLowerCase(), cls: clsOf(el), attrs: attrsOf(el), rect: box(el) }));
  const heading = (document.querySelector('h1, h2, [class*="title"]') || {}).textContent || '';
  const bodyText = (document.body.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 400);
  const notFound = /not found|404|page not found/i.test(bodyText);
  return JSON.stringify({ url: location.pathname + location.hash + location.search, tabs, active, surfaces, heading: heading.trim().slice(0, 60), notFound, bodyHead: bodyText.slice(0, 220) });
})()`;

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
    await session.goto(`${ORIGIN}${SETTINGS_ROUTE}`);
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
    await session.goto(`${ORIGIN}${SETTINGS_ROUTE}`);
  }

  await wait(async () => await session.evaluate('Boolean(document.querySelector("button"))'), 90000);
  await session.settle(3500);

  const hashForm = JSON.parse(await session.evaluate(PROBE));

  await session.evaluate('window.scrollTo(0, 0); document.querySelectorAll("main, [class*=content], .s1fsgade").forEach((el) => { el.scrollTop = 0; }); true');
  await session.settle(400);
  const modelsClicked = await realClick(session, `([...document.querySelectorAll('button, a, [role="tab"]')].find((el) => /^models$/i.test((el.textContent ?? '').trim()) && el.getBoundingClientRect().width > 0 && el.getBoundingClientRect().y > 0))`);
  await session.settle(1200);
  const afterModelsClick = JSON.parse(await session.evaluate(PROBE));

  await session.goto(`${ORIGIN}/this-route-does-not-exist`);
  await session.settle(3500);
  const unknownRoute = JSON.parse(await session.evaluate(PROBE));

  await session.goto(`${ORIGIN}${PATH_FORM}`);
  await session.settle(3500);
  const pathForm = JSON.parse(await session.evaluate(PROBE));
  const pathContent = JSON.parse(await session.evaluate(`(() => {
    const surface = document.querySelector('[data-page-surface], .settings-content, main');
    const text = (surface?.textContent ?? document.body.textContent ?? '').replace(/\\s+/g, ' ').trim();
    return JSON.stringify({ text: text.slice(0, 300), tag: surface?.tagName?.toLowerCase() ?? null, cls: (surface?.getAttribute('class') ?? '').slice(0, 80) });
  })()`));

  const result = {
    target: TARGET,
    origin: ORIGIN,
    capturedAt: new Date().toISOString(),
    viewport: { w: session.width, h: session.height },
    settingsRoute: SETTINGS_ROUTE,
    pathForm: PATH_FORM,
    hashForm,
    afterModelsClick,
    modelsClicked,
    pathFormResult: pathForm,
    pathFormContent: pathContent,
    unknownRoute,
  };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${TARGET} wrote ${OUT}`);
  console.log('hash form url:', hashForm.url, 'tabs:', hashForm.tabs.length, 'active:', hashForm.active.length);
  for (const tab of hashForm.tabs) console.log('  tab', JSON.stringify(tab.text), 'href=' + tab.href, JSON.stringify(tab.rect), 'active=' + JSON.stringify(tab.attrs['data-active'] ?? tab.attrs['aria-selected'] ?? null));
  console.log('after Models click url:', afterModelsClick.url, 'active:', JSON.stringify(afterModelsClick.active.map((a) => a.text)));
  console.log('path form url:', pathForm.url, 'notFound=', pathForm.notFound);
  console.log('path form content:', JSON.stringify(pathContent).slice(0,220));
  console.log('unknown route url:', unknownRoute.url, 'body:', unknownRoute.bodyHead.slice(0,140));
} finally {
  await session.close();
}
