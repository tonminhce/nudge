import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { openSession, captureSurface } from '../../tools/ui-parity-cdp.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));

const args = process.argv.slice(2);
const flag = (name, fallback) => {
  const hit = args.find((entry) => entry.startsWith(`--${name}=`));
  return hit ? hit.slice(name.length + 3) : fallback;
};

const side = flag('side', 'reference');
const routes = flag('routes', '').split(',').filter(Boolean);
const tokenPath = flag('token', '');
const authed = flag('auth', '0') === '1';
const login = flag('login', '0') === '1';
const credsPath = flag('creds', '/tmp/nudge-ref-creds.json');
const tag = flag('tag', '');
const settleMs = Number(flag('settle', '45000'));
const cdpPort = Number(flag('cdp', side === 'reference' ? 9471 : 9472));

const ROUTES = routes.length
  ? routes
  : [
      'verify-email',
      'reset-password-token',
      'invite-hash',
      'workspace-activation',
      'create/profile',
      'sync/emails',
      'invite-team',
      'book-call',
      'plan-required',
      'authorize',
      'getting-started',
      'dpa',
    ];

const PATHS = {
  'verify-email': '/verify-email',
  'reset-password-token': '/reset-password/00000000-0000-4000-8000-000000000000',
  'invite-hash': '/invite/00000000-0000-4000-8000-000000000000',
  'workspace-activation': '/workspace-activation',
  'create/profile': '/create/profile',
  'sync/emails': '/sync/emails',
  'invite-team': '/invite-team',
  'book-call': '/book-call',
  'plan-required': '/plan-required',
  authorize: '/authorize',
  'getting-started': '/getting-started',
  dpa: '/dpa',
};

const readIfPresent = (path) => {
  try {
    return readFileSync(path, 'utf8').trim();
  } catch {
    return '';
  }
};

const inviteHash = flag('invite-hash', '') || readIfPresent(flag('invite-hash-file', ''));
const clientId = flag('client-id', '') || readIfPresent(flag('client-id-file', ''));
const verifyParams = flag(
  'verify-params',
  'email=nobody@example.invalid&emailVerificationToken=00000000-0000-4000-8000-000000000000',
);

const urlFor = (route) => {
  if (route === 'invite-hash' && inviteHash) return `/invite/${inviteHash}`;
  if (route === 'verify-email') return `/verify-email?${verifyParams}`;
  if (route === 'authorize' && clientId) {
    return (
      '/authorize?client_id=' + clientId +
      '&redirect_uri=https%3A%2F%2Fconnect.example.invalid%2Fcallback' +
      '&code_challenge=paritychallengeparitychallengeparitychalle123' +
      '&code_challenge_method=S256&state=parity-state'
    );
  }
  return PATHS[route];
};

const STYLE_KEYS = [
  'display', 'position', 'flexDirection', 'alignItems', 'justifyContent', 'gap',
  'width', 'height', 'maxWidth', 'minWidth', 'padding', 'margin', 'border',
  'borderRadius', 'color', 'backgroundColor', 'background', 'boxShadow', 'opacity',
  'fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'textAlign',
  'textTransform', 'cursor', 'pointerEvents', 'overflow', 'transition', 'transitionDuration',
];

const SURFACE_SELECTORS = {
  body: 'body',
  main: 'main',
  heading: 'h1',
  subheading: 'h2',
  text: 'p',
  form: 'form',
  field: 'input',
  button: 'button',
  link: 'a',
  label: 'label',
};

const session = await openSession({ port: cdpPort });
await session.cdp('Emulation.setEmulatedMedia', {
  features: [{ name: 'prefers-color-scheme', value: 'light' }],
});

const origin =
  flag('origin', '') ||
  (side === 'reference' ? 'http://127.0.0.1:3001' : 'http://127.0.0.1:3024');

if (authed && tokenPath) {
  const seeded = JSON.parse((await import('node:fs')).readFileSync(tokenPath, 'utf8'));
  await session.goto(origin + '/welcome');
  await session.wait('Boolean(document.body)', 30000);
  const entries =
    side === 'reference'
      ? {}
      : {
          'nudge.token': seeded.token,
          'nudge.workspaceId': seeded.workspaceId ?? '',
          'nudge.serverUrl': origin,
          'nudge.theme': 'light',
        };
  await session.storage(entries);
}

if (login) {
  const { readFileSync } = await import('node:fs');
  const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
  await session.goto(origin + '/welcome');
  await session.wait('Boolean(document.querySelector(\'input[type="email"], input\'))', 45000);
  await session.settle(1200);
  await session.fill('input', creds.email);
  await session.settle(400);
  await session.click('button[type="submit"], button');
  const hasPassword = await session.wait('Boolean(document.querySelector(\'input[type="password"]\'))', 20000);
  if (hasPassword) {
    await session.fill('input[type="password"]', creds.password);
    await session.settle(400);
    await session.click('button[type="submit"], button');
  }
  const landed = await session.wait(
    'Boolean(!location.pathname.startsWith("/welcome"))',
    40000,
  );
  console.log(`login side=${side} passwordStep=${hasPassword} landed=${landed}`);
  await session.settle(2500);
}

const countProbe = 'document.querySelectorAll("*").length';

const settleUntilStable = async (timeoutMs) => {
  const deadline = Date.now() + timeoutMs;
  let previous = -1;
  let stable = 0;
  while (Date.now() < deadline) {
    const count = Number(await session.evaluate(countProbe).catch(() => 0));
    if (count > 40 && count === previous) stable += 1;
    else stable = 0;
    previous = count;
    if (stable >= 3) return count;
    await session.settle(1000);
  }
  return previous;
};

const results = [];
for (const route of ROUTES) {
  const target = origin + urlFor(route);
  const before = { route, target };
  await session.goto(target);
  const mounted = await session.wait(
    'Boolean(document.body && document.body.childElementCount > 0)',
    45000,
  );
  const settledCount = await settleUntilStable(settleMs);
  await session.settle(1200);
  const dump = await session.evaluate(`(() => {
    const STYLE_KEYS = ${JSON.stringify(STYLE_KEYS)};
    const visible = (node) => {
      const style = getComputedStyle(node);
      if (style.display === 'none' || style.visibility === 'hidden') return false;
      if (Number(style.opacity) === 0) return false;
      const rect = node.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0;
    };
    const ownText = (node) => [...node.childNodes]
      .filter((child) => child.nodeType === 3)
      .map((child) => child.textContent)
      .join('')
      .replace(/\\s+/g, ' ')
      .trim();
    const elements = [];
    let index = 0;
    const walk = (node, depth) => {
      if (node.nodeType !== 1 || index > 900) return;
      const rect = node.getBoundingClientRect();
      if (visible(node)) {
        const style = getComputedStyle(node);
        const picked = {};
        for (const key of STYLE_KEYS) picked[key] = style[key];
        elements.push({
          index: index++,
          depth,
          tag: node.tagName.toLowerCase(),
          cls: (typeof node.className === 'string' ? node.className : node.className?.baseVal ?? '')
            .split(/\s+/)
            .filter(Boolean)
            .slice(0, 4)
            .join(' '),
          type: node.getAttribute('type') ?? null,
          role: node.getAttribute('role') ?? null,
          placeholder: node.getAttribute('placeholder') ?? null,
          disabled: node.disabled === true || node.getAttribute('aria-disabled') === 'true',
          text: ownText(node),
          box: { x: +rect.x.toFixed(2), y: +rect.y.toFixed(2), w: +rect.width.toFixed(2), h: +rect.height.toFixed(2) },
          style: picked,
        });
        for (const child of node.children) walk(child, depth + 1);
      }
    };
    walk(document.body, 0);
    const animations = (document.getAnimations ? document.getAnimations() : []).map((a) => ({
      name: a.animationName ?? null,
      state: a.playState,
      duration: a.effect?.getTiming?.().duration ?? null,
      easing: a.effect?.getTiming?.().easing ?? null,
    }));
    return JSON.stringify({
      finalUrl: location.href,
      title: document.title,
      nodeCount: document.querySelectorAll('*').length,
      text: document.body.innerText.replace(/\\n{2,}/g, '\\n').trim(),
      elements,
      animations,
      rootClass: document.body.firstElementChild?.className ?? null,
      bodyBackground: getComputedStyle(document.body).backgroundColor,
      bodyFont: getComputedStyle(document.body).fontFamily,
    });
  })()`);
  const parsed = JSON.parse(dump);
  const surface = await captureSurface(session.tab, SURFACE_SELECTORS, {
    screenshot: false,
    settleMs: 0,
  });
  const shot = await session.tab.screenshot();
  const directory = join(HERE, route);
  mkdirSync(directory, { recursive: true });
  const payload = {
    side,
    route,
    requestedUrl: target,
    mounted,
    capture: {
      requested: before.target,
      viewport: { width: session.width, height: session.height },
      settledNodeCount: settledCount,
    },
    dom: parsed,
    surface: { document: surface.document, selectors: surface.selectors },
  };
  delete payload.surface.screenshot;
  writeFileSync(join(directory, `${side}${tag}.json`), JSON.stringify(payload, null, 1));
  writeFileSync(join(directory, `${side}${tag}.png`), shot);
  const heading = parsed.elements.filter((entry) => /^h[1-3]$/.test(entry.tag)).map((entry) => entry.text);
  console.log(
    `${side} ${route.padEnd(22)} nodes=${String(parsed.nodeCount).padStart(5)} ` +
      `finalUrl=${parsed.finalUrl.replace(origin, '')} h=${JSON.stringify(heading)}`,
  );
  results.push({ route, nodes: parsed.nodeCount, finalUrl: parsed.finalUrl, heading });
}

await session.close().catch(() => {});
writeFileSync(join(HERE, `census-${side}.json`), JSON.stringify(results, null, 1));
