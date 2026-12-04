import { readFileSync, writeFileSync } from 'node:fs';

const dir = new URL('.', import.meta.url).pathname;
const read = (name) =>
  JSON.parse(readFileSync(dir + name, 'utf8')).idle.tokens;

const reference = read('record-index-motion-reference.json');
const port = read('record-index-motion-port.json');

const normalise = (value) =>
  (value ?? '')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/\/0?\./g, '/.')
    .replace(/(^|[ (])0\./g, '$1.')
    .replace(/\s*\/\s*(?=\.)/g, '/')
    .replace(/ ,/g, ',');

const keys = Object.keys(reference);
const lines = [];
const differing = [];
let same = 0;

for (const key of keys) {
  const left = normalise(reference[key]);
  const right = normalise(port[key]);
  if (left === right) {
    same += 1;
    lines.push(`MATCH ${key.padEnd(38)} ${JSON.stringify(reference[key])}`);
  } else {
    differing.push(key);
    lines.push(
      `DIFF  ${key.padEnd(38)} ref=${JSON.stringify(reference[key])} port=${JSON.stringify(port[key])}`,
    );
  }
}

const header = [
  '# Token parity: reference vs port (2026-12-04)',
  '# Source: record-index-motion-{reference,port}.json -> idle.tokens (the computed value of each',
  '# custom property on the themed root). Values are compared after normalising the CSS text:',
  '# the reference stylesheet is minified without leading zeros and with the compact colour',
  '# alpha syntax, so "0.15" vs ".15" and "rgb(1 1 1/.5)" vs "rgb(1 1 1 / 0.5)" are the same',
  '# computed value.',
  `tokens compared: ${keys.length} | same: ${same} | differing: ${differing.length}`,
  '',
];

writeFileSync(dir + 'token-diff-reference-vs-port.txt', header.concat(lines).join('\n') + '\n');
console.log(`compared ${keys.length} same ${same} differing ${differing.length}`);
for (const key of differing) {
  console.log(`DIFF ${key} ref=${JSON.stringify(reference[key])} port=${JSON.stringify(port[key])}`);
}
