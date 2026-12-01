import { readFileSync, writeFileSync } from 'node:fs';

const capture = JSON.parse(
  readFileSync('parity/reference/reference-people-wire-allpeople-2026-12-01.json', 'utf8'),
);

const upstream = {
  GetPublicWorkspaceDataByDomain: {
    rootField: 'getPublicWorkspaceDataByDomain',
    document: 'packages/twenty-front/src/modules/auth/graphql/queries/getPublicWorkspaceDataByDomain.ts:5',
    server: 'packages/twenty-server/src/engine/core-modules/auth/resolvers/auth.resolver.ts:566',
    arguments: '$origin: String!',
    selection: 'getPublicWorkspaceDataByDomain { id logo displayName workspaceUrls authProviders{sso,google,magicLink,password,microsoft} authBypassProviders }',
  },
  TrackAnalytics: {
    rootField: 'trackAnalytics',
    document: 'packages/twenty-front/src/modules/analytics/graphql/queries/track.ts:4',
    server: 'packages/twenty-server/src/engine/core-modules/event-log-emitter/resolvers/event-log-emitter.resolver.ts:86',
    arguments: '$type: AnalyticsType!, $event: String, $name: String, $properties: JSON',
    selection: 'trackAnalytics { success }',
  },
  CheckUserExists: {
    rootField: 'checkUserExists',
    document: 'packages/twenty-front/src/modules/auth/graphql/queries/checkUserExists.ts:4',
    server: 'packages/twenty-server/src/engine/core-modules/auth/resolvers/auth.resolver.ts:231',
    arguments: '$email: String!, $captchaToken: String',
    selection: 'checkUserExists { exists availableWorkspacesCount isEmailVerified }',
  },
  GetLoginTokenFromCredentials: {
    rootField: 'getLoginTokenFromCredentials',
    document: 'packages/twenty-front/src/modules/auth/graphql/mutations/getLoginTokenFromCredentials.ts:4',
    server: 'packages/twenty-server/src/engine/core-modules/auth/resolvers/auth.resolver.ts:285',
    arguments: '$email: String!, $password: String!, $captchaToken: String, $origin: String!',
    selection: 'getLoginTokenFromCredentials { loginToken{token,expiresAt} }',
  },
  getAuthTokensFromLoginToken: {
    rootField: 'getAuthTokensFromLoginToken',
    document: 'packages/twenty-front/src/modules/auth/graphql/mutations/getAccessTokensFromLoginToken.ts:4',
    server: 'packages/twenty-server/src/engine/core-modules/auth/resolvers/auth.resolver.ts:894',
    arguments: '$loginToken: String!, $origin: String!',
    selection: 'getAuthTokensFromLoginToken { tokens{accessOrWorkspaceAgnosticToken,refreshToken} }',
  },
  GetCurrentUser: {
    rootField: 'currentUser',
    document: 'packages/twenty-front/src/modules/users/graphql/queries/getCurrentUser.ts:6',
    server: 'packages/twenty-server/src/engine/core-modules/user/resolvers/user.resolver.ts:137',
    arguments: 'none',
    selection: 'currentUser { ...UserQueryFragment }',
  },
  MyConnectedAccounts: {
    rootField: 'myConnectedAccounts',
    document: 'packages/twenty-front/src/modules/settings/accounts/graphql/queries/getMyConnectedAccounts.ts:4',
    server: 'packages/twenty-server/src/engine/metadata-modules/connected-account/resolvers/connected-account.resolver.ts:49',
    arguments: 'none',
    selection: 'myConnectedAccounts { id handle provider authFailedAt scopes lastSignedInAt connectionParameters{IMAP,SMTP,CALDAV} }',
  },
  FindMinimalMetadata: {
    rootField: 'minimalMetadata',
    document: 'packages/twenty-front/src/modules/metadata-store/graphql/queries/findMinimalMetadata.ts:4',
    server: 'packages/twenty-server/src/engine/metadata-modules/minimal-metadata/minimal-metadata.resolver.ts:35',
    arguments: 'none',
    selection:
      'minimalMetadata { objectMetadataItems{id,nameSingular,namePlural,labelSingular,labelPlural,icon,isActive,isSystem,isRemote} views{id,type,key,objectMetadataId} collectionHashes{collectionName,hash} }',
  },
  FindManyApplications: {
    rootField: 'findManyApplications',
    document: 'packages/twenty-front/src/modules/applications/graphql/queries/findManyApplications.ts:4',
    server:
      'packages/twenty-server/src/engine/core-modules/application/application-install/application-install.resolver.ts:95',
    arguments: 'none',
    selection:
      'findManyApplications { id name description logoUrl version universalIdentifier applicationRegistrationId applicationRegistration{id,latestAvailableVersion,sourceType} requestedRoleId grantRoleId }',
  },
  ObjectMetadataItems: {
    rootField: 'objects',
    document: 'packages/twenty-front/src/modules/object-metadata/graphql/queries.ts:6',
    server:
      'packages/twenty-server/src/engine/metadata-modules/object-metadata/object-metadata.resolver.ts:99',
    arguments: '',
    selection:
      'objects { edges{node{...ObjectMetadataFields}} pageInfo{hasNextPage,hasPreviousPage,startCursor,endCursor} }',
    note: 'Sent over the REST /metadata endpoint, not /graphql.',
  },
  FindAllViews: {
    rootField: 'getViews',
    document: 'packages/twenty-front/src/modules/views/graphql/queries/findAllViews.ts:6',
    server: 'packages/twenty-server/src/engine/metadata-modules/view/resolvers/view.resolver.ts:144',
    arguments: '$viewTypes: [ViewType!]',
    selection: 'getViews(viewTypes: $viewTypes) { ...ViewFragment }',
  },
  FindFieldsWidgetViews: {
    rootField: 'getViews',
    document: 'packages/twenty-front/src/modules/views/graphql/queries/findFieldsWidgetViews.ts:6',
    server: 'packages/twenty-server/src/engine/metadata-modules/view/resolvers/view.resolver.ts:144',
    arguments: '$viewTypes: [ViewType!]',
    selection: 'getViews(viewTypes: $viewTypes) { ...ViewFragment }',
  },
  FindTableWidgetViews: {
    rootField: 'getViews',
    document: 'packages/twenty-front/src/modules/views/graphql/queries/findTableWidgetViews.ts:6',
    server: 'packages/twenty-server/src/engine/metadata-modules/view/resolvers/view.resolver.ts:144',
    arguments: '$viewTypes: [ViewType!]',
    selection: 'getViews(viewTypes: $viewTypes) { ...ViewFragment }',
  },
  FindAllRecordPageLayouts: {
    rootField: 'getPageLayouts',
    document: 'packages/twenty-front/src/modules/page-layout/graphql/queries/findAllRecordPageLayouts.ts:6',
    server: 'packages/twenty-server/src/engine/metadata-modules/page-layout/resolvers/page-layout.resolver.ts:81',
    arguments: '',
    selection: 'getPageLayouts(pageLayoutType: RECORD_PAGE) { ...PageLayoutFragment }',
  },
  FindAllRecordFormPageLayouts: {
    rootField: 'getPageLayouts',
    document: 'packages/twenty-front/src/modules/page-layout/graphql/queries/findAllRecordFormPageLayouts.ts:6',
    server: 'packages/twenty-server/src/engine/metadata-modules/page-layout/resolvers/page-layout.resolver.ts:81',
    arguments: '',
    selection: 'getPageLayouts(pageLayoutType: RECORD_FORM) { ...PageLayoutFragment }',
  },
  FindManyLogicFunctions: {
    rootField: 'findManyLogicFunctions',
    document: 'packages/twenty-front/src/modules/logic-functions/graphql/queries/findManyLogicFunctions.ts:6',
    server:
      'packages/twenty-server/src/engine/metadata-modules/logic-function/logic-function.resolver.ts:160',
    arguments: 'none',
    selection:
      'findManyLogicFunctions { ...LogicFunctionFields } (id name description runtime timeoutSeconds executionMode sourceHandlerPath handlerName cronTriggerSettings databaseEventTriggerSettings httpRouteTriggerSettings toolTriggerSettings workflowActionTriggerSettings applicationId universalIdentifier createdAt updatedAt)',
  },
  FindManyNavigationMenuItems: {
    rootField: 'navigationMenuItems',
    document:
      'packages/twenty-front/src/modules/navigation-menu-item/common/graphql/queries/findManyNavigationMenuItems.ts:6',
    server:
      'packages/twenty-server/src/engine/metadata-modules/navigation-menu-item/navigation-menu-item.resolver.ts:80',
    arguments: 'none',
    selection:
      'navigationMenuItems { ...NavigationMenuItemQueryFields } (id type userWorkspaceId targetRecordId targetObjectMetadataId viewId parentId name link nativePageKey builtInSectionKey icon color pageLayoutId agentChatChannelId workflowId agentId position applicationId universalIdentifier isActive createdAt updatedAt) + targetRecordIdentifier{id,labelIdentifier,imageIdentifier}',
  },
  FindManyCommandMenuItems: {
    rootField: 'commandMenuItems',
    document:
      'packages/twenty-front/src/modules/command-menu-item/graphql/queries/findManyCommandMenuItems.ts:6',
    server:
      'packages/twenty-server/src/engine/metadata-modules/command-menu-item/command-menu-item.resolver.ts:147',
    arguments: 'none',
    selection:
      'commandMenuItems { ...CommandMenuItemFields } (id universalIdentifier applicationId coreWorkflowVersionId workflowVersionId frontComponentId frontComponent{id,name,isHeadless} engineComponentKey label icon shortLabel position isPinned payload hotKeys conditionalAvailabilityExpression conditionalPinnedExpression availabilityType availabilityObjectMetadataId availabilityCoreObjectName navigationTargetObjectMetadataId pageLayoutId isActive)',
  },
  FindManyFrontComponents: {
    rootField: 'frontComponents',
    document: 'packages/twenty-front/src/modules/front-components/graphql/queries/findManyFrontComponents.ts:4',
    server:
      'packages/twenty-server/src/engine/metadata-modules/front-component/front-component.resolver.ts:165',
    arguments: 'none',
    selection:
      'frontComponents { id name applicationId builtComponentChecksum builtComponentPath componentName createdAt description isHeadless widgetAvailability{pageLayoutType,objectMetadataId} sourceComponentPath universalIdentifier updatedAt usesSdkClient frontComponentSharedDependenciesChecksum }',
  },
  AddQueryToEventStream: {
    rootField: 'addQueryToEventStream',
    document:
      'packages/twenty-front/src/modules/sse-db-event/graphql/mutations/AddQueryToEventStreamMutation.ts:4',
    server: 'packages/twenty-server/src/engine/subscriptions/event-stream.resolver.ts:217',
    arguments: '$input: AddQuerySubscriptionInput!',
    selection: 'addQueryToEventStream(input: $input) { Boolean }',
  },
  FindManyPeople: {
    rootField: 'people',
    document:
      'packages/twenty-front/src/modules/object-record/utils/generateFindManyRecordsQuery.ts:36',
    server:
      'packages/twenty-server/src/engine/api/graphql/workspace-schema-builder/graphql-type-generators/root-types/root-type.generator.ts:80',
    arguments:
      '$filter: PersonFilterInput, $orderBy: [PersonOrderByInput], $lastCursor: String, $limit: Int, $offset: Int',
    selection:
      'people(filter: $filter orderBy: $orderBy first: $limit after: $lastCursor offset: $offset) { edges{node{...},cursor} pageInfo{hasNextPage,hasPreviousPage,startCursor,endCursor} totalCount }',
  },
  AggregatePeople: {
    rootField: 'people',
    document: 'packages/twenty-front/src/modules/object-record/utils/generateAggregateQuery.ts:18',
    server:
      'packages/twenty-server/src/engine/api/graphql/workspace-schema-builder/utils/get-available-aggregations-from-object-fields.util.ts',
    arguments: '$filter: PersonFilterInput',
    selection:
      'people(filter: $filter) { aggregate scalars: totalCount, countUniqueValuesX, countEmptyX, countNotEmptyX, percentageEmptyX, minX, maxX, avgX, sumX }',
  },
  FindOneWorkspaceMember: {
    rootField: 'workspaceMember',
    document: 'packages/twenty-front/src/modules/object-record/hooks/useFindOneRecordQuery.ts:31',
    server:
      'packages/twenty-server/src/engine/api/graphql/workspace-schema-builder/graphql-type-generators/root-types/root-type.generator.ts:80',
    arguments: '$objectRecordId: UUID!',
    selection:
      'workspaceMember(filter: {id: {eq: $objectRecordId}}) { id name{firstName,lastName} userEmail avatarUrl colorScheme timeZone dateFormat numberFormat ... }',
  },
};

const all = [...(capture.requests ?? []), ...(capture.requestsAfterViewOpen ?? [])];
const captured = new Map();
for (const request of all) {
  let body = {};
  try {
    body = JSON.parse(request.postData ?? '{}');
  } catch {}
  const operation = request.operation ?? body.operationName ?? null;
  if (!operation || captured.has(operation)) continue;
  const query = (body.query ?? '').replace(/\s+/g, ' ').trim();
  const declaration = (query.match(/^(query|mutation)\s+\w+\s*(\([^)]*\))?/) ?? [])[2] ?? '()';
  captured.set(operation, {
    kind: query.startsWith('mutation') ? 'mutation' : 'query',
    declaredArguments: declaration.replace(/^\(/, '').replace(/\)$/, ''),
    sentVariables: Object.keys(body.variables ?? {}),
    endpoint: request.url.replace(/^https?:\/\/[^/]+/, ''),
    query,
    selection: query.slice(query.indexOf('{')),
  });
}

const rootField = (text) => {
  const keyword = /\b(query|mutation)\b\s+[A-Za-z_][A-Za-z0-9_]*/g;
  let last = null;
  let match = keyword.exec(text);
  while (match) {
    last = match;
    match = keyword.exec(text);
  }
  const region = last ? text.slice(last.index) : text;
  const brace = region.indexOf('{');
  if (brace === -1) return null;
  const inner = region.slice(brace + 1);
  const field = inner.match(/\s*([A-Za-z_][A-Za-z0-9_]*)/);
  return field ? field[1] : null;
};

const rows = [];
for (const [operation, reference] of captured) {
  const upstreamOperation = upstream[operation] ?? null;
  const upstreamArguments = upstreamOperation
    ? upstreamOperation.arguments === 'none'
      ? ''
      : upstreamOperation.arguments
    : null;
  const referenceArguments = reference.declaredArguments;
  const referenceRoot = rootField(reference.query);
  const upstreamRoot = upstreamOperation ? upstreamOperation.rootField : null;
  rows.push({
    operation,
    reference: {
      kind: reference.kind,
      declaredArguments: referenceArguments,
      sentVariables: reference.sentVariables,
      endpoint: reference.endpoint,
      selection: reference.selection.slice(0, 700),
      rootField: referenceRoot,
    },
    upstream: upstreamOperation
      ? { ...upstreamOperation, rootField: upstreamRoot }
      : null,
    match: upstreamOperation
      ? {
          operationName: true,
          arguments: upstreamArguments === referenceArguments,
          rootField: upstreamRoot === referenceRoot,
        }
      : null,
  });
}

rows.sort((a, b) => a.operation.localeCompare(b.operation));

const missingUpstream = rows.filter((row) => !row.upstream).map((row) => row.operation);
const argumentMismatches = rows
  .filter((row) => row.match && row.match.arguments === false)
  .map((row) => row.operation);

const report = {
  referenceVersion: capture.referenceVersion,
  capturedAt: capture.capturedAt,
  source: capture.source,
  browser: capture.browser,
  comparedAgainst: 'upstream Twenty 2.61.0 source (packages/twenty-front + packages/twenty-server)',
  operationCount: rows.length,
  operations: rows,
  summary: {
    matchedOperationNames: rows.filter((row) => row.upstream).length,
    matchedDeclaredArguments: rows.filter((row) => row.match?.arguments).length,
    missingUpstreamDefinition: missingUpstream,
    argumentMismatches,
  },
};

writeFileSync(
  'parity/reference/reference-people-ops-vs-upstream-2026-12-01.json',
  JSON.stringify(report, null, 2),
);

console.log(`operations captured: ${rows.length}`);
console.log(`upstream definition found: ${report.summary.matchedOperationNames}`);
console.log(`declared arguments identical: ${report.summary.matchedDeclaredArguments}`);
console.log(`missing upstream definition: ${missingUpstream.join(', ') || 'none'}`);
console.log(`argument mismatches: ${argumentMismatches.join(', ') || 'none'}`);
for (const row of rows) {
  console.log(
    `${row.operation} :: ${row.reference.kind} :: args(${row.reference.declaredArguments}) :: sent[${row.reference.sentVariables.join(',')}] :: ${row.reference.endpoint}`,
  );
}
