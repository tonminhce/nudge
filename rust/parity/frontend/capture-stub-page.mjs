import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const MODE = process.env.PARITY_MODE ?? 'reference';
const ORIGIN = process.env.PARITY_ORIGIN ?? 'http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001';
const TOKEN_PATH = process.env.PARITY_TOKEN
  ?? (MODE === 'reference' ? '/tmp/nudge-stub-ref-token.json' : '/tmp/nudge-stub-port-token.json');
const WORKSPACE_ID = process.env.PARITY_WORKSPACE ?? '';
const ROUTES = process.env.PARITY_ROUTES_FILE
  ? JSON.parse(readFileSync(resolve(process.env.PARITY_ROUTES_FILE), 'utf8'))
  : JSON.parse(process.env.PARITY_ROUTES ?? '[{"name":"workflows","path":"/workflows"}]');
const OUT_DIR = resolve(HERE, process.env.PARITY_OUT ?? 'workflows');
const ROOT = process.env.PARITY_ROOT ?? 'body';
const SETTLE_MS = Number(process.env.PARITY_SETTLE ?? 6000);
const THEME = process.env.PARITY_THEME ?? 'light';
const CDP_PORT = Number(process.env.PARITY_CDP_PORT ?? 9371);

const tokenFile = JSON.parse(readFileSync(TOKEN_PATH, 'utf8'));
const token = tokenFile.token ?? tokenFile.accessToken;
const WORKSPACE_ID_RESOLVED = WORKSPACE_ID || tokenFile.workspaceId || '';

const STYLE_KEYS = [
  'display', 'position', 'inset', 'top', 'left', 'zIndex', 'flexDirection', 'alignItems',
  'justifyContent', 'gap', 'rowGap', 'columnGap', 'gridTemplateColumns', 'width', 'height',
  'minWidth', 'minHeight', 'maxWidth', 'maxHeight', 'padding', 'margin', 'border',
  'borderTop', 'borderBottom', 'borderLeft', 'borderRight', 'borderRadius', 'outline',
  'color', 'backgroundColor', 'backgroundImage', 'boxShadow', 'fontFamily', 'fontSize',
  'fontWeight', 'lineHeight', 'letterSpacing', 'textAlign', 'whiteSpace', 'overflow',
  'overflowX', 'overflowY', 'opacity', 'transform', 'cursor', 'pointerEvents', 'boxSizing',
  'transitionProperty', 'transitionDuration', 'transitionTimingFunction', 'animationName',
  'animationDuration', 'animationTimingFunction', 'verticalAlign', 'textOverflow', 'userSelect',
];

const walker = (rootSelector) => `(() => {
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
  const pathOf = (node, parts) => parts.join(' > ');
  const structure = [];
  const styles = [];
  const walk = (node, depth, parts, index) => {
    const tag = node.tagName.toLowerCase();
    const classes = [...node.classList].filter((token) => !/^sc-/.test(token));
    const attrs = {};
    for (const attribute of node.attributes) {
      if (['class', 'style'].includes(attribute.name)) continue;
      if (attribute.value.length > 160) continue;
      attrs[attribute.name] = attribute.value;
    }
    const ownText = [...node.childNodes]
      .filter((child) => child.nodeType === 3)
      .map((child) => clean(child.textContent))
      .filter(Boolean)
      .join(' ');
    const selectorName = classes.length ? tag + '.' + classes.slice(0, 3).join('.') : tag;
    const nextParts = [...parts, selectorName + '[' + index + ']'];
    const computed = getComputedStyle(node);
    const entry = {
      depth,
      path: pathOf(node, nextParts),
      tag,
      classes: [...node.classList],
      attrs,
      text: ownText.slice(0, 200),
      box: box(node),
      visible: box(node).width > 0 && box(node).height > 0,
    };
    structure.push(entry);
    styles.push({
      path: entry.path,
      tag,
      classes: entry.classes,
      box: entry.box,
      styles: Object.fromEntries(keys.map((key) => [key, computed[key]])),
    });
    let childIndex = 0;
    for (const child of node.children) {
      if (child.tagName === 'STYLE' || child.tagName === 'SCRIPT') continue;
      walk(child, depth + 1, nextParts, childIndex);
      childIndex += 1;
    }
  };
  const root = document.querySelector(${JSON.stringify(rootSelector)});
  if (root) walk(root, 0, [], 0);
  return {
    url: location.href,
    title: document.title,
    viewport: { width: innerWidth, height: innerHeight },
    shell: clean(document.body.innerText).slice(0, 4000),
    structure,
    styles,
  };
})()`;

const interactive = `(() => {
  const clean = (text) => (text ?? '').replace(/\\s+/g, ' ').trim();
  const nodes = [...document.querySelectorAll('a[href], button, [role=button], input, textarea, select, [role=tab], [role=menuitem]')];
  return nodes.slice(0, 200).map((node) => {
    const rect = node.getBoundingClientRect();
    return {
      tag: node.tagName.toLowerCase(),
      role: node.getAttribute('role') ?? undefined,
      type: node.getAttribute('type') ?? undefined,
      text: clean(node.textContent).slice(0, 120),
      aria: node.getAttribute('aria-label') ?? undefined,
      placeholder: node.getAttribute('placeholder') ?? undefined,
      href: node.getAttribute('href') ?? undefined,
      disabled: node.disabled ?? node.getAttribute('aria-disabled') ?? undefined,
      visible: rect.width > 0 && rect.height > 0,
      box: { x: +rect.x.toFixed(1), y: +rect.y.toFixed(1), width: +rect.width.toFixed(1), height: +rect.height.toFixed(1) },
    };
  });
})()`;

const session = await openSession({
  port: CDP_PORT,
  width: Number(process.env.PARITY_WIDTH ?? 1440),
  height: Number(process.env.PARITY_HEIGHT ?? 900),
});

await session.cdp('Emulation.setEmulatedMedia', {
  features: [{ name: 'prefers-color-scheme', value: THEME }],
});

const requests = [];
session.onMessage((message) => {
  if (message.method === 'Network.requestWillBeSent') {
    const request = message.params.request;
    const url = request.url ?? '';
    if (!/\/graphql|\/metadata|\/rest|\/auth/.test(url)) return;
    if (/\.(js|css|woff|png|svg|json)$/.test(url)) return;
    requests.push({
      method: request.method,
      url,
      postData: request.postData?.slice(0, 20000) ?? null,
    });
  }
});

const wait = async (predicate, label, timeoutMs = 60000) => {
  if (!(await session.wait(predicate, timeoutMs))) throw new Error(`TIMEOUT ${label}`);
};

const seed = async () => {
  await session.evaluate(`(() => {
    document.cookie = 'accessToken=' + ${JSON.stringify(token)} + '; path=/; max-age=3600';
    return true;
  })()`);
  const entries =
    MODE === 'nudge'
      ? { 'nudge.token': token, 'nudge.workspaceId': WORKSPACE_ID_RESOLVED, 'nudge.theme': THEME }
      : {
          theme: JSON.stringify({
            lightOrDarkMode: THEME.toUpperCase(),
            primaryMode: THEME.toUpperCase(),
          }),
          colorScheme: THEME.toUpperCase(),
        };
  await session.storage(entries).catch(() => {});
};

const hasShell = async (timeoutMs) =>
  Boolean(await session
    .wait(MODE === 'nudge'
      ? 'Boolean(document.querySelector(".workspace-shell, nav, aside"))'
      : 'Boolean(document.querySelector("nav, aside, [class*=sidebar], [class*=SideBar]"))', timeoutMs)
    .catch(() => false));

const clickByText = async (matcher, tags = 'button, a, div, span, p') =>
  session.evaluate(`(() => {
    const pattern = new RegExp(${JSON.stringify(matcher)}, 'i');
    const node = [...document.querySelectorAll(${JSON.stringify(tags)})]
      .filter((el) => pattern.test((el.textContent ?? '').trim()))
      .sort((a, b) => a.children.length - b.children.length)[0];
    if (!node) return false;
    node.click();
    return true;
  })()`);

const continueLogin = async () => {
  await session.goto(`${ORIGIN}/welcome`);
  await wait('document.readyState === "complete"', 'welcome load');
  await session.settle(4000);
  await clickByText('^continue$|^sign in$');
  await session.settle(6000);
  return hasShell(15000);
};

const formLogin = async (creds) => {
  await session.goto(`${ORIGIN}/welcome`);
  await wait('Boolean(document.querySelector("input"))', 'email input', 60000);
  await session.evaluate(`(() => {
    const set = (node, value) => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(node, value);
      node.dispatchEvent(new Event('input', { bubbles: true }));
    };
    const email = [...document.querySelectorAll('input')].find((input) => /email/i.test(input.placeholder ?? '') || input.type === 'email') ?? document.querySelector('input');
    set(email, ${JSON.stringify(creds.email)});
    return true;
  })()`);
  await clickByText('^continue$|^next$');
  await wait('Boolean(document.querySelector("input[type=password]"))', 'password input', 60000);
  await session.evaluate(`(() => {
    const node = document.querySelector('input[type=password]');
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(node, ${JSON.stringify(creds.password)});
    node.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  })()`);
  await session.settle(1000);
  await clickByText('^sign in$|^log in$');
  return hasShell(90000);
};

const login = async () => {
  await session.goto(`${ORIGIN}/`);
  await wait('document.readyState === "complete"', 'origin load');
  await session.settle(2000);
  await seed();
  if (MODE === 'nudge') {
    if (await hasShell(20000)) return true;
    await session.goto(`${ORIGIN}/welcome`);
    await session.settle(3000);
    await seed();
    if (await hasShell(60000)) return true;
    await session.goto(`${ORIGIN}/`);
    await session.settle(4000);
    return hasShell(60000);
  }
  if (await continueLogin()) return true;
  console.log('continue handshake failed, using the form login');
  const creds = JSON.parse(readFileSync(process.env.PARITY_CREDS ?? '/tmp/nudge-ref-creds.json', 'utf8'));
  return formLogin(creds);
};

mkdirSync(OUT_DIR, { recursive: true });
const summary = [];

if (process.env.PARITY_LOGGED_OUT === '1') {
  console.log('logged-out sweep: no login handshake');
} else if (!(await login())) throw new Error('LOGIN_FAILED');

for (const route of ROUTES) {
  const before = requests.length;
  await session.goto(`${ORIGIN}${route.path}`);
  await wait('document.readyState === "complete"', `${route.name} load`);
  await session.settle(SETTLE_MS);
  const captured = await session.evaluate(walker(ROOT));
  const nodes = await session.evaluate(interactive);
  const routeRequests = requests.slice(before);
  const png = await session.tab.screenshot();
  const target = route.group ? resolve(OUT_DIR, route.group) : OUT_DIR;
  mkdirSync(target, { recursive: true });
  const suffix = THEME === 'light' && !route.name.endsWith('-light') ? '-light' : '';
  const prefix = `${MODE}-${route.name}${suffix}`;
  writeFileSync(resolve(target, `${prefix}-dom.json`), JSON.stringify({
    url: captured.url,
    title: captured.title,
    viewport: captured.viewport,
    shellText: captured.shell,
    structure: captured.structure,
  }, null, 1));
  writeFileSync(resolve(target, `${prefix}-styles.json`), JSON.stringify(captured.styles, null, 1));
  writeFileSync(resolve(target, `${prefix}-interactive.json`), JSON.stringify(nodes, null, 1));
  writeFileSync(resolve(target, `${prefix}-requests.json`), JSON.stringify(routeRequests, null, 1));
  writeFileSync(resolve(target, `${prefix}.png`), png);
  summary.push({
    route: route.path,
    url: captured.url,
    nodes: captured.structure.length,
    interactive: nodes.length,
    requests: routeRequests.length,
    title: captured.title,
  });
  console.log(JSON.stringify(summary.at(-1)));
}

writeFileSync(resolve(OUT_DIR, `${MODE}-summary.json`), JSON.stringify(summary, null, 1));
await session.close().catch(() => {});
console.log('captured ->', OUT_DIR);
