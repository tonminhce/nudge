use leptos::callback::Callable;
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::wasm_bindgen::JsCast;

use crate::components::button::join_classes;
use crate::components::next_dom_id;

pub const COLLAPSIBLE_CLASS: &str = "t-collapsible";
pub const COLLAPSIBLE_TRIGGER_CLASS: &str = "t-collapsible-trigger";
pub const COLLAPSIBLE_CONTENT_CLASS: &str = "t-collapsible-content";
pub const COLLAPSIBLE_CONTAINED_CLASS: &str = "t-collapsible-contained";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CollapsibleDimension {
    #[default]
    Height,
    Width,
}

impl CollapsibleDimension {
    fn as_str(self) -> &'static str {
        match self {
            Self::Height => "height",
            Self::Width => "width",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CollapsibleDuration {
    Instant,
    Fast,
    #[default]
    Normal,
    Slow,
}

impl CollapsibleDuration {
    fn as_str(self) -> &'static str {
        match self {
            Self::Instant => "instant",
            Self::Fast => "fast",
            Self::Normal => "normal",
            Self::Slow => "slow",
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn milliseconds(self) -> u32 {
        match self {
            Self::Instant => 75,
            Self::Fast => 150,
            Self::Normal => 300,
            Self::Slow => 1500,
        }
    }
}

#[component]
pub fn Collapsible(
    trigger: AnyView,
    content: AnyView,
    #[prop(optional, into)] open: Signal<bool>,
    #[prop(optional, into)] on_open_change: Option<Callback<bool>>,
    #[prop(optional)] dimension: Option<CollapsibleDimension>,
    #[prop(optional)] duration: Option<CollapsibleDuration>,
    #[prop(optional)] class: &'static str,
    #[prop(optional)] id: &'static str,
) -> impl IntoView {
    let dimension = dimension.unwrap_or_default();
    let duration = duration.unwrap_or_default();
    let mounted = RwSignal::new(open.get_untracked());
    let entered = RwSignal::new(if cfg!(target_arch = "wasm32") {
        false
    } else {
        open.get_untracked()
    });
    #[cfg(target_arch = "wasm32")]
    let was_open = RwSignal::new(false);
    let content_ref = NodeRef::<leptos::html::Div>::new();
    let root_class = join_classes(&[
        Some(COLLAPSIBLE_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let base_id = if id.is_empty() {
        next_dom_id("t-collapsible")
    } else {
        id.to_string()
    };
    let trigger_id = format!("{base_id}-trigger");
    let content_id = format!("{base_id}-content");

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let is_open = open.get();
        if is_open {
            mounted.set(true);
            if !was_open.get_untracked() {
                entered.set(false);
                request_animation_frame(move || {
                    if !open.get_untracked() {
                        return;
                    }
                    if let Some(content) = content_ref.get_untracked() {
                        let dimension_size = if dimension == CollapsibleDimension::Height {
                            content.scroll_height()
                        } else {
                            content.scroll_width()
                        };
                        let _ = content
                            .unchecked_ref::<web_sys::HtmlElement>()
                            .style()
                            .set_property(
                                if dimension == CollapsibleDimension::Height {
                                    "--collapsible-panel-height"
                                } else {
                                    "--collapsible-panel-width"
                                },
                                &format!("{dimension_size}px"),
                            );
                    }
                    entered.set(true);
                });
            }
        } else if was_open.get_untracked() {
            entered.set(false);
            if crate::components::overlay_support::prefers_reduced_motion() {
                mounted.set(false);
            } else {
                crate::spawn_scoped(async move {
                    gloo_timers::future::TimeoutFuture::new(duration.milliseconds()).await;
                    if !open.get_untracked() {
                        mounted.set(false);
                    }
                });
            }
        }
        was_open.set(is_open);
    });

    view! {
        <div
            class=root_class
            data-state=move || if open.get() { "open" } else { "closed" }
        >
            <button
                id=trigger_id.clone()
                type="button"
                class=COLLAPSIBLE_TRIGGER_CLASS
                aria-expanded=move || open.get().to_string()
                aria-controls=content_id.clone()
                data-state=move || if open.get() { "open" } else { "closed" }
                on:click=move |_| {
                    if let Some(on_open_change) = on_open_change {
                        on_open_change.run(!open.get());
                    }
                }
            >
                {trigger}
            </button>
            <div
                node_ref=content_ref
                id=content_id
                class=COLLAPSIBLE_CONTENT_CLASS
                role="region"
                aria-labelledby=trigger_id
                data-state=move || if open.get() { "open" } else { "closed" }
                data-dimension=dimension.as_str()
                data-duration=duration.as_str()
                data-starting-style=move || (open.get() && !entered.get()).then_some("")
                data-ending-style=move || (!open.get() && mounted.get()).then_some("")
                hidden=move || !mounted.get()
            >
                <div class=COLLAPSIBLE_CONTAINED_CLASS data-dimension=dimension.as_str()>
                    {content}
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_collapsible_links_trigger_and_region() {
        let out = (view! {
            <Collapsible
                open=true
                id="details-collapsible"
                class="details"
                trigger=view! { "Details" }.into_any()
                content=view! { "More information" }.into_any()
            />
        })
        .into_view()
        .to_html();
        assert!(out.contains("class=\"t-collapsible details\""), "{out}");
        assert!(out.contains("data-state=\"open\""), "{out}");
        assert!(out.contains("type=\"button\""), "{out}");
        assert!(out.contains("aria-expanded=\"true\""), "{out}");
        assert!(
            out.contains("aria-controls=\"details-collapsible-content\""),
            "{out}"
        );
        assert!(out.contains("id=\"details-collapsible-trigger\""), "{out}");
        assert!(out.contains("role=\"region\""), "{out}");
        assert!(
            out.contains("aria-labelledby=\"details-collapsible-trigger\""),
            "{out}"
        );
        assert!(out.contains(">Details<"), "{out}");
        assert!(out.contains(">More information<"), "{out}");
        assert!(!out.contains("hidden"), "{out}");
    }

    #[test]
    fn closed_collapsible_hides_content() {
        let out = (view! {
            <Collapsible
                trigger=view! { "Show" }.into_any()
                content=view! { "Hidden body" }.into_any()
            />
        })
        .into_view()
        .to_html();
        assert!(out.contains("class=\"t-collapsible\""), "{out}");
        assert!(out.contains("data-state=\"closed\""), "{out}");
        assert!(out.contains("aria-expanded=\"false\""), "{out}");
        assert!(out.contains("hidden"), "{out}");
        assert!(out.contains(">Hidden body<"), "{out}");
    }

    #[test]
    fn signal_and_open_change_callback_compile_through_props_builder() {
        let (open, set_open) = signal(false);
        let props = CollapsibleProps::builder()
            .open(open)
            .on_open_change(move |next: bool| set_open.set(next))
            .trigger(view! { "Show" }.into_any())
            .content(view! { "Body" }.into_any())
            .build();
        let out = Collapsible(props).into_view().to_html();
        assert!(out.contains("aria-expanded=\"false\""), "{out}");
        assert!(out.contains("hidden"), "{out}");

        set_open.set(true);
        let out = Collapsible(
            CollapsibleProps::builder()
                .open(open)
                .trigger(view! { "Show" }.into_any())
                .content(view! { "Body" }.into_any())
                .build(),
        )
        .into_view()
        .to_html();
        assert!(out.contains("aria-expanded=\"true\""), "{out}");
        assert!(!out.contains("hidden"), "{out}");
    }
}
