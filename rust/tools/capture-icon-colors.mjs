import { readFileSync, writeFileSync } from 'node:fs';

import { openSession, writeFile } from './ui-parity-cdp.mjs';

const ORIGIN = process.env.CAPTURE_ORIGIN;
const CREDS = process.env.CAPTURE_CREDS;
const OUT = process.env.CAPTURE_OUT;
const ROUTE = process.env.CAPTURE_ROUTE ?? '/objects/people';
const THEME = process.env.CAPTURE_THEME ?? 'light';
const LABEL = process.env.CAPTURE_LABEL ?? 'capture';

if (!ORIGIN || !CREDS || !OUT) {
  throw new Error('CAPTURE_ORIGIN, CAPTURE_CREDS and CAPTURE_OUT are required');
}

const creds = JSON.parse(readFileSync(CREDS, 'utf8'));

const TOKENS = [
  '--t-font-color-primary',
  '--t-font-color-secondary',
  '--t-font-color-tertiary',
  '--t-font-color-light',
  '--t-font-color-extra-light',
  '--t-color-blue',
  '--t-color-red11',
];

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const wait = async (predicate, timeoutMs = 30000) => {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await predicate()) return true;
    await delay(250);
  }
  return false;
};

const probes = JSON.parse(process.env.CAPTURE_PROBES ?? '[]');
const sweepClasses = (process.env.CAPTURE_SWEEP_CLASSES ?? '')
  .split(',')
  .map((value) => value.trim())
  .filter(Boolean);

const readColors = (probeList, tokenList, theme, sweepClasses) => {
  const rootSelector = theme === 'dark' ? '.dark' : '.light';
  const themed = document.querySelector(rootSelector) ?? document.documentElement;
  const rootStyle = getComputedStyle(themed);
  const tokens = {};
  for (const token of tokenList) tokens[token] = rootStyle.getPropertyValue(token).trim();
  const icon = {};
  for (const item of probeList) {
    const node = document.querySelector(item.selector);
    if (!node) {
      icon[item.label] = { found: false };
      continue;
    }
    const svg = node.matches('svg') ? node : node.querySelector('svg');
    const computed = getComputedStyle(svg ?? node);
    icon[item.label] = {
      found: true,
      color: computed.color,
      stroke: svg ? computed.stroke : null,
      strokeAttr: svg ? svg.getAttribute('stroke') : null,
    };
  }
  const sweep = {};
  for (const className of sweepClasses) {
    const nodes = [...document.querySelectorAll('svg.' + className)];
    sweep[className] = nodes.slice(0, 10).map((node, index) => {
      const computed = getComputedStyle(node);
      const context = [];
      let element = node.parentElement;
      for (let depth = 0; depth < 4 && element; depth += 1) {
        const classNameValue =
          typeof element.className === 'string' ? element.className : element.getAttribute('class') ?? '';
        context.push(classNameValue.split(' ').filter(Boolean).slice(0, 3).join('.') || element.tagName);
        element = element.parentElement;
      }
      return {
        index,
        stroke: computed.stroke,
        color: computed.color,
        strokeAttr: node.getAttribute('stroke'),
        context: context.join(' < '),
      };
    });
  }
  const svgs = [...document.querySelectorAll('svg')].slice(0, 40).map((node, index) => {
    const computed = getComputedStyle(node);
    const context = [];
    let element = node.parentElement;
    for (let depth = 0; depth < 5 && element; depth += 1) {
      const classNameValue =
        typeof element.className === 'string' ? element.className : element.getAttribute('class') ?? '';
      context.push(classNameValue.split(' ').filter(Boolean).slice(0, 2).join('.') || element.tagName);
      element = element.parentElement;
    }
    return {
      index,
      class: node.getAttribute('class'),
      stroke: computed.stroke,
      strokeAttr: node.getAttribute('stroke'),
      context: context.join(' < '),
    };
  });
  const grid = (() => {
    const headers = [
      ...document.querySelectorAll('[role=columnheader], th, .record-header-cell'),
    ]
      .map((node) => (node.textContent ?? '').trim())
      .filter((text) => text.length > 0);
    const rows = [...document.querySelectorAll('[role=row], .record-table-row')]
      .slice(0, 3)
      .map((row) =>
        [...row.querySelectorAll('[role=cell], .record-table-cell')]
          .map((cell) => (cell.textContent ?? '').trim())
          .filter((text) => text.length > 0),
      );
    const addNew = [...document.querySelectorAll('button, [role=row], div, span')]
      .filter((node) => /^(add new|add record)$/i.test((node.textContent ?? '').trim()))
      .map((node) => (node.textContent ?? '').trim());
    const addNewRow = [...document.querySelectorAll('.record-table-add-new, [role=row]')]
      .map((node) => (node.textContent ?? '').trim())
      .filter((text) => /^add\b/i.test(text));
    return { headers, rows, addNew, addNewRow };
  })();
  return JSON.stringify({ tokens, icon, sweep, svgs, grid }, null, 2);
};

const session = await openSession({ port: 9350 + (process.pid % 120) });

const pageDiagnostics = async () => JSON.parse(
  await session.evaluate(`(() => JSON.stringify({
    href: location.href,
    protocol: location.protocol,
    readyState: document.readyState,
    errorPage: location.protocol === 'chrome-error:',
    rootChildren: document.querySelector('#root')?.children.length ?? null,
    inputCount: document.querySelectorAll('input').length,
    title: document.title,
  }))()`),
);

// Navigation failures land on a chrome-error interstitial whose origin is
// opaque, so any localStorage access would throw a confusing SecurityError.
const requireMountedApp = async (step) => {
  const state = await pageDiagnostics();
  if (state.errorPage || state.rootChildren === null || state.rootChildren === 0) {
    throw new Error(
      `${LABEL}: app never mounted before ${step}; ` +
        `href=${state.href} readyState=${state.readyState} ` +
        `errorPage=${state.errorPage} rootChildren=${state.rootChildren} ` +
        `title=${JSON.stringify(state.title)} — is ${ORIGIN} serving this origin?`,
    );
  }
  return state;
};

try {
  await session.goto(`${ORIGIN}/welcome`);
  const mounted = async () => await session.evaluate(
    'Boolean(document.querySelector("#root") && document.querySelector("#root").children.length > 0)',
  );
  if (!(await wait(mounted, 30000))) {
    await requireMountedApp('initial load');
  }
  const hasInput = async () => await session.evaluate('Boolean(document.querySelector("input"))');
  if (!(await hasInput())) {
    await session.evaluate(`(() => {
      const element = [...document.querySelectorAll('button, a, div, span, p')]
        .filter((node) => /^continue$/i.test((node.textContent ?? '').trim()))
        .sort((a, b) => a.children.length - b.children.length)[0];
      element?.click();
      return Boolean(element);
    })();`);
  }
  if (!(await wait(hasInput, 30000))) {
    await requireMountedApp('sign-in form');
  }
  await session.settle(800);
  const preAuth = JSON.parse(
    await session.evaluate(
      `(${readColors.toString()})(${JSON.stringify([{ label: 'login_icon', selector: 'svg' }])}, ${JSON.stringify(TOKENS)}, ${JSON.stringify(THEME)}, ${JSON.stringify(sweepClasses)})`,
    ),
  );
  try {
    await session.evaluate(`(() => {
      localStorage.setItem('nudge.theme', ${JSON.stringify(THEME)});
      return true;
    })();`);
  } catch (error) {
    const state = await pageDiagnostics();
    throw new Error(
      `${LABEL}: localStorage seed failed at ${state.href} (${state.protocol}); ${error.message}`,
    );
  }
  await session.settle(300);
  await session.focus(
    'input[autocomplete="email"], input[type="email"], input[placeholder*="mail" i], input',
  );
  await session.insertText(creds.email);
  await session.settle(300);
  await session.clickText('continue|sign in|log in|next');
  const hasPassword = await wait(
    async () => await session.evaluate('Boolean(document.querySelector("input[type=password]"))'),
    20000,
  );
  if (hasPassword) {
    await session.focus('input[type=password]');
    await session.insertText(creds.password);
    await session.settle(300);
    await session.clickText('sign in|log in|continue');
  }
  const authed = await wait(
    async () => await session.evaluate('Boolean(location.pathname && !location.pathname.startsWith("/welcome"))'),
    30000,
  );

  await session.goto(`${ORIGIN}${ROUTE}`);
  await wait(
    async () => await session.evaluate('Boolean(document.querySelector(".workspace-shell, main, [class*=record-index], [class*=RecordIndex], svg"))'),
    20000,
  );
  await session.settle(1200);

  if (process.env.CAPTURE_OPEN_VIEW_PICKER === '1') {
    await session.evaluate(`(() => {
      const trigger = [...document.querySelectorAll('button')]
        .find((node) => /tabler-icon-chevron-down/.test(node.innerHTML ?? '') && node.className.includes('view-picker'));
      trigger?.click();
      return Boolean(trigger);
    })();`);
    await session.settle(1500);
  }

  if (process.env.CAPTURE_OPEN_COMMAND_MENU === '1') {
    await session.evaluate(`(() => {
      const trigger = [...document.querySelectorAll('button, [role=button], a')]
        .find((node) => /search|command/i.test(node.getAttribute('aria-label') ?? node.textContent ?? ''));
      trigger?.click();
      return Boolean(trigger);
    })();`);
    await session.settle(1500);
  }

  const colors = await session.evaluate(
    `(${readColors.toString()})(${JSON.stringify(probes)}, ${JSON.stringify(TOKENS)}, ${JSON.stringify(THEME)}, ${JSON.stringify(sweepClasses)})`,
  );
  const parsed = JSON.parse(colors);
  const result = { label: LABEL, origin: ORIGIN, route: ROUTE, theme: THEME, authed, preAuth, route_capture: parsed };
  writeFileSync(OUT, JSON.stringify(result, null, 2));
  await writeFile(OUT.replace(/\.json$/, '.png'), await session.tab.screenshot());
  console.log(`${LABEL} wrote ${OUT} (authed=${authed})`);
  console.log(JSON.stringify({ preAuth: preAuth.tokens, routeTokens: parsed.tokens, routeIcons: parsed.icon, sweep: parsed.sweep, grid: parsed.grid }, null, 2));
} finally {
  await session.close();
}
