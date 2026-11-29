import { readFile, writeFile } from 'node:fs/promises';

const STATE_PATH = process.env.NUDGE_UIV_STATE ?? '/tmp/nudge-uiv-state.json';
const OUT_PATH = new URL('../parity/ui/create-view-mutations.json', import.meta.url);

const state = JSON.parse(await readFile(STATE_PATH, 'utf8'));

async function metadata(query, variables) {
  const response = await fetch(`${state.base}/metadata`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${state.accessToken}`,
    },
    body: JSON.stringify({ query, variables }),
  });
  const body = await response.json();
  return { status: response.status, body };
}

const documents = {
  createView: `mutation CreateView($input: CreateViewInput!) { createView(input: $input) { id name key type icon position visibility objectMetadataId } }`,
  createManyViewFields: `mutation CreateManyViewFields($inputs: [CreateViewFieldInput!]!) { createManyViewFields(inputs: $inputs) { id fieldMetadataId viewId isVisible position size isActive } }`,
  createViewFilter: `mutation CreateViewFilter($input: CreateViewFilterInput!) { createViewFilter(input: $input) { id fieldMetadataId operand value viewId } }`,
  createViewSort: `mutation CreateViewSort($input: CreateViewSortInput!) { createViewSort(input: $input) { id fieldMetadataId direction viewId } }`,
};

const objects = await metadata(
  `query { objects(paging: { first: 100 }, filter: {}) { edges { node { id namePlural fieldsList { id name label } } } } }`,
  {},
);
const people = objects.body.data.objects.edges
  .map((edge) => edge.node)
  .find((object) => object.namePlural === 'people');
const nameField = people.fieldsList.find((field) => field.name === 'name');

const probes = [];
const stamp = Date.now();

const created = await metadata(documents.createView, {
  input: {
    objectMetadataId: people.id,
    name: `Mutation Shape Probe ${stamp}`,
    icon: 'IconTable',
    type: 'TABLE',
    position: 90.0,
  },
});
probes.push({ mutation: 'createView', request: { query: documents.createView, variables: { input: created.body.data.createView ? { objectMetadataId: people.id, name: `Mutation Shape Probe ${stamp}`, icon: 'IconTable', type: 'TABLE', position: 90.0 } : null } }, response: created });
const viewId = created.body.data.createView.id;

const fieldInputs = people.fieldsList
  .filter((field) => ['name', 'emails', 'company'].includes(field.name))
  .slice(0, 3)
  .map((field, index) => ({
    viewId,
    fieldMetadataId: field.id,
    isVisible: true,
    position: index,
    size: 150,
  }));
const fields = await metadata(documents.createManyViewFields, { inputs: fieldInputs });
probes.push({ mutation: 'createManyViewFields', request: { query: documents.createManyViewFields, variables: { inputs: fieldInputs } }, response: fields });

const filterInput = {
  viewId,
  fieldMetadataId: nameField.id,
  operand: 'CONTAINS',
  value: 'a',
};
const filter = await metadata(documents.createViewFilter, { input: filterInput });
probes.push({ mutation: 'createViewFilter', request: { query: documents.createViewFilter, variables: { input: filterInput } }, response: filter });

const sortInput = {
  viewId,
  fieldMetadataId: nameField.id,
  direction: 'ASC',
};
const sort = await metadata(documents.createViewSort, { input: sortInput });
probes.push({ mutation: 'createViewSort', request: { query: documents.createViewSort, variables: { input: sortInput } }, response: sort });

await writeFile(
  OUT_PATH,
  `${JSON.stringify(
    {
      generatedAt: new Date().toISOString(),
      base: state.base,
      workspaceId: state.workspaceId,
      note: 'Request and response shapes for the four metadata mutations the record index sends when a view is created from the current view.',
      mutations: probes,
    },
    null,
    2,
  )}\n`,
);

console.log(
  'captured',
  probes.map((probe) => `${probe.mutation}:${probe.response.status}`).join(' '),
);
