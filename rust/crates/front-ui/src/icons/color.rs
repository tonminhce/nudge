use crate::tokens::{token, Scheme};

pub const FONT_PRIMARY: &str = "var(--t-font-color-primary)";
pub const FONT_SECONDARY: &str = "var(--t-font-color-secondary)";
pub const FONT_TERTIARY: &str = "var(--t-font-color-tertiary)";
pub const FONT_LIGHT: &str = "var(--t-font-color-light)";
pub const FONT_EXTRA_LIGHT: &str = "var(--t-font-color-extra-light)";
pub const FONT_INVERTED: &str = "var(--t-font-color-inverted)";
pub const ACCENT_BLUE: &str = "var(--t-color-blue)";
pub const DANGER_RED: &str = "var(--t-color-red11)";
pub const SEMANTIC_GREEN: &str = "var(--t-color-green9)";
pub const SEMANTIC_PURPLE: &str = "var(--t-color-purple11)";
pub const GRAY8: &str = "var(--t-color-gray8)";

pub const ICON_COLORS: &[&str] = &[
    FONT_PRIMARY,
    FONT_SECONDARY,
    FONT_TERTIARY,
    FONT_LIGHT,
    FONT_EXTRA_LIGHT,
    FONT_INVERTED,
    ACCENT_BLUE,
    DANGER_RED,
    SEMANTIC_GREEN,
    SEMANTIC_PURPLE,
    GRAY8,
];

/// Foreground token an `IconButton` paints its icon with for a given
/// `data-variant`/`data-color` pair. Mirrors `front-app/assets/icon-states.css`:
/// a solid button inverts the glyph, otherwise the semantic colour wins. Hover,
/// active and focus change only the background/outline, never this value.
pub fn icon_button_foreground(variant: &str, color: &str) -> &'static str {
    if variant == "solid" {
        return FONT_INVERTED;
    }
    match color {
        "accent" => ACCENT_BLUE,
        "danger" => DANGER_RED,
        "success" => SEMANTIC_GREEN,
        _ => FONT_SECONDARY,
    }
}

pub const ICON_BUTTON_FOREGROUND: &[(&str, &str, &str)] = &[
    ("ghost", "neutral", FONT_SECONDARY),
    ("soft", "neutral", FONT_SECONDARY),
    ("outline", "neutral", FONT_SECONDARY),
    ("link", "neutral", FONT_SECONDARY),
    ("ghost", "accent", ACCENT_BLUE),
    ("ghost", "danger", DANGER_RED),
    ("ghost", "success", SEMANTIC_GREEN),
    ("soft", "accent", ACCENT_BLUE),
    ("solid", "neutral", FONT_INVERTED),
    ("solid", "accent", FONT_INVERTED),
    ("solid", "danger", FONT_INVERTED),
    ("solid", "success", FONT_INVERTED),
];

pub const HUES: [&str; 25] = [
    "red",
    "ruby",
    "crimson",
    "tomato",
    "orange",
    "amber",
    "yellow",
    "lime",
    "grass",
    "green",
    "jade",
    "mint",
    "turquoise",
    "cyan",
    "sky",
    "blue",
    "iris",
    "violet",
    "purple",
    "plum",
    "pink",
    "bronze",
    "gold",
    "brown",
    "gray",
];

const SYSTEM_OBJECT_COLOR: &str = "gray";

const STANDARD_OBJECT_FALLBACK_COLOR: [(&str, &str); 9] = [
    ("company", "blue"),
    ("person", "blue"),
    ("task", "turquoise"),
    ("taskTarget", "turquoise"),
    ("note", "turquoise"),
    ("noteTarget", "turquoise"),
    ("opportunity", "red"),
    ("dashboard", "gray"),
    ("workflowRun", "gray"),
];

fn custom_object_hue(seed: &str) -> &'static str {
    let mut hash: i32 = 0;
    for character in seed.chars() {
        hash = hash
            .wrapping_shl(5)
            .wrapping_sub(hash)
            .wrapping_add(character as i32);
    }
    let colors: Vec<&str> = HUES
        .iter()
        .copied()
        .filter(|hue| *hue != SYSTEM_OBJECT_COLOR)
        .collect();
    let index = (hash.unsigned_abs() as usize) % colors.len();
    colors[index]
}

pub fn object_hue(name_singular: &str, color: Option<&str>, is_system: bool) -> &'static str {
    if is_system {
        return SYSTEM_OBJECT_COLOR;
    }
    if let Some(value) = color.map(str::trim).filter(|value| !value.is_empty()) {
        if let Some(hue) = HUES.iter().copied().find(|hue| *hue == value) {
            return hue;
        }
    }
    if name_singular.is_empty() {
        return SYSTEM_OBJECT_COLOR;
    }
    STANDARD_OBJECT_FALLBACK_COLOR
        .iter()
        .find(|(name, _)| *name == name_singular)
        .map(|(_, hue)| *hue)
        .unwrap_or_else(|| custom_object_hue(name_singular))
}

pub fn object_icon_color(name_singular: &str, color: Option<&str>, is_system: bool) -> String {
    let hue = object_hue(name_singular, color, is_system);
    format!("var(--t-color-{hue}10)")
}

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
        assert_eq!(GRAY8, "var(--t-color-gray8)");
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

    #[test]
    fn icon_button_foreground_matches_the_state_matrix() {
        assert_eq!(icon_button_foreground("ghost", "neutral"), FONT_SECONDARY);
        assert_eq!(icon_button_foreground("outline", "neutral"), FONT_SECONDARY);
        assert_eq!(icon_button_foreground("soft", "neutral"), FONT_SECONDARY);
        assert_eq!(icon_button_foreground("ghost", "accent"), ACCENT_BLUE);
        assert_eq!(icon_button_foreground("ghost", "danger"), DANGER_RED);
        assert_eq!(icon_button_foreground("ghost", "success"), SEMANTIC_GREEN);
        for color in ["neutral", "accent", "danger", "success"] {
            assert_eq!(icon_button_foreground("solid", color), FONT_INVERTED);
        }
    }

    #[test]
    fn icon_button_states_never_shift_the_glyph_foreground() {
        for (variant, color, token) in ICON_BUTTON_FOREGROUND {
            assert_eq!(
                icon_button_foreground(variant, color),
                *token,
                "{variant}/{color} drifted from the css map"
            );
            assert!(resolves(token), "{token} missing from the token tables");
        }
    }

    #[test]
    fn standard_objects_use_the_upstream_fallback_hue() {
        assert_eq!(object_hue("person", None, false), "blue");
        assert_eq!(object_hue("company", None, false), "blue");
        assert_eq!(object_hue("task", None, false), "turquoise");
        assert_eq!(object_hue("note", None, false), "turquoise");
        assert_eq!(object_hue("opportunity", None, false), "red");
        assert_eq!(object_hue("dashboard", None, false), "gray");
        assert_eq!(object_hue("workflowRun", None, false), "gray");
    }

    #[test]
    fn system_objects_and_blank_names_stay_gray() {
        assert_eq!(object_hue("person", None, true), "gray");
        assert_eq!(object_hue("", None, false), "gray");
    }

    #[test]
    fn explicit_object_color_wins_over_the_fallback() {
        assert_eq!(object_hue("person", Some("violet"), false), "violet");
        assert_eq!(object_hue("person", Some("  "), false), "blue");
    }

    #[test]
    fn custom_objects_hash_to_the_upstream_hue() {
        assert_eq!(custom_object_hue("invoice"), "cyan");
        assert_eq!(custom_object_hue("ticket"), "pink");
        assert_eq!(custom_object_hue("lead"), "orange");
        assert_eq!(custom_object_hue("customObject"), "red");
        assert_eq!(custom_object_hue("project"), "blue");
        assert_eq!(custom_object_hue("employee"), "sky");
        assert_eq!(custom_object_hue("product"), "violet");
    }

    #[test]
    fn object_icon_color_uses_the_step_ten_shade() {
        assert_eq!(
            object_icon_color("person", None, false),
            "var(--t-color-blue10)"
        );
        assert_eq!(
            object_icon_color("invoice", None, false),
            "var(--t-color-cyan10)"
        );
        assert_eq!(
            object_icon_color("person", None, true),
            "var(--t-color-gray10)"
        );
    }
}
