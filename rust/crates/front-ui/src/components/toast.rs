use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

use crate::components::button::join_classes;
use crate::components::next_dom_id;
use crate::icons::Icon;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ToastTone {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl ToastTone {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    pub fn is_alert(self) -> bool {
        self == Self::Error
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            Self::Info => "info-circle",
            Self::Success => "square-rounded-check",
            Self::Warning => "alert-triangle",
            Self::Error => "alert-triangle",
        }
    }

    pub fn aria_label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Success => "Success",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }

    pub fn icon_color(self) -> &'static str {
        match self {
            Self::Info => "color(display-p3 .276 .384 .837)",
            Self::Success => "color(display-p3 .297 .637 .581)",
            Self::Warning => "color(display-p3 .6 .45 .1)",
            Self::Error => "color(display-p3 .8 .2 .2)",
        }
    }

    pub fn countdown_color(self) -> &'static str {
        match self {
            Self::Info => "var(--t-snack-bar-info-background-color)",
            Self::Success => "var(--t-snack-bar-success-background-color)",
            Self::Warning => "var(--t-snack-bar-warning-background-color)",
            Self::Error => "var(--t-snack-bar-error-background-color)",
        }
    }
}

pub const TOAST_VIEWPORT_CLASS: &str = "t-toast-viewport";
pub const TOAST_ITEM_CLASS: &str = "t-toast-item";
pub const TOAST_ITEM_CONTENT_CLASS: &str = "t-toast-item-content";
pub const TOAST_CLASS: &str = "t-toast";
pub const TOAST_PROGRESS_CLASS: &str = "t-toast-progress";
pub const TOAST_COUNTDOWN_CLASS: &str = "t-toast-countdown";
pub const TOAST_HEADER_CLASS: &str = "t-toast-header";
pub const TOAST_ICON_CLASS: &str = "t-toast-icon";
pub const TOAST_MESSAGE_CLASS: &str = "t-toast-message";
pub const TOAST_TITLE_CLASS: &str = "t-toast-title";
pub const TOAST_DESCRIPTION_CLASS: &str = "t-toast-description";
pub const TOAST_BODY_CLASS: &str = "t-toast-body";
pub const TOAST_ACTIONS_CLASS: &str = "t-toast-actions";
pub const TOAST_DISMISS_CLASS: &str = "t-toast-dismiss";
pub const TOAST_DISMISS_CONTENT_CLASS: &str = "t-toast-dismiss-content";
pub const TOAST_DISMISS_ICON_CLASS: &str = "t-toast-dismiss-icon";

#[cfg(target_arch = "wasm32")]
fn begin_toast_exit(
    exiting: RwSignal<bool>,
    on_dismiss: Option<Callback<()>>,
    item_ref: NodeRef<leptos::html::Div>,
) {
    if exiting.get_untracked() {
        return;
    }
    if let (Some(item), Some(active)) = (
        item_ref.get_untracked(),
        web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.active_element())
            .and_then(|element| element.dyn_into::<web_sys::Element>().ok()),
    ) {
        if item.contains(Some(&active)) {
            let viewport = item
                .closest(".t-toast-viewport")
                .ok()
                .flatten()
                .and_then(|element| element.dyn_into::<leptos::web_sys::HtmlElement>().ok());
            if let Some(viewport) = viewport {
                let _ = viewport.focus();
            } else if let Ok(active) = active.dyn_into::<leptos::web_sys::HtmlElement>() {
                let _ = active.blur();
            }
        }
    }
    exiting.set(true);
    if let Some(on_dismiss) = on_dismiss {
        crate::spawn_scoped(async move {
            if !crate::components::overlay_support::prefers_reduced_motion() {
                gloo_timers::future::TimeoutFuture::new(500).await;
            }
            on_dismiss.run(());
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn begin_toast_exit(
    exiting: RwSignal<bool>,
    on_dismiss: Option<Callback<()>>,
    _item_ref: NodeRef<leptos::html::Div>,
) {
    exiting.set(true);
    if let Some(on_dismiss) = on_dismiss {
        on_dismiss.run(());
    }
}

#[component]
pub fn ToastViewport(children: Children) -> impl IntoView {
    view! {
        <div
            class=TOAST_VIEWPORT_CLASS
            role="region"
            dir="ltr"
            aria-label="Notifications"
            data-globally-prevent-click-outside="true"
        >
            {children()}
        </div>
    }
}

#[component]
pub fn Toast(
    #[prop(into)] title: String,
    #[prop(optional)] description: &'static str,
    #[prop(optional)] children: Option<Children>,
    #[prop(optional)] tone: Option<ToastTone>,
    #[prop(optional, into)] on_dismiss: Option<Callback<()>>,
    #[prop(optional)] duration: Option<u32>,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let exiting = RwSignal::new(false);
    let is_paused = RwSignal::new(false);
    let item_ref = NodeRef::<leptos::html::Div>::new();
    let tone = tone.unwrap_or_default();
    let root_class = join_classes(&[
        Some(TOAST_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let item_class = join_classes(&[
        Some(TOAST_ITEM_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let children_slot = children.map(|children| children().into_any());
    let has_details = !description.is_empty() || children_slot.is_some();
    let message_content = if has_details {
        view! {
            <div class=TOAST_TITLE_CLASS>{title.clone()}</div>
            {if description.is_empty() {
                None
            } else {
                Some(view! { <div class=TOAST_DESCRIPTION_CLASS>{description}</div> })
            }}
            {children_slot.map(|node| view! { <div class=TOAST_BODY_CLASS>{node}</div> })}
        }
        .into_any()
    } else {
        view! { {title.clone()} }.into_any()
    };
    let countdown_duration = duration.unwrap_or(6000);
    let toast_id = next_dom_id("toast");
    #[cfg(target_arch = "wasm32")]
    if let Some(on_dismiss) = on_dismiss {
        let duration = countdown_duration;
        let performance = web_sys::window()
            .and_then(|window| window.performance())
            .expect("toast countdown performance clock");
        crate::spawn_scoped(async move {
            let mut remaining_ms = f64::from(duration);
            while remaining_ms > 0.0 {
                if is_paused.get_untracked() {
                    gloo_timers::future::TimeoutFuture::new(16).await;
                    continue;
                }
                let interval_ms = remaining_ms.min(16.0);
                let interval_start = performance.now();
                gloo_timers::future::TimeoutFuture::new(interval_ms.ceil() as u32).await;
                if !is_paused.get_untracked() {
                    remaining_ms -= (performance.now() - interval_start).max(0.0);
                }
            }
            begin_toast_exit(exiting, Some(on_dismiss), item_ref);
        });
    }
    view! {
        <div
            node_ref=item_ref
            class=item_class
            data-exiting=move || exiting.get().then_some("")
            inert=move || exiting.get().then_some("")
            aria-hidden=move || exiting.get().then_some("true")
            on:mouseenter=move |_| is_paused.set(true)
            on:mouseover=move |_| is_paused.set(true)
            on:mouseleave=move |_| is_paused.set(false)
            on:mouseout=move |event| {
                let related_target = event.related_target().and_then(|target| {
                    target.dyn_into::<leptos::web_sys::Element>().ok()
                });
                if !related_target.is_some_and(|target| {
                    item_ref.get().is_some_and(|root| root.contains(Some(&target)))
                }) {
                    is_paused.set(false);
                }
            }
            on:focusin=move |_| is_paused.set(true)
            on:focusout=move |event| {
                let related_target = event.related_target().and_then(|target| {
                    target.dyn_into::<leptos::web_sys::Element>().ok()
                });
                if !related_target.is_some_and(|target| {
                    item_ref.get().is_some_and(|root| root.contains(Some(&target)))
                }) {
                    is_paused.set(false);
                }
            }
        >
            <div class=TOAST_ITEM_CONTENT_CLASS>
            <div
                class=root_class
                role=if tone.is_alert() { "alert" } else { "status" }
                aria-live="polite"
                id=toast_id
                title=title.clone()
            >
                <div class=TOAST_PROGRESS_CLASS aria-hidden="true">
                    <div
                        class=TOAST_COUNTDOWN_CLASS
                        data-paused=move || is_paused.get().then_some("")
                        style=format!(
                            "--toast-countdown-color: {}; --toast-countdown-width: 100%; --toast-countdown-duration: {}ms;",
                            tone.countdown_color(),
                            countdown_duration
                        )
                    ></div>
                </div>
                <div class=TOAST_HEADER_CLASS>
                    <div class=TOAST_ICON_CLASS>
                        <Icon name=tone.icon_name() size=16 color=tone.icon_color() aria_label=tone.aria_label()/>
                    </div>
                    <div class=TOAST_MESSAGE_CLASS>{message_content}</div>
                    {on_dismiss.map(|_| view! {
                        <div class=TOAST_ACTIONS_CLASS>
                            <button
                                type="button"
                                tabindex="0"
                                class=TOAST_DISMISS_CLASS
                                title="Close"
                                aria-label="Close"
                                data-variant="ghost"
                                data-color="neutral"
                                data-size="sm"
                                on:click=move |_| begin_toast_exit(exiting, on_dismiss, item_ref)
                            >
                                <span class=TOAST_DISMISS_CONTENT_CLASS>
                                    <span class=TOAST_DISMISS_ICON_CLASS aria-hidden="true">
                                        <Icon name="x" size=24/>
                                    </span>
                                </span>
                            </button>
                        </div>
                    })}
                </div>
            </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_toast_is_a_polite_status_with_info_tone() {
        let out = (view! {
            <Toast title="Saved" description="Your changes are up to date"/>
        })
        .into_view()
        .to_html();
        assert!(out.contains("class=\"t-toast\""), "{out}");
        assert!(out.contains("role=\"status\""), "{out}");
        assert!(out.contains("aria-live=\"polite\""), "{out}");
        assert!(out.contains(TOAST_TITLE_CLASS), "{out}");
        assert!(out.contains(">Saved<"), "{out}");
        assert!(out.contains(TOAST_DESCRIPTION_CLASS), "{out}");
        assert!(!out.contains("data-duration"), "{out}");
        assert!(!out.contains("data-tone"), "{out}");
        assert!(!out.contains(TOAST_DISMISS_CLASS), "{out}");
        assert!(
            out.contains("--toast-countdown-color: var(--t-snack-bar-info-background-color)"),
            "{out}"
        );
    }

    #[test]
    fn error_toast_is_an_alert_and_renders_children() {
        let out = (view! {
            <Toast title="Upload failed" tone=ToastTone::Error class="upload-toast">
                {"Try again."}
            </Toast>
        })
        .into_view()
        .to_html();
        assert!(out.contains("role=\"alert\""), "{out}");
        assert!(out.contains(TOAST_BODY_CLASS), "{out}");
        assert!(out.contains(">Try again.<"), "{out}");
        assert!(out.contains("upload-toast"), "{out}");
    }

    #[test]
    fn duration_and_dismiss_controls_are_displayed() {
        let out = (view! {
            <Toast
                title="Copied"
                tone=ToastTone::Success
                duration=5000
                on_dismiss=|| {}
            />
        })
        .into_view()
        .to_html();
        assert!(out.contains("role=\"status\""), "{out}");
        assert!(
            out.contains("--toast-countdown-color: var(--t-snack-bar-success-background-color)"),
            "{out}"
        );
        assert!(out.contains(TOAST_COUNTDOWN_CLASS), "{out}");
        assert!(out.contains("--toast-countdown-duration: 5000ms"), "{out}");
        assert!(out.contains("aria-label=\"Close\""), "{out}");
        assert!(out.contains("tabler-icon-square-rounded-check"), "{out}");
        assert!(out.contains("data-variant=\"ghost\""), "{out}");
        assert!(out.contains("data-color=\"neutral\""), "{out}");
        assert!(out.contains("data-size=\"sm\""), "{out}");
    }

    #[test]
    fn tone_and_dismiss_callback_compile_through_props_builder() {
        let props = ToastProps::builder()
            .title("Warning")
            .tone(ToastTone::Warning)
            .on_dismiss(|| {})
            .build();
        let out = Toast(props).into_view().to_html();
        assert!(out.contains("role=\"status\""), "{out}");
        assert!(
            out.contains("--toast-countdown-color: var(--t-snack-bar-warning-background-color)"),
            "{out}"
        );
        assert!(out.contains("tabler-icon-alert-triangle"), "{out}");
        assert!(out.contains(TOAST_DISMISS_CLASS), "{out}");
    }

    #[test]
    fn error_tone_renders_the_upstream_alert_triangle_glyph() {
        let props = ToastProps::builder()
            .title("There is an issue with your token. Please try again.")
            .tone(ToastTone::Error)
            .on_dismiss(|| {})
            .build();
        let out = Toast(props).into_view().to_html();
        assert!(
            out.contains("--toast-countdown-color: var(--t-snack-bar-error-background-color)"),
            "{out}"
        );
        assert!(out.contains("role=\"alert\""), "{out}");
        assert!(out.contains("tabler-icon-alert-triangle"), "{out}");
        assert!(
            !out.contains("tabler-icon-circle-x"),
            "the error tone regressed to the circle-x glyph: {out}"
        );
    }

    #[test]
    fn viewport_uses_the_upstream_notifications_region() {
        let out = (view! {
            <ToastViewport>
                <Toast title="Saved"/>
            </ToastViewport>
        })
        .into_view()
        .to_html();
        assert!(out.contains("class=\"t-toast-viewport\""), "{out}");
        assert!(out.contains("role=\"region\""), "{out}");
        assert!(out.contains("aria-label=\"Notifications\""), "{out}");
        assert!(
            out.contains("data-globally-prevent-click-outside=\"true\""),
            "{out}"
        );
        assert!(
            !out.contains("tabindex=\"-1\""),
            "the viewport regained a tabindex the reference region never carries: {out}"
        );
    }

    #[test]
    fn every_tone_countdown_reads_the_snack_bar_token_of_its_own_tone() {
        let pairs = [
            (ToastTone::Info, "--t-snack-bar-info-background-color"),
            (ToastTone::Success, "--t-snack-bar-success-background-color"),
            (ToastTone::Warning, "--t-snack-bar-warning-background-color"),
            (ToastTone::Error, "--t-snack-bar-error-background-color"),
        ];
        for (tone, token) in pairs {
            assert_eq!(tone.countdown_color(), format!("var({token})"));
        }
        let light = include_str!("../../../front-app/assets/tokens-light.css");
        let dark = include_str!("../../../front-app/assets/tokens-dark.css");
        for (_, token) in pairs {
            assert!(
                light.contains(&format!("{token}:")),
                "{token} absent from light"
            );
            assert!(
                dark.contains(&format!("{token}:")),
                "{token} absent from dark"
            );
        }
        assert!(dark.contains("--t-snack-bar-success-background-color: #11ff992d;"));
        assert!(light.contains("--t-snack-bar-success-background-color: #00a43319;"));
    }
}
