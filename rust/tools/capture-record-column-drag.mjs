import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const MODE = process.env.PARITY_MODE ?? 'reference';
const credsPath =
  MODE === 'reference'
    ? process.env.NUDGE_REF_CREDS ?? '/tmp/nudge-ref-creds.json'
    : process.env.NUDGE_PORT_CREDS ?? '/tmp/nudge-port-creds.json';
const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
const tokenPath = process.env.NUDGE_TOKEN_FILE;
const token = tokenPath ? JSON.parse(readFileSync(tokenPath, 'utf8')).token : creds.accessToken;
const origin = creds.origin;
const base = process.env.PARITY_BASE ?? origin;
if (!origin) throw new Error('creds missing origin');

const OUT_DIR = new URL('../parity/record-drag/', import.meta.url).pathname;
const stem = `${MODE}-${new Date().toISOString().slice(0, 10)}${process.env.PARITY_STAG ?? ''}`;
const route = process.env.PARITY_ROUTE ?? `/objects/${process.env.PARITY_SLUG ?? 'people'}`;
const handleSelector = process.env.PARITY_HANDLE_SELECTOR ?? '[data-dnd-sortable-handle]';
const skipCommit = process.env.PARITY_SKIP_COMMIT !== '0';

const snapBody = `
  const attrs = (node) => Object.fromEntries([...node.attributes]
    .filter((a) => a.name.startsWith('data-') || ['draggable', 'role', 'tabindex', 'aria-roledescription', 'aria-label', 'aria-disabled', 'aria-pressed', 'aria-grabbed', 'aria-describedby'].includes(a.name))
    .map((a) => [a.name, a.value.slice(0, 60)]));
  const style = (node) => {
    const s = getComputedStyle(node);
    return {
      cursor: s.cursor, transition: s.transition, transform: s.transform, opacity: s.opacity,
      background: s.backgroundColor, position: s.position, inset: s.inset, zIndex: s.zIndex,
      willChange: s.willChange, flex: s.flex, margin: s.margin, width: s.width, height: s.height,
      borderRadius: s.borderRadius, borderRight: s.borderRightWidth + ' ' + s.borderRightColor,
      borderBottom: s.borderBottomWidth + ' ' + s.borderBottomColor, userSelect: s.userSelect,
      outline: s.outline, boxShadow: s.boxShadow, color: s.color,
    };
  };
  const pseudo = (node) => {
    const out = {};
    for (const side of ['::before', '::after']) {
      const s = getComputedStyle(node, side);
      if (!s.content || s.content === 'none') continue;
      out[side] = { content: s.content.slice(0, 30), width: s.width, height: s.height, background: s.backgroundColor,
        position: s.position, left: s.left, top: s.top, opacity: s.opacity, transform: s.transform,
        borderRadius: s.borderRadius, transition: s.transition };
    }
    return Object.keys(out).length ? out : null;
  };
  const box = (node) => {
    const r = node.getBoundingClientRect();
    return { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) };
  };
  const snap = (node) => ({
    tag: node.tagName.toLowerCase(),
    cls: (typeof node.className === 'string' ? node.className : '').trim().split(/\\s+/).slice(0, 3).join('.'),
    attrs: attrs(node), box: box(node), style: style(node), pseudo: pseudo(node),
    text: (node.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 24),
  });
`;

const handlesProbe = `(() => {${snapBody}
  return [...document.querySelectorAll(${JSON.stringify(handleSelector)})].map(snap);
})()`;

const orderProbe = `(() => {
  return [...document.querySelectorAll(${JSON.stringify(handleSelector)})]
    .map((node) => ({ text: (node.textContent ?? '').trim().replace(/\\s+/g, ' ').slice(0, 20), x: Math.round(node.getBoundingClientRect().x) }))
    .sort((a, b) => a.x - b.x);
})()`;

const dropTargetsProbe = `(() => {${snapBody}
  return [...document.querySelectorAll('[data-orientation], [data-drag-over]')].map((node) => ({
    ...snap(node), dragOver: node.getAttribute('data-drag-over'), orientation: node.getAttribute('data-orientation'),
    parent: snap(node.parentElement),
  }));
})()`;

const draggingProbe = `(() => {${snapBody}
  return {
    dragging: [...document.querySelectorAll('[data-dnd-dragging]')].map(snap),
    body: { cursor: getComputedStyle(document.body).cursor, inline: document.body.getAttribute('style'),
      htmlCursor: getComputedStyle(document.documentElement).cursor, htmlInline: document.documentElement.getAttribute('style') },
    fixedLayers: [...document.body.children].map(snap).filter((s) => s.style.position === 'fixed'),
    grabbing: [...document.querySelectorAll('body *')].filter((node) => {
      const r = node.getBoundingClientRect();
      return r.top < 200 && getComputedStyle(node).cursor === 'grabbing';
    }).map(snap).slice(0, 6),
  };
})()`;

const keyboardStateProbe = `(() => {${snapBody}
  return [...document.querySelectorAll(${JSON.stringify(handleSelector)})].map((node) => ({
    text: (node.textContent ?? '').trim().slice(0, 18),
    x: Math.round(node.getBoundingClientRect().x),
    ariaGrabbed: node.getAttribute('aria-grabbed'),
    ariaPressed: node.getAttribute('aria-pressed'),
    focused: document.activeElement === node,
    transform: node.getAttribute('style')?.slice(0, 120) ?? null,
    style: style(node),
  }));
})()`;

const cssRulesProbe = `(() => {
  const wanted = /grab|drag-over|dnd-|data-orientation|drop-line|sortable|dragging/i;
  const hits = [];
  for (const sheet of document.styleSheets) {
    let rules;
    try { rules = sheet.cssRules; } catch { continue; }
    for (const rule of rules) {
      const text = rule.cssText ?? '';
      if (!wanted.test(text)) continue;
      if (text.length > 900) continue;
      hits.push(text.replace(/\\s+/g, ' '));
    }
  }
  return [...new Set(hits)].slice(0, 150);
})()`;

const a11yProbe = `(() => {
  const node = document.querySelector('[id^="dnd-kit-description"]');
  const style = node ? getComputedStyle(node) : null;
  return {
    description: node ? {
      id: node.id, tag: node.tagName.toLowerCase(), outer: node.outerHTML.slice(0, 300),
      parent: node.parentElement?.tagName.toLowerCase(), role: node.getAttribute('role'),
      position: style.position, inset: style.inset, width: style.width, height: style.height,
      clip: style.clip, clipPath: style.clipPath, overflow: style.overflow, whiteSpace: style.whiteSpace,
      border: style.border, padding: style.padding, margin: style.margin,
    } : null,
    liveRegions: [...document.querySelectorAll('[aria-live], [role="status"]')].map((n) => ({
      id: n.id, tag: n.tagName.toLowerCase(), live: n.getAttribute('aria-live'),
      role: n.getAttribute('role'), text: (n.textContent ?? '').trim().slice(0, 200),
      box: n.getBoundingClientRect().toJSON(),
    })),
    describedbyIds: [...new Set([...document.querySelectorAll('[data-dnd-sortable-handle]')]
      .map((n) => n.getAttribute('aria-describedby')))],
  };
})()`;

const cellChainProbe = `(() => {${snapBody}
  const node = document.querySelectorAll(${JSON.stringify(handleSelector)})[1];
  const chain = [];
  let current = node;
  for (let depth = 0; depth < 4 && current; depth += 1) {
    chain.push({ ...snap(current), inline: current.getAttribute('style') });
    current = current.parentElement;
  }
  return chain;
})()`;

const mutations = [];
let tracking = false;
const session = await openSession({ port: 9353, width: 1440, height: 900 });
session.onMessage((message) => {
  if (!tracking || message.method !== 'Network.requestWillBeSent') return;
  const request = message.params.request;
  const url = request.url ?? '';
  if (!/graphql|metadata|rest/i.test(url)) return;
  const body = request.postData ?? '';
  if (!/mutation/i.test(body)) return;
  mutations.push({ url: url.replace(/^http:\/\/[^/]+/, ''), body: body.slice(0, 400) });
});

const settled = async (predicate, label, timeoutMs = 120000) => {
  if (!(await session.wait(predicate, timeoutMs))) throw new Error(`TIMEOUT ${label}`);
};

mkdirSync(OUT_DIR, { recursive: true });
const shot = async (name) => {
  writeFileSync(new URL(`../parity/record-drag/${name}`, import.meta.url).pathname, await session.tab.screenshot());
};

const key = async (type, value) => {
  const map = {
    Escape: { key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27, nativeVirtualKeyCode: 27 },
    Enter: { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13, text: '\r' },
    Space: { key: ' ', code: 'Space', windowsVirtualKeyCode: 32, nativeVirtualKeyCode: 32, text: ' ' },
    ArrowRight: { key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39, nativeVirtualKeyCode: 39 },
    ArrowLeft: { key: 'ArrowLeft', code: 'ArrowLeft', windowsVirtualKeyCode: 37, nativeVirtualKeyCode: 37 },
  };
  const params = map[value] ?? { key: value, code: value };
  await session.cdp('Input.dispatchKeyEvent', { type, ...params });
};

const press = (x, y) => session.cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
const move = (x, y, button = 'left', buttons = 1) => session.cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button, buttons });
const release = (x, y) => session.cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1 });

await session.goto(`${base}/welcome`);
await session.wait('document.readyState === "complete"', 30000);
if (token) {
  await session.evaluate(`(() => {
    document.cookie = 'accessToken=' + ${JSON.stringify(token)} + '; path=/; max-age=3600';
    return true;
  })()`);
}
if (MODE === 'nudge') {
  await session.storage({
    'nudge.token': token ?? '',
    'nudge.workspaceId': creds.workspaceId ?? '',
    ...(process.env.PARITY_THEME ? { 'nudge.theme': process.env.PARITY_THEME } : {}),
  }).catch(() => {});
} else if (process.env.PARITY_THEME === 'dark') {
  await session.storage({
    theme: JSON.stringify({ lightOrDarkMode: 'DARK', primaryMode: 'DARK' }),
    colorScheme: 'DARK',
  }).catch(() => {});
}
await session.goto(`${base}${route}`);
await session.settle(MODE === 'nudge' ? 30000 : 9000);

const readyProbe = `document.querySelectorAll(${JSON.stringify(handleSelector)}).length > 1`;
if (!(await session.wait(readyProbe, MODE === 'nudge' ? 90000 : 25000))) {
  console.log('re-authenticating via form login');
  await session.goto(`${base}/welcome`);
  await settled('Boolean(document.querySelector("input"))', 'email input', 60000);
  await session.evaluate(`(() => {
    const set = (node, value) => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(node, value);
      node.dispatchEvent(new Event('input', { bubbles: true }));
    };
    const email = [...document.querySelectorAll('input')].find((i) => /email/i.test(i.placeholder ?? '')) ?? document.querySelector('input');
    set(email, ${JSON.stringify(creds.email)});
    [...document.querySelectorAll('button')].find((b) => /sign in|continue/i.test(b.textContent ?? ''))?.click();
    return true;
  })()`);
  await settled('Boolean(document.querySelector("input[type=password]"))', 'password input', 60000);
  await session.evaluate(`(() => {
    const node = document.querySelector('input[type=password]');
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(node, ${JSON.stringify(creds.password)});
    node.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  })()`);
  await session.settle(1200);
  await session.evaluate(`(() => {
    [...document.querySelectorAll('button')].find((b) => /sign in|log in/i.test(b.textContent ?? ''))?.click();
    return true;
  })()`);
  await settled('!location.pathname.startsWith("/welcome")', 'authenticated', 120000);
  await session.goto(`${base}${route}`);
  await settled(readyProbe, 'grid headers', 120000);
}
await session.settle(5000);

const out = {
  mode: MODE,
  origin,
  route,
  handleSelector,
  capturedAt: new Date().toISOString(),
  orderBefore: await session.evaluate(orderProbe),
  handles: await session.evaluate(handlesProbe),
  dropTargets: await session.evaluate(dropTargetsProbe),
  a11y: await session.evaluate(a11yProbe),
  cellChain: await session.evaluate(cellChainProbe),
  cssRules: await session.evaluate(cssRulesProbe),
  steps: [],
};

const handleCount = out.handles.length;
const sourceIndex = 1;
const targetIndex = Math.min(4, handleCount - 1);

if (handleCount > 2) {
  const source = out.handles[sourceIndex];
  const destination = out.handles[targetIndex];
  const from = { x: source.box.x + 20, y: source.box.y + Math.round(source.box.h / 2) };
  const to = { x: destination.box.x + 20, y: destination.box.y + Math.round(destination.box.h / 2) };
  await shot(`${stem}-01-idle.png`);

  await move(from.x, from.y, 'none', 0);
  await session.settle(500);
  out.steps.push({ action: 'hover', target: source.text, cursor: (await session.evaluate(handlesProbe))[sourceIndex].style.cursor });

  tracking = true;
  await press(from.x, from.y);
  for (let step = 1; step <= 10; step += 1) {
    await move(Math.round(from.x + ((to.x - from.x) * step) / 10), from.y);
    await session.settle(70);
  }
  await session.settle(400);
  out.steps.push({ action: 'drag-10px', dropTargets: await session.evaluate(dropTargetsProbe) });
  await shot(`${stem}-02-drag-near.png`);

  for (let step = 1; step <= 8; step += 1) {
    await move(Math.round(from.x + ((to.x - from.x) * (10 + step)) / 18), from.y);
    await session.settle(70);
  }
  await move(to.x, to.y);
  await session.settle(500);
  out.steps.push({
    action: 'drag-over-target',
    pointer: { x: to.x, y: to.y },
    dropTargets: await session.evaluate(dropTargetsProbe),
    dragging: await session.evaluate(draggingProbe),
    handles: await session.evaluate(handlesProbe),
    cellChain: await session.evaluate(cellChainProbe),
    a11y: await session.evaluate(a11yProbe),
    order: await session.evaluate(orderProbe),
  });
  await shot(`${stem}-03-drag-over.png`);

  await key('keyDown', 'Escape');
  await session.settle(250);
  await key('keyUp', 'Escape');
  await move(from.x, from.y, 'none', 0);
  await session.settle(800);
  out.steps.push({
    action: 'escape-cancel',
    order: await session.evaluate(orderProbe),
    dragging: await session.evaluate(draggingProbe),
    a11y: await session.evaluate(a11yProbe),
  });
  await shot(`${stem}-04-after-escape.png`);

  if (!skipCommit) {
    await press(from.x, from.y);
    for (let step = 1; step <= 10; step += 1) {
      await move(Math.round(from.x + ((to.x - from.x) * step) / 10), from.y);
      await session.settle(70);
    }
    for (let step = 1; step <= 8; step += 1) {
      await move(Math.round(from.x + ((to.x - from.x) * (10 + step)) / 18), from.y);
      await session.settle(70);
    }
    await release(to.x, to.y);
    await session.settle(2500);
    out.steps.push({ action: 'commit-drop', order: await session.evaluate(orderProbe), mutations: mutations.slice() });
    await shot(`${stem}-05-after-drop.png`);
  }

  const focusable = await session.evaluate(`(() => {
    const node = document.querySelectorAll(${JSON.stringify(handleSelector)})[${sourceIndex}];
    if (!node) return null;
    node.focus();
    return { focused: document.activeElement === node, outline: getComputedStyle(node).outline, tabbable: node.tabIndex };
  })()`);
  out.focusProbe = focusable;
  await key('keyDown', 'Space');
  await key('keyUp', 'Space');
  await session.settle(500);
  out.steps.push({
    action: 'keyboard-pickup',
    state: await session.evaluate(keyboardStateProbe),
    dragging: await session.evaluate(draggingProbe),
    a11y: await session.evaluate(a11yProbe),
    cellChain: await session.evaluate(cellChainProbe),
  });
  await shot(`${stem}-06-keyboard-pickup.png`);
  const arrow = async (name, times, extra = {}) => {
    for (let press = 1; press <= times; press += 1) {
      await key('keyDown', name);
      await key('keyUp', name);
      await session.settle(400);
    }
    out.steps.push({
      action: `keyboard-${name.toLowerCase()}-x${times}`,
      presses: times,
      state: await session.evaluate(keyboardStateProbe),
      order: await session.evaluate(orderProbe),
      dropTargets: await session.evaluate(dropTargetsProbe),
      dragging: await session.evaluate(draggingProbe),
      a11y: await session.evaluate(a11yProbe),
      ...extra,
    });
  };
  await arrow('ArrowRight', 1);
  await shot(`${stem}-07-keyboard-moved.png`);
  await arrow('ArrowRight', 1);
  await shot(`${stem}-07b-keyboard-moved-twice.png`);
  await arrow('ArrowLeft', 2);
  await shot(`${stem}-07c-keyboard-back.png`);
  await arrow('ArrowRight', 1);
  await key('keyDown', 'Escape');
  await key('keyUp', 'Escape');
  await session.settle(800);
  out.steps.push({
    action: 'keyboard-cancel',
    state: await session.evaluate(keyboardStateProbe),
    order: await session.evaluate(orderProbe),
    a11y: await session.evaluate(a11yProbe),
  });
  if (!skipCommit) {
    const commitKeys = process.env.PARITY_KEYBOARD_DIR === 'left' ? 'ArrowLeft' : 'ArrowRight';
    const commitPresses = commitKeys === 'ArrowLeft' ? 1 : 2;
    await session.evaluate(`(() => {
      const node = document.querySelectorAll(${JSON.stringify(handleSelector)})[${sourceIndex}];
      node.focus();
      return document.activeElement === node;
    })()`);
    await key('keyDown', 'Space');
    await key('keyUp', 'Space');
    await session.settle(400);
    for (let press = 1; press <= commitPresses; press += 1) {
      await key('keyDown', commitKeys);
      await key('keyUp', commitKeys);
      await session.settle(400);
      out.steps.push({
        action: `keyboard-commit-${commitKeys}-${press}`,
        state: await session.evaluate(keyboardStateProbe),
        dropTargets: await session.evaluate(dropTargetsProbe),
        a11y: await session.evaluate(a11yProbe),
      });
    }
    await key('keyDown', 'Space');
    await key('keyUp', 'Space');
    await session.settle(2500);
    out.steps.push({
      action: 'keyboard-drop',
      order: await session.evaluate(orderProbe),
      state: await session.evaluate(keyboardStateProbe),
      a11y: await session.evaluate(a11yProbe),
      mutations: mutations.slice(),
    });
    await shot(`${stem}-08-keyboard-dropped.png`);
  }
  tracking = false;
} else {
  out.steps.push({ action: 'skipped-drag', reason: 'fewer than 3 drag handles found' });
}

out.orderAfter = await session.evaluate(orderProbe);
out.wireMutations = mutations;
out.orderChanged = JSON.stringify(out.orderAfter) !== JSON.stringify(out.orderBefore);
if (!skipCommit) {
  await session.goto(`${base}${route}`);
  await session.settle(MODE === 'nudge' ? 25000 : 9000);
  out.orderAfterReload = await session.evaluate(orderProbe);
}

writeFileSync(
  new URL(`../parity/record-drag/${stem}-capture.json`, import.meta.url).pathname,
  JSON.stringify(out, null, 2),
);
console.log('handles', handleCount, 'orderBefore', out.orderBefore.map((c) => c.text).join(' | '));
console.log('orderAfter ', out.orderAfter.map((c) => c.text).join(' | '), 'changed=', out.orderChanged);
console.log('mutations during drag', mutations.length, mutations.map((m) => m.body.slice(0, 70)));
for (const step of out.steps) {
  const over = (step.dropTargets ?? []).filter((t) => t.dragOver === 'true').length;
  console.log('step', step.action, 'dragOverTargets=', over, 'draggingEls=', (step.dragging?.dragging ?? []).length, step.order ? step.order.map((c) => c.text).join('|') : '');
}
await session.close();
