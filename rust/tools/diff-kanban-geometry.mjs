#!/usr/bin/env node
// Geometry-only parity diff for the kanban board: upstream token values versus the port's computed styles.
import { readFileSync } from 'node:fs';

const arg = (name, fallback) => {
  const index = process.argv.indexOf(`--${name}`);
  return index > -1 ? process.argv[index + 1] : fallback;
};

const UPSTREAM_ROOT = '/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-ui/src/theme';
const THEME = arg('theme', 'light');
const PORT_TOKENS = `rust/crates/front-app/assets/tokens-${THEME}.css`;
const REFERENCE = arg('reference', 'rust/parity/kanban/upstream-reference.json');
const PORT = arg('port', 'rust/parity/kanban/port-after.json');

const tokenFile = (path, label) => {
  const text = readFileSync(path, 'utf8');
  const tokens = {};
  text.split('\n').forEach((line, index) => {
    const match = line.match(/\s*(--t-[a-z0-9_-]+):\s*([^;]+);/);
    if (match) tokens[match[1]] = { value: match[2].trim(), line: index + 1, file: `${label}:${index + 1}` };
  });
  return tokens;
};

const upstream = tokenFile(`${UPSTREAM_ROOT}/theme-${THEME}.css`, `twenty-ui theme-${THEME}.css`);
const port = tokenFile(PORT_TOKENS, `nudge tokens-${THEME}.css`);
const px = (token) => Number.parseFloat(upstream[token]?.value ?? '');

const reference = JSON.parse(readFileSync(REFERENCE, 'utf8'));
const capture = JSON.parse(readFileSync(PORT, 'utf8'));
const lanes = capture.measure.lanes ?? [];
const rule = (component, name) =>
  (reference.components[component]?.blocks ?? []).find((block) => block.name === name);
const evidence = (component, name) => {
  const block = rule(component, name);
  const path = reference.components[component]?.path;
  return block ? `${path}:${block.start}` : path;
};

const results = [];
const check = (id, expected, actual, source) => {
  const numeric = typeof expected === 'number' && typeof actual === 'number';
  const match = numeric
    ? Number.isFinite(actual) && Math.abs(actual - expected) < 0.51
    : actual !== null && actual !== undefined && String(actual) === String(expected);
  results.push({ id, expected, actual, match, source });
};
const cssLength = (value) => (value === undefined || value === null ? null : Number.parseFloat(String(value).replace('px', '')));
const expand = (value) => {
  const parts = String(value ?? '').trim().split(/\s+/).filter(Boolean).map(cssLength);
  if (parts.length === 0 || parts.some((part) => Number.isNaN(part))) return null;
  if (parts.length === 1) return { top: parts[0], right: parts[0], bottom: parts[0], left: parts[0] };
  if (parts.length === 2) return { top: parts[0], right: parts[1], bottom: parts[0], left: parts[1] };
  if (parts.length === 3) return { top: parts[0], right: parts[1], bottom: parts[2], left: parts[1] };
  return { top: parts[0], right: parts[1], bottom: parts[2], left: parts[3] };
};
const side = (value, key) => expand(value)?.[key] ?? null;

if (lanes.length === 0) {
  console.log('DIFF_FAIL reason=no lanes captured');
  process.exit(1);
}

const lane = lanes[0];
const card = lane.card;
const cardStyle = card?.style ?? {};
const cardTree = card?.tree ?? null;
const findIn = (root, cls) => {
  const walk = (node) => {
    if (!node) return null;
    if ((node.cls ?? '').split(' ').includes(cls)) return node;
    for (const child of node.children ?? []) {
      const found = walk(child);
      if (found) return found;
    }
    return null;
  };
  return walk(root);
};
const findNode = (cls) => findIn(cardTree, cls);

const columnSource = evidence('column', 'StyledColumn');
const headerBarSource = evidence('header', 'StyledHeaderContainer');
const chipSource = `${reference.components.laneChip.path}:41`;
const headerRowSource = `${reference.components.columnHeader.path}:39`;

check('laneWidth', Number(reference.constants.RECORD_BOARD_COLUMN_WIDTH.value), cssLength(lane.style['min-width']), `${columnSource} + ${reference.constants.RECORD_BOARD_COLUMN_WIDTH.file}:${reference.constants.RECORD_BOARD_COLUMN_WIDTH.line}`);
check('lanePaddingTop', 0, side(lane.style.padding, 'top'), `${columnSource}`);
check('lanePaddingInline', px('--t-spacing-2'), side(lane.style.padding, 'left'), `${columnSource}`);
check('lanePaddingBottom', px('--t-spacing-2'), side(lane.style.padding, 'bottom'), `${columnSource}`);
check('laneSeparator', 1, cssLength(lane.style['border-left'] ?? '0px'), evidence('columns', 'StyledColumnContainer'));
check('laneHeaderBandHeight', 40, lane.header?.box?.h, `${headerBarSource} (StyledHeaderContainer height: 40px, rendered above the columns by components/RecordBoard.tsx:57; the port carries the band on its per-column header element because it has no separate sticky header row)`);
check('laneHeaderRowHeight', px('--t-spacing-6'), findIn(lane.header?.tree, 'record-kanban-header-left')?.box?.h, `${headerRowSource} (StyledHeader height: 100% of the header cell = 40px band - ${px('--t-spacing-2')}px padding x2; equals its tallest control, the aggregate LightButton, not the ${px('--t-spacing-5')}px Tag)`);
check('laneHeaderControlHeight', px('--t-spacing-6'), lane.countBadge?.box?.h, `${headerRowSource} (aggregate LightButton / count control; the Tag is ${px('--t-spacing-5')}px)`);
check('laneChipHeight', px('--t-spacing-5'), lane.laneChip?.box?.h, `${chipSource} + twenty-ui/src/primitives/data-display/Tag/Tag.module.scss:13`);
check('laneChipBoxSizing', 'content-box', lane.laneChip?.style?.['box-sizing'], 'twenty-ui/src/primitives/data-display/Tag/Tag.module.scss:3');
check('laneChipPadding', px('--t-spacing-2'), side(lane.laneChip?.style?.padding, 'left'), 'twenty-ui/src/primitives/data-display/Tag/Tag.module.scss:16');

const coloredChip = lanes.find((entry) => /--t-tag-background-([a-z]+)/.test(entry.laneChip?.attr ?? ''));
const chipToken = coloredChip ? coloredChip.laneChip.attr.match(/--t-tag-background-([a-z]+)/)[1] : null;
const normalize = (value) => String(value ?? '').replace(/\s+/g, ' ').trim();
results.push({
  id: 'laneChipColorToken',
  expected: chipToken ? upstream[`--t-tag-background-${chipToken}`]?.value : 'no colored lane rendered',
  actual: chipToken ? normalize(coloredChip.laneChip.style['background-color']) : null,
  match: Boolean(chipToken) && normalize(upstream[`--t-tag-background-${chipToken}`]?.value) === normalize(coloredChip.laneChip.style['background-color']),
  source: `${chipSource} + ${reference.components.laneChip.path}:43 (color = select option color)`,
});
const plainChip = lanes.find((entry) => (entry.laneChip?.dataTag ?? '') === 'outline');
if (plainChip) {
  check('noValueChipBorder', 1, cssLength(plainChip.laneChip.style['border-width']), `${chipSource}:41 outline variant + twenty-ui/src/primitives/data-display/Tag/Tag.module.scss:33`);
  check('noValueChipWeight', Number(upstream['--t-font-weight-medium']?.value ?? 500), cssLength(plainChip.laneChip.style['font-weight']), 'twenty-ui/src/primitives/data-display/Tag/Tag.module.scss:29');
  check('noValueChipBackground', 'rgba(0, 0, 0, 0)', normalize(plainChip.laneChip.style['background-color']), `${chipSource}:43 color=transparent`);
} else {
  console.log('skip noValueChip (fixture has no no-value lane; proven by board_group_tag test + source)');
}

const portCss = readFileSync('rust/crates/front-app/assets/record-board.css', 'utf8').replace(/\s+/g, ' ');
const declared = (selector, declaration) => {
  const block = portCss.match(new RegExp(`${selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*\\{([^}]*)\\}`));
  return block ? (block[1].match(new RegExp(`(?:^|;)\\s*${declaration}:\\s*([^;]+)`))?.[1]?.trim() ?? null) : null;
};
check('draggedCardOpacity', '0.3', declared('.record-kanban-card[data-dragging="true"]', 'opacity'), 'twenty-front/src/index.css:57 (--dnd-drag-source-opacity) via record-card/components/RecordCard.tsx:15');
check('cardHeaderTransition', 'padding ease-in-out 160ms', declared('.record-kanban-card-header', 'transition'), 'object-record/record-card/components/RecordCardHeaderContainer.tsx:17');
check('skeletonCardCount', Number(reference.constants.RECORD_BOARD_QUERY_PAGE_SIZE?.value ?? 10), Number(declared('.record-kanban-skeleton-card', 'count') ?? (readFileSync('rust/crates/front-app/src/record_views.rs', 'utf8').match(/BOARD_SKELETON_CARD_COUNT: usize = (\d+)/)?.[1] ?? NaN)), `${reference.constants.RECORD_BOARD_QUERY_PAGE_SIZE?.file}:${reference.constants.RECORD_BOARD_QUERY_PAGE_SIZE?.line}`);
check('skeletonTitleWidth', 54, cssLength(declared('.record-kanban-skeleton-title', 'width')), 'object-record/record-board/record-board-column/components/RecordBoardColumnCardContainerSkeletonLoader.tsx:45');
check('skeletonTextWidth', 151, cssLength(declared('.record-kanban-skeleton-text', 'width')), 'object-record/record-board/record-board-column/components/RecordBoardColumnCardContainerSkeletonLoader.tsx:61');
check('boardHeaderOffset', 40, cssLength(declared('.record-kanban-card', 'scroll-margin-block-start')), `${evidence('header', 'StyledHeaderContainer')}`);

const cardSource = 'object-record/record-card/components/RecordCard.tsx:12';
check('cardRadius', px('--t-border-radius-sm'), cssLength(cardStyle['border-radius']), cardSource);
check('cardPadding', 0, side(cardStyle.padding, 'top'), 'object-record/record-board-card/components/RecordBoardCard.tsx StyledCardContainer');
check('cardGap', 0, cssLength(cardStyle.gap), 'object-record/record-card/components/RecordCard.tsx:10');

const headerNode = findNode('record-kanban-card-header');
const bodyNode = findNode('record-kanban-card-body');
check('cardHeaderHeight', 32, headerNode?.box?.h, 'object-record/record-card/components/RecordCardHeaderContainer.tsx:12');
check('cardHeaderPaddingTop', px('--t-spacing-2'), side(headerNode?.boxStyle?.pad, 'top'), 'object-record/record-card/components/RecordCardHeaderContainer.tsx:14');
check('cardHeaderPaddingBottom', px('--t-spacing-1'), side(headerNode?.boxStyle?.pad, 'bottom'), 'object-record/record-card/components/RecordCardHeaderContainer.tsx:14');
check('cardBodyPaddingLeft', 10, side(bodyNode?.boxStyle?.pad, 'left'), 'object-record/record-card/components/RecordCardBodyContainer.tsx:8');
check('cardBodyPaddingBottom', px('--t-spacing-2'), side(bodyNode?.boxStyle?.pad, 'bottom'), 'object-record/record-card/components/RecordCardBodyContainer.tsx:8');
check('cardBodyGap', px('--t-spacing-0_5'), cssLength(bodyNode?.boxStyle?.gap), 'object-record/record-card/components/RecordCardBodyContainer.tsx:7');

const fieldRow = (bodyNode?.children ?? []).find((child) => (child.cls ?? '').includes('record-kanban-card-field'));
const fieldSource = 'object-record/record-board-card/components/RecordBoardCardBody.tsx:95';
check('cardFieldRowHeight', reference.constants.SKELETON_HEIGHT_SIZES?.s ?? 16, fieldRow?.box?.h, fieldSource);
check('cardFieldRowMaxWidth', 156, cssLength(fieldRow?.metrics?.maxWidth), fieldSource);

const tokenDeltas = Object.keys(upstream)
  .filter((token) => token in port && upstream[token].value !== port[token].value)
  .map((token) => `${token} upstream=${upstream[token].value} port=${port[token].value} (${upstream[token].file}, ${port[token].file})`);

const failing = results.filter((entry) => !entry.match);
results.forEach((entry) => {
  console.log(`${entry.match ? 'ok  ' : 'diff'} ${entry.id.padEnd(22)} expected=${entry.expected} port=${entry.actual}  ${entry.source}`);
});
console.log(`tokenValues total=${Object.keys(upstream).filter((token) => token in port).length} differing=${tokenDeltas.length}`);
tokenDeltas.slice(0, 10).forEach((delta) => console.log('  ' + delta));
console.log(`laneChipColor source=${chipSource} (Tag variant soft, color = field option color resolved through themeCssVariables.tag.background/text)`);
console.log(failing.length === 0 && tokenDeltas.length === 0 ? `GEOMETRY_MATCH lanes=${lanes.length}` : `GEOMETRY_DELTAS count=${failing.length} lanes=${lanes.length}`);
process.exit(failing.length === 0 && tokenDeltas.length === 0 ? 0 : 1);
