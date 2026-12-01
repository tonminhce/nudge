use wasm_bindgen::JsCast;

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

#[cfg(test)]
mod tests {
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
}
