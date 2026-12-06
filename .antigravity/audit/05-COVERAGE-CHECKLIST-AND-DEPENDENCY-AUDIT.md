# Full Audit Coverage Checklist & Dependency / Cargo.lock Audit

---

## 1. Complete Workspace Audit Coverage Checklist

*Mọi tệp trong cây `rust/crates/` được đối chiếu đầy đủ từ danh sách thực tế của repository tại commit `HEAD = 2e93f4a9`.*

### A. Crate `nudge-core` (`rust/crates/core/`)
| Đường dẫn | Trạng thái | Ghi chú phạm vi |
| --- | --- | --- |
| `rust/crates/core/Cargo.toml` | `AUDITED` | Đã đọc toàn bộ |
| `rust/crates/core/src/lib.rs` | `AUDITED` | Đã đọc 100% (`6` dòng) |
| `rust/crates/core/src/error.rs` | `AUDITED` | Đã đọc 100% (`22` dòng) |
| `rust/crates/core/src/ids.rs` | `AUDITED` | Đã đọc 100% (`53` dòng; `uuid_to_base36` alloc nhẹ ở P4) |
| `rust/crates/core/src/config.rs` | `AUDITED` | Đã đọc cấu hình chính (`PG_POOL_MAX_CONNECTIONS=10`, timeouts) |

### B. Crate `nudge-server` (`rust/crates/server/`)
| Nhóm / Module | Đường dẫn | Trạng thái | Ghi chú phạm vi |
| --- | --- | --- | --- |
| **Root & Infra** | `Cargo.toml`, `src/main.rs`, `src/state.rs`, `src/test_support.rs` | `AUDITED` | Đã đọc `Cargo.toml`, `main.rs`, `state.rs`, `test_support.rs` |
| **Routes & DB** | `src/routes/{mod.rs, health.rs}`, `src/db/{mod.rs, migrate.rs}` | `AUDITED` | Đã đọc các handler routing, compression, health, migrator |
| **Migrations SQL** | `migrations/core/20260101000000_core_bootstrap.sql`, `20260101000100_core_baseline.sql` (`2,837` dòng), `20260101000200_core_user_preferences.sql`, `20260101000300_core_user_preference_columns.sql` | `AUDITED` | Đã đọc schema, FK constraints, indexes trên toàn bộ baseline & incremental migrations |
| **Rate Limit & Throttler** | `src/api_rate_limit/{mod.rs, error.rs, middleware.rs}`, `src/throttler/mod.rs` | `AUDITED` | Đã audit Lua script `TRY_CONSUME_TOKEN_BUCKETS_SCRIPT` và middleware gọi Redis |
| **Auth** | `src/auth/{mod.rs, account_tokens.rs, api_keys.rs, crypto.rs, csrf.rs, error.rs, jwt_service.rs, middleware.rs, onboarding.rs, routes.rs, service.rs, session.rs, signing_keys.rs, sso.rs, sso/{config,flow,google,microsoft,oidc,saml,state_store}.rs, tokens.rs, two_factor.rs, workspace_lifecycle.rs, workspace_membership.rs}` | `AUDITED` | Audit 100% production code bởi team/subagent + đọc kiểm chứng các điểm nóng (`signing_keys`, `jwt_service`, `api_keys`, `middleware`, `session`, `crypto`, `service`, `tokens`, `two_factor`) |
| **Permissions** | `src/permissions/{mod.rs, access_group.rs, context.rs, error.rs, kernel.rs, loader.rs, model.rs, restrict.rs, settings.rs, validate.rs}` | `AUDITED` | Đã đọc đầy đủ flow `loader.rs`, `settings.rs`, `kernel.rs`, `restrict.rs`, `access_group.rs`, `validate.rs`, `context.rs` |
| **Metadata Core & Flat & Builders** | `src/metadata/{mod.rs, actions.rs, aggregate.rs, cache.rs, error.rs, flat.rs, flat/* (10 files), builders.rs, builders/* (7 files), ids.rs, names.rs, order.rs, validate.rs}` | `AUDITED` | Đã audit 100% production logic (`cache.rs`, `flat/*`, `builders/*`, `aggregate.rs`, `names.rs`, `validate.rs`, v.v.) |
| **Metadata API** | `src/metadata/api.rs`, `src/metadata/api/{chart_data.rs, collections.rs, errors.rs, events.rs, graphql.rs, handlers.rs, input.rs, menus.rs, page_layout_position.rs, page_layouts.rs, roles.rs, service.rs, validation_rules.rs, views.rs, workspace.rs}` | `AUDITED` | Đã audit toàn bộ production code qua đọc trực tiếp + subagent |
| **Metadata API Selection Tables** | `src/metadata/api/selection.rs` (`12,141` dòng) | `PARTIALLY AUDITED` | Đã đọc phần đầu (`1-100`) và toàn bộ engine/validators (`11052-12141`); bảng dữ liệu tĩnh `34-11051` (`4,063` tuples) được phân tích cấu trúc & độ phức tạp tìm kiếm O(N) mà không đọc từng dòng hằng số |
| **Metadata Test Support** | `src/metadata/api/test_support.rs` | `EXCLUDED — WITH REASON` | Được gate bởi `#[cfg(test)]` tại `metadata/api.rs:16-17`, không biên dịch vào production binary |
| **Standard Objects & Application** | `src/standard_application.rs`, `src/standard_objects.rs`, `src/standard_objects/permissions.rs` | `AUDITED` | Đã đọc toàn bộ logic loader & mapping |
| **Standard Definitions Tables** | `src/standard_application/definitions.rs`, `src/standard_objects/definitions.rs` | `PARTIALLY AUDITED` | Các file định nghĩa tĩnh đồ sộ (hàng chục nghìn dòng data schema chuẩn); đã đọc header & rà soát cấu trúc để xác định allocation/lookup |
| **Query Engine** | `src/query/{mod.rs, compile.rs, visibility.rs, cursor/mod.rs, order/mod.rs, record_export.rs, entry/{mod,graphql,record_events,rest,rest_parser,schema,workspace_cache}.rs, filter/{mod,arg_processor,model,null_equiv,snapshot,sql}.rs, repository/{mod,sql,table_shape}.rs, runner/{mod,actors,aggregate,base,create,duplicates,files_field_sync,find_many,find_one,group_by,merge,mutation,nested,order_arg,permissions,position,relation_nested,rls,rls/relative_date,search,snapshots}.rs}` | `AUDITED` | Đã audit toàn bộ module đọc/ghi SQL, compiler, export, cache entry |
| **Query Assets / Test Support** | `src/query/runner/search_object_labels.json`, `src/query/runner/test_support.rs` | `EXCLUDED — WITH REASON` | Data label JSON / helper test nội bộ |
| **Workspace Migrations** | `src/workspace_migrations/{mod.rs, worker.rs, runner.rs, deferred.rs, column_defs.rs, column_defs/composite_types.rs, tsvector.rs, ddl/{mod,column,enum_types,error,escape,foreign_key,index,table}.rs}` | `AUDITED` | Đã audit luồng worker, runner, deferred DDL và DDL builders |
| **Validation, File & Secure HTTP** | `src/validation/{mod,composites,date,error,inspect,net,record,rules,scalars,values}.rs`, `src/file/{mod,folder,mime,sanitizer,storage,upload,validation,drivers/{mod,local,s3}}.rs`, `src/secure_http/{mod,client,error,ip_range,policy,resolver}.rs` | `AUDITED` | Đã audit 100% production paths |
| **Events, Email, Webhook, Workflow** | `src/events.rs`, `src/events/{acl,clock,constants,gate,payload,record,registry}.rs`, `src/email/{mod,config,queue,sender,service,smtp,templates,worker}.rs`, `src/webhook/{mod,dispatch,matching,payload,queue,rate_limit,sender,service,signature}.rs`, `src/workflow/{mod,condition,condition_service,dispatcher,filter,queue,repository,trigger,expression/{mod,evaluator,fields,functions,parser,tokenizer,value}}.rs` | `AUDITED` | Đã audit 100% production code + kiểm chứng trực tiếp các điểm nóng |
| **Workflow Test Support** | `src/workflow/test_support.rs` | `EXCLUDED — WITH REASON` | Test helper module |

### C. Frontend Crates (`front-core`, `front-ui`, `front-app`)
| Crate / Files | Trạng thái | Ghi chú phạm vi |
| --- | --- | --- |
| `rust/crates/front-core/Cargo.toml` + 17 files `src/{lib,access_context,client,client_config,conditional_availability,date_format,favicon,file_upload,metadata_store,optimistic,page_title,projection,query_builder,query_cache,record_fields,search,sse}.rs` | `AUDITED` | Đã audit toàn bộ production code trong `front-core` |
| `rust/crates/front-core/tests/live_reference.rs` | `EXCLUDED — WITH REASON` | Integration test harness (không chạy test theo mục 0) |
| `rust/crates/front-ui/{Cargo.toml, src/lib.rs, src/components.rs, src/gallery.rs, src/icons.rs, src/icons/{color,custom}.rs, src/tokens.rs}` + 27 files `src/components/*.rs` | `AUDITED` | Đã audit toàn bộ UI primitives, overlay lifecycle, Toast, Table, Tabs |
| `rust/crates/front-ui/src/icons/generated.rs` (`34,138` dòng) & `src/tokens/generated.rs` | `PARTIALLY AUDITED` | Đã xác định kích thước (`2.03 MB` / `169 KB`), số lượng (`4,187` SVGs), noise base64 PNG/JPEG, và cơ chế `&ICON_DEFS` chặn DCE |
| `rust/crates/front-ui/{fixtures/*, tools/*.py, theme/generated/*, src/bin/gen-tokens.rs, src/icons/{data.json,tests.rs}, src/tokens/tests.rs}` | `EXCLUDED — WITH REASON` | Asset fixtures gốc, script generator build-time và unit test files |
| `rust/crates/front-app/{Cargo.toml, Trunk.toml, index.html, src/main.rs, src/*.rs (25 production modules)}` | `AUDITED` | Đã audit toàn bộ production components & virtual grid (`record_index.rs`, `records.rs`, `dashboard*.rs`, `command_menu.rs`, `settings.rs`, `layout.rs`, `app.rs`, `view_query.rs`, v.v.) |
| `rust/crates/front-app/src/rendered_dom.rs` | `EXCLUDED — WITH REASON` | Gate bởi `#[cfg(test)]` tại `front-app/src/main.rs:31-32` |
| `rust/crates/front-app/{assets/*, dist/*}` | `AUDITED` (metadata/inventory) / `EXCLUDED` (binary blob decode) | Đã đo kích thước chính xác WASM (`5,206,788` B), JS (`80,537` B), và đọc `dist/index.html` (20 CSS links = `414,875` B) |

### D. Repository Infra, Docs, Parity & Exclusions
- `rust/{Cargo.toml, Cargo.lock, PERFORMANCE.md, KNOWN_ISSUES.md}` & `rust/infra/{Dockerfile, docker-compose.yml, docker-compose.prod.yml}` & `rust/research/{frontend-architecture.md, permissions.md, query-layer.md}` & `rust/parity/performance/*.json`: **`AUDITED`**.
- `rust/{target/, target-server/, .local-storage/, tools/, baseline/}`, `.worktrees/`, `.qoder/`, `.git/`: **`EXCLUDED — WITH REASON`** (build outputs, vendored/historical baselines, Git/IDE internals không phải runtime code Nudge).

---

## 2. Build Config, Workspace Dependencies & `Cargo.lock` Duplicate Audit

### A. Cấu hình Build (`rust/Cargo.toml:62-73`)
- `[profile.release]`: `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
- Package overrides: `[profile.release.package.nudge-server] opt-level = 3`, `[profile.release.package.nudge-core] opt-level = 3`.
- **Đánh giá**: Profile cho `nudge-server` & `nudge-core` (`opt-level = 3` + fat `lto` + `codegen-units = 1` + `panic = "abort"`) **đã đạt cấu hình tối ưu tốc độ chuẩn xác cho server**. Vấn đề nằm ở `front-app` WASM (`Trunk.toml` không chạy `wasm-opt`, kéo khối code/assets khổng lồ dù có `opt-level = "z"`).

### B. Feature Flags & Heavy Dependencies đáng lưu ý
1. **`serde_json = { version = "1", features = ["preserve_order"] }`** (`rust/Cargo.toml:45`): Kéo `indexmap` + `hashbrown` vào toàn workspace (cả server lẫn WASM).
2. **`tokio = { version = "1", features = ["full"] }`** (`rust/Cargo.toml:57`): Bật toàn bộ feature flags thay vì chỉ các feature dùng (`macros`, `rt-multi-thread`, `net`, `time`, `sync`, `signal`, `fs`, `io-util`).
3. **`redis = { version = "0.27", features = ["tokio-comp", "connection-manager"] }`** (`rust/Cargo.toml:43`): Feature `connection-manager` đã bật nhưng **chưa được sử dụng** trong `AppState`!
4. **`icu_collator = { version = "2", default-features = false, features = ["compiled_data"] }`** (`rust/crates/server/Cargo.toml:35`): Tốt cho hiệu năng sort đa ngôn ngữ server, nhưng cần bảo đảm chỉ dùng nơi cần collation (không nhúng vào WASM).
5. **`tower-http = { version = "0.6", features = ["compression-br", "compression-gzip"] }`** (`rust/crates/server/Cargo.toml:55`): Đang nén cả SSE stream vì chưa tách middleware.

### C. Duplicate Dependency Versions trong `rust/Cargo.lock` (Static Scan)
Phát hiện **22 crate bị trùng nhiều phiên bản** trong graph build, làm tăng thời gian compile, kích thước binary/WASM và cache footprint:
- **3 phiên bản**: `getrandom` (×3).
- **2 phiên bản**: `thiserror` & `thiserror-impl` (`gloo-net 0.6.0` kéo `thiserror 1.0.69` trong khi workspace dùng `thiserror 2.0.21`), `hashbrown`, `rand`, `rand_core`, `sha2`, `sha1`, `hmac`, `hkdf`, `digest`, `crypto-common`, `block-buffer`, `cpufeatures`, `socket2`, `base64`, `itertools`, `syn`, `convert_case`, `webpki-roots`, `windows-sys`, `r-efi`.

**Khuyến nghị ở mức `P4`**: Thay hoặc nâng cấp các crate kéo phiên bản cũ (`thiserror 1.x` qua `gloo-net`, nhánh `rand 0.8` vs `0.9`, `sha2` / `getrandom` old) để cắt bớt mã trùng lặp đặc biệt trên mục tiêu `wasm32-unknown-unknown`.
