import { readFileSync } from 'node:fs';
import { parseArgs } from 'node:util';

import { openSession } from './ui-parity-cdp.mjs';
import { captureSurface, diffSurfaces, formatDiff, saveCapture, saveDiff } from './ui-parity-harness.mjs';

const REFERENCE = process.env.REFERENCE_PARITY_ORIGIN ?? 'http://127.0.0.1:3001';
const NUDGE = process.env.NUDGE_PARITY_ORIGIN
  ?? `http://127.0.0.1:${process.env.NUDGE_PARITY_PORT ?? 3023}`;

// Every surface sits behind these two waits. They were inline literals; naming them lets the saved capture state
// which waits carried a reading. The values are unchanged - this is a stamp, not a timing change.
const POST_NAVIGATION_SETTLE_MS = 1200;
const READY_POLL_CEILING_MS = 30000;

const BRAND_PATTERN = /nudge|twenty|my workspace/i;

const ATTR_IGNORES = ['attributes.class', 'attributes.id', 'attributes.style', 'attributes.for'];

const CREDS = {
  reference: process.env.REFERENCE_PARITY_CREDS ?? '/tmp/nudge-ref-creds.json',
  nudge: process.env.NUDGE_PARITY_CREDS ?? '/tmp/nudge-parity-creds.json',
};

function credsEmail(surface) {
  try {
    return JSON.parse(readFileSync(CREDS[surface], 'utf8')).email ?? null;
  } catch {
    return null;
  }
}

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

const scenarios = {
  welcome: {
    route: '/welcome',
    requires: ['form', 'input'],
    ignoreSelectors: [...ATTR_IGNORES, 'selectors.*.svg.markup.innerHTML'],
    textSelectors: ['badgeFallback', 'headingText'],
    reference: {
      layout: '.swdi819',
      brand: '.f5jqen4',
      logo: 'a[href="/welcome"]',
      badgeWrap: 'div:has(> span[class^="_root_"])',
      badge: 'span[class^="_root_"]',
      badgeFallback: 'span[class^="_fallback_"]',
      headingWrap: '.sfyinng',
      headingText: '.sfyinng > div > div',
      form: 'form',
      field: '.svbhmn0',
      input: 'input[autocomplete="email"]',
      btnWrap: '.su9hunl',
      submit: 'button[type="submit"]',
      footer: 'div:has(> a[href*="privacy"])',
      privacy: 'a[href*="privacy"]',
      terms: 'a[href*="terms"]',
    },
    nudge: {
      layout: '.auth-layout',
      brand: '.auth-animated',
      logo: '.auth-logo',
      badgeWrap: '.auth-workspace-badge-wrap',
      badge: '.auth-workspace-badge',
      badgeFallback: '.auth-workspace-badge > span',
      headingWrap: '.auth-heading',
      headingText: '.auth-heading-text',
      form: '.auth-form',
      field: '.auth-field',
      input: '.auth-input',
      btnWrap: '.auth-submit-row',
      submit: '.auth-submit',
      footer: '.auth-footer',
      privacy: 'a[href*="privacy"]',
      terms: 'a[href*="terms"]',
    },
  },
  signin: {
    route: '/welcome',
    requires: ['input', 'submit'],
    // A focus does not change the page, so the old prepare captured the welcome screen twice. Typing a
    // valid address moves this form into its filled state (submit enabled, value shown) on both sides
    // without submitting, so no account state is created on the read-only reference.
    prepare: (tab, context) => tab.fill('input[autocomplete="email"]', context.email),
    email: 'parity-1795757388@nudge.test',
    ignoreSelectors: [...ATTR_IGNORES, 'selectors.*.svg.markup.innerHTML'],
    textSelectors: ['badgeFallback', 'headingText'],
    reference: {
      layout: '.swdi819',
      headingText: '.sfyinng > div > div',
      field: '.svbhmn0',
      input: 'input[autocomplete="email"]',
      submit: 'button[type="submit"]',
    },
    nudge: {
      layout: '.auth-layout',
      headingText: '.auth-heading-text',
      field: '.auth-field',
      input: '.auth-input',
      submit: '.auth-submit',
    },
  },
  password: {
    route: '/welcome',
    requires: ['password', 'forgot'],
    email: 'parity-1795757388@nudge.test',
    prepare: async (tab, context) => {
      await tab.fill('input[autocomplete="email"]', context.email);
      await tab.click('button[type="submit"]');
      await tab.wait('Boolean(document.querySelector("input[type=password]"))', 12000);
      await tab.settle(700);
    },
    ignoreSelectors: [...ATTR_IGNORES, 'selectors.*.svg.markup.innerHTML', 'selectors.*.attributes.placeholder', 'selectors.*.attributes.aria-describedby', 'selectors.*.attributes.type'],
    textSelectors: ['headingText', 'badgeGlyph', 'hint'],
    reference: {
      layout: '.swdi819',
      headingText: '.sfyinng > div > div',
      form: 'form',
      email: 'input[autocomplete="email"]',
      passwordWrap: '.s1773qnc',
      password: 'input[type="password"]',
      submit: 'button[type="submit"]',
      forgot: '.scp97ch > button',
      focused: ':focus',
    },
    nudge: {
      layout: '.auth-layout',
      headingText: '.auth-heading-text',
      form: '.auth-form',
      email: '.auth-field .auth-input',
      passwordWrap: '.auth-password',
      password: 'input[type="password"]',
      submit: '.auth-submit',
      forgot: '.auth-forgot',
      focused: ':focus',
    },
  },
  toast: {
    route: '/welcome',
    requires: ['toast', 'countdown'],
    email: 'parity-1795757388@nudge.test',
    prepare: async (tab, context) => {
      await tab.fill('input[autocomplete="email"]', context.email);
      await tab.click('button[type="submit"]');
      await tab.wait('Boolean(document.querySelector("input[type=password]"))', 12000);
      await tab.clickText('Forgot your password');
      await tab.wait('Boolean(document.querySelector("[class*=toast], [role=status]"))', 12000);
      // The countdown width is the animation itself: captured while running, each surface is sampled
      // at its own instant, so the geometry legs measured elapsed time rather than layout. Both
      // surfaces report the same 6000ms linear timing, so pinning the clock at one progress makes the
      // width legs comparable instead of random.
      await tab.evaluate(`(() => {
        document.getAnimations().forEach((animation) => {
          animation.currentTime = 1500;
          animation.pause();
        });
        return document.getAnimations().length;
      })();`);
    },
    settleMs: 250,
    ignoreSelectors: [...ATTR_IGNORES, 'selectors.*.svg.markup.innerHTML', 'selectors.*.animationName', 'selectors.*.animationDuration'],
    textSelectors: [],
    reference: {
      viewport: 'body > div[class*="1q2cc_"]',
      item: '[class^="_item_1q2cc"]',
      content: '[class^="_itemContent_1q2cc"]',
      toast: '#toast-1',
      progress: '[class^="_progress_181ka"]',
      countdown: '[class^="_countdown_"]',
      header: '[class^="_header_181ka"]',
      icon: '[class^="_icon_181ka"]',
      message: '[class^="_message_181ka"]',
      actions: '[class^="_actions_181ka"]',
      close: '[class*="closeButton"]',
    },
    nudge: {
      viewport: '.t-toast-viewport',
      item: '.t-toast-item',
      content: '.t-toast-item-content',
      toast: '.t-toast',
      progress: '.t-toast-progress',
      countdown: '.t-toast-countdown',
      header: '.t-toast-header',
      icon: '.t-toast-icon',
      message: '.t-toast-message',
      actions: '.t-toast-actions',
      close: '.t-toast-dismiss',
    },
  },
  'welcome-common': {
    route: '/welcome',
    requires: ['form', 'input'],
    visualOnly: true,
    ignoreSelectors: [...ATTR_IGNORES],
    textSelectors: [],
    reference: {
      body: 'body',
      form: 'form',
      input: 'form input',
      button: 'form button',
      privacy: 'a[href*="privacy"]',
      terms: 'a[href*="terms"]',
    },
    nudge: {
      body: 'body',
      form: 'form',
      input: 'form input',
      button: 'form button',
      privacy: 'a[href*="privacy"]',
      terms: 'a[href*="terms"]',
    },
  },
  objects: {
    route: '/objects/people',
    requires: ['container', 'rowFirst'],
    signedIn: true,
    ready: 'Boolean(document.querySelector(".record-table-row, .table-cell"))',
    signIn: {
      reference: CREDS.reference,
      nudge: CREDS.nudge,
    },
    ignoreSelectors: [...ATTR_IGNORES, 'selectors.*.svg.markup.innerHTML'],
    textSelectors: [],
    reference: {
      container: '[id^="record-table-people"]',
      headerName: '.header-cell.record-table-column-field-0',
      headerEmails: '.header-cell.record-table-column-field-1',
      headerActor: '.header-cell.record-table-column-field-2',
      headerCreated: '.header-cell.record-table-column-field-5',
      headerAddColumn: '.header-cell.record-table-column-add-column-button',
      rowFirst: 'div:has(> .table-cell-0-0)',
      rowName: '.record-table-column-field-0 .record-table-cell-display',
      rowEmails: '.record-table-column-field-1 .record-table-cell-display',
      rowActor: '.record-table-column-field-2 .record-table-cell-display',
      rowCreated: '.record-table-column-field-5 .record-table-cell-display',
    },
    nudge: {
      container: '.record-table',
      headerName: '.header-cell.record-table-column-field-0',
      headerEmails: '.header-cell.record-table-column-field-1',
      headerActor: '.header-cell.record-table-column-field-2',
      headerCreated: '.header-cell.record-table-column-field-5',
      headerAddColumn: '.header-cell.record-table-column-add-column-button',
      rowFirst: '.record-table-row',
      rowName: '.record-table-row > .record-table-cell:nth-child(3) .record-table-cell-display',
      rowEmails: '.record-table-row > .record-table-cell:nth-child(4) .record-table-cell-display',
      rowActor: '.record-table-row > .record-table-cell:nth-child(5) .record-table-cell-display',
      rowCreated: '.record-table-row > .record-table-cell:nth-child(8) .record-table-cell-display',
    },
  },
};

const outlineScript = `(() => {
  const name = (node) => node.tagName.toLowerCase()
    + (node.id ? '#' + node.id : '')
    + (node.className && typeof node.className === 'string' ? '.' + node.className.trim().split(/\\s+/).join('.') : '');
  const walk = (node, depth) => {
    if (depth > 14) return [];
    const text = [...node.childNodes].filter((c) => c.nodeType === 3).map((c) => c.textContent.trim()).join(' ');
    const rect = node.getBoundingClientRect();
    const line = '  '.repeat(depth) + name(node) + (text ? ' "' + text.slice(0, 60) + '"' : '')
      + ' ' + Math.round(rect.x) + ',' + Math.round(rect.y) + ' ' + Math.round(rect.width) + 'x' + Math.round(rect.height);
    return [line].concat([...node.children].flatMap((child) => walk(child, depth + 1)));
  };
  const root = document.querySelector('#root');
  return root ? walk(root, 0).join('\\n') : 'NO ROOT';
})();`;

function ignoresFor(scenario) {
  const keys = Object.keys(scenario.nudge);
  const names = ['document.title', 'document.url', 'document.bodyBackground', 'document.bodyFont'];
  for (const suffix of scenario.ignoreSelectors ?? []) {
    const tail = suffix.replace(/^selectors\.\*\./, '').replace(/^\*\./, '');
    for (const key of keys) names.push(`selectors.${key}.${tail}`);
  }
  for (const key of scenario.textSelectors ?? []) names.push(`selectors.${key}.text`);
  return [...new Set(names)];
}

async function runScenario(name, scenario, options) {
  const surfaces = {};
  const sessions = [];
  try {
    for (const [surface, base, selectors] of [['reference', REFERENCE, scenario.reference], ['nudge', NUDGE, scenario.nudge]]) {
      const session = await openSession({ port: options.port + (surface === 'reference' ? 0 : 1) });
      sessions.push(session);
      if (scenario.signedIn) {
        await signIn(session, scenario.signIn[surface], base);
        await session.goto(base + scenario.route);
      } else {
        await session.goto(base + scenario.route);
        if (!(await session.wait('Boolean(document.querySelector("form"))', 30000))) {
          const state = await session.evaluate(`(() => {
            try {
              return location.href + ' readyState=' + document.readyState
                + ' mounted=' + Boolean(document.querySelector('[data-leptos], body > *'));
            } catch (error) {
              return 'diagnostics unavailable: ' + error.message;
            }
          })();`).catch((error) => `evaluate failed: ${error.message}`);
          throw new Error(`${name}/${surface} never rendered a sign-in form at ${state}`);
        }
      }
      if (surface === 'nudge') {
        await session.storage({ 'nudge.serverUrl': NUDGE });
      }
      await session.settle(POST_NAVIGATION_SETTLE_MS);
      let ready = 'not-required';
      if (scenario.ready) {
        ready = (await session.wait(scenario.ready, READY_POLL_CEILING_MS)) ? 'ready' : 'TIMEOUT';
        console.log(`READY ${name} ${surface}=${ready}`);
      }
      if (scenario.prepare) {
        const side = credsEmail(surface);
        console.log(
          `PREPARE_EMAIL ${name} ${surface} source=${side ? 'creds' : 'literal'} exists=${Boolean(side)}`,
        );
        await scenario.prepare(session, { ...scenario, email: side ?? scenario.email });
      }
      if (options.outline) {
        console.log(`\n===== ${name} / ${surface} outline =====`);
        console.log(await session.evaluate(outlineScript));
        continue;
      }
      const captureSettleMs = options.settleMs ?? 900;
      const capture = await captureSurface(session.tab, selectors, {
        settleMs: captureSettleMs,
        svgChain: process.env.UI_PARITY_SVG_CHAIN === '1',
        textLen: process.env.UI_PARITY_TEXT_LEN === '1',
        origin: base,
        declaredRoute: scenario.route ?? null,
        requires: scenario.requires ?? [],
      });
      capture.ready = ready;
      capture.declaredRoute = scenario.route ?? null;
      capture.appliedWaits = {
        postNavigationSettleMs: POST_NAVIGATION_SETTLE_MS,
        readyPollCeilingMs: READY_POLL_CEILING_MS,
        readyPollApplied: Boolean(scenario.ready),
        captureSettleMs,
        // A scenario-level settle used to be readable only in the source, so a run could not say which
        // wait produced its page state. `null` means nothing was declared, not that a declaration was
        // ignored.
        declaredSettleMs: scenario.settleMs ?? null,
        declaredSettleApplied: scenario.settleMs === undefined ? null : scenario.settleMs === captureSettleMs,
      };
      surfaces[surface] = capture;
      await saveCapture(capture, `${name}-${surface}`, options.directory);
    }
    if (options.outline) {
      return null;
    }
    const diff = diffSurfaces(surfaces.reference, surfaces.nudge, {
      tolerance: 0,
      visualOnly: scenario.visualOnly === true,
      ignore: ignoresFor(scenario),
    });
    const branding = diff.differences.filter((entry) => BRAND_PATTERN.test(`${entry.reference}${entry.nudge}`));
    await saveDiff(diff, `${name}-diff`, options.directory);
    console.log(`\n=== ${name} === differences ${diff.differenceCount}`);
    console.log(formatDiff(diff).split('\n').slice(0, 40).join('\n'));
    console.log(`branding-attributable entries: ${branding.length}`);
    for (const session of sessions) await session.close();
    return diff;
  } finally {
    for (const session of sessions) {
      await session.close().catch(() => {});
    }
  }
}

const { values: options } = parseArgs({
  options: {
    scenario: { type: 'string' },
    outline: { type: 'boolean', default: false },
    directory: { type: 'string', default: 'parity/ui' },
    port: { type: 'string', default: '9441' },
  },
});

const requested = options.scenario ? [options.scenario] : Object.keys(scenarios);
const totals = [];
for (const name of requested) {
  const diff = await runScenario(name, scenarios[name], { ...options, port: Number(options.port) });
  if (diff) totals.push(`${name}=${diff.differenceCount}`);
}
console.log(`\nsummary: ${totals.join(' ')}`);
