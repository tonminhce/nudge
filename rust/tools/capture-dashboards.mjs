import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const MODE = process.env.PARITY_MODE ?? 'reference';
const CREDS_PATH = process.env.PARITY_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_PATH = process.env.PARITY_TOKEN ?? '/tmp/ref-token-creds.json';
const OUT_DIR = process.env.PARITY_OUT ?? 'parity/dashboards';
const SUFFIX = process.env.PARITY_SUFFIX ?? '2026-12-01';
const ROUTES = JSON.parse(
  process.env.PARITY_ROUTES ?? '[{"name":"list","path":"/dashboards"}]',
);
const ROOT_SELECTOR = process.env.PARITY_ROOT ?? 'body';

const creds = JSON.parse(readFileSync(CREDS_PATH, 'utf8'));
let token = creds.accessToken;
let refreshToken = creds.refreshToken ?? '';
try {
  const minted = JSON.parse(readFileSync(TOKEN_PATH, 'utf8'));
  if (minted.token) {
    token = minted.token;
    refreshToken = minted.refreshToken ?? refreshToken;
  }
} catch {}

const origin = creds.origin ?? process.env.PARITY_ORIGIN;
if (!origin) throw new Error('no origin in creds and PARITY_ORIGIN unset');

const STYLE_KEYS = [
  'display', 'position', 'flexDirection', 'flexWrap', 'alignItems', 'justifyContent', 'gap',
  'gridTemplateColumns', 'gridTemplateRows', 'width', 'height', 'minWidth', 'minHeight',
  'maxWidth', 'maxHeight', 'padding', 'margin', 'border', 'borderTop', 'borderBottom',
  'borderRadius', 'color', 'backgroundColor', 'backgroundImage', 'boxShadow', 'fontFamily',
  'fontSize', 'fontWeight', 'lineHeight', 'textAlign', 'whiteSpace', 'overflow', 'opacity',
  'zIndex', 'transform', 'cursor', 'pointerEvents', 'letterSpacing', 'inset', 'top', 'left',
  'gridAutoRows', 'rowGap', 'columnGap', 'gridTemplateAreas', 'gridAutoFlow', 'paddingTop',
  'paddingBottom', 'paddingLeft', 'paddingRight', 'gridRowStart', 'gridRowEnd', 'gridColumnStart',
  'gridColumnEnd', 'blockSize', 'inlineSize', 'marginBlock', 'marginInline', 'textAlignLast',
  'fontVariant', 'textDecorationLine', 'boxSizing', 'flexShrink', 'flexGrow', 'overflowX', 'overflowY',
  'marginTop', 'marginBottom', 'marginLeft', 'marginRight', 'textOverflow', 'whiteSpace', 'verticalAlign',
  'userSelect',
];

const extractor = (rootSelector) => `(() => {
  const keys = ${JSON.stringify(STYLE_KEYS)};
  const clean = (text) => (text ?? '').replace(/\\s+/g, ' ').trim();
  const box = (node) => {
    const rect = node.getBoundingClientRect();
    return {
      x: +rect.x.toFixed(1),
      y: +rect.y.toFixed(1),
      width: +rect.width.toFixed(1),
      height: +rect.height.toFixed(1),
    };
  };
  const path = (node) => {
    const parts = [];
    let current = node;
    while (current && current.nodeType === 1 && parts.length < 6) {
      let name = current.tagName.toLowerCase();
      const classList = [...current.classList].filter((token) => !token.startsWith('sc-'));
      if (classList.length) name += '.' + classList.slice(0, 2).join('.');
      parts.unshift(name);
      current = current.parentElement;
    }
    return parts.join(' > ');
  };
  const walk = (node, depth, index) => {
    const attributes = {};
    for (const attribute of node.attributes) {
      if (attribute.name === 'style' || attribute.name === 'srcset' || attribute.name === 'd') continue;
      attributes[attribute.name] = attribute.value.slice(0, 200);
    }
    const entry = {
      depth,
      index,
      tag: node.tagName.toLowerCase(),
      className: [...node.classList].filter((token) => !token.startsWith('sc-')).join(' '),
      styledHash: [...node.classList].some((token) => token.startsWith('sc-')),
      domPath: path(node),
      ownText: clean([...node.childNodes].filter((child) => child.nodeType === 3)
        .map((child) => child.textContent).join(' ')),
      text: clean(node.textContent).slice(0, 400),
      aria: node.getAttribute('aria-label') ?? undefined,
      title: node.getAttribute('title') ?? undefined,
      role: node.getAttribute('role') ?? undefined,
      href: node.getAttribute('href') ?? undefined,
      box: box(node),
      style: Object.fromEntries(keys.map((key) => [key, getComputedStyle(node)[key]])),
    };
    if (node.tagName === 'IMG') {
      entry.src = node.getAttribute('src');
      entry.alt = node.getAttribute('alt');
    }
    if (node.tagName === 'svg' || node.tagName === 'SVG') {
      entry.svgSize = [node.getAttribute('width'), node.getAttribute('height')];
      entry.svgStroke = node.getAttribute('stroke');
    }
    entry.children = [...node.children].map((child, position) => walk(child, depth + 1, position));
    return entry;
  };
  const root = document.querySelector(${JSON.stringify(rootSelector)});
  return root ? walk(root, 0, 0) : null;
})()`;

const interactive = `(() => {
  const clean = (text) => (text ?? '').replace(/\\s+/g, ' ').trim();
  const nodes = [...document.querySelectorAll('a[href], button, [role=button], input, [role=tab], svg')];
  return nodes.slice(0, 160).map((node) => {
    const rect = node.getBoundingClientRect();
    return {
      tag: node.tagName.toLowerCase(),
      text: clean(node.textContent).slice(0, 120),
      aria: node.getAttribute('aria-label') ?? undefined,
      title: node.getAttribute('title') ?? undefined,
      href: node.getAttribute('href') ?? undefined,
      placeholder: node.getAttribute('placeholder') ?? undefined,
      visible: rect.width > 0 && rect.height > 0,
      box: { x: +rect.x.toFixed(1), y: +rect.y.toFixed(1), width: +rect.width.toFixed(1), height: +rect.height.toFixed(1) },
    };
  });
})()`;

const cssRulesOf = (nodeExpr) => `(() => {
  const node = (${nodeExpr});
  if (!node) return null;
  const matched = [];
  for (const sheet of document.styleSheets) {
    let rules;
    try { rules = sheet.cssRules; } catch { continue; }
    for (const rule of rules) {
      if (!rule.selectorText) continue;
      let hit = false;
      try { hit = node.matches(rule.selectorText); } catch { continue; }
      if (!hit) continue;
      const decls = {};
      for (const decl of rule.style) decls[decl] = rule.style.getPropertyValue(decl);
      matched.push({ selector: rule.selectorText, decls });
    }
  }
  return matched;
})()`;

const session = await openSession({
  port: Number(process.env.PARITY_CDP_PORT ?? 9361),
  width: Number(process.env.PARITY_WIDTH ?? 1440),
  height: Number(process.env.PARITY_HEIGHT ?? 900),
});

const requests = [];
session.onMessage((message) => {
  if (message.method === 'Network.requestWillBeSent') {
    const request = message.params.request;
    const url = request.url ?? '';
    if (!/graphql|metadata|rest|dashboard/i.test(url)) return;
    if (/^.*(extension|\.js|\.css|\.woff|\.png)/.test(url)) return;
    requests.push({
      method: request.method,
      url,
      initiator: message.params.initiator?.type ?? null,
      postData: request.postData?.slice(0, 4000) ?? null,
    });
  }
});

const settled = async (predicate, label, timeoutMs = 45000) => {
  if (!(await session.wait(predicate, timeoutMs))) throw new Error(`TIMEOUT ${label}`);
};

await session.goto(`${origin}/welcome`);
await settled('document.readyState === "complete"', 'welcome load');

const onApp = MODE === 'nudge'
  ? 'Boolean(document.querySelector(".workspace-shell")) && !location.pathname.startsWith("/welcome")'
  : 'Boolean(document.querySelector("nav, aside, [class*=sidebar], [class*=SideBar]")) && !location.pathname.startsWith("/welcome")';

const signedIn = async () => await session.wait(onApp, MODE === 'nudge' ? 90000 : 12000);

const signInWithToken = async () => {
  await session.evaluate(`(() => {
    document.cookie = 'accessToken=' + ${JSON.stringify(token)} + '; path=/; max-age=3600';
    document.cookie = 'refreshToken=' + ${JSON.stringify(refreshToken)} + '; path=/; max-age=604800';
    return true;
  })()`);
  await session.storage({
    'nudge.token': token,
    'nudge.workspaceId': creds.workspaceId ?? '',
    ...(process.env.PARITY_THEME ? { 'nudge.theme': process.env.PARITY_THEME } : {}),
  }).catch(() => {});
};

const formLogin = async () => {
  await session.goto(`${origin}/welcome`);
  await settled('Boolean(document.querySelector("input"))', 'email input', 60000);
  await session.evaluate(`(() => {
    const set = (node, value) => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(node, value);
      node.dispatchEvent(new Event('input', { bubbles: true }));
    };
    const email = [...document.querySelectorAll('input')].find((input) => /email/i.test(input.placeholder ?? '')) ?? document.querySelector('input');
    set(email, ${JSON.stringify(creds.email)});
    const button = [...document.querySelectorAll('button')].find((node) => /sign in|continue/i.test(node.textContent ?? ''));
    button?.click();
    return true;
  })()`);
  await settled('Boolean(document.querySelector("input[type=password]"))', 'password input', 60000);
  await session.evaluate(`(() => {
    const node = document.querySelector('input[type=password]');
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(node, ${JSON.stringify(creds.password)});
    node.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  })()`);
  await session.settle(1500);
  await session.evaluate(`(() => {
    const button = [...document.querySelectorAll('button')].find((el) => /sign in|log in/i.test(el.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })()`);
  await settled('!location.pathname.startsWith("/welcome")', 'authenticated app', 90000);
};

if (process.env.PARITY_LOGIN !== 'form' && token) await signInWithToken();

await session.goto(`${origin}${ROUTES[0].path}`);
await session.settle(4000);
if (!(await signedIn())) {
  console.log('token seed did not authenticate, falling back to form login');
  await formLogin();
  await session.goto(`${origin}${ROUTES[0].path}`);
  await settled(onApp, 'authenticated route', 60000);
}

mkdirSync(OUT_DIR, { recursive: true });
const index = [];

for (const route of ROUTES) {
  const before = requests.length;
  await session.goto(`${origin}${route.path}`);
  await settled('document.readyState === "complete"', `${route.name} load`);
  await session.settle(6000);
  const dom = await session.evaluate(extractor(ROOT_SELECTOR));
  const capture = {
    side: MODE,
    referenceVersion: MODE === 'reference' ? '2.61.0' : undefined,
    capturedAt: new Date().toISOString(),
    source: `${origin}${route.path}`,
    viewport: { width: session.width, height: session.height },
    title: await session.evaluate('document.title'),
    url: await session.evaluate('location.href'),
    bodyText: (await session.evaluate('document.body.innerText ?? ""')).replace(/\n{3,}/g, '\n'),
    interactive: await session.evaluate(interactive),
    dom,
    requests: requests.slice(before),
  };
  const base = `${OUT_DIR}/dashboards-${MODE}-${route.name}-${SUFFIX}`;
  writeFileSync(`${base}.png`, await session.tab.screenshot());
  writeFileSync(`${base}.json`, JSON.stringify(capture, null, 2));
  index.push({ route: route.name, path: route.path, json: `${base}.json`, png: `${base}.png` });
  console.log(`=== ${MODE} ${route.name} ${route.path} -> ${capture.url} ===`);
  console.log('body text head:', capture.bodyText.slice(0, 400).replace(/\n/g, ' | '));
  console.log('ops:', [...new Set((capture.requests ?? []).map((request) => {
    try {
      const parsed = JSON.parse(request.postData ?? '{}');
      return parsed.operationName ?? (parsed.query ?? '').slice(0, 40);
    } catch {
      return request.url.split('/').pop();
    }
  }))].join(', '));
}

if (process.env.PARITY_CSS_TARGET) {
  const rules = await session.evaluate(cssRulesOf(process.env.PARITY_CSS_TARGET));
  writeFileSync(
    `${OUT_DIR}/dashboards-${MODE}-css-rules-${SUFFIX}.json`,
    JSON.stringify(rules, null, 2),
  );
  console.log('css rules captured for', process.env.PARITY_CSS_TARGET);
}

await session.close();
writeFileSync(`${OUT_DIR}/dashboards-${MODE}-index-${SUFFIX}.json`, JSON.stringify(index, null, 2));
console.log(`wrote ${index.length} captures to ${OUT_DIR}`);
