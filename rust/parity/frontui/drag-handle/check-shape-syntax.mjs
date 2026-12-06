// Offline syntax check for the injected SHAPE expression in probe-drag-and-focus.mjs.
// The probe parses SHAPE before it opens a browser, but that check costs a live server and a sign-in.
// This reproduces only the parse: cut the template literal, neutralise the ${...} interpolations, and
// hand the result to Function. rc=0 means the injected expression is syntactically valid.
import { readFileSync } from 'node:fs';

const file = process.argv[2];
const src = readFileSync(file, 'utf8');
const start = src.indexOf('const SHAPE = `');
const end = src.indexOf('})();`;');
if (start < 0 || end < 0) {
  console.log('SHAPE_CUT=FAIL markers-not-found');
  process.exit(2);
}
let body = src.slice(start + 'const SHAPE = `'.length, end + '})();'.length);
body = body.replace(/\$\{JSON\.stringify\([^)]*\)\}/g, '"__SEL__"');
if (body.includes('${')) {
  console.log('SHAPE_CUT=WARN unresolved-interpolation');
  body = body.replace(/\$\{[^}]*\}/g, '__X__');
}
try {
  new Function('return ' + body);
  console.log(`SHAPE_SYNTAX=ok chars=${body.length}`);
  // The parse above runs the body in ISOLATION, where a stray backtick just opens a nested template and
  // still parses. In the file that same backtick closes the outer template literal and the module fails to
  // load - which is what happened once. So the backtick count is checked against the real context.
  const rawBody = src.slice(start + 'const SHAPE = `'.length, src.indexOf('})();`'));
  const ticks = (rawBody.match(/`/g) || []).length;
  console.log(`SHAPE_BACKTICKS=${ticks}`);
  if (ticks !== 0) {
    console.log('SHAPE_SYNTAX=FAIL backtick-insideshape-closes-the-outer-literal');
    process.exit(4);
  }
  // CC-13/CC-11 field presence, and the selectors the scorer depends on.
  const required = ['dragPropsTally', 'regionFocus', 'regionFocusReachable', 'regionTabindexReachable', 'regionDrag', 'dragProps', 'shape', 'menuInert', 'draggableProp', 'hasCellDragAttr', 'roleButtonsDraggable', 'columnTitles', 'REGION_RULES'];
  const missing = required.filter((name) => !body.includes(name));
  console.log(`FIELDS_MISSING=${missing.length ? missing.join(',') : 'none'}`);
  process.exit(missing.length ? 3 : 0);
} catch (err) {
  console.log(`SHAPE_SYNTAX=FAIL ${err.message}`);
  process.exit(1);
}
