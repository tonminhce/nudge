# Code Bloat, "Nhiều Class/Type Quá" (God Files) & Bản Đồ Điểm Cần Tối Ưu Frontend / Backend

Tài liệu này bổ sung hai phần kiểm kê trực tiếp theo yêu cầu:
1. **Kiểm kê toàn codebase xem những file nào chứa quá nhiều `struct`/`enum`/`trait` ("class"), quá nhiều `#[component]`, CSS classes quá lớn, hoặc quá nhiều dòng code (Monolithic God Files)** — tách rõ **Production Code (`ProdLOC`)** với **Inline Tests (`TestLOC` trong `#[cfg(test)]`)**.
2. **Tổng hợp rành mạch mọi vị trí cần tối ưu Performance ở Frontend (WASM/Leptos/CSS) và Backend (Axum/Cache/PG/Redis/Workers)**.

---

## Phần I: Kiểm kê các File "Nhiều Class / Type / Component Quá" & File Khổng Lồ (Monolith)

*(Thống kê tĩnh bằng static scan trên toàn bộ `.rs` trong `rust/crates/*/src/` tại `HEAD = 2e93f4a9`.)*

### 1. Top File Có Nhiều Kiểu Dữ Liệu (`struct` / `enum` / `trait`) Nhất (Backend & Core)
> Trong Rust không có keyword `class`, đơn vị tương đương OOP/TS class là `struct` + `enum` + `trait` + `impl` (và `#[component]` ở Leptos).

| Mức độ | File | Prod Types (`S`/`E`/`T`) | `impl` / `fn` (Prod) | Prod LOC | Test LOC | Tổng LOC | Đánh dấu Refactor & Hướng tách |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **CRITICAL** | [`front-app/src/dashboard.rs`](../../rust/crates/front-app/src/dashboard.rs) | **18** (`14S`, `4E`) + **13 `#[component]`** | `9 impl` / `214 fn` | `4,391` | `2,297` | `6,688` | **`[MUST SPLIT / REFACTOR]`** Trộn domain model, layout engine, data fetch & 13 UI components -> Tách `dashboard/{model,fetch,grid,overlay,widgets,components/*}.rs` |
| **CRITICAL** | [`server/src/metadata/api/service.rs`](../../rust/crates/server/src/metadata/api/service.rs) | **16** (`14S`, `2E`) | `0 impl` / `75 fn` | `4,202` | `7,445` | `11,647` | **`[MUST SPLIT / REFACTOR]`** Trộn DTO types + O(F²) mappers + DB services + 7.4k test -> Tách `service/{dto,object,field,relation,permission}.rs` & chuyển test sang folder riêng |
| **HIGH** | [`front-core/src/metadata_store.rs`](../../rust/crates/front-core/src/metadata_store.rs) | **16** (`12S`, `4E`) | `6 impl` / `21 fn` | `556` | `342` | `898` | **`[MUST REFACTOR]`** Gom 16 kiểu store/entity (dạng `Vec<Value>`) -> Tách `metadata_store/{types,views,layout,reducer}.rs` kèm typed structs |
| **HIGH** | [`server/src/auth/account_tokens.rs`](../../rust/crates/server/src/auth/account_tokens.rs) | **15** (`15S`, `0E`) | `0 impl` / `62 fn` | `1,855` | `354` | `2,209` | **`[SHOULD SPLIT]`** 15 structs + 62 functions cùng file -> Tách `account_tokens/{types,repository,service}.rs` |
| **HIGH** | [`server/src/permissions/model.rs`](../../rust/crates/server/src/permissions/model.rs) | **14** (`11S`, `3E`) | `6 impl` / `16 fn` | `419` | `100` | `519` | **`[KEEP / CLEAN]`** LOC gọn (`419`), tách sub-module chỉ nếu mở rộng |
| **HIGH** | [`front-core/src/sse.rs`](../../rust/crates/front-core/src/sse.rs) | **14** (`11S`, `3E`) | `2 impl` / `7 fn` | `402` | `111` | `513` | **`[SHOULD REFACTOR]`** Đóng gói event protocol ổn nhưng nên chuyển runtime loop sang Web Worker |
| **HIGH** | [`front-app/src/records.rs`](../../rust/crates/front-app/src/records.rs) | **13** (`11S`, `2E`) | `6 impl` / `65 fn` | `1,449` | `712` | `2,161` | **`[MUST REFACTOR]`** Trộn GraphQL loader, metadata cache & record DTOs -> Tách `records/{metadata,queries,types}.rs` |
| **CRITICAL** | [`server/src/metadata/api/handlers.rs`](../../rust/crates/server/src/metadata/api/handlers.rs) | **13** (`10S`, `3E`) | `1 impl` / `118 fn` | `4,629` | `1,501` | `6,130` | **`[MUST SPLIT / REFACTOR]`** 118 handler functions (chứa cả query cross-tenant `roleTarget`) -> Tách theo domain (`members`, `api_keys`, `files`, `workspace`, `metadata`) |
| **HIGH** | [`server/src/auth/two_factor.rs`](../../rust/crates/server/src/auth/two_factor.rs) | **12** (`12S`, `0E`) | `0 impl` / `77 fn` | `1,962` | `325` | `2,287` | **`[SHOULD SPLIT]`** 12 structs & 77 fns (OTP, rate-limit, recovery) -> Tách `two_factor/{totp,rate_limit,handlers}.rs` |
| **MEDIUM** | [`server/src/query/filter/model.rs`](../../rust/crates/server/src/query/filter/model.rs) | **12** (`5S`, `6E`, `1T`) | `8 impl` / `33 fn` | `1,058` | `345` | `1,403` | **`[SHOULD CLEAN]`** Chia `model/{ast,operators,parse}.rs` cho dễ bảo trì |
| **MEDIUM** | [`server/src/metadata/api/graphql.rs`](../../rust/crates/server/src/metadata/api/graphql.rs) | **11** (`10S`, `1E`) | `3 impl` / `33 fn` | `1,069` | `306` | `1,375` | **`[KEEP / CLEAN]`** Vừa tầm cho parser/request AST |
| **CRITICAL** | [`front-app/src/record_index.rs`](../../rust/crates/front-app/src/record_index.rs) | **10** (`9S`, `1E`) + **2 `#[component]`** | `4 impl` / `85 fn` | `4,801` | `1,670` | `6,471` | **`[MUST SPLIT / REFACTOR]`** Monolith `4.8k` prod LOC: trộn state store, virtualizer, SSE sync, DOM measure, cell render -> Tách `record_index/{state,virtualizer,table,row,cell,menu,sse}.rs` |
| **HIGH** | [`server/src/permissions/access_group.rs`](../../rust/crates/server/src/permissions/access_group.rs) | **10** (`6S`, `4E`) | `9 impl` / `55 fn` | `1,963` | `1,603` | `3,566` | **`[SHOULD SPLIT]`** `1.96k` prod LOC + `1.6k` tests -> Tách submodules + dời unit tests |
| **MEDIUM** | [`server/src/metadata/actions.rs`](../../rust/crates/server/src/metadata/actions.rs) | **10** (`6S`, `4E`) | `14 impl` / `40 fn` | `982` | `222` | `1,204` | **`[KEEP / CLEAN]`** Mức trung bình hợp lý |

### 2. Top File Có Quá Nhiều Leptos UI Components (`#[component]`)
> Quá nhiều UI component trong 1 file khiến ranh giới reactive signal dễ bị đan chéo, truyền nhầm nguyên store/object thay vì props tối thiểu, và kéo dài thời gian compile WASM.

| File | Số `#[component]` | Tổng hàm (`Prod fn`) | Prod LOC | Total LOC | Đánh dấu Refactor |
| --- | --- | --- | --- | --- | --- |
| [`front-ui/src/icons/generated.rs`](../../rust/crates/front-ui/src/icons/generated.rs) | **57** (`+ 4,187 SVGs`) | `57` | `34,138` | `34,138` | **`[MUST REFACTOR]`** Đổi sang SVG sprite / tree-shaken icon subset để giảm `5.0 MiB` WASM |
| [`front-ui/src/icons/custom.rs`](../../rust/crates/front-ui/src/icons/custom.rs) | **47** | `51` | `1,113` | `1,113` | **`[MUST REFACTOR]`** Tương tự `generated.rs`: gộp sprite/external asset hoặc prune unused |
| [`front-app/src/settings.rs`](../../rust/crates/front-app/src/settings.rs) | **42** | `131` | `3,505` | `4,366` | **`[MUST SPLIT / REFACTOR]`** 42 màn hình/khối Settings dồn 1 file (`3.5k` prod LOC) -> Tách `settings/{profile,workspace,data_model,roles,members,developers,security}.rs` |
| [`front-app/src/dashboard.rs`](../../rust/crates/front-app/src/dashboard.rs) | **13** | `214` | `4,391` | `6,688` | **`[MUST SPLIT / REFACTOR]`** Vừa đứng đầu số struct/enum (18) vừa có 13 components |
| [`front-app/src/record_field_editor.rs`](../../rust/crates/front-app/src/record_field_editor.rs) | **7** | `21` | `441` | `521` | **`[CLEANUP]`** Tạm ổn vì tổng LOC chỉ `441` dòng |
| [`front-app/src/side_panel.rs`](../../rust/crates/front-app/src/side_panel.rs) | **5** | `24` | `1,052` | `1,461` | **`[SHOULD SPLIT]`** Cân nhắc tách các panel tab riêng |

### 3. Top "Monolithic God Files" Theo Dung Lượng Code (`ProdLOC > 1,800` dòng)
Ngoài các file nhiều types ở trên, các file **ít types nhưng nhồi tới hàng ngàn dòng hàm thủ tục** (khó tối ưu & hay ẩn chứa N+1 / duplicate logic):
- **Generated / Static Data Mega-files**:
  - `server/src/standard_application/definitions.rs`: **`43,425` dòng** (`6` types)
  - `front-ui/src/icons/generated.rs`: **`34,138` dòng** (`57` components)
  - `server/src/standard_objects/definitions.rs`: **`18,934` dòng** (`6` types)
  - `server/src/metadata/api/selection.rs`: **`14,537` dòng** (`12,522` prod LOC — `4,063` static GraphQL tuples scan O(N)!) -> **`[MUST REFACTOR]`**
  - `front-ui/src/tokens/generated.rs`: **`2,052` dòng** (kèm PNG `13,028` B & JPEG `34,894` B base64) -> **`[MUST REFACTOR]`**
- **Logic Mega-files cần chia nhỏ**:
  - `server/src/query/entry/graphql.rs`: **`5,215` prod LOC** (`9,612` total — `103` functions; nhồi parser, resolver, mutation entry, presign file N+1) -> **`[MUST SPLIT / REFACTOR]`**
  - `server/src/workspace_migrations/runner.rs`: **`3,006` prod LOC** (`3,695` total — `85` functions) -> **`[MUST SPLIT / REFACTOR]`**
  - `server/src/metadata/api/views.rs`: **`2,519` prod LOC** (`2,572` total — `73` functions) -> **`[SHOULD SPLIT]`**
  - `server/src/permissions/access_group.rs`: **`1,963` prod LOC** (`3,566` total)
  - `server/src/query/entry/rest.rs`: **`1,846` prod LOC** (`2,623` total)
  - `server/src/auth/workspace_lifecycle.rs`: **`1,582` prod LOC** (`1,896` total)
  - `server/src/file/upload.rs`: **`1,829` prod LOC** (`2,653` total)
  - `server/src/query/runner/rls.rs`: **`1,827` prod LOC** (`2,794` total)
  - `front-app/src/record_views.rs`: **`1,752` prod LOC** (`2,835` total)
  - `server/src/query/runner/group_by.rs`: **`1,699` prod LOC** (`2,170` total)

> **Lưu ý chung về Test Inline**: Có **10+ file nhồi 1,000–7,445 dòng `#[cfg(test)]`** trực tiếp cuối file (`service.rs` 7,445 dòng test; `graphql.rs` 4,397; `visibility.rs` 2,518; `dashboard.rs` 2,297; `selection.rs` 2,015; `record_index.rs` 1,670; `access_group.rs` 1,603; `handlers.rs` 1,501). Dù không đi vào release binary, việc gom hàng ngàn dòng test chung file code sản xuất làm file nặng 6,000–11,600 dòng, cản trở IDE/review và khuyến khích code spaghetti. Nên tách sang `<module>/tests.rs` hoặc `tests/`.

### 4. CSS "Class & Stylesheet Bloat" (`front-app/assets/*.css`)
- **20 file CSS riêng rẽ** (`9,838` dòng tổng, **`414,875` B** trong `dist/`) load đồng thời gây chặn render trong `index.html`.
- Top file nhiều CSS `.class` / rule nhất:
  - [`animations.css`](../../rust/crates/front-app/assets/animations.css): `657` rules `{`, `699` `.class` selectors (`566` dòng)
  - [`style.css`](../../rust/crates/front-app/assets/style.css): `489` rules `{`, `574` `.class` selectors (`635` dòng)
  - [`settings-leaf.css`](../../rust/crates/front-app/assets/settings-leaf.css): `280` rules `{`, `332` `.class` selectors (`1,992` dòng)
  - [`dashboard.css`](../../rust/crates/front-app/assets/dashboard.css): `149` rules `{`, `214` `.class` selectors (`937` dòng)
  - [`record-table.css`](../../rust/crates/front-app/assets/record-table.css): `112` rules `{`, `159` `.class` selectors (`786` dòng)
  - [`drawer-tabs.css`](../../rust/crates/front-app/assets/drawer-tabs.css): `73` rules `{`, `141` `.class` selectors (`520` dòng)
  - Cộng thêm `tokens-light.css` (`1,055` dòng) + `tokens-dark.css` (`1,051` dòng) lặp lại biến CSS.

---

## Phần II: Tóm Lược Nhanh Chỗ Nào Cần Tối Ưu Performance (Frontend vs Backend)

### A. FRONTEND (WASM + Leptos + Browser Rendering + Network) — Chỗ nào cần tối ưu?
1. **Chặn Double-Fetch lúc mở trang (`P0`)**: Sửa [record_index.rs:2515-2537](../../rust/crates/front-app/src/record_index.rs) — `AddQueryToEventStream Ok(true)` không được tăng `revision`, chấm dứt bắn đúp `FindMany` + `Aggregate`. *(Xem [04-FRONTEND-WASM-LEPTOS-AND-ASSETS.md](./04-FRONTEND-WASM-LEPTOS-AND-ASSETS.md) `F-01`)*
2. **Sửa Virtual Grid thật & Tắt Clone trên Từng Ô (`P1`)**: Ở [record_index.rs](../../rust/crates/front-app/src/record_index.rs), bỏ `ROW_SLOT_COUNT=240` / `OVERSCAN_ROWS=160` cố định để tính theo `viewport_height`, bọc `Arc<Record>` bỏ `.clone()` `record` & `field` ở từng ô, xóa `revision` khỏi `<Menu>` key, tách đọc-ghi `layout_seams`, và không clone `records` ở từng footer cột trong [record_aggregates.rs](../../rust/crates/front-app/src/record_aggregates.rs). *(`F-02`)*
3. **Thu nhỏ WASM từ `5.0 MiB` (`P1`)**: Tách `4,187` SVGs ra khỏi [generated.rs](../../rust/crates/front-ui/src/icons/generated.rs) & [custom.rs](../../rust/crates/front-ui/src/icons/custom.rs) (dùng SVG sprite hoặc chỉ gen icons thực dùng), chuyển noise base64 khỏi [tokens/generated.rs](../../rust/crates/front-ui/src/tokens/generated.rs), bật `wasm-opt` ở [Trunk.toml](../../rust/crates/front-app/Trunk.toml), bỏ `serde_json/preserve_order` kéo `IndexMap` vào WASM, feature-gate `/gallery`. *(`F-03`)*
4. **Gộp 20 CSS Render-Blocking (`P1`)**: Gom `414,875` B của 20 stylesheet trong [index.html](../../rust/crates/front-app/index.html) thành 1 bundle minified có hash; xóa `<link rel="preconnect" href="http://127.0.0.1:3000">`. *(`F-04`)*
5. **Diệt Timer 60 Hz, Listener Rò Rỉ & JS FFI Per-Cell (`P1/P2`)**:
   - [toast.rs](../../rust/crates/front-ui/src/components/toast.rs): bỏ loop `16 ms`.
   - `dialog`/`popover`/`menu`/`select`/`tooltip`: chỉ mount `<Portal>`, timer và window listeners khi `open == true`.
   - [command_menu.rs](../../rust/crates/front-app/src/command_menu.rs): không `serde_json::to_value` + evaluate availability trên **mọi phím bấm** lúc menu đang đóng.
   - [date_format.rs](../../rust/crates/front-core/src/date_format.rs): cache `Intl.DateTimeFormat` hoặc format Rust thuần thay 2 lần JS FFI/cell.
   - [dashboard.rs](../../rust/crates/front-app/src/dashboard.rs): không destroy/rebuild 300+ overlay cells khi đổi state. *(`F-05`)*
6. **Xóa Waterfalls & Spin-Poll 10 ms (`P1/P2`)**: Chạy `futures::join!` song song cho auth/metadata/views (`records.rs`, `head.rs`, `app.rs`, `layout.rs`), ngừng `WorkspaceLogoEffect` refetch `PublicWorkspaceData` mỗi lần chuyển route, gộp query đếm Settings thành 1 batch, chuyển `MetadataEntityState` khỏi `Vec<Value>` và đưa SSE + normalize sang Web Worker (`gloo-worker`). *(`F-06`)*

---

### B. BACKEND (Axum + Tokio + Cache + PostgreSQL + Redis + Workers) — Chỗ nào cần tối ưu?
1. **Dừng đốt 71.2% CPU cho Allocator (`47.6%`) + Lock (`23.6%`) (`P1`)**: Chuyển [metadata/cache.rs](../../rust/crates/server/src/metadata/cache.rs), [permissions/settings.rs](../../rust/crates/server/src/permissions/settings.rs), [loader.rs](../../rust/crates/server/src/permissions/loader.rs) sang `DashMap`/`Moka` lưu **`Arc<FlatWorkspaceMaps>` & `Arc<WorkspacePermissionSet>`** lock-free + singleflight thay vì khóa `std::sync::Mutex` và deep-`.clone()`. *(Xem [02-BACKEND-HOTPATH-AUTH-CACHE-QUERY.md](./02-BACKEND-HOTPATH-AUTH-CACHE-QUERY.md) `B-01`)*
2. **Dùng Lại Kết Nối Redis Qua `ConnectionManager` (`P0/P1`)**: Thay `Client::get_multiplexed_async_connection().await` mỗi HTTP request ở [api_rate_limit/middleware.rs](../../rust/crates/server/src/api_rate_limit/middleware.rs), [routes/health.rs](../../rust/crates/server/src/routes/health.rs), [record_export.rs](../../rust/crates/server/src/query/record_export.rs) bằng `redis::aio::ConnectionManager` giữ sẵn trong [state.rs](../../rust/crates/server/src/state.rs). *(`B-02`)*
3. **Bỏ Query 9-Way `UNION ALL` Trên Mọi Request (`P1`)**: Refactor [workspace_cache.rs](../../rust/crates/server/src/query/entry/workspace_cache.rs) bỏ query `read_token` 9 bảng ở read path & bỏ `.clear()` toàn bảng ở ngưỡng `64`; dùng `LISTEN/NOTIFY` / Redis PubSub + bounded cache. *(`B-03`)*
4. **Cache Auth Keys & Đưa CPU/IO Nặng Ra Khỏi Tokio (`P0/P1`)**: Cache SQL `signingKey` + `VerifyingKey` đã parse PEM; gộp 2 query `apiKey` thành 1 JOIN; đẩy `bcrypt` cost 10 (`crypto.rs`) & SVG parsing (`handlers.rs`) sang `spawn_blocking`; đổi `local.rs` sang `tokio::fs`; giữ S3 client dùng chung trong `AppState` không rebuild từ env vars & copy buffer 8 MiB ×3; fix loop cleanup `upload.rs`. *(`B-04`, `D-05`)*
5. **Tăng Thông Lượng PostgreSQL & Chuẩn Hóa SQL Plan (`P1/P2`)**:
   - Thêm **40+ FK indexes**, partial covering index `signingKey`, `fieldMetadataOption("fieldMetadataId")`, `appToken(type, value)`, `deferredWorkspaceOperation(status)`, và partial `WHERE "deletedAt" IS NULL` vào migration ([20260101000100_core_baseline.sql](../../rust/crates/server/migrations/core/20260101000100_core_baseline.sql)). *(`D-01`)*
   - Bỏ cast `::text` ở [deferred.rs:371](../../rust/crates/server/src/workspace_migrations/deferred.rs), nâng/tách [PgPool `max_connections=10`](../../rust/crates/core/src/config.rs#L78), fix rò rỉ `SET statement_timeout = '3600000ms'` vào pool. *(`B-07`, `D-03`)*
   - Refactor [query/compile.rs](../../rust/crates/server/src/query/compile.rs) dùng `= ANY($N)` thay vì mở rộng `$1, $2, ...` gây miss prepared statement; bỏ N+1 `sign_record_file_fields` ở [graphql.rs:3147](../../rust/crates/server/src/query/entry/graphql.rs), duplicate `read_stored_records` ở [mutation.rs](../../rust/crates/server/src/query/runner/mutation.rs), và double permission check ở [record_export.rs](../../rust/crates/server/src/query/record_export.rs). *(`B-11`)*
6. **Xóa Linear Scan O(N) & O(F²) Ở Metadata API (`P2`)**: Chuyển `4,063` tuple ở [selection.rs](../../rust/crates/server/src/metadata/api/selection.rs) sang `phf::Map` + depth limit; thêm ID lookup index O(1) cho [service.rs](../../rust/crates/server/src/metadata/api/service.rs); share `Arc<RunnerSchema>` ở [chart_data.rs](../../rust/crates/server/src/metadata/api/chart_data.rs); tắt `CompressionLayer` trên `/events` SSE & bỏ sync `env::var`/`is_file()` khỏi static fallback ở [routes/mod.rs](../../rust/crates/server/src/routes/mod.rs); gỡ `serde_json/preserve_order` khỏi workspace nếu parity test cho phép. *(`B-05`, `B-06`, `B-09`, `B-10`)*
7. **Sửa Nút Nghẽn Worker & An Toàn Dữ Liệu (`P0/P1`)**: Fix cross-tenant `roleTarget` ([handlers.rs:2023](../../rust/crates/server/src/metadata/api/handlers.rs#L2023-L2040)), fix SQL bind `$2` ([runner.rs:2823](../../rust/crates/server/src/workspace_migrations/runner.rs#L2823-L2840)), bọc txn `REBUILD_OBJECT` ([deferred.rs:689](../../rust/crates/server/src/workspace_migrations/deferred.rs#L689-L738)), nối `SecureHttpClient` + retry cho webhook ([sender.rs](../../rust/crates/server/src/webhook/sender.rs)), chuyển `events/registry.rs` sang sharded `DashMap` + bounded channel, guard UTF-8 tokenizer & cache AST workflow, và bổ sung `CancellationToken` graceful shutdown cho toàn bộ worker nền. *(`B-08`, `D-02`, `D-03`, `D-06`, `D-07`, `D-08`, `D-09`)*
