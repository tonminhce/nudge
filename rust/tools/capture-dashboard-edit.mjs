import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const MODE = process.env.PARITY_MODE ?? 'reference';
const CREDS_PATH = process.env.PARITY_CREDS ?? '/tmp/nudge-ref-creds.json';
const TOKEN_PATH = process.env.PARITY_TOKEN ?? '/tmp/ref-token-creds.json';
const OUT_DIR = process.env.PARITY_OUT ?? 'parity/dashboards';
const SUFFIX = process.env.PARITY_SUFFIX ?? 'edit-2026-12-02';
const ROUTES = JSON.parse(
  process.env.PARITY_ROUTES_FILE
    ? readFileSync(process.env.PARITY_ROUTES_FILE, 'utf8')
    : process.env.PARITY_ROUTES ?? '[{"name":"empty-index","path":"/objects/opportunities"}]',
);
const STEPS = JSON.parse(
  process.env.PARITY_STEPS_FILE
    ? readFileSync(process.env.PARITY_STEPS_FILE, 'utf8')
    : process.env.PARITY_STEPS ?? '[]',
);
const ROOT_SELECTOR = process.env.PARITY_ROOT ?? 'body';
const RAW_KEY = {
  ArrowRight: { key: 'ArrowRight', code: 'ArrowRight', vk: 39, text: '' },
  ArrowLeft: { key: 'ArrowLeft', code: 'ArrowLeft', vk: 37, text: '' },
  Home: { key: 'Home', code: 'Home', vk: 36, text: '' },
  End: { key: 'End', code: 'End', vk: 35, text: '' },
  Enter: { key: 'Enter', code: 'Enter', vk: 13, text: '\r' },
  Space: { key: ' ', code: 'Space', vk: 32, text: ' ' },
};

const POST_DATA_LIMIT = Number(process.env.PARITY_POST_DATA_LIMIT ?? 3000);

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
  'alignItems', 'animation', 'background', 'backgroundColor', 'backgroundImage', 'blockSize',
  'border', 'borderBottom', 'borderColor', 'borderRadius', 'borderStyle', 'borderTop', 'borderWidth',
  'boxShadow', 'boxSizing', 'color', 'columnGap', 'cursor', 'display', 'filter', 'flex', 'flexDirection',
  'flexGrow', 'flexShrink', 'fontFamily', 'fontSize', 'fontStyle', 'fontVariant', 'fontWeight', 'gap',
  'gridAutoRows', 'gridColumnEnd', 'gridColumnStart', 'gridRowEnd', 'gridRowStart', 'gridTemplateColumns',
  'height', 'inlineSize', 'inset', 'justifyContent', 'left', 'letterSpacing', 'lineHeight', 'margin',
  'marginBlock', 'marginInline', 'marginBottom', 'marginLeft', 'marginRight', 'marginTop', 'maxHeight',
  'maxWidth', 'minHeight', 'minWidth', 'opacity', 'overflow', 'padding', 'paddingBlock', 'paddingBottom',
  'paddingInline', 'paddingLeft', 'paddingRight', 'paddingTop', 'pointerEvents', 'position', 'rowGap',
  'textAlign', 'textDecorationLine', 'textOverflow', 'textTransform', 'top', 'transform', 'transition',
  'userSelect', 'verticalAlign', 'visibility', 'whiteSpace', 'width', 'willChange', 'zIndex',
];

const nodeOf = (step) => {
  if (step.find) return `(${step.find})`;
  return `document.querySelector(${JSON.stringify(step.sel ?? 'body')})`;
};

const extractor = `(() => {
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
      if (['style', 'srcset', 'd', 'class'].includes(attribute.name)) continue;
      attributes[attribute.name] = attribute.value.slice(0, 200);
    }
    const computed = getComputedStyle(node);
    const entry = {
      depth,
      index,
      tag: node.tagName.toLowerCase(),
      className: [...node.classList].join(' '),
      domPath: path(node),
      ownText: clean([...node.childNodes].filter((child) => child.nodeType === 3)
        .map((child) => child.textContent).join(' ')),
      text: clean(node.textContent).slice(0, 400),
      attributes,
      aria: node.getAttribute('aria-label') ?? undefined,
      role: node.getAttribute('role') ?? undefined,
      dataAttrs: Object.fromEntries([...node.attributes]
        .filter((attribute) => attribute.name.startsWith('data-'))
        .map((attribute) => [attribute.name, attribute.value])),
      box: box(node),
      style: Object.fromEntries(keys.map((key) => [key, computed[key]])),
      cssVars: {},
    };
    for (const name of ['--parallax-x', '--parallax-y', '--widget-column-start', '--widget-column-span',
      '--widget-row-start', '--widget-row-span']) {
      const value = computed.getPropertyValue(name);
      if (value) entry.cssVars[name] = value.trim();
    }
    if (node.tagName === 'IMG') {
      entry.src = node.getAttribute('src');
      entry.naturalSize = [node.naturalWidth, node.naturalHeight];
    }
    if (node.tagName === 'svg' || node.tagName === 'SVG') {
      entry.svgSize = [node.getAttribute('width'), node.getAttribute('height')];
    }
    entry.children = [...node.children].map((child, position) => walk(child, depth + 1, position));
    return entry;
  };
  const root = document.querySelector(${JSON.stringify(ROOT_SELECTOR)});
  return root ? walk(root, 0, 0) : null;
})()`;

const cssRulesOf = (find) => `(() => {
  const node = ${nodeOf(find)};
  if (!node) return null;
  const matched = [];
  const scan = (rules, container) => {
    for (const rule of rules) {
      if (rule.cssRules && !rule.selectorText) {
        scan(rule.cssRules, rule.conditionText ?? rule.name ?? container);
        continue;
      }
      if (!rule.selectorText) continue;
      let hit = false;
      try { hit = node.matches(rule.selectorText); } catch { continue; }
      if (!hit) continue;
      const decls = {};
      for (const decl of rule.style) decls[decl] = rule.style.getPropertyValue(decl);
      matched.push({
        selector: rule.selectorText,
        container: container ?? null,
        shorthand: {
          transition: rule.style.getPropertyValue('transition') || rule.style.transition || null,
          transform: rule.style.getPropertyValue('transform') || rule.style.transform || null,
        },
        cssText: rule.cssText.slice(0, 600),
        decls,
      });
    }
  };
  for (const sheet of document.styleSheets) {
    try { scan(sheet.cssRules, null); } catch { continue; }
  }
  return matched;
})()`;

const styleProbe = (find) => `(() => {
  const node = ${nodeOf(find)};
  if (!node) return null;
  const rect = node.getBoundingClientRect();
  const computed = getComputedStyle(node);
  return {
    domPath: (() => {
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
    })(),
    attributes: Object.fromEntries([...node.attributes]
      .filter((attribute) => attribute.name !== 'style')
      .map((attribute) => [attribute.name, attribute.value.slice(0, 160)])),
    box: {
      x: +rect.x.toFixed(2),
      y: +rect.y.toFixed(2),
      width: +rect.width.toFixed(2),
      height: +rect.height.toFixed(2),
    },
    style: Object.fromEntries(${JSON.stringify(STYLE_KEYS)}.map((key) => [key, computed[key]])),
    cssVars: Object.fromEntries(['--parallax-x', '--parallax-y', '--t-animation-duration-normal']
      .map((name) => [name, computed.getPropertyValue(name).trim()])),
    inlineStyle: node.getAttribute('style') ?? null,
  };
})()`;

const interactive = `(() => {
  const clean = (text) => (text ?? '').replace(/\\s+/g, ' ').trim();
  const nodes = [...document.querySelectorAll('a[href], button, [role=button], [role=tab], input, svg, img')];
  return nodes.slice(0, 220).map((node) => {
    const rect = node.getBoundingClientRect();
    return {
      tag: node.tagName.toLowerCase(),
      text: clean(node.textContent).slice(0, 120),
      aria: node.getAttribute('aria-label') ?? undefined,
      role: node.getAttribute('role') ?? undefined,
      src: node.getAttribute('src') ?? undefined,
      visible: rect.width > 0 && rect.height > 0,
      box: { x: +rect.x.toFixed(1), y: +rect.y.toFixed(1), width: +rect.width.toFixed(1), height: +rect.height.toFixed(1) },
    };
  });
})()`;

const session = await openSession({
  port: Number(process.env.PARITY_CDP_PORT ?? 9371),
  width: Number(process.env.PARITY_WIDTH ?? 1440),
  height: Number(process.env.PARITY_HEIGHT ?? 900),
});

const requests = [];
session.onMessage((message) => {
  if (message.method !== 'Network.requestWillBeSent') return;
  const url = message.params.request.url ?? '';
  if (!/graphql|metadata|rest|dashboard|pagelayout/i.test(url)) return;
  if (/\.(js|css|woff2?|png|jpg|svg)/.test(url)) return;
  requests.push({
    method: message.params.request.method,
    url,
    postData: message.params.request.postData?.slice(0, POST_DATA_LIMIT) ?? null,
  });
});

const must = async (predicate, label, timeoutMs = 45000) => {
  if (!(await session.wait(predicate, timeoutMs))) throw new Error(`TIMEOUT ${label}`);
};

const signedInCheck = MODE === 'nudge'
  ? 'Boolean(document.querySelector(".workspace-shell")) && !location.pathname.startsWith("/welcome")'
  : 'Boolean(document.querySelector("nav, aside, [class*=sidebar], [class*=SideBar]")) && !location.pathname.startsWith("/welcome")';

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
  await must('Boolean(document.querySelector("input"))', 'email input', 60000);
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
  await must('Boolean(document.querySelector("input[type=password]"))', 'password input', 60000);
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
  await must('!location.pathname.startsWith("/welcome")', 'authenticated app', 90000);
};

await session.goto(`${origin}/welcome`);
await must('document.readyState === "complete"', 'welcome load');
if (process.env.PARITY_THEME) {
  await session.evaluate(
    `localStorage.setItem('nudge.theme', ${JSON.stringify(process.env.PARITY_THEME)})`,
  );
}
if (process.env.PARITY_LOGIN !== 'form' && token) await signInWithToken();
await session.goto(`${origin}${ROUTES[0].path}`);
await session.settle(4000);
if (!(await session.wait(signedInCheck, MODE === 'nudge' ? 90000 : 12000))) {
  console.log('token seed did not authenticate, falling back to form login');
  await formLogin();
  await session.goto(`${origin}${ROUTES[0].path}`);
  await must(signedInCheck, 'authenticated route', 60000);
}

mkdirSync(OUT_DIR, { recursive: true });
const index = [];

const realPoint = async (step) =>
  JSON.parse(
    await session.evaluate(`(() => {
      const node = ${nodeOf(step)};
      if (!node) return '{"missing": true}';
      node.scrollIntoView({ block: 'center', inline: 'center' });
      const rect = node.getBoundingClientRect();
      return JSON.stringify({
        x: +(rect.x + rect.width / 2).toFixed(1),
        y: +(rect.y + rect.height / 2).toFixed(1),
      });
    })()`),
  );

let heldPoint = null;
const mouse = (type, point, buttons = 0) =>
  session.cdp('Input.dispatchMouseEvent', {
    type,
    x: +(point?.x ?? 0).toFixed(1),
    y: +(point?.y ?? 0).toFixed(1),
    button: type === 'mouseReleased' || buttons ? 'left' : 'none',
    buttons,
    clickCount: type === 'mouseReleased' || buttons ? 1 : 0,
  });

const dragTo = async (from, to, frames) => {
  for (let i = 1; i <= frames; i += 1) {
    await mouse('mouseMoved', {
      x: from.x + ((to.x - from.x) * i) / frames,
      y: from.y + ((to.y - from.y) * i) / frames,
    }, 1);
  }
};

const runStep = async (step) => {
  if (step.do === 'hover') {
    const point = await realPoint(step);
    if (point.missing) return false;
    await mouse('mouseMoved', point);
    return point;
  }
  if (step.do === 'unhover') {
    await mouse('mouseMoved', { x: step.x ?? 4, y: step.y ?? 4 });
    return true;
  }
  if (step.do === 'dragMouse') {
    const from = await realPoint(step);
    if (from.missing) return false;
    const to = { x: from.x + (step.dx ?? 0), y: from.y + (step.dy ?? 0) };
    await mouse('mouseMoved', from);
    await mouse('mousePressed', from, 1);
    await dragTo(from, to, step.frames ?? 6);
    if (step.hold) {
      heldPoint = to;
      return { from, to, held: true };
    }
    await mouse('mouseReleased', to);
    return { from, to };
  }
  if (step.do === 'releaseMouse') {
    if (!heldPoint) return false;
    const point = heldPoint;
    heldPoint = null;
    await mouse('mouseReleased', point);
    return point;
  }
  if (step.do === 'reload') {
    await session.reload(true);
    return true;
  }
  if (step.do === 'wait') {
    await new Promise((resolve) => setTimeout(resolve, step.ms ?? 1000));
    return { waited: step.ms ?? 1000 };
  }
  if (step.do === 'mousemove') {
    return session.evaluate(`(() => {
      window.dispatchEvent(new MouseEvent('mousemove', { clientX: ${step.x}, clientY: ${step.y}, bubbles: true }));
      return true;
    })()`);
  }
  if (step.do === 'mouseleave') {
    return session.evaluate('(() => { document.dispatchEvent(new MouseEvent("mouseleave", { bubbles: true })); return true; })()');
  }
  if (step.do === 'pointermove') {
    return session.evaluate(`(() => {
      const node = ${nodeOf(step)};
      if (!node) return false;
      const rect = node.getBoundingClientRect();
      for (const type of ['pointerover', 'pointerenter', 'mouseover', 'mouseenter', 'mousemove']) {
        node.dispatchEvent(new MouseEvent(type, {
          bubbles: type === 'mousemove' || type === 'mouseover',
          cancelable: true,
          clientX: rect.x + rect.width / 2,
          clientY: rect.y + rect.height / 2,
          view: window,
        }));
      }
      return true;
    })()`);
  }
  if (step.do === 'clickText') {
    return session.evaluate(`(() => {
      const wanted = ${JSON.stringify(step.text)}.toLowerCase();
      const nodes = [...document.querySelectorAll('button, [role=button], a, [role=menuitem], div, span')];
      const node = nodes.find((el) => (el.textContent ?? '').trim().toLowerCase() === wanted)
        ?? nodes.find((el) => (el.textContent ?? '').trim().toLowerCase().includes(wanted));
      if (!node) return false;
      node.scrollIntoView({ block: 'center' });
      node.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
      node.dispatchEvent(new PointerEvent('pointerup', { bubbles: true }));
      node.click();
      return true;
    })()`);
  }
  if (step.do === 'clickSel') {
    return session.evaluate(`(() => {
      const node = ${nodeOf(step)};
      if (!node) return false;
      node.scrollIntoView({ block: 'center' });
      node.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
      node.dispatchEvent(new PointerEvent('pointerup', { bubbles: true }));
      node.click();
      return true;
    })()`);
  }
  if (step.do === 'drag') {
    return session.evaluate(`(() => {
      const node = ${nodeOf(step)};
      if (!node) return false;
      const rect = node.getBoundingClientRect();
      const from = { clientX: rect.x + rect.width / 2, clientY: rect.y + rect.height / 2 };
      const to = { clientX: from.clientX + ${step.dx ?? 0}, clientY: from.clientY + ${step.dy ?? 0} };
      const fire = (type, point) => node.dispatchEvent(new PointerEvent(type, {
        bubbles: true, cancelable: true, pointerId: 1, isPrimary: true, button: 0,
        clientX: point.clientX, clientY: point.clientY, view: window,
      }));
      fire('pointerdown', from);
      for (let i = 1; i <= 6; i += 1) {
        fire('pointermove', {
          clientX: from.clientX + ((to.clientX - from.clientX) * i) / 6,
          clientY: from.clientY + ((to.clientY - from.clientY) * i) / 6,
        });
      }
      fire('pointerup', to);
      return true;
    })()`);
  }
  if (step.do === 'key') {
    return session.evaluate(`(() => {
      const init = { key: ${JSON.stringify(step.key)}, code: ${JSON.stringify(step.code ?? '')},
        bubbles: true, cancelable: true };
      const target = document.activeElement ?? document.body;
      for (const type of ['keydown', 'keyup']) {
        target.dispatchEvent(new KeyboardEvent(type, init));
        document.dispatchEvent(new KeyboardEvent(type, init));
      }
      return true;
    })()`);
  }
  if (step.do === 'focusSel') {
    return session.evaluate(`(() => {
      const node = ${nodeOf(step)};
      if (!node) return false;
      node.scrollIntoView({ block: 'center' });
      node.focus();
      return document.activeElement === node;
    })()`);
  }
  if (step.do === 'rawKey') {
    const info = RAW_KEY[step.key] ?? { key: step.key, code: step.key, vk: 0, text: '' };
    for (const type of ['keyDown', 'keyUp']) {
      await session.cdp('Input.dispatchKeyEvent', {
        type,
        key: info.key,
        code: info.code,
        windowsVirtualKeyCode: info.vk,
        nativeVirtualKeyCode: info.vk,
        text: type === 'keyDown' ? info.text : '',
        unmodifiedText: type === 'keyDown' ? info.text : '',
        modifiers: step.shift ? 8 : 0,
      });
    }
    return true;
  }
  return { skipped: step.do };
};

for (const route of ROUTES) {
  const before = requests.length;
  await session.goto(`${origin}${route.path}`);
  await must('document.readyState === "complete"', `${route.name} load`);
  await session.settle(route.settle ?? 5000);
  if (route.waitFor) await must(route.waitFor, `${route.name} wait-for`, route.waitForMs ?? 45000);
  const capture = {
    side: MODE,
    referenceVersion: MODE === 'reference' ? '2.61.0' : undefined,
    capturedAt: new Date().toISOString(),
    source: `${origin}${route.path}`,
    viewport: { width: session.width, height: session.height },
    theme: await session.evaluate('document.documentElement.className + " " + (document.documentElement.dataset.colorScheme ?? "")'),
    url: await session.evaluate('location.href'),
    bodyText: (await session.evaluate('document.body.innerText ?? ""')).replace(/\n{3,}/g, '\n'),
    interactive: await session.evaluate(interactive),
    dom: await session.evaluate(extractor),
    probes: {},
    steps: [],
    requests: requests.slice(before),
  };
  writeFileSync(`${OUT_DIR}/edit-${MODE}-${route.name}-${SUFFIX}.png`, await session.tab.screenshot());

  const routeSteps = route.steps
    ?? (route.stepsFile ? JSON.parse(readFileSync(route.stepsFile, 'utf8')) : STEPS);
  for (const step of routeSteps) {
    if (step.do === 'eval') {
      capture.probes[step.name] = { eval: await session.evaluate(step.expr) };
      continue;
    }
    if (step.do === 'probe') {
      capture.probes[step.name] = {
        style: await session.evaluate(styleProbe(step)),
        rules: step.rules === false ? null : await session.evaluate(cssRulesOf(step)),
      };
      continue;
    }
    if (step.do === 'settle') {
      await session.settle(step.ms ?? 800);
      continue;
    }
    if (step.do === 'shot') {
      writeFileSync(`${OUT_DIR}/edit-${MODE}-${route.name}-${step.name}-${SUFFIX}.png`, await session.tab.screenshot());
      capture.steps.push({ shot: step.name, url: await session.evaluate('location.href') });
      continue;
    }
    if (step.do === 'reprobe') {
      capture.probes[step.name] = { style: await session.evaluate(styleProbe(step)), afterStep: true };
      continue;
    }
    const result = await runStep(step);
    if (step.wait) await session.settle(step.wait);
    capture.steps.push({ step, result });
  }

  capture.finalDom = await session.evaluate(extractor);
  capture.requests = requests.slice(before);
  const base = `${OUT_DIR}/edit-${MODE}-${route.name}-${SUFFIX}`;
  writeFileSync(`${base}.json`, JSON.stringify(capture, null, 2));
  index.push({ route: route.name, path: route.path, json: `${base}.json` });
  console.log(`=== ${MODE} ${route.name} ${route.path} -> ${capture.url} ===`);
  console.log('body text head:', capture.bodyText.slice(0, 260).replace(/\n/g, ' | '));
  console.log('probes:', Object.keys(capture.probes).join(', '));
}

await session.close();
writeFileSync(`${OUT_DIR}/edit-${MODE}-index-${SUFFIX}.json`, JSON.stringify(index, null, 2));
console.log(`wrote ${index.length} captures to ${OUT_DIR}`);
