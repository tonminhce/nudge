import { readFileSync } from 'node:fs';

const reference = JSON.parse(readFileSync(process.argv[2] ?? 'parity/icons/reference-icons-2026-12-01.json', 'utf8'));
const nudge = JSON.parse(readFileSync(process.argv[3] ?? 'parity/icons/port-icons-2026-12-01.json', 'utf8'));

const trim = (value) => String(value ?? '').replace('color(display-p3 ', '').replace(')', '');
const shortContext = (context) => String(context ?? '').split(' < ').slice(0, 3).join(' < ');

const collect = (capture) => {
  const byClass = {};
  for (const [className, instances] of Object.entries(capture.route_capture?.sweep ?? {})) {
    byClass[className] = instances.map((instance) => ({
      stroke: trim(instance.stroke),
      attr: instance.strokeAttr,
      context: shortContext(instance.context),
    }));
  }
  return byClass;
};

// Instances pair across sides only when the class renders exactly once per
// page; per-page DOM order differs between the applications, so anything
// beyond single-instance classes is reported per side instead of paired.
const refByClass = collect(reference);
const nudgeByClass = collect(nudge);
const classes = [...new Set([...Object.keys(refByClass), ...Object.keys(nudgeByClass)])].sort();

console.log('## Single-instance classes (paired by call site)');
console.log();
console.log('| icon | port context | reference stroke | port stroke | port stroke attr | verdict |');
console.log('|---|---|---|---|---|---|');
for (const className of classes) {
  const refInstances = refByClass[className] ?? [];
  const portInstances = nudgeByClass[className] ?? [];
  if (refInstances.length !== 1 || portInstances.length !== 1) continue;
  const name = className.replace('tabler-icon-', '');
  const refInstance = refInstances[0];
  const portInstance = portInstances[0];
  console.log(
    `| ${name} | ${portInstance.context} | ${refInstance.stroke} | ${portInstance.stroke} | ${portInstance.attr ?? ''} | ${refInstance.stroke === portInstance.stroke ? 'match' : 'DIFF'} |`,
  );
}

console.log();
console.log('## Per side (multi-instance classes, context in the app markup)');
for (const className of classes) {
  const refInstances = refByClass[className] ?? [];
  const portInstances = nudgeByClass[className] ?? [];
  if (refInstances.length <= 1 && portInstances.length <= 1) continue;
  console.log(`### ${className.replace('tabler-icon-', '')}`);
  console.log('- reference:');
  for (const instance of refInstances) console.log(`  - ${instance.stroke} | ${instance.attr ?? ''} | ${instance.context}`);
  console.log('- nudge:');
  for (const instance of portInstances) console.log(`  - ${instance.stroke} | ${instance.attr ?? ''} | ${instance.context}`);
}
