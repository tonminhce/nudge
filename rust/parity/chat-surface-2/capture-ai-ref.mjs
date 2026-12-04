import { mkdirSync, writeFileSync } from 'node:fs';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).map((arg) => {
    const i = arg.indexOf('=');
    return i < 0 ? [arg, '1'] : [arg.slice(0, i).replace(/^--/, ''), arg.slice(i + 1)];
  }),
);

const origin = (args.origin ?? 'http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001').replace(/\/$/, '');
const theme = args.theme ?? 'light';
const width = Number(args.width ?? 1440);
const height = Number(args.height ?? 900);
const outDir = args.out ?? '/tmp/cs2-ref';
const routes = (args.routes ?? '/chat').split(',').filter((r) => r && r !== '-');
const tabLabels = (args.tabs ?? '').split(',').filter(Boolean);
const tabRoot = args.tabRoot ?? '/settings/ai';
const states = (args.states ?? 'idle,hover,focus,active').split(',');
const maxTargets = Number(args.maxTargets ?? 24);
const typeProbe = args.type === '1';
const login = args.login !== '0';
const label = args.label ?? 'main';
const side = args.side ?? 'reference';
mkdirSync(outDir, { recursive: true });

const creds = JSON.parse(process.env.NUDGE_CHAT_CREDS ?? 'null');
if (login && !creds) throw new Error('NUDGE_CHAT_CREDS required for the reference login');

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const waitFor = async (cond, label, timeoutMs = 45000) => {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try {
      if (await cond()) return true;
    } catch {}
    await delay(200);
  }
  throw new Error('timed out waiting for ' + label);
};

const STYLE_KEYS = [
  'color', 'backgroundColor', 'fill', 'stroke', 'strokeWidth', 'opacity', 'cursor',
  'fontSize', 'fontWeight', 'lineHeight', 'borderRadius', 'borderTopWidth', 'borderTopColor',
  'boxShadow', 'outlineColor', 'outlineWidth', 'outlineStyle', 'transform', 'display',
  'transitionProperty', 'transitionDuration', 'transitionTimingFunction',
  'animationName', 'animationDuration', 'animationTimingFunction',
  'width', 'height', 'minHeight', 'paddingTop', 'paddingLeft', 'gap',
];

const session = await openSession({ width, height });
const { evaluate, cdp, onMessage } = session;

const wire = [];
const blocked = [];
const netlog = [];
const docs = [];
const inflight = new Map();
// The operation documents a dependency row has to cite verbatim (name, arguments, selection).
const docOps = (args.docOps ?? '').split(',').filter(Boolean);

onMessage(async (message) => {
  if (message.method === 'Network.requestWillBeSent') {
    const req = message.params.request;
    if (/\/(metadata|graphql)/.test(req.url) && req.method === 'POST') {
      inflight.set(req.requestId, { url: req.url, postData: req.postData ?? '' });
    }
  }
  if (message.method === 'Network.responseReceived') {
    const entry = inflight.get(message.params.requestId);
    if (entry) entry.status = message.params.response.status;
  }
  if (message.method === 'Network.loadingFinished') {
    const entry = inflight.get(message.params.requestId);
    if (!entry || entry.response !== undefined) return;
    try {
      entry.response = (await session.responseBody(message.params.requestId)).slice(0, 6000);
    } catch (error) {
      entry.response = '<unavailable: ' + error.message + '>';
    }
    entry.operationName = (() => {
      try {
        const p = JSON.parse(entry.postData ?? '{}');
        return p.operationName ?? (p.query ?? '').match(/\b(?:query|mutation|subscription)\s+([A-Za-z0-9_]+)/)?.[1] ?? null;
      } catch {
        return null;
      }
    })();
    netlog.push(entry);
  }
  if (message.method === 'Fetch.requestPaused') {
    const { requestId, request } = message.params;
    let kind = 'query';
    let operationName = null;
    let roots = [];
    let parsedDoc = null;
    try {
      const parsed = JSON.parse(request.postData ?? '{}');
      parsedDoc = parsed;
      const doc = parsed.query ?? '';
      operationName = parsed.operationName ?? doc.match(/\b(?:query|mutation|subscription)\s+([A-Za-z0-9_]+)/)?.[1] ?? null;
      kind = doc.match(/\b(query|mutation|subscription)\b/)?.[1] ?? 'query';
      roots = [...doc.matchAll(/(?:^|[{,\s])([a-zA-Z][A-Za-z0-9_]*)\s*(?:\(|\{|\[)/g)].map((m) => m[1]).slice(0, 10);
    } catch {}
    const record = { url: request.url, kind, operationName, roots };
    if (kind === 'mutation') {
      blocked.push({ ...record, head: (request.postData ?? '').slice(0, 240) });
      await cdp('Fetch.failRequest', { requestId, errorReason: 'Aborted' }).catch(() => {});
      return;
    }
    if (!wire.some((w) => w.operationName === operationName && w.kind === kind)) wire.push(record);
    if (docOps.includes(operationName) && !docs.some((d) => d.operationName === operationName)) {
      docs.push({
        url: request.url,
        kind,
        operationName,
        document: (parsedDoc?.query ?? '').slice(0, 6000),
        variables: parsedDoc?.variables ?? null,
        extensions: parsedDoc?.extensions ?? null,
      });
    }
    await cdp('Fetch.continueRequest', { requestId }).catch(() => {});
  }
});

const guardMutations = async () => {
  await cdp('Fetch.enable', {
    patterns: [
      { urlPattern: '*metadata*', requestMethod: 'POST' },
      { urlPattern: '*graphql*', requestMethod: 'POST' },
    ],
  });
};

const domDump = `(() => {
  const keep = ${JSON.stringify(STYLE_KEYS)};
  const px = (n) => Math.round(n * 100) / 100;
  const nodes = [];
  let index = 0;
  const walk = (el, depth, parent) => {
    const myIndex = index++;
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    const ownText = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(' ');
    nodes.push({
      i: myIndex,
      depth,
      parent,
      tag: el.tagName.toLowerCase(),
      cls: (el.getAttribute('class') ?? '').slice(0, 140),
      attrs: Object.fromEntries([...el.attributes]
        .filter((a) => /^(data-|aria-)/.test(a.name) || ['role','type','href','placeholder','disabled','contenteditable','fill','stroke','d','viewBox','tabindex','name'].includes(a.name))
        .map((a) => [a.name, a.value.slice(0, 80)])),
      text: ownText.slice(0, 160) || null,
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
    hash: location.hash,
    title: document.title,
    rootScheme: document.documentElement.dataset.colorScheme ?? null,
    bodyBg: getComputedStyle(document.body).backgroundColor,
    nodeCount: nodes.length,
    visibleCount: nodes.filter((n) => n.vis).length,
    skeletonCount: document.querySelectorAll('[class*=skeleton i], [data-skeleton], [aria-busy=true]').length,
    text: (document.body?.innerText ?? '').slice(0, 5000),
    nodes,
    localStorage: Object.keys(localStorage).map((k) =>
      /token/i.test(k) ? k + '=<redacted>' : k + '=' + String(localStorage.getItem(k)).slice(0, 24)),
  };
})();`;

const INTERACTIVE = "button, a[role='button'], [role='button'], [contenteditable='true'], textarea, input";

const listTargets = `(() => {
  const main = document.querySelector('[data-page-surface="main"]');
  const out = [];
  [...document.querySelectorAll(${JSON.stringify(INTERACTIVE)})].forEach((el, i) => {
    const r = el.getBoundingClientRect();
    if (!(r.width > 0 && r.height > 0)) return;
    out.push({
      i,
      tag: el.tagName.toLowerCase(),
      cls: (el.getAttribute('class') ?? '').slice(0, 90),
      label: (el.textContent ?? el.getAttribute('aria-label') ?? el.getAttribute('placeholder') ?? '').trim().slice(0, 40),
      w: Math.round(r.width),
      h: Math.round(r.height),
      x: Math.round(r.x),
      y: Math.round(r.y),
      inMain: Boolean(main && main.contains(el)),
    });
  });
  out.sort((a, b) => (b.inMain ? 1 : 0) - (a.inMain ? 1 : 0) || a.i - b.i);
  return JSON.stringify(out.slice(0, ${maxTargets}));
})();`;

const resolveIndex = (t, consumed) => `(() => {
  const want = ${JSON.stringify({ cls: t.cls, label: t.label, w: t.w, h: t.h, x: t.x, y: t.y })};
  const used = ${JSON.stringify(consumed)};
  const shape = (el) => ({
    cls: (el.getAttribute('class') ?? '').slice(0, 90),
    label: (el.textContent ?? el.getAttribute('aria-label') ?? el.getAttribute('placeholder') ?? '').trim().slice(0, 40),
    w: Math.round(el.getBoundingClientRect().width),
    h: Math.round(el.getBoundingClientRect().height),
    x: Math.round(el.getBoundingClientRect().x),
    y: Math.round(el.getBoundingClientRect().y),
  });
  const sameShape = (a, b) => a.cls === b.cls && a.label === b.label && a.w === b.w && a.h === b.h;
  const els = [...document.querySelectorAll(${JSON.stringify(INTERACTIVE)})];
  let exact = -1;
  let loose = -1;
  for (let i = 0; i < els.length; i += 1) {
    const r = els[i].getBoundingClientRect();
    if (!(r.width > 0 && r.height > 0)) continue;
    const s = shape(els[i]);
    if (!sameShape(s, want)) continue;
    if (used.some((u) => sameShape(u, s))) continue;
    if (Math.abs(s.x - want.x) <= 2 && Math.abs(s.y - want.y) <= 2) { exact = i; break; }
    if (loose < 0) loose = i;
  }
  return JSON.stringify({ i: exact >= 0 ? exact : loose, how: exact >= 0 ? 'exact' : loose >= 0 ? 'loose' : 'none' });
})();`;

const probeExpr = (i) => `document.querySelectorAll(${JSON.stringify(INTERACTIVE)})[${i}]`;

const styleOfTarget = (i) => `(() => {
  const el = ${probeExpr(i)};
  if (!el) return null;
  const s = getComputedStyle(el);
  const r = el.getBoundingClientRect();
  const svg = el.querySelector('svg');
  const shapes = svg ? [...svg.querySelectorAll('path,circle,rect,g')].slice(0, 6) : [];
  return {
    expr: ${JSON.stringify(probeExpr(i))},
    tag: el.tagName.toLowerCase(),
    label: (el.textContent ?? el.getAttribute('aria-label') ?? '').trim().slice(0, 40),
    rect: [Math.round(r.x * 100) / 100, Math.round(r.y * 100) / 100, Math.round(r.width * 100) / 100, Math.round(r.height * 100) / 100],
    attrs: Object.fromEntries([...el.attributes].filter((a) => /^(data-|aria-)/.test(a.name) || ['disabled','type','contenteditable','class'].includes(a.name)).map((a) => [a.name, a.value.slice(0, 140)])),
    disabled: el.disabled ?? el.getAttribute('aria-disabled') ?? null,
    style: Object.fromEntries(${JSON.stringify(STYLE_KEYS)}.map((p) => [p, s[p]])),
    svgAttrs: svg ? Object.fromEntries([...svg.attributes].map((a) => [a.name, a.value.slice(0, 60)])) : null,
    iconColor: svg ? getComputedStyle(svg).color : null,
    iconFill: svg ? getComputedStyle(svg).fill : null,
    pathFills: shapes.map((p) => ({ tag: p.tagName, fill: getComputedStyle(p).fill, stroke: getComputedStyle(p).stroke, opacity: getComputedStyle(p).opacity, anim: getComputedStyle(p).animationName })),
    focused: document.activeElement === el,
  };
})();`;

const buttonSnap = `(() => {
  return [...document.querySelectorAll('button')].map((el) => {
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    const svg = el.querySelector('svg');
    return {
      label: (el.textContent ?? '').trim().slice(0, 40),
      cls: (el.getAttribute('class') ?? '').slice(0, 120),
      attrs: Object.fromEntries([...el.attributes].filter((a) => /^(data-|aria-)/.test(a.name)).map((a) => [a.name, a.value])),
      disabled: el.disabled ?? el.getAttribute('aria-disabled') ?? null,
      rect: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)],
      color: s.color, bg: s.backgroundColor, opacity: s.opacity, cursor: s.cursor,
      borderColor: s.borderTopColor, boxShadow: s.boxShadow,
      transition: [s.transitionProperty, s.transitionDuration, s.transitionTimingFunction],
      iconColor: svg ? getComputedStyle(svg).color : null,
    };
  });
})();`;

const loginReference = async () => {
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
  const scheme = theme.toUpperCase();
  if (side === 'port') await session.storage({ 'nudge.theme': theme });
  else await session.storage({ theme: { lightOrDarkMode: scheme, primaryMode: scheme }, colorScheme: scheme });
  await session.reload();
  await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'theme reload');
  await delay(3500);
  return await evaluate(`({
    rootScheme: document.documentElement.dataset.colorScheme ?? null,
    rootTheme: document.documentElement.dataset.theme ?? null,
    bodyBg: getComputedStyle(document.body).backgroundColor,
    stored: localStorage.getItem('theme'),
    storedNudge: localStorage.getItem('nudge.theme'),
  })`);
};

const settleProbe = async () => {
  const first = await evaluate('document.querySelectorAll("body *").length');
  await delay(700);
  const second = await evaluate('document.querySelectorAll("body *").length');
  const surface = await evaluate('Boolean(document.querySelector(\'[data-page-surface="main"]\'))');
  return { surface, first, second };
};

const pointOf = (i) => `(() => {
  const el = ${probeExpr(i)};
  if (!el) return null;
  const r = el.getBoundingClientRect();
  return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
})()`;

const clipShot = async (i, path) => {
  const box = await evaluate(`(() => {
    const el = ${probeExpr(i)};
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return JSON.stringify({ x: r.x, y: r.y, width: r.width, height: r.height });
  })()`);
  if (!box) return null;
  const clip = JSON.parse(box);
  const { data } = await cdp('Page.captureScreenshot', { format: 'png', clip: { ...clip, scale: 2 } });
  writeFileSync(path, Buffer.from(data, 'base64'));
  return clip;
};

const moveAway = () => cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 4, y: 4, button: 'none' }).catch(() => {});

const pressEscape = async () => {
  for (const type of ['keyDown', 'keyUp']) {
    await cdp('Input.dispatchKeyEvent', {
      type,
      key: 'Escape',
      code: 'Escape',
      windowsVirtualKeyCode: 27,
      nativeVirtualKeyCode: 27,
    }).catch(() => {});
  }
  await moveAway();
  await delay(300);
};

const namedOn = args.named === '1';
const NAMED = (args.namedSel ?? '').split(';;').filter(Boolean).map((pair) => {
  const i = pair.indexOf('=');
  return { name: pair.slice(0, i), sel: pair.slice(i + 1) };
});
const DEFAULT_NAMED = [
  ['composer-add', '[aria-label="Add files, records or skills"]'],
  ['composer-dictation', '[aria-label="Start dictation"]'],
  ['composer-context', '[aria-label^="Context and usage"]'],
  ['composer-tier', '[aria-label="Fast"]'],
  ['composer-send', '[aria-label="Send message"]'],
  ['composer-editor', '[data-page-surface="main"] [contenteditable="true"]'],
  ['greeting-h2', '[data-page-surface="main"] h2'],
  ['provider-banner', '[data-status="error"]'],
  ['chip-workflow', 'text:Create a workflow'],
  ['chip-record', 'text:Create a record'],
  ['chip-what-i-can-do', 'text:See what I can do'],
  ['new-chat', 'text:New chat'],
  ['header-home', 'a[role="button"][aria-label="Home"]'],
  ['header-close', 'button[aria-label="Close"]'],
  ['header-command-menu', '[data-testid="page-header-side-panel-button"]'],
  ['nav-search', 'button[aria-label="Search"]'],
  ['nav-collapse', 'button[aria-label="Collapse sidebar"]'],
  ['nav-home', 'button[aria-label="Home"]'],
  ['nav-settings', 'button[aria-label="Settings"]'],
];

const accessor = (sel) => (sel.startsWith('text:')
  ? `[...document.querySelectorAll(${JSON.stringify(INTERACTIVE)})].find((el) => ((el.textContent ?? el.getAttribute('aria-label') ?? '').trim().startsWith(${JSON.stringify(sel.slice(5))})))`
  : `document.querySelector(${JSON.stringify(sel)})`);

const styleOfExpr = (expr) => `(() => {
  const el = ${expr};
  if (!el) return null;
  const s = getComputedStyle(el);
  const r = el.getBoundingClientRect();
  const svg = el.querySelector('svg');
  const shapes = svg ? [...svg.querySelectorAll('path,circle,rect,g')].slice(0, 6) : [];
  return {
    url: location.pathname + location.search + location.hash,
    tag: el.tagName.toLowerCase(),
    cls: (el.getAttribute('class') ?? '').slice(0, 120),
    label: (el.textContent ?? el.getAttribute('aria-label') ?? '').trim().slice(0, 60),
    rect: [Math.round(r.x * 100) / 100, Math.round(r.y * 100) / 100, Math.round(r.width * 100) / 100, Math.round(r.height * 100) / 100],
    attrs: Object.fromEntries([...el.attributes].filter((a) => /^(data-|aria-)/.test(a.name) || ['disabled', 'contenteditable'].includes(a.name)).map((a) => [a.name, a.value.slice(0, 140)])),
    disabled: el.disabled ?? el.getAttribute('aria-disabled') ?? null,
    style: Object.fromEntries(${JSON.stringify(STYLE_KEYS)}.map((p) => [p, s[p]])),
    iconColor: svg ? getComputedStyle(svg).color : null,
    iconFill: svg ? getComputedStyle(svg).fill : null,
    iconStroke: svg ? getComputedStyle(svg).stroke : null,
    pathFills: shapes.map((p) => ({ tag: p.tagName, fill: getComputedStyle(p).fill, stroke: getComputedStyle(p).stroke, opacity: getComputedStyle(p).opacity, anim: getComputedStyle(p).animationName })),
    focused: document.activeElement === el,
  };
})();`;

const pointOfExpr = (expr) => `(() => {
  const el = ${expr};
  if (!el) return null;
  const r = el.getBoundingClientRect();
  return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
})()`;

const clipShotExpr = async (expr, path) => {
  const box = await evaluate(`(() => {
    const el = ${expr};
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return JSON.stringify({ x: r.x, y: r.y, width: r.width, height: r.height });
  })()`);
  if (!box) return null;
  const clip = JSON.parse(box);
  if (!(clip.width > 0 && clip.height > 0)) return null;
  const { data } = await cdp('Page.captureScreenshot', { format: 'png', clip: { ...clip, scale: 2 } });
  writeFileSync(path, Buffer.from(data, 'base64'));
  return clip;
};

const diffStates = (rec) => {
  const base = rec.states.idle ?? {};
  const baseStyle = base.style ?? {};
  const baseIcon = [base.iconColor, base.iconFill, JSON.stringify(base.pathFills)];
  const changed = {};
  for (const [state, snap] of Object.entries(rec.states)) {
    if (state === 'idle' || !snap) continue;
    const diff = {};
    for (const [k, v] of Object.entries(snap.style ?? {})) {
      if (baseStyle[k] !== v) diff[k] = [baseStyle[k], v];
    }
    if (snap.iconColor !== baseIcon[0]) diff.iconColor = [baseIcon[0], snap.iconColor];
    if (snap.iconFill !== baseIcon[1]) diff.iconFill = [baseIcon[1], snap.iconFill];
    if (JSON.stringify(snap.pathFills) !== baseIcon[2]) diff.pathFills = [baseIcon[2], snap.pathFills];
    if (snap.focused !== base.focused) diff.focused = [base.focused, snap.focused];
    if (Object.keys(diff).length) changed[state] = diff;
  }
  return changed;
};

const namedPass = async (slug) => {
  const specs = NAMED.length ? NAMED : DEFAULT_NAMED;
  const table = [];
  for (const spec of specs) {
    const [name, sel] = Array.isArray(spec) ? spec : [spec.name, spec.sel];
    const expr = accessor(sel);
    const idle = await evaluate(styleOfExpr(expr));
    if (!idle) {
      table.push({ name, sel, found: false });
      continue;
    }
    const point = JSON.parse(await evaluate(pointOfExpr(expr)));
    const rec = { name, sel, found: true, states: { idle }, rect: idle.rect };
    for (const state of states) {
      if (state === 'idle') continue;
      if (!point) continue;
      if (state === 'hover' || state === 'active') {
        await cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y, button: 'none' }).catch(() => {});
      }
      if (state === 'focus') await evaluate(`${expr}?.focus?.()`).catch(() => {});
      if (state === 'active') {
        await cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', buttons: 1, clickCount: 1 }).catch(() => {});
      }
      await delay(300);
      rec.states[state] = await evaluate(styleOfExpr(expr));
      if (state === 'active') {
        await cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x, y: point.y, button: 'left', buttons: 0, clickCount: 1 }).catch(() => {});
        await delay(250);
        await pressEscape();
      }
      if (state === 'hover') {
        await clipShotExpr(expr, `${outDir}/${slug}-${name}-hover-${theme}.png`).catch(() => {});
      }
    }
    await evaluate(`${expr}?.blur?.()`).catch(() => {});
    await pressEscape();
    rec.changed = diffStates(rec);
    rec.nav = Object.entries(rec.states)
      .filter(([, snap]) => snap && snap.url !== rec.states.idle?.url)
      .map(([state, snap]) => [state, snap.url]);
    table.push(rec);
  }
  writeFileSync(`${outDir}/${slug}-named-${theme}.json`, JSON.stringify(table, null, 1));
  return table.map((r) => ({ name: r.name, sel: r.sel, found: r.found, changed: Object.keys(r.changed ?? {}) }));
};

const summary = { origin, theme, width, height, states, routes: {} };

try {
  if (login) await (side === 'port' ? seedPort() : loginReference());
  summary.themeState = await applyTheme();
  await guardMutations();

  for (const route of routes) {
    const slug = route.replace(/[^a-z0-9]+/gi, '_') || 'root';
    const entry = { requested: route };

    if (route.includes('#')) {
      await session.goto('about:blank');
      await delay(200);
    }
    await session.goto(origin + route);
    const loadingSamples = [];
    const t0 = Date.now();
    let elapsed = 0;
    for (const at of [120, 400, 900, 1800, 3500]) {
      await delay(Math.max(0, at - elapsed));
      elapsed = at;
      const snap = await evaluate(`({
        url: location.href,
        ready: document.readyState,
        nodes: document.querySelectorAll("body *").length,
        surface: Boolean(document.querySelector('[data-page-surface="main"]')),
        skeleton: document.querySelectorAll("[class*=skeleton i], [data-skeleton], [aria-busy=true]").length,
        spinner: document.querySelectorAll("[class*=ring i], [class*=spin i], [class*=loading i], svg[class*=animate i]").length,
        text: (document.body?.innerText ?? '').slice(0, 260),
      })`);
      loadingSamples.push({ atMs: at, realMs: Date.now() - t0, ...snap });
      writeFileSync(`${outDir}/${slug}-load${at}-${theme}.png`, await session.tab.screenshot());
    }
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'load ' + route, 45000);
    entry.settled = await settleProbe();
    await delay(1200);
    const dom = await evaluate(domDump);
    writeFileSync(`${outDir}/${slug}-${theme}-dom.json`, JSON.stringify(dom, null, 1));
    writeFileSync(`${outDir}/${slug}-${theme}.png`, await session.tab.screenshot());

    entry.landedUrl = dom.url;
    entry.landedPath = dom.pathname + dom.search + dom.hash;
    entry.title = dom.title;
    entry.nodeCount = dom.nodeCount;
    entry.visibleCount = dom.visibleCount;
    entry.skeletonCount = dom.skeletonCount;
    entry.loadingSamples = loadingSamples;
    entry.textHead = dom.text.slice(0, 600);

    const targets = JSON.parse(await evaluate(listTargets));
    entry.stateTargets = targets.map((t) => ({ i: t.i, tag: t.tag, label: t.label, cls: t.cls }));
    writeFileSync(`${outDir}/${slug}-targets-${theme}.json`, JSON.stringify(targets, null, 1));

    const stateTable = [];
    const consumed = [];
    for (const t of targets) {
      const match = JSON.parse(await evaluate(resolveIndex(t, consumed)));
      if (match.i < 0) {
        stateTable.push({ i: t.i, tag: t.tag, label: t.label, cls: t.cls, inMain: t.inMain, skipped: 'no-live-match' });
        continue;
      }
      const idx = match.i;
      consumed.push({ cls: t.cls, label: t.label, w: t.w, h: t.h, x: t.x, y: t.y });
      const pointJson = await evaluate(pointOf(idx));
      if (!pointJson) continue;
      const { x, y } = JSON.parse(pointJson);
      const rec = { i: t.i, liveIndex: idx, match: match.how, tag: t.tag, label: t.label, inMain: t.inMain, states: {} };
      await moveAway();
      await delay(200);
      for (const state of states) {
        if (state === 'hover' || state === 'active') {
          await cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none' }).catch(() => {});
        }
        if (state === 'focus') {
          await evaluate(`${probeExpr(idx)}?.focus?.()`).catch(() => {});
        }
        if (state === 'active') {
          await cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 }).catch(() => {});
        }
        await delay(280);
        rec.states[state] = await evaluate(styleOfTarget(idx));
        if (state === 'active') {
          await cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 }).catch(() => {});
          await delay(250);
          await pressEscape();
        }
        if (state === 'hover') {
          await clipShot(idx, `${outDir}/${slug}-t${t.i}-hover-${theme}.png`).catch(() => {});
        }
      }
      await evaluate(`${probeExpr(idx)}?.blur?.()`).catch(() => {});
      await moveAway();
      await delay(150);
      const base = rec.states.idle?.style ?? {};
      const baseIcon = [rec.states.idle?.iconColor, rec.states.idle?.iconFill, JSON.stringify(rec.states.idle?.pathFills)];
      const changed = {};
      for (const [state, snap] of Object.entries(rec.states)) {
        if (state === 'idle' || !snap) continue;
        const diff = {};
        for (const [k, v] of Object.entries(snap.style ?? {})) {
          if (base[k] !== v) diff[k] = [base[k], v];
        }
        if (snap.iconColor !== baseIcon[0]) diff.iconColor = [baseIcon[0], snap.iconColor];
        if (snap.iconFill !== baseIcon[1]) diff.iconFill = [baseIcon[1], snap.iconFill];
        if (JSON.stringify(snap.pathFills) !== baseIcon[2]) diff.pathFills = [baseIcon[2], snap.pathFills];
        if (snap.focused !== rec.states.idle?.focused) diff.focused = [rec.states.idle?.focused, snap.focused];
        if (Object.keys(diff).length) changed[state] = diff;
      }
      rec.changed = changed;
      rec.drift = (rec.states.idle?.label ?? '').trim() !== (t.label ?? '').trim();
      stateTable.push(rec);
    }
    writeFileSync(`${outDir}/${slug}-states-${theme}.json`, JSON.stringify(stateTable, null, 1));
    entry.stateDeltas = stateTable
      .map((r) => {
        const styleChanged = {};
        for (const [state, diff] of Object.entries(r.changed ?? {})) {
          const kept = Object.fromEntries(Object.entries(diff).filter(([k]) => k !== 'focused'));
          if (Object.keys(kept).length) styleChanged[state] = kept;
        }
        return {
          i: r.i,
          tag: r.tag,
          label: r.label,
          liveLabel: r.states?.idle?.label ?? null,
          inMain: r.inMain ?? null,
          drift: r.drift ?? false,
          styleChanged,
        };
      })
      .filter((r) => Object.keys(r.styleChanged).length);
    entry.transitions = stateTable
      .map((r) => ({ i: r.i, label: r.label, t: r.states?.idle?.style?.transitionDuration, tf: r.states?.idle?.style?.transitionTimingFunction, tp: r.states?.idle?.style?.transitionProperty }))
      .filter((r) => r.t && r.t !== '0s');

    if (namedOn) entry.namedStates = await namedPass(slug);

    if (args.rules === '1') {
      // The composer's state rules (enabled vs disabled) are only readable from the stylesheet,
      // because neither half has a configured provider, so no live run can put the control into
      // its enabled state. Tokens come from the element itself, so the hashed reference classes and
      // the port's .chat-* hooks are resolved by the same code path.
      entry.composerRules = JSON.parse(await evaluate(`(() => {
        const wanted = {
          send: '[aria-label="Send message"]',
          tier: '[aria-label="Fast"]',
          editor: "[contenteditable='true']",
          queue: '.ProseMirror',
        };
        const flat = (rules, into) => {
          const out = into ?? [];
          for (const rule of rules) {
            const keyframes = rule.type === 7 || rule.constructor?.name === 'CSSKeyframesRule';
            if (!keyframes && rule.cssRules && rule.cssRules.length) {
              flat(rule.cssRules, out);
            } else if (!keyframes && rule.styleSheet && rule.styleSheet.cssRules) {
              try { flat(rule.styleSheet.cssRules, out); } catch { /* cross-origin import */ }
            } else if (rule.selectorText) {
              out.push(rule);
            }
          }
          return out;
        };
        const sheets = [];
        for (const sheet of document.styleSheets) {
          let rules = null;
          try { rules = sheet.cssRules; } catch { continue; }
          if (rules) sheets.push(flat(rules));
        }
        const buckets = {};
        for (const [name, sel] of Object.entries(wanted)) {
          const el = document.querySelector(sel);
          if (!el) { buckets[name] = { tokens: [], rules: [], total: 0 }; continue; }
          const list = [...el.classList].filter((token) => token.length > 3);
          const out = [];
          for (const rules of sheets) {
            for (const rule of rules) {
              if (rule.type !== 1) continue;
              const text = rule.selectorText ?? '';
              if (!list.some((token) => text.includes(token))) continue;
              out.push({ selector: text.slice(0, 240), css: (rule.cssText ?? '').slice(0, 620) });
            }
          }
          // The .tiptap group carries the whole editor stylesheet; keep the state-bearing rules,
          // which is what the enabled/disabled and focus legs need.
          const scored = out.filter((r) => /disabled|focus|hover|active|placeholder|empty|caret|selection/.test(r.selector));
          buckets[name] = {
            tokens: list,
            total: out.length,
            stateful: scored.length,
            rules: [...scored, ...out.filter((r) => !scored.includes(r))].slice(0, 40),
          };
        }
        return JSON.stringify(buckets);
      })()`));
      writeFileSync(`${outDir}/composer-rules-${theme}.json`, JSON.stringify(entry.composerRules, null, 1));
      // The two composer buttons carry their state appearance through a [disabled] attribute rule on
      // the reference and through static class rules on the port, so the ENABLED look cannot be read
      // from a live page on either half (no provider configured). Enumerate every rule whose selector
      // targets the button element itself, state suffix stripped, which is the only way to compare the
      // enabled appearance two-sided without triggering a real run.
      entry.composerButtonRules = JSON.parse(await evaluate(`(() => {
        const wanted = {
          send: '[aria-label="Send message"]',
          tier: '[aria-label="Fast"]',
          add: '[aria-label="Add files, records or skills"]',
        };
        const flat = (rules, into) => {
          const out = into ?? [];
          for (const rule of rules) {
            const keyframes = rule.type === 7 || rule.constructor?.name === 'CSSKeyframesRule';
            if (!keyframes && rule.cssRules && rule.cssRules.length) {
              flat(rule.cssRules, out);
            } else if (!keyframes && rule.styleSheet && rule.styleSheet.cssRules) {
              try { flat(rule.styleSheet.cssRules, out); } catch { /* cross-origin import */ }
            } else if (rule.selectorText) {
              out.push(rule);
            }
          }
          return out;
        };
        const sheets = [];
        for (const sheet of document.styleSheets) {
          let rules = null;
          try { rules = sheet.cssRules; } catch { continue; }
          if (rules) sheets.push(flat(rules));
        }
        // State suffixes are cut with indexOf/includes rather than a bracket regex: the source is a
        // template literal that Runtime.evaluate re-parses, so escaped brackets lose a level here.
        const cuts = [':hover', ':active', ':focus', ':focus-visible', ':disabled', ':enabled',
          '::before', '::after', '::placeholder', '[disabled', '[data-disabled', '[aria-disabled', '[readonly'];
        const strip = (sel) => {
          let s = (sel ?? '').trim();
          for (const cut of cuts) {
            const i = s.indexOf(cut);
            if (i >= 0) s = s.slice(0, i);
          }
          return s.trim();
        };
        const statefulOf = (sel) => cuts.some((cut) => sel.includes(cut));
        const compound = (sel) => !sel || sel.includes(' ') || sel.includes('>') || sel.includes('+') || sel.includes('~');
        const buckets = {};
        for (const [name, sel] of Object.entries(wanted)) {
          const el = document.querySelector(sel);
          if (!el) { buckets[name] = { present: false, rules: [], computed: null }; continue; }
          const hits = [];
          for (const rules of sheets) {
            for (const rule of rules) {
              if (rule.type !== 1) continue;
              const text = rule.selectorText ?? '';
              const parts = text.split(',').map((p) => strip(p));
              const simple = parts.filter((p) => !compound(p));
              if (!simple.length) continue;
              let match = false;
              for (const part of simple) {
                try { if (el.matches(part)) { match = true; break; } } catch { /* unsupported selector */ }
              }
              if (match) {
                hits.push({ selector: text.slice(0, 200), stateful: statefulOf(text), css: (rule.cssText ?? '').slice(0, 420) });
              }
            }
          }
          const s = getComputedStyle(el);
          buckets[name] = {
            present: true,
            attrs: Object.fromEntries([...el.attributes].map((a) => [a.name, a.value.slice(0, 60)])),
            computed: {
              backgroundColor: s.backgroundColor, color: s.color, opacity: s.opacity,
              cursor: s.cursor, borderRadius: s.borderTopLeftRadius, width: s.width, height: s.height,
              border: s.borderTopWidth + ' ' + s.borderTopStyle + ' ' + s.borderTopColor,
            },
            rules: hits,
          };
        }
        return JSON.stringify(buckets);
      })()`));
      writeFileSync(`${outDir}/composer-buttons-${theme}.json`, JSON.stringify(entry.composerButtonRules, null, 1));
    }

    if (args.keyframes === '1') {
      entry.keyframes = JSON.parse(await evaluate(`(() => {
        const all = [];
        for (const sheet of document.styleSheets) {
          let rules;
          try { rules = sheet.cssRules; } catch { continue; }
          if (!rules) continue;
          for (const rule of rules) {
            if (rule.type === 7 || rule.constructor?.name === 'CSSKeyframesRule') {
              all.push({ name: rule.name, href: (sheet.href ?? 'inline').slice(-70), css: rule.cssText.slice(0, 900) });
            }
          }
        }
        const animating = [...document.querySelectorAll('body *')]
          .map((el) => ({ tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') ?? '').slice(0, 70), s: getComputedStyle(el) }))
          .filter((x) => x.s.animationName && x.s.animationName !== 'none')
          .map((x) => ({ tag: x.tag, cls: x.cls, name: x.s.animationName, dur: x.s.animationDuration, ease: x.s.animationTimingFunction, fill: x.s.animationFillMode, iter: x.s.animationIterationCount }));
        const live = new Set(animating.map((a) => a.name));
        const wanted = all.filter((r) => live.has(r.name) || /idle|shimmer|skeleton|spin|pulse|wave|blink|dot/i.test(r.name));
        return JSON.stringify({ keyframeRulesTotal: all.length, animatingNow: animating, wantedRules: wanted });
      })()`));
      writeFileSync(`${outDir}/${slug}-keyframes-${theme}.json`, JSON.stringify(entry.keyframes, null, 1));
    }

    if (typeProbe && route.startsWith('/chat')) {
      // The editor subtree, the caret rectangle and the attribute set are what make the composer
      // legs decidable two-sided: the focus class, the placeholder classes the reference toggles
      // while the model is empty, and where the caret sits after an insert.
      const editorSubtree = `(() => {
        const el = document.querySelector("[contenteditable='true'], [contenteditable='']")
          ?? document.querySelector('textarea');
        if (!el) return null;
        const attrs = (n) => Object.fromEntries([...n.attributes].map((a) => [a.name, a.value.slice(0, 70)]));
        const sel = (n) => n.tagName.toLowerCase() + (String(n.className ?? '').trim()
          ? '.' + String(n.className).trim().split(/\\s+/).join('.') : '');
        const children = [...el.children].map((c) => ({
          sel: sel(c), attrs: attrs(c), text: (c.innerText ?? c.textContent ?? '').slice(0, 60),
          kids: [...c.children].map((k) => ({ sel: sel(k), attrs: attrs(k) })),
        }));
        const sel0 = document.getSelection();
        let caret = null;
        if (sel0 && sel0.rangeCount) {
          const r = sel0.getRangeAt(0).getBoundingClientRect();
          caret = {
            collapsed: sel0.isCollapsed,
            anchorTag: sel0.anchorNode ? sel0.anchorNode.nodeName : null,
            rect: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)],
          };
        }
        const p = el.querySelector('p') ?? el.firstElementChild;
        let placeholder = null;
        if (p) {
          const s = getComputedStyle(p, '::before');
          placeholder = {
            sel: sel(p), attrs: attrs(p), content: s.content, fontSize: s.fontSize,
            fontWeight: s.fontWeight, color: s.color, height: s.height, float: s.cssFloat,
            lineHeight: s.lineHeight, letterSpacing: s.letterSpacing,
          };
        }
        return { tag: el.tagName.toLowerCase(), cls: el.getAttribute('class'), attrs: attrs(el),
          html: el.innerHTML.slice(0, 900), children, caret, placeholder,
          focused: document.activeElement === el };
      })()`;
      const before = await evaluate(buttonSnap);
      const subtreeIdle = await evaluate(editorSubtree).catch(() => 'probe-error');
      await evaluate(`(() => {
        const el = document.querySelector("[contenteditable='true'], [contenteditable='']") ?? document.querySelector('textarea');
        el?.focus?.();
      })()`).catch(() => {});
      await delay(400);
      const subtreeFocused = await evaluate(editorSubtree).catch(() => 'probe-error');
      await session.insertText('Parity probe, never sent');
      await delay(1000);
      const after = await evaluate(buttonSnap);
      const subtreeInserted = await evaluate(editorSubtree).catch(() => 'probe-error');
      const editor = await evaluate(`(() => {
        const el = document.querySelector("[contenteditable='true'], [contenteditable='']") ?? document.querySelector('textarea');
        if (!el) return null;
        const s = getComputedStyle(el);
        const r = el.getBoundingClientRect();
        return { tag: el.tagName.toLowerCase(), cls: (el.getAttribute('class') ?? '').slice(0, 120), text: (el.innerText ?? el.value ?? '').slice(0, 120), rect: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)], minHeight: s.minHeight, fontSize: s.fontSize, lineHeight: s.lineHeight, color: s.color };
      })()`);
      // DOM text is not editor state, so an unchanged control list after a synthetic insert is not
      // yet a product finding. Three paths are tried in order and the first that changes any
      // control's disabled flag wins: CDP insertText, document.execCommand, then per-character
      // Input.dispatchKeyEvent (the closest to a physical keystroke). usedPath + flipsFromBefore
      // say which path the number came from; modelText records whether the ProseMirror document
      // handle was readable at all.
      const readModel = `(() => {
        const el = document.querySelector("[contenteditable='true'], [contenteditable='']");
        const desc = el && el.pmViewDesc;
        if (!desc) return null;
        const view = desc.view ?? desc;
        return view?.state?.doc?.textContent ?? null;
      })()`;
      const modelText = await evaluate(readModel).catch(() => 'probe-error');
      const flipCount = (list) => list.filter((r, i) => before[i] && before[i].disabled !== r.disabled).length;
      const clearEditor = async () => {
        await evaluate(`(() => {
          const el = document.querySelector("[contenteditable='true'], [contenteditable='']");
          if (!el) return;
          el.innerHTML = '<p><br></p>';
          el.dispatchEvent(new Event('input', { bubbles: true }));
        })()`).catch(() => {});
        await delay(400);
      };
      let finalAfter = after;
      let usedPath = 'cdp-insertText';
      let noEditor = false;
      let flips = flipCount(finalAfter);
      if (!flips) {
        await clearEditor();
        usedPath = await evaluate(`(() => {
          const el = document.querySelector("[contenteditable='true'], [contenteditable='']") ?? document.querySelector('textarea');
          if (!el) return 'no-editor';
          el.focus?.();
          return document.execCommand('insertText', false, 'Parity probe, never sent') ? 'execCommand' : 'execCommand-rejected';
        })()`).catch(() => 'execCommand-threw');
        noEditor = usedPath === 'no-editor';
        await delay(1200);
        finalAfter = await evaluate(buttonSnap);
        flips = flipCount(finalAfter);
        usedPath = flips ? usedPath : `${usedPath}/no-flip`;
      }
      if (!flips && !noEditor) {
        await clearEditor();
        await evaluate(`(() => {
          const el = document.querySelector("[contenteditable='true'], [contenteditable='']") ?? document.querySelector('textarea');
          el?.focus?.();
        })()`).catch(() => {});
        await delay(300);
        for (const ch of 'probe') {
          const code = `Key${ch.toUpperCase()}`;
          const vk = ch.toUpperCase().charCodeAt(0);
          await cdp('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, text: ch, unmodifiedText: ch }).catch(() => {});
          await cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: ch, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk }).catch(() => {});
          await delay(60);
        }
        await delay(1200);
        finalAfter = await evaluate(buttonSnap);
        flips = flipCount(finalAfter);
        usedPath = flips ? 'cdp-key-events' : 'cdp-key-events/no-flip';
      }
      const modelText2 = await evaluate(readModel).catch(() => 'probe-error');
      const editorFinal = await evaluate(`(() => {
        const el = document.querySelector("[contenteditable='true'], [contenteditable='']") ?? document.querySelector('textarea');
        if (!el) return null;
        const r = el.getBoundingClientRect();
        return { cls: (el.getAttribute('class') ?? '').slice(0, 120), text: (el.innerText ?? el.value ?? '').slice(0, 120), rect: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)] };
      })()`);
      writeFileSync(`${outDir}/${slug}-typing-${theme}.json`,
        JSON.stringify({
          editor, before, after, finalAfter, modelText, modelTextAfter: modelText2, usedPath,
          flipsFromBefore: flips, editorFinal,
          subtreeIdle, subtreeFocused, subtreeInserted, subtreeFinal: await evaluate(editorSubtree).catch(() => 'probe-error'),
        }, null, 1));
      writeFileSync(`${outDir}/${slug}-typing-${theme}.png`, await session.tab.screenshot());
      entry.typing = {
        editor,
        modelText,
        modelTextAfter: modelText2,
        usedPath,
        flipsFromBefore: flips,
        buttonDiff: finalAfter.map((b, i) => ({ label: b.label, before: before[i] ?? null, after: b }))
          .filter((b) => b.before && (b.before.color !== b.after.color || b.before.bg !== b.after.bg || b.before.opacity !== b.after.opacity || b.before.disabled !== b.after.disabled || b.before.cursor !== b.after.cursor || JSON.stringify(b.before.attrs) !== JSON.stringify(b.after.attrs)))
          .slice(0, 12),
      };
      await evaluate(`(() => {
        const el = document.querySelector("[contenteditable='true'], [contenteditable='']") ?? document.querySelector('textarea');
        if (!el) return;
        if (el.isContentEditable) { el.innerHTML = '<p><br></p>'; } else { el.value = ''; }
        el.dispatchEvent(new Event('input', { bubbles: true }));
      })()`).catch(() => {});
      await delay(500);
    }

    summary.routes[route] = entry;
    writeFileSync(`${outDir}/${slug}-wire-${theme}.json`, JSON.stringify({ wire, blocked, netlog, docs }, null, 1));
    writeFileSync(`${outDir}/summary-${theme}-${label}.json`, JSON.stringify(summary, null, 1));
    console.log(
      `${route} landed=${entry.landedPath} nodes=${entry.nodeCount} visible=${entry.visibleCount} ` +
        `skel=${dom.skeletonCount} targets=${targets.length} stateDeltas=${entry.stateDeltas.length} blocked=${blocked.length}`,
    );
  }

  if (tabLabels.length) {
    await session.goto(origin + tabRoot);
    await waitFor(async () => (await evaluate('document.readyState')) === 'complete', 'tab root load');
    await delay(3800);
    const tabRecords = [];
    const readTabs = `(() => {
      const pool = [...document.querySelectorAll('[role=tab], button, a')];
      const isVisible = (el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
      const nodes = pool.filter((el) => isVisible(el) && (el.getAttribute('role') === 'tab' || el.closest('[role=tablist]')));
      const list = (nodes.length ? nodes : pool.filter(isVisible)).map((el) => {
        const s = getComputedStyle(el);
        const pa = getComputedStyle(el, '::after');
        const pb = getComputedStyle(el, '::before');
        const r = el.getBoundingClientRect();
        const svg = el.querySelector('svg');
        const icon = el.querySelector('[class*=startIcon]');
        return {
          idx: pool.indexOf(el),
          label: (el.textContent ?? el.getAttribute('aria-label') ?? '').trim().slice(0, 30),
          tag: el.tagName.toLowerCase(),
          role: el.getAttribute('role'),
          ariaSelected: el.getAttribute('aria-selected'),
          ariaCurrent: el.getAttribute('aria-current'),
          cls: (el.getAttribute('class') ?? '').slice(0, 110),
          href: el.getAttribute('href'),
          color: s.color,
          bg: s.backgroundColor,
          fontWeight: s.fontWeight,
          borderBottom: [s.borderBottomWidth, s.borderBottomColor, s.borderBottomStyle],
          boxShadow: s.boxShadow,
          iconColor: svg ? getComputedStyle(svg).color : null,
          iconBoxColor: icon ? getComputedStyle(icon).color : null,
          after: { content: pa.content, bg: pa.backgroundColor, h: pa.height, w: pa.width, bottom: pa.bottom, radius: pa.borderRadius },
          before: { content: pb.content, bg: pb.backgroundColor, h: pb.height },
          rect: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)],
        };
      });
      return {
        path: location.pathname + location.search + location.hash,
        nodes: document.querySelectorAll('body *').length,
        mainNodes: (document.querySelector('[data-page-surface="main"]')?.querySelectorAll('*').length) ?? null,
        text: (document.body?.innerText ?? '').slice(0, 1400),
        tabs: list,
      };
    })();`;
    const clickTab = (label) => `(() => {
      const want = ${JSON.stringify(label.toLowerCase())};
      const pool = [...document.querySelectorAll('[role=tab], button, a')];
      const el = pool.find((n) => (n.textContent ?? '').trim().toLowerCase() === want)
        ?? pool.find((n) => (n.textContent ?? '').trim().toLowerCase().startsWith(want));
      if (!el) return null;
      const r = el.getBoundingClientRect();
      el.click();
      return { tag: el.tagName.toLowerCase(), role: el.getAttribute('role'), cls: (el.getAttribute('class') ?? '').slice(0, 110), href: el.getAttribute('href'), rect: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)] };
    })();`;
    const first = await evaluate(readTabs);
    tabRecords.push({ label: null, via: 'initial', ...first });
    writeFileSync(`${outDir}/tab-initial-${theme}.png`, await session.tab.screenshot());

    const TABPOOL = '[role=tab], button, a';
    const tabStyleAt = (idx) => `(() => {
      const el = document.querySelectorAll(${JSON.stringify(TABPOOL)})[${idx}];
      if (!el) return null;
      const s = getComputedStyle(el);
      const pa = getComputedStyle(el, '::after');
      const svg = el.querySelector('svg');
      return {
        label: (el.textContent ?? '').trim().slice(0, 24),
        color: s.color,
        bg: s.backgroundColor,
        boxShadow: s.boxShadow,
        opacity: s.opacity,
        iconColor: svg ? getComputedStyle(svg).color : null,
        transition: [s.transitionProperty, s.transitionDuration, s.transitionTimingFunction],
        after: { content: pa.content, bg: pa.backgroundColor, h: pa.height },
      };
    })();`;
    const tabHover = [];
    for (const t of (first.tabs ?? []).slice(0, 8)) {
      const pt = await evaluate(`(() => {
        const el = document.querySelectorAll(${JSON.stringify(TABPOOL)})[${t.idx}];
        if (!el) return null;
        const r = el.getBoundingClientRect();
        return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 });
      })()`);
      if (!pt) continue;
      const { x, y } = JSON.parse(pt);
      await moveAway();
      await delay(180);
      const idle = await evaluate(tabStyleAt(t.idx));
      await cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none' }).catch(() => {});
      await delay(320);
      const hover = await evaluate(tabStyleAt(t.idx));
      const delta = {};
      for (const k of Object.keys(idle ?? {})) {
        if (JSON.stringify(idle[k]) !== JSON.stringify(hover?.[k])) delta[k] = [idle[k], hover?.[k]];
      }
      tabHover.push({ idx: t.idx, idle, hover, delta });
      await moveAway();
      await delay(120);
    }
    summary.tabHover = tabHover;
    writeFileSync(`${outDir}/tab-hover-${theme}.json`, JSON.stringify(tabHover, null, 1));
    for (const label of tabLabels) {
      const clicked = await evaluate(clickTab(label));
      await delay(2200);
      const state = await evaluate(readTabs);
      const dom = await evaluate(domDump);
      const slug = 'tab-' + label.replace(/[^a-z0-9]+/gi, '_');
      writeFileSync(`${outDir}/${slug}-${theme}-dom.json`, JSON.stringify(dom, null, 1));
      writeFileSync(`${outDir}/${slug}-${theme}.png`, await session.tab.screenshot());
      tabRecords.push({ label, clicked, ...state });
      console.log(
        `tab ${label} clicked=${Boolean(clicked)} path=${state.path} nodes=${state.nodes} main=${state.mainNodes} tabsSeen=${state.tabs.length}`,
      );
    }
    summary.tabs = tabRecords;
    writeFileSync(`${outDir}/tabs-${theme}.json`, JSON.stringify({ tabRoot, tabRecords, wire, blocked }, null, 1));
  }
} finally {
  await session.close();
}
