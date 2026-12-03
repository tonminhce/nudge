# wasm clippy leg: three base-side errors blocking `feature/shell-cluster`

`cargo clippy -j 2 --target wasm32-unknown-unknown -p nudge-front-app --all-targets -- -D warnings`
fails on this branch, and every error is in a file this lane does not own and did not touch:

```sh
git diff --name-only HEAD -- rust/crates/front-ui rust/crates/front-core   # → empty (0 files)
```

Host clippy does not see them: the lints fire inside `#[cfg(target_arch = "wasm32")]` code, which the
host target compiles out. The same three sites are listed as pre-existing in the project notes
("clippy 1.98 flags pre-existing toast/overlay redundant_locals").

## 1. `crates/front-ui/src/components/toast.rs:196` and `:197` — `redundant_locals`

```
error: redundant redefinition of a binding `exiting`   --> toast.rs:196:9   (initially defined :163)
error: redundant redefinition of a binding `is_paused`  --> toast.rs:197:9   (initially defined :164)
```

Patch (delete the two aliases; the `async move` block at `:202` already captures the outer
`RwSignal`s, which are `Copy`):

```diff
     #[cfg(target_arch = "wasm32")]
     if let Some(on_dismiss) = on_dismiss {
-        let exiting = exiting;
-        let is_paused = is_paused;
         let duration = countdown_duration;
```

## 2. `crates/front-ui/src/components/overlay_support.rs:21` — `type_complexity`

```
error: very complex type used. Consider factoring parts into `type` definitions
  --> crates/front-ui/src/components/overlay_support.rs:21:30
```

The repo's existing idiom for this lint is the allow attribute (7 uses across `crates/`):

```diff
     static OVERLAY_STACK: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
+    #[allow(clippy::type_complexity)]
     static MODAL_BACKGROUND: RefCell<Vec<(u64, Vec<(Element, Option<String>, bool)>)>> =
         const { RefCell::new(Vec::new()) };
```

## 3. `crates/front-core/src/file_upload.rs:369` — `too_many_arguments` (8/7)

```
error: this function has too many arguments (8/7)
  --> crates/front-core/src/file_upload.rs:369:1
```

`upload_file_with_progress` is `#[cfg(target_arch = "wasm32")]`, so only the wasm leg sees it. The
repo already carries 35 `#[allow(clippy::too_many_arguments)]`:

```diff
 #[cfg(target_arch = "wasm32")]
+#[allow(clippy::too_many_arguments)]
 pub async fn upload_file_with_progress<C, F, G>(
```

## What the shell-cluster lane needs from this

Nothing in behaviour — the mount compiles and runs (the toast viewport measures at the reference's
`(1428,888,0,0)` node). Only the `-D warnings` leg is red, so either these three attributes land in
`front-ui`/`front-core`, or the batch gate runs the wasm clippy leg with those files exempted.
