const uuids = [
  '00000000-0000-4000-8000-000000000000',
  '0b8d3f1e-1a2b-4c3d-9e8f-000000000001',
  '11111111-1111-4111-8111-111111111111',
  '99999999-9999-4999-8999-999999999999',
  'a0000000-0000-4000-8000-000000000000',
  'afffffff-ffff-4fff-8fff-ffffffffffff',
  'b0000000-0000-4000-8000-000000000000',
  'f0000000-0000-4000-8000-000000000000',
  '2b3c-0000-0000-0000-00000000000000',
  '00000000-0000-4000-8000-00000000000a',
];

const bytes = [...uuids].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
const locale = [...uuids].sort((a, b) => String(a).localeCompare(String(b)));

const random = Array.from({ length: 4000 }, () => crypto.randomUUID());
const randomBytes = [...random].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
const randomLocale = [...random].sort((a, b) => String(a).localeCompare(String(b)));

const mixed = ['Z-1', 'a-1', 'A_1', 'a1', '-', '0', '9', 'é', 'e', '10', '2'];
const mixedBytes = [...mixed].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
const mixedLocale = [...mixed].sort((a, b) => String(a).localeCompare(String(b)));

console.log(
  JSON.stringify(
    {
      node: process.version,
      defaultLocale: Intl.DateTimeFormat().resolvedOptions().locale,
      uuidFixtureEqual: JSON.stringify(bytes) === JSON.stringify(locale),
      random4000Equal: JSON.stringify(randomBytes) === JSON.stringify(randomLocale),
      mixedEqual: JSON.stringify(mixedBytes) === JSON.stringify(mixedLocale),
      mixedBytes,
      mixedLocale,
      firstDifferenceIndex: randomBytes.findIndex((id, index) => id !== randomLocale[index]),
    },
    null,
    2,
  ),
);
