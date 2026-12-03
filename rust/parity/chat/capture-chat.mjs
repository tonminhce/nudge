import { mkdirSync, writeFileSync } from 'node:fs';
import { openSession } from '../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const i = arg.indexOf('=');
    return i < 0 ? [arg, '1'] : [arg.slice(0, i).replace(/^--/, ''), arg.slice(i + 1)];
  }),
);

const side = args.side;
const origin = args.origin.replace(/\/$/, '');
const theme = args.theme ?? 'light';
const width = Number(args.width ?? 1440);
const height = Number(args.height ?? 900);
const outDir = args.out ?? `/tmp/chat-${side}-${theme}`;
const routes = (args.routes ?? '/chat').split(',');
const mode = args.mode ?? 'live';
mkdirSync(outDir, { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const waitFor = async (cond, label, timeoutMs = 60000) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try {
      if (await cond()) return true;
    } catch {}
    await delay(250);
  }
  throw new Error('timed out waiting for ' + label);
};

const session = await openSession({ width, height });
const { evaluate, cdp, onMessage } = session;

const wire = [];
const blocked = [];
const bodies = new Map();

onMessage(async (message) => {
  if (message.method === 'Network.requestWillBeSent') {
    const req = message.params.request;
    if (/\/(metadata|graphql|core\/graphql)/.test(req.url) && req.method === 'POST') {
      bodies.set(req.requestId, {
        url: req.url,
        postData: req.postData ?? '',
        at: message.params.timestamp,
      });
    }
  }
  if (message.method === 'Network.responseReceived') {
    const entry = bodies.get(message.params.requestId);
    if (!entry) return;
    entry.status = message.params.response.status;
    entry.mimeType = message.params.response.mimeType;
  }
  if (message.method === 'Network.loadingFinished') {
    const entry = bodies.get(message.params.requestId);
    if (!entry || entry.response !== undefined) return;
    try {
      entry.response = await session.responseBody(message.params.requestId);
    } catch (error) {
      entry.response = '<unavailable: ' + error.message + '>';
    }
    const operation = readOperation(entry.postData);
    wire.push({ ...entry, operation });
  }
  if (message.method === 'Fetch.requestPaused') {
    const { requestId, request } = message.params;
    const operation = readOperation(request.postData ?? '');
    if (operation.kind === 'mutation') {
      blocked.push({ url: request.url, operation });
      await cdp('Fetch.failRequest', { requestId, errorReason: 'Aborted' }).catch(() => {});
      return;
    }
    wire.push({ url: request.url, postData: request.postData ?? '', operation, guarded: true });
    await cdp('Fetch.continueRequest', { requestId }).catch(() => {});
  }
});

function readOperation(postData) {
  let parsed;
  try {
    parsed = JSON.parse(postData);
  } catch {
    return { kind: 'unparsed', name: null, head: postData.slice(0, 80) };
  }
  const doc = parsed?.query ?? '';
  const named = doc.match(/\b(query|mutation|subscription)\s+([A-Za-z0-9_]+)/);
  const kind = named?.[1] ?? doc.trim().split(/\s/)[0] ?? 'unknown';
  return {
    kind,
    name: named?.[2] ?? null,
    roots: [...doc.matchAll(/(?:^|[{,\s])([a-zA-Z][A-Za-z0-9_]*)\s*(?:\(|\{|\[)/g)].map((m) => m[1]).slice(0, 12),
  };
}

const guard = async () => {
  await cdp('Fetch.enable', {
    patterns: [{ urlPattern: '*metadata*', requestMethod: 'POST' }, { urlPattern: '*graphql*', requestMethod: 'POST' }],
  });
};

const domDump = `(() => {
  const px = (n) => Math.round(n * 100) / 100;
  const keep = ['fontSize','fontWeight','lineHeight','letterSpacing','color','backgroundColor','fontFamily',
    'paddingTop','paddingRight','paddingBottom','paddingLeft','borderTopWidth','borderTopColor',
    'borderBottomWidth','borderBottomColor','borderRightWidth','borderRightColor','borderRadius',
    'display','position','flexDirection','justifyContent','alignItems','gap','overflowY','opacity','visibility',
    'boxShadow','textAlign','whiteSpace','width','height','minHeight','maxWidth','filter','backdropFilter'];
  const nodes = [];
  let index = 0;
  const walk = (el, depth, parentPath) => {
    const myIndex = index++;
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    const ownText = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ');
    nodes.push({
      i: myIndex,
      depth,
      parent: parentPath,
      tag: el.tagName.toLowerCase(),
      id: el.id || null,
      cls: (el.getAttribute('class') ?? '').slice(0, 120),
      attrs: Object.fromEntries([...el.attributes]
        .filter((a) => a.name.startsWith('data-') || a.name.startsWith('aria-') || a.name === 'role' || a.name === 'placeholder' || a.name === 'type' || a.name === 'href')
        .map((a) => [a.name, a.value.slice(0, 60)])),
      text: ownText.slice(0, 140) || null,
      rect: [px(r.x), px(r.y), px(r.width), px(r.height)],
      vis: s.visibility !== 'hidden' && s.opacity !== '0' && s.display !== 'none' && r.width > 0 && r.height > 0,
      style: Object.fromEntries(keep.map((p) => [p, s[p]])),
    });
    for (const child of el.children) walk(child, depth + 1, myIndex);
  };
  if (document.body) walk(document.body, 0, null);
  return {
    url: location.href,
    pathname: location.pathname,
    search: location.search,
    title: document.title,
    htmlLang: document.documentElement.lang,
    rootClass: document.documentElement.className,
    rootScheme: document.documentElement.dataset.colorScheme ?? null,
    bodyBg: getComputedStyle(document.body).backgroundColor,
    nodeCount: nodes.length,
    visibleCount: nodes.filter((n) => n.vis).length,
    text: (document.body?.innerText ?? '').slice(0, 4000),
    nodes,
    localStorage: Object.keys(localStorage).map((k) =>
      /token/i.test(k) ? k + '=<redacted>' : k + '=' + String(localStorage.getItem(k)).slice(0, 24),
    ),
  };
})();`;

const loginReference = async () => {
  const creds = JSON.parse(process.env.NUDGE_CHAT_CREDS ?? 'null');
  if (!creds) throw new Error('NUDGE_CHAT_CREDS required for the reference side');
  await session.goto(origin + '/welcome');
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'welcome load');
  await delay(2500);
  const gate = `([...document.querySelectorAll('button, a, div, span, p')]
    .filter((el) => /^continue$/i.test((el.textContent ?? '').trim()))
    .sort((a, b) => a.children.length - b.children.length)[0])`;
  if (await evaluate(`Boolean(${gate})`)) {
    await evaluate(`(${gate})?.click()`);
    await delay(2000);
  }
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input"))'), 'email input');
  const submit = async () =>
    await evaluate(`(() => {
      const b = [...document.querySelectorAll('button')].find((x) => /sign in|continue|log in/i.test(x.textContent ?? ''));
      if (b) b.click();
      return Boolean(b);
    })()`);
  await evaluate(`(() => {
    const i = [...document.querySelectorAll('input')].find((x) => /email/i.test(x.placeholder ?? '')) ?? document.querySelector('input');
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, ${JSON.stringify(creds.email)});
    i.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await delay(800);
  await submit();
  await waitFor(async () => await evaluate('Boolean(document.querySelector("input[type=password]"))'), 'password field', 30000);
  await evaluate(`(() => {
    const i = document.querySelector('input[type=password]');
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, ${JSON.stringify(creds.password)});
    i.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await delay(800);
  await submit();
  await waitFor(async () => !(await evaluate('location.pathname')).startsWith('/welcome'), 'authenticated app', 90000);
  await delay(3000);
};

const seedPort = async () => {
  const creds = JSON.parse(process.env.NUDGE_CHAT_CREDS ?? 'null');
  if (!creds) throw new Error('NUDGE_CHAT_CREDS required for the port side');
  await session.goto(origin + '/');
  await waitFor(async () => await evaluate('Boolean(window.localStorage)'), 'storage');
  await session.storage({
    'nudge.token': creds.token,
    'nudge.workspaceId': creds.workspaceId ?? '',
    'nudge.serverUrl': origin,
    'nudge.theme': theme,
  });
  await delay(500);
};

const applyTheme = async () => {
  await cdp('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-color-scheme', value: theme }],
  });
  if (side !== 'ref') return { applied: null };
  const scheme = theme.toUpperCase();
  await session.storage({
    theme: { lightOrDarkMode: scheme, primaryMode: scheme },
    colorScheme: scheme,
  });
  await session.reload();
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'theme reload');
  await delay(4000);
  return await evaluate(`({
    rootScheme: document.documentElement.dataset.colorScheme ?? null,
    bodyScheme: document.body?.dataset?.colorScheme ?? null,
    bodyBg: getComputedStyle(document.body).backgroundColor,
    token: getComputedStyle(document.documentElement).getPropertyValue('--t-background-body').trim() || null,
    stored: localStorage.getItem('theme'),
  })`);
};

const contentReady = async () => {
  const surface = await evaluate('Boolean(document.querySelector(\'[data-page-surface="main"]\'))');
  if (!surface) return false;
  const text = await evaluate('(document.body?.innerText ?? "")');
  return text.includes('New chat') || text.includes('Untitled');
};

try {
  if (side === 'ref') await loginReference();
  else await seedPort();
  const themeState = await applyTheme();
  await guard();

  const result = { side, origin, theme, width, height, mode, themeState, routes: {} };
  for (const route of routes) {
    const slug = route.replace(/[^a-z0-9]+/gi, '_') || 'root';
    await session.goto(origin + route);
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'load ' + route, 45000);
    await waitFor(contentReady, 'rendered content for ' + route, 60000);
    await delay(mode === 'live' ? 2500 : 1200);
    const dom = await evaluate(domDump);
    const shot = (await session.tab.screenshot()).toString('base64');
    writeFileSync(`${outDir}/${slug}-${theme}.png`, Buffer.from(shot, 'base64'));
    writeFileSync(`${outDir}/${slug}-${theme}-dom.json`, JSON.stringify(dom, null, 1));
    result.routes[route] = {
      landedUrl: dom.url,
      landedPath: dom.pathname,
      nodeCount: dom.nodeCount,
      visibleCount: dom.visibleCount,
      text: dom.text.slice(0, 900),
    };
    writeFileSync(`${outDir}/wire-${slug}.json`, JSON.stringify({ wire, blocked }, null, 1));
  }
  writeFileSync(`${outDir}/summary-${theme}.json`, JSON.stringify(result, null, 1));
  console.log(JSON.stringify({ routes: result.routes, ops: wire.map((w) => w.operation?.name ?? w.operation?.kind), blocked: blocked.length }, null, 1));
} finally {
  await session.close();
}
