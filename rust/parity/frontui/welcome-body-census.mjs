// Two-sided /welcome structure census for UI-25.
//
//   node rust/parity/frontui/welcome-body-census.mjs --mode reference --port 9594 --out <file>
//   node rust/parity/frontui/welcome-body-census.mjs --mode nudge --port 9593 --out <file>
//
// The tracked UI artifacts carry only a document-wide `nodeCount`, and the reference's /welcome keeps
// ~1.2k <link> preloads in <head>, so a page-structure claim has to be body-scoped. This instrument
// records the mount curve (the reference still has 2 body nodes at 400 ms and mounts by 700 ms, so a
// single late sample cannot tell "not yet mounted" from "renders fewer nodes"), the per-tag body
// histogram, and a side-agnostic outline of <body> used to attribute the DIV deficit to a component.
// Read-only: it navigates and evaluates. No credentials, no token, no mutation.
import { writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { openSession } from '../../tools/ui-parity-cdp.mjs';

const BASE = { nudge: 'http://127.0.0.1:3076', reference: 'http://127.0.0.1:3001' };
const SAMPLES = [150, 400, 700, 1200, 2500, 4000];

const args = process.argv.slice(2);
function arg(name, fallback) {
  const index = args.indexOf(`--${name}`);
  return index >= 0 ? args[index + 1] : fallback;
}
const mode = arg('mode', 'nudge');
const base = arg('base', BASE[mode]);
const out = resolve(arg('out', `/tmp/welcome-body-${mode}.json`));
const cdpPort = Number(arg('port', mode === 'reference' ? 9594 : 9593));
// A wrapper deficit can be invisible at one width and real at another, so the census is taken at two.
const viewport = { width: Number(arg('width', 1440)), height: Number(arg('height', 900)) };

const censusScript = `(() => {
  const hist = (root) => {
    const counts = {};
    for (const node of root.querySelectorAll('*')) {
      counts[node.tagName] = (counts[node.tagName] ?? 0) + 1;
    }
    return counts;
  };
  const body = document.body;
  const html = body ? body.innerHTML : '';
  let hash = 0x811c9dc5 >>> 0;
  for (let index = 0; index < html.length; index += 1) {
    hash = Math.imul(hash ^ html.charCodeAt(index), 0x01000193) >>> 0;
  }
  // Side-agnostic outline: build hash classes (_header_181ka, css-1q2cc…) differ by construction, so the
  // matching key is depth + tag + the element's own text, never a class name.
  const own = (node) => [...node.childNodes].filter((c) => c.nodeType === 3)
    .map((c) => c.textContent.replace(/\\s+/g, ' ').trim()).join(' ').slice(0, 40);
  const walk = (node, depth) => {
    if (depth > 24) return [];
    const label = own(node);
    const rect = node.getBoundingClientRect();
    const line = {
      depth,
      tag: node.tagName,
      text: label,
      x: Math.round(rect.x),
      y: Math.round(rect.y),
      w: Math.round(rect.width),
      h: Math.round(rect.height),
      styled: (node.getAttribute('class') ?? '').length > 0,
      // An anonymous wrapper only counts as a rendered divergence if it paints or lays something out;
      // a transparent, borderless block is structure the port does not have to copy.
      paint: (() => {
        const computed = getComputedStyle(node);
        return {
          bg: computed.backgroundColor,
          image: computed.backgroundImage === 'none' ? '' : 'set',
          shadow: computed.boxShadow === 'none' ? '' : 'set',
          border: computed.borderTopWidth,
          display: computed.display,
          flex: computed.flexDirection,
          gap: computed.gap,
          pad: computed.padding,
          opacity: computed.opacity,
        };
      })(),
      hidden: rect.width === 0 && rect.height === 0,
      role: node.getAttribute('role') ?? '',
      testid: node.getAttribute('data-testid') ?? '',
    };
    return [line].concat([...node.children].flatMap((child) => walk(child, depth + 1)));
  };
  return {
    url: location.href,
    readyState: document.readyState,
    doc: document.querySelectorAll('*').length,
    head: document.head ? document.head.querySelectorAll('*').length : 0,
    body: body ? body.querySelectorAll('*').length : 0,
    bodyHist: body ? hist(body) : {},
    headHist: document.head ? hist(document.head) : {},
    htmlLength: html.length,
    domHash: hash.toString(16).padStart(8, '0'),
    form: Boolean(document.querySelector('form')),
    outline: body ? walk(body, 0) : [],
  };
})();`;

async function main() {
  const startedAt = new Date().toISOString();
  const session = await openSession({ port: cdpPort, width: viewport.width, height: viewport.height });
  const samples = [];
  try {
    await session.goto(`${base}/welcome`);
    let elapsed = 0;
    for (const target of SAMPLES) {
      await session.settle(target - elapsed);
      elapsed = target;
      const sample = await session.evaluate(censusScript);
      sample.atMs = target;
      // Only the settled sample keeps its outline: the mount curve needs counts at every instant, and a
      // repeated full outline made the artifact 4x its evidence.
      if (target !== SAMPLES.at(-1)) delete sample.outline;
      samples.push(sample);
      console.log(`SAMPLE ${mode} at=${target}ms doc=${sample.doc} head=${sample.head} body=${sample.body} div=${sample.bodyHist.DIV ?? 0} form=${sample.form}`);
    }
  } finally {
    await session.close().catch(() => {});
  }
  const final = samples.at(-1);
  const artifact = {
    what: 'body-scoped structure census of /welcome, one side',
    mode,
    base,
    startedAt,
    finishedAt: new Date().toISOString(),
    cdpPort,
    viewport,
    note: mode === 'reference'
      ? 'Read-only reference page load: navigate + evaluate only.'
      : 'Port page load on a lane-owned origin; no credentials were sent and no request body was written.',
    samples,
    mount: {
      firstBodySample: samples.find((s) => s.body > 2)?.atMs ?? null,
      stableAtMs: (() => {
        for (let i = 1; i < samples.length; i += 1) {
          if (samples[i].body === samples[i - 1].body) return samples[i].atMs;
        }
        return null;
      })(),
      finalBody: final?.body ?? null,
      finalDiv: final?.bodyHist?.DIV ?? null,
    },
    outline: final?.outline ?? [],
  };
  writeFileSync(out, JSON.stringify(artifact, null, 2) + '\n');
  console.log(`WROTE ${out} body=${final?.body} div=${final?.bodyHist?.DIV ?? 0} outline=${final?.outline?.length ?? 0}`);
  return 0;
}

main().then((code) => process.exit(code)).catch((error) => {
  console.log(`FAILED ${error.message}`);
  process.exit(1);
});
