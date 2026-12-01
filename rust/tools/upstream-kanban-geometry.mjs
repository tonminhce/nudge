import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

const UPSTREAM = process.env.UPSTREAM_ROOT
  ?? '/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-front/src/modules';
const OUT = process.env.UPSTREAM_OUT ?? 'rust/parity/kanban/upstream-reference.json';

const files = {
  header: 'object-record/record-board/components/RecordBoardHeader.tsx',
  columns: 'object-record/record-board/components/RecordBoardColumns.tsx',
  column: 'object-record/record-board/record-board-column/components/RecordBoardColumn.tsx',
  columnHeader: 'object-record/record-board/record-board-column/components/RecordBoardColumnHeader.tsx',
  cardsContainer: 'object-record/record-board/record-board-column/components/RecordBoardColumnCardsContainer.tsx',
  skeletonCards: 'object-record/record-board/record-board-column/components/RecordBoardColumnLoadingSkeletonCards.tsx',
  skeletonCard: 'object-record/record-board/record-board-column/components/RecordBoardColumnCardContainerSkeletonLoader.tsx',
  newRecordButton: 'object-record/record-board/record-board-column/components/RecordBoardColumnNewRecordButton.tsx',
  card: 'object-record/record-card/components/RecordCard.tsx',
  cardHeader: 'object-record/record-card/components/RecordCardHeaderContainer.tsx',
  cardBody: 'object-record/record-card/components/RecordCardBodyContainer.tsx',
  cardHeaderText: 'object-record/record-board/record-board-card/components/RecordBoardCardHeader.tsx',
  cardBodyFields: 'object-record/record-board/record-board-card/components/RecordBoardCardBody.tsx',
  boardCard: 'object-record/record-board/record-board-card/components/RecordBoardCard.tsx',
  laneChip: 'object-record/record-group/components/RecordGroupChip.tsx',
  fetchMore: 'object-record/record-board/components/RecordBoardFetchMoreInViewTriggerComponent.tsx',
};

const constants = {
  RECORD_BOARD_COLUMN_WIDTH: 'object-record/record-board/constants/RecordBoardColumnWidth.ts',
  RECORD_BOARD_COLUMN_MIN_WIDTH: 'object-record/record-board/constants/RecordBoardColumnMinWidth.ts',
  RECORD_BOARD_COLUMN_MAX_WIDTH: 'object-record/record-board/constants/RecordBoardColumnMaxWidth.ts',
  RECORD_BOARD_COLUMN_PADDING_AND_BORDER_WIDTH: 'object-record/record-board/constants/RecordBoardColumnPaddingAndBorderWidth.ts',
  RECORD_BOARD_QUERY_PAGE_SIZE: 'object-record/record-board/constants/RecordBoardQueryPageSize.ts',
  RECORD_BOARD_COLUMN_WIDTH_CSS_VARIABLE_NAME: 'object-record/record-board/constants/RecordBoardColumnWidthCssVariableName.ts',
  SKELETON_HEIGHT_SIZES: 'twenty-ui:primitives/feedback/Skeleton/constants/SKELETON_HEIGHT_SIZES.ts',
};

const constantValue = (text, name) => {
  const match = text.match(new RegExp(name + '\\s*=\\s*([^;]+);', 'm'));
  return match ? match[1].replace(/\s+/g, ' ').trim() : null;
};

const styledBlocks = (path, text) => {
  const lines = text.split('\n');
  const blocks = [];
  for (let index = 0; index < lines.length; index += 1) {
    const declaration = lines[index].match(/^const\s+(Styled\w+)\s*=\s*styled(?:\.(\w+)|\[\w+\])?(?:<[^>]*>)?\s*`\s*$/);
    if (!declaration) continue;
    const block = { name: declaration[1], lines: [], start: index + 1 };
    let cursor = index + 1;
    while (cursor < lines.length && !/^`;?\s*$/.test(lines[cursor])) {
      block.lines.push(lines[cursor]);
      cursor += 1;
    }
    block.end = cursor;
    block.rules = block.lines
      .map((line, offset) => [line.trim(), block.start + offset + 1])
      .filter(([line]) => line.length > 0 && !line.startsWith('//') && !line.startsWith('import'))
      .filter(([line]) => /[:({]/.test(line) && !line.startsWith('export'))
      .map(([line, lineNo]) => ({ text: line, file: path, line: lineNo }));
    blocks.push(block);
  }
  return blocks;
};

const resolve = (path) => path.startsWith('twenty-ui:')
  ? UPSTREAM.replace('/packages/twenty-front/src/modules', '/packages/twenty-ui/src/') + path.slice('twenty-ui:'.length)
  : UPSTREAM + '/' + path;

const read = (path) => {
  const absolute = resolve(path);
  if (!existsSync(absolute)) throw new Error('missing upstream file ' + path);
  return readFileSync(absolute, 'utf8');
};

const collected = {};
for (const [key, path] of Object.entries(files)) {
  collected[key] = { path, blocks: styledBlocks(path, read(path)) };
}

const constantsCollected = {};
for (const [name, path] of Object.entries(constants)) {
  const text = read(path);
  constantsCollected[name] = {
    value: constantValue(text, name),
    file: path,
    line: text.split('\n').findIndex((line) => line.includes(name + ' =')) + 1,
  };
}

const boardCardHeights = read(files.fetchMore).split('\n')
  .map((line, index) => [line.trim(), index + 1])
  .filter(([line]) => line.startsWith('const BOARD_CARD'))
  .map(([line, lineNo]) => ({ text: line, file: files.fetchMore, line: lineNo }));

const out = { generatedFrom: UPSTREAM, components: collected, constants: constantsCollected, boardCardHeights };
writeFileSync(OUT, JSON.stringify(out, null, 2));
console.log('UPSTREAM_OK out=' + OUT + ' components=' + Object.keys(collected).length
  + ' blocks=' + Object.values(collected).reduce((sum, c) => sum + c.blocks.length, 0));
for (const [name, entry] of Object.entries(constantsCollected)) {
  console.log('  ' + name + ' = ' + entry.value + ' @ ' + entry.file + ':' + entry.line);
}
boardCardHeights.forEach((entry) => console.log('  ' + entry.text + ' @ ' + entry.file + ':' + entry.line));
