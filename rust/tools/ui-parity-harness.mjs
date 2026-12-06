import { createHash } from 'node:crypto';
import { mkdir, writeFile } from 'node:fs/promises';

const STYLE_KEYS = [
  'display', 'position', 'inset', 'top', 'right', 'bottom', 'left', 'zIndex',
  'flexDirection', 'flexWrap', 'alignItems', 'alignSelf', 'justifyContent', 'gap',
  'gridTemplateColumns', 'gridTemplateRows', 'width', 'height', 'minWidth', 'minHeight',
  'maxWidth', 'maxHeight', 'margin', 'padding', 'border', 'borderRadius', 'outline',
  'color', 'background', 'backgroundColor', 'backgroundImage', 'boxShadow', 'opacity',
  'fontFamily', 'fontSize', 'fontWeight', 'fontStyle', 'lineHeight', 'letterSpacing',
  'textAlign', 'textDecoration', 'textTransform', 'whiteSpace', 'overflow', 'overflowX',
  'overflowY', 'transform', 'transition', 'animationName', 'animationDuration',
  'animationTimingFunction', 'animationDelay', 'animationFillMode', 'animationPlayState',
];

function browserExtractor(selectors) {
  const NON_RENDERING_TAGS = new Set(['STYLE', 'LINK', 'SCRIPT', 'META', 'TITLE']);
  const styleOf = (node) => {
    const computed = getComputedStyle(node);
    return Object.fromEntries(STYLE_KEYS.map((key) => [key, computed[key]]));
  };
  const rectOf = (node) => {
    const rect = node.getBoundingClientRect();
    return {
      x: rect.x,
      y: rect.y,
      width: rect.width,
      height: rect.height,
      right: innerWidth - rect.right,
      bottom: innerHeight - rect.bottom,
    };
  };
  const chainOf = (node) => {
    const chain = [];
    let current = node.parentElement;
    while (current && current !== document.body && chain.length < 6) {
      const computed = getComputedStyle(current);
      chain.push({
        tag: current.tagName,
        classes: (current.getAttribute('class') ?? '').split(/\s+/).filter(Boolean).slice(0, 6).join(' '),
        rect: rectOf(current),
        style: Object.fromEntries(CHAIN_KEYS.map((key) => [key, computed[key]])),
      });
      current = current.parentElement;
    }
    return chain;
  };
  const domFingerprint = () => {
    const html = document.body?.innerHTML ?? '';
    let hash = 0x811c9dc5 >>> 0;
    for (let index = 0; index < html.length; index += 1) {
      hash = Math.imul(hash ^ html.charCodeAt(index), 0x01000193) >>> 0;
    }
    return {
      hash: hash.toString(16).padStart(8, '0'),
      htmlLength: html.length,
      nodeCount: document.querySelectorAll('*').length,
      // Measured on 2026-12-06 against the live reference: of its 1237 `nodeCount` nodes for /welcome, 1198
      // are in <head> (1182 of them <link> preloads) and 36 in <body>, while the port's document-wide 75 is
      // 41 + 31. A page-structure claim therefore has to be body-scoped; an unmounted shell is invisible in
      // the document-wide number (the same reference reads 1113 while its body holds 2 nodes).
      bodyNodeCount: document.body ? document.body.querySelectorAll('*').length : 0,
      headNodeCount: document.head ? document.head.querySelectorAll('*').length : 0,
    };
  };
  const animationOf = (node) => node.getAnimations({ subtree: true }).map((animation) => ({
    state: animation.playState,
    duration: animation.effect?.getTiming().duration ?? null,
    delay: animation.effect?.getTiming().delay ?? null,
    easing: animation.effect?.getTiming().easing ?? null,
    fill: animation.effect?.getTiming().fill ?? null,
    keyframes: animation.effect?.getKeyframes?.() ?? [],
  }));
  return {
    viewport: { width: innerWidth, height: innerHeight, dpr: devicePixelRatio },
    dom: domFingerprint(),
    document: {
      title: document.title,
      url: location.href,
      scrollWidth: document.documentElement.scrollWidth,
      scrollHeight: document.documentElement.scrollHeight,
      bodyBackground: getComputedStyle(document.body).backgroundColor,
      bodyFont: getComputedStyle(document.body).fontFamily,
    },
    selectors: Object.fromEntries(Object.entries(selectors).map(([name, selector]) => {
      const matches = [...document.querySelectorAll(selector)];
      const node = matches[0];
      if (!node) return [name, { found: false, matchCount: matches.length }];
      const svg = node.matches('svg') ? node : node.querySelector('svg');
      return [name, {
        found: true,
        matchCount: matches.length,
        tag: node.tagName,
        text: node.textContent?.replace(/\s+/g, ' ').trim() ?? '',
        ...(TEXT_LEN ? { textLen: (node.textContent ?? '').length } : {}),
        attributes: Object.fromEntries([...node.attributes]
          .map((attribute) => [attribute.name, attribute.value])),
        rect: rectOf(node),
        style: styleOf(node),
        children: [...node.children]
          .filter((child) => !NON_RENDERING_TAGS.has(child.tagName))
          .map((child) => ({
            tag: child.tagName,
            text: child.textContent?.replace(/\s+/g, ' ').trim().slice(0, 160) ?? '',
            ...(TEXT_LEN ? { textLen: (child.textContent ?? '').length } : {}),
            rect: rectOf(child),
          })),
        svg: svg ? {
          markup: {
            attributes: Object.fromEntries([...svg.attributes]
              .map((attribute) => [attribute.name, attribute.value])
              .sort(([left], [right]) => left.localeCompare(right))),
            innerHTML: svg.innerHTML.replace(/<!---->/g, ''),
          },
          stroke: svg.getAttribute('stroke'),
          width: svg.getAttribute('width'),
          height: svg.getAttribute('height'),
          rect: rectOf(svg),
          ...(SVG_CHAIN ? { chain: chainOf(svg) } : {}),
        } : null,
        animations: animationOf(node),
      }];
    })),
  };
}

const CHAIN_KEYS = [
  'display', 'position', 'width', 'height', 'minWidth', 'maxWidth', 'boxSizing',
  'flexDirection', 'flexWrap', 'flexBasis', 'flexGrow', 'flexShrink', 'alignItems',
  'justifyContent', 'alignSelf', 'padding', 'overflow',
];

const VISUAL_STYLE_KEYS = [
  'display', 'position', 'flexDirection', 'flexWrap', 'alignItems', 'alignSelf',
  'justifyContent', 'gap', 'color', 'background', 'backgroundColor', 'backgroundImage',
  'border', 'borderRadius', 'outline', 'boxShadow', 'opacity', 'fontFamily', 'fontSize',
  'fontWeight', 'fontStyle', 'lineHeight', 'letterSpacing', 'textAlign', 'textDecoration',
  'textTransform', 'whiteSpace', 'overflow', 'overflowX', 'overflowY', 'transform',
  'animationDuration', 'animationTimingFunction', 'animationDelay', 'animationFillMode',
  'animationPlayState',
];

function isObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function flatten(value, prefix = '', output = {}) {
  if (Array.isArray(value)) {
    value.forEach((item, index) => flatten(item, `${prefix}[${index}]`, output));
  } else if (isObject(value)) {
    for (const [key, item] of Object.entries(value)) {
      flatten(item, prefix ? `${prefix}.${key}` : key, output);
    }
  } else {
    output[prefix] = value;
  }
  return output;
}

export async function captureSurface(tab, selectors, options = {}) {
  const settleMs = options.settleMs ?? 600;
  if (settleMs > 0) {
    await new Promise((resolve) => setTimeout(resolve, settleMs));
  }
  const extractor = browserExtractor.toString().replace(
    'function browserExtractor(selectors) {',
    `function extractSurface() { const selectors = ${JSON.stringify(selectors)}; const STYLE_KEYS = ${JSON.stringify(STYLE_KEYS)}; const CHAIN_KEYS = ${JSON.stringify(CHAIN_KEYS)}; const SVG_CHAIN = ${JSON.stringify(options.svgChain === true)}; const TEXT_LEN = ${JSON.stringify(options.textLen === true)};`,
  );
  const { dom, ...surface } = await tab.automation.evaluateScript(extractor);
  const screenshot = options.screenshot === false
    ? null
    : await tab.screenshot({ format: options.format ?? 'png', fullPage: options.fullPage ?? false });
  return {
    capture: {
      selectors,
      settleMs,
      svgChain: options.svgChain === true,
      textLen: options.textLen === true,
      screenshot: options.screenshot !== false,
      format: options.format ?? 'png',
      fullPage: options.fullPage ?? false,
      origin: options.origin ?? null,
      declaredRoute: options.declaredRoute ?? null,
      requires: options.requires ?? [],
      fingerprint: {
        url: surface.document?.url ?? null,
        domHash: dom?.hash ?? null,
        htmlLength: dom?.htmlLength ?? null,
        nodeCount: dom?.nodeCount ?? null,
        bodyNodeCount: dom?.bodyNodeCount ?? null,
        headNodeCount: dom?.headNodeCount ?? null,
        pngSha256: screenshot ? createHash('sha256').update(screenshot).digest('hex') : null,
      },
    },
    ...surface,
    screenshot,
  };
}

export function diffSurfaces(reference, nudge, options = {}) {
  const tolerance = options.tolerance ?? 0;
  const ignored = options.ignore ?? [];
  const {
    screenshot: referenceScreenshot,
    capture: referenceCapture,
    ...referenceMetrics
  } = reference;
  const { screenshot: nudgeScreenshot, capture: nudgeCapture, ...nudgeMetrics } = nudge;
  const referenceFlat = flatten(referenceMetrics);
  const nudgeFlat = flatten(nudgeMetrics);
  const keys = [...new Set([...Object.keys(referenceFlat), ...Object.keys(nudgeFlat)])].sort();
  const differences = [];
  for (const key of keys) {
    if (options.visualOnly) {
      if (/\.(children\[|attributes\.|text$|tag$|svg\.markup)/.test(key)) {
        continue;
      }
      const styleKey = key.match(/\.style\.([^.]+)$/)?.[1];
      if (styleKey && !VISUAL_STYLE_KEYS.includes(styleKey)) {
        continue;
      }
    }
    if (ignored.some((path) => key === path || key.startsWith(`${path}.`) || key.startsWith(`${path}[`))) {
      continue;
    }
    const expected = referenceFlat[key];
    const actual = nudgeFlat[key];
    if (typeof expected === 'number' && typeof actual === 'number') {
      if (Math.abs(expected - actual) > tolerance) {
        differences.push({ path: key, reference: expected, nudge: actual, delta: actual - expected });
      }
    } else if (expected !== actual) {
      differences.push({ path: key, reference: expected, nudge: actual });
    }
  }
  return {
    matched: differences.length === 0,
    tolerance,
    visualOnly: options.visualOnly === true,
    ignored: [...new Set(ignored)].sort(),
    capture: {
      reference: referenceCapture ?? null,
      nudge: nudgeCapture ?? null,
    },
    differenceCount: differences.length,
    differences,
  };
}

export async function saveCapture(capture, name, directory = 'parity/ui') {
  await mkdir(directory, { recursive: true });
  const { screenshot, ...metrics } = capture;
  const jsonPath = `${directory}/${name}.json`;
  await writeFile(jsonPath, JSON.stringify(metrics, null, 2));
  let screenshotPath = null;
  if (screenshot) {
    screenshotPath = `${directory}/${name}.png`;
    await writeFile(screenshotPath, screenshot);
  }
  return { jsonPath, screenshotPath };
}

export async function saveDiff(diff, name, directory = 'parity/ui') {
  await mkdir(directory, { recursive: true });
  const jsonPath = `${directory}/${name}.json`;
  await writeFile(jsonPath, JSON.stringify(diff, null, 2));
  return { jsonPath };
}

export function formatDiff(diff) {
  if (diff.matched) return 'UI parity diff: 0 differences';
  const lines = diff.differences.map(({ path, reference, nudge, delta }) => {
    const suffix = typeof delta === 'number' ? ` (delta ${delta})` : '';
    return `${path}: reference=${JSON.stringify(reference)} nudge=${JSON.stringify(nudge)}${suffix}`;
  });
  return [`UI parity diff: ${diff.differenceCount} differences`, ...lines].join('\n');
}
