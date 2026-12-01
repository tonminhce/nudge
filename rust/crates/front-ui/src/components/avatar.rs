use leptos::prelude::*;

use crate::components::button::join_classes;
use crate::tokens::{color, Scheme, HUES};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AvatarSize {
    Xxl,
    Xl,
    Lg,
    #[default]
    Md,
    Sm,
    Xs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AvatarShape {
    #[default]
    Square,
    RoundedSquare,
    Circle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AvatarVariant {
    #[default]
    Soft,
    Outline,
}

impl AvatarSize {
    pub fn as_str(self) -> &'static str {
        match self {
            AvatarSize::Xxl => "xxl",
            AvatarSize::Xl => "xl",
            AvatarSize::Lg => "lg",
            AvatarSize::Md => "md",
            AvatarSize::Sm => "sm",
            AvatarSize::Xs => "xs",
        }
    }

    pub fn width(self) -> &'static str {
        match self {
            AvatarSize::Xxl => "40px",
            AvatarSize::Xl => "32px",
            AvatarSize::Lg => "24px",
            AvatarSize::Md => "16px",
            AvatarSize::Sm => "14px",
            AvatarSize::Xs => "12px",
        }
    }

    pub fn font_size(self) -> &'static str {
        match self {
            AvatarSize::Xxl => "16px",
            AvatarSize::Xl => "16px",
            AvatarSize::Lg => "13px",
            AvatarSize::Md => "12px",
            AvatarSize::Sm => "10px",
            AvatarSize::Xs => "8px",
        }
    }
}

impl AvatarShape {
    pub fn as_str(self) -> &'static str {
        match self {
            AvatarShape::Square => "square",
            AvatarShape::RoundedSquare => "rounded-square",
            AvatarShape::Circle => "circle",
        }
    }
}

impl AvatarVariant {
    pub fn as_str(self) -> &'static str {
        match self {
            AvatarVariant::Soft => "soft",
            AvatarVariant::Outline => "outline",
        }
    }
}

pub const AVATAR_ROOT_CLASS: &str = "t-avatar-root";
pub const AVATAR_IMAGE_CLASS: &str = "t-avatar-image";
pub const AVATAR_FALLBACK_CLASS: &str = "t-avatar-fallback";

const ROOT_LAYOUT: &str =
    "display: flex; align-items: center; justify-content: center; flex-shrink: 0; overflow: hidden;";

const FALLBACK_LAYOUT: &str = "display: flex; font-weight: var(--t-font-weight-medium)";

pub fn get_avatar_initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default()
}

fn to_int32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let n = x.trunc();
    let m = n.rem_euclid(4294967296.0);
    if m >= 2147483648.0 {
        (m - 4294967296.0) as i32
    } else {
        m as i32
    }
}

fn js_hash(s: &str) -> f64 {
    let mut h: f64 = 0.0;
    for unit in s.encode_utf16() {
        let c = unit as f64;
        let shifted = ((to_int32(h) as u32).wrapping_mul(32)) as i32;
        h = c + (shifted as f64 - h);
    }
    h
}

pub fn string_to_theme_color(string: &str) -> &'static str {
    let index = js_hash(string).abs().rem_euclid(HUES.len() as f64) as usize;
    HUES[index]
}

pub fn string_to_theme_color_p3(string: &str, variant: u8, scheme: Scheme) -> Option<&'static str> {
    let hue = string_to_theme_color(string);
    color(scheme, hue, variant)
}

#[component]
pub fn Avatar(
    #[prop(optional, into)] name: String,
    #[prop(optional, into)] color_seed: String,
    #[prop(optional)] size: Option<AvatarSize>,
    #[prop(optional)] shape: Option<AvatarShape>,
    #[prop(optional)] variant: Option<AvatarVariant>,
    #[prop(optional, into)] image_url: String,
    #[prop(optional)] pulsing: bool,
    #[prop(optional)] ring: bool,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let size = size.unwrap_or_default();
    let shape = shape.unwrap_or_default();
    let variant = variant.unwrap_or_default();
    let initial = get_avatar_initial(&name);
    let color_seed = if color_seed.is_empty() {
        name.clone()
    } else {
        color_seed
    };
    let hue = string_to_theme_color(&color_seed);
    let text_variant: u8 = 12;
    let background_variant: u8 = if variant == AvatarVariant::Outline {
        5
    } else {
        4
    };
    let border_variant: u8 = 6;
    let root_class = join_classes(&[
        Some(AVATAR_ROOT_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let style = if initial.is_empty() {
        format!(
            "{layout} block-size: {w}; inline-size: {w}; font-size: {f}; \
             --tw-avatar-color: var(--t-font-color-tertiary); \
             --tw-avatar-background: var(--t-background-transparent-light); \
             --tw-avatar-border: none;",
            layout = ROOT_LAYOUT,
            w = size.width(),
            f = size.font_size(),
        )
    } else {
        format!(
            "{layout} block-size: {w}; inline-size: {w}; font-size: {f}; \
             --tw-avatar-color: var(--t-color-{hue}{tv}); \
             --tw-avatar-background: var(--t-color-{hue}{bv}); \
             --tw-avatar-border: {border};",
            layout = ROOT_LAYOUT,
            w = size.width(),
            f = size.font_size(),
            tv = text_variant,
            bv = background_variant,
            border = if variant == AvatarVariant::Outline {
                format!("1px solid var(--t-color-{hue}{bvv})", bvv = border_variant)
            } else {
                "none".to_string()
            },
        )
    };
    let img = !image_url.is_empty();
    let alt = name.clone();
    let fallback = if initial.is_empty() {
        "-".to_owned()
    } else {
        initial.clone()
    };
    view! {
        <span
            class=root_class
            style=style
            data-size=size.as_str()
            data-shape=shape.as_str()
            data-pulsing=pulsing.then_some("")
            data-ring=ring.then_some("")
        >
            {img.then(|| view! { <img class=AVATAR_IMAGE_CLASS alt=alt src=image_url /> })}
            <span
                class=AVATAR_FALLBACK_CLASS
                style=FALLBACK_LAYOUT
                aria-hidden="true"
            >
                {fallback}
            </span>
        </span>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_initial_matches_upstream_get_avatar_initial() {
        assert_eq!(get_avatar_initial("tony"), "T".to_string());
        assert_eq!(get_avatar_initial("  alice "), "A".to_string());
        assert_eq!(get_avatar_initial(""), "".to_string());
    }

    #[test]
    fn seeded_color_matches_upstream_hash() {
        assert_eq!(string_to_theme_color("tony"), "grass");
        assert_eq!(string_to_theme_color("Alice"), "purple");
        assert_eq!(string_to_theme_color("Bob"), "blue");
        assert_eq!(string_to_theme_color(""), "red");
        assert_eq!(string_to_theme_color("Company X"), "brown");
        assert_eq!(string_to_theme_color("jane.doe@example.com"), "blue");
    }

    #[test]
    fn seeded_colors_resolve_against_the_token_sheets() {
        assert_eq!(
            string_to_theme_color_p3("tony", 12, Scheme::Light),
            color(Scheme::Light, "grass", 12)
        );
        assert_eq!(
            string_to_theme_color_p3("Alice", 4, Scheme::Dark),
            color(Scheme::Dark, "purple", 4)
        );
        for hue in HUES {
            assert!(color(Scheme::Light, hue, 4).is_some(), "missing {hue}4");
            assert!(color(Scheme::Dark, hue, 4).is_some(), "missing dark {hue}4");
        }
    }

    #[test]
    fn the_reference_bob_diaz_id_seeds_the_pale_cyan_chip() {
        assert_eq!(
            string_to_theme_color("bc41a498-9c3b-44b7-a7b4-29d3b31af2ed"),
            "cyan"
        );
        assert_eq!(
            string_to_theme_color_p3("bc41a498-9c3b-44b7-a7b4-29d3b31af2ed", 4, Scheme::Light),
            color(Scheme::Light, "cyan", 4)
        );
        assert_eq!(
            string_to_theme_color_p3("bc41a498-9c3b-44b7-a7b4-29d3b31af2ed", 12, Scheme::Light),
            color(Scheme::Light, "cyan", 12)
        );
        assert_eq!(
            string_to_theme_color("3334c409-eb3a-4d49-b367-dc926b621f1f"),
            "red"
        );
    }

    #[test]
    fn avatar_size_metrics_match_upstream() {
        let expected = [
            (AvatarSize::Xxl, "40px", "16px"),
            (AvatarSize::Xl, "32px", "16px"),
            (AvatarSize::Lg, "24px", "13px"),
            (AvatarSize::Md, "16px", "12px"),
            (AvatarSize::Sm, "14px", "10px"),
            (AvatarSize::Xs, "12px", "8px"),
        ];
        for (size, width, font) in expected {
            assert_eq!(size.width(), width);
            assert_eq!(size.font_size(), font);
        }
    }

    #[test]
    fn avatar_emits_classes_sizes_and_seed_colors() {
        let out = (view! { <Avatar name="tony" size=AvatarSize::Lg shape=AvatarShape::Circle ring=true pulsing=true/> })
            .into_view()
            .to_html();
        assert!(out.contains(AVATAR_ROOT_CLASS), "{out}");
        assert!(out.contains("<span"), "{out}");
        assert!(!out.contains("<div"), "{out}");
        assert!(out.contains(AVATAR_FALLBACK_CLASS), "{out}");
        assert!(out.contains("data-size=\"lg\""), "{out}");
        assert!(out.contains("data-shape=\"circle\""), "{out}");
        assert!(out.contains("data-pulsing"), "{out}");
        assert!(out.contains("data-ring"), "{out}");
        assert!(out.contains("block-size: 24px"), "{out}");
        assert!(
            out.contains("--tw-avatar-color: var(--t-color-grass12)"),
            "{out}"
        );
        assert!(
            out.contains("--tw-avatar-background: var(--t-color-grass4)"),
            "{out}"
        );
    }

    #[test]
    fn outline_variant_adds_a_border() {
        let out = (view! { <Avatar name="Bob" variant=AvatarVariant::Outline/> })
            .into_view()
            .to_html();
        assert!(
            out.contains("--tw-avatar-background: var(--t-color-blue5)"),
            "{out}"
        );
        assert!(
            out.contains("--tw-avatar-border: 1px solid var(--t-color-blue6)"),
            "{out}"
        );
    }

    #[test]
    fn image_slot_renders_with_fallback_behind() {
        let out = (view! { <Avatar name="A" image_url="/a.png"/> })
            .into_view()
            .to_html();
        assert!(out.contains(AVATAR_IMAGE_CLASS), "{out}");
        assert!(out.contains("src=\"/a.png\""), "{out}");
        assert!(out.contains(AVATAR_FALLBACK_CLASS), "{out}");
    }

    #[test]
    fn empty_name_falls_back_to_the_upstream_dash_glyph_and_neutral_tokens() {
        let out = (view! { <Avatar name="" size=AvatarSize::Sm shape=AvatarShape::Circle/> })
            .into_view()
            .to_html();
        assert!(out.contains(AVATAR_FALLBACK_CLASS), "{out}");
        assert!(out.contains(">-<"), "{out}");
        assert!(
            out.contains("--tw-avatar-color: var(--t-font-color-tertiary)"),
            "{out}"
        );
        assert!(
            out.contains("--tw-avatar-background: var(--t-background-transparent-light)"),
            "{out}"
        );
        assert!(out.contains("--tw-avatar-border: none"), "{out}");
    }

    #[test]
    fn color_seed_overrides_the_name_used_for_the_hue() {
        let seeded = (view! { <Avatar name="Bob Diaz" color_seed="tony"/> })
            .into_view()
            .to_html();
        let unseeded = (view! { <Avatar name="Bob Diaz"/> }).into_view().to_html();
        assert!(
            seeded.contains("--tw-avatar-color: var(--t-color-grass12)"),
            "{seeded}"
        );
        assert!(
            seeded.contains("--tw-avatar-background: var(--t-color-grass4)"),
            "{seeded}"
        );
        assert!(
            unseeded.contains("--tw-avatar-color: var(--t-color-purple12)"),
            "{unseeded}"
        );
    }

    #[test]
    fn avatar_root_matches_the_upstream_span_structure() {
        let out = (view! { <Avatar name="tony" size=AvatarSize::Lg/> })
            .into_view()
            .to_html();
        assert!(out.contains("<span"), "{out}");
        assert!(!out.contains("<div"), "{out}");
        assert!(out.contains("display: flex"), "{out}");
        assert!(out.contains("align-items: center"), "{out}");
        assert!(out.contains("justify-content: center"), "{out}");
        assert!(
            out.contains("font-weight: var(--t-font-weight-medium)"),
            "{out}"
        );
    }

    #[test]
    fn avatar_names_may_be_dynamic() {
        let out = (view! { <Avatar name=String::from("Ada Lovelace") size=AvatarSize::Md/> })
            .into_view()
            .to_html();
        assert!(out.contains("data-size=\"md\""), "{out}");
        assert!(out.contains(">A</span>"), "{out}");
    }
}
