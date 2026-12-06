# Nudge CRM — Executive Summary, Architecture & Optimization Roadmap

> **Trạng thái nguồn dữ liệu**: Mọi con số latency/RPS/CPU dưới đây trích trực tiếp từ các artifact đo sẵn trong repo (`rust/PERFORMANCE.md`, `rust/parity/performance/*.json`). Mọi phát hiện không có số đo runtime sẵn đều được gắn nhãn **`REQUIRES RUNTIME VERIFICATION`**.

---

## 1. Executive Summary

Dự án Nudge (port từ Twenty CRM `twenty/v2.61.0` sang Rust workspace tại `rust/`) đã đạt lợi thế rõ rệt ở **baseline rỗng / ít logic**: theo [`rust/PERFORMANCE.md`](../../rust/PERFORMANCE.md) (sau commit `4a86f2d`), `/healthz` đạt `3,398.8 rps` so với Node `2,492.0 rps`, và unauth GraphQL `{ __typename }` đạt `8,845.8 rps` so với Node `1,313.2 rps`.

Tuy nhiên, **khi đi vào request CRM thực tế có auth, permissions, metadata, query và frontend WASM**, lợi thế của Rust sụt giảm mạnh so với kỳ vọng *"Super Lightweight, Ultra-Fast"*:

- Theo [`rust/parity/performance/fixed-cost-after-cache.json`](../../rust/parity/performance/fixed-cost-after-cache.json) (commit `defe1ff`), ngay cả query tối thiểu có auth `fixed_core_current_user` chỉ đạt **`225.1 rps` ở 8 concurrent workers (`p95 = 65.16 ms`, seq `p50 = 3.6 ms`)**.
- Theo [`rust/parity/performance/query-port-after-row-json.json`](../../rust/parity/performance/query-port-after-row-json.json) (commit `1490159`, bảng `2,001` people, `PG_POOL_MAX_CONNECTIONS=10`), `find_page1` (60 dòng) đạt **`300.5 rps` (`p95 = 34.74 ms`)**, và `find_large_page` (200 dòng) tụt xuống **`175.1 rps` (`p95 = 67.15 ms`, `max = 97.26 ms`)**.
- Profile CPU đính kèm [`rust/parity/performance/cpu-after-cache-2026-12-01.json`](../../rust/parity/performance/cpu-after-cache-2026-12-01.json) chỉ ra nguyên nhân vật lý ngay trên CPU: **`allocatorAndMemory = 47.6%`** + **`lockWait = 23.6%`** (tổng **`71.2%` CPU bận**) — gấp ~79x phần giải mã Postgres (`sqlxDecode = 0.9%`) và gần gấp 10x serde JSON (`jsonSerde = 5.3%`)!
- Trên Frontend WASM (`grid-people-port-t6-after.json`, 6x CPU throttle, `1440x757`), mở trang `/objects/people` tốn **14 network requests**, bắn **đúp** cặp `FindManyPeople` + `AggregatePeople`, sinh **long tasks `[259, 192, 55]` ms** (`maxFrameMs = 433.3 ms`) trên **243 row elements / 2,171 cell elements**, và tải bundle WASM **`5,206,788` B (~5.0 MiB)** cùng **20 CSS links** (`414,875` B).

**Kết luận kiến trúc cốt lõi**: Nudge không chậm vì Rust hay Axum/SQLx chậm — Nudge chậm vì **cách tổ chức dữ liệu và luồng thực thi được bê nguyên từ TypeScript/OOP sang cú pháp Rust**, làm vô hiệu hóa lợi thế zero-copy, shared immutable `Arc`, static typing và lock-free của Rust; đồng thời tồn tại nhiều điểm nghẽn DB connection/index và bugs rendering ở WASM frontend.

---

## 2. System Architecture & End-to-End Request Flow

```
Browser (Leptos CSR WASM 5.0 MiB + 20 blocking CSS files)
   │
   ├── GET /* (SPA / static) ─► Axum fallback_service / ServeDir + sync env/stat
   │
   ├── POST /graphql or /rest/*
   │     ├── Layer 1: tower_http CompressionLayer (br + gzip on ALL /graphql & /rest & SSE!)
   │     ├── Layer 2: CSRF / Cookie origin middleware
   │     ├── Layer 3: api_rate_limit middleware (graphql_rate_limit / rest_rate_limit)
   │     │      ├─ AuthContext::from_request_parts ─► DB query core."signingKey" (NO cache!) + PEM parse
   │     │      │                                  └─ or 2 sequential DB queries for apiKey
   │     │      └─ state.redis.get_multiplexed_async_connection().await (NEW conn per req!) + Lua EVAL
   │     ├── Layer 4: workspace_cache::resolve_workspace_entry
   │     │      ├─ Global OnceLock<RwLock<HashMap>> (clears ALL entries when len >= 64!)
   │     │      └─ 9-way UNION ALL SQL read_token query on EVERY request!
   │     ├── Layer 5: PermissionsContext::load & records_permissions_for_auth
   │     │      ├─ MetadataCache std::sync::Mutex::lock ─► full FlatWorkspaceMaps::clone()
   │     │      ├─ Clone Vec<objects> + Vec<fields> + PermissionCache std::sync::Mutex::lock & clone
   │     │      └─ RwLock/HashMap conversions + RLS relative_date evaluation
   │     └── Layer 6: Query Entry & Runner (compile.rs Chars Vec<char> ─► pg pool max=10)
   │            ├─ Wait on PgPool (max_connections=10 shared with health, auth, uploads, migrations, webhooks!)
   │            ├─ Fetch records (+ optional N+1 core.file presign in graphql.rs:3147)
   │            └─ Serialize nested serde_json::Value (backed by IndexMap due to preserve_order)
   │
   ├── POST /metadata
   │     └── GraphQL parsing + selection.rs O(N) linear scan across 4,063 static table entries +
   │         service.rs O(F^2) DTO rebuild + handlers.rs (incl. cross-tenant roleTarget scan!)
   │
   └── Background Loops (Tokio runtime, mostly lacking graceful shutdown)
         ├── email::worker (has shutdown), webhook workers (4 poll loops, SSRF bypass, no shutdown)
         ├── workflow condition dispatcher (7x tokenize / 2x parse / 2x eval, no shutdown)
         ├── auth::session cleanup_loop (no shutdown), file::upload cleanup_loop (scans permanent files hourly!)
         └── workspace_migrations deferred worker (DROPs shutdown handle, holds SET statement_timeout on pooled conn)
```

---

## 3. Top 10 Root Causes giải thích Performance gap

1. **Global `std::sync::Mutex` + Unshared Deep-Cloning (`FlatWorkspaceMaps`, `WorkspacePermissionSet`, `records_permissions_for_auth`)**: Mọi request đều phải khóa `std::sync::Mutex` rồi `.clone()` toàn bộ struct metadata/permission nặng (chứa hàng trăm/ngàn heap `String`, `Vec`, `Option<Value>`) thay vì `Arc<WorkspaceSnapshot>` immutable. *(Xác nhận qua `cpu-after-cache`: 47.6% allocator + 23.6% lockWait).*
2. **Per-Request Uncached Auth + PG/Redis Round Trips**:
   - `api_rate_limit/middleware.rs` gọi `state.redis.get_multiplexed_async_connection().await` mỗi request (không dùng `ConnectionManager` giữ kết nối sẵn).
   - `query/entry/workspace_cache.rs` chạy câu SQL `UNION ALL` 9 nhánh đọc token mỗi request để kiểm tra invalidation.
   - `auth/signing_keys.rs` truy vấn SQL `core."signingKey"` không cache + `jwt_service.rs` parse PEM ECDSA mỗi lần verify token.
3. **`serde_json/preserve_order` Workspace-Wide Penalty**: Cờ `features = ["preserve_order"]` ở root [`Cargo.toml:45`](../../rust/Cargo.toml#L45) ép mọi `serde_json::Map` trên cả backend lẫn WASM client dùng `IndexMap` + `hashbrown` thay `BTreeMap`, phình kích thước heap, chi phí hash/probe và WASM binary.
4. **Hạ tầng DB Connection & Index không cân xứng (`PG_POOL_MAX_CONNECTIONS = 10`, thiếu 40+ FK & Partial Indexes)**: Mọi luồng HTTP + auth + migration + worker dùng chung 1 `PgPool` mặc định 10 connections; `core_baseline.sql` thiếu hơn 40 FK indexes, thiếu partial index `WHERE "deletedAt" IS NULL`, và `workspace_migrations/deferred.rs` rò rỉ `SET statement_timeout = '3600000ms'` vào connection pool.
5. **`AddQueryToEventStream` Bug làm Double-Fetch mọi Grid Load**: `front-app/src/record_index.rs:2515-2537` hiểu nhầm `Ok(true)` (đăng ký thành công SSE query) và tự tăng `revision`, buộc mỗi lần mở `/objects/:plural` phải chạy lại `FindMany` + `Aggregate`.
6. **DOM & Signal Over-Rendering trên Record Grid (`ROW_SLOT_COUNT = 240`, `OVERSCAN_ROWS = 160`)**: `record_index.rs` render tới 240 slot cố định (2,171 cell DOM nodes) không phụ thuộc chiều cao viewport, `.clone()` cả `record` + `field` ở từng ô, tạo lại `<Menu>` theo chuỗi `format!("{state:?}")`, và chạy `record_aggregates.rs` clone toàn bộ `records` ở từng footer cột.
7. **WASM Binary `5.0 MiB` + 20 Render-Blocking CSS Files**: `front-ui/src/icons/generated.rs` nhúng tĩnh toàn bộ 4,187 Tabler SVGs vào mảng `&ICON_DEFS` khiến LLVM không DCE được; `tokens/generated.rs` nhúng PNG/JPEG base64; `Trunk.toml` không chạy `wasm-opt`; `index.html` load 20 stylesheet rời không gộp bundle.
8. **TypeScript String/JSON Choreography thay cho Native Rust Types & Pipeline**: `selection.rs` quét tuyến tính O(N) trên bảng tĩnh 4,063 tuple mỗi query `/metadata`; `compile.rs` cấp phát `Vec<char>` + `HashMap` từng SQL query và phá prepared statement cache bằng cách expand `:...ids` thành `$1, $2, ...`; `front-core/metadata_store.rs` lưu 25 collections bằng `Vec<Value>`.
9. **Main-Thread Frontend Leaks & Waterfalls**: `Toast` poll 60 Hz (`16 ms`) liên tục; overlay đóng (`Dialog`, `Popover`, `Menu`, `Select`, `Tooltip`) vẫn gắn global listener / portal / closing timer; `CommandMenu` serialize `serde_json::to_value` + tính availability trên **mọi phím bấm global** ngay cả khi đóng; `date_format.rs` gọi JS `Intl.DateTimeFormat.formatToParts` 2 lần cho mỗi cell `DATE_TIME`; chuỗi tải ban đầu vẫn tuần tự và có 10 ms spin-poll loops thay vì Web Worker như đã thiết kế trong `rust/research/frontend-architecture.md`.
10. **Blocking Work & Thiếu Cơ Chế An Toàn Trên Async Executor**: `bcrypt` cost 10, `std::fs`, XML/SVG check chạy thẳng trên Tokio worker threads; `events/registry.rs` giữ global `std::sync::Mutex` khi scan tất cả streams; `CompressionLayer` bọc cả SSE stream.

---

## 4. P0–P4 Optimization Roadmap (Tóm tắt điều hành)

> Xem danh sách phân loại *"cái nào PHẢI REFACTOR"* chi tiết theo từng module tại [01-REFACTOR-TRACKER.md](./01-REFACTOR-TRACKER.md).

### P0 — Critical Correctness, Security & Zero-Cost Immediate Fixes (Làm trước tiên)
1. **Sửa bug `handlers.rs:2023-2040` cross-tenant `roleTarget` query** (thêm filter `workspaceId`, tránh đọc chéo giữa workspace & full-scan).
2. **Sửa SQL bind bug `workspace_migrations/runner.rs:2823-2840`** (`COALESCE($3..$7)` bị lệch với 6 binds `$1..$6`).
3. **Bọc transaction & sửa cột cho `deferred.rs:689-738` (`execute_rebuild_object`)** + reset `statement_timeout` về `DEFAULT` trước khi trả pooled connection.
4. **Sửa double-fetch `record_index.rs:2515-2537`** (`AddQueryToEventStream` `Ok(true)` không được trigger `revision++`).
5. **Khắc phục SSRF & retry webhook** (`webhook/sender.rs`, `service.rs`: nối `SecureHttpClient` sẵn có + gọi `retry_claimed` cho 5xx/network errors) & **guard UTF-8** trong `workflow/expression/tokenizer.rs:110-135`.
6. **Cache `signingKey` + pre-parsed `VerifyingKey`** (in-memory RwLock/moka) + giữ sẵn `redis::aio::ConnectionManager` trong `AppState` thay cho `get_multiplexed_async_connection().await` mỗi request.

### P1 — High-ROI Architecture Refactoring (Giải phóng 71% CPU Allocator+Lock & Network Waterfall)
1. **Refactor `MetadataCache` & `PermissionsContext` sang `Arc<FlatWorkspaceMaps>` / `Arc<WorkspacePermissionSet>`** (zero-clone read path + singleflight rebuild + TTL invalidation chính xác theo PG `metadataVersion` hoặc Redis Pub/Sub).
2. **Refactor `query/entry/workspace_cache.rs`**: Bỏ query 9-way `UNION ALL` mỗi request; đổi từ `OnceLock<RwLock<HashMap>>` + `.clear()` ở 64 entries sang LRU/Moka (vd 1,024–4,096 capacity) invalidate qua PG `LISTEN/NOTIFY` hoặc event mutation / Redis sub.
3. **Refactor WASM Grid Rendering (`front-app/src/record_index.rs` + `record_aggregates.rs`)**: Thu nhỏ window virtual thật theo `viewport_height` (thay `ROW_SLOT_COUNT=240`/`OVERSCAN_ROWS=160`), dùng `Arc`/`Memo` cho record row & field slice, sửa `<Menu>` key không kèm `revision`, tính aggregate 1 lượt ngoài footer.
4. **Tách `Pool` / Đưa blocking CPU & I/O khỏi Tokio**: Chuyển `bcrypt` & `resvg`/SVG/crypto nặng sang `tokio::task::spawn_blocking`, chuyển `file/drivers/local.rs` sang `tokio::fs` + async cleanup, và nâng `pg_pool_max_connections` hợp lý / tách pool background workers.
5. **Loại bỏ `CompressionLayer` khỏi `/events` SSE**, gộp/minify 20 CSS thành 1–2 file bundle, và chỉ nhúng tập icon thực sự dùng thay vì 4,187 Tabler icons (`front-ui/src/icons/generated.rs`), bật `wasm-opt` trong `Trunk.toml`.

### P2 — Database Indexes, SQL Compilation & Frontend Responsiveness
1. **Migration bổ sung Index PostgreSQL**: 40+ missing FK indexes trong `core`, partial index `(id) INCLUDE ("publicKey") WHERE "revokedAt" IS NULL`, partial pending index trên `deferredWorkspaceOperation`, index `(type, value)` trên `appToken`, index `fieldMetadataOption("fieldMetadataId")`, và partial workspace indexes `WHERE "deletedAt" IS NULL`.
2. **Refactor `query/compile.rs` & `metadata/api/selection.rs`**: Thay linear `.iter().find()` trên 4,063 tuples bằng `phf::Map` (compile-time perfect hash) + thêm recursion depth limit; bỏ `Vec<char>` SQL compiler và truyền array bind (`= ANY($1)`) cho `:...ids` để tái sử dụng query plan.
3. **Loại bỏ Frontend Leaks & Waterfalls**: Dừng `Toast` 60 Hz timer khi idle/paused; lazy-mount `<Portal>` và global listeners trên `Dialog`/`Popover`/`Menu`/`Select`/`Tooltip`; chỉ chạy `CommandMenu` serialization khi menu đang mở hoặc search trigger; cache `Intl.DateTimeFormat` / format nhanh UTC; chạy `try_join!` song song cho auth/user/views/settings counts.

### P3 — Structural Port Cleanup & Binary Footprint
1. Gỡ bỏ `features = ["preserve_order"]` ở `serde_json` nếu nghiệp vụ JSON không bắt buộc thứ tự key (hoặc chỉ bật ở những nơi cần parity test, **REQUIRES VERIFICATION** về parity assertions).
2. Typed structs thay `Vec<Value>` trong `front-core/metadata_store.rs` và query DTOs (`query-layer.md` phase 2).
3. Chuyển SSE + query normalization sang Web Worker (`gloo-worker` như kiến trúc đã định ở `rust/research/frontend-architecture.md`) và hoàn thiện graceful shutdown cho toàn bộ 6 background loops.

### P4 — Micro-optimizations & Build Polish
1. Gỡ trùng phiên bản crate trong `Cargo.lock` (22 crates: `getrandom` ×3, `thiserror` 1.x vs 2.x từ `gloo-net`, `hashbrown`, `rand`, `sha1/2`, `base64`, `socket2`, ...).
2. Giảm `tokio` features từ `"full"` xuống tập thực sự cần; tách crate `test_support` nếu còn lẫn dependencies; đặt `Cache-Control` đúng cho `/index.html` (`no-cache`) vs hashed assets (`immutable`).

---

## 5. Quick Wins vs High-ROI Refactorings

| Nhóm | Hạng mục cụ thể | Effort ước lượng (tĩnh) | Tác động kỳ vọng *(REQUIRES RUNTIME VERIFICATION)* |
| --- | --- | --- | --- |
| **Quick Win** | Sửa `AddQueryToEventStream Ok(true)` không tăng `revision` (`record_index.rs:2532`) | Rất nhỏ (1–5 dòng) | Cắt ngay 50% số lượng `FindMany` + `Aggregate` khi mở trang |
| **Quick Win** | Sửa SQL bind `$2` (`runner.rs:2823`), filter `workspaceId` ở `roleTarget` (`handlers.rs:2023`), nối `SecureHttpClient` webhook | Nhỏ (< 50 dòng mỗi chỗ) | Vá lỗi runtime crash, rò rỉ dữ liệu liên tenant, lỗ hổng SSRF |
| **Quick Win** | Dùng `AppState.redis` kiểu `ConnectionManager` thay `get_multiplexed_async_connection().await` mỗi req | Nhỏ | Loại bỏ chi phí tạo TCP/multiplexed connection mỗi HTTP `/graphql` & `/rest` |
| **Quick Win** | Bỏ `CompressionLayer` khỏi SSE, bật `wasm-opt` + gộp 20 CSS, sửa `frontend_response` cache header `/index.html` | Nhỏ–Trung bình | Giảm FCP, bỏ chặn render 20 round-trip CSS, sửa streaming SSE & caching SPA |
| **High-ROI Refactor** | Chuyển `MetadataCache` & `PermissionsContext` sang `Arc<...>` immutable snapshots | Lớn (đa module backend) | Đánh thẳng vào **71.2% CPU (`allocatorAndMemory` + `lockWait`)** |
| **High-ROI Refactor** | Bỏ 9-way `UNION ALL` trên mỗi request ở `workspace_cache.rs` -> event/version invalidation | Trung bình–Lớn | Cắt hẳn 1 query SQL đa bảng nặng trên mọi request `/graphql` & `/rest` |
| **High-ROI Refactor** | Rewrite `record_index.rs` virtual grid + `icons/generated.rs` SVG pruning | Trung bình–Lớn | Cắt long tasks 259ms/192ms, giảm DOM >4–8x, giảm WASM từ 5.0 MiB xuống nhỏ hơn đáng kể |
| **High-ROI Refactor** | Typed DTOs bỏ `serde_json::Value` & `preserve_order`, `query/compile.rs` array bind, batch DB migrations/indexes | Lớn | Tận dụng được monomorphization & zero-copy của Rust như mục tiêu ban đầu |

---

## 6. Runtime Verification, Profiling & Benchmarking Plan (`REQUIRES RUNTIME VERIFICATION`)

*Do audit thực hiện ở chế độ STRICT READ-ONLY STATIC ANALYSIS, mọi tác động hiệu năng sau khi sửa bắt buộc phải kiểm chứng bằng thực nghiệm ngoài môi trường audit:*

1. **Micro-benchmark trước/sau trên `nudge-server` (trình biên dịch release)**:
   - Tái chạy kịch bản `rust/parity/performance/query-port-after-row-json.json` (`2,001` people và mở rộng lên `100,000` people) đo seq `p50`/`p95`/`p99` và 8/32 concurrent RPS cho: `fixed_typename`, `fixed_core_current_user`, `find_page1`, `find_large_page`, `find_deep_page`, `find_filtered`.
   - Kiểm chứng phân bổ CPU (`sample` / `cargo flamegraph` / `perf`): xác nhận tỷ lệ `allocatorAndMemory` (hiện `47.6%`) và `lockWait` (hiện `23.6%`) giảm mạnh sau refactor `Arc` + `ConnectionManager` + bỏ `UNION ALL`.
2. **PostgreSQL Query Plan & Pool Telemetry**:
   - Bật `pg_stat_statements` + chạy `EXPLAIN (ANALYZE, BUFFERS)` trên bộ query thật: `resolve_workspace_entry`, `public_key_for_kid`, `workspace_member_rows`, `find_many` + `record_aggregates`, `deferredWorkspaceOperation` poll, và export keyset/offset pages.
   - Đo wait-time acquire connection từ `PgPool` dưới tải kết hợp HTTP + webhook + deferred migration workers.
3. **Frontend & Browser Tracing (6x CPU Throttle, `1440x757`)**:
   - Tái chạy bộ đo `grid-people-port-t6-after.json` (Chrome DevTools Performance + Network + Coverage): xác nhận không còn duplicate `FindManyPeople`/`AggregatePeople`, đếm lại số `script`/`style` requests (từ 20 CSS xuống ≤ 2), kiểm tra kích thước `.wasm` sau `wasm-opt` + icon tree-shaking (từ `5.0 MiB`), kiểm tra long tasks (`< 50 ms`) và Chrome idle CPU khi tab mở nhưng không tương tác (xác nhận tắt `Toast` 60 Hz polling & closed overlay timers).
4. **Regression & Security Verification**:
   - Integration tests xác minh cross-tenant isolation ở `workspace_member_rows` (`roleTarget`), SSRF block đối với internal IPs ở webhook (`127.0.0.1`, `169.254.169.254`), refresh token race dưới concurrent `renew_token`, rollback an toàn của `REBUILD_OBJECT`, và parity JSON key ordering nếu tắt `serde_json/preserve_order`.

---

## 7. Final Architectural Verdict

Nudge hiện tại **chưa phải là một "Super Lightweight, Ultra-Fast CRM"** theo kiến trúc Rust đúng nghĩa, dù đã có nền móng router/SQLx tốt ở các endpoint đơn giản. Nguyên nhân lớn nhất không nằm ở việc thiếu vài vi tối ưu nhỏ lẻ mà ở **4 nút thắt kiến trúc mang tư duy TypeScript sang Rust**:
1. Giữ nguyên cấu trúc dynamic JSON + clone toàn đồ thị metadata/permission qua `std::sync::Mutex` trên từng request.
2. Thực hiện thừa I/O lặp lại trên critical path (9-way `UNION ALL` mỗi request, Redis TCP conn mới mỗi request, uncached `signingKey`, N+1 queries).
3. Chưa đầu tư đúng mức cho **Shared Immutable State (`Arc`)**, **Prepared-Plan SQL**, và **PostgreSQL Indexing**.
4. Frontend WASM đang gánh toàn bộ `4,187` SVGs + `20` CSS blocking + `Value::clone()` trên 240 DOM rows + bug double-fetch + timers/listeners rò rỉ.

Nếu xử lý đúng theo thứ tự **`P0` (Correctness/Security + Quick Wins) -> `P1` (Arc Zero-Clone + Connection Reuse + Frontend Double-Fetch/Virtual Grid/Icon Pruning) -> `P2` (PG Indexes + SQL Plan + Selection PHF)**, hệ thống có đủ dư địa kiến trúc để đạt tốc độ vượt trội đúng kỳ vọng ban đầu của một Rust CRM.
