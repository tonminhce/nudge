# Backend Hot Path, Build Config, Cache, Auth, Permissions & Query Audit

> Quy ước bằng chứng: **A** = Static-Confirmed Issue · **B** = Probable Performance Bottleneck · **C** = Potential Performance Risk · **D** = Architectural Issue (TS-to-Rust / Design) · **E** = Code Quality Issue · **F** = Micro-optimization.
> Nhãn hành động: **`[MUST REFACTOR]`** · **`[MUST FIX IMMEDIATELY]`** · **`[SHOULD REFACTOR]`** · **`[CLEANUP / DEFER]`**.

---

## Phần I: Memory, Concurrency, Cache & Hot Path trên mỗi Request (`/graphql`, `/rest`)

### Finding B-01 — Mutex Toàn Cục + Deep-Clone Toàn Bộ `FlatWorkspaceMaps` & Permissions trên Mọi Request `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `D. Architectural Issue`
- **Severity**: `Critical`
- **Confidence**: `High` (xác nhận tĩnh + trùng khớp profile CPU)
- **Impact**: Gây nghẽn CPU & Lock contention trực tiếp trên critical path mọi request đọc/ghi CRM.
- **Affected Files**:
  - `rust/crates/server/src/metadata/cache.rs:14-60, 195-207`
  - `rust/crates/server/src/metadata/flat/field.rs:14-100`
  - `rust/crates/server/src/permissions/settings.rs:212-239`
  - `rust/crates/server/src/permissions/loader.rs:167-181`
- **Code Evidence**:
  - `metadata/cache.rs`: giữ `std::sync::Mutex<HashMap<Uuid, FlatWorkspaceMaps>>` không giới hạn số workspace và không có singleflight; `peek()` giữ Mutex trong suốt lúc deep-`.clone()` `FlatWorkspaceMaps`.
  - `metadata/flat/field.rs`: `FlatFieldMetadata` chứa nhiều field heap (`String`, `Vec<String>`, `Option<serde_json::Value>`), khiến 1 workspace trăm/ngàn field tốn rất nhiều allocation khi clone.
  - `permissions/settings.rs:212-239` & `permissions/loader.rs:167-181`: mỗi `records_permissions_for_auth` gọi `PermissionsContext::load` -> `load_flat_maps` (lock Mutex + clone) -> clone thêm `objects` & `fields` `Vec`s -> khóa `PermissionCache` `std::sync::Mutex` (2 lần) & clone `WorkspacePermissionSet` -> `prepare_company_read`.
  - **Bằng chứng đo đạc có sẵn**: `rust/parity/performance/cpu-after-cache-2026-12-01.json` ghi nhận `allocatorAndMemory = 47.6%` (`6,476 / 13,616` busy samples), `lockWait = 23.6%` (`__ulock_wait2 12.5%`, `__psynch_mutexwait 4.9%`, `__ulock_wake 4.6%`), `metadataCloneAndDrop = 3.3%`.
- **Why It Happens**: Port giữ mô hình "lấy bản sao object/metadata từ cache service" kiểu JavaScript/TypeScript (nơi reference object chỉ tăng pointer, không tốn cấp phát), nhưng trong Rust không bọc `Arc<T>`, làm `.clone()` copy đệ quy toàn bộ cây heap dưới mutex.
- **Why It Matters in Production**: Mọi worker Tokio cạnh tranh cùng 1 global `std::sync::Mutex` đúng lúc copy dữ liệu lớn; tốc độ bị chặn trần ngay cả khi PG trả về chỉ trong ~0.02–8 ms (`query-port-after-row-json.json`: `find_page1` 8 concurrent = `300.5 rps`, `p95 = 34.74 ms`).
- **Rust vs TypeScript Root Cause Analysis**: JS trả về tham chiếu read-only O(1); Rust không có GC nên phải trả `Arc<FlatWorkspaceMaps>` / `Arc<WorkspacePermissionSet>` mới đạt cùng ngữ nghĩa zero-copy.
- **Recommended Fix**:
  1. Đổi giá trị trong `MetadataCache` & `PermissionCache` sang `Arc<FlatWorkspaceMaps>` và `Arc<WorkspacePermissionSet>` (chỉ `Arc::clone` 1 atomic increment).
  2. Chuyển container từ global `std::sync::Mutex<HashMap>` sang shard map (`dashmap::DashMap` hoặc `moka::sync::Cache`) có max capacity + singleflight coalescing khi cache miss.
  3. Cho `PermissionsContext::load` & các helper mượn `&FlatWorkspaceMaps` thay vì clone `objects` / `fields` `Vec`s; cache luôn `ResolvedPermissions` theo `(workspace_id, metadata_version, role_set_hash)`.
- **Trade-offs / Risks**: Đòi hỏi thay chữ ký hàm từ owned `FlatWorkspaceMaps` sang `Arc<FlatWorkspaceMaps>` / `&FlatWorkspaceMaps` qua nhiều module (`metadata/api`, `permissions`, `query/runner`).
- **Verification Needed**: Re-profile CPU bằng `sample`/flamegraph sau refactor để xác nhận `allocatorAndMemory` và `lockWait` giảm từ ~71% xuống mức nền (`REQUIRES RUNTIME VERIFICATION`).

---

### Finding B-02 — Mở Kết Nối Redis Mới Cho Từng HTTP Request trong Rate Limit & Handlers `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck`
- **Severity**: `Critical`
- **Confidence**: `High`
- **Impact**: Tốn handshake / socket allocation / RESP setup tới Redis trên **100%** request `/graphql` và `/rest` (và cả `/healthz` + `record_export`).
- **Affected Files**:
  - `rust/crates/server/src/state.rs:19, 29-43`
  - `rust/crates/server/src/api_rate_limit/middleware.rs:77-99`
  - `rust/crates/server/src/routes/health.rs:17-60`
  - `rust/crates/server/src/query/record_export.rs:204-239, 463, 495, 546, 1204`
  - `rust/Cargo.toml:43`
- **Code Evidence**:
  - `Cargo.toml:43` khai báo `redis = { version = "0.27", features = ["tokio-comp", "connection-manager"] }`, nhưng tìm `ConnectionManager` trên toàn `crates/` cho **0 kết quả**.
  - `state.rs:19` lưu `pub redis: Client`, khởi tạo via `Client::open(config.redis_url.as_str())?`.
  - `api_rate_limit/middleware.rs:78`: `state.redis.get_multiplexed_async_connection().await` chạy trên **mọi** request vào `graphql_rate_limit` / `rest_rate_limit`, fail-closed (`surface.unavailable()`) khi có lỗi.
  - `routes/health.rs` & `query/record_export.rs` cũng lặp lại mẫu gọi `get_multiplexed_async_connection().await` theo từng lần kiểm tra / từng page export.
- **Why It Happens**: Tác giả hiểu nhầm `redis::Client` là connection pool sẵn giống `ioredis` của Node/TS. Trong `redis-rs`, `Client` chỉ giữ cấu hình URL; `get_multiplexed_async_connection()` mở TCP stream & multiplex driver mới mỗi lần gọi!
- **Why It Matters in Production**: Mất ổn định tail latency `p95`/`p99`, cạn ephemeral ports dưới burst traffic, tăng CPU hệ thống, và khiến mọi API fail 503 nếu kết nối tạm bị nghẽn.
- **Recommended Fix**: Lưu `redis::aio::ConnectionManager` (hoặc deadpool-redis / bb8-redis pool tùy nhu cầu pipelining) trực tiếp trong `AppState`, `.clone()` handle nhẹ để dùng lại kênh TCP/reconnect tự động trên mọi middleware và worker.
- **Trade-offs / Risks**: Nếu có lệnh blocking dài (`BLPOP`), cần tách connection riêng chứ không đi chung `ConnectionManager` — audit kiểm tra thấy các hot path dùng Lua script ngắn (`try_consume_token_buckets`), `INCR/EXPIRE`, `PING`, nên dùng chung `ConnectionManager` là an toàn.
- **Verification Needed**: `REQUIRES RUNTIME VERIFICATION` (đo socket `TIME_WAIT`/file descriptors & p99 latency của `fixed_typename` / `fixed_core_current_user` trước và sau).

---

### Finding B-03 — `workspace_cache`: Chạy Query `UNION ALL` 9 Bảng trên Mọi Request + Wipe Toàn Bộ Cache ở Ngưỡng 64 Workspaces `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `D. Architectural Issue`
- **Severity**: `Critical`
- **Confidence**: `High`
- **Impact**: Ép Postgres thực thi 1 query tổng hợp 9 bảng ngay cả với cached request; khi số workspace vượt 64, toàn hệ thống rơi vào thundering herd xóa sạch cache liên tục.
- **Affected Files**:
  - `rust/crates/server/src/query/entry/workspace_cache.rs:24-34, 74-106, 155-189`
- **Code Evidence**:
  - Chạy câu SQL `read_token` kiểu 9-way `UNION ALL` xuống PG ở mỗi lần đi qua `/graphql` & `/rest` để kiểm tra tính tươi mới.
  - Dùng riêng 1 `OnceLock<RwLock<HashMap<...>>>` tách rời khỏi `state.metadata_cache`.
  - Khi kích thước đạt `>= 64` entries, evict bằng `guard.clear()` ngay cả khi các entry vẫn còn trong hạn `ENTRY_TTL_SECS = 1800`.
- **Why It Happens**: Thiết kế caching phòng thủ quá mức (re-validate token 9 bảng trên DB mọi request) cộng thêm chiến lược eviction thô sơ (`clear()` toàn map thay LRU).
- **Why It Matters in Production**: Đây là 1 DB round-trip dư thừa trên `PgPool` (`max_connections=10`) ở mọi request đọc đơn giản (`fixed_core_current_user` cũng phải chịu). Trên multi-tenant >= 64 workspaces hoạt động đồng thời, cache hit-rate dao động hỗn loạn.
- **Recommended Fix**:
  1. Bỏ việc query 9-way `UNION ALL` ở read path; lưu `metadataVersion` hoặc subscribe kênh invalidation (PG `LISTEN/NOTIFY` hoặc Redis Pub/Sub khi workspace migration / metadata API mutate).
  2. Thay `RwLock<HashMap>` + `clear()` bằng bounded LRU/Moka (vd 2,048–4,096 entries) lưu `Arc<...>` và hợp nhất vòng đời với `MetadataCache`.
- **Verification Needed**: `REQUIRES RUNTIME VERIFICATION` (`pg_stat_statements` sẽ cho thấy ngay lưu lượng query `UNION ALL` biến mất sau refactor).

---

### Finding B-04 — Auth Hot Path: SQL `signingKey` Không Cache + Parse Lại PEM ECDSA + Blocking `bcrypt` + Refresh Race `[MUST REFACTOR / FIX]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `E. Code Quality / Security Issue`
- **Severity**: `High` (`Critical` về blocking async thread & refresh race)
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/auth/signing_keys.rs:65-75`
  - `rust/crates/server/src/auth/jwt_service.rs:258, 301`
  - `rust/crates/server/src/auth/api_keys.rs:93-129`
  - `rust/crates/server/src/auth/middleware.rs:407-463`
  - `rust/crates/server/src/auth/service.rs:388, 528-574`
  - `rust/crates/server/src/auth/crypto.rs:116-122`
  - `rust/crates/server/src/auth/two_factor.rs:470-498`
- **Code Evidence**:
  - `signing_keys.rs:65-75`: `public_key_for_kid` chạy SQL `SELECT "publicKey" FROM core."signingKey" WHERE id = \$1 AND "revokedAt" IS NULL` mỗi lần xác thực JWT không có cache.
  - `jwt_service.rs:258, 301`: `VerifyingKey::from_public_key_pem` được parse lại từ chuỗi PEM ở mọi verify ES256; nhánh HS256 double-parse JSON claims.
  - `api_keys.rs:93-129`: Tra cứu API key bằng 2 SQL query tuần tự thay vì 1 JOIN.
  - `crypto.rs:116-122` & `service.rs:388, 528-574`: Gọi `bcrypt` (cost 10, CPU nặng ~60–100 ms) **trực tiếp trên Tokio async thread**; `renew_token` dùng `pg_advisory_xact_lock_shared` cho phép 2 request cùng lúc dùng chung refresh token dưới mức cô lập `READ COMMITTED`.
  - `two_factor.rs:470-498`: Gọi Redis `INCR` rồi mới gọi `EXPIRE` không atomic — nếu fail ở giữa, rate-limit key tồn tại vĩnh viễn khóa user mãi mãi.
- **Recommended Fix**:
  - Cache `kid -> Arc<ParsedVerifyingKey>` trong RAM (TTL 60s–300s + invalidate khi key rotate/revoke), gộp lookup `apiKey` thành 1 JOIN.
  - Bọc `bcrypt::hash` / `bcrypt::verify` vào `tokio::task::spawn_blocking`.
  - Đổi `pg_advisory_xact_lock_shared` ở `renew_token` sang `pg_advisory_xact_lock` (exclusive) hoặc `SELECT ... FOR UPDATE`.
  - Chuyển 2FA rate-limit `INCR` + `EXPIRE` sang 1 Redis Lua script atomic.
- **Verification Needed**: `REQUIRES RUNTIME VERIFICATION` (đo latency `fixed_core_current_user`, đo độ ổn định event loop khi flood login `bcrypt`, kiểm tra concurrent refresh token test).

---

### Finding B-05 — `serde_json` với Feature `preserve_order` trên Toàn Workspace + Biểu Diễn Dữ Liệu Kiểu `Value` `[SHOULD REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `D. Architectural Issue`
- **Severity**: `High`
- **Confidence**: `High`
- **Impact**: Tăng heap footprint, giảm tốc độ tạo/duyệt object map ở cả `nudge-server` lẫn `front-app` WASM (cộng thêm kéo `indexmap 2.14.2` + `hashbrown` vào WASM).
- **Affected Files**:
  - `rust/Cargo.toml:45`
  - Xuyên suốt `query/runner/*`, `metadata/api/*`, `front-core/src/metadata_store.rs`
- **Code Evidence**:
  - `rust/Cargo.toml:45`: `serde_json = { version = "1", features = ["preserve_order"] }`.
  - Theo Cargo feature unification, mọi crate trong workspace đều thừa hưởng `IndexMap` cho `serde_json::Map`.
  - Backend (GraphQL rows, validation records) & Frontend (`MetadataEntityState { current: Vec<Value>, draft: Vec<Value> }`) truyền `serde_json::Value` lồng sâu thay vì struct Rust định kiểu.
- **Why It Happens**: Port từ TypeScript (`Record<string, any>`) + giữ thứ tự insertion key để khớp snapshot/JSON parity test của Node.
- **Recommended Fix**:
  1. Kiểm tra bộ parity test xem điểm nào thực sự cần thứ tự key cố định (vd JSON response test so chuỗi); nếu do cấu trúc cố định thì dùng `struct` có thứ tự trường xác định thay vì bật `preserve_order` toàn cục cho `Value`.
  2. Triển khai từng bước lộ trình đã phân tích sẵn trong `rust/research/query-layer.md:1049-1059` (typed row handles / zero-clone projections).
- **Verification Needed**: `REQUIRES RUNTIME VERIFICATION` (cần chạy parity suite nếu gỡ `preserve_order` để xác minh không vỡ key-ordering expectation nào ở client/test).

---

## Phần II: Build, Startup, Pool, HTTP Layer & Routing (`nudge-core`, `nudge-server`, `infra/`)

### Finding B-06 — `routes/mod.rs`: `CompressionLayer` Bọc Cả SSE & Sync Env/Stat trong Handler Static `[MUST FIX]`
- **Category**: `A. Static-Confirmed Issue`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/routes/mod.rs:45-51, 74-86`
- **Code Evidence**:
  - `CompressionLayer::new().br(true).gzip(true)` bọc API & SSE routes (trừ `file::router()` bị merge nằm ngoài cả compression lẫn CSRF!).
  - Compression middleware giữ buffer nén đối với streaming chunked/SSE (`text/event-stream`) gây nghẽn/trễ event realtime nếu không tắt theo content-type hoặc tách router.
  - `frontend_response` gọi đồng bộ `std::env::var` + `file.is_file()` trên Tokio async worker mỗi lần phục vụ fallback, và gắn `Cache-Control: immutable` cho chính `/index.html` nếu `is_file()` trả về true (khiến trình duyệt cache chết `index.html` cũ trỏ vào hash `.wasm`/`.css` đã đổi sau deploy!).
- **Recommended Fix**:
  - Áp `CompressionLayer` có predicate bỏ qua `Content-Type: text/event-stream` (hoặc mount `/events` ngoài `CompressionLayer`), chuyển static `dist` dir & `index.html` path lookup ra lúc startup `main.rs`, chỉ gắn `immutable` cho `/assets/*` (hoặc file có content hash), dùng `no-cache` cho `/index.html`.
  - Đánh giá lại việc đặt `file::router()` ngoài CSRF layer xem có cố ý cho token auth không hay thiếu bảo vệ cookie session.

### Finding B-07 — `PgPool` Chung Nhỏ (`max_connections = 10`) & `/healthz` Tuần Tự Luôn Trả `200 OK` `[MUST FIX]`
- **Category**: `A. Static-Confirmed Issue` + `C. Potential Performance Risk`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/core/src/config.rs:78`
  - `rust/crates/server/src/state.rs:29-43`
  - `rust/crates/server/src/routes/health.rs:17-60`
- **Code Evidence**:
  - `config.rs:78`: `pg_pool_max_connections: parse_or("PG_POOL_MAX_CONNECTIONS", 10_u32)?`.
  - `state.rs:29-43`: Cả server HTTP, auth, export, webhooks, workflows, file cleanup, và deferred workspace migrations (một số giữ `SET statement_timeout = '3600000ms'`) dùng chung `PgPool` 10 connections với `acquire_timeout = 10s`.
  - `routes/health.rs:17-60`: Thực thi tuần tự PG `SELECT 1` rồi Redis `PING` (tạo mới connection qua `get_multiplexed_async_connection()`), và **luôn trả HTTP `200 OK`** ngay cả khi probe DB/Redis lỗi.
- **Why It Matters in Production**: Khi 2–3 worker chạy export/migration nặng hoặc gặp lock DB, toàn bộ 10 kết nối bị chiếm, request user chờ tới `10s` rồi fail; trong khi load balancer vẫn coi node là healthy vì `/healthz` vẫn trả `200 OK`.
- **Recommended Fix**: Tách riêng pool hoặc giới hạn concurrency cho background jobs/migrations; tăng cấu hình pool mặc định cho HTTP path; sửa `/healthz` chạy song song `tokio::join!` với `ConnectionManager` và trả `503 Service Unavailable` cho readiness probe khi PG/Redis down.

---

## Phần III: Query Layer, SQL Compiler & Metadata API

### Finding B-08 — Cross-Tenant Unfiltered `roleTarget` SQL Query trong `handlers.rs` `[MUST FIX IMMEDIATELY]`
- **Category**: `A. Static-Confirmed Issue` (Critical Security & Performance Bug)
- **Severity**: `Critical`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/metadata/api/handlers.rs:2023-2040` (`workspace_member_rows`)
- **Code Evidence**:
  ```sql
  SELECT rt."userWorkspaceId", r.id, r.label
  FROM core."roleTarget" rt
  JOIN core."role" r ON r.id = rt."roleId"
  WHERE rt."isSystemSideEffect" = false
  ```
  Câu query **thiếu `WHERE rt."workspaceId" = \$1`** (và lọc `r."workspaceId" = \$1`), sau đó nạp kết quả toàn database về Rust để lọc `O(members * global_role_targets)`.
- **Why It Matters in Production**: (1) Rủi ro đọc xuyên dữ liệu tên role / gán nhầm giữa các tenant nếu UUID hoặc logic mapping có sơ hở; (2) Quét tuyến tính toàn bảng `core."roleTarget"` + `core."role"` của mọi tenant mỗi khi load workspace members!
- **Recommended Fix**: Thêm ngay `AND rt."workspaceId" = \$1 AND r."workspaceId" = \$1` (hoặc dùng `ANY(\$2)` theo `userWorkspaceId` đã lọc workspace) và bảo đảm index phù hợp.

### Finding B-09 — `selection.rs`: Bảng Tĩnh 11,051 Dòng Quét Tuyến Tính O(N) & Không Có Recursion Limit `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `C. Potential Performance Risk`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/metadata/api/selection.rs:34-11051, 11058-12141`
- **Code Evidence**:
  - Tệp dài `12,141` dòng chứa `11,051` dòng static tables (`4,063` tuples).
  - Tất cả phép tra cứu (`registry`, `known_type`, `scalar_field_type`, `object_field_type`, `validate_arguments`, `input_fields`, `enum_has`) đều dùng `.iter().find(...)` O(N).
  - `known_type_names` cấp phát & sort lại một `Vec` mỗi khi gặp unknown type; `validate_selection` đệ quy không giới hạn depth (nguy cơ stack overflow DoS với query GraphQL lồng sâu); `variable_argument`/`declared_type` quét raw query string theo kiểu ad-hoc.
- **Recommended Fix**: Chuyển static lookup tables sang `phf::Map` / `phf::Set` (hoặc pre-sorted `&'static [...]` dùng `binary_search_by`), áp dụng `MAX_SELECTION_DEPTH` cứng (vd 16–32), và trích xuất biến trực tiếp từ AST thay vì scan chuỗi.

### Finding B-10 — `metadata/api/service.rs`, `chart_data.rs`, `views.rs`, `page_layouts.rs`, `roles.rs`, `menus.rs`: N+1 & O(F²) DTO Rebuilds `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `E. Code Quality Issue`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/metadata/api/service.rs:1721-1723, 1853-2065`
  - `rust/crates/server/src/metadata/api/chart_data.rs:320-355`
  - `rust/crates/server/src/metadata/api/page_layouts.rs:1227-1315`
  - `rust/crates/server/src/metadata/api/roles.rs:275-375`
  - `rust/crates/server/src/metadata/api/{views.rs, menus.rs}`
- **Code Evidence**:
  - `service.rs`: `object_dto_at` / `field_dto_at` / `relation_pair_dto` / `morph_aggregate_covers` thực hiện quét `O(F^2)` và build lại DTO lồng nhiều tầng; ngoài ra còn gán `universal_identifier` vào các trường `*Id` (`1721, 1957` — sai ngữ nghĩa ID nội bộ vs universal ID).
  - `chart_data.rs:320-355`: Clone toàn bộ objects/fields và dựng lại `RunnerSchema` trên mỗi lần lấy chart data.
  - `views.rs`, `page_layouts.rs`, `roles.rs`, `menus.rs`: Nhiều vòng lặp cập nhật/insert N+1 không nằm trong transaction; correlated scalar subqueries; `roles.rs:275-375` preload toàn bộ child rows ở quy mô workspace.
- **Recommended Fix**: Bổ sung HashMap index ID->Offset ngay trong `FlatWorkspaceMaps` (chia sẻ qua `Arc`); share `Arc<RunnerSchema>` được cache theo `metadata_version`; gom batch INSERT/UPDATE (`UNNEST`) trong transaction cho các metadata API mutations.

### Finding B-11 — `query/compile.rs`, `query/runner/*`, `record_export.rs`, `graphql.rs`: String Parameter Expansion, Duplicate Reads & N+1 `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `D. Architectural Issue`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/query/compile.rs:49-90`
  - `rust/crates/server/src/query/runner/create.rs:135-180`
  - `rust/crates/server/src/query/runner/mutation.rs:418-489`
  - `rust/crates/server/src/query/entry/graphql.rs:3147-3200`
  - `rust/crates/server/src/query/record_export.rs:204-239, 463, 495, 546, 1204`
- **Code Evidence**:
  - `query/compile.rs:49-90`: Cấp phát `Chars(Vec<char>)` + `HashMap` ở mỗi lần compile SQL; mở rộng danh sách `:...ids` thành chuỗi `$1, $2, ..., \$K` khiến mỗi kích thước mảng tạo ra 1 SQL string khác nhau — **vô hiệu hóa PostgreSQL prepared statement plan cache**.
  - `runner/create.rs:135-180`: Thực thi N+1 upsert và provision dashboards nằm ngoài transaction.
  - `runner/mutation.rs:418-489`: Gọi lặp `read_stored_records` 2 lần bên trong transaction `FOR UPDATE` để phục vụ validation rules.
  - `entry/graphql.rs:3147-3200` (`sign_record_file_fields`): Bắn **N+1 SQL queries** vào bảng `core.file` để lấy metadata ký URL cho các record chứa file fields.
  - `record_export.rs`: Gọi lại `records_permissions_for_auth` 2 lần cho mỗi trang 1,000 bản ghi và mở kết nối Redis mới mỗi page/heartbeat.
- **Recommended Fix**:
  - Đổi `:...ids` sang `= ANY(\$N)` với mảng PostgreSQL duy nhất (giữ 1 SQL text -> SQLx tái sử dụng prepared statement); parser quét trực tiếp `&[u8]` bỏ `Vec<char>`.
  - Gộp `sign_record_file_fields` thành 1 câu `WHERE id = ANY(\$1)` duy nhất; truyền `StoredRecords` đã đọc cho validation trong `mutation.rs`; giữ snapshot permission suốt phiên export trong `record_export.rs`; gộp batch dashboard/create trong transaction.
- **Verification Needed**: `REQUIRES RUNTIME VERIFICATION` (`pg_stat_statements` trước/sau cho tỷ lệ hit prepared plan và tổng round-trips của mutation/export/files query).
