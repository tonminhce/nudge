import { readFile, writeFile } from 'node:fs/promises';

const STATE_PATH = process.env.NUDGE_UIV_STATE ?? '/tmp/nudge-uiv-state.json';
const OUT_PATH = new URL('../parity/reference/nudge-view-plane-actions.json', import.meta.url);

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
  updateViewField: `mutation UpdateViewField($input: UpdateViewFieldInput!) { updateViewField(input: $input) { id fieldMetadataId viewId isVisible position size isActive } }`,
};

const objects = await metadata(
  `query { objects(paging: { first: 100 }, filter: {}) { edges { node { id namePlural fieldsList { id name label type } } } } }`,
  {},
);
const people = objects.body.data.objects.edges
  .map((edge) => edge.node)
  .find((object) => object.namePlural === 'people');
const nameField = people.fieldsList.find((field) => field.name === 'name');

const views = await metadata(
  `query { views(paging: { first: 200 }, filter: {}) { edges { node { id name key objectMetadataId position type icon visibility } } } }`,
  {},
);
const indexView = views.body.data.views.edges
  .map((edge) => edge.node)
  .find((view) => view.objectMetadataId === people.id && view.key === 'INDEX');

const sourceFields = await metadata(
  `query { viewFields(paging: { first: 2000 }, filter: {}) { edges { node { id fieldMetadataId viewId isVisible position size isActive isCanonical aggregateOperation viewFieldGroupId relationTargetFieldMetadataId } } } }`,
  {},
);
const copied = sourceFields.body.data.viewFields.edges
  .map((edge) => edge.node)
  .filter((field) => field.viewId === indexView.id && field.isActive);

const stamp = Date.now();
const probes = [];

const createViewInput = {
  objectMetadataId: people.id,
  name: `Nudge Probe View ${stamp}`,
  icon: 'IconTable',
  type: 'TABLE',
  visibility: 'UNLISTED',
};
const created = await metadata(documents.createView, { input: createViewInput });
probes.push({
  mutation: 'createView',
  document: documents.createView,
  variables: { input: createViewInput },
  status: created.status,
  response: created.body,
});
const viewId = created.body.data.createView.id;

const fieldInputs = copied.map((field) => ({
  viewId,
  fieldMetadataId: field.fieldMetadataId,
  isVisible: field.isVisible,
  isCanonical: field.isCanonical ?? true,
  position: field.position,
  relationTargetFieldMetadataId: field.relationTargetFieldMetadataId ?? null,
  viewFieldGroupId: field.viewFieldGroupId ?? null,
  size: field.size > 0 ? field.size : 150,
  aggregateOperation: field.aggregateOperation ?? null,
}));
const fields = await metadata(documents.createManyViewFields, { inputs: fieldInputs });
probes.push({
  mutation: 'createManyViewFields',
  document: documents.createManyViewFields,
  variables: { inputs: fieldInputs },
  status: fields.status,
  response: fields.body,
});

const hidden = copied[copied.length - 1];
const updateInput = {
  id: hidden.id,
  update: { isVisible: false, position: hidden.position, size: hidden.size },
};
const updated = await metadata(documents.updateViewField, { input: updateInput });
probes.push({
  mutation: 'updateViewField',
  document: documents.updateViewField,
  variables: { input: updateInput },
  status: updated.status,
  response: updated.body,
});

await writeFile(
  OUT_PATH,
  `${JSON.stringify(
    {
      generatedAt: new Date().toISOString(),
      base: state.base,
      workspaceId: state.workspaceId,
      note: 'The exact mutation documents and inputs the Nudge frontend sends for the same three actions that were measured on the Twenty 2.61.0 reference, issued against the Nudge metadata API.',
      mutations: probes,
    },
    null,
    2,
  )}\n`,
);

console.log(
  'captured',
  probes.map((probe) => `${probe.mutation}:${probe.status}`).join(' '),
);
