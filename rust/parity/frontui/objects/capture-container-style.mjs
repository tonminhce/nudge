import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { openSession } from '../../../tools/ui-parity-cdp.mjs';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, token, index, list) => {
    if (token.startsWith('--')) pairs.push([token.slice(2), list[index + 1]]);
    return pairs;
  }, []),
);

const origin = args.origin;
const out = args.out;
if (!origin || !out) throw new Error('--origin and --out are required');
mkdirSync(dirname(out), { recursive: true });

const session = await openSession({ port: Number(args.port ?? 9595) });
const wait = (cond, ms = 30000) => session.wait(cond, ms);

if (args.token) {
  const seeded = JSON.parse(readFileSync(args.token, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await session.settle(1500);
  await session.evaluate(`(() => {
    localStorage.setItem('nudge.token', ${JSON.stringify(seeded.token)});
    localStorage.setItem('nudge.workspaceId', ${JSON.stringify(seeded.workspaceId)});
    localStorage.setItem('nudge.serverUrl', ${JSON.stringify(origin)});
    localStorage.setItem('nudge.theme', 'light');
    return true;
  })();`);
} else {
  const creds = JSON.parse(readFileSync(args.creds, 'utf8'));
  await session.goto(`${origin}/welcome`);
  await wait('Boolean(document.querySelector("input"))');
  await session.fill('input[type="email"], input[autocomplete="email"], input', creds.email);
  await session.settle(400);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('Boolean(document.querySelector("input[type=\\"password\\"]"))');
  await session.fill('input[type="password"]', creds.password);
  await session.settle(400);
  await session.evaluate(`(() => {
    const button = document.querySelector('button[type="submit"]')
      ?? [...document.querySelectorAll('button')].find((node) => /sign in|continue|next/i.test(node.textContent ?? ''));
    button?.click();
    return Boolean(button);
  })();`);
  await wait('!location.pathname.startsWith("/welcome")');
}

await session.goto(`${origin}/objects/people`);
await wait('Boolean(document.querySelector(".record-table-row, [role=\\"row\\"]"))');
await session.settle(2500);

const PROBE = `(() => {
  const px = (value) => Math.round(Number(value) * 100) / 100;
  const box = (node) => {
    const rect = node.getBoundingClientRect();
    return { x: px(rect.x), y: px(rect.y), w: px(rect.width), h: px(rect.height), right: px(rect.right) };
  };
  const props = (node) => {
    const style = getComputedStyle(node);
    return {
      display: style.display,
      position: style.position,
      width: style.width,
      minWidth: style.minWidth,
      maxWidth: style.maxWidth,
      flexBasis: style.flexBasis,
      flexDirection: style.flexDirection,
      overflowX: style.overflowX,
    };
  };
  const label = (node) => ({
    tag: node.tagName,
    id: node.id || null,
    cls: String(node.getAttribute('class') ?? '').slice(0, 70),
    ...box(node),
    ...props(node),
    clientWidth: node.clientWidth,
  });
  const tokens = (node) => [
    node.id ? `[id="${node.id}"]` : null,
    ...String(node.getAttribute('class') ?? '').split(/\\s+/).filter(Boolean),
  ].filter(Boolean);
  const allRules = [];
  const collect = (rules, sheetName) => {
    for (const rule of rules) {
      if (rule.cssRules) {
        if (rule.selectorText) allRules.push({ sheet: sheetName, selector: rule.selectorText, cssText: rule.cssText.slice(0, 500) });
        collect(rule.cssRules, sheetName);
        continue;
      }
      if (rule.selectorText) allRules.push({ sheet: sheetName, selector: rule.selectorText, cssText: rule.cssText.slice(0, 500) });
    }
  };
  for (const sheet of document.styleSheets) {
    try {
      collect(sheet.cssRules, sheet.href ? sheet.href.split('/').pop() : 'styleElement');
    } catch {}
  }
  const ownRules = (node) => {
    const names = tokens(node);
    return allRules
      .filter((rule) => names.some((name) => rule.selector.includes(name)))
      .slice(0, 12)
      .map((rule) => `${rule.selector} { ${rule.cssText.slice(rule.cssText.indexOf('{') + 1, rule.cssText.lastIndexOf('}'))} }`.replace(/\\s+/g, ' ').slice(0, 380));
  };
  const container = document.querySelector('[id^="record-table-people"]') ?? document.querySelector('.record-table');
  if (!container) return JSON.stringify({ container: null });
  const matched = [];
  const walk = (rules) => {
    for (const rule of rules) {
      if (rule.cssRules) {
        walk(rule.cssRules);
        continue;
      }
      if (!rule.selectorText || !rule.style) continue;
      let hits = false;
      for (const selector of rule.selectorText.split(',')) {
        try {
          if (container.matches(selector.trim())) {
            hits = true;
            break;
          }
        } catch {}
      }
      if (hits) {
        matched.push({
          sheet: rule.parentStyleSheet?.href ? rule.parentStyleSheet.href.split('/').pop() : 'styleElement',
          selector: rule.selectorText,
          cssText: rule.cssText.slice(0, 400),
          width: rule.style.width || null,
          minWidth: rule.style.minWidth || null,
        });
      }
    }
  };
  for (const sheet of document.styleSheets) {
    try {
      walk(sheet.cssRules);
    } catch {}
  }
  const ancestors = [];
  let node = container.parentElement;
  for (let depth = 0; depth < 4 && node; depth += 1) {
    ancestors.push({ depth: depth + 1, ...label(node), ownRules: ownRules(node) });
    node = node.parentElement;
  }
  const styleNodes = [...container.querySelectorAll('style')].map((style) => style.textContent ?? '');
  const columnRules = [];
  for (const sheet of document.styleSheets) {
    let rules = [];
    try {
      rules = [...sheet.cssRules];
    } catch {
      continue;
    }
    for (const rule of rules) {
      if (rule.selectorText && /record-table-column-field/.test(rule.selectorText)) {
        columnRules.push(rule.cssText.slice(0, 260));
      }
    }
  }
  return JSON.stringify({
    viewport: { w: window.innerWidth, h: window.innerHeight },
    scrollWidth: document.documentElement.scrollWidth,
    container: { ...label(container), inlineStyle: container.getAttribute('style'), ownRules: ownRules(container) },
    ancestors,
    matchedRules: matched,
    styleTagsTotal: document.querySelectorAll('style').length,
    styleTagsInsideContainer: styleNodes.length,
    styleTextsInsideContainer: styleNodes.map((text) => text.replace(/\\s+/g, ' ').trim().slice(0, 900)),
    columnRules,
  });
})();`;

const sweep = [];
const widths = (args.widths ?? '1440,2400,1000').split(',').map(Number);
let base = null;
for (const width of widths) {
  await session.cdp('Emulation.setDeviceMetricsOverride', {
    width,
    height: 900,
    deviceScaleFactor: 2,
    mobile: false,
  });
  await session.settle(900);
  const probe = JSON.parse(await session.evaluate(PROBE));
  if (!base) base = probe;
  sweep.push({
    viewport: width,
    scrollWidth: probe.scrollWidth,
    container: probe.container && { w: probe.container.w, right: probe.container.right, width: probe.container.width, minWidth: probe.container.minWidth },
    parent: probe.ancestors[0] && { w: probe.ancestors[0].w, clientWidth: probe.ancestors[0].clientWidth, display: probe.ancestors[0].display },
    grandparent: probe.ancestors[1] && { w: probe.ancestors[1].w, clientWidth: probe.ancestors[1].clientWidth, display: probe.ancestors[1].display },
  });
}

const report = {
  origin,
  capturedAt: new Date().toISOString(),
  ...base,
  viewportSweep: sweep,
};
writeFileSync(out, JSON.stringify(report, null, 2));
writeFileSync(out.replace(/\.json$/, '.png'), await session.tab.screenshot());
await session.close?.();
console.log('wrote', out);
process.exit(0);
