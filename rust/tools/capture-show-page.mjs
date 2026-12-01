import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from './ui-parity-cdp.mjs';

const TARGET = process.env.CAPTURE_TARGET ?? 'reference';
const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS;
const TOKEN_FILE = process.env.CAPTURE_TOKEN_FILE;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const ROW = process.env.CAPTURE_ROW ?? 'Bob Diaz';
const MODE = process.env.CAPTURE_MODE ?? 'html';
const THEME = process.env.CAPTURE_THEME ?? 'light';

if (!ORIGIN || !OUT) throw new Error('CAPTURE_ORIGIN and CAPTURE_OUT are required');
mkdirSync(dirname(OUT), { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const wait = async (predicate, timeoutMs = 60000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try { if (await predicate()) return true; } catch {}
    await delay(250);
  }
  return false;
};

const centerOf = async (session, expr) => await session.evaluate(`(() => {
  const el = ${expr};
  if (!el) return null;
  el.scrollIntoView({ block: 'center', inline: 'center' });
  const r = el.getBoundingClientRect();
  if (r.width === 0 && r.height === 0) return null;
  return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
})()`);

const clickAt = async (session, pt) => {
  await session.evaluate(`(() => {
    const target = document.elementFromPoint(${JSON.stringify(pt.x)}, ${JSON.stringify(pt.y)});
    if (!target) return;
    const opts = { bubbles: true, cancelable: true, view: window, clientX: ${JSON.stringify(pt.x)}, clientY: ${JSON.stringify(pt.y)}, button: 0 };
    target.dispatchEvent(new PointerEvent('pointerover', opts));
    target.dispatchEvent(new MouseEvent('mouseover', opts));
    target.dispatchEvent(new PointerEvent('pointerdown', opts));
    target.dispatchEvent(new MouseEvent('mousedown', opts));
    target.dispatchEvent(new PointerEvent('pointerup', opts));
    target.dispatchEvent(new MouseEvent('mouseup', opts));
    target.dispatchEvent(new MouseEvent('click', opts));
    target.click?.();
  })()`);
};

const clickText = async (session, expr) => {
  const pt = await centerOf(session, expr);
  if (!pt) return false;
  await clickAt(session, pt);
  return true;
};

const session = await openSession({
  port: 9600 + (process.pid % 90),
  width: Number(process.env.CAPTURE_WIDTH ?? 1440),
  height: Number(process.env.CAPTURE_HEIGHT ?? 900),
});

if (process.env.CAPTURE_MEDIA_SCHEME) {
  await session.cdp('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-color-scheme', value: process.env.CAPTURE_MEDIA_SCHEME }],
  });
}

const wire = [];
if (process.env.CAPTURE_NETWORK === '1') {
  const seen = new Map();
  session.onMessage((message) => {
    if (message.method === 'Network.requestWillBeSent') {
      const r = message.params.request;
      if (r.url.includes('/graphql') || r.url.includes('/metadata') || r.url.includes('/rest/')) {
        seen.set(message.params.requestId, { url: r.url, method: r.method, postData: r.postData ?? '' });
      }
    }
    if (message.method === 'Network.responseReceived') {
      const info = seen.get(message.params.requestId);
      if (!info) return;
      if (message.params.response.status >= 400) {
        wire.push({ ...info, status: message.params.response.status });
      }
    }
    if (message.method === 'Network.loadingFinished') {
      const info = seen.get(message.params.requestId);
      if (!info) return;
      seen.delete(message.params.requestId);
      session.responseBody(message.params.requestId).then((body) => {
        let operations = [];
        try {
          const parsed = JSON.parse(body);
          operations = Array.isArray(parsed) ? parsed : [parsed];
        } catch {}
        const summary = operations.map((entry) => ({
          ops: (entry.operationName ?? null),
          errors: entry.errors ? entry.errors.map((e) => (e.message ?? '').slice(0, 160)) : undefined,
          dataKeys: entry.data ? Object.keys(entry.data) : undefined,
          preview: entry.data ? JSON.stringify(entry.data).slice(0, 400) : undefined,
        }));
        wire.push({ url: info.url, method: info.method, query: info.postData.slice(0, 3000), summary });
      }).catch(() => wire.push({ url: info.url, method: info.method, bodyError: true }));
    }
  });
}

try {
  if (TARGET === 'nudge') {
    const seeded = JSON.parse(readFileSync(TOKEN_FILE, 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)'), 60000);
    await session.storage({
      'nudge.token': seeded.token,
      'nudge.workspaceId': seeded.workspaceId,
      'nudge.serverUrl': ORIGIN,
      'nudge.theme': THEME,
    });
    await session.goto(`${ORIGIN}${ROUTE}`);
  } else {
    const creds = JSON.parse(readFileSync(CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
    await session.goto(`${ORIGIN}/welcome`);
    await wait(async () => (await session.evaluate('document.readyState')) === 'complete', 30000);
    await delay(4000);
    const gate = `([...document.querySelectorAll('button, a, div, span, p')].filter((el) => /^continue$/i.test((el.textContent ?? '').trim())).sort((a, b) => a.children.length - b.children.length)[0])`;
    if (await clickText(session, gate)) await delay(2500);
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input"))'), 40000);
    const emailExpr = `([...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) || document.querySelector('input'))`;
    await centerOf(session, emailExpr).then(async (pt) => pt && clickAt(session, pt));
    await session.insertText(creds.email);
    await delay(700);
    const submitExpr = `([...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? '')))`;
    await clickText(session, submitExpr);
    await delay(2000);
    if (!(await session.evaluate('Boolean(document.querySelector("input[type=password]"))'))) {
      await clickText(session, submitExpr);
      await delay(2000);
    }
    await wait(async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'), 40000);
    await clickText(session, `document.querySelector('input[type=password]')`);
    await session.insertText(creds.password);
    await delay(700);
    await clickText(session, submitExpr);
    await wait(async () => !(await session.evaluate('location.pathname')).startsWith('/welcome'), 60000);
    await delay(3000);
    await session.goto(`${ORIGIN}${ROUTE}`);
  }

  const rowExpr = `(() => {
    const wanted = ${JSON.stringify(ROW)};
    const nodes = [...document.querySelectorAll('a[href], [role=row], tr, td, th, span, div, p')];
    const scored = nodes
      .map((el) => ({ el, text: (el.textContent ?? '').replace(/\\s+/g, ' ').trim() }))
      .filter(({ text }) => text === wanted || (text.includes(wanted) && text.length <= wanted.length + 12))
      .map(({ el }) => el)
      .sort((a, b) => a.children.length - b.children.length);
    return scored[0] ?? null;
  })()`;
  const rowFound = await wait(async () => await session.evaluate(`Boolean(${rowExpr})`), 90000);
  await session.settle(1200);

  const PANEL_ROOT = process.env.CAPTURE_ROOT_EXPR ?? `(() => {
    const wanted = ${JSON.stringify(ROW)};
    const declared = document.querySelector('[data-side-panel], [data-testid=side-panel]');
    if (declared && (declared.textContent ?? '').includes(wanted)) return declared;
    const candidates = [...document.querySelectorAll('aside, div, section')].filter((el) => {
      const r = el.getBoundingClientRect();
      if (r.width < 260 || r.width > 900 || r.height < 280) return false;
      if (r.left < window.innerWidth / 2) return false;
      if (r.right < window.innerWidth - 40) return false;
      return (el.textContent ?? '').includes(wanted);
    });
    return candidates.sort((a, b) => a.textContent.length - b.textContent.length)[0] ?? null;
  })()`;
  const panelOpen = async () => await session.evaluate(`Boolean(${PANEL_ROOT})`);

  const clicked = rowFound && !process.env.CAPTURE_SKIP_CLICK && await clickText(session, rowExpr);
  let panelFound = process.env.CAPTURE_SKIP_CLICK ? true : await wait(panelOpen, 8000);
  if (!panelFound && rowFound) {
    await clickText(session, `(() => { const p = ${rowExpr}; return p ? (p.closest('[role=row], tr') ?? p.parentElement) : null; })()`);
    panelFound = await wait(panelOpen, 8000);
  }
  if (!panelFound && rowFound) {
    const pt = await session.evaluate(`(() => { const p = ${rowExpr}; if (!p) return null; const r = p.getBoundingClientRect(); return JSON.stringify({ x: r.left + 400, y: r.top + r.height / 2 }); })()`);
    if (pt) await clickAt(session, JSON.parse(pt));
    panelFound = await wait(panelOpen, 8000);
  }
  const panelText = async () => await session.evaluate(`(() => {
    const root = ${PANEL_ROOT};
    if (!root) return '';
    const body = root.querySelector('[data-record-show-page-body]') ?? root;
    return (body.innerText ?? '').replace(/\\s+/g, ' ').trim();
  })()`);
  let previous = await panelText();
  for (let round = 0; round < 8; round += 1) {
    await delay(2000);
    const current = await panelText();
    if (current === previous && current.length > 0) break;
    previous = current;
  }
  await session.settle(2500);
  const debug = JSON.parse(await session.evaluate(`(() => {
    const probe = ${rowExpr};
    const r = probe ? probe.getBoundingClientRect() : null;
    const panel = ${PANEL_ROOT};
    const pr = panel ? panel.getBoundingClientRect() : null;
    return JSON.stringify({
      probeTag: probe ? probe.tagName.toLowerCase() : null,
      probeText: probe ? (probe.textContent ?? '').trim().slice(0, 40) : null,
      probeRect: r ? { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) } : null,
      panelTag: panel ? panel.tagName.toLowerCase() : null,
      panelCls: panel ? String(panel.getAttribute('class') ?? '').slice(0, 90) : null,
      panelRect: pr ? { x: Math.round(pr.x), y: Math.round(pr.y), w: Math.round(pr.width), h: Math.round(pr.height) } : null,
      rowCount: document.querySelectorAll('[role=row]').length,
    });
  })()`));
  console.log('debug', JSON.stringify(debug));

  let payload;
  if (MODE === 'html') {
    payload = await session.evaluate(`(() => {
      const root = ${PANEL_ROOT};
      if (!root) return JSON.stringify({ found: false, href: location.href, bodyText: (document.body.innerText ?? '').slice(0, 400), probe: (() => {
        const wanted = ${JSON.stringify(ROW)};
        return [...document.querySelectorAll('*')].filter((el) => {
          const r = el.getBoundingClientRect();
          return (el.textContent ?? '').includes(wanted) && r.width >= 240 && r.width <= 900 && r.height >= 280;
        }).slice(0, 24).map((el) => {
          const r = el.getBoundingClientRect();
          const s = getComputedStyle(el);
          return { tag: el.tagName.toLowerCase(), cls: String(el.getAttribute('class') ?? '').slice(0, 70), pos: s.position, rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }, vw: window.innerWidth, textLen: (el.textContent ?? '').length };
        });
      })() });
      return JSON.stringify({
        found: true,
        href: location.href,
        tag: root.tagName.toLowerCase(),
        cls: root.className && String(root.className).slice(0, 200),
        html: root.outerHTML.slice(0, 60000),
        text: (root.innerText ?? '').slice(0, 4000),
      });
    })()`);
  } else {
    payload = await session.evaluate(`(() => {
      const root = ${PANEL_ROOT};
      if (!root) return JSON.stringify({ found: false, href: location.href });
      const px = (n) => Math.round(n * 100) / 100;
      const box = (el) => { const r = el.getBoundingClientRect(); return { x: px(r.x), y: px(r.y), w: px(r.width), h: px(r.height) }; };
      const PROPS = ['display','position','flexDirection','alignItems','justifyContent','gap','padding','margin','height','minHeight','width','fontSize','fontWeight','lineHeight','fontFamily','color','backgroundColor','borderTopWidth','borderTopStyle','borderTopColor','borderBottomWidth','borderBottomStyle','borderBottomColor','borderRadius','boxShadow','textTransform','letterSpacing','opacity','overflow','cursor','boxSizing','textAlign','whiteSpace','zIndex','transform','transition'];
      const styleOf = (el) => { const s = getComputedStyle(el); const o = {}; for (const p of PROPS) o[p] = s[p]; return o; };
      const iconOf = (el) => { const svg = el.querySelector('svg'); if (!svg) return null; const use = svg.querySelector('use'); const path = svg.querySelector('path'); return { viewBox: svg.getAttribute('viewBox'), width: svg.getAttribute('width'), cls: (svg.getAttribute('class') ?? '').slice(0, 80), use: use ? (use.getAttribute('href') ?? use.getAttribute('xlink:href')) : null, stroke: getComputedStyle(svg).stroke, fill: getComputedStyle(svg).fill, pathD: path ? (path.getAttribute('d') ?? '').slice(0, 90) : null }; };
      const nodes = [];
      const walk = (el, depth, chain) => {
        if (depth > 14 || nodes.length > 900) return;
        const s = getComputedStyle(el);
        if (s.display === 'none') return;
        const direct = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.replace(/\\s+/g, ' ').trim()).join(' ').trim();
        const r = box(el);
        if (r.w === 0 && r.h === 0 && !direct) return;
        nodes.push({
          chain,
          depth,
          tag: el.tagName.toLowerCase(),
          cls: (String(el.getAttribute('class') ?? '')).split(/\\s+/).filter(Boolean).slice(0, 3).join('.'),
          role: el.getAttribute('role'),
          aria: el.getAttribute('aria-label'),
          href: el.getAttribute('href'),
          testid: el.getAttribute('data-testid'),
          text: direct.slice(0, 90),
          leafCount: el.children.length,
          rect: r,
          style: styleOf(el),
          icon: el.children.length === 0 ? null : iconOf(el),
        });
        const kids = [...el.children];
        kids.forEach((kid, i) => walk(kid, depth + 1, chain + '.' + i));
      };
      const rootStyle = styleOf(root);
      walk(root, 0, 'p');
      const themed = document.querySelector('.light, .dark') ?? document.documentElement;
      const rs = getComputedStyle(themed);
      const tokens = {};
      for (const t of ['--t-font-size-sm','--t-font-size-md','--t-font-weight-medium','--t-font-weight-regular','--t-font-color-primary','--t-font-color-secondary','--t-font-color-tertiary','--t-font-color-light','--t-background-secondary','--t-background-tertiary','--t-border-color-medium','--t-border-color-light','--t-color-accent-primary','--t-spacing-1','--t-spacing-2','--t-spacing-3','--t-spacing-4','--t-icon-size-md','--t-side-panel-width','--t-border-radius-md']) tokens[t] = rs.getPropertyValue(t).trim();
      return JSON.stringify({ found: true, href: location.href, title: document.title, viewport: { w: window.innerWidth, h: window.innerHeight }, rootTag: root.tagName.toLowerCase(), rootCls: String(root.getAttribute('class') ?? '').slice(0, 200), rootRect: box(root), rootStyle, tokens, nodes });
    })()`);
  }

  const parsed = JSON.parse(payload);
  writeFileSync(OUT, typeof parsed === 'string' ? parsed : JSON.stringify(parsed, null, 2));
  if (process.env.CAPTURE_NETWORK === '1') {
    await delay(3000);
    writeFileSync(OUT.replace(/\.json$/, '-wire.json'), JSON.stringify(wire, null, 2));
    console.log('wire entries', wire.length);
  }
  writeFileSync(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${TARGET} wrote ${OUT} found=${parsed.found} nodes=${parsed.nodes?.length ?? 'n/a'} clicked=${clicked}`);
  if (MODE === 'html') console.log(String(parsed.text ?? '').slice(0, 900));
} finally {
  await session.close();
}
