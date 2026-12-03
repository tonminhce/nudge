import { readFileSync } from 'node:fs';

const [refPath, portPath, ...keys] = process.argv.slice(2);
const ref = JSON.parse(readFileSync(refPath, 'utf8')).nodes;
const port = JSON.parse(readFileSync(portPath, 'utf8')).nodes;
const want = keys.length ? keys : [...new Set([...Object.keys(ref), ...Object.keys(port)])];

const shape = (side, key) => {
  const n = side[key];
  if (!n) return 'MISSING';
  return `tag=${n.tag} cls="${(n.cls ?? '').slice(0, 60)}" role=${n.role ?? '-'} chain=${n.chain} rect=${Math.round(n.rect?.x ?? -1)},${Math.round(n.rect?.y ?? -1)} ${Math.round(n.rect?.w ?? -1)}x${Math.round(n.rect?.h ?? -1)}`;
};

for (const key of want) {
  const r = shape(ref, key);
  const p = shape(port, key);
  const same =
    (ref[key]?.tag ?? '') === (port[key]?.tag ?? '') &&
    (ref[key]?.chain ?? '') === (port[key]?.chain ?? '');
  console.log(`${same ? 'SAME  ' : 'DIFFER'} ${key}\n  ref  ${r}\n  port ${p}`);
}
