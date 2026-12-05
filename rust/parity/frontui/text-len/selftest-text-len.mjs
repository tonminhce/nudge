import { diffSurfaces } from '../../../tools/ui-parity-harness.mjs';

const surface = (text, textLen) => ({
  capture: { selectors: { actor: '.cell' } },
  selectors: {
    actor: { found: true, matchCount: 1, tag: 'DIV', text, textLen },
  },
});

const trimmed_equal_length_divergent = diffSurfaces(surface('-', 2), surface('-', 1));
const both_equal = diffSurfaces(surface('-', 2), surface('-', 2));
const leaf_only_visible = trimmed_equal_length_divergent.differences.map((row) => row.path);

const checks = [
  ['the trimmed text projection reports no difference',
    !leaf_only_visible.includes('selectors.actor.text')],
  ['the raw length reports the whitespace byte',
    leaf_only_visible.includes('selectors.actor.textLen')],
  ['the length leg is decisive, not always red',
    both_equal.differenceCount === 0 && both_equal.matched],
  ['the length leg is a number so tolerance 0 compares it exactly',
    trimmed_equal_length_divergent.differenceCount === 1
    && trimmed_equal_length_divergent.tolerance === 0
    && trimmed_equal_length_divergent.differences[0].delta === -1],
];

let failed = 0;
for (const [label, ok] of checks) {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${label}`);
  if (!ok) failed += 1;
}
console.log(`TEXT_LEN_SELFTEST_CHECKS=${checks.length} FAILED=${failed}`);
process.exit(failed === 0 ? 0 : 1);
