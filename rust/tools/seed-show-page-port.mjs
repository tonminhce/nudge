import assert from 'node:assert/strict';
import { chmodSync, writeFileSync } from 'node:fs';
import { randomBytes } from 'node:crypto';

const base = (process.env.SEED_ORIGIN ?? 'http://127.0.0.1:3012').replace(/\/$/, '');
const out = process.env.SEED_OUT ?? '/tmp/sp-res-port-creds.json';

const api = async (path, { method = 'POST', token, body } = {}) => {
  const response = await fetch(base + path, {
    method,
    headers: {
      'content-type': 'application/json',
      ...(token ? { authorization: 'Bearer ' + token } : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await response.text();
  if (!response.ok) throw new Error(path + ' -> ' + response.status + ' ' + text.slice(0, 200));
  return JSON.parse(text);
};

const metadata = async (token, query) => {
  const payload = await api('/metadata', { token, body: { query, variables: {} } });
  if (payload.errors) throw new Error(JSON.stringify(payload.errors).slice(0, 300));
  return payload.data;
};

const password = 'SpRes!' + randomBytes(9).toString('base64url');
const email = `show-page-residuals-${Date.now()}@example.com`;

// The dropped REST /auth/sign-up route is carried by the metadata root: the token arrives under
// tokens.accessOrWorkspaceAgnosticToken and the workspace under availableWorkspacesForSignUp, and the
// root takes no display label or subdomain - those belong to signUpInNewWorkspace.
const signed = (
  await metadata(
    null,
    `mutation { signUp(email: ${JSON.stringify(email)}, password: ${JSON.stringify(password)}, ` +
      'captchaToken: "", locale: "en", verifyEmailRedirectPath: "/verify", ' +
      'affiliatePartnerName: "") { tokens { accessOrWorkspaceAgnosticToken { token } } ' +
      'availableWorkspaces { availableWorkspacesForSignUp { id } } } }',
  )
).signUp;
const token = signed?.tokens?.accessOrWorkspaceAgnosticToken?.token;
assert.ok(token, 'sign-up returned an access token');
const workspaceId = signed?.availableWorkspaces?.availableWorkspacesForSignUp?.[0]?.id;
assert.ok(workspaceId, 'sign-up returned a workspace id');

const write_state = (extra) =>
  writeFileSync(
    out,
    JSON.stringify({ origin: base, token, workspaceId, email, password, ...extra }, null, 2),
  );
write_state({ created: [] });
chmodSync(out, 0o600);

const objects = await metadata(
  token,
  'query { objects(paging: { first: 300 }) { edges { node { id nameSingular namePlural fieldsList { id name type } } } } }',
);
const nodes = objects.objects.edges.map((edge) => edge.node);
const person = nodes.find((object) => object.namePlural === 'people');
assert.ok(person, 'the workspace exposes people');
const fieldNames = new Set(person.fieldsList.map((field) => field.name));
const company = nodes.find((object) => object.namePlural === 'companies');

const created = [];
const only = (data) =>
  Object.fromEntries(Object.entries(data).filter(([key]) => fieldNames.has(key)));
const createPerson = async (data) => {
  const payload = await api('/rest/people', { token, body: { data } });
  const node = payload.data ?? payload;
  created.push({ id: node.id, name: data?.name?.firstName });
  return node;
};

await createPerson(
  only({
    name: { firstName: 'Bob', lastName: 'Diaz' },
    jobTitle: 'VP of Sales Ops',
  }),
);
if (company) {
  const companyNode = (
    await api('/rest/companies', { token, body: { data: { name: 'Wayne Enterprises' } } })
  ).data;
  await createPerson(
    only({
      name: { firstName: 'Lucia', lastName: 'Terrace' },
      companyId: companyNode?.id ?? companyNode?.data?.id,
      phoneNumber: '+1 201 555 0148',
    }),
  );
} else {
  await createPerson(
    only({
      name: { firstName: 'Lucia', lastName: 'Terrace' },
      phoneNumber: '+1 201 555 0148',
    }),
  );
}
await createPerson(
  only({
    name: { firstName: 'Ada', lastName: 'Lovelace' },
    city: 'London',
    description: 'Analyst',
  }),
);

write_state({ created });
console.log('seeded', created.length, 'people into', base, 'wrote', out);
