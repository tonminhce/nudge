use crate::tokens::{token, Scheme};

pub const FONT_PRIMARY: &str = "var(--t-font-color-primary)";
pub const FONT_SECONDARY: &str = "var(--t-font-color-secondary)";
pub const FONT_TERTIARY: &str = "var(--t-font-color-tertiary)";
pub const FONT_LIGHT: &str = "var(--t-font-color-light)";
pub const FONT_EXTRA_LIGHT: &str = "var(--t-font-color-extra-light)";
pub const ACCENT_BLUE: &str = "var(--t-color-blue)";
pub const DANGER_RED: &str = "var(--t-color-red11)";
pub const SEMANTIC_GREEN: &str = "var(--t-color-green9)";
pub const SEMANTIC_PURPLE: &str = "var(--t-color-purple11)";

pub const ICON_COLORS: &[&str] = &[
    FONT_PRIMARY,
    FONT_SECONDARY,
    FONT_TERTIARY,
    FONT_LIGHT,
    FONT_EXTRA_LIGHT,
    ACCENT_BLUE,
    DANGER_RED,
    SEMANTIC_GREEN,
    SEMANTIC_PURPLE,
];

fn var_name(css: &str) -> &str {
    css.strip_prefix("var(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(css)
}

pub fn resolves(css: &str) -> bool {
    let name = var_name(css);
    token(Scheme::Light, name).is_some() && token(Scheme::Dark, name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_colors_map_to_expected_tokens() {
        assert_eq!(FONT_PRIMARY, "var(--t-font-color-primary)");
        assert_eq!(FONT_SECONDARY, "var(--t-font-color-secondary)");
        assert_eq!(FONT_TERTIARY, "var(--t-font-color-tertiary)");
        assert_eq!(FONT_LIGHT, "var(--t-font-color-light)");
        assert_eq!(FONT_EXTRA_LIGHT, "var(--t-font-color-extra-light)");
        assert_eq!(ACCENT_BLUE, "var(--t-color-blue)");
        assert_eq!(DANGER_RED, "var(--t-color-red11)");
        assert_eq!(SEMANTIC_GREEN, "var(--t-color-green9)");
        assert_eq!(SEMANTIC_PURPLE, "var(--t-color-purple11)");
    }

    #[test]
    fn every_icon_color_resolves_in_both_schemes() {
        for css in ICON_COLORS {
            assert!(resolves(css), "{css} missing from the token tables");
        }
    }

    #[test]
    fn unknown_token_does_not_resolve() {
        assert!(!resolves("var(--t-font-color-does-not-exist)"));
    }
}
