# Audit checklist

Worktree: `/Users/tonminh-mac/.codex/worktrees/rust-crm-audit/nudge`
Base commit: `ee31847` (`origin/main`), detached
Tracked files inventoried: **591**

Status: `[x]` reviewed, `[~]` inspected in part / requires more path-level review, `[ ]` not yet reviewed, `[asset]` non-executable binary asset inventoried. This file is maintained during the audit.

## Architecture research notes

- [ ] `rust/research/auth-permissions.md`
- [ ] `rust/research/data-model.md`
- [ ] `rust/research/frontend-architecture.md`
- [ ] `rust/research/frontend-inventory.md`
- [ ] `rust/research/graphql-rest-api.md`
- [ ] `rust/research/permissions.md`
- [ ] `rust/research/query-layer.md`
- [ ] `rust/research/workers-workflows-integrations.md`
- [ ] `rust/research/workspace-migrations.md`

## CI and repository automation

- [ ] `.github/assets/logo-nudge-dark.svg`
- [ ] `.github/assets/logo-nudge-light.svg`
- [~] `.github/workflows/ci.yml`

## Crate / rust/crates/core

- [~] `rust/crates/core/Cargo.toml`
- [~] `rust/crates/core/src/config.rs`
- [ ] `rust/crates/core/src/error.rs`
- [ ] `rust/crates/core/src/ids.rs`
- [ ] `rust/crates/core/src/lib.rs`

## Crate / rust/crates/front-app

- [ ] `rust/crates/front-app/.gitignore`
- [ ] `rust/crates/front-app/Cargo.toml`
- [ ] `rust/crates/front-app/Trunk.toml`
- [ ] `rust/crates/front-app/assets/animations.css`
- [asset] `rust/crates/front-app/assets/fonts/inter-400.woff2`
- [asset] `rust/crates/front-app/assets/fonts/inter-500.woff2`
- [asset] `rust/crates/front-app/assets/fonts/inter-600.woff2`
- [asset] `rust/crates/front-app/assets/icons/favicon.ico`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-1024.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-144.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-152.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-167.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-180.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-192.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-384.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-48.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-512.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-72.png`
- [asset] `rust/crates/front-app/assets/icons/nudge-mark-96.png`
- [ ] `rust/crates/front-app/assets/manifest.json`
- [ ] `rust/crates/front-app/assets/nudge-logo-dark.svg`
- [ ] `rust/crates/front-app/assets/nudge-logo-light.svg`
- [ ] `rust/crates/front-app/assets/nudge-mark.svg`
- [ ] `rust/crates/front-app/assets/primitives.css`
- [ ] `rust/crates/front-app/assets/style.css`
- [ ] `rust/crates/front-app/assets/tokens-dark.css`
- [ ] `rust/crates/front-app/assets/tokens-light.css`
- [ ] `rust/crates/front-app/index.html`
- [ ] `rust/crates/front-app/src/app.rs`
- [ ] `rust/crates/front-app/src/auth.rs`
- [ ] `rust/crates/front-app/src/command_menu.rs`
- [ ] `rust/crates/front-app/src/file_field.rs`
- [ ] `rust/crates/front-app/src/head.rs`
- [ ] `rust/crates/front-app/src/layout.rs`
- [ ] `rust/crates/front-app/src/main.rs`
- [ ] `rust/crates/front-app/src/pages.rs`
- [ ] `rust/crates/front-app/src/record_field_editor.rs`
- [ ] `rust/crates/front-app/src/record_filters.rs`
- [ ] `rust/crates/front-app/src/record_index.rs`
- [ ] `rust/crates/front-app/src/record_merge.rs`
- [ ] `rust/crates/front-app/src/record_order.rs`
- [ ] `rust/crates/front-app/src/record_views.rs`
- [ ] `rust/crates/front-app/src/records.rs`
- [ ] `rust/crates/front-app/src/rendered_dom.rs`
- [ ] `rust/crates/front-app/src/settings.rs`
- [ ] `rust/crates/front-app/src/side_panel.rs`
- [ ] `rust/crates/front-app/src/validation_rules.rs`
- [ ] `rust/crates/front-app/src/view_query.rs`

## Crate / rust/crates/front-core

- [ ] `rust/crates/front-core/Cargo.toml`
- [ ] `rust/crates/front-core/src/access_context.rs`
- [ ] `rust/crates/front-core/src/client.rs`
- [ ] `rust/crates/front-core/src/client_config.rs`
- [ ] `rust/crates/front-core/src/conditional_availability.rs`
- [ ] `rust/crates/front-core/src/favicon.rs`
- [ ] `rust/crates/front-core/src/file_upload.rs`
- [ ] `rust/crates/front-core/src/lib.rs`
- [ ] `rust/crates/front-core/src/metadata_store.rs`
- [ ] `rust/crates/front-core/src/optimistic.rs`
- [ ] `rust/crates/front-core/src/page_title.rs`
- [ ] `rust/crates/front-core/src/projection.rs`
- [ ] `rust/crates/front-core/src/query_builder.rs`
- [ ] `rust/crates/front-core/src/query_cache.rs`
- [ ] `rust/crates/front-core/src/record_fields.rs`
- [ ] `rust/crates/front-core/src/search.rs`
- [ ] `rust/crates/front-core/src/sse.rs`
- [ ] `rust/crates/front-core/tests/live_reference.rs`

## Crate / rust/crates/front-ui

- [ ] `rust/crates/front-ui/Cargo.toml`
- [ ] `rust/crates/front-ui/fixtures/TwentyIconDictionary.ts`
- [ ] `rust/crates/front-ui/fixtures/icons/alert-triangle.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/arrow-right.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/arrows-sort.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/bell.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/bookmark.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/building-skyscraper.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/building.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/calendar.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/check.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/checkbox.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/chevron-down.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/chevron-left.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/chevron-right.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/chevron-up.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/chevrons-left.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/columns-3.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/copy.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/dots-vertical.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/dots.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/external-link.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/eye-off.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/eye.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/filter.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/grip-vertical.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/home.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/info-circle.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/key.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/layout-kanban.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/layout-list.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/lego.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/loader.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/lock.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/mail.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/menu-2.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/moon.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/notes.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/pencil.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/phone.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/plus.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/refresh.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/search.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/selector.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/settings-automation.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/settings.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/sparkles.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/star.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/sun.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/table.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/tag.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/target-arrow.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/terminal.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/trash.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/user.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/users.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/world.svg`
- [ ] `rust/crates/front-ui/fixtures/icons/x.svg`
- [ ] `rust/crates/front-ui/fixtures/theme-dark.css`
- [ ] `rust/crates/front-ui/fixtures/theme-light.css`
- [ ] `rust/crates/front-ui/fixtures/yarn-lock-tabler.txt`
- [ ] `rust/crates/front-ui/src/bin/gen-tokens.rs`
- [ ] `rust/crates/front-ui/src/components.rs`
- [ ] `rust/crates/front-ui/src/components/avatar.rs`
- [ ] `rust/crates/front-ui/src/components/badge.rs`
- [ ] `rust/crates/front-ui/src/components/breadcrumb.rs`
- [ ] `rust/crates/front-ui/src/components/button.rs`
- [ ] `rust/crates/front-ui/src/components/checkbox.rs`
- [ ] `rust/crates/front-ui/src/components/chip.rs`
- [ ] `rust/crates/front-ui/src/components/citations.rs`
- [ ] `rust/crates/front-ui/src/components/collapsible.rs`
- [ ] `rust/crates/front-ui/src/components/dialog.rs`
- [ ] `rust/crates/front-ui/src/components/icon_button.rs`
- [ ] `rust/crates/front-ui/src/components/input.rs`
- [ ] `rust/crates/front-ui/src/components/list_item.rs`
- [ ] `rust/crates/front-ui/src/components/menu.rs`
- [ ] `rust/crates/front-ui/src/components/overlay_support.rs`
- [ ] `rust/crates/front-ui/src/components/popover.rs`
- [ ] `rust/crates/front-ui/src/components/select.rs`
- [ ] `rust/crates/front-ui/src/components/separator.rs`
- [ ] `rust/crates/front-ui/src/components/side_panel.rs`
- [ ] `rust/crates/front-ui/src/components/skeleton.rs`
- [ ] `rust/crates/front-ui/src/components/switch.rs`
- [ ] `rust/crates/front-ui/src/components/table.rs`
- [ ] `rust/crates/front-ui/src/components/tabs.rs`
- [ ] `rust/crates/front-ui/src/components/tag.rs`
- [ ] `rust/crates/front-ui/src/components/textarea.rs`
- [ ] `rust/crates/front-ui/src/components/theme.rs`
- [ ] `rust/crates/front-ui/src/components/toast.rs`
- [ ] `rust/crates/front-ui/src/components/tooltip.rs`
- [ ] `rust/crates/front-ui/src/gallery.rs`
- [ ] `rust/crates/front-ui/src/icons.rs`
- [ ] `rust/crates/front-ui/src/icons/custom.rs`
- [ ] `rust/crates/front-ui/src/icons/data.json`
- [ ] `rust/crates/front-ui/src/icons/generated.rs`
- [ ] `rust/crates/front-ui/src/icons/tests.rs`
- [ ] `rust/crates/front-ui/src/lib.rs`
- [ ] `rust/crates/front-ui/src/tokens.rs`
- [ ] `rust/crates/front-ui/src/tokens/generated.rs`
- [ ] `rust/crates/front-ui/src/tokens/tests.rs`
- [ ] `rust/crates/front-ui/theme/generated/tokens-dark.css`
- [ ] `rust/crates/front-ui/theme/generated/tokens-light.css`
- [ ] `rust/crates/front-ui/tools/gen_animations.py`
- [ ] `rust/crates/front-ui/tools/gen_custom_icons.py`
- [ ] `rust/crates/front-ui/tools/gen_icons.py`
- [ ] `rust/crates/front-ui/tools/gen_tokens.py`

## Crate / rust/crates/server

- [~] `rust/crates/server/Cargo.toml`
- [ ] `rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql`
- [ ] `rust/crates/server/migrations/core/20260101000100_core_baseline.sql`

## Infrastructure

- [~] `rust/infra/Dockerfile`
- [~] `rust/infra/docker-compose.prod.yml`
- [~] `rust/infra/docker-compose.yml`

## Parity and benchmark evidence

- [asset] `rust/parity/auth/nudge.png`
- [asset] `rust/parity/auth/reference.png`
- [ ] `rust/parity/overlays/browser-evidence.json`
- [asset] `rust/parity/overlays/gallery-modal.png`
- [asset] `rust/parity/overlays/popover-flip.png`
- [asset] `rust/parity/people-index/nudge.png`
- [ ] `rust/parity/performance/backend-2026-11-29.json`
- [asset] `rust/parity/record-show/nudge.png`
- [ ] `rust/parity/reference/create-view-comparison.json`
- [ ] `rust/parity/reference/find-many-first2-verification.json`
- [ ] `rust/parity/reference/merge-people-live.json`
- [ ] `rust/parity/reference/nudge-view-plane-actions.json`
- [ ] `rust/parity/reference/read-only-record-parity-2026-11-30.json`
- [ ] `rust/parity/reference/read-only-record-parity-security-release-2026-11-30.json`
- [ ] `rust/parity/reference/reference-page-layouts-response-2026-11-30.json`
- [asset] `rust/parity/reference/reference-people-2026-11-30.png`
- [ ] `rust/parity/reference/reference-rest-groupby-order-shapes-2026-11-30.json`
- [ ] `rust/parity/reference/reference-view-rows-2026-11-30.json`
- [ ] `rust/parity/reference/reference-view-wire-2026-11-30.json`
- [ ] `rust/parity/reference/reference-vs-nudge-page-layouts-2026-11-30.json`
- [ ] `rust/parity/reference/view-metadata-schema.json`
- [ ] `rust/parity/reference/view-plane-actions.json`
- [ ] `rust/parity/reference/view-roots-comparison.json`
- [ ] `rust/parity/ui/animation-browser-checklist-2.61.0.md`
- [ ] `rust/parity/ui/animation-browser-evidence.json`
- [ ] `rust/parity/ui/animation-inventory-2.61.0.md`
- [ ] `rust/parity/ui/column-visibility-evidence.json`
- [ ] `rust/parity/ui/command-menu-evidence.json`
- [asset] `rust/parity/ui/command-menu.png`
- [ ] `rust/parity/ui/create-view-flow-evidence.json`
- [ ] `rust/parity/ui/create-view-mutations.json`
- [ ] `rust/parity/ui/create-view-private-evidence.json`
- [ ] `rust/parity/ui/head-command-menu-diff.json`
- [ ] `rust/parity/ui/head-command-menu-nudge.json`
- [ ] `rust/parity/ui/head-command-menu-reference.json`
- [ ] `rust/parity/ui/head-create-profile-diff.json`
- [ ] `rust/parity/ui/head-create-profile-nudge.json`
- [ ] `rust/parity/ui/head-create-profile-reference.json`
- [ ] `rust/parity/ui/head-password-reset-diff.json`
- [ ] `rust/parity/ui/head-password-reset-nudge.json`
- [ ] `rust/parity/ui/head-password-reset-reference.json`
- [ ] `rust/parity/ui/head-people-index-diff.json`
- [ ] `rust/parity/ui/head-people-index-nudge.json`
- [ ] `rust/parity/ui/head-people-index-reference.json`
- [ ] `rust/parity/ui/head-record-show-diff.json`
- [ ] `rust/parity/ui/head-record-show-nudge.json`
- [ ] `rust/parity/ui/head-record-show-reference.json`
- [ ] `rust/parity/ui/head-settings-general-diff.json`
- [ ] `rust/parity/ui/head-settings-general-nudge.json`
- [ ] `rust/parity/ui/head-settings-general-reference.json`
- [ ] `rust/parity/ui/head-signin-diff.json`
- [ ] `rust/parity/ui/head-signin-nudge.json`
- [ ] `rust/parity/ui/head-signin-reference.json`
- [ ] `rust/parity/ui/metadata-event-evidence.json`
- [ ] `rust/parity/ui/password-diff.json`
- [ ] `rust/parity/ui/password-nudge.json`
- [asset] `rust/parity/ui/password-nudge.png`
- [ ] `rust/parity/ui/password-reference.json`
- [asset] `rust/parity/ui/password-reference.png`
- [ ] `rust/parity/ui/record-filter-evidence.json`
- [ ] `rust/parity/ui/signin-diff.json`
- [ ] `rust/parity/ui/signin-nudge.json`
- [asset] `rust/parity/ui/signin-nudge.png`
- [ ] `rust/parity/ui/signin-reference.json`
- [asset] `rust/parity/ui/signin-reference.png`
- [ ] `rust/parity/ui/toast-diff.json`
- [ ] `rust/parity/ui/toast-nudge.json`
- [asset] `rust/parity/ui/toast-nudge.png`
- [ ] `rust/parity/ui/toast-reference.json`
- [asset] `rust/parity/ui/toast-reference.png`
- [ ] `rust/parity/ui/view-filter-evidence.json`
- [ ] `rust/parity/ui/view-permission-gate-evidence.json`
- [ ] `rust/parity/ui/view-sort-evidence.json`
- [ ] `rust/parity/ui/welcome-common-diff.json`
- [ ] `rust/parity/ui/welcome-common-nudge.json`
- [asset] `rust/parity/ui/welcome-common-nudge.png`
- [ ] `rust/parity/ui/welcome-common-reference.json`
- [asset] `rust/parity/ui/welcome-common-reference.png`
- [ ] `rust/parity/ui/welcome-diff.json`
- [ ] `rust/parity/ui/welcome-nudge.json`
- [asset] `rust/parity/ui/welcome-nudge.png`
- [ ] `rust/parity/ui/welcome-reference.json`
- [asset] `rust/parity/ui/welcome-reference.png`

## Repository root

- [ ] `.dockerignore`
- [ ] `.gitignore`
- [ ] `LICENSE`
- [~] `README.md`
- [ ] `THIRD_PARTY_NOTICES.md`

## Rust project docs and manifests

- [ ] `rust/.env.example`
- [~] `rust/BACKEND_PARITY.md`
- [~] `rust/Cargo.lock`
- [~] `rust/Cargo.toml`
- [~] `rust/DECISIONS.md`
- [~] `rust/FEATURE-PARITY.md`
- [ ] `rust/GLOSSARY.md`
- [ ] `rust/HANDOFF-2026-11-28.md`
- [ ] `rust/HANDOFF-2026-11-29.md`
- [ ] `rust/HANDOFF.md`
- [~] `rust/KNOWN_ISSUES.md`
- [~] `rust/MAP.md`
- [~] `rust/PERFORMANCE.md`
- [~] `rust/PORTING_STATUS.md`
- [ ] `rust/PROMPT-NEXT-AGENT.md`
- [ ] `rust/RULES.md`
- [ ] `rust/TEST_RESULTS.md`
- [~] `rust/UI_PARITY.md`

## Schema and parity baselines

- [ ] `rust/baseline/core-2.61.0.sql`
- [ ] `rust/baseline/field-metadata-2.61.0.json`
- [ ] `rust/baseline/field-metadata-option-2.61.0.json`
- [ ] `rust/baseline/index-field-metadata-2.61.0.json`
- [ ] `rust/baseline/index-metadata-2.61.0.json`
- [ ] `rust/baseline/object-metadata-2.61.0.json`
- [ ] `rust/baseline/public-2.61.0.sql`
- [ ] `rust/baseline/search-field-metadata-2.61.0.json`
- [ ] `rust/baseline/standard-application-content-2.61.0.json`
- [ ] `rust/baseline/workspace-schema-2.61.0.sql`

## Server source / api_rate_limit

- [ ] `rust/crates/server/src/api_rate_limit/error.rs`
- [~] `rust/crates/server/src/api_rate_limit/middleware.rs`
- [~] `rust/crates/server/src/api_rate_limit/mod.rs`

## Server source / auth

- [ ] `rust/crates/server/src/auth/account_tokens.rs`
- [~] `rust/crates/server/src/auth/api_keys.rs`
- [~] `rust/crates/server/src/auth/crypto.rs`
- [ ] `rust/crates/server/src/auth/csrf.rs`
- [ ] `rust/crates/server/src/auth/error.rs`
- [ ] `rust/crates/server/src/auth/jwt_service.rs`
- [~] `rust/crates/server/src/auth/middleware.rs`
- [ ] `rust/crates/server/src/auth/mod.rs`
- [ ] `rust/crates/server/src/auth/onboarding.rs`
- [ ] `rust/crates/server/src/auth/routes.rs`
- [~] `rust/crates/server/src/auth/service.rs`
- [~] `rust/crates/server/src/auth/session.rs`
- [ ] `rust/crates/server/src/auth/signing_keys.rs`
- [ ] `rust/crates/server/src/auth/sso.rs`
- [ ] `rust/crates/server/src/auth/sso/config.rs`
- [ ] `rust/crates/server/src/auth/sso/flow.rs`
- [ ] `rust/crates/server/src/auth/sso/google.rs`
- [ ] `rust/crates/server/src/auth/sso/microsoft.rs`
- [ ] `rust/crates/server/src/auth/sso/oidc.rs`
- [ ] `rust/crates/server/src/auth/sso/saml.rs`
- [ ] `rust/crates/server/src/auth/sso/state_store.rs`
- [ ] `rust/crates/server/src/auth/tokens.rs`
- [ ] `rust/crates/server/src/auth/two_factor.rs`
- [ ] `rust/crates/server/src/auth/workspace_lifecycle.rs`
- [ ] `rust/crates/server/src/auth/workspace_membership.rs`

## Server source / db

- [ ] `rust/crates/server/src/db/migrate.rs`
- [ ] `rust/crates/server/src/db/mod.rs`

## Server source / email

- [ ] `rust/crates/server/src/email/config.rs`
- [ ] `rust/crates/server/src/email/mod.rs`
- [~] `rust/crates/server/src/email/queue.rs`
- [ ] `rust/crates/server/src/email/sender.rs`
- [ ] `rust/crates/server/src/email/service.rs`
- [ ] `rust/crates/server/src/email/smtp.rs`
- [ ] `rust/crates/server/src/email/templates.rs`
- [~] `rust/crates/server/src/email/worker.rs`

## Server source / events

- [ ] `rust/crates/server/src/events/acl.rs`
- [ ] `rust/crates/server/src/events/clock.rs`
- [ ] `rust/crates/server/src/events/constants.rs`
- [ ] `rust/crates/server/src/events/gate.rs`
- [ ] `rust/crates/server/src/events/payload.rs`
- [ ] `rust/crates/server/src/events/record.rs`
- [~] `rust/crates/server/src/events/registry.rs`

## Server source / events.rs

- [ ] `rust/crates/server/src/events.rs`

## Server source / file

- [ ] `rust/crates/server/src/file/drivers/local.rs`
- [ ] `rust/crates/server/src/file/drivers/mod.rs`
- [ ] `rust/crates/server/src/file/drivers/s3.rs`
- [ ] `rust/crates/server/src/file/folder.rs`
- [ ] `rust/crates/server/src/file/mime.rs`
- [ ] `rust/crates/server/src/file/mod.rs`
- [ ] `rust/crates/server/src/file/sanitizer.rs`
- [ ] `rust/crates/server/src/file/storage.rs`
- [ ] `rust/crates/server/src/file/upload.rs`
- [ ] `rust/crates/server/src/file/validation.rs`

## Server source / main.rs

- [~] `rust/crates/server/src/main.rs`

## Server source / metadata

- [ ] `rust/crates/server/src/metadata/actions.rs`
- [ ] `rust/crates/server/src/metadata/aggregate.rs`
- [ ] `rust/crates/server/src/metadata/api.rs`
- [ ] `rust/crates/server/src/metadata/api/errors.rs`
- [ ] `rust/crates/server/src/metadata/api/events.rs`
- [ ] `rust/crates/server/src/metadata/api/graphql.rs`
- [ ] `rust/crates/server/src/metadata/api/handlers.rs`
- [ ] `rust/crates/server/src/metadata/api/input.rs`
- [~] `rust/crates/server/src/metadata/api/service.rs`
- [ ] `rust/crates/server/src/metadata/api/validation_rules.rs`
- [ ] `rust/crates/server/src/metadata/api/views.rs`
- [ ] `rust/crates/server/src/metadata/builders.rs`
- [ ] `rust/crates/server/src/metadata/builders/field.rs`
- [ ] `rust/crates/server/src/metadata/builders/field_option.rs`
- [ ] `rust/crates/server/src/metadata/builders/index.rs`
- [ ] `rust/crates/server/src/metadata/builders/matrix.rs`
- [ ] `rust/crates/server/src/metadata/builders/object.rs`
- [ ] `rust/crates/server/src/metadata/builders/report.rs`
- [ ] `rust/crates/server/src/metadata/builders/search_field.rs`
- [~] `rust/crates/server/src/metadata/cache.rs`
- [ ] `rust/crates/server/src/metadata/error.rs`
- [ ] `rust/crates/server/src/metadata/flat.rs`
- [ ] `rust/crates/server/src/metadata/flat/enums.rs`
- [ ] `rust/crates/server/src/metadata/flat/field.rs`
- [ ] `rust/crates/server/src/metadata/flat/index.rs`
- [ ] `rust/crates/server/src/metadata/flat/maps.rs`
- [ ] `rust/crates/server/src/metadata/flat/object.rs`
- [ ] `rust/crates/server/src/metadata/flat/option.rs`
- [~] `rust/crates/server/src/metadata/flat/rows.rs`
- [ ] `rust/crates/server/src/metadata/flat/search_field.rs`
- [ ] `rust/crates/server/src/metadata/flat/timestamp.rs`
- [ ] `rust/crates/server/src/metadata/flat/validation_rule.rs`
- [ ] `rust/crates/server/src/metadata/ids.rs`
- [ ] `rust/crates/server/src/metadata/mod.rs`
- [ ] `rust/crates/server/src/metadata/names.rs`
- [ ] `rust/crates/server/src/metadata/order.rs`
- [ ] `rust/crates/server/src/metadata/validate.rs`

## Server source / permissions

- [ ] `rust/crates/server/src/permissions/access_group.rs`
- [ ] `rust/crates/server/src/permissions/context.rs`
- [ ] `rust/crates/server/src/permissions/error.rs`
- [ ] `rust/crates/server/src/permissions/kernel.rs`
- [ ] `rust/crates/server/src/permissions/loader.rs`
- [ ] `rust/crates/server/src/permissions/mod.rs`
- [ ] `rust/crates/server/src/permissions/model.rs`
- [ ] `rust/crates/server/src/permissions/restrict.rs`
- [ ] `rust/crates/server/src/permissions/settings.rs`
- [ ] `rust/crates/server/src/permissions/validate.rs`

## Server source / query

- [ ] `rust/crates/server/src/query/compile.rs`
- [ ] `rust/crates/server/src/query/cursor/mod.rs`
- [~] `rust/crates/server/src/query/entry/graphql.rs`
- [ ] `rust/crates/server/src/query/entry/mod.rs`
- [ ] `rust/crates/server/src/query/entry/record_events.rs`
- [~] `rust/crates/server/src/query/entry/rest.rs`
- [ ] `rust/crates/server/src/query/entry/rest_parser.rs`
- [~] `rust/crates/server/src/query/entry/schema.rs`
- [ ] `rust/crates/server/src/query/filter/arg_processor.rs`
- [ ] `rust/crates/server/src/query/filter/mod.rs`
- [ ] `rust/crates/server/src/query/filter/model.rs`
- [ ] `rust/crates/server/src/query/filter/null_equiv.rs`
- [ ] `rust/crates/server/src/query/filter/snapshot.rs`
- [ ] `rust/crates/server/src/query/filter/sql.rs`
- [ ] `rust/crates/server/src/query/mod.rs`
- [ ] `rust/crates/server/src/query/order/mod.rs`
- [ ] `rust/crates/server/src/query/record_export.rs`
- [ ] `rust/crates/server/src/query/repository/mod.rs`
- [ ] `rust/crates/server/src/query/repository/sql.rs`
- [ ] `rust/crates/server/src/query/repository/table_shape.rs`
- [ ] `rust/crates/server/src/query/runner/actors.rs`
- [ ] `rust/crates/server/src/query/runner/aggregate.rs`
- [ ] `rust/crates/server/src/query/runner/base.rs`
- [ ] `rust/crates/server/src/query/runner/create.rs`
- [ ] `rust/crates/server/src/query/runner/duplicates.rs`
- [ ] `rust/crates/server/src/query/runner/files_field_sync.rs`
- [~] `rust/crates/server/src/query/runner/find_many.rs`
- [ ] `rust/crates/server/src/query/runner/find_one.rs`
- [ ] `rust/crates/server/src/query/runner/group_by.rs`
- [ ] `rust/crates/server/src/query/runner/merge.rs`
- [ ] `rust/crates/server/src/query/runner/mod.rs`
- [ ] `rust/crates/server/src/query/runner/mutation.rs`
- [ ] `rust/crates/server/src/query/runner/nested.rs`
- [ ] `rust/crates/server/src/query/runner/permissions.rs`
- [ ] `rust/crates/server/src/query/runner/position.rs`
- [ ] `rust/crates/server/src/query/runner/relation_nested.rs`
- [ ] `rust/crates/server/src/query/runner/rls.rs`
- [ ] `rust/crates/server/src/query/runner/rls/relative_date.rs`
- [ ] `rust/crates/server/src/query/runner/search.rs`
- [ ] `rust/crates/server/src/query/runner/search_object_labels.json`
- [ ] `rust/crates/server/src/query/runner/snapshots.rs`
- [ ] `rust/crates/server/src/query/runner/test_support.rs`
- [ ] `rust/crates/server/src/query/visibility.rs`

## Server source / routes

- [~] `rust/crates/server/src/routes/health.rs`
- [~] `rust/crates/server/src/routes/mod.rs`

## Server source / secure_http

- [ ] `rust/crates/server/src/secure_http/client.rs`
- [ ] `rust/crates/server/src/secure_http/error.rs`
- [ ] `rust/crates/server/src/secure_http/ip_range.rs`
- [ ] `rust/crates/server/src/secure_http/mod.rs`
- [ ] `rust/crates/server/src/secure_http/policy.rs`
- [ ] `rust/crates/server/src/secure_http/resolver.rs`

## Server source / standard_application

- [ ] `rust/crates/server/src/standard_application/definitions.rs`

## Server source / standard_application.rs

- [ ] `rust/crates/server/src/standard_application.rs`

## Server source / standard_objects

- [ ] `rust/crates/server/src/standard_objects/definitions.rs`
- [ ] `rust/crates/server/src/standard_objects/permissions.rs`

## Server source / standard_objects.rs

- [ ] `rust/crates/server/src/standard_objects.rs`

## Server source / state.rs

- [~] `rust/crates/server/src/state.rs`

## Server source / test_support.rs

- [ ] `rust/crates/server/src/test_support.rs`

## Server source / throttler

- [ ] `rust/crates/server/src/throttler/mod.rs`

## Server source / validation

- [ ] `rust/crates/server/src/validation/composites.rs`
- [ ] `rust/crates/server/src/validation/date.rs`
- [ ] `rust/crates/server/src/validation/error.rs`
- [ ] `rust/crates/server/src/validation/inspect.rs`
- [ ] `rust/crates/server/src/validation/mod.rs`
- [ ] `rust/crates/server/src/validation/net.rs`
- [ ] `rust/crates/server/src/validation/record.rs`
- [ ] `rust/crates/server/src/validation/rules.rs`
- [ ] `rust/crates/server/src/validation/scalars.rs`
- [ ] `rust/crates/server/src/validation/values.rs`

## Server source / webhook

- [ ] `rust/crates/server/src/webhook/dispatch.rs`
- [ ] `rust/crates/server/src/webhook/matching.rs`
- [ ] `rust/crates/server/src/webhook/mod.rs`
- [ ] `rust/crates/server/src/webhook/payload.rs`
- [ ] `rust/crates/server/src/webhook/queue.rs`
- [ ] `rust/crates/server/src/webhook/rate_limit.rs`
- [ ] `rust/crates/server/src/webhook/sender.rs`
- [ ] `rust/crates/server/src/webhook/service.rs`
- [ ] `rust/crates/server/src/webhook/signature.rs`

## Server source / workflow

- [ ] `rust/crates/server/src/workflow/condition.rs`
- [ ] `rust/crates/server/src/workflow/condition_service.rs`
- [ ] `rust/crates/server/src/workflow/dispatcher.rs`
- [ ] `rust/crates/server/src/workflow/expression/evaluator.rs`
- [ ] `rust/crates/server/src/workflow/expression/fields.rs`
- [ ] `rust/crates/server/src/workflow/expression/functions.rs`
- [ ] `rust/crates/server/src/workflow/expression/mod.rs`
- [ ] `rust/crates/server/src/workflow/expression/parser.rs`
- [ ] `rust/crates/server/src/workflow/expression/tokenizer.rs`
- [ ] `rust/crates/server/src/workflow/expression/value.rs`
- [ ] `rust/crates/server/src/workflow/filter.rs`
- [ ] `rust/crates/server/src/workflow/mod.rs`
- [ ] `rust/crates/server/src/workflow/queue.rs`
- [ ] `rust/crates/server/src/workflow/repository.rs`
- [ ] `rust/crates/server/src/workflow/test_support.rs`
- [ ] `rust/crates/server/src/workflow/trigger.rs`

## Server source / workspace_migrations

- [ ] `rust/crates/server/src/workspace_migrations/column_defs.rs`
- [ ] `rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs`
- [ ] `rust/crates/server/src/workspace_migrations/ddl/column.rs`
- [ ] `rust/crates/server/src/workspace_migrations/ddl/enum_types.rs`
- [ ] `rust/crates/server/src/workspace_migrations/ddl/error.rs`
- [ ] `rust/crates/server/src/workspace_migrations/ddl/escape.rs`
- [ ] `rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs`
- [ ] `rust/crates/server/src/workspace_migrations/ddl/index.rs`
- [ ] `rust/crates/server/src/workspace_migrations/ddl/mod.rs`
- [ ] `rust/crates/server/src/workspace_migrations/ddl/table.rs`
- [ ] `rust/crates/server/src/workspace_migrations/deferred.rs`
- [ ] `rust/crates/server/src/workspace_migrations/mod.rs`
- [ ] `rust/crates/server/src/workspace_migrations/runner.rs`
- [ ] `rust/crates/server/src/workspace_migrations/tsvector.rs`
- [~] `rust/crates/server/src/workspace_migrations/worker.rs`

## Tools / access-group-parity.py

- [ ] `rust/tools/access-group-parity.py`

## Tools / auth-e2e.sh

- [ ] `rust/tools/auth-e2e.sh`

## Tools / build-frontend.sh

- [ ] `rust/tools/build-frontend.sh`

## Tools / capture-nudge-view-plane.mjs

- [ ] `rust/tools/capture-nudge-view-plane.mjs`

## Tools / capture-reference-wire.mjs

- [ ] `rust/tools/capture-reference-wire.mjs`

## Tools / capture-standard-application-content.py

- [ ] `rust/tools/capture-standard-application-content.py`

## Tools / capture-view-mutation-shapes.mjs

- [ ] `rust/tools/capture-view-mutation-shapes.mjs`

## Tools / check-icon-catalog.sh

- [ ] `rust/tools/check-icon-catalog.sh`

## Tools / dump-normalize.py

- [ ] `rust/tools/dump-normalize.py`

## Tools / e2e

- [ ] `rust/tools/e2e/account-tokens.inc.sh`
- [ ] `rust/tools/e2e/graphql.inc.sh`
- [ ] `rust/tools/e2e/impersonation-success.inc.sh`
- [ ] `rust/tools/e2e/metadata-api.inc.sh`
- [ ] `rust/tools/e2e/rest.inc.sh`
- [ ] `rust/tools/e2e/sso.inc.sh`
- [ ] `rust/tools/e2e/two-factor.inc.sh`
- [ ] `rust/tools/e2e/workspace-lifecycle.inc.sh`

## Tools / e2e-capture

- [ ] `rust/tools/e2e-capture/CAPTURES.md`
- [ ] `rust/tools/e2e-capture/README.md`
- [ ] `rust/tools/e2e-capture/bad-cursor.node.json`
- [ ] `rust/tools/e2e-capture/company-filter.node.json`
- [ ] `rust/tools/e2e-capture/error-bad-filter.node.json`
- [ ] `rust/tools/e2e-capture/filter-operators.node.json`
- [ ] `rust/tools/e2e-capture/findMany-first2.node.json`
- [ ] `rust/tools/e2e-capture/findOne.node.json`
- [ ] `rust/tools/e2e-capture/merge-many.node.json`
- [ ] `rust/tools/e2e-capture/mutation-roundtrip.node.json`
- [ ] `rust/tools/e2e-capture/order-nulls-first.node.json`
- [ ] `rust/tools/e2e-capture/orderBy-pagination.node.json`
- [ ] `rust/tools/e2e-capture/rest-detail.node.json`
- [ ] `rust/tools/e2e-capture/rest-findMany.node.json`
- [ ] `rust/tools/e2e-capture/reverse-relation.node.json`

## Tools / email-flow-e2e.py

- [ ] `rust/tools/email-flow-e2e.py`

## Tools / email-template-parity.cjs

- [ ] `rust/tools/email-template-parity.cjs`

## Tools / extract-core-baseline.sh

- [ ] `rust/tools/extract-core-baseline.sh`

## Tools / fixups

- [ ] `rust/tools/fixups/command-menu-item-engine-key-coherence.check.sql`

## Tools / generate-jwt-test-vectors.mjs

- [ ] `rust/tools/generate-jwt-test-vectors.mjs`

## Tools / generate-nudge-icons.py

- [ ] `rust/tools/generate-nudge-icons.py`

## Tools / generate-standard-application-content.py

- [ ] `rust/tools/generate-standard-application-content.py`

## Tools / generate-standard-objects.py

- [ ] `rust/tools/generate-standard-objects.py`

## Tools / generate-totp-test-vectors.mjs

- [ ] `rust/tools/generate-totp-test-vectors.mjs`

## Tools / metadata-parity.sh

- [ ] `rust/tools/metadata-parity.sh`

## Tools / parity-bench.py

- [ ] `rust/tools/parity-bench.py`

## Tools / parity-compare.py

- [ ] `rust/tools/parity-compare.py`

## Tools / parity-rest-errors.py

- [ ] `rust/tools/parity-rest-errors.py`

## Tools / permissions-parity.py

- [ ] `rust/tools/permissions-parity.py`

## Tools / prove-attnum-parity.sh

- [ ] `rust/tools/prove-attnum-parity.sh`

## Tools / record-parity.py

- [ ] `rust/tools/record-parity.py`

## Tools / record-validation-live.py

- [ ] `rust/tools/record-validation-live.py`

## Tools / relation-shape-probe.py

- [ ] `rust/tools/relation-shape-probe.py`

## Tools / run-same-db-server.py

- [ ] `rust/tools/run-same-db-server.py`

## Tools / seed-reference.py

- [ ] `rust/tools/seed-reference.py`

## Tools / smtp-sink.py

- [ ] `rust/tools/smtp-sink.py`

## Tools / test-animation-browser.mjs

- [ ] `rust/tools/test-animation-browser.mjs`

## Tools / test-workspace.sh

- [ ] `rust/tools/test-workspace.sh`

## Tools / totp-test-vectors.json

- [ ] `rust/tools/totp-test-vectors.json`

## Tools / ts_value_loader.py

- [ ] `rust/tools/ts_value_loader.py`

## Tools / ui-parity-cdp.mjs

- [ ] `rust/tools/ui-parity-cdp.mjs`

## Tools / ui-parity-harness.mjs

- [ ] `rust/tools/ui-parity-harness.mjs`

## Tools / ui-parity-harness.test.mjs

- [ ] `rust/tools/ui-parity-harness.test.mjs`

## Tools / ui-parity-scenarios.mjs

- [ ] `rust/tools/ui-parity-scenarios.mjs`

## Tools / ui-parity-titles.mjs

- [ ] `rust/tools/ui-parity-titles.mjs`

## Tools / verify-core-schema.sh

- [ ] `rust/tools/verify-core-schema.sh`

## Tools / verify-create-view-flow.mjs

- [ ] `rust/tools/verify-create-view-flow.mjs`

## Tools / verify-kanban-pagination.mjs

- [ ] `rust/tools/verify-kanban-pagination.mjs`

## Tools / verify-standard-application-source-parity.py

- [ ] `rust/tools/verify-standard-application-source-parity.py`

## Tools / verify-standard-objects-attnum.py

- [ ] `rust/tools/verify-standard-objects-attnum.py`
