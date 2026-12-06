# Frontend WASM, Leptos UI, Network Waterfalls & Asset Bundle Audit

> Áp dụng cho các crates: `front-app`, `front-core`, `front-ui`.
> Bằng chứng đo đạc tham chiếu: [`rust/parity/performance/grid-people-port-t6-after.json`](../../rust/parity/performance/grid-people-port-t6-after.json) (6x CPU throttle, viewport `1440x757`, route `/objects/people`) và kích thước binary `rust/crates/front-app/dist/`.

---

## Finding F-01 — `AddQueryToEventStream Ok(true)` Bắn Đúp Mọi Lần Tải Trang `/objects/:plural` `[MUST FIX IMMEDIATELY]`
- **Category**: `A. Static-Confirmed Issue` (Confirmed Double-Fetch Bug)
- **Severity**: `Critical`
- **Confidence**: `High` (xác nhận cả code lẫn JSON trace)
- **Affected Files**:
  - `rust/crates/front-app/src/record_index.rs:2515-2537`
  - `rust/parity/performance/grid-people-port-t6-after.json`
- **Code Evidence**:
  - Hàm `register_event_query` nhận phản hồi `Ok(true)` từ mutation `AddQueryToEventStream` (vốn chỉ báo là query ID đã được đăng ký thành công lên SSE stream) nhưng lại **tăng biến reactive `revision` (`record_index.rs:2532`)** -> kích hoạt re-run effect fetch lại danh sách record + aggregates!
  - JSON trace thực tế trong `grid-people-port-t6-after.json` chứng minh chính xác hiệu ứng này:
    - `offsetMs 539`: bắn `FindManyPeople` + `AggregatePeople` lần 1.
    - `offsetMs 668`: `onEventSubscription`.
    - `offsetMs 743`: `AddQueryToEventStream`.
    - `offsetMs 758`: **bắn lại `FindManyPeople` + `AggregatePeople` lần 2** ngay lập tức!
- **Why It Matters in Production**: Nhân đôi tải mạng, tải WASM JSON parse, tải PG/Redis backend và tái render toàn bộ DOM bảng đúng lúc người dùng vừa mở view!
- **Recommended Fix**: Không tăng `revision` khi `register_event_query` trả về `Ok(true)`; chỉ invalidate `revision` khi SSE stream thực sự đẩy về event thay đổi dữ liệu hoặc server trả tín hiệu stale.
- **Verification Needed**: `REQUIRES RUNTIME VERIFICATION` (chụp lại network trace `/objects/people`, tổng request lúc initialLoad phải giảm ít nhất 2 cặp GraphQL dư).

---

## Finding F-02 — Virtual Grid Giả Tạo: Mount Cố Định 240 Rows × All Columns + Per-Cell `.clone()` + Layout Thrash + Footer Full Clone `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `D. Architectural Issue`
- **Severity**: `Critical`
- **Confidence**: `High` (xác nhận bởi trace `longTasks: [259, 192, 55] ms`, `maxFrameMs: 433.3 ms`)
- **Affected Files**:
  - `rust/crates/front-app/src/record_index.rs:169-170, 336-356, 628-650, 1913-1923, 4165-4175`
  - `rust/crates/front-app/src/record_aggregates.rs:567`
- **Code Evidence**:
  - `record_index.rs:169-170`: Hardcode `ROW_SLOT_COUNT = 240`, `OVERSCAN_ROWS = 160`, và `virtual_range` bỏ qua `viewport_height` thực tế! Trên viewport `1440x757` (chỉ thấy ~18–22 dòng), DOM thực tế ở `grid-people-port-t6-after.json` bị ép mount **`rowElements: 243`, `cellElements: 2171`**, sinh `meanFrameMs: 19.12`, `maxFrameMs: 433.3`, `longTasks: [259, 192, 55]`!
  - Trong vòng lặp render ô (`1913-1923`, `4165-4175`), code `.clone()` toàn bộ `record` JSON object + `field` metadata **cho từng ô một** (`240 * N_cols` lần clone!).
  - Dùng `format!("{state:?}")` chứa `revision` làm key cho `<Menu>`, buộc phá hủy và mount lại `<Menu>` DOM ở mọi lần tăng `revision`.
  - `layout_seams` (`628-650`) đọc-rồi-ghi DOM geometry trong vòng lặp gây forced synchronous layout / reflow thrashing.
  - `record_aggregates.rs:567`: Clone toàn bộ `records` vector bên trong footer của **từng cột**.
- **Why It Happens**: Thiết kế port kiểu React array `.map()` + overscan khổng lồ để né tính chính xác vị trí scroll, nhưng không dùng React memoization mà dùng `Value::clone()` trực tiếp trong Leptos signals.
- **Recommended Fix**:
  1. Tính dynamic `start_idx..end_idx` dựa vào `scroll_top / ROW_HEIGHT` và `viewport_height` (overscan chỉ ~6–12 rows, tổng mounted rows ~30–40 thay vì 240 -> giảm ~6–8x DOM nodes!).
  2. Bọc mỗi record trong `Arc<Record>` hoặc lưu vào reactive Arena/Store; cell chỉ đọc khóa & field cụ thể bằng `Memo`/reference, bỏ toàn bộ `record.clone()` & `field.clone()` per-cell.
  3. Gỡ `revision` khỏi key của `<Menu>`; tách phase đọc layout (`getBoundingClientRect`) ra trước phase ghi CSS (`batch read -> batch write`); truyền `&[Record]` hoặc aggregate pre-computed cho `record_aggregates.rs`.
- **Verification Needed**: `REQUIRES RUNTIME VERIFICATION` (re-run benchmark `grid-people-port-t6-after` kiểm tra `rowElements`, `cellElements`, và `longTasks < 50 ms`).

---

## Finding F-03 — Bundle WASM Nặng `5,206,788` Bytes (~5.0 MiB): 4,187 Tabler SVGs Un-DCE-able + Custom SVGs + Base64 Images + Thiếu `wasm-opt` `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `D. Architectural Issue`
- **Severity**: `Critical`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/front-ui/src/icons/generated.rs` (`2,029,059` B, `34,138` dòng)
  - `rust/crates/front-ui/src/icons/custom.rs` (`132,251` B)
  - `rust/crates/front-ui/src/icons.rs` (`&ICON_DEFS` binary search)
  - `rust/crates/front-ui/src/tokens/generated.rs` (`168,906` B)
  - `rust/crates/front-app/src/app.rs` (gắn route `/gallery` từ `front_ui::gallery`)
  - `rust/crates/front-app/Trunk.toml`, `rust/Cargo.toml:62-66`
  - `rust/crates/front-app/dist/nudge-front-app-1beb55917551138f_bg.wasm` (`5,206,788` B)
- **Code Evidence**:
  - `front-app` từng nặng `3,473,702` B ngày 30/11 (`rust/PERFORMANCE.md:95`), nay đã tăng lên **`5,206,788` B** (cộng thêm `80,537` B JS glue).
  - `front-ui/src/icons/generated.rs` chứa **4,187 SVG icons** nối vào static slice `ICON_DEFS` để tra bằng tên chuỗi động (`&str`). Vì cả 4,187 chuỗi nằm trong static lookup table reachable ở runtime, `opt-level = "z"` và `lto = true` **không thể Dead-Code Eliminate** bất kỳ SVG nào!
  - `tokens/generated.rs` nhúng thêm `--t-background-noisy` dạng base64 PNG (`13,028` B) & JPEG (`34,894` B).
  - `Trunk.toml` không cấu hình `wasm-opt` pass hậu kỳ để thu gọn WASM bytecode thêm 15–30%.
  - `app.rs` vẫn đưa UI gallery (`front-ui/src/gallery.rs`) vào bundle chung.
- **Recommended Fix**:
  1. Đổi kiến trúc Icon: dùng SVG `<use href="/assets/icons.svg#icon-name">` sprite sheet được cache ở HTTP/CDN hoặc build codegen chỉ giữ tập icon dùng thực trong CRM (~100–200 icon), loại 4,000 icon thừa khỏi WASM binary!
  2. Chuyển background noise image sang file `.png`/`.webp` tĩnh hoặc CSS thuần; feature-gate `/gallery` (`#[cfg(feature = "gallery")]`) khỏi production build; thêm `data-wasm-opt = "z"` trong `index.html` / `Trunk.toml`; tắt `serde_json/preserve_order` để không kéo `IndexMap` vào WASM.
- **Verification Needed**: `REQUIRES RUNTIME VERIFICATION` (đo lại dung lượng `.wasm` raw + brotli và thời gian `Wasm.instantiate` sau build).

---

## Finding F-04 — 20 Render-Blocking CSS Files (`414,875` B) & Hardcoded Localhost Preconnect `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/front-app/index.html:82-102`
  - `rust/crates/front-app/dist/index.html`
- **Code Evidence**: `index.html:82-102` khai báo tới **20 thẻ `<link rel="stylesheet">` riêng lẻ** (gồm `tokens-light.css`, `tokens-dark.css`, `primitives.css`, `animations.css`, `style.css`, v.v., tổng `414,875` B trong `dist/`) chặn hoàn toàn First Contentful Paint cho tới khi cả 20 asset xong, kèm thẻ `<link rel="preconnect" href="http://127.0.0.1:3000">` cứng ở bản deploy.
- **Recommended Fix**: Dùng Trunk SCSS/CSS bundler hoặc pre-build step gộp và minify 20 CSS thành 1 CSS bundle duy nhất có hash (chỉ load `tokens-dark.css` theo theme hoặc CSS variables dùng chung), xóa `127.0.0.1:3000` khỏi `index.html`.

---

## Finding F-05 — Idle CPU Drain & Main-Thread Leaks: 60 Hz Toast Loop, Closed Overlays, Per-Keydown CommandMenu & Per-Cell `Intl` FFI `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/front-ui/src/components/toast.rs:204-215`
  - `rust/crates/front-ui/src/components/{dialog,popover,menu,select,tooltip}.rs`
  - `rust/crates/front-app/src/command_menu.rs:708-769`
  - `rust/crates/front-core/src/date_format.rs:68-101, 200-214`
  - `rust/crates/front-app/src/dashboard.rs:2983-3011`
- **Code Evidence**:
  - `toast.rs:204-215`: Chạy `Interval` **60 Hz (`16 ms`) liên tục**, kể cả khi toast đang paused hoặc không cần đếm animation frame thủ công!
  - `dialog.rs`, `popover.rs`, `menu.rs`: Khởi tạo closing timer ngay khi vừa mount ở trạng thái đóng; `popover`, `select`, `tooltip`, `menu` đăng ký global `window`/`document` event listeners và dựng `<Portal>` ngay cả khi đang đóng!
  - `command_menu.rs:708-769`: Trên **mọi sự kiện phím bấm global** (ngay cả khi CommandMenu đang đóng), chạy `serde_json::to_value(object)` + `flag_map()` + kiểm tra availability!
  - `date_format.rs:68-101, 200-214`: Mỗi ô kiểu `DATE_TIME` gọi qua ranh giới JS-WASM `Intl.DateTimeFormat.formatToParts` **2 lần**.
  - `dashboard.rs:2983-3011`: Reactive closure phá hủy và dựng lại **300+ overlay cells** khi layout state cập nhật.
- **Recommended Fix**:
  - Thay `16 ms` Toast loop bằng 1-shot `Timeout` cho auto-dismiss + CSS animation cho progress bar.
  - Bọc `<Show when=move || open.get()>` quanh `<Portal>` và đăng ký listener trong `Effect` chỉ lúc `open == true`, cleanup qua `on_cleanup`.
  - Ở `command_menu.rs`, bỏ qua hoàn toàn serialization/evaluation nếu `!open.get_untracked()` và không phải tổ hợp shortcut mở menu (`Cmd+K`/`Ctrl+K`).
  - Cache singleton JS `Intl.DateTimeFormat` theo `(locale, timeZone)` hoặc format timestamp bằng crate thuần Rust (`chrono`/`jiff`) để loại bỏ FFI per-cell.
  - Ở `dashboard.rs`, render lưới tĩnh 1 lần và update class highlight qua reactive attributes.

---

## Finding F-06 — Sequential Network Waterfalls, Spin-Poll 10 ms, Route Re-Fetch & Thiếu Web Worker `[MUST REFACTOR]`
- **Category**: `A. Static-Confirmed Issue` + `B. Probable Performance Bottleneck` + `D. Architectural Issue`
- **Severity**: `High`
- **Confidence**: `High`
- **Affected Files**:
  - `rust/crates/front-app/src/{records.rs:162-246, head.rs:135-149, app.rs:195-231, layout.rs:534-542,937-966, settings.rs:1898-1984, pages.rs:80-200, dashboard.rs:3848-3997, dashboard_widget_body.rs:156-211}`
  - `rust/crates/front-core/src/metadata_store.rs:80-87`
  - Tham chiếu thiết kế kiến trúc: `rust/research/frontend-architecture.md:632-679`
- **Code Evidence**:
  - `grid-people-port-t6-after.json` ghi nhận **14 requests** lúc load `/objects/people` (trong đó lúc `334 ms` có `query`, `PublicWorkspaceData`, duplicate `query`, `query`; sau đó `442–464`: `FindAllViews`, `FindFieldsWidgetViews`, `FindTableWidgetViews`).
  - `WorkspaceMetadata::load` (`records.rs`), auth/head/layout, `settings.rs` Data Model (bắn tuần tự N request count cho từng object), `dashboard.rs` & Kanban widget chạy chuỗi `.await` tuần tự + các vòng lặp spin-poll `10 ms`. `WorkspaceLogoEffect` refetch `PublicWorkspaceData` ở mỗi lần chuyển route.
  - `front-core/src/metadata_store.rs:80-87` lưu 25 entity metadata collections dạng `Vec<serde_json::Value>`.
  - **Sai lệch so với bản thiết kế nội bộ**: Tài liệu [`rust/research/frontend-architecture.md:632-679`](../../rust/research/frontend-architecture.md) đã thiết kế dùng Web Worker (`gloo-worker` 0.7) để xử lý SSE stream + query normalization ngoài main thread và phục vụ asset với HTTP/2 + Brotli — nhưng code thực tế hiện nay **chưa có Web Worker nào**.
- **Recommended Fix**:
  - Gom các call khởi tạo (`currentUser`, `PublicWorkspaceData`, `WorkspaceMetadata`, views) thành `futures::join!` song song (hoặc 1 batch GraphQL query), memoize `PublicWorkspaceData` ở cấp App thay vì Effect theo route, gộp query đếm record ở Settings thành 1 batch query.
  - Chuẩn hóa `MetadataEntityState` thành typed structs trong `front-core` và từng bước đưa SSE + JSON normalization vào Web Worker như tài liệu kiến trúc đề xuất.
