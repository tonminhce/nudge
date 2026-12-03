| leg | ref (authed) | port (authed) | raw bytes | legs clean |
|---|---|---|---|---|
| `GET /application-registration-claim/github/callback` | 302 text/plain; charset=utf-8 | 302 text/plain; charset=utf-8 | yes | both |
| `GET /application-registration-claim/github/callback?code&state` | 302 text/plain; charset=utf-8 | 302 text/plain; charset=utf-8 | yes | both |
| `GET /application-registration-claim/github/callback?error=access_denied` | 302 text/plain; charset=utf-8 | 302 text/plain; charset=utf-8 | yes | both |
| `GET /rest/ai-front-components/drafts/{id}` | 403 application/json; charset=utf-8 | 403 application/json; charset=utf-8 | yes | both |
| `GET /rest/ai-front-components/drafts/{id} (non-uuid)` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | yes | both |
| `GET /rest/ai-front-components/preview-error (no draft)` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | norm | authed:bodyHead |
| `GET /rest/front-component-shared-dependencies/{applicationId}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-component-shared-dependencies/{applicationId}/{cacheKey}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-components/{id}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-components/{id}/{cacheKey}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/sdk-client/metadata` | 200 application/javascript | 200 application/javascript | yes | both |
| `GET /rest/sdk-client/metadata/{checksum}` | 200 application/javascript | 200 application/javascript | yes | both |
| `GET /rest/sdk-client/{applicationId}/{bogusModule}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/sdk-client/{applicationId}/{moduleName}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/sdk-client/{applicationId}/{moduleName}/{checksum}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `POST /rest/ai-front-components/drafts/{id}/preview-error (invalid message)` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | yes | both |
| `POST /rest/ai-front-components/drafts/{id}/preview-error (no body field)` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | yes | both |
| `POST /rest/ai-front-components/drafts/{id}/preview-error (plain ctype)` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | yes | both |
| `POST /rest/ai-front-components/drafts/{id}/preview-error (valid message)` | 403 application/json; charset=utf-8 | 403 application/json; charset=utf-8 | yes | both |
| `REGRESSION GET /apps/connections/get` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `REGRESSION GET /apps/connections/list` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `REGRESSION GET /cloudflare/custom-hostname-webhooks` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `REGRESSION GET /emailing/o/{token}` | 200 image/gif | 200 image/gif | yes | both |
| `REGRESSION GET /emailing/unsubscribe` | 400 text/html; charset=utf-8 | 400 text/html; charset=utf-8 | yes | both |
| `REGRESSION GET /emailing/unsubscribe/all` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `REGRESSION GET /emailing/unsubscribe/preferences` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |

| leg | ref (authed) | port (authed) | raw bytes | legs clean |
|---|---|---|---|---|
| `DELETE /rest/ai-front-components/drafts/{id}` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | norm | authed:bodyHead |
| `GET /application-registration-claim` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /application-registration-claim/github` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /application-registration-claim/github/callback?state=empty` | 302 text/plain; charset=utf-8 | 302 text/plain; charset=utf-8 | yes | both |
| `GET /application-registration-claim/github/callback?state={accessToken}` | 302 text/plain; charset=utf-8 | 302 text/plain; charset=utf-8 | yes | both |
| `GET /application-registration-claim/nope` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/ai-front-components/drafts/{id}/preview-error` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | norm | authed:bodyHead |
| `GET /rest/front-component-shared-dependencies/{nil}/{sha256}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-component-shared-dependencies/{nonUuid}` | 500 application/json; charset=utf-8 | 500 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-component-shared-dependencies/{realApp}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-component-shared-dependencies/{realApp}/{cacheKey}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-components` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-components/{nonUuid}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-components/{realApp}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/front-components/{realApp}/{sha256}` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/sdk-client` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | yes | both |
| `GET /rest/sdk-client/metadata/deadbeef` | 200 application/javascript | 200 application/javascript | yes | both |
| `GET /rest/sdk-client/metadata/metadata` | 200 application/javascript | 200 application/javascript | yes | both |
| `GET /rest/sdk-client/metadata/{sha256}` | 200 application/javascript | 200 application/javascript | yes | both |
| `GET /rest/sdk-client/{nil}/metadata` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/sdk-client/{nonUuid}/core` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/sdk-client/{nonUuid}/metadata` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `GET /rest/sdk-client/{realApp}/core` | 200 application/javascript | 501 - | norm | authed:status,contentType,cacheControl,xContentTypeOptions,bodyHead |
| `GET /rest/sdk-client/{realApp}/metadata` | 200 application/javascript | 200 application/javascript | yes | both |
| `GET /rest/sdk-client/{realApp}/metadata/{sha256}` | 200 application/javascript | 200 application/javascript | yes | both |
| `GET /rest/sdk-client/{realApp}/nope` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `POST /application-registration-claim/github/callback` | 404 application/json; charset=utf-8 | 404 application/json; charset=utf-8 | yes | both |
| `POST /rest/ai-front-components/drafts/{id}/preview-error (2001 chars)` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | yes | both |
| `POST /rest/ai-front-components/drafts/{id}/preview-error (number message)` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | yes | both |
| `POST /rest/ai-front-components/drafts/{nonUuid}/preview-error` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | yes | both |
| `POST /rest/sdk-client/metadata` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | norm | authed:bodyHead |
| `PUT /rest/front-components/{id}` | 400 application/json; charset=utf-8 | 400 application/json; charset=utf-8 | norm | authed:bodyHead |

