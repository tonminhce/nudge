#![recursion_limit = "512"]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

mod app;
mod auth;
mod auth_pages;
mod command_menu;
mod dashboard;
mod dashboard_settings;
mod dashboard_widget_body;
mod file_field;
mod head;
mod hotkeys;
mod layout;
mod pages;
mod record_aggregates;
mod record_empty_state;
mod record_field_editor;
mod record_filters;
mod record_index;
mod record_merge;
mod record_order;
mod record_views;
mod records;
#[cfg(test)]
mod rendered_dom;
mod settings;
mod side_panel;
mod validation_rules;
mod view_query;

use app::App;

static STARTED: AtomicBool = AtomicBool::new(false);

fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    match root_element() {
        Some(root) => mount_to(root, App).forget(),
        None => mount_to_body(App),
    }
}

#[cfg(target_arch = "wasm32")]
fn root_element() -> Option<web_sys::HtmlElement> {
    use wasm_bindgen::JsCast;

    document()
        .get_element_by_id("root")
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
}

#[cfg(not(target_arch = "wasm32"))]
fn root_element() -> Option<web_sys::HtmlElement> {
    None
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn wasm_start() {
    install_panic_hook();
    start();
}

#[cfg(target_arch = "wasm32")]
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let message = format!("{info}");
        let global = js_sys::global().unchecked_into::<js_sys::Object>();
        let Ok(console) = js_sys::Reflect::get(&global, &JsValue::from_str("console")) else {
            return;
        };
        let Ok(error) = js_sys::Reflect::get(&console, &JsValue::from_str("error")) else {
            return;
        };
        let Ok(error) = error.dyn_into::<js_sys::Function>() else {
            return;
        };
        let _ = error.call1(&console, &JsValue::from_str(&message));
    }));
}

fn main() {
    start();
}

#[cfg(test)]
mod tests {
    #[test]
    fn upstream_motion_layer_is_bundled_with_reduced_motion() {
        let css = include_str!("../assets/animations.css");
        assert_eq!(css.matches("@keyframes").count(), 89);
        let upstream_blocks = [
            "emptyStateFadeIn-s15il85r",
            "gettingStartedStepPreviewFloatingCardIn-s159xoc4",
            "getting-started-step-card-draw-check-s5mpbjz",
            "animated-circle-loading-animatedCircleLoadingSpin-cetqbid",
            "onboardingConstructionSiteIn-s6posnc",
            "onboardingImportPreviewEventCardIn-sluobv2",
            "onboardingImportPreviewArrowIn-serq6ci",
            "onboardingPulsingLogo-s1dgxfx1",
            "settings-section-anchor-highlight-s1ys8sgj",
            "email-recipient-chip-flash-s9ont4e",
            "shimmer-wave-s1mdoo3h",
            "blink-s1wm3at",
            "calendarDayEnded-s12ixsm0",
            "animated-ease-in-animatedEaseInFadeIn-f5jqen4",
            "caret-blink-s1cz26c7",
            "caret-blink-s17varpd",
            "onboardingFreeCreditsProgressBarGrow-s1fyx7in",
            "onboardingFreeCreditsProgressBarGlint-s1m2o2uf",
            "developer-mode-caret-blink-s1b83kyq",
            "logConsoleLiveEntryEntrance-s1j3pqjx",
            "logConsoleLiveEntryHighlight-s1j3pqjx",
            "logConsoleSpacerEntrance-s1gaj4l1",
            "logConsolePanelEntrance-s1ceup05",
            "sidePanelShrinkFromFullWidth-sobflnn",
            "_progressRingIndeterminate_14fj6_1",
            "_defaultIdle_15z29_1",
            "_happyIdle_15z29_1",
            "_winkEye_15z29_1",
            "_winkExpression_15z29_1",
            "_surprisedIdle_15z29_1",
            "_sleepyIdle_15z29_1",
            "_loveIdle_15z29_1",
            "_loaderDot_1i6sz_1",
            "_progressBarIndeterminate_16agp_1",
            "_toastCountdown_1vuo8_1",
            "_skeletonShimmer_17v1i_1",
            "_avatarPulsing_1bbob_1",
            "animated-container-animatedContainerFadeIn-c1xchbee",
            "base-chip-flash-sk73a0w",
            "animated-checkmark-draw-checkmark-adh6qgv",
        ];
        assert_eq!(upstream_blocks.len(), 40);
        for name in upstream_blocks {
            assert!(css.contains(&format!("@keyframes {name}")), "{name}");
        }
        assert!(css.contains("prefers-reduced-motion"));
        assert!(css.contains("[data-animation=\"modal\"]"));
        assert!(!css.contains("*::before, *::after"));
        let inventory = include_str!("../../../parity/ui/animation-inventory-2.61.0.md");
        assert!(inventory.contains("40 CSS `@keyframes` blocks"));
        assert!(inventory.contains("960 source lines"));
    }

    #[test]
    fn animation_rules_use_twenty_duration_tokens_and_component_values() {
        let light_tokens = include_str!("../assets/tokens-light.css");
        let dark_tokens = include_str!("../assets/tokens-dark.css");
        for tokens in [light_tokens, dark_tokens] {
            assert!(tokens.contains("--t-animation-duration-instant: 0.075;"));
            assert!(tokens.contains("--t-animation-duration-fast: 0.15;"));
            assert!(tokens.contains("--t-animation-duration-normal: 0.3;"));
            assert!(tokens.contains("--t-animation-duration-slow: 1.5;"));
        }
        let shared = include_str!("../assets/style.css");
        let primitives = include_str!("../assets/primitives.css");
        assert!(shared.contains("transition: background 0.1s ease;"));
        assert!(shared
            .contains("500ms ease-in-out, opacity 500ms ease-in-out, transform 500ms ease-in-out"));
        assert!(shared.contains("_skeletonShimmer_17v1i_1 1.5s ease-in-out infinite"));
        assert!(shared.contains("_progressRingIndeterminate_14fj6_1 calc(var(--t-animation-duration-normal) * 5s) linear infinite"));
        // The drawer's nav-mode TAB carries the reference's `background, color, gap` transition at
        // 0.15s/0.15s/0.3s (the reference's own rule, `s1uu8zwp`), and the drawer's object NAV ITEM
        // carries none: measured two-sided on /objects/people, the reference's
        // `a.navigation-drawer-item` computes `transition: all 0s`, while the port's `a.drawer-item`
        // computed `background, color, gap` at 0.15s/0.15s/0.3s. The tab keeps the transition; the
        // nav item does not.
        let drawer_tabs = include_str!("../assets/drawer-tabs.css");
        assert!(drawer_tabs.contains("transition:\n    background calc(var(--t-animation-duration-fast) * 1s) ease,\n    color calc(var(--t-animation-duration-fast) * 1s) ease,\n    gap calc(var(--t-animation-duration-normal) * 1s) ease;"));
        assert!(!shared.contains(".drawer-item { display: flex; height: 32px; align-items: center; gap: 10px; padding: 0 10px; border: 0; border-radius: 4px; color: var(--t-font-color-secondary); background: transparent; text-align: left; transition:"));
        assert!(shared.contains("transition: width calc(var(--t-animation-duration-normal) * 1s)"));
        assert!(
            shared.contains("transition: transform calc(var(--t-animation-duration-normal) * 1s);")
        );
        assert!(!shared.contains("cubic-bezier(0.42, 0, 0.58, 1)"));
        assert!(shared.contains(".t-table-row { transition: background-color calc(var(--t-animation-duration-normal) * 1s); }"));
        assert!(shared.contains(".record-table-row { background: transparent; }"));
        assert!(
            shared.contains(".t-toast-countdown[data-paused] { animation-play-state: paused; }")
        );
        assert!(shared.contains("--toaster-offset: -40px"));
        assert!(shared.contains(".record-loading [data-empty-state] { animation: emptyStateFadeIn-s15il85r calc(var(--t-animation-duration-fast) * 1s) ease; }"));
        assert!(shared.contains(".record-side-panel-shell[data-resizing] { transition: none; }"));
        assert!(shared.contains(".side-panel-backdrop { position: fixed; z-index: 20;"));
        assert!(shared.contains(".record-side-panel-shell { position: fixed; z-index: 21;"));
        assert!(primitives
            .contains("transition: opacity calc(var(--t-animation-duration-fast) * 1s) ease-out;"));
        assert!(primitives.contains("transition-timing-function: ease-in;"));
        assert!(primitives.contains("cubic-bezier(0.2, 0, 0, 1)"));
        assert!(primitives.contains("z-index: var(--t-last-layer-z-index);"));
        let inventory = include_str!("../../../parity/ui/animation-inventory-2.61.0.md");
        assert!(inventory.contains("transform-origin: center;"));
    }

    #[test]
    fn the_caret_follows_the_text_colour_the_reference_computes() {
        // Measured two-sided on the same labelled input (/settings/profile "First Name"), both surfaces in the
        // dark scheme: the reference caret is color(display-p3 0.506 0.506 0.506) and its text colour is the
        // SAME value, while the port caret was display-p3 0.922 — its primary token — against the same 0.506
        // text colour. So the reference caret follows the element colour rather than a font-colour token.
        let shared = include_str!("../assets/style.css");
        assert!(
            shared.contains("input, textarea { caret-color: currentColor; }"),
            "the caret must follow the text colour it already paints with: {shared}"
        );
        assert!(
            !shared.contains("caret-color: var(--t-font-color-primary)"),
            "pinning the caret to the primary token is what made the port caret diverge from its own text colour"
        );
    }

    #[test]
    fn the_header_label_box_fills_the_reference_cell() {
        let css = include_str!("../assets/parity-cells.css");
        assert!(
            css.contains(".record-header-title {\n  display: flex;\n  align-items: center;\n  box-sizing: border-box;\n  gap: var(--t-spacing-1);\n  height: 100%;\n"),
            "the reference's label box fills the 31px content area of its 32px cell"
        );
        assert!(
            !css.contains(".record-header-title {\n  display: flex;\n  align-items: center;\n  box-sizing: border-box;\n  gap: var(--t-spacing-1);\n  height: var(--t-spacing-8);\n"),
            "the port's label box must not pin 32px inside a 31px content area"
        );
    }

    #[test]
    fn the_table_container_keeps_the_reference_min_width() {
        let css = include_str!("../assets/style.css");
        assert!(
            css.contains(".record-index .record-table { width: 100%; }"),
            "the reference's table container reads min-width auto and reaches 1340px through its columns"
        );
        assert!(
            !css.contains(
                ".record-index .record-table { width: 100%; min-width: var(--record-min-width); }"
            ),
            "the port's table container must not pin an explicit min-width"
        );
    }

    #[test]
    fn the_add_column_icon_keeps_the_reference_size() {
        let css = include_str!("../assets/record-table.css");
        assert!(
            css.contains(".record-column-add-icon {\n  display: inline-flex;\n  flex: none;\n"),
            "the reference's add-column icon measures 16x16 and must not shrink"
        );
        assert!(
            css.contains(".record-column-add-icon svg {\n  display: block;\n  flex: none;\n"),
            "the reference's add-column svg measures 16x16 and must not shrink"
        );
    }

    #[test]
    fn the_command_menu_carries_no_listbox_or_option_roles() {
        let source = include_str!("command_menu.rs");
        assert!(
            !source.contains("role=\"listbox\""),
            "the reference's command menu exposes no listbox role"
        );
        assert!(
            !source.contains("role=\"option\""),
            "the reference's command menu items are plain buttons"
        );
        assert!(
            !source.contains("aria-selected"),
            "the reference's command menu items carry no selection state"
        );
        assert!(
            !source.contains("aria-label=\"Commands and records\""),
            "the reference's result set carries no commands label"
        );
        // Measured on the reference's own input (parity/frontui/cc4-9/menu-owners-reference.json and
        // sem-reference.json): its attribute set is aria-label, class, data-focus-ring, data-testid,
        // data-variant, id, placeholder, value. The combobox relationship attributes are not there.
        assert!(
            !source.contains("aria-autocomplete"),
            "the reference's search input declares no autocomplete relationship"
        );
        assert!(
            !source.contains("aria-controls"),
            "the reference's search input controls no results region"
        );
        assert!(
            !source.contains("aria-activedescendant"),
            "the reference's search input tracks no active descendant"
        );
        // The reference's result sections are plain containers: its menu aside
        // (parity/frontui/cc4-9/sem2-reference.json, root `aside`) exposes
        // button/input/span/path/svg only - no `role=group` anywhere, while the port
        // wrapped each section in one and named it after the section label.
        assert!(
            !source.contains("command-menu-section\" role=\"group\""),
            "the reference's result sections carry no group role"
        );
    }

    #[test]
    fn the_boot_shell_paints_the_body_with_the_tertiary_token_of_each_scheme() {
        fn declaration(css: &str, name: &str) -> String {
            css.split(name)
                .nth(1)
                .and_then(|rest| rest.split(';').next())
                .and_then(|rest| rest.split(':').next_back())
                .map(str::trim)
                .unwrap_or_default()
                .to_string()
        }
        let shell = include_str!("../index.html");
        let pairs = [
            (
                "light",
                include_str!("../assets/tokens-light.css"),
                "#fcfcfc",
                "#1b1b1b",
            ),
            (
                "dark",
                include_str!("../assets/tokens-dark.css"),
                "#1b1b1b",
                "#fcfcfc",
            ),
        ];
        for (scheme, tokens, stale_secondary, other_scheme_hex) in pairs {
            let shipped = declaration(tokens, "--t-background-tertiary:");
            assert!(
                !shipped.is_empty(),
                "no tertiary token in the {scheme} table"
            );
            assert!(
                shell.contains(&format!("--theme-{scheme}-background-tertiary: {shipped};")),
                "the {scheme} boot shell does not declare the shipped tertiary token {shipped}"
            );
            assert!(
                shell.contains(&format!(
                    "background-color: var(--theme-{scheme}-background-tertiary);"
                )),
                "the {scheme} boot media query paints something other than the tertiary token"
            );
            assert!(
                !shell.contains(&format!("--theme-{scheme}-background-secondary:")),
                "the {scheme} boot shell still carries the secondary token the reference never paints"
            );
            assert!(
                !shell.contains(stale_secondary),
                "the stale {scheme} boot hex is back"
            );
            assert!(!shell.contains(other_scheme_hex));
        }
        let shared = include_str!("../assets/style.css");
        assert!(
            shared.contains("body:has(.auth-layout) { background: var(--t-background-tertiary); }")
        );
    }

    #[test]
    fn the_keyboard_row_step_drives_the_row_focus_hook() {
        let markup = include_str!("record_index.rs");
        assert!(markup.contains("focused_row: RwSignal<Option<usize>>"));
        assert!(markup.contains("label_field_id,\n        focused_row,"));
        assert!(markup.contains("focused_row.set(Some(next))"));
        assert!(markup.contains("state.focused_row.get() == Some(index)"));
        assert!(markup.contains("data-selectable-id=row_selectable_id"));
        assert!(markup.contains("data-testid=row_test_id"));
    }

    #[test]
    fn welcome_plane_rules_match_the_reference_structure() {
        let shared = include_str!("../assets/style.css");
        let markup = include_str!("auth.rs");
        let product = markup.split("#[cfg(test)]").next().unwrap_or(markup);
        assert!(shared.contains(".auth-brand { position: static; width: 48px; height: 80px;"));
        assert!(shared.contains(".auth-brand-inner { position: relative; inset: 0px; width: 48px;"));
        assert!(markup
            .contains("let workspace_name = RwSignal::new(FALLBACK_WORKSPACE_NAME.to_string());"));
        assert!(markup.contains("if let Ok(display_name) = fetch_public_workspace_name().await {"));
        assert!(markup.contains("name=display_name.clone()"));
        assert!(markup.contains("color_seed=workspace_badge_seed(&display_name)"));
        assert!(markup.contains("welcome_heading(&workspace_name.get())"));
        let sign_up_call = product
            .split("signUp(")
            .nth(1)
            .map(|rest| &rest[..rest.find(')').unwrap_or(rest.len().min(160))])
            .expect("the sign-up carrier root is called");
        for argument in ["email", "password", "locale"] {
            assert!(
                sign_up_call.contains(argument),
                "the reference's signUp carries {argument}: {sign_up_call}"
            );
        }
        assert!(
            !product.contains("\"workspaceDisplayName\":"),
            "the REST-only workspace display name field is not part of the reference's signUp"
        );
        assert!(shared.contains(".auth-heading-inner { margin: 16px 0; }"));
        assert!(shared.contains(".auth-form-wrap { display: flex; width: 100%;"));
        assert!(shared
            .contains(".auth-form-inner { width: 440px; max-width: 100%; margin: 16px 0 32px; }"));
        assert!(shared.contains(
            "min-width: 0; min-height: 0; flex-direction: column; align-items: center; margin: 0;"
        ));
        assert!(shared.contains(
            ".auth-workspace-badge-wrap { position: absolute; right: -12px; bottom: -12px;"
        ));
        assert!(shared.contains("margin: 0; color: var(--t-font-color-tertiary);"));
        assert!(
            !shared.contains(".auth-card"),
            "the auth plane regained the extra card wrapper that puts a fifth level between the \
             layout and its blocks"
        );
        assert!(
            !markup.contains("<section"),
            "the auth layout hosts a wrapper element the reference does not have"
        );
        assert!(
            shared.contains(".auth-layout {\n  display: flex;\n  height: 100vh;\n  flex: 1 1 0%;")
        );
        assert!(
            !shared.contains(".auth-layout {\n  display: flex;\n  height: 100vh;\n  min-height: 0;"),
            "the auth layout regained the min-height/inset/background that the reference paints over"
        );
        assert!(
            !shared.contains("background: color(display-p3 .988 .988 .988);"),
            "the auth layout hardcodes a light background again"
        );
        assert!(shared.contains(".auth-animated { animation: animated-ease-in-"));
        assert!(
            markup.contains("<div class=\"auth-brand auth-animated\" data-duration=\"normal\">")
        );
        assert!(markup
            .contains("<div class=\"auth-heading-text auth-animated\" data-duration=\"normal\">"));
        assert!(shared.contains(".auth-password { width: 100%; height: 44px; }"));
        assert!(shared.contains(
            ".auth-password-field { position: relative; display: flex; width: 100%; height: 32px; }"
        ));
        assert!(shared.contains(
            "body:has(.auth-layout) > #root {\n  display: flex;\n  height: 100vh;\n  flex-direction: column;\n}"
        ));
        assert!(markup.contains(
            "autocomplete=\"off\"\n                                            tabindex=\"0\""
        ));
        assert!(
            !shared.contains(".auth-password .auth-input { padding-right: 36px;"),
            "the password input reserves padding for the reveal control the reference overlays"
        );
        assert!(shared.contains("width: max-content; margin: 0; padding: 0 4px;"));
        assert!(shared.contains("justify-content: center; transition: background 0.1s; }"));
        assert!(markup.contains("class=\"auth-forgot\"\n                        tabindex=\"0\""));
        assert!(markup.contains("</form>\n                </div>\n                <Show when=move || step.get() == AuthStep::Password"));
    }

    #[test]
    fn reduced_motion_rules_remove_the_matching_component_transitions() {
        let shared = include_str!("../assets/style.css");
        let primitives = include_str!("../assets/primitives.css");
        let drawer_tabs = include_str!("../assets/drawer-tabs.css");
        assert!(shared
            .contains(".t-button,\n  .t-switch-thumb,\n  .t-toast-item {\n    transition: none;"));
        assert!(shared
            .contains(".skeleton[data-animated]::after,\n  .t-toast-countdown { display: none; }"));
        assert!(shared.contains(".t-avatar-root[data-pulsing] { opacity: 1; }"));
        assert!(primitives.contains(".t-tooltip-popup,\n  .t-tooltip-popup[data-with-exit-animation] {\n    transition: none;"));
        assert!(shared.contains(".t-collapsible-content { transition-duration: 0s !important; }"));
        assert!(
            drawer_tabs.contains(".drawer-tab,\n  .drawer-tab-label {\n    transition: none;\n  }")
        );
    }

    #[test]
    fn the_toast_layer_carries_the_reference_stack_and_icon_layout() {
        let shared = include_str!("../assets/style.css");
        assert!(shared.contains(
            ".t-toast-viewport { --toaster-offset: 40px; position: fixed; z-index: 10002;"
        ));
        assert!(
            !shared.contains(".t-toast-viewport { --toaster-offset: 40px; position: fixed; z-index: var(--t-last-layer-z-index);"),
            "the toaster went back to the last-layer stack the reference never uses"
        );
        assert!(shared.contains(".t-toast-icon { display: flex; width: 16px; height: 16px; flex: 0 0 16px; align-items: center; }"));
        assert!(shared.contains("--toaster-offset: -40px"));
    }

    #[test]
    fn drawer_tab_strip_carries_the_reference_switcher_tokens() {
        let drawer_tabs = include_str!("../assets/drawer-tabs.css");
        let markup = include_str!("layout.rs");
        assert!(markup.contains("role=\"group\" aria-label=\"Navigation modes\""));
        assert!(markup.contains("aria-current=move || active.get().then_some(\"true\")"));
        assert!(drawer_tabs.contains("border-bottom: 1px solid var(--t-border-color-light);"));
        assert!(drawer_tabs.contains("height: var(--t-spacing-10);"));
        assert!(drawer_tabs.contains("gap: var(--t-spacing-0_5);"));
        assert!(drawer_tabs.contains("margin: 0 -8px;"));
        assert!(drawer_tabs.contains("background: var(--t-background-transparent-light);"));
        assert!(drawer_tabs.contains("color: var(--t-font-color-primary);"));
        assert!(drawer_tabs.contains("border-radius: var(--t-border-radius-sm-round);"));
        assert!(drawer_tabs.contains("border-radius: var(--t-border-radius-md-round);"));
        assert!(drawer_tabs.contains("height: var(--t-spacing-7);"));
        assert!(drawer_tabs.contains("padding: 0 var(--t-spacing-1_5);"));
        assert!(drawer_tabs.contains("width: 32px;"));
        assert!(
            drawer_tabs.contains(".drawer-tab.is-active {\n    flex-shrink: 0;\n    gap: 0;\n  }")
        );
        assert!(drawer_tabs.contains("outline: 2px solid var(--t-color-blue);"));
        assert!(drawer_tabs.contains("gap: var(--t-between-siblings-gap);"));
        assert!(drawer_tabs.contains(
            "transition:\n    background calc(var(--t-animation-duration-fast) * 1s) ease,\n    color calc(var(--t-animation-duration-fast) * 1s) ease,\n    gap calc(var(--t-animation-duration-normal) * 1s) ease;"
        ));
    }

    #[test]
    fn the_add_new_band_flows_inside_the_body_and_the_tail_band_follows_the_footer() {
        let markup = include_str!("record_index.rs");
        let table_css = include_str!("../assets/record-table.css");
        assert!(markup.contains("{record_table_add_new_row(add_new)}\n                    </div>"));
        assert!(markup
            .contains("})}\n                    <div class=\"record-table-tail-band\"></div>"));
        assert!(markup.contains("pub const ADD_NEW_ROW_HEIGHT: usize = 32;"));
        assert!(markup.contains("+ ADD_NEW_ROW_HEIGHT"));
        assert!(table_css.contains(".record-table-body > .record-table-add-new-row {\n  bottom: 0;\n  left: 0;\n  position: absolute;\n  right: 0;\n}"));
        assert!(table_css.contains(".record-table-tail-band {\n  height: 0;\n  width: 100%;\n}"));
    }
}
