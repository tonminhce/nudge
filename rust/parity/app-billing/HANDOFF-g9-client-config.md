# Handoff — the `/client-config` billing gate still reads the environment only

Owned by `rust/crates/server/src/routes/discovery/client_config.rs`, which is outside this lane's
issued set (`app_billing/**`, `routes/discovery/mod.rs`, `rust/parity/app-billing/**`, the
`/app/billing (task #204)` section of `rust/FEATURE-PARITY.md`). No edit was made there. This file
carries the analysis and the patch as text.

## The divergence

`client_config.rs:142` resolves the flag from the process environment:

```rust
let is_billing_enabled = env_flag_or("IS_BILLING_ENABLED", false);
```

Upstream resolves the same key through `TwentyConfigService.get`, which layers the database driver
over the environment driver, so a stored `CONFIG_VARIABLE` row governs without any environment
change. `engine/core-modules/client-config/services/client-config.service.ts:67` and `:84`:

```ts
  async getClientConfig(): Promise<ClientConfig> {
    const captchaProvider = this.twentyConfigService.get('CAPTCHA_DRIVER');
...
    const isBillingEnabled = this.twentyConfigService.get('IS_BILLING_ENABLED');
```

and `engine/core-modules/twenty-config/twenty-config.service.ts:57-71`, the layering `get` performs
(quoted in full in `README.md`, G9 row).

The flag has three consumers inside `client_config_document`, so one env-only read moves three
fields of the answer at once:

| Line | Consumer | What the port gets wrong when only the row exists |
|---|---|---|
| `client_config.rs:148` | `billing.isBillingEnabled` | answers `false` where the reference answers `true` |
| `client_config.rs:224` | `onboarding` object vs `Value::Null` | answers `null` instead of the five credit-reward keys |
| `client_config.rs:269` | `canManageFeatureFlags` | answers `false` (in non-Development env with the management flag off) where the reference answers `true` |

This is the same gate `/app/billing/credits` and `/app/billing/charge` check, so the two surfaces can
disagree on one deployment: the routes admit a request while `/client-config` reports billing off.
That cannot happen upstream, where both read the layered value.

The app-billing side is already ported in this lane: `app_billing/mod.rs:104` `billing_enabled`
applies `config_from_db_enabled()` (`:57`), `config_value` (`:79`, the `core."keyValuePair"` read
with the reference's where clause and deliberately no `deletedAt`), the boolean transformer
(`config_bool`, `:61`) and `resolve_config_flag` (`:97`). All four are `pub(crate)` inside
`crate::app_billing`, so a same-crate caller can use them with no visibility change.

## Patch

Two edits, one file. `client_config_document` takes the resolved flag as an argument instead of
reading the environment, which keeps it pure and keeps the existing unit tests in that file
synchronous — they do not call it today (`client_config_document` has exactly two occurrences in the
crate: the definition at `:139` and the call at `:432`), and it avoids giving a sync document
builder a pool. The async handler is the only place that touches the database, and upstream's
equivalent is already `async` (`client-config.service.ts:67`).

```diff
--- a/rust/crates/server/src/routes/discovery/client_config.rs
+++ b/rust/crates/server/src/routes/discovery/client_config.rs
@@
-pub(crate) fn client_config_document(state: &AppState) -> Value {
+pub(crate) fn client_config_document(state: &AppState, is_billing_enabled: bool) -> Value {
     let app_version = env_optional("APP_VERSION").unwrap_or_else(|| APP_VERSION.to_string());
     let server_url = state.config.server_url.trim_end_matches('/');
-    let is_billing_enabled = env_flag_or("IS_BILLING_ENABLED", false);
     let support_driver = env_optional("SUPPORT_DRIVER");
@@
 pub(crate) async fn client_config(State(state): State<AppState>) -> Response {
-    json_response(StatusCode::OK, &client_config_document(&state))
+    let is_billing_enabled = crate::app_billing::billing_enabled(&state).await;
+
+    json_response(
+        StatusCode::OK,
+        &client_config_document(&state, is_billing_enabled),
+    )
 }
```

`env_flag_or` keeps its import: `:134` and `:270` still call it. Nothing in `app_billing/**` changes.

## Pin to add with the patch

The existing evidence for the gate itself lives in this lane as
`app_billing::credits::db_tests::a_config_variable_row_governs_the_billing_gate_without_the_environment`
(one-sided, port-only: a `core."keyValuePair"` row of type `CONFIG_VARIABLE` flips the HTTP answer of
`GET /app/billing/credits` with `IS_BILLING_ENABLED` unset, an undecodable value and a SQL `NULL`
fall back to the environment, a soft-deleted row still governs). The `/client-config` equivalent
should pin the three rows above from the same stored row, in one request:

```rust
#[tokio::test]
async fn a_config_variable_row_governs_the_client_config_billing_fields() {
    let seeded = seeded_workspace(url).await.expect("seeded workspace");
    put_config_variable(&seeded.state, "IS_BILLING_ENABLED", Some(&json!(true))).await;

    let document = client_config_document(&seeded.state, true);
    assert_eq!(document["billing"]["isBillingEnabled"], json!(true));
    assert_eq!(document["onboarding"].is_object(), true);
    assert_eq!(document["canManageFeatureFlags"], json!(true));

    let document = client_config_document(&seeded.state, false);
    assert_eq!(document["billing"]["isBillingEnabled"], json!(false));
    assert_eq!(document["onboarding"], json!(null));
    assert_eq!(document["canManageFeatureFlags"], json!(false));
}
```

with the route-level assertion (the stored row, environment unset, `GET /client-config` answers the
`true` branch) if that file already has a request harness; otherwise the argument-level pin plus the
app-billing route pin above cover both halves.

## Evidence state, stated honestly

No `/client-config` capture was taken here. `/client-config` is reachable unauthenticated on both
sides, so the no-row baseline (environment only, both sides) is two-sided capturable and should be
re-run by whoever lands this patch — that leg is the regression check for the rename. The
stored-row leg cannot be captured on the reference: writing
`core."keyValuePair"` `(type='CONFIG_VARIABLE', key='IS_BILLING_ENABLED')` is a mutation against the
read-only container at `127.0.0.1:3001`, and the reference workspace currently holds 0
`CONFIG_VARIABLE` rows (`ref-db-probe.md`). Until a writable reference exists, the DB-layered half of
`/client-config` remains a port-only measurement.
