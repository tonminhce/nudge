use leptos::prelude::*;

use crate::components::button::join_classes;

pub const SKELETON_CLASS: &str = "skeleton";

#[component]
pub fn Skeleton(
    #[prop(optional)] width: &'static str,
    #[prop(optional)] height: &'static str,
    #[prop(optional)] border_radius: &'static str,
    #[prop(optional)] base_color: &'static str,
    #[prop(optional)] highlight_color: &'static str,
    #[prop(optional, default = true)] animated: bool,
    #[prop(optional)] layout: &'static str,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let class = join_classes(&[
        Some(SKELETON_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let layout = if layout.is_empty() { "block" } else { layout };
    let mut style = String::new();
    if !width.is_empty() {
        style.push_str(&format!("width: {width};"));
    }
    if !height.is_empty() {
        style.push_str(&format!("height: {height};"));
    }
    if !border_radius.is_empty() {
        style.push_str(&format!("border-radius: {border_radius};"));
    }
    if !base_color.is_empty() {
        style.push_str(&format!("--skeleton-base-color: {base_color};"));
    }
    if !highlight_color.is_empty() {
        style.push_str(&format!("--skeleton-highlight-color: {highlight_color};"));
    }
    view! {
        <span
            class=class
            aria-hidden="true"
            data-skeleton=""
            data-animated=animated.then_some("")
            data-layout=layout
            style=style
        >
            {if layout == "inline" { Some("\u{200c}") } else { None }}
        </span>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animated_skeleton_emits_the_upstream_data_and_style_contract() {
        let out = (view! {
            <Skeleton width="120px" height="16px" border_radius="50%" base_color="red" highlight_color="blue" />
        })
        .into_view()
        .to_html();
        assert!(out.contains("class=\"skeleton\""), "{out}");
        assert!(out.contains("data-skeleton=\"\""), "{out}");
        assert!(out.contains("data-animated=\"\""), "{out}");
        assert!(out.contains("data-layout=\"block\""), "{out}");
        assert!(out.contains("width: 120px"), "{out}");
        assert!(out.contains("height: 16px"), "{out}");
        assert!(out.contains("--skeleton-base-color: red"), "{out}");
        assert!(out.contains("--skeleton-highlight-color: blue"), "{out}");
    }

    #[test]
    fn static_and_inline_skeleton_states_match_the_upstream_contract() {
        let static_out = (view! { <Skeleton animated=false width="40px" /> })
            .into_view()
            .to_html();
        assert!(!static_out.contains("data-animated"), "{static_out}");
        let inline_out = (view! { <Skeleton layout="inline" animated=false /> })
            .into_view()
            .to_html();
        assert!(
            inline_out.contains("data-layout=\"inline\""),
            "{inline_out}"
        );
        assert!(inline_out.contains("\u{200c}"), "{inline_out}");
    }
}
