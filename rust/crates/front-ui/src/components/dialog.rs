use leptos::children::{ToChildren, TypedChildrenFn};
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use leptos::{ev, leptos_dom::helpers::window_event_listener};

use crate::components::button::join_classes;
use crate::components::next_dom_id;
use crate::components::overlay_support::overlay_portal;
#[cfg(target_arch = "wasm32")]
use crate::components::overlay_support::trap_focus;
#[cfg(target_arch = "wasm32")]
use crate::components::overlay_support::{
    acquire_scroll_lock, document, focus_first, hide_modal_background, is_top_overlay,
    keyboard_key, next_overlay_id, overlay_top_signal, push_overlay, release_scroll_lock,
    remove_overlay, restore_focus, restore_modal_background,
};
use crate::components::theme::{color_scheme_style, theme_class, ThemeState};
use crate::icons::IconX;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ModalSize {
    Sm,
    Compact,
    #[default]
    Md,
    Lg,
    Xl,
    Fullscreen,
}

impl ModalSize {
    pub fn as_str(self) -> &'static str {
        match self {
            ModalSize::Sm => "sm",
            ModalSize::Compact => "compact",
            ModalSize::Md => "md",
            ModalSize::Lg => "lg",
            ModalSize::Xl => "xl",
            ModalSize::Fullscreen => "fullscreen",
        }
    }

    pub fn width_token(self) -> &'static str {
        match self {
            ModalSize::Sm => "--t-modal-size-sm-width",
            ModalSize::Compact => "--t-modal-size-compact-width",
            ModalSize::Md => "--t-modal-size-md-width",
            ModalSize::Lg => "--t-modal-size-lg-width",
            ModalSize::Xl => "--t-modal-size-xl-width",
            ModalSize::Fullscreen => "--t-modal-size-fullscreen-width",
        }
    }
}

pub const DIALOG_BACKDROP_CLASS: &str = "t-dialog-backdrop";
pub const DIALOG_VIEWPORT_CLASS: &str = "t-dialog-viewport";
pub const DIALOG_POPUP_CLASS: &str = "t-dialog-popup";
pub const DIALOG_HEADER_CLASS: &str = "t-dialog-header";
pub const DIALOG_BODY_CLASS: &str = "t-dialog-body";
pub const DIALOG_FOOTER_CLASS: &str = "t-dialog-footer";
pub const DIALOG_TITLE_CLASS: &str = "t-dialog-title";
pub const DIALOG_DESCRIPTION_CLASS: &str = "t-dialog-description";
pub const DIALOG_CLOSE_CLASS: &str = "t-dialog-close";

#[component]
pub fn Modal(
    #[prop(into)] title: leptos::prelude::TextProp,
    #[prop(optional)] description: &'static str,
    #[prop(optional)] size: Option<ModalSize>,
    #[prop(optional, into)] open: Option<Signal<bool>>,
    #[prop(optional)] default_open: bool,
    #[prop(optional, into)] on_open_change: Option<Callback<bool>>,
    #[prop(optional)] children: Option<ChildrenFn>,
    #[prop(optional)] footer: Option<ChildrenFn>,
    #[prop(optional, default = true)] backdrop: bool,
    #[prop(optional)] class: &'static str,
    #[prop(optional)] close: Option<Callback<()>>,
    #[prop(optional)] close_label: &'static str,
) -> impl IntoView {
    let controlled = open.is_some();
    let (internal_open, set_internal_open) = signal(default_open);
    let open = open.unwrap_or(internal_open.into());
    let request_open_change = move |next: bool| {
        if let Some(on_open_change) = on_open_change {
            on_open_change.run(next);
        }
        if !controlled {
            set_internal_open.set(next);
        }
    };
    let size = size.unwrap_or_default();
    let theme = use_context::<ThemeState>();
    let viewport_class = join_classes(&[
        Some(DIALOG_VIEWPORT_CLASS),
        theme.map(|theme| theme_class(theme.scheme)),
    ]);
    let viewport_style = theme.map(|theme| color_scheme_style(theme.scheme));
    let popup_class = join_classes(&[
        Some(DIALOG_POPUP_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let style = format!("inline-size: var({});", size.width_token());
    let children_slot = StoredValue::new_local(children);
    let footer_slot = StoredValue::new_local(footer);
    let popup_ref = NodeRef::<leptos::html::Div>::new();
    #[cfg(target_arch = "wasm32")]
    let previous_focus = RwSignal::new(None::<web_sys::Element>);
    #[cfg(target_arch = "wasm32")]
    let was_open = RwSignal::new(false);
    let mounted = RwSignal::new(open.get_untracked());
    let entered = RwSignal::new(if cfg!(target_arch = "wasm32") {
        false
    } else {
        open.get_untracked()
    });
    #[cfg(target_arch = "wasm32")]
    let overlay_id = next_overlay_id();

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let is_open = open.get();
        if is_open {
            mounted.set(true);
            if !was_open.get_untracked() {
                entered.set(false);
                let active = document()
                    .and_then(|document| document.active_element())
                    .and_then(|element| element.dyn_into::<web_sys::Element>().ok());
                previous_focus.set(active);
                push_overlay(overlay_id);
                acquire_scroll_lock();
            }
        } else {
            entered.set(false);
            if was_open.get_untracked() {
                remove_overlay(overlay_id);
                release_scroll_lock();
                restore_modal_background(overlay_id);
                restore_focus(previous_focus.get_untracked());
            }
            crate::spawn_scoped(async move {
                gloo_timers::future::TimeoutFuture::new(300).await;
                if !open.get_untracked() {
                    mounted.set(false);
                }
            });
        }
        was_open.set(is_open);
    });

    #[cfg(target_arch = "wasm32")]
    let (overlay_top, overlay_top_handle) = overlay_top_signal(overlay_id);
    #[cfg(target_arch = "wasm32")]
    on_cleanup(move || overlay_top_handle.remove());
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let is_open = open.get();
        let is_top = overlay_top.get();
        if !is_open || !is_top || entered.get_untracked() {
            return;
        }
        request_animation_frame(move || {
            if !open.get_untracked() || !is_top_overlay(overlay_id) {
                return;
            }
            if let Some(popup) = popup_ref.get_untracked() {
                focus_first(popup.as_ref());
                hide_modal_background(overlay_id, popup.as_ref());
            }
            entered.set(true);
        });
    });

    #[cfg(not(target_arch = "wasm32"))]
    let request_close = move || request_open_change(false);
    #[cfg(target_arch = "wasm32")]
    let request_close = move || {
        request_open_change(false);
        if open.get_untracked() {
            return;
        }
        entered.set(false);
        if was_open.get_untracked() {
            was_open.set(false);
            remove_overlay(overlay_id);
            release_scroll_lock();
            restore_modal_background(overlay_id);
            restore_focus(previous_focus.get_untracked());
        }
        crate::spawn_scoped(async move {
            gloo_timers::future::TimeoutFuture::new(300).await;
            if !open.get_untracked() {
                mounted.set(false);
            }
        });
    };

    #[cfg(target_arch = "wasm32")]
    on_cleanup(move || {
        remove_overlay(overlay_id);
        if was_open.get_untracked() {
            release_scroll_lock();
            restore_modal_background(overlay_id);
            restore_focus(previous_focus.get_untracked());
        }
    });

    #[cfg(target_arch = "wasm32")]
    {
        let popup_for_keydown = popup_ref;
        let key_handle = window_event_listener(ev::keydown, move |event| {
            let key = keyboard_key(event.as_ref());
            if !open.get_untracked() || !is_top_overlay(overlay_id) {
                return;
            }
            if key.as_deref() == Some("Escape") {
                event.prevent_default();
                event.stop_propagation();
                event.stop_immediate_propagation();
                request_close();
                return;
            }
            if let Some(popup) = popup_for_keydown.get_untracked() {
                trap_focus(&event, popup.as_ref());
            }
        });
        on_cleanup(move || key_handle.remove());
    }

    let base_id = next_dom_id("t-dialog");
    let title_id = format!("{base_id}-title");
    let description_id = format!("{base_id}-description");
    let has_description = !description.is_empty();

    let portal_children = TypedChildrenFn::<AnyView>::to_children(move || {
        let title = title.clone();
        let title_id = title_id.clone();
        let description_id = description_id.clone();
        let popup_class = popup_class.clone();
        let style = style.clone();
        let viewport_class = viewport_class.clone();
        let viewport_style = viewport_style.clone();
        overlay_portal(move || {
            let body = children_slot.with_value(|children| children.clone());
            let footer = footer_slot.with_value(|footer| footer.clone());
            let body = body.unwrap_or_else(|| ChildrenFn::to_children(|| ()));
            let title_for_heading = title.clone();
            view! {
                {if backdrop {
                    Some(view! {
                        <div
                            class=DIALOG_BACKDROP_CLASS
                            role="presentation"
                            data-starting-style=move || (open.get() && !entered.get()).then_some("")
                            data-ending-style=move || (!open.get() && mounted.get()).then_some("")
                        ></div>
                    })
                } else {
                    None
                }}
                <div
                    class=viewport_class.clone()
                    role="presentation"
                    style=viewport_style.clone()
                    data-backdrop-hidden=if backdrop { "false" } else { "true" }
                    data-state=move || {
                        if entered.get() {
                            "open"
                        } else {
                            "closed"
                        }
                    }
                    inert=move || (!open.get()).then_some("")
                    on:click=move |_| request_close()
                >
                    <div
                        node_ref=popup_ref
                        class=popup_class.clone()
                        style=style.clone()
                        data-size=size.as_str()
                        role="dialog"
                        data-starting-style=move || (open.get() && !entered.get()).then_some("")
                        data-ending-style=move || (!open.get() && mounted.get()).then_some("")
                        aria-labelledby=title_id.clone()
                        aria-describedby=has_description.then_some(description_id.clone())
                        tabindex="-1"
                        on:click=|event| event.stop_propagation()
                    >
                        <div class=DIALOG_HEADER_CLASS>
                            <h2 id=title_id.clone() class=DIALOG_TITLE_CLASS>{move || title_for_heading.get().to_string()}</h2>
                            {close.map(|close| view! {
                                <button
                                    type="button"
                                    class=DIALOG_CLOSE_CLASS
                                    aria-label=close_label
                                    data-variant="ghost"
                                    data-color="neutral"
                                    data-size="md"
                                    data-shape="square"
                                    data-icon-size="md"
                                    on:click=move |_| close.run(())
                                >
                                    <IconX size=16 />
                                </button>
                            })}
                            {if has_description {
                                Some(view! { <p id=description_id.clone() class=DIALOG_DESCRIPTION_CLASS>{description}</p> })
                            } else {
                                None
                            }}
                        </div>
                        <div class=DIALOG_BODY_CLASS>{move || body()}</div>
                        {footer.map(|footer| view! { <div class=DIALOG_FOOTER_CLASS>{move || footer()}</div> })}
                    </div>
                </div>
            }
            .into_view()
            .into_any()
        })
        .into_view()
        .into_any()
    });

    view! {
        {Show(
            ShowProps::builder()
                .children(portal_children)
                .when(move || mounted.get())
                .fallback(|| view! { <span hidden></span> })
                .build(),
        )}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modal_uses_dialog_classes_and_modal_size_tokens() {
        let out = (view! {
            <Modal title="Confirm" size=ModalSize::Lg open=true description="Body copy">
                {"content"}
            </Modal>
        })
        .into_view()
        .to_html();
        assert!(out.contains("role=\"dialog\""), "{out}");
        assert!(!out.contains("aria-modal"), "{out}");
        assert!(out.contains("role=\"presentation\""), "{out}");
        assert!(out.contains(DIALOG_VIEWPORT_CLASS), "{out}");
        assert!(out.contains(DIALOG_POPUP_CLASS), "{out}");
        assert!(out.contains(DIALOG_BACKDROP_CLASS), "{out}");
        assert!(out.contains(DIALOG_HEADER_CLASS), "{out}");
        assert!(out.contains(DIALOG_TITLE_CLASS), "{out}");
        assert!(out.contains(">Confirm<"), "{out}");
        assert!(out.contains(DIALOG_DESCRIPTION_CLASS), "{out}");
        assert!(out.contains("data-size=\"lg\""), "{out}");
        assert!(
            out.contains("inline-size: var(--t-modal-size-lg-width)"),
            "{out}"
        );
        assert!(out.contains("data-state=\"open\""), "{out}");
        assert!(out.contains(DIALOG_BODY_CLASS), "{out}");
        assert!(out.contains(">content<"), "{out}");
        assert!(out.contains("aria-labelledby=\"t-dialog-"), "{out}");
        assert!(out.contains("aria-describedby=\"t-dialog-"), "{out}");
    }

    #[test]
    fn modal_default_size_is_md() {
        let out = (view! { <Modal title="T" default_open=true /> })
            .into_view()
            .to_html();
        assert!(out.contains("data-size=\"md\""), "{out}");
        assert!(out.contains("var(--t-modal-size-md-width)"), "{out}");
        assert!(out.contains("data-state=\"open\""), "{out}");
    }

    #[test]
    fn closed_modal_is_not_mounted() {
        let out = (view! { <Modal title="T"/> }).into_view().to_html();
        assert!(!out.contains(DIALOG_VIEWPORT_CLASS), "{out}");
        assert!(!out.contains("role=\"dialog\""), "{out}");
    }

    #[test]
    fn backdrop_precedes_the_viewport_so_it_cannot_cover_the_popup() {
        let out = (view! { <Modal title="T" default_open=true /> })
            .into_view()
            .to_html();
        let backdrop = out
            .find(DIALOG_BACKDROP_CLASS)
            .expect("backdrop must be rendered");
        let viewport = out
            .find(DIALOG_VIEWPORT_CLASS)
            .expect("viewport must be rendered");
        assert!(
            backdrop < viewport,
            "backdrop must be emitted before the viewport: {out}"
        );
        assert!(out.contains("data-backdrop-hidden=\"false\""), "{out}");
        assert!(!out.contains("hidden=\"\""), "{out}");
    }

    #[test]
    fn backdrop_less_modal_marks_the_viewport_click_through() {
        let out = (view! { <Modal title="T" default_open=true backdrop=false /> })
            .into_view()
            .to_html();
        assert!(out.contains("data-backdrop-hidden=\"true\""), "{out}");
        assert!(
            !out.contains(DIALOG_BACKDROP_CLASS),
            "backdrop-less modal must omit the backdrop element, not hide it: {out}"
        );
        assert!(out.contains(DIALOG_VIEWPORT_CLASS), "{out}");
        assert!(out.contains(DIALOG_POPUP_CLASS), "{out}");
    }

    #[test]
    fn modal_footer_slot_renders() {
        let out = (view! {
            <Modal title="T" default_open=true footer=ChildrenFn::to_children(|| view! { <div class="f">{"Foot"}</div> }) />
        })
        .into_view()
        .to_html();
        assert!(out.contains(DIALOG_FOOTER_CLASS), "{out}");
        assert!(out.contains(">Foot<"), "{out}");
    }

    #[test]
    fn every_modal_size_maps_to_a_token() {
        let expected = [
            (ModalSize::Sm, "--t-modal-size-sm-width"),
            (ModalSize::Compact, "--t-modal-size-compact-width"),
            (ModalSize::Md, "--t-modal-size-md-width"),
            (ModalSize::Lg, "--t-modal-size-lg-width"),
            (ModalSize::Xl, "--t-modal-size-xl-width"),
            (ModalSize::Fullscreen, "--t-modal-size-fullscreen-width"),
        ];
        for (size, token) in expected {
            assert_eq!(size.width_token(), token);
            assert!(
                crate::tokens::token(crate::tokens::Scheme::Light, token).is_some(),
                "{token} must exist in the token sheet"
            );
        }
    }
}
