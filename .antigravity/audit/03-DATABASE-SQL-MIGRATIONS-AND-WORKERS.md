# Database Performance, Workspace Migrations, Validation, Files & Background Workers Audit

> Quy ước bằng chứng: **A** = Static-Confirmed Issue · **B** = Probable Performance Bottleneck · **C** = Potential Performance Risk · **D** = Architectural Issue · **E** = Code Quality Issue.
> Nhãn hành động: **`[MUST REFACTOR]`** · **`[MUST FIX IMMEDIATELY]`** · **`[SHOULD REFACTOR]`**.

---

## Phần I: PostgreSQL Schema & Missing Indexes (`migrations/core/*.sql`)

### Finding D-01 — Thiếu >40 Foreign Key Indexes & Thiếu Partial / Composite Indexes Cho Các Hot Queries `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `C. Potential Performance Risk`
- **Severity**: `Critical`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/migrations/core/20260101000100_core_baseline.sql`
  - Các caller tương ứng: `runner.rs:2526`, `deferred.rs:371, 3078`, `signing_keys.rs:65-75`, `handlers.rs:2023`
- **Code Evidence**:
  1. **40+ cột FK chưa có index** trong schema `core` (gây Sequential Scan khi `JOIN`, lọc theo parent, hoặc `ON DELETE CASCADE`).
  2. **`core."fieldMetadataOption"("fieldMetadataId")` không có index** (`workspace_migrations/runner.rs:2526` truy vấn trực tiếp theo cột này).
  3. **`core."deferredWorkspaceOperation"` thiếu leading `status` / partial pending-in-progress index** (`deferred.rs:3078` polling queue liên tục).
  4. **`core."appToken"` thiếu index `(type, value)` và index expiry** phục vụ xác thực/dọn `REFRESH_TOKEN`.
  5. **`core."signingKey"` thiếu covering partial index** `(id) INCLUDE ("publicKey") WHERE "revokedAt" IS NULL` phục vụ `public_key_for_kid`.
  6. **12+ bảng có cột soft-delete `"deletedAt"` thiếu partial index `WHERE "deletedAt" IS NULL`**.
  7. **`deferred.rs:371` ép kiểu `core."application"."universalIdentifier"::text = \$2`**: Phá vỡ khả năng sử dụng B-tree index trên cột `universalIdentifier`.
  - *Bằng chứng tham chiếu sẵn có*: [`rust/PERFORMANCE.md:120-135`](../../rust/PERFORMANCE.md) đã kiểm chứng trên bảng 100k `person` rằng `ORDER BY createdAt DESC, id ASC LIMIT 60` tốn `9.543 ms` (`Seq Scan + top-N heapsort`) khi chưa có partial index và rớt xuống `0.023 ms` (`Index Only Scan`) sau khi thêm partial index `(createdAt DESC, id ASC) WHERE deletedAt IS NULL`. Còn tìm `%Dup% ILIKE` trên 3 field tốn `28.293 ms` và `count(*)` tốn `7.045 ms`.
- **Recommended Fix**:
  - Tạo migration mới (chạy `CREATE INDEX CONCURRENTLY` cho production) bổ sung toàn bộ FK indexes, partial covering indexes (`signingKey`, `deferredWorkspaceOperation`, `deletedAt IS NULL`), index `appToken (type, value)`, `fieldMetadataOption ("fieldMetadataId")`, và sửa `deferred.rs:371` truyền đúng kiểu `Uuid` thay vì cast `::text`.
  - Đối với `ILIKE` search & `count(*)` trên workspace tables lớn: đánh giá `pg_trgm` GIN index hoặc tận dụng `searchVector` (TSVECTOR) sẵn có; cân nhắc cursor/estimated count khi bảng lớn.
- **Verification Needed**: `REQUIRES RUNTIME VERIFICATION` (`EXPLAIN (ANALYZE, BUFFERS)` sau khi tạo index trên dữ liệu kích thước production).

---

## Phần II: Workspace Migrations & Deferred Operations

### Finding D-02 — SQL Bind Lệch Tham Số trong `apply_option_update` & Universal UUID Bị Gán Nhầm Vào FK `[MUST FIX IMMEDIATELY]`
- **Category**: `A. Static-Confirmed Issue` (Critical Correctness / Data Corruption Bugs)
- **Severity**: `Critical`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/workspace_migrations/runner.rs:322-334, 1709-1752, 2823-2840`
- **Code Evidence**:
  - `apply_option_update` (`runner.rs:2823-2840`): Câu SQL chứa `COALESCE(\$3..\$7)` (bỏ qua placeholder `\$2`) nhưng code chỉ thực hiện 6 `.bind()` (`\$1..\$6`) -> **chắc chắn lỗi bind tham số SQL tại runtime** khi chạy option update!
  - `apply_field_update` (`runner.rs:1735-1750`): Gán thẳng `universalIdentifier` UUID vào các cột FK `"relationTarget*Id"` thay vì resolve sang primary key nội bộ của object/field đích.
  - `run_workspace_migration` (`runner.rs:324-334`): Gọi invalidate cache **trước khi** tăng `"metadataVersion"` nằm ngoài transaction, mở cửa sổ race condition cho request khác đọc và cache lại dữ liệu metadata cũ gắn version mới!
- **Recommended Fix**: Sửa lại thứ tự placeholder `$1..$6`, map universal ID -> local metadata ID trước khi ghi FK, và đảo thứ tự: `COMMIT` txn cập nhật `metadataVersion` xong mới xóa cache (kèm broadcast Redis/LISTEN để các instance khác xóa theo).

### Finding D-03 — `execute_rebuild_object` Chạy Ngoài Transaction & Làm Rơi Cột; `statement_timeout` Rò Rỉ Vào Pool `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` (Critical Data Loss + Pool Contamination Bug)
- **Severity**: `Critical`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/workspace_migrations/deferred.rs:183-236, 419-443, 689-795`
  - `rust/crates/server/src/workspace_migrations/worker.rs:29-36`
- **Code Evidence**:
  - `execute_rebuild_object` (`deferred.rs:689-738`): Thực thi tuần tự `RENAME` -> `CREATE` -> `INSERT` -> `DROP CASCADE` **không nằm trong 1 database transaction**. Hơn nữa `regenerated_column_definitions` làm rơi các cột quan hệ (`relation_type`, `morph_id`) và `searchVector`. Nếu lỗi giữa chừng hoặc mất điện, bảng gốc đã bị rename/drop dở dang -> **nguy cơ mất/hỏng dữ liệu schema workspace**.
  - `execute` (`deferred.rs:421-442`): Chạy `SET statement_timeout = '3600000ms'` (1 giờ!) trên connection lấy từ `PgPool`; nếu task bị cancel hoặc return sớm qua `?` khi drop, connection trả về pool vẫn mang timeout 1 tiếng cho các HTTP request về sau!
  - Batch claim (`deferred.rs:184-191`): Claim tối đa 10 dòng sang `IN_PROGRESS` một lượt nhưng dừng ngay ở lỗi đầu tiên, bỏ kẹt 1..9 dòng còn lại mãi ở trạng thái `IN_PROGRESS`.
  - `worker.rs:29-36`: `spawn_deferred_worker` đánh rơi handle shutdown khi spawn.
- **Recommended Fix**:
  1. Bọc toàn bộ `execute_rebuild_object` trong `pool.begin()` txn, kiểm tra đầy đủ mọi cột gồm relation, morph và `searchVector` trước khi switch/drop bảng cũ.
  2. Dùng `SET LOCAL statement_timeout = '...'` bên trong transaction (tự động khôi phục khi commit/rollback) hoặc dành riêng dedicated connection ngoài pool HTTP.
  3. Claim từng job bằng `FOR UPDATE SKIP LOCKED` hoặc chuyển toàn bộ phần chưa chạy về `PENDING` trong `Drop` guard / error handler; gắn `CancellationToken` cho worker.

---

## Phần III: Validation & File Storage (`validation/*`, `file/*`)

### Finding D-04 — Validation Rules: Deep-Clone Toàn Bộ Record + Relations O(R×M) & Re-parse AST `[SHOULD REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck`
- **Severity**: `Medium–High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/validation/rules.rs:78-93`
  - `rust/crates/server/src/validation/values.rs:39-66`
- **Code Evidence**:
  - `rules.rs:78-93`: Deep-clone đầy đủ record kèm các relations liên quan cho **mỗi cặp `(record, validation_rule)`** (`O(R * M)`) và re-parse biểu thức validation trên mỗi lần mutate.
  - `values.rs:39-66`: Hàm `object_entries` cho composite validators deep-clone nguyên cây JSON `Value`.
- **Recommended Fix**: Lưu AST đã biên dịch trên `FlatValidationRule` (wrapped `Arc`), đổi hàm đánh giá sang đọc qua immutable reference `&Value` / trait mượn trường trực tiếp không `.clone()` JSON.

### Finding D-05 — Blocking `std::fs` trên Tokio, S3 Client Rebuild Mỗi Call + Triple Buffer 8 MiB, Cleanup Quét File Vĩnh Viễn `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/file/drivers/local.rs:57-65, 244-279, 487-491`
  - `rust/crates/server/src/file/drivers/s3.rs:266-271, 436, 719-749`
  - `rust/crates/server/src/file/upload.rs:245-304, 1736-1810`
- **Code Evidence**:
  - `local.rs`: Dùng I/O đồng bộ `std::fs` trực tiếp trong hàm `async` (block Tokio thread), và thực hiện `Drop` xóa file đồng bộ.
  - `s3.rs`: Dựng lại cấu hình AWS S3 client từ 8–9 biến môi trường ở **mỗi lần gọi** (vừa tốn chi phí, vừa làm mất cờ `supports_conditional_copy` giữa các lần gọi), và triple-allocate buffer `8 MiB` khi upload/đọc.
  - `upload.rs:1736-1810`: Vòng lặp cleanup hàng giờ quét lại 200 bản ghi permanent prefix `files-field/%` liên tục mãi mãi, kèm N+1 queries vào `core.application`.
- **Recommended Fix**:
  - Lưu `Arc<StorageDriver>` / S3 `Client` đã khởi tạo 1 lần trong `AppState`; dùng `tokio::fs` cho local driver và truyền zero-copy `bytes::Bytes` chunk thay vì copy 8 MiB qua lại; lọc chính xác bảng/cột upload tạm đã hết hạn (`expires_at < NOW()`) trong cleanup loop.

---

## Phần IV: Background Jobs, Event Stream, Webhooks, Workflows & Shutdown

### Finding D-06 — Webhook SSRF Bypass + Bỏ Retry 5xx + 4 Poll Loops Mồ Côi `[MUST FIX IMMEDIATELY]`
- **Category**: `A. Static-Confirmed Issue` (Critical Security & Reliability Bug)
- **Severity**: `Critical`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/webhook/sender.rs:20-25`
  - `rust/crates/server/src/webhook/service.rs:203, 425-443, 552`
- **Code Evidence**:
  - `sender.rs:20-25`: `default_webhook_client()` tạo `reqwest::Client` thông thường, **bypass hoàn toàn module `secure_http`** (SSRF policy/resolver/IP-range block). Cho phép user cài webhook URL trỏ vào `127.0.0.1`, `169.254.169.254` (cloud metadata) hoặc mạng nội bộ!
  - `service.rs:425-443`: Khi gặp HTTP 5xx hoặc transport failure, handler đánh dấu trạng thái kết thúc `"rejected"` ngay lập tức thay vì gọi `retry_claimed`.
  - Bốn vòng lặp polling chạy nền không tích hợp shutdown signal.
- **Recommended Fix**: Bắt buộc mọi outbound webhook request đi qua `SecureHttpClient` sẵn có ở `crate::secure_http`; route lỗi mạng & HTTP `5xx`/`429` vào `retry_claimed` với exponential backoff; gắn `CancellationToken`.

### Finding D-07 — `events/registry.rs`: Global `std::sync::Mutex` Scan O(Total Streams) & Unbounded Channels `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `C. Potential Performance Risk`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/events/registry.rs:132, 187-195, 403-518`
- **Code Evidence**:
  - Khóa 1 `std::sync::Mutex` toàn cục trong lúc duyệt tuyến tính `O(total_streams + S_ws * E * Q)` các subscription/query, thực hiện deep-clone event cho từng stream và đẩy qua `mpsc::unbounded_channel` (nguy cơ OOM nếu SSE client đọc chậm).
- **Recommended Fix**: Phân mảnh theo `workspace_id` bằng `DashMap<Uuid, WorkspaceStreams>`; chia sẻ payload bằng `Arc<RecordBroadcastEvent>`; chuyển sang bounded `mpsc::channel` (`try_send` drop/disconnect slow consumers thay vì tràn RAM).

### Finding D-08 — Workflow Condition Tokenizer Panic UTF-8 & 7× Tokenize / 2× Parse Lặp Lại `[MUST FIX / REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` (Crash / DoS Bug + Wasted CPU)
- **Severity**: `Critical` (UTF-8 panic) / `Medium` (Perf)
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/workflow/expression/tokenizer.rs:110-135`
  - `rust/crates/server/src/workflow/condition.rs:417-492`
- **Code Evidence**:
  - `tokenizer.rs:110-135`: Truy cập byte-index trực tiếp trên `&str` ngoài dấu ngoặc kép -> **panic ngay lập tức** khi biểu thức chứa ký tự UTF-8 multi-byte (ví dụ tiếng Việt có dấu!).
  - `condition.rs:417-492`: Mỗi batch trigger thực hiện tới **7 lần tokenize**, **2 lần parse AST**, và **2 lần dummy evaluate**, không có cache AST và không giới hạn độ sâu parser.
- **Recommended Fix**: Đổi sang `.char_indices()` an toàn UTF-8 + giới hạn parser depth; gom logic kiểm tra thành 1 lần parse/AST cache duy nhất cho batch condition.

### Finding D-09 — Thiếu Graceful Shutdown Trên 5/6 Background Loops (`main.rs`) `[MUST FIX]`
- **Category**: `A. Static-Confirmed Issue`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/server/src/main.rs:43-93`
  - `rust/crates/server/src/workspace_migrations/worker.rs:29-36`
  - `rust/crates/server/src/email/worker.rs:115-230`
  - `rust/crates/server/src/webhook/service.rs`, `auth/session.rs`, `file/upload.rs`, workflow reconciler
- **Code Evidence**: `main.rs:43-93` chỉ gọi `email::worker::shutdown().await` khi nhận Ctrl+C/SIGTERM. Toàn bộ các worker nền còn lại (`webhook`, `workflow`, `auth::session::cleanup_loop`, `file::upload::cleanup_loop`, `deferred_worker`) bị kill đột ngột khi process thoát giữa chừng (có thể bỏ kẹt job `IN_PROGRESS` hoặc mất connection cleanup).
- **Recommended Fix**: Dùng một `tokio_util::sync::CancellationToken` gốc tại `main.rs`, truyền xuống mọi `spawn(...)` và dùng `JoinSet` / `tokio::time::timeout` chờ các worker thoát sạch khi deploy/restart.
