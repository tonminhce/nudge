import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const MODE = process.env.PARITY_MODE ?? 'reference';
const CREDS_PATH = process.env.PARITY_CREDS
  ?? (MODE === 'reference' ? '/tmp/nudge-ref-creds.json' : '/tmp/nudge-empty-states-creds.json');
const OUT_DIR = process.env.PARITY_OUT ?? 'parity/ui';
const SUFFIX = process.env.PARITY_SUFFIX ?? '2026-12-01';
const PAGES = JSON.parse(
  process.env.PARITY_PAGES
    ?? '[{"name":"empty","path":"/objects/opportunities"},{"name":"aggregates","path":"/objects/people"}]',
);

const creds = JSON.parse(readFileSync(CREDS_PATH, 'utf8'));
const origin = creds.origin ?? process.env.PARITY_ORIGIN;
if (!origin) throw new Error('no origin in creds and PARITY_ORIGIN unset');

const STYLE_KEYS = [
  'display', 'position', 'flexDirection', 'alignItems', 'justifyContent', 'gap',
  'width', 'height', 'minHeight', 'maxWidth', 'maxHeight', 'padding', 'margin',
  'border', 'borderRadius', 'color', 'backgroundColor', 'fontFamily', 'fontSize',
  'fontWeight', 'lineHeight', 'textAlign', 'whiteSpace', 'overflow', 'opacity',
  'zIndex', 'transform', 'animationName', 'animationDuration', 'animationTimingFunction',
];

const extractor = (rootExpr) => `(() => {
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
  const walk = (node, depth) => {
    const attributes = {};
    for (const attribute of node.attributes) {
      if (attribute.name !== 'style' && attribute.name !== 'srcset') {
        attributes[attribute.name] = attribute.value;
      }
    }
    const entry = {
      depth,
      tag: node.tagName.toLowerCase(),
      attributes,
      ownText: clean([...node.childNodes].filter((child) => child.nodeType === 3)
        .map((child) => child.textContent).join(' ')),
      text: clean(node.textContent),
      box: box(node),
      style: Object.fromEntries(keys.map((key) => [key, getComputedStyle(node)[key]])),
    };
    if (node.tagName === 'IMG') {
      entry.src = node.getAttribute('src');
      entry.currentSrc = node.currentSrc;
    }
    entry.children = [...node.children].map((child) => walk(child, depth + 1));
    return entry;
  };
  const root = (${rootExpr});
  return root ? walk(root, 0) : null;
})()`;

const ancestorChain = (rootExpr) => `(() => {
  const keys = ['height', 'minHeight', 'maxHeight', 'display', 'flexDirection', 'flex', 'position', 'overflow', 'alignItems', 'justifyContent'];
  const chain = [];
  let node = (${rootExpr});
  while (node && chain.length < 12) {
    const computed = getComputedStyle(node);
    const rect = node.getBoundingClientRect();
    chain.push({
      tag: node.tagName.toLowerCase(),
      class: (node.getAttribute('class') ?? '').trim(),
      id: node.id,
      box: { width: +rect.width.toFixed(1), height: +rect.height.toFixed(1), y: +rect.y.toFixed(1) },
      style: Object.fromEntries(keys.map((key) => [key, computed[key]])),
    });
    node = node.parentElement;
  }
  return chain;
})()`;

const ROOTS = {
  reference: {
    empty: `(() => {
      const image = [...document.querySelectorAll('img[alt=""]')]
        .find((node) => /placeholders/.test(node.getAttribute('src') ?? ''));
      return image ? image.parentElement.parentElement : null;
    })()`,
    footer: `(() => {
      const cell = document.querySelector('[class*="footer-cell"]');
      return cell ? cell.parentElement : null;
    })()`,
  },
  nudge: {
    empty: 'document.querySelector(".record-grid-empty")',
    footer: 'document.querySelector(".record-table-aggregates")',
  },
};

const parallaxProbe = `(() => {
  const el = [...document.querySelectorAll('img')]
    .find((node) => (node.getAttribute('src') ?? '').includes('/moving-image/'));
  if (!el) return null;
  const before = {
    x: el.style.getPropertyValue('--parallax-x'),
    y: el.style.getPropertyValue('--parallax-y'),
  };
  window.dispatchEvent(new MouseEvent('mousemove', { clientX: 1000, clientY: 300 }));
  const moved = {
    x: el.style.getPropertyValue('--parallax-x'),
    y: el.style.getPropertyValue('--parallax-y'),
  };
  document.dispatchEvent(new MouseEvent('mouseleave'));
  const left = {
    x: el.style.getPropertyValue('--parallax-x'),
    y: el.style.getPropertyValue('--parallax-y'),
  };
  return { before, moved, left };
})()`;

const session = await openSession({
  port: Number(process.env.PARITY_CDP_PORT ?? 9347),
  width: Number(process.env.PARITY_WIDTH ?? 1440),
  height: Number(process.env.PARITY_HEIGHT ?? 900),
});

const settled = async (predicate, label, timeoutMs = 40000) => {
  if (!(await session.wait(predicate, timeoutMs))) throw new Error(`TIMEOUT ${label}`);
};

await session.goto(`${origin}/welcome`);
await settled('document.readyState === "complete"', 'welcome load');

const gridReady = 'Boolean(document.querySelector("[class*=\\"record-index\\"]"))';

const signedIn = async () => await session.wait(gridReady, 12000);

const formLogin = async () => {
  const clickText = (matcher) => session.evaluate(`(() => {
    const pattern = ${matcher};
    const node = [...document.querySelectorAll('button, a')]
      .filter((element) => pattern.test((element.textContent ?? '').trim()))
      .sort((left, right) => left.children.length - right.children.length)[0];
    if (!node) return false;
    node.click();
    return true;
  })()`);
  await session.evaluate(`(() => {
    const node = [...document.querySelectorAll('button, a, div, span, p')]
      .filter((element) => /^continue$/i.test((element.textContent ?? '').trim()))
      .sort((left, right) => left.children.length - right.children.length)[0];
    if (node) node.click();
    return Boolean(node);
  })()`);
  await settled(`Boolean(document.querySelector('input'))`, 'email input');
  await session.evaluate(`(() => {
    const node = [...document.querySelectorAll('input')]
      .find((input) => /email/i.test(input.placeholder ?? '')) ?? document.querySelector('input');
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    setter.call(node, ${JSON.stringify(creds.email)});
    node.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  })()`);
  await session.settle(800);
  await clickText('/^sign in$|^continue$/i');
  await settled(`Boolean(document.querySelector('input[type=password]'))`, 'password input');
  await session.evaluate(`(() => {
    const node = document.querySelector('input[type=password]');
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    setter.call(node, ${JSON.stringify(creds.password)});
    node.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  })()`);
  await session.settle(800);
  await clickText('/^sign in$|^log in$|^continue$/i');
  await session.settle(3000);
};

if (MODE === 'nudge') {
  if (creds.accessToken) {
    await session.storage({
      'nudge.token': creds.accessToken,
      'nudge.workspaceId': creds.workspaceId,
    });
  }
  await session.goto(`${origin}/objects/people`);
  if (!(await signedIn())) {
    await session.goto(`${origin}/welcome`);
    await settled('document.readyState === "complete"', 'sign-in load');
    await session.settle(2500);
    await formLogin();
    await session.goto(`${origin}/objects/people`);
    if (!(await signedIn())) {
      const state = await session.evaluate('JSON.stringify({url: location.href, text: (document.body.innerText ?? "").slice(0, 400), inputs: [...document.querySelectorAll("input")].map((input) => input.type + ":" + (input.placeholder ?? ""))})');
      throw new Error(`NUDGE_SESSION_REJECTED ${state}`);
    }
  }
} else {
  if (creds.accessToken) {
    await session.evaluate(`(() => {
      document.cookie = 'accessToken=' + ${JSON.stringify(creds.accessToken)} + '; path=/; max-age=3600';
      document.cookie = 'refreshToken=' + ${JSON.stringify(creds.refreshToken ?? '')} + '; path=/; max-age=604800';
      return true;
    })()`);
    await session.goto(`${origin}/objects/people`);
  }
  if (!(await signedIn())) {
    await session.goto(`${origin}/welcome`);
    await settled('document.readyState === "complete"', 'sign-in load');
    await session.settle(2500);
    await formLogin();
    await session.goto(`${origin}/objects/people`);
    if (!(await signedIn())) {
      const state = await session.evaluate('JSON.stringify({url: location.href, text: (document.body.innerText ?? "").slice(0, 400), inputs: [...document.querySelectorAll("input")].map((input) => input.type + ":" + (input.placeholder ?? ""))})');
      throw new Error(`REFERENCE_AUTH_REJECTED ${state}`);
    }
  }
}

mkdirSync(OUT_DIR, { recursive: true });
const index = [];

for (const page of PAGES) {
  await session.goto(`${origin}${page.path}`);
  await settled(gridReady, `${page.name} grid`);
  await settled('!document.body.innerText.includes("Loading")', `${page.name} loaded`);
  await session.settle(2500);
  const roots = ROOTS[MODE === 'nudge' ? 'nudge' : 'reference'];
  const emptyExpr = roots.empty;
  const emptyState = await session.evaluate(extractor(emptyExpr));
  const emptyAncestors = await session.evaluate(ancestorChain(emptyExpr));
  const aggregateFooter = await session.evaluate(extractor(roots.footer));
  const parallax = emptyState ? await session.evaluate(parallaxProbe) : null;
  const capture = {
    side: MODE,
    referenceVersion: MODE === 'nudge' ? undefined : '2.61.0',
    capturedAt: new Date().toISOString(),
    source: `${origin}${page.path}`,
    viewport: { width: session.width, height: session.height },
    title: await session.evaluate('document.title'),
    bodyText: (await session.evaluate('document.body.innerText')).replace(/\n{2,}/g, '\n'),
    emptyState,
    emptyAncestors,
    aggregateFooter,
    parallax,
  };
  const png = await session.tab.screenshot();
  const base = `${OUT_DIR}/empty-state-${MODE}-${page.name}-${SUFFIX}`;
  writeFileSync(`${base}.png`, png);
  writeFileSync(`${base}.json`, JSON.stringify(capture, null, 2));
  index.push({ page: page.name, path: page.path, json: `${base}.json`, png: `${base}.png` });
  console.log(`=== ${MODE} ${page.name} ${page.path} ===`);
  console.log('empty:', emptyState ? emptyState.text.slice(0, 200) : '(none)');
  console.log('footer:', aggregateFooter ? aggregateFooter.text.slice(0, 200) : '(none)');
}

await session.close();
writeFileSync(`${OUT_DIR}/empty-state-${MODE}-index-${SUFFIX}.json`, JSON.stringify(index, null, 2));
console.log(`wrote ${index.length} captures`);
