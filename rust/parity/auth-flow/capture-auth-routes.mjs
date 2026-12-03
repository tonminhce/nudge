import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const flag = (name, fallback) => {
  const hit = args.find((entry) => entry.startsWith(`--${name}=`));
  return hit ? hit.slice(name.length + 3) : fallback;
};
const has = (name) => args.includes(`--${name}`);

const side = flag('side', 'reference');
const state = flag('state', 'guest');
const theme = flag('theme', 'light');
const cdpPort = Number(flag('cdp', side === 'reference' ? 9471 : 9472));
const attach = has('attach');
const headed = has('headed');
const profileFlag = flag('profile', '');
const tokenPath = flag('token', '');
const landingOverride = flag('landing', '');
const settleMs = Number(flag('settle', '40000'));
const readyTimeoutMs = Number(flag('readyTimeout', '150000'));
const onlyRoutes = flag('routes', '').split(',').filter(Boolean);

if (!['guest', 'session'].includes(state)) throw new Error(`unknown --state=${state}`);
if (!['light', 'dark'].includes(theme)) throw new Error(`unknown --theme=${theme}`);

const origin =
  flag('origin', '') ||
  (side === 'reference'
    ? 'http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001'
    : 'http://127.0.0.1:3024');

const readSecretFile = (path) => {
  if (!path) return '';
  try {
    return readFileSync(path, 'utf8').trim();
  } catch {
    return '';
  }
};

const inviteHash =
  flag('invite-hash', '') || readSecretFile(flag('invite-hash-file', '/tmp/nudge-auth-invite.txt'));
const clientId =
  flag('client-id', '') || readSecretFile(flag('client-id-file', '/tmp/nudge-auth-client.txt'));
const verifyParams =
  flag('verify-params', '') || readSecretFile(flag('verify-params-file', '/tmp/nudge-auth-verify.txt'));
const resetToken =
  flag('reset-token', '') || readSecretFile(flag('reset-token-file', '/tmp/nudge-auth-reset.txt'));

const ROUTES = onlyRoutes.length
  ? onlyRoutes
  : Object.keys({
      'verify-email': 1, 'reset-password-token': 1, 'invite-hash': 1, 'workspace-activation': 1,
      'create/profile': 1, 'sync/emails': 1, 'invite-team': 1, 'book-call': 1, 'plan-required': 1,
      authorize: 1, 'getting-started': 1, dpa: 1,
    });

const BUNDLE_MARKERS = [
  'ActivateWorkspace',
  'First name can not be empty',
  'Invite your team',
];

const inspectBundle = () => {
  const dist = flag('dist', '') || join(HERE, '..', '..', 'crates', 'front-app', 'dist');
  if (!existsSync(dist)) return { dist, error: 'dist directory missing' };
  const names = readdirSync(dist).filter((name) => name.endsWith('.wasm'));
  if (!names.length) return { dist, error: 'no wasm asset in dist' };
  const wasm = join(dist, names[0]);
  const bytes = readFileSync(wasm);
  const ascii = bytes.toString('latin1');
  return {
    dist,
    wasmName: names[0],
    wasmBytes: bytes.length,
    wasmSha256: createHash('sha256').update(bytes).digest('hex').slice(0, 16),
    wasmMtime: statSync(wasm).mtime.toISOString(),
    markers: BUNDLE_MARKERS.map((marker) => ({ marker, present: ascii.includes(marker) })),
  };
};

const bundle = side === 'port' ? inspectBundle() : null;
if (side === 'port') {
  const absent = bundle?.markers?.filter((entry) => !entry.present) ?? [];
  if (!bundle?.markers || absent.length) {
    console.error(
      `port bundle ${bundle?.dist ?? 'unknown'} is not the batch N build — missing ` +
        `${absent.length ? absent.map((entry) => JSON.stringify(entry.marker)).join(', ') : bundle?.error ?? 'unreadable'}`,
    );
    process.exit(2);
  }
}

const SPEC = {
  'verify-email': {
    path: () => '/verify-email' + (verifyParams ? `?${verifyParams}` : '?email=parity@refhq.invalid&emailVerificationToken=00000000-0000-4000-8000-000000000000'),
    landed: '^/verify-email$',
    realParams: Boolean(verifyParams),
  },
  'reset-password-token': {
    path: () => '/reset-password/' + (resetToken || '00000000-0000-4000-8000-000000000000'),
    landed: '^/reset-password/[^/]+$',
    realParams: Boolean(resetToken),
  },
  'invite-hash': {
    path: () => '/invite/' + (inviteHash || '00000000-0000-4000-8000-000000000000'),
    landed: '^/invite/[^/]+$',
    realParams: Boolean(inviteHash),
  },
  'workspace-activation': { path: () => '/workspace-activation', landed: '^/workspace-activation$' },
  'create/profile': { path: () => '/create/profile', landed: '^/create/profile$' },
  'sync/emails': { path: () => '/sync/emails', landed: '^/sync/emails$' },
  'invite-team': { path: () => '/invite-team', landed: '^/invite-team$' },
  'book-call': { path: () => '/book-call', landed: '^/book-call$' },
  'plan-required': { path: () => '/plan-required', landed: '^/plan-required$' },
  authorize: {
    path: () =>
      '/authorize' + (clientId
        ? `?client_id=${clientId}&redirect_uri=https%3A%2F%2Fconnect.example.invalid%2Fcallback` +
          '&code_challenge=paritychallengeparitychallengeparitychalle123&code_challenge_method=S256&state=parity-state'
        : '?client_id=00000000-0000-4000-8000-000000000000&redirect_uri=https%3A%2F%2Fconnect.example.invalid%2Fcallback' +
          '&code_challenge=paritychallengeparitychallengeparitychalle123&code_challenge_method=S256&state=parity-state'),
    landed: '^/authorize$',
    realParams: Boolean(clientId),
  },
  'getting-started': { path: () => '/getting-started', landed: '^/getting-started$' },
  dpa: { path: () => '/dpa', landed: '^/dpa$', redirects: ['^/settings/legal/dpa$'] },
};

const GUEST_LANDING = '^/welcome$';

const STYLE_KEYS = [
  'display', 'position', 'flexDirection', 'alignItems', 'justifyContent', 'gap', 'rowGap', 'columnGap',
  'width', 'height', 'maxWidth', 'minWidth', 'padding', 'margin', 'border', 'borderWidth', 'borderColor',
  'borderRadius', 'color', 'backgroundColor', 'backgroundImage', 'boxShadow', 'opacity',
  'fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'textAlign', 'textTransform',
  'cursor', 'pointerEvents', 'overflow', 'zIndex', 'transform',
  'animationName', 'animationDuration', 'animationTimingFunction', 'animationDelay',
  'animationIterationCount', 'animationFillMode', 'animationPlayState',
  'transitionProperty', 'transitionDuration', 'transitionTimingFunction', 'transitionDelay',
];

const fingerprint = (value) => createHash('sha256').update(String(value)).digest('hex').slice(0, 8);

const redactPath = (url) => {
  const raw = String(url ?? '').split('#')[0];
  const path = raw.replace(/^(https?:)?\/\/[^/]+/, '') || '/';
  const [pathname, search = ''] = path.split('?');
  const cleanPath = pathname.replace(/\/(invite|reset-password)\/[^/]+$/, '/$1/<redacted>');
  const cleanSearch = search.replace(
    /(emailVerificationToken|passwordResetToken|loginToken|token|client_id|code_challenge|state|email)=([^&]*)/g,
    (_m, key, value) => `${key}=${value ? `<redacted#${fingerprint(value)}>` : ''}`,
  );
  return { path: cleanPath || '/', search: cleanSearch, hasQuery: Boolean(search) };
};

function resolveChromeBinary() {
  const candidates = [];
  if (process.env.CHROME_BIN) candidates.push(process.env.CHROME_BIN);
  const cacheRoot = join(process.env.HOME ?? '', '.cache', 'puppeteer', 'chrome');
  if (existsSync(cacheRoot)) {
    for (const entry of readdirSync(cacheRoot)) {
      candidates.push(join(cacheRoot, entry, 'chrome-mac-arm64', 'Google Chrome for Testing.app',
        'Contents', 'MacOS', 'Google Chrome for Testing'));
    }
  }
  const found = candidates.find((c) => c.startsWith('/') && existsSync(c));
  if (!found) throw new Error('CHROME_BIN does not point at a Chrome for Testing binary');
  if (found.includes('/Google Chrome.app')) throw new Error('refusing the production Chrome bundle');
  return found;
}

async function endpointAlive(port) {
  try {
    const res = await fetch(`http://127.0.0.1:${port}/json/version`);
    return res.ok ? res.json() : null;
  } catch {
    return null;
  }
}

async function allocatePort() {
  const srv = createServer();
  await new Promise((res, rej) => { srv.once('error', rej); srv.listen(0, '127.0.0.1', res); });
  const { port } = srv.address();
  await new Promise((res) => srv.close(res));
  return port;
}

async function openBrowser() {
  const alive = await endpointAlive(cdpPort);
  if (alive && attach) return { version: alive, spawned: null, attached: true };
  if (alive && !attach) {
    const port = await allocatePort();
    return spawnChrome(port);
  }
  return spawnChrome(cdpPort);
}

async function spawnChrome(port) {
  const profile = profileFlag;
  const dir = profile || await mkdtempProfile();
  const chrome = resolveChromeBinary();
  const proc = spawn(chrome, [
    ...(headed ? [] : ['--headless=new']),
    '--no-first-run', '--no-default-browser-check', '--disable-gpu', '--disable-dev-shm-usage',
    '--remote-allow-origins=*', `--remote-debugging-port=${port}`, `--user-data-dir=${dir}`,
    'about:blank',
  ], { stdio: 'ignore' });
  const version = await waitForEndpoint(port);
  return { version, spawned: proc, profileDir: dir };
}

async function mkdtempProfile() {
  const { mkdtemp } = await import('node:fs/promises');
  return mkdtemp(join(tmpdir(), 'nudge-auth-capture-'));
}

async function waitForEndpoint(port, timeoutMs = 40000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const alive = await endpointAlive(port);
    if (alive) return alive;
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error('CDP_UNAVAILABLE');
}

const { version, spawned, profileDir, attached } = await openBrowser();
const socket = new WebSocket(version.webSocketDebuggerUrl);
await new Promise((res, rej) => { socket.addEventListener('open', res, { once: true }); socket.addEventListener('error', rej, { once: true }); });

let nextId = 1;
const pending = new Map();
socket.addEventListener('message', (event) => {
  const msg = JSON.parse(event.data);
  if (msg.id && pending.has(msg.id)) {
    const { res, rej } = pending.get(msg.id);
    pending.delete(msg.id);
    msg.error ? rej(new Error(msg.error.message)) : res(msg.result);
  }
});
const browserSend = (method, params = {}) => new Promise((res, rej) => {
  const id = nextId++;
  pending.set(id, { res, rej });
  socket.send(JSON.stringify({ id, method, params }));
});

const { targetId } = await browserSend('Target.createTarget', { url: 'about:blank' });
const { sessionId } = await browserSend('Target.attachToTarget', { targetId, flatten: true });
const send = (method, params = {}) => new Promise((res, rej) => {
  const id = nextId++;
  pending.set(id, { res, rej });
  socket.send(JSON.stringify({ id, method, params, sessionId }));
});

await send('Page.enable');
await send('Runtime.enable');
await send('Network.enable');
await send('Emulation.setDeviceMetricsOverride', { width: 1440, height: 900, deviceScaleFactor: 2, mobile: false });
await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: theme }] });

const evaluate = async (expression) => {
  const out = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (out.exceptionDetails) throw new Error(out.exceptionDetails.exception?.description ?? out.exceptionDetails.text);
  return out.result.value;
};
const goto = (url) => send('Page.navigate', { url });
const settle = (ms) => new Promise((r) => setTimeout(r, ms));
const wait = async (predicate, timeoutMs = 20000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await evaluate(`Boolean(${predicate})`).catch(() => false)) return true;
    await settle(250);
  }
  return false;
};

const authProbeExpr =
  '(() => { const cookie = /(^|;\\s*)(accessToken|refreshToken|token)=/.test(document.cookie);' +
  "const storage = Object.keys(localStorage).filter((k) => /token|auth|nudge\\./i.test(k));" +
  'return JSON.stringify({ cookie, storageKeys: storage.length, storageNames: storage.map((k) => k.replace(/[^a-z.]/gi, "").slice(0, 24)) }); })()';

const authProbe = async () => JSON.parse(await evaluate(authProbeExpr));

const READY_PREDICATE = `(() => {
  const text = (document.body?.innerText ?? '').trim();
  if (text.length < 3) return false;
  const painted = [...document.querySelectorAll('h1, h2, h3, button, input, a, p')].some((node) => {
    const style = getComputedStyle(node);
    if (style.display === 'none' || style.visibility === 'hidden' || Number(style.opacity) === 0) return false;
    const rect = node.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0;
  });
  return painted;
})()`;

const waitReady = async (timeoutMs) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(`Boolean(${READY_PREDICATE})`).catch(() => false)) return Date.now() - started;
    await settle(500);
  }
  return null;
};

const settleUntilStable = async (timeoutMs) => {
  const deadline = Date.now() + timeoutMs;
  let previous = -1;
  let stable = 0;
  while (Date.now() < deadline) {
    const count = Number(await evaluate('document.querySelectorAll("*").length').catch(() => 0));
    if (count > 40 && count === previous) stable += 1;
    else stable = 0;
    previous = count;
    if (stable >= 3) return count;
    await settle(700);
  }
  return previous;
};

const establishState = async () => {
  if (state === 'guest') {
    await send('Network.clearBrowserCookies');
    await goto(origin + '/welcome');
    await waitReady(readyTimeoutMs);
    await evaluate('try { localStorage.clear(); sessionStorage.clear(); } catch (e) {} true;').catch(() => {});
    await goto(origin + '/welcome');
    await waitReady(readyTimeoutMs);
    await settleUntilStable(15000);
    const probe = await authProbe();
    if (probe.cookie || probe.storageKeys > 0) {
      return { mode: 'guest', confirmed: false, ...probe };
    }
    return { mode: 'guest', confirmed: true, ...probe };
  }

  const seeded = tokenPath && existsSync(tokenPath) ? JSON.parse(readFileSync(tokenPath, 'utf8')) : null;
  await goto(origin + '/welcome');
  await waitReady(readyTimeoutMs);
  if (seeded && side === 'port') {
    await evaluate(`(() => {
      localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)});
      localStorage.setItem('nudge.workspaceId', ${JSON.stringify(seeded.workspaceId ?? '')});
      localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)});
      return true;
    })()`);
  }
  if (seeded && side === 'reference') {
    await evaluate(`(() => {
      document.cookie = 'accessToken=' + ${JSON.stringify(seeded.token ?? seeded.accessToken)} + '; path=/; max-age=1800';
      if (${JSON.stringify(seeded.refreshToken ?? '')}) {
        document.cookie = 'refreshToken=' + ${JSON.stringify(seeded.refreshToken)} + '; path=/; max-age=3600';
      }
      return true;
    })()`);
  }
  await goto(origin + '/');
  await waitReady(readyTimeoutMs);
  await settleUntilStable(25000);
  const probe = await authProbe();
  const landedFromRoot = await evaluate('location.pathname');
  const signedIn = !/^\/(welcome|signin|verify|sign-up)$/.test(landedFromRoot);
  return { mode: seeded ? 'seeded' : 'profile-session', confirmed: signedIn, landedFromRoot, ...probe };
};

const resolveLanding = async (sessionInfo) =>
  landingOverride || sessionInfo.landedFromRoot || (await evaluate('location.pathname'));

const PROBE = `(() => {
  const STYLE_KEYS = ${JSON.stringify(STYLE_KEYS)};
  const ownText = (node) => [...node.childNodes].filter((c) => c.nodeType === 3)
    .map((c) => c.textContent).join('').replace(/\\s+/g, ' ').trim();
  const isVisible = (node) => {
    const s = getComputedStyle(node);
    if (s.display === 'none' || s.visibility === 'hidden' || Number(s.opacity) === 0) return false;
    const r = node.getBoundingClientRect();
    return r.width > 0 && r.height > 0;
  };
  const box = (node) => {
    const r = node.getBoundingClientRect();
    return { x: +r.x.toFixed(2), y: +r.y.toFixed(2), w: +r.width.toFixed(2), h: +r.height.toFixed(2) };
  };
  const pick = (node) => {
    const s = getComputedStyle(node);
    const out = {};
    for (const key of STYLE_KEYS) out[key] = s[key];
    return out;
  };
  const describe = (node) => node && node.nodeType === 1 ? {
    tag: node.tagName.toLowerCase(),
    cls: (typeof node.className === 'string' ? node.className : node.className?.baseVal ?? '')
      .split(/\\s+/).filter(Boolean).slice(0, 4).join(' '),
    role: node.getAttribute ? node.getAttribute('role') : null,
    text: ownText(node),
    fullText: (node.textContent ?? '').replace(/\\s+/g, ' ').trim().slice(0, 120),
    box: box(node),
    style: pick(node),
  } : null;

  const elements = [];
  let budget = 0;
  const walk = (node, depth) => {
    if (node.nodeType !== 1 || budget > 1400) return;
    if (!isVisible(node)) return;
    budget += 1;
    elements.push(Object.assign(describe(node), { depth, index: elements.length }));
    for (const child of node.children) walk(child, depth + 1);
  };
  walk(document.body, 0);

  const clickables = [...document.querySelectorAll('button, a[role="button"], input[type="submit"], input[type="button"]')]
    .filter(isVisible);
  const paintedCtas = clickables.filter((node) => {
    const bg = getComputedStyle(node).backgroundColor;
    return bg && bg !== 'rgba(0, 0, 0, 0)' && bg !== 'transparent';
  });
  const linkCtas = [...document.querySelectorAll('a')].filter((node) => {
    if (!isVisible(node)) return false;
    const bg = getComputedStyle(node).backgroundColor;
    return bg && bg !== 'rgba(0, 0, 0, 0)' && bg !== 'transparent';
  });
  const primary = paintedCtas.at(-1) ?? clickables.at(-1) ?? linkCtas.at(0) ?? null;

  let headingNode = [...document.querySelectorAll('h1, h2, h3')].filter(isVisible)[0] ?? null;
  if (!headingNode) {
    const candidates = [...document.querySelectorAll('div, span, p, label')]
      .filter((node) => isVisible(node) && ownText(node).length > 3)
      .filter((node) => ![...node.children].some((child) => ownText(child).length > 3))
      .map((node) => ({ node, size: parseFloat(getComputedStyle(node).fontSize) || 0, top: node.getBoundingClientRect().y }))
      .sort((a, b) => b.size - a.size || a.top - b.top);
    headingNode = candidates.length ? candidates[0].node : null;
  }

  let cardNode = null;
  if (headingNode) {
    let node = headingNode.parentElement;
    while (node && node !== document.documentElement) {
      const s = getComputedStyle(node);
      const r = node.getBoundingClientRect();
      const paints = (s.backgroundColor && s.backgroundColor !== 'rgba(0, 0, 0, 0)') ||
        (s.backgroundImage && s.backgroundImage !== 'none') ||
        (s.borderWidth && s.borderWidth !== '0px') ||
        (s.boxShadow && s.boxShadow !== 'none');
      if (paints && r.width >= 240 && r.height >= 120) { cardNode = node; break; }
      node = node.parentElement;
    }
    if (!cardNode) cardNode = document.querySelector('main') ?? document.body.firstElementChild;
  }

  const animations = (document.getAnimations ? document.getAnimations() : []).map((a) => {
    const t = a.effect?.getTiming?.() ?? {};
    const target = a.effect?.target ?? null;
    return {
      name: a.animationName ?? a.id ?? null,
      state: a.playState ?? null,
      duration: t.duration ?? null,
      easing: t.easing ?? null,
      delay: t.delay ?? null,
      iterations: t.iterations ?? null,
      fill: t.fill ?? null,
      targetTag: target?.tagName ? target.tagName.toLowerCase() : null,
      targetText: target ? ownText(target).slice(0, 40) : null,
    };
  });

  const body = getComputedStyle(document.body);
  const rootEl = document.body.firstElementChild;
  return JSON.stringify({
    finalUrl: location.href,
    title: document.title,
    nodeCount: document.querySelectorAll('*').length,
    text: document.body.innerText.replace(/\\n{2,}/g, '\\n').trim(),
    elements,
    roles: { heading: describe(headingNode), primaryCta: describe(primary), card: describe(cardNode) },
    animations,
    theme: {
      bodyBackground: body.backgroundColor,
      bodyColor: body.color,
      rootBackground: rootEl ? getComputedStyle(rootEl).backgroundColor : null,
      ctaBackground: primary ? getComputedStyle(primary).backgroundColor : null,
      colorScheme: body.colorScheme,
    },
  });
})()`;

const sessionInfo = await establishState();
const landingPath = state === 'guest' ? '/welcome' : await resolveLanding(sessionInfo);

if (has('login') && state === 'session') {
  if (!headed) {
    console.error('login handoff needs --headed so the credential window is visible');
    socket.close();
    process.exit(2);
  }
  const budgetMs = Number(flag('login-timeout', '1200')) * 1000;
  const startedAt = Date.now();
  let probe = sessionInfo;
  let landed = landingPath;
  const signedInHere = (p, l) => Boolean((p.cookie || p.storageKeys > 0) && !/^\/(welcome|signin|verify|sign-up)$/.test(l || ''));
  await goto(origin + '/signin');
  console.log(`LOGIN_WAIT side=${side} url=${origin}/signin budgetSec=${Math.round(budgetMs / 1000)} — type the credentials in that window, this process only polls`);
  while (!signedInHere(probe, landed) && Date.now() - startedAt < budgetMs) {
    await settle(3000);
    probe = await authProbe().catch(() => probe);
    landed = await evaluate('location.pathname').catch(() => landed);
  }
  const confirmed = signedInHere(probe, landed);
  writeFileSync(
    join(HERE, `login-${side}.json`),
    JSON.stringify({
      at: new Date().toISOString(), side, origin, confirmed,
      landedPath: landed, cookieTokens: Boolean(probe.cookie), storageKeys: probe.storageKeys ?? 0,
      profile: profileFlag || profileDir || 'temp', waitedMs: Date.now() - startedAt,
    }, null, 1),
  );
  console.log(
    `LOGIN_WAIT side=${side} confirmed=${confirmed} landed=${landed} ` +
    `cookies=${Boolean(probe.cookie)} storageKeys=${probe.storageKeys ?? 0} ` +
    `profile=${profileFlag || profileDir || 'temp'} browserLeftOpen=${spawned ? 'yes' : 'attached'}`,
  );
  socket.close();
  process.exit(confirmed ? 0 : 3);
}

console.log(
  `side=${side} state=${state} theme=${theme} origin=${origin}\n` +
  `  session=${sessionInfo.mode} confirmed=${sessionInfo.confirmed} landing=${landingPath}\n` +
  `  invite=${inviteHash ? 'real' : 'junk'} client_id=${clientId ? 'real' : 'junk'} ` +
  `verify=${verifyParams ? 'real' : 'junk'} reset=${resetToken ? 'real' : 'junk'} ` +
  `profile=${profileDir || profileFlag || 'temp'}`,
);

const rows = [];
for (const route of ROUTES) {
  const spec = SPEC[route];
  if (!spec) { console.log(`${side} ${route} UNKNOWN_ROUTE`); continue; }
  const target = origin + spec.path();
  await goto(target);
  const readyMs = await waitReady(readyTimeoutMs);
  const settledCount = await settleUntilStable(settleMs);
  await settle(700);

  const dump = JSON.parse(await evaluate(PROBE));
  const landed = redactPath(dump.finalUrl);
  const onPage = new RegExp(spec.landed).test(landed.path);
  const declaredRedirects = [
    ...(state === 'guest' ? [GUEST_LANDING] : []),
    ...(spec.redirects ?? []),
    ...(state === 'session' && landingPath ? [`^${landingPath.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}$`] : []),
  ];
  const onDeclaredRedirect = !onPage && declaredRedirects.some((p) => new RegExp(p).test(landed.path));

  let verdict;
  let reason = null;
  if (readyMs == null) {
    verdict = 'unproven';
    reason = `no painted content within ${readyTimeoutMs}ms`;
  } else if (!sessionInfo.confirmed && state === 'session') {
    verdict = 'unproven';
    reason = 'no verified session on this side';
  } else if (onPage) {
    verdict = 'page';
  } else if (onDeclaredRedirect) {
    verdict = 'redirect-contract';
    reason = `landed on ${landed.path}`;
  } else {
    verdict = 'unproven';
    reason = `landed on ${landed.path}, expected ${spec.landed}`;
  }

  const suffix = `${side}-${state}-${theme}`;
  const directory = join(HERE, route);
  mkdirSync(directory, { recursive: true });

  const payload = {
    schemaVersion: 2,
    side, state, theme, route, verdict, reason,
    requested: { path: redactPath(target).path, search: redactPath(target).search },
    landed,
    expectedLandedPattern: spec.landed,
    declaredRedirects,
    paramsAreReal: spec.realParams ?? null,
    bundle,
    session: {
      mode: sessionInfo.mode, confirmed: sessionInfo.confirmed,
      cookieTokens: sessionInfo.cookie, storageKeys: sessionInfo.storageKeys,
      landingPath: state === 'guest' ? null : landingPath,
    },
    dom: {
      nodeCount: dump.nodeCount, title: dump.title, text: dump.text,
      elements: dump.elements, animations: dump.animations, theme: dump.theme,
    },
    roles: dump.roles,
    capture: {
      viewport: { width: 1440, height: 900 },
      settledNodeCount: settledCount,
      readyMs,
      requestedFingerprint: fingerprint(redactPath(target).path + redactPath(target).search),
      landedFingerprint: fingerprint(landed.path + landed.search),
    },
  };
  writeFileSync(join(directory, `${suffix}.json`), JSON.stringify(payload, null, 1));
  writeFileSync(join(directory, `${suffix}.png`), await screenshot());

  const heading = dump.roles.heading?.text ?? '';
  const cta = dump.roles.primaryCta?.text ?? '';
  console.log(
    `${side} ${route.padEnd(21)} ${verdict.toUpperCase().padEnd(17)} ` +
      `landed=${landed.path.padEnd(26)} nodes=${String(dump.nodeCount).padStart(4)} ` +
      `h1=${JSON.stringify(heading.slice(0, 30))} cta=${JSON.stringify(cta.slice(0, 22))}` +
      (reason ? ` /* ${reason} */` : ''),
  );
  rows.push({ route, verdict, landed: landed.path, nodes: dump.nodeCount, reason });
}

async function screenshot() {
  const { data } = await send('Page.captureScreenshot', { format: 'png' });
  return Buffer.from(data, 'base64');
}

await send('Page.navigate', { url: 'about:blank' }).catch(() => {});
try { await browserSend('Target.closeTarget', { targetId }); } catch {}
if (attached) {
  socket.close();
} else if (spawned) {
  try { spawned.kill('SIGTERM'); } catch {}
  socket.close();
} else {
  await send('Browser.close').catch(() => {});
  socket.close();
}

writeFileSync(
  join(HERE, `census-${side}-${state}-${theme}.json`),
  JSON.stringify({ generatedAt: new Date().toISOString(), side, state, theme, origin, landingPath, session: sessionInfo, rows }, null, 1),
);
console.log(`census -> census-${side}-${state}-${theme}.json`);
