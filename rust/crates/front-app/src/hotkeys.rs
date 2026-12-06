use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::{ev, leptos_dom::helpers::window_event_listener};
use wasm_bindgen::JsCast;

use front_ui::components::dialog::Modal;
use front_ui::components::dialog::ModalSize;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub meta: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Modifiers {
    pub const NONE: Modifiers = Modifiers {
        ctrl: false,
        meta: false,
        shift: false,
        alt: false,
    };

    pub fn from_event(event: &web_sys::KeyboardEvent) -> Self {
        Modifiers {
            ctrl: event.ctrl_key(),
            meta: event.meta_key(),
            shift: event.shift_key(),
            alt: event.alt_key(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum KeyMatch {
    Any,
    Named(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Alternate {
    key: KeyMatch,
    mods: Modifiers,
    has_mods: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HotkeySpec {
    alternates: Vec<Alternate>,
}

fn normalise_key(key: &str) -> String {
    if key == " " {
        String::from("space")
    } else {
        key.to_lowercase()
    }
}

fn modifier_token(token: &str, mods: &mut Modifiers, has_mods: &mut bool) -> bool {
    match token {
        "ctrl" | "control" => {
            mods.ctrl = true;
            *has_mods = true;
            true
        }
        "meta" | "cmd" | "command" | "super" | "mod" => {
            mods.meta = true;
            *has_mods = true;
            true
        }
        "shift" => {
            mods.shift = true;
            *has_mods = true;
            true
        }
        "alt" | "option" => {
            mods.alt = true;
            *has_mods = true;
            true
        }
        _ => false,
    }
}

fn parse_alternate(alternate: &str) -> Option<Alternate> {
    let tokens: Vec<&str> = alternate
        .split('+')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .collect();
    let last = *tokens.last()?;
    let mut mods = Modifiers::NONE;
    let mut has_mods = false;
    for token in &tokens[..tokens.len() - 1] {
        let known = modifier_token(token, &mut mods, &mut has_mods);
        if !known && !token.is_empty() {
            return None;
        }
    }
    let key = if last == "*" {
        KeyMatch::Any
    } else {
        KeyMatch::Named(normalise_key(last))
    };
    Some(Alternate {
        key,
        mods,
        has_mods,
    })
}

impl Alternate {
    fn matches(&self, key: &str, mods: Modifiers) -> bool {
        match &self.key {
            KeyMatch::Any => true,
            KeyMatch::Named(main) => {
                if normalise_key(key) != *main {
                    return false;
                }
                if self.has_mods {
                    (!self.mods.ctrl || mods.ctrl)
                        && (!self.mods.meta || mods.meta)
                        && (!self.mods.shift || mods.shift)
                        && (!self.mods.alt || mods.alt)
                } else {
                    mods == Modifiers::NONE
                }
            }
        }
    }
}

impl HotkeySpec {
    pub fn parse(spec: &str) -> Self {
        let alternates = spec
            .split(',')
            .map(str::trim)
            .filter(|alternate| !alternate.is_empty())
            .filter_map(parse_alternate)
            .collect();
        HotkeySpec { alternates }
    }

    pub fn matches(&self, key: &str, mods: Modifiers) -> bool {
        self.alternates.iter().any(|a| a.matches(key, mods))
    }

    pub fn matches_event(&self, event: &web_sys::KeyboardEvent) -> bool {
        self.matches(event.key().as_str(), Modifiers::from_event(event))
    }
}

/// The focus-ring chord both overlay surfaces trap: `Tab` walks the ring forward and `Shift+Tab`
/// walks it back. Declared through the parser for the same reason every other chord in the tier is:
/// a raw `event.key() == "Tab"` gate binds the key without registering it, so the parity instrument
/// reads the surface as unbound while the behaviour is present.
pub fn tab_trap_chord() -> HotkeySpec {
    HotkeySpec::parse("tab, shift+tab")
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn board_navigation_chord() -> HotkeySpec {
    HotkeySpec::parse("ArrowLeft, ArrowRight, ArrowUp, ArrowDown")
}

pub fn focus_row_at(index: usize) -> bool {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return false;
    };
    let Ok(rows) =
        document.query_selector_all(&format!(".record-table-row[data-row-index=\"{index}\"]"))
    else {
        return false;
    };
    let Some(node) = rows.item(0) else {
        return false;
    };
    let Ok(element) = node.dyn_into::<web_sys::HtmlElement>() else {
        return false;
    };
    element.focus().is_ok()
}

#[cfg(target_arch = "wasm32")]
pub fn focus_board_card(column: usize, row: usize) -> bool {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return false;
    };
    let Ok(Some(node)) = document.query_selector(&format!(
        ".record-kanban-card[data-kanban-card=\"{column}-{row}\"]"
    )) else {
        return false;
    };
    let Ok(element) = node.dyn_into::<web_sys::HtmlElement>() else {
        return false;
    };
    let options = web_sys::ScrollIntoViewOptions::new();
    options.set_behavior(web_sys::ScrollBehavior::Smooth);
    options.set_block(web_sys::ScrollLogicalPosition::Nearest);
    options.set_inline(web_sys::ScrollLogicalPosition::Nearest);
    element.scroll_into_view_with_scroll_into_view_options(&options);
    element.focus().is_ok()
}

/// One key chord the help dialog teaches: the human key name assistive tech reads and
/// the glyphs the reference renders. `Move through list items` renders two chords.
pub struct ShortcutGroup {
    pub title: &'static str,
    pub rows: &'static [(&'static str, &'static str)],
}

/// The reference renders a chord as `span[role="img"][aria-label="Command + K"]` wrapping one
/// `<kbd>` per token, and an alternate row as two such spans with a bare `or` text node between
/// them (`parity/frontui/hotkeys/reference-dialog.html`). The table keeps the published
/// `("label", "chord")` tuple shape that the KS instrument parses, so the split lives here.
const MODIFIER_GLYPHS: [char; 4] = ['⌘', '⇧', '⌥', '⌃'];

fn key_name(token: &str) -> &str {
    match token {
        "⌘" => "Command",
        "⇧" => "Shift",
        "⌥" => "Option",
        "⌃" => "Control",
        "→" => "Arrow right",
        "←" => "Arrow left",
        "↑" => "Arrow up",
        "↓" => "Arrow down",
        "↵" => "Enter",
        "⌫" => "Backspace",
        "esc" => "Escape",
        other => other,
    }
}

/// `"⌘K"` -> `["⌘", "K"]`, `"esc"` -> `["esc"]`. Modifier glyphs split off one at a time;
/// whatever follows is the key token, so a multi-character name stays whole.
fn chord_tokens(chord: &'static str) -> Vec<&'static str> {
    let positions: Vec<(usize, char)> = chord.char_indices().collect();
    let mut tokens = Vec::new();
    for (slot, (start, ch)) in positions.iter().enumerate() {
        if !MODIFIER_GLYPHS.contains(ch) {
            tokens.push(&chord[*start..]);
            break;
        }
        let end = positions
            .get(slot + 1)
            .map_or(chord.len(), |(next, _)| *next);
        tokens.push(&chord[*start..end]);
    }
    tokens
}

fn chord_label(tokens: &[&str]) -> String {
    tokens
        .iter()
        .map(|token| key_name(token))
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Mirrors the reference dialog measured in `parity/frontui/hotkeys/reference-dialog.json`:
/// three groups and only the combos that dialog teaches. The reference registers `/`, `@`,
/// `Ctrl+j`, `Ctrl+o`, `Delete` and `Shift+F` without listing them (and `Shift+F` has no
/// favourite control in this port to bind), so these rows are the dialog's set intersected
/// with a binding that exists here.
pub const SHORTCUT_GROUPS: [ShortcutGroup; 3] = [
    ShortcutGroup {
        title: "Table",
        rows: &[
            ("Move right", "→"),
            ("Move left", "←"),
            ("Clear selection", "esc"),
        ],
    },
    ShortcutGroup {
        title: "Side Panel",
        rows: &[
            ("Clear search, go back, or close", "esc"),
            ("Go back when search is empty", "⌫"),
            ("Move through list items", "↑ / ↓"),
            ("Open selected list item", "↵"),
        ],
    },
    ShortcutGroup {
        title: "General",
        rows: &[("Open search", "⌘K")],
    },
];

fn shortcuts_groups() -> AnyView {
    let groups = SHORTCUT_GROUPS
        .iter()
        .enumerate()
        .map(|(index, group)| {
            let heading_id = format!("t-shortcuts-group-{index}");
            let rows = group
                .rows
                .iter()
                .map(|(label, chord)| {
                    let label = *label;
                    let chord = *chord;
                    let mut keys: Vec<AnyView> = Vec::new();
                    for (position, alternate) in chord.split(" / ").enumerate() {
                        if position > 0 {
                            keys.push(view! { "or" }.into_any());
                        }
                        let tokens = chord_tokens(alternate);
                        let aria = chord_label(&tokens);
                        keys.push(
                            view! {
                                <span class="t-shortcuts-chord" role="img" aria-label=aria>
                                    {tokens
                                        .iter()
                                        .map(|glyph| view! { <kbd>{*glyph}</kbd> })
                                        .collect_view()}
                                </span>
                            }
                            .into_any(),
                        );
                    }
                    view! {
                        <div class="t-shortcuts-row">
                            <span class="t-shortcuts-label">{label}</span>
                            <span class="t-shortcuts-keys">{keys}</span>
                        </div>
                    }
                })
                .collect_view();
            view! {
                <section class="t-shortcuts-group" role="group" aria-labelledby=heading_id.clone()>
                    <h3 id=heading_id.clone() class="t-shortcuts-group-title">{group.title}</h3>
                    {rows}
                </section>
            }
        })
        .collect_view();
    view! { <div class="t-shortcuts-groups">{groups}</div> }.into_any()
}

#[component]
pub fn KeyboardShortcutsDialog(
    open: RwSignal<bool>,
    on_open_change: Callback<bool>,
) -> impl IntoView {
    view! {
        <Modal
            title="Keyboard shortcuts"
            size=ModalSize::Md
            open=move || open.get()
            on_open_change=move |next: bool| on_open_change.run(next)
            class="t-shortcuts-dialog"
            close=Callback::new(move |_| on_open_change.run(false))
            close_label="Close keyboard shortcuts"
        >
            {shortcuts_groups()}
        </Modal>
    }
}

#[cfg(target_arch = "wasm32")]
pub fn install_shortcut_trigger(open: RwSignal<bool>, spec: HotkeySpec) {
    let handle = window_event_listener(ev::keydown, move |event| {
        if spec.matches_event(&event) {
            event.prevent_default();
            open.set(true);
        }
    });
    on_cleanup(move || handle.remove());
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shortcuts_dialog_renders_the_reference_groups_and_close_control() {
        let owner = Owner::default();
        owner.with(|| {
            let html = Memo::new(move |_| {
                KeyboardShortcutsDialog(KeyboardShortcutsDialogProps {
                    open: RwSignal::new(true),
                    on_open_change: Callback::new(|_: bool| {}),
                })
                .to_html()
            })
            .get_untracked();
            assert!(
                html.contains("Keyboard shortcuts"),
                "the reference dialog is titled Keyboard shortcuts: {html}"
            );
            assert!(
                html.contains("aria-label=\"Close keyboard shortcuts\""),
                "the reference dialog closes with a labelled control: {html}"
            );
            assert!(
                html.contains("role=\"dialog\""),
                "the reference dialog is a dialog: {html}"
            );
            assert!(
                html.contains("t-dialog-close"),
                "the reference dialog carries the close control: {html}"
            );
            for group in ["Table", "Side Panel", "General"] {
                assert!(
                    html.contains(group),
                    "the reference dialog groups the shortcuts under {group}: {html}"
                );
            }
            assert!(
                html.contains("t-shortcuts-group-title") && html.contains("t-shortcuts-row"),
                "the reference dialog renders a group title and a row per shortcut: {html}"
            );
        });
    }

    #[test]
    fn the_shortcut_groups_are_addressable_regions_in_the_reference_order() {
        let html = dialog_html();
        let mut cursor = 0_usize;
        for title in ["Table", "Side Panel", "General"] {
            let at = html[cursor..]
                .find(title)
                .unwrap_or_else(|| panic!("the dialog groups its rows under {title}: {html}"));
            cursor += at;
        }
        for index in 0..SHORTCUT_GROUPS.len() {
            assert!(
                html.contains(&format!("aria-labelledby=\"t-shortcuts-group-{index}\"")),
                "group {index} is addressable by the heading the reference names: {html}"
            );
            assert!(
                html.contains(&format!("id=\"t-shortcuts-group-{index}\"")),
                "group {index} carries the heading id its region points at: {html}"
            );
        }
        assert!(
            html.contains("role=\"group\""),
            "the reference wraps each group in a labelled region: {html}"
        );
    }

    #[test]
    fn the_dialog_lists_only_the_rows_the_reference_dialog_teaches() {
        let groups = groups_html();
        for label in [
            "Move right",
            "Move left",
            "Clear selection",
            "Clear search, go back, or close",
            "Go back when search is empty",
            "Move through list items",
            "Open selected list item",
            "Open search",
        ] {
            assert!(
                groups.contains(label),
                "the reference dialog teaches {label}: {groups}"
            );
        }
        // Measured absences: the reference dialog renders no row for these, so neither does the port.
        // Scoped to the groups container so the dialog's own title cannot collide with a row label.
        for absent in [
            "Select all",
            "Select row",
            "Keyboard shortcuts",
            "Move down",
            "Move up",
        ] {
            assert!(
                !groups.contains(absent),
                "the reference dialog never teaches {absent}, so the port must not: {groups}"
            );
        }
    }

    #[test]
    fn each_taught_shortcut_renders_a_named_key_group() {
        let html = dialog_html();
        // The aria names and the glyphs are read straight off the reference markup in
        // parity/frontui/hotkeys/reference-dialog.html, not derived from the port's own helpers,
        // so a change to the tokenizer cannot silently move this expectation with it.
        for (label, aria, glyph) in [
            ("Move right", "Arrow right", "→"),
            ("Move left", "Arrow left", "←"),
            ("Clear selection", "Escape", "esc"),
            ("Go back when search is empty", "Backspace", "⌫"),
            ("Move through list items", "Arrow up", "↑"),
            ("Move through list items", "Arrow down", "↓"),
            ("Open selected list item", "Enter", "↵"),
            ("Open search", "Command + K", "⌘"),
            ("Open search", "Command + K", "K"),
        ] {
            let marker = format!("aria-label=\"{aria}\"");
            assert!(
                html.contains(&marker),
                "{label} is taught under a key group named {aria}: {html}"
            );
            assert!(
                html.contains(&format!("<kbd>{glyph}</kbd>")),
                "the reference renders {glyph} as a kbd glyph for {label}: {html}"
            );
        }
        assert!(
            html.contains("role=\"img\""),
            "the reference announces each chord as an image of keys: {html}"
        );
    }

    #[test]
    fn a_chord_splits_into_one_token_per_modifier_glyph_and_the_key() {
        assert_eq!(chord_tokens("⌘K"), vec!["⌘", "K"]);
        assert_eq!(chord_tokens("⇧F"), vec!["⇧", "F"]);
        assert_eq!(chord_tokens("esc"), vec!["esc"]);
        assert_eq!(chord_tokens("⌫"), vec!["⌫"]);
        assert_eq!(chord_label(&chord_tokens("⌘K")), "Command + K");
        assert_eq!(chord_label(&chord_tokens("esc")), "Escape");
    }

    #[test]
    fn the_alternate_arrow_row_separates_its_two_chords() {
        let groups = groups_html();
        let at = groups
            .find("Move through list items")
            .expect("the dialog teaches moving through list items");
        let rest = &groups[at..];
        let end = rest
            .find("t-shortcuts-row")
            .unwrap_or_else(|| rest.len() - 1);
        let row = &rest[..end];
        assert_eq!(
            row.matches("<kbd>").count(),
            2,
            "the reference renders one glyph per arrow in that row: {row}"
        );
        let up = row.find("<kbd>↑</kbd>").expect("the up arrow renders");
        let down = row.find("<kbd>↓</kbd>").expect("the down arrow renders");
        assert!(up < down, "the reference lists up before down: {row}");
        let between = &row[up..down];
        assert!(
            between.contains(">or<"),
            "the reference joins the two arrows with the word or, not a slash: {between}"
        );
        assert!(
            !between.contains("/<"),
            "the separator is a word, not the slash the port used to borrow from the chord text: {between}"
        );
    }

    /// The groups container alone: the dialog's `<h2>` title is outside it, so a row label can
    /// never be matched by the title's own text.
    fn groups_html() -> String {
        let html = dialog_html();
        let at = html
            .find("t-shortcuts-groups")
            .expect("the dialog renders its groups in a container");
        html[at..].to_string()
    }

    fn dialog_html() -> String {
        let owner = Owner::default();
        owner.with(|| {
            Memo::new(move |_| {
                KeyboardShortcutsDialog(KeyboardShortcutsDialogProps {
                    open: RwSignal::new(true),
                    on_open_change: Callback::new(|_: bool| {}),
                })
                .to_html()
            })
            .get_untracked()
        })
    }

    use super::*;

    const CTRL: Modifiers = Modifiers {
        ctrl: true,
        meta: false,
        shift: false,
        alt: false,
    };
    const META: Modifiers = Modifiers {
        ctrl: false,
        meta: true,
        shift: false,
        alt: false,
    };
    const SHIFT: Modifiers = Modifiers {
        ctrl: false,
        meta: false,
        shift: true,
        alt: false,
    };

    #[test]
    fn bare_key_requires_no_modifier() {
        let spec = HotkeySpec::parse("x");
        assert!(spec.matches("x", Modifiers::NONE));
        assert!(!spec.matches("x", SHIFT));
        assert!(!spec.matches("x", CTRL));
        assert!(!spec.matches("y", Modifiers::NONE));
    }

    #[test]
    fn shift_plus_letter_only_matches_with_shift() {
        let spec = HotkeySpec::parse("shift+x");
        assert!(spec.matches("X", SHIFT));
        assert!(!spec.matches("x", Modifiers::NONE));
    }

    #[test]
    fn comma_separates_alternates_and_plus_combines_modifiers() {
        let spec = HotkeySpec::parse("ctrl+Enter, meta+Enter");
        assert!(spec.matches("Enter", CTRL));
        assert!(spec.matches("Enter", META));
        assert!(!spec.matches("Enter", Modifiers::NONE));
        assert!(!spec.matches("Escape", CTRL));
    }

    #[test]
    fn bare_enter_is_distinct_from_modified_enter() {
        let enter = HotkeySpec::parse("Enter");
        let shift_enter = HotkeySpec::parse("shift+Enter");
        assert!(enter.matches("Enter", Modifiers::NONE));
        assert!(!enter.matches("Enter", SHIFT));
        assert!(shift_enter.matches("Enter", SHIFT));
        assert!(!shift_enter.matches("Enter", Modifiers::NONE));
    }

    #[test]
    fn named_keys_are_case_insensitive() {
        let spec = HotkeySpec::parse("ArrowDown, j");
        assert!(spec.matches("ArrowDown", Modifiers::NONE));
        assert!(spec.matches("j", Modifiers::NONE));
        assert!(!spec.matches("ArrowUp", Modifiers::NONE));
    }

    #[test]
    fn select_all_accepts_ctrl_and_meta() {
        let spec = HotkeySpec::parse("ctrl+a, meta+a");
        assert!(spec.matches("a", CTRL));
        assert!(spec.matches("A", META));
        assert!(!spec.matches("a", Modifiers::NONE));
    }

    #[test]
    fn space_token_matches_the_space_key() {
        let spec = HotkeySpec::parse("space");
        assert!(spec.matches(" ", Modifiers::NONE));
        assert!(!spec.matches(" ", SHIFT));
    }

    #[test]
    fn wildcard_matches_any_key() {
        let spec = HotkeySpec::parse("*");
        assert!(spec.matches("q", Modifiers::NONE));
        assert!(spec.matches("Enter", CTRL));
    }

    #[test]
    fn the_focus_ring_chord_covers_both_tab_directions_only() {
        // The reference registers `Tab` and `Shift+Tab` for its overlay focus rings; Ctrl+Tab belongs to
        // the browser, so the chord must reject a modifier the reference never registers.
        let spec = tab_trap_chord();
        assert!(spec.matches("Tab", Modifiers::NONE));
        assert!(spec.matches("Tab", SHIFT));
        assert!(!spec.matches("Tab", CTRL));
        assert!(!spec.matches("Enter", Modifiers::NONE));
    }

    #[test]
    fn the_board_navigation_chord_declares_every_arrow_the_card_teaches() {
        let chord = board_navigation_chord();
        for key in ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"] {
            assert!(
                chord.matches(key, Modifiers::NONE),
                "{key} is missing from the board chord registry"
            );
            assert!(
                !chord.matches(key, SHIFT),
                "{key} with a modifier must not navigate the board"
            );
        }
    }
}
