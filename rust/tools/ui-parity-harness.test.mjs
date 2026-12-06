import assert from 'node:assert/strict';
import test from 'node:test';

import { captureSurface, diffSurfaces } from './ui-parity-harness.mjs';

function capture(overrides = {}) {
  return {
    capture: { selectors: { box: '.box' }, settleMs: 0 },
    document: { title: 'Reference', url: 'http://reference.test' },
    selectors: {
      box: {
        attributes: { class: 'reference-class', 'data-state': 'closed' },
        rect: { x: 0, width: 100 },
        style: { color: 'rgb(0, 0, 0)', display: 'flex' },
        tag: 'DIV',
        text: 'Reference',
      },
    },
    ...overrides,
  };
}

test('default diff includes classes data attributes text and document title', () => {
  const reference = capture();
  const nudge = capture({
    document: { title: 'Nudge', url: 'http://nudge.test' },
    selectors: {
      box: {
        attributes: { class: 'nudge-class', 'data-state': 'open' },
        rect: { x: 0, width: 100 },
        style: { color: 'rgb(0, 0, 0)', display: 'flex' },
        tag: 'DIV',
        text: 'Nudge',
      },
    },
  });

  const diff = diffSurfaces(reference, nudge);
  assert.equal(diff.matched, false);
  for (const path of [
    'document.title',
    'document.url',
    'selectors.box.attributes.class',
    'selectors.box.attributes.data-state',
    'selectors.box.text',
  ]) {
    assert(diff.differences.some((difference) => difference.path === path), path);
  }
});

test('the fingerprint carries a body-scoped and a head-scoped node census', async () => {
  // Propagation leg: the extractor runs in the page, so this pins that the two extra fields reach the artifact.
  const tab = {
    automation: {
      evaluateScript: async () => ({
        dom: { hash: 'cafe0001', htmlLength: 12, nodeCount: 90, bodyNodeCount: 31, headNodeCount: 41 },
        document: { title: 'x', url: 'http://x.test' },
        selectors: {},
      }),
    },
  };
  const out = await captureSurface(tab, { box: '.box' }, { settleMs: 0, screenshot: false });
  assert.equal(out.capture.fingerprint.nodeCount, 90);
  assert.equal(out.capture.fingerprint.bodyNodeCount, 31);
  assert.equal(out.capture.fingerprint.headNodeCount, 41);
});

test('the capture script itself counts the body apart from the head', async () => {
  // The leg above would still pass if the page-side census were deleted, because it supplies its own `dom`. So
  // this one runs the script the harness really sends into the page against a fake DOM: a document-wide 90 that
  // is 31 + 41 must come out of the extractor, since 1182 <link> preloads in <head> are what made the port's
  // /welcome look 16x smaller than the reference.
  const branch = (count) => ({ querySelectorAll: () => Array.from({ length: count }) });
  const fakeDocument = {
    ...branch(90),
    title: 'x',
    documentElement: { scrollWidth: 1280, scrollHeight: 800 },
    body: { innerHTML: '<div></div>', ...branch(31) },
    head: branch(41),
  };
  let sent = null;
  const tab = {
    automation: {
      evaluateScript: async (source) => {
        sent = source;
        const run = new Function(
          'document', 'getComputedStyle', 'location', 'innerWidth', 'innerHeight', 'devicePixelRatio',
          `${source}\nreturn extractSurface();`,
        );
        return run(fakeDocument, () => ({ backgroundColor: 'rgb(255, 255, 255)', fontFamily: 'sans-serif' }),
          { href: 'http://x.test' }, 1280, 800, 2);
      },
    },
  };
  const out = await captureSurface(tab, {}, { settleMs: 0, screenshot: false });
  assert.match(sent ?? '', /function extractSurface\(\)/);
  assert.equal(out.capture.fingerprint.nodeCount, 90);
  assert.equal(out.capture.fingerprint.bodyNodeCount, 31);
  assert.equal(out.capture.fingerprint.headNodeCount, 41);
  assert.notEqual(out.capture.fingerprint.bodyNodeCount, out.capture.fingerprint.nodeCount);
});

test('explicit ignores and tolerance are recorded in the evidence', () => {
  const reference = capture();
  const nudge = capture({
    document: { title: 'Nudge', url: 'http://nudge.test' },
    selectors: {
      box: {
        ...reference.selectors.box,
        attributes: { class: 'nudge-class', 'data-state': 'closed' },
        rect: { x: 0.01, width: 100 },
      },
    },
  });

  const diff = diffSurfaces(reference, nudge, {
    tolerance: 0.02,
    ignore: ['document.title', 'document.url', 'selectors.box.attributes.class'],
  });
  assert.equal(diff.matched, true);
  assert.equal(diff.tolerance, 0.02);
  assert.deepEqual(diff.ignored, [
    'document.title',
    'document.url',
    'selectors.box.attributes.class',
  ]);
  assert.deepEqual(diff.capture.reference, reference.capture);
  assert.deepEqual(diff.capture.nudge, nudge.capture);
});
