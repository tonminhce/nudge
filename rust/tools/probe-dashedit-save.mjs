import { readFileSync } from 'node:fs';

import { openSession } from './ui-parity-cdp.mjs';

const creds = JSON.parse(readFileSync('/tmp/nudge-dashedit-creds.json', 'utf8'));
const token = JSON.parse(readFileSync('/tmp/nudge-token-dashedit.json', 'utf8')).token;
const origin = creds.origin;

const session = await openSession({ port: 9411, width: 1440, height: 900 });
await session.goto(`${origin}/welcome`);
await session.evaluate(`(() => {
  document.cookie = 'accessToken=${token}; path=/; max-age=3600';
  return true;
})()`);
await session.storage({ 'nudge.token': token, 'nudge.workspaceId': creds.workspaceId ?? '' });
await session.goto(`${origin}/object/dashboard/7a7a0000-0000-4000-8000-000000000021`);
await session.wait('Boolean(document.querySelector(".page-layout-grid"))', 45000);

const mutation =
  'mutation UpdatePageLayoutWidget($id: String!, $input: UpdatePageLayoutWidgetInput!) { updatePageLayoutWidget(id: $id, input: $input) { id } }';
const payload = {
  id: 'f821fcc5-1caa-5e52-978e-fdc02105d7d7',
  input: {
    pageLayoutTabId: '7a7a0000-0000-4000-8000-000000000011',
    title: 'Deals by Company',
    type: 'GRAPH',
    configuration: { configurationType: 'PIE_CHART' },
    position: { layoutMode: 'GRID', row: 4, column: 5, rowSpan: 6, columnSpan: 6 },
  },
};

const result = await session.evaluate(`(async () => {
  const response = await fetch('${origin}/metadata', {
    method: 'POST',
    headers: { 'content-type': 'application/json', authorization: 'Bearer ' + ${JSON.stringify(token)} },
    credentials: 'same-origin',
    body: JSON.stringify({ query: ${JSON.stringify(mutation)}, operationName: 'UpdatePageLayoutWidget', variables: ${JSON.stringify(payload)} }),
  });
  return [response.status, (await response.text()).slice(0, 600)].join(' | ');
})()`);
console.log('browser mutation:', result);

const stored = await session.evaluate(`(() => [
  localStorage.getItem('nudge.serverUrl'),
  location.origin,
  (localStorage.getItem('nudge.token') ?? '').length,
].join(' | '))()`);
console.log('client storage:', stored);

await session.close?.();
process.exit(0);
