import { writeFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const REFERENCE = process.env.REFERENCE_PARITY_ORIGIN ?? 'http://127.0.0.1:3001';
const NUDGE = process.env.NUDGE_PARITY_ORIGIN ?? 'http://127.0.0.1:3023';
const OUT = process.env.WELCOME_FOOTER_JSON ?? 'parity/ui/welcome-footer-links-2026-12-01.json';
const PORT = Number(process.env.WELCOME_FOOTER_PORT ?? 9471);

const LINKS_SCRIPT = `(() => {
  const anchors = [...document.querySelectorAll('a[href*="privacy"], a[href*="terms"]')];
  const container = anchors[0]?.parentElement ?? null;
  return {
    pageUrl: location.href,
    footerText: container ? container.innerText.replace(/\\s+/g, ' ').trim() : null,
    links: anchors.map((node) => ({
      text: node.innerText.trim(),
      href: node.getAttribute('href'),
      resolved: node.href,
      target: node.target,
      rel: node.rel,
      sameOrigin: new URL(node.href).origin === location.origin,
    })),
  };
})();`;

const PAGE_SCRIPT = `(() => ({
  url: location.href,
  title: document.title,
  text: document.body.innerText.replace(/\\s+/g, ' ').trim().slice(0, 180),
}))();`;

async function inspect(label, base) {
  const session = await openSession({ port: PORT + (label === 'reference' ? 0 : 1) });
  try {
    await session.goto(`${base}/welcome`);
    await session.wait('Boolean(document.querySelector("form"))', 40000);
    await session.settle(1500);
    const surface = await session.evaluate(LINKS_SCRIPT);
    const routes = [];
    for (const link of surface.links) {
      if (!link.sameOrigin) {
        routes.push({ text: link.text, resolved: link.resolved, opened: 'new-tab-external' });
        continue;
      }
      await session.goto(link.resolved);
      await session.settle(1500);
      routes.push({ text: link.text, resolved: link.resolved, page: await session.evaluate(PAGE_SCRIPT) });
    }
    return { ...surface, routes };
  } finally {
    await session.close();
  }
}

const report = { capturedAt: new Date().toISOString(), reference: null, nudge: null };
for (const [label, base] of [['reference', REFERENCE], ['nudge', NUDGE]]) {
  try {
    report[label] = await inspect(label, base);
  } catch (error) {
    report[label] = { error: error.message };
  }
}
writeFileSync(OUT, `${JSON.stringify(report, null, 2)}\n`);
console.log(OUT);
for (const label of ['reference', 'nudge']) {
  const surface = report[label];
  console.log(`--- ${label} ---`);
  console.log(JSON.stringify(surface, null, 2));
}
