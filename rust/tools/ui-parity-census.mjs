import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname } from 'node:path';
import { parseArgs } from 'node:util';

import { openSession } from './ui-parity-cdp.mjs';

const REFERENCE = process.env.REFERENCE_PARITY_ORIGIN ?? 'http://127.0.0.1:3001';
const NUDGE = process.env.NUDGE_PARITY_ORIGIN ?? 'http://127.0.0.1:3023';

const EMAIL_INPUT = 'input[autocomplete="email"], input[type="email"], input';

const clickSubmit = (session) => session.evaluate(`(() => {
  const button = document.querySelector('button[type="submit"]')
    ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
  if (!button) throw new Error('MISSING_SUBMIT');
  button.click();
  return true;
})();`);

async function signIn(session, credsPath, base) {
  const creds = JSON.parse(readFileSync(credsPath, 'utf8'));
  await session.goto(base + '/welcome');
  await session.wait('Boolean(document.querySelector("input"))', 30000);
  await session.fill(EMAIL_INPUT, creds.email);
  await session.settle(400);
  if (await session.evaluate('Boolean(document.querySelector("input[type=password]"))')) {
    await session.fill('input[type="password"]', creds.password);
    await session.settle(400);
    await clickSubmit(session);
  } else {
    await clickSubmit(session);
    await session.wait('Boolean(document.querySelector("input[type=password]"))', 20000);
    await session.fill('input[type="password"]', creds.password);
    await session.settle(400);
    await clickSubmit(session);
  }
  await session.wait('!location.pathname.startsWith("/welcome")', 30000);
}

const nodeReportSource = `
  const chain = (node) => {
    const parts = [];
    for (let cur = node; cur && cur !== document.body; cur = cur.parentElement) {
      const list = cur.getAttribute('class');
      parts.push(cur.tagName.toLowerCase()
        + (cur.id ? '#' + cur.id : '')
        + (list ? '.' + list.trim().split(/\\s+/).join('.') : ''));
    }
    return parts;
  };
  const styleOf = (node) => {
    const computed = getComputedStyle(node);
    const rect = node.getBoundingClientRect();
    return {
      tag: node.tagName,
      role: node.getAttribute('role'),
      rect: { x: Math.round(rect.x), y: Math.round(rect.y), width: Math.round(rect.width), height: Math.round(rect.height) },
      display: computed.display,
      position: computed.position,
      padding: computed.padding,
      alignItems: computed.alignItems,
      justifyContent: computed.justifyContent,
      background: computed.backgroundColor,
      overflow: computed.overflow,
      childCount: node.children.length,
      chain: chain(node),
    };
  };`;

const censusScript = `(() => {
  const bump = (map, key) => { map[key] = (map[key] ?? 0) + 1; return map; };
  const all = [...document.querySelectorAll('body *')];
  const classes = {};
  const roles = {};
  const tags = {};
  const ids = {};
  for (const node of all) {
    bump(tags, node.tagName.toLowerCase());
    if (node.id) bump(ids, node.id.replace(/[^a-zA-Z0-9_-]/g, '').replace(/\\d+/g, 'N'));
    const role = node.getAttribute('role');
    if (role) bump(roles, role);
    const list = node.getAttribute('class');
    if (!list) continue;
    for (const name of list.trim().split(/\\s+/)) {
      if (name) bump(classes, name);
    }
  }
${nodeReportSource}
  return {
    url: location.href,
    title: document.title,
    mediaScheme: globalThis.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light',
    bodyBackground: getComputedStyle(document.body).backgroundColor,
    counts: {
      elements: all.length,
      tags: Object.fromEntries(Object.entries(tags).sort((a, b) => b[1] - a[1]).slice(0, 30)),
      roles,
      classes: Object.fromEntries(Object.entries(classes)
        .filter(([name]) => !/^s[a-z0-9]{5,}$/.test(name))
        .sort((a, b) => b[1] - a[1]).slice(0, 120)),
      ids: Object.fromEntries(Object.entries(ids).sort((a, b) => b[1] - a[1]).slice(0, 30)),
    },
  };
})();`;

function probeScript(selectors) {
  return `(() => {${nodeReportSource}
  const out = {};
  const map = ${JSON.stringify(selectors)};
  for (const [name, selector] of Object.entries(map)) {
    let matches = [];
    let error = null;
    try {
      matches = [...document.querySelectorAll(selector)];
    } catch (bad) {
      error = bad.message;
    }
    out[name] = { selector, error, count: matches.length, first: matches[0] ? styleOf(matches[0]) : null };
  }
  return out;
})();`;
}

function subtreeScript(selector, maxDepth) {
  return `(() => {
  const root = document.querySelector(${JSON.stringify(selector)});
  if (!root) return 'NO NODE for ' + ${JSON.stringify(selector)};
  const name = (node) => node.tagName.toLowerCase()
    + (node.id ? '#' + node.id.replace(/[0-9a-f]{8}-[0-9a-f-]{27}/g, '<uuid>') : '')
    + (node.getAttribute('role') ? '[role=' + node.getAttribute('role') + ']' : '')
    + (() => { const list = node.getAttribute('class'); return list ? '.' + list.trim().split(/\\s+/).join('.') : ''; })();
  const walk = (node, depth) => {
    const rect = node.getBoundingClientRect();
    const text = [...node.childNodes].filter((c) => c.nodeType === 3).map((c) => c.textContent.trim()).join(' ');
    const lines = ['  '.repeat(depth) + name(node) + (text ? ' "' + text.slice(0, 40) + '"' : '')
      + ' ' + Math.round(rect.x) + ',' + Math.round(rect.y) + ' ' + Math.round(rect.width) + 'x' + Math.round(rect.height)];
    if (depth >= ${JSON.stringify(maxDepth)}) return lines;
    return lines.concat([...node.children].flatMap((child) => walk(child, depth + 1)));
  };
  return walk(root, 0).join('\\n');
})();`;
}

const { values: options } = parseArgs({
  options: {
    surface: { type: 'string', default: 'reference' },
    route: { type: 'string', default: '/objects/people' },
    ready: { type: 'string' },
    selector: { type: 'string', multiple: true, default: [] },
    subtree: { type: 'string' },
    depth: { type: 'string', default: '6' },
    creds: { type: 'string' },
    signedIn: { type: 'boolean', default: true },
    skipSignIn: { type: 'boolean', default: false },
    email: { type: 'string' },
    port: { type: 'string', default: '9461' },
    scheme: { type: 'string' },
    out: { type: 'string' },
  },
});

const base = options.surface === 'nudge' ? NUDGE : REFERENCE;
const session = await openSession({ port: Number(options.port), colorScheme: options.scheme });
try {
  if (options.signedIn && !options.skipSignIn && !options.email) {
    const credsPath = options.creds ?? (options.surface === 'nudge'
      ? (process.env.NUDGE_PARITY_CREDS ?? '/tmp/nudge-parity-creds.json')
      : (process.env.REFERENCE_PARITY_CREDS ?? '/tmp/nudge-ref-creds.json'));
    await signIn(session, credsPath, base);
  }
  await session.goto(base + options.route);
  if (options.email) {
    await session.wait('Boolean(document.querySelector("input"))', 30000);
    await session.settle(800);
    await session.fill('input[autocomplete="email"], input[type="email"], input', options.email);
    await session.settle(400);
    await session.evaluate(`(() => {
      const button = document.querySelector('button[type="submit"]');
      if (!button) throw new Error('MISSING_SUBMIT');
      button.click();
      return true;
    })();`);
    const step = await session.wait('Boolean(document.querySelector("input[type=password]"))', 20000);
    console.log(`ADVANCED_TO_PASSWORD=${step ? 'yes' : 'no'}`);
  }
  if (options.ready) {
    const hit = await session.wait(options.ready, 45000);
    console.log(`READY ${options.surface}=${hit ? 'ready' : 'TIMEOUT'}`);
  }
  await session.settle(1500);
  const census = await session.evaluate(censusScript);
  const probeMap = Object.fromEntries(options.selector.map((entry, index) => {
    const split = entry.indexOf('=');
    return split > 0 ? [entry.slice(0, split), entry.slice(split + 1)] : [String(index), entry];
  }));
  const probes = options.selector.length ? await session.evaluate(probeScript(probeMap)) : {};
  const report = { surface: options.surface, base, route: options.route, ...census, probes };
  const json = JSON.stringify(report, null, 2);
  const target = options.out ?? `/tmp/ui-parity-census-${options.surface}.json`;
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, json + '\n');
  console.log(`WROTE ${target}`);
  if (options.subtree) {
    const dump = await session.evaluate(subtreeScript(options.subtree, Number(options.depth)));
    const textTarget = target.replace(/\.json$/, '') + '-subtree.txt';
    writeFileSync(textTarget, dump + '\n');
    console.log(`WROTE ${textTarget}`);
  }
} finally {
  await session.close();
}
