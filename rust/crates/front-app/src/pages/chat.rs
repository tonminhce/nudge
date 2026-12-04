use front_ui::icons::Icon;
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;

use crate::head::PageTitle;

pub const CHAT_NEW_TITLE: &str = "New chat";
pub const CHAT_THREAD_TITLE: &str = "Untitled";
pub const CHAT_PAGE_TITLE: &str = "Chat";
pub const CHAT_GREETING: &str = "How can I help you?";
pub const CHAT_COMPOSER_PLACEHOLDER: &str = "Ask, search or make anything...";
pub const CHAT_PROVIDER_BANNER: &str = "No AI provider is configured on this instance.";
pub const CHAT_HOME_TARGET: &str = "/objects/people";
pub const CHAT_DICTATION_LABEL: &str = "Start dictation";
pub const CHAT_ATTACHMENTS_LABEL: &str = "Add files, records or skills";
pub const CHAT_USAGE_LABEL: &str = "Context and usage, context window unavailable";
pub const CHAT_TIER_LABEL: &str = "Fast";
pub const CHAT_SEND_LABEL: &str = "Send message";
pub const CHAT_SIDE_PANEL_LABEL: &str = "Command Menu";
pub const CHAT_CLOSE_LABEL: &str = "Close";
pub const CHAT_HOME_LABEL: &str = "Home";
pub const CHAT_PROGRESS_RING_VALUE: &str = "43.982297150257104";
pub const CHAT_PROMPTS: [(&str, &str); 3] = [
    ("settings-automation", "Create a workflow"),
    ("plus", "Create a record"),
    ("sparkles", "See what I can do"),
];

pub const CHAT_EDITOR_CLASS: &str = "tiptap ProseMirror";
pub const CHAT_EDITOR_FOCUS_CLASS: &str = "ProseMirror-focused";
pub const CHAT_PLACEHOLDER_CLASSES: &str = "is-empty is-editor-empty";
pub const CHAT_QUEUED_HEADING: &str = "Queued";
pub const CHAT_QUEUED_ARIA_LABEL: &str = "Queued messages";
pub const CHAT_QUEUED_REMOVE_LABEL: &str = "Remove queued message";
pub const CHAT_QUEUED_SHOW_LESS: &str = "Show less";
pub const CHAT_QUEUED_ITEMS_ID: &str = "chat-queued-messages";
pub const CHAT_QUEUED_COLLAPSED_COUNT: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChatSendRoute {
    Blocked,
    Run,
    Queue,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ComposerControls {
    pub send_disabled: bool,
    pub tier_disabled: bool,
}

pub fn draft_is_empty(draft: &str) -> bool {
    draft.chars().all(char::is_whitespace)
}

pub fn enter_is_send(key: &str, shift: bool) -> bool {
    key == "Enter" && !shift
}

pub fn editor_class(focused: bool) -> String {
    if focused {
        format!("{CHAT_EDITOR_CLASS} {CHAT_EDITOR_FOCUS_CLASS}")
    } else {
        CHAT_EDITOR_CLASS.to_string()
    }
}

pub fn placeholder_class(is_empty: bool) -> Option<&'static str> {
    is_empty.then_some(CHAT_PLACEHOLDER_CLASSES)
}

/// The reference gate, verbatim from `SendMessageButton.tsx:78` and
/// `useCanSendAiChatMessage.ts:12`: `!canSendAiChatMessage || aiChatInputIsEmpty || aiChatIsLoading`,
/// with `canSendAiChatMessage = aiModels.length > 0 || isAiChatInboxEnabled`, and the tier button
/// gated on `aiModels.length === 0` (`AiChatComposerActionsRow.tsx:47-52`).
pub fn composer_controls(
    can_send: bool,
    models_available: bool,
    draft: &str,
    loading: bool,
) -> ComposerControls {
    ComposerControls {
        send_disabled: !can_send || loading || draft_is_empty(draft),
        tier_disabled: tier_is_disabled(models_available),
    }
}

pub fn tier_is_disabled(models_available: bool) -> bool {
    !models_available
}

/// Enter always dispatches the send path in the reference (`useAiChatEditor.ts:68-89` checks no
/// run state); the split into run vs queued is the server's answer (`sendChatMessage.queued`), so
/// the frontend only routes on whether a run is already in flight.
pub fn send_route(can_send: bool, draft: &str, is_running: bool) -> ChatSendRoute {
    if !can_send || draft_is_empty(draft) {
        ChatSendRoute::Blocked
    } else if is_running {
        ChatSendRoute::Queue
    } else {
        ChatSendRoute::Run
    }
}

pub fn queued_visible_count(count: usize, expanded: bool) -> usize {
    if count > CHAT_QUEUED_COLLAPSED_COUNT && !expanded {
        CHAT_QUEUED_COLLAPSED_COUNT
    } else {
        count
    }
}

pub fn queued_toggle(count: usize, expanded: bool) -> Option<String> {
    if count <= CHAT_QUEUED_COLLAPSED_COUNT {
        return None;
    }
    Some(if expanded {
        CHAT_QUEUED_SHOW_LESS.to_string()
    } else {
        format!("{} more", count - CHAT_QUEUED_COLLAPSED_COUNT)
    })
}

#[cfg(target_arch = "wasm32")]
fn editor_text(event: &web_sys::Event) -> Option<String> {
    use wasm_bindgen::JsCast;
    event
        .target()
        .and_then(|target| target.dyn_ref::<web_sys::Element>().cloned())
        .and_then(|element| element.text_content())
}

#[cfg(not(target_arch = "wasm32"))]
fn editor_text(_event: &web_sys::Event) -> Option<String> {
    None
}

pub fn chat_route_title(thread: bool) -> Option<&'static str> {
    thread.then_some(CHAT_PAGE_TITLE)
}

pub fn is_thread_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    let version = bytes[14];
    let variant = bytes[19];
    bytes.iter().enumerate().all(|(index, byte)| {
        if matches!(index, 8 | 13 | 18 | 23) {
            *byte == b'-'
        } else {
            byte.is_ascii_hexdigit()
        }
    }) && (b'1'..=b'5').contains(&version)
        && matches!(variant, b'8' | b'9' | b'a' | b'b' | b'A' | b'B')
}

#[component]
pub fn ChatPage() -> impl IntoView {
    let params = use_params_map();
    let thread =
        move || is_thread_id(&params.get().get("rest").unwrap_or_else(|| String::from("")));
    view! {
        {move || chat_route_title(thread()).map(|title| view! { <PageTitle title=title /> }.into_any())}
        {move || {
            if thread() {
                view! { <ChatThreadView /> }.into_any()
            } else {
                view! { <ChatNewThreadView /> }.into_any()
            }
        }}
    }
}

#[component]
fn ChatHeaderActions(children: ChildrenFn) -> impl IntoView {
    view! {
        <div class="chat-actions" data-click-outside-id="page-action-container">
            {children()}
        </div>
    }
}

#[component]
fn ChatSidePanelButton() -> impl IntoView {
    view! {
        <div class="chat-side-panel-slot">
            <div
                id="toggle-side-panel-button"
                class="chat-side-panel-slot"
                data-click-outside-id="page-header-side-panel-button"
                data-base-ui-tooltip-trigger=""
            >
                <button
                    class="chat-icon-button chat-icon-button--inline"
                    type="button"
                    tabindex="0"
                    aria-label=CHAT_SIDE_PANEL_LABEL
                    data-testid="page-header-side-panel-button"
                    data-icon-size="sm"
                    data-shape="square"
                    data-variant="outline"
                    data-color="neutral"
                    data-size="sm"
                >
                    <span class="chat-button-content">
                        <span class="chat-button-icon" aria-hidden="true">
                            <span>
                                <Icon name="dots-vertical" size=16 />
                            </span>
                        </span>
                    </span>
                </button>
            </div>
        </div>
    }
}

#[component]
fn ChatIconButton(aria_label: &'static str, icon: &'static str) -> impl IntoView {
    view! {
        <button
            class="chat-icon-button"
            type="button"
            tabindex="0"
            aria-label=aria_label
            data-icon-size="sm"
            data-shape="square"
            data-variant="outline"
            data-color="neutral"
            data-size="sm"
        >
            <span class="chat-button-content">
                <span class="chat-button-icon" aria-hidden="true">
                    <span>
                        <Icon name=icon size=16 />
                    </span>
                </span>
            </span>
        </button>
    }
}

#[component]
fn ChatGhostButton(
    aria_label: &'static str,
    icon: &'static str,
    #[prop(optional)] has_popup: Option<&'static str>,
    #[prop(optional)] expanded: Option<&'static str>,
    #[prop(optional)] emphasis: Option<&'static str>,
    #[prop(optional)] click_trigger: bool,
    #[prop(optional)] inner: Option<AnyView>,
) -> impl IntoView {
    view! {
        <button
            class="chat-icon-button chat-icon-button--ghost"
            type="button"
            tabindex="0"
            aria-label=aria_label
            aria-expanded=expanded
            aria-haspopup=has_popup
            data-emphasis=emphasis
            data-base-ui-click-trigger=click_trigger.then_some("")
            data-icon-size="sm"
            data-shape="square"
            data-variant="ghost"
            data-color="neutral"
            data-size="sm"
        >
            <span class="chat-button-content">
                <span class="chat-button-icon" aria-hidden="true">
                    <span>
                        {(!icon.is_empty())
                            .then(|| view! { <Icon name=icon size=16 /> }.into_any())}
                        {inner}
                    </span>
                </span>
            </span>
        </button>
    }
}

#[component]
fn ChatProgressRing() -> impl IntoView {
    view! {
        <span
            class="chat-ring _root_14fj6_1"
            role="progressbar"
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow="0"
            aria-valuetext="0%"
            aria-hidden="true"
            data-progressing=""
            style="--progress-ring-color: var(--t-color-blue)"
        >
            <div class="chat-ring-track _ring_14fj6_11" data-progressing="" aria-hidden="true">
                <svg
                    xmlns="http://www.w3.org/2000/svg"
                    width="16"
                    height="16"
                    viewBox="0 0 16 16"
                    aria-hidden="true"
                    focusable="false"
                    inner_html=format!(
                        "<circle class=\"_track_14fj6_20 chat-ring-track-circle\" cx=\"8\" cy=\"8\" r=\"7\" stroke-width=\"2\"></circle>\
                         <circle class=\"_indicator_14fj6_25 chat-ring-indicator\" cx=\"8\" cy=\"8\" r=\"7\" stroke-width=\"2\" \
                         stroke-dasharray=\"{value}\" stroke-dashoffset=\"{value}\" stroke-linecap=\"butt\"></circle>",
                        value = CHAT_PROGRESS_RING_VALUE,
                    )
                />
            </div>
            <span class="chat-ring-sr" role="presentation">{"x"}</span>
        </span>
    }
}

#[component]
fn ChatTierBars() -> impl IntoView {
    view! {
        <span class="chat-tier-bars" aria-hidden="true">
            <span class="chat-tier-bar"></span>
            <span class="chat-tier-bar"></span>
            <span class="chat-tier-bar chat-tier-bar--active"></span>
            <span class="chat-tier-bar chat-tier-bar--active"></span>
            <span class="chat-tier-bar chat-tier-bar--active"></span>
        </span>
    }
}

#[component]
fn ChatAssistantAvatar() -> impl IntoView {
    view! {
        <span
            class="chat-avatar _root_1qqt5_1"
            data-shape="circle"
            data-color="blue"
            data-face="default"
            data-size="40"
            data-animated="true"
            aria-hidden="true"
        >
            <span class="chat-avatar-body _body_1qqt5_8" aria-hidden="true"></span>
            <span class="chat-avatar-face _face_1qqt5_9" aria-hidden="true"></span>
            <span class="chat-avatar-anim _root_15z29_1" data-face="default" aria-hidden="true">
                <span class="_eye_15z29_2 _leftEye_15z29_26"></span>
                <span class="_eye_15z29_2 _rightEye_15z29_31"></span>
            </span>
        </span>
    }
}

#[component]
fn ChatQueuedRuns(queued: RwSignal<Vec<String>>, expanded: RwSignal<bool>) -> impl IntoView {
    move || {
        let list = queued.get();
        if list.is_empty() {
            return None;
        }
        let count = list.len();
        let open = expanded.get();
        let toggle = queued_toggle(count, open);
        let rows = list
            .into_iter()
            .take(queued_visible_count(count, open))
            .enumerate()
            .map(|(index, text)| {
                view! {
                    <div class="chat-queued-item">
                        <span class="chat-queued-icon" aria-hidden="true">
                            <Icon name="corner-down-right" size=14 />
                        </span>
                        <span class="chat-queued-text" title=text.clone()>
                            {text.clone()}
                        </span>
                        <button
                            class="chat-icon-button chat-icon-button--ghost chat-queued-remove"
                            type="button"
                            tabindex="0"
                            aria-label=CHAT_QUEUED_REMOVE_LABEL
                            on:click=move |_| {
                                queued.update(|rows| {
                                    if index < rows.len() {
                                        rows.remove(index);
                                    }
                                    if rows.is_empty() {
                                        expanded.set(false);
                                    }
                                });
                            }
                        >
                            <span class="chat-button-content">
                                <span class="chat-button-icon" aria-hidden="true">
                                    <span>
                                        <Icon name="trash" size=14 />
                                    </span>
                                </span>
                            </span>
                        </button>
                    </div>
                }
            })
            .collect_view();
        Some(
            view! {
                <div class="chat-queued" aria-label=CHAT_QUEUED_ARIA_LABEL>
                    <div class="chat-queued-header">
                        <span class="chat-queued-heading">{CHAT_QUEUED_HEADING}</span>
                        <span class="chat-queued-count">{count.to_string()}</span>
                    </div>
                    <div class="chat-queued-items" id=CHAT_QUEUED_ITEMS_ID>
                        {rows}
                    </div>
                    {toggle.map(|label| {
                        view! {
                            <button
                                class="chat-icon-button chat-icon-button--ghost chat-queued-toggle"
                                type="button"
                                tabindex="0"
                                aria-controls=CHAT_QUEUED_ITEMS_ID
                                aria-expanded=if open { "true" } else { "false" }
                                on:click=move |_| expanded.update(|value| *value = !*value)
                            >
                                <span class="chat-button-content">
                                    <span class="chat-button-label">{label}</span>
                                </span>
                            </button>
                        }
                    })}
                </div>
            }
            .into_any(),
        )
    }
}

#[component]
fn ChatComposer(
    draft: RwSignal<String>,
    focused: RwSignal<bool>,
    running: RwSignal<bool>,
    queued: RwSignal<Vec<String>>,
    models_available: RwSignal<bool>,
    inbox_enabled: RwSignal<bool>,
) -> impl IntoView {
    let can_send = move || models_available.get() || inbox_enabled.get();
    let send_disabled = move || {
        composer_controls(
            can_send(),
            models_available.get(),
            &draft.get(),
            running.get(),
        )
        .send_disabled
    };
    let tier_disabled = move || {
        composer_controls(
            can_send(),
            models_available.get(),
            &draft.get(),
            running.get(),
        )
        .tier_disabled
    };
    let is_empty = move || draft_is_empty(&draft.get());
    let submit = move || match send_route(can_send(), &draft.get(), running.get()) {
        ChatSendRoute::Blocked => {}
        ChatSendRoute::Queue => {
            let text = draft.get_untracked();
            queued.update(|rows| rows.push(text));
            draft.set(String::new());
        }
        ChatSendRoute::Run => draft.set(String::new()),
    };
    let submit_key = submit;
    view! {
        <div class="chat-composer">
            <div class="chat-composer-editor">
                <div class="chat-composer-slot">
                    <div
                        class=move || editor_class(focused.get())
                        role="textbox"
                        contenteditable="true"
                        tabindex="0"
                        translate="no"
                        on:focus=move |_| focused.set(true)
                        on:blur=move |_| focused.set(false)
                        on:input=move |event| {
                            if let Some(text) = editor_text(&event) {
                                draft.set(text);
                            }
                        }
                        on:keydown=move |event: web_sys::KeyboardEvent| {
                            if enter_is_send(&event.key(), event.shift_key()) {
                                event.prevent_default();
                                submit_key();
                            }
                        }
                    >
                        <p
                            class=move || placeholder_class(is_empty())
                            data-placeholder=move || is_empty().then_some(CHAT_COMPOSER_PLACEHOLDER)
                        >
                            {move || {
                                is_empty().then(|| view! { <br class="ProseMirror-trailingBreak" /> })
                            }}
                        </p>
                    </div>
                </div>
            </div>
            <div class="chat-composer-actions">
                <div class="chat-composer-actions-left">
                    <input class="chat-file-input" type="file" />
                    <ChatGhostButton
                        aria_label=CHAT_ATTACHMENTS_LABEL
                        icon="plus"
                        has_popup="menu"
                        expanded="false"
                        click_trigger=true
                    />
                    <ChatGhostButton aria_label=CHAT_DICTATION_LABEL icon="microphone" />
                    <ChatGhostButton
                        aria_label=CHAT_USAGE_LABEL
                        icon=""
                        has_popup="dialog"
                        expanded="false"
                        emphasis="standard"
                        inner=view! { <ChatProgressRing /> }.into_any()
                    />
                </div>
                <div class="chat-composer-actions-right">
                    <button
                        class="chat-icon-button chat-icon-button--tier"
                        type="button"
                        aria-label=CHAT_TIER_LABEL
                        aria-expanded="false"
                        aria-haspopup="dialog"
                        data-base-ui-click-trigger=""
                        data-disabled=move || tier_disabled().then_some("")
                        data-emphasis="subtle"
                        data-variant="ghost"
                        data-color="neutral"
                        data-size="sm"
                        tabindex="0"
                        disabled=move || tier_disabled().then_some("")
                    >
                        <span class="chat-button-content">
                            <span class="chat-button-label">
                                <ChatTierBars />
                            </span>
                        </span>
                    </button>
                    <button
                        class="chat-icon-button chat-icon-button--send"
                        type="button"
                        aria-label=CHAT_SEND_LABEL
                        data-disabled=move || send_disabled().then_some("")
                        data-icon-size="sm"
                        data-shape="round"
                        data-variant="solid"
                        data-color="accent"
                        data-size="sm"
                        tabindex="0"
                        disabled=move || send_disabled().then_some("")
                        on:click=move |_| submit()
                    >
                        <span class="chat-button-content">
                            <span class="chat-button-icon" aria-hidden="true">
                                <span>
                                    <Icon name="arrow-up" size=16 />
                                </span>
                            </span>
                        </span>
                    </button>
                </div>
            </div>
        </div>
    }
}

#[component]
fn ChatComposerBlock() -> impl IntoView {
    let draft = RwSignal::new(String::new());
    let focused = RwSignal::new(false);
    let running = RwSignal::new(false);
    let queued = RwSignal::new(Vec::<String>::new());
    let queue_expanded = RwSignal::new(false);
    let models_available = RwSignal::new(false);
    let inbox_enabled = RwSignal::new(false);
    view! {
        <ChatQueuedRuns queued=queued expanded=queue_expanded />
        <ChatComposer
            draft=draft
            focused=focused
            running=running
            queued=queued
            models_available=models_available
            inbox_enabled=inbox_enabled
        />
    }
}

#[component]
fn ChatProviderBanner() -> impl IntoView {
    view! {
        <div
            class="chat-banner"
            data-status="error"
            data-variant="soft"
            data-color="red"
            data-layout="standard"
        >
            <div class="chat-banner-content">
                <span class="chat-banner-icon">
                    <Icon name="info-circle" size=24 aria_hidden=true />
                </span>
                <div class="chat-banner-text">
                    <div class="chat-banner-label" data-trigger-disabled="">
                        {CHAT_PROVIDER_BANNER}
                    </div>
                </div>
            </div>
        </div>
    }
}

#[component]
fn ChatPromptButton(icon: &'static str, label: &'static str) -> impl IntoView {
    view! {
        <button
            class="chat-prompt-button"
            type="button"
            tabindex="0"
            data-variant="outline"
            data-color="neutral"
            data-size="md"
        >
            <span class="chat-button-content">
                <span class="chat-button-icon" aria-hidden="true">
                    <Icon name=icon size=14 />
                </span>
                <span class="chat-button-label">{label}</span>
            </span>
        </button>
    }
}

#[component]
fn ChatShell(children: Children) -> impl IntoView {
    view! {
        <div class="chat-surface" data-page-surface="main">
            <div class="chat-frame">
                <div class="chat-column">{children()}</div>
            </div>
        </div>
    }
}

#[component]
pub fn ChatNewThreadView() -> impl IntoView {
    view! {
        <ChatShell>
            <div class="chat-header-band">
                <div class="chat-header">
                    <div class="chat-title-cell">
                        <div class="chat-title">{CHAT_NEW_TITLE}</div>
                    </div>
                    <ChatHeaderActions>
                        <a
                            class="chat-icon-button"
                            role="button"
                            aria-label=CHAT_HOME_LABEL
                            href=CHAT_HOME_TARGET
                            data-discover="true"
                            data-icon-size="sm"
                            data-shape="square"
                            data-variant="outline"
                            data-color="neutral"
                            data-size="sm"
                        >
                            <span class="chat-button-content">
                                <span class="chat-button-icon" aria-hidden="true">
                                    <span>
                                        <Icon name="home" size=16 />
                                    </span>
                                </span>
                            </span>
                        </a>
                        <ChatIconButton aria_label=CHAT_CLOSE_LABEL icon="x" />
                        <ChatSidePanelButton />
                    </ChatHeaderActions>
                </div>
            </div>
            <div class="chat-header-band">
                <div class="chat-header-band-body"></div>
            </div>
            <div class="chat-header-band"></div>
            <div class="chat-content">
                <div class="chat-content-inner">
                    <div class="chat-scroll">
                        <div class="chat-spacer-top"></div>
                        <div class="chat-input-area">
                            <div class="chat-prompt-stack">
                                <div class="chat-prompts">
                                    <ChatAssistantAvatar />
                                    <h2 class="chat-greeting">{CHAT_GREETING}</h2>
                                    <div class="chat-prompt-list">
                                            {CHAT_PROMPTS
                                            .iter()
                                            .map(|&(icon, label)| {
                                                view! { <ChatPromptButton icon=icon label=label /> }
                                            })
                                            .collect_view()}
                                    </div>
                                </div>
                            </div>
                            <ChatProviderBanner />
                            <ChatComposerBlock />
                        </div>
                        <div class="chat-spacer-bottom is-centered"></div>
                    </div>
                </div>
            </div>
        </ChatShell>
    }
}

#[component]
pub fn ChatThreadView() -> impl IntoView {
    view! {
        <ChatShell>
            <div class="chat-header-band">
                <div class="chat-header">
                    <div class="chat-title-cell">
                        <div class="chat-title">
                            <div class="chat-thread-title">
                                <div class="chat-thread-title-anchor">
                                    <div class="chat-thread-title-text">{CHAT_THREAD_TITLE}</div>
                                </div>
                            </div>
                        </div>
                    </div>
                    <ChatHeaderActions>
                        <div class="chat-actions-portal"></div>
                        <div class="chat-actions-stack">
                            <div class="chat-actions-stack-inner">
                                <div class="chat-actions-tabs">
                                    <div class="chat-avatar-strip"></div>
                                </div>
                            </div>
                        </div>
                        <ChatSidePanelButton />
                    </ChatHeaderActions>
                </div>
            </div>
            <div class="chat-header-band">
                <div class="chat-header-band-body"></div>
            </div>
            <div class="chat-header-band"></div>
            <div class="chat-content">
                <div class="chat-thread-body" data-record-show-page-body="">
                    <div class="chat-thread-record"></div>
                </div>
            </div>
        </ChatShell>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rendered_dom::rendered_nodes;
    use leptos_meta::provide_meta_context;

    fn html(build: impl FnOnce() -> String) -> String {
        let owner = Owner::default();
        owner.with(|| {
            provide_meta_context();
            crate::head::PageHead::new().provide();
            build()
        })
    }

    fn count(html: &str) -> usize {
        rendered_nodes(html).len()
    }

    #[test]
    fn the_splat_splits_the_surface_only_on_a_uuid_shaped_thread_id() {
        assert!(is_thread_id("00000000-0000-4000-8000-000000000000"));
        assert!(is_thread_id("f47ac10b-58cc-4372-a567-0e02b2c3d479"));
        assert!(!is_thread_id(""));
        assert!(!is_thread_id("thread-not-a-uuid"));
        assert!(!is_thread_id("00000000-0000-4000-8000-00000000000"));
        assert!(!is_thread_id("00000000-0000-4000-8000-00000000000g"));
        assert!(!is_thread_id("00000000/0000-4000-8000-000000000000"));
        assert!(is_thread_id("00000000-0000-1000-8000-000000000000"));
        assert!(is_thread_id("00000000-0000-5000-b000-000000000000"));
        assert!(is_thread_id("F47AC10B-58CC-4372-A567-0E02B2C3D479"));
        assert!(!is_thread_id("00000000-0000-0000-0000-000000000000"));
        assert!(!is_thread_id("00000000-0000-6000-8000-000000000000"));
        assert!(!is_thread_id("00000000-0000-4000-0000-000000000000"));
        assert!(!is_thread_id("00000000-0000-4000-c000-000000000000"));
    }

    #[test]
    fn only_the_thread_branch_sets_a_page_title() {
        assert_eq!(chat_route_title(true), Some(CHAT_PAGE_TITLE));
        assert_eq!(chat_route_title(false), None);
    }

    #[test]
    fn the_new_thread_branch_matches_the_reference_node_count() {
        let rendered = html(|| view! { <ChatNewThreadView /> }.into_view().to_html());
        assert_eq!(count(&rendered), 134, "{rendered}");
    }

    #[test]
    fn the_thread_branch_matches_the_reference_node_count() {
        let rendered = html(|| view! { <ChatThreadView /> }.into_view().to_html());
        assert_eq!(count(&rendered), 32, "{rendered}");
    }

    #[test]
    fn the_new_thread_branch_carries_the_reference_markers() {
        let rendered = html(|| view! { <ChatNewThreadView /> }.into_view().to_html());
        for marker in [
            "data-page-surface=\"main\"",
            "data-click-outside-id=\"page-action-container\"",
            "data-click-outside-id=\"page-header-side-panel-button\"",
            "data-testid=\"page-header-side-panel-button\"",
            "aria-label=\"Home\"",
            "aria-label=\"Close\"",
            "aria-label=\"Command Menu\"",
            "data-shape=\"circle\"",
            "data-color=\"blue\"",
            "data-face=\"default\"",
            "data-size=\"40\"",
            "data-animated=\"true\"",
            CHAT_GREETING,
            CHAT_PROVIDER_BANNER,
            CHAT_COMPOSER_PLACEHOLDER,
            "role=\"textbox\"",
            "data-status=\"error\"",
            "aria-label=\"Send message\"",
            "aria-label=\"Fast\"",
            "aria-label=\"Start dictation\"",
            "aria-label=\"Add files, records or skills\"",
            "aria-label=\"Context and usage, context window unavailable\"",
        ] {
            assert!(rendered.contains(marker), "missing {marker} in {rendered}");
        }
        assert!(rendered.contains(CHAT_NEW_TITLE));
        assert!(!rendered.contains("data-record-show-page-body"));
        assert!(!rendered.contains(CHAT_THREAD_TITLE));
    }

    #[test]
    fn the_new_thread_branch_uses_the_reference_icon_set() {
        let rendered = html(|| view! { <ChatNewThreadView /> }.into_view().to_html());
        for icon in [
            "tabler-icon-home",
            "tabler-icon-x",
            "tabler-icon-dots-vertical",
            "tabler-icon-settings-automation",
            "tabler-icon-plus",
            "tabler-icon-sparkles",
            "tabler-icon-microphone",
            "tabler-icon-arrow-up",
            "tabler-icon-info-circle",
        ] {
            assert!(rendered.contains(icon), "missing {icon} in {rendered}");
        }
    }

    #[test]
    fn the_new_thread_branch_binds_the_vendored_avatar_animation() {
        let rendered = html(|| view! { <ChatNewThreadView /> }.into_view().to_html());
        for marker in [
            "_root_15z29_1",
            "_eye_15z29_2 _leftEye_15z29_26",
            "data-face=\"default\"",
        ] {
            assert!(rendered.contains(marker), "missing {marker} in {rendered}");
        }
        let nodes = rendered_nodes(&rendered);
        assert!(
            nodes
                .iter()
                .any(|node| node.tag == "span" && node.attribute("role") == Some("progressbar")),
            "progress ring must be exposed as a progressbar"
        );
    }

    #[test]
    fn the_thread_branch_renders_the_record_shell_without_the_composer() {
        let rendered = html(|| view! { <ChatThreadView /> }.into_view().to_html());
        for marker in [
            "data-page-surface=\"main\"",
            "data-record-show-page-body",
            CHAT_THREAD_TITLE,
            "aria-label=\"Command Menu\"",
            "tabler-icon-dots-vertical",
        ] {
            assert!(rendered.contains(marker), "missing {marker} in {rendered}");
        }
        assert!(!rendered.contains(CHAT_GREETING));
        assert!(!rendered.contains(CHAT_COMPOSER_PLACEHOLDER));
        assert!(!rendered.contains("tabler-icon-arrow-up"));
        let nodes = rendered_nodes(&rendered);
        let counts = nodes.iter().fold(
            std::collections::HashMap::<&str, usize>::new(),
            |mut acc, node| {
                *acc.entry(node.tag.as_str()).or_default() += 1;
                acc
            },
        );
        assert_eq!(counts.get("div"), Some(&24), "{counts:?}");
        assert_eq!(counts.get("button"), Some(&1), "{counts:?}");
        assert_eq!(counts.get("path"), Some(&3), "{counts:?}");
    }

    #[test]
    fn the_composer_buttons_carry_only_the_reference_attributes() {
        let rendered = html(|| view! { <ChatNewThreadView /> }.into_view().to_html());
        let nodes = rendered_nodes(&rendered);
        let button = |label: &str| {
            nodes
                .iter()
                .find(|node| node.tag == "button" && node.attribute("aria-label") == Some(label))
                .unwrap_or_else(|| panic!("missing button {label} in {rendered}"))
        };
        let dictation = button(CHAT_DICTATION_LABEL);
        for absent in [
            "data-emphasis",
            "data-base-ui-click-trigger",
            "aria-expanded",
            "aria-haspopup",
        ] {
            assert!(
                !dictation.attributes.contains_key(absent),
                "{dictation:?} must not carry {absent}"
            );
        }
        let attachments = button(CHAT_ATTACHMENTS_LABEL);
        assert_eq!(attachments.attribute("aria-haspopup"), Some("menu"));
        assert_eq!(attachments.attribute("aria-expanded"), Some("false"));
        assert_eq!(
            attachments.attribute("data-base-ui-click-trigger"),
            Some("")
        );
        assert!(!attachments.attributes.contains_key("data-emphasis"));
        let usage = button(CHAT_USAGE_LABEL);
        assert_eq!(usage.attribute("aria-haspopup"), Some("dialog"));
        assert_eq!(usage.attribute("data-emphasis"), Some("standard"));
        assert!(!usage.attributes.contains_key("data-base-ui-click-trigger"));
        let tier = button(CHAT_TIER_LABEL);
        assert_eq!(tier.attribute("data-emphasis"), Some("subtle"));
        assert_eq!(tier.attribute("data-base-ui-click-trigger"), Some(""));
        assert!(!tier.attributes.contains_key("data-icon-size"));
        assert!(!tier.attributes.contains_key("data-shape"));
        let send = button(CHAT_SEND_LABEL);
        assert_eq!(send.attribute("data-shape"), Some("round"));
        assert_eq!(send.attribute("data-variant"), Some("solid"));
        assert_eq!(send.attribute("data-color"), Some("accent"));
        assert_eq!(send.attribute("disabled"), Some(""), "{send:?}");
        assert_eq!(tier.attribute("disabled"), Some(""), "{tier:?}");
    }

    #[test]
    fn the_chat_stylesheet_carries_the_measured_geometry() {
        let css = include_str!("../../assets/chat.css");
        for rule in [
            ".chat-composer {",
            "min-height: 80px;",
            "border-radius: 20px;",
            "border-radius: 16px;",
            "border-radius: 4px;",
            "border-radius: 50%;",
            ".chat-banner {",
            "background-color: rgba(243, 0, 13, 0.08);",
            "min-height: 40px;",
            ".chat-greeting {",
            "font-size: var(--t-font-size-xxl);",
            "line-height: 1.1;",
            "max-width: 768px;",
            "gap: 24px;",
            "gap: 2px;",
            "\n  mask-image: url(\"data:image/svg+xml",
            "\n  mask-size: 100% 100%;",
            "\n  mask-repeat: no-repeat;",
            "line-height: 19.5px;",
            "height: 100%;",
            "box-shadow: rgba(0, 0, 0, 0.004) -4px 4px 4px 0px;",
            "box-shadow: rgba(0, 0, 0, 0.03) -4px 4px 4px 0px;",
            ".chat-icon-button.chat-icon-button--send {",
            ".chat-icon-button[data-disabled] {",
            ".chat-icon-button.chat-icon-button--send[data-disabled] {",
            ".chat-icon-button:focus-visible {",
            "outline: 2px solid var(--t-color-blue);",
            "background-color: var(--t-color-blue);",
            "p.is-editor-empty:first-of-type::before {",
            "font-size: var(--t-font-size-md);",
            "font-weight: var(--t-font-weight-medium);",
            "opacity: 0.5;",
            "top: -9999px;",
            "font-family: Inter;",
            "justify-content: start;",
            "overflow-y: auto;",
            "border-bottom: 1px solid var(--t-border-color-medium);",
            "transform: rotate(-90deg);",
            "stroke: color-mix(in srgb, var(--t-border-color-strong) 50%, var(--t-background-quaternary) 50%);",
            "corner-shape: round;",
        ] {
            assert!(css.contains(rule), "missing chat.css rule {rule}");
        }
    }

    #[test]
    fn the_chat_route_no_longer_renders_the_stub() {
        let app = include_str!("../app.rs");
        assert!(
            app.contains("path!(\"/chat/*rest\") view=ChatPage"),
            "the chat route must be bound to ChatPage: {app}"
        );
        assert!(!app.contains("<StubPage title=\"Chat\" />"));
    }

    #[test]
    fn the_composer_gate_reproduces_the_reference_send_conditions() {
        assert!(draft_is_empty(""));
        assert!(draft_is_empty(" \n\t"));
        assert!(!draft_is_empty("probe"));
        let empty = composer_controls(true, true, "", false);
        assert!(empty.send_disabled, "{empty:?}");
        let typed = composer_controls(true, true, "probe", false);
        assert!(!typed.send_disabled, "{typed:?}");
        assert!(!typed.tier_disabled, "{typed:?}");
        let loading = composer_controls(true, true, "probe", true);
        assert!(loading.send_disabled, "{loading:?}");
        let no_provider = composer_controls(false, false, "probe", false);
        assert!(no_provider.send_disabled, "{no_provider:?}");
        assert!(no_provider.tier_disabled, "{no_provider:?}");
        let inbox_only = composer_controls(true, false, "probe", false);
        assert!(!inbox_only.send_disabled, "{inbox_only:?}");
        assert!(
            inbox_only.tier_disabled,
            "an inbox with no model keeps the tier control disabled"
        );
    }

    #[test]
    fn enter_sends_and_shift_enter_falls_through_to_the_editor() {
        assert!(enter_is_send("Enter", false));
        assert!(!enter_is_send("Enter", true));
        assert!(!enter_is_send("a", false));
        assert!(!enter_is_send("Escape", false));
        assert!(!enter_is_send("ArrowUp", false));
    }

    #[test]
    fn the_editor_carries_the_reference_focus_and_placeholder_states() {
        assert_eq!(editor_class(false), "tiptap ProseMirror");
        assert_eq!(editor_class(true), "tiptap ProseMirror ProseMirror-focused");
        assert!(CHAT_EDITOR_CLASS
            .split_whitespace()
            .all(|token| editor_class(false).contains(token)));
        assert_eq!(placeholder_class(true), Some(CHAT_PLACEHOLDER_CLASSES));
        assert_eq!(placeholder_class(false), None);
    }

    #[test]
    fn the_composer_routes_a_send_by_run_state() {
        assert_eq!(send_route(true, "", false), ChatSendRoute::Blocked);
        assert_eq!(
            send_route(false, "probe", false),
            ChatSendRoute::Blocked,
            "an instance with no model and no inbox cannot send"
        );
        assert_eq!(send_route(true, "probe", false), ChatSendRoute::Run);
        assert_eq!(send_route(true, "probe", true), ChatSendRoute::Queue);
    }

    #[test]
    fn the_queueing_contract_is_bound_to_state_not_written_as_literals() {
        let source = include_str!("chat.rs");
        let view = source
            .split_once("fn ChatComposer(")
            .expect("the composer component")
            .1
            .split_once("#[component]\nfn ChatComposerBlock")
            .expect("the composer body ends at its block")
            .0;
        for binding in [
            "class=move || editor_class(focused.get())",
            "on:focus=move |_| focused.set(true)",
            "on:blur=move |_| focused.set(false)",
            "on:input=move |event|",
            "on:keydown=move |event: web_sys::KeyboardEvent|",
            "class=move || placeholder_class(is_empty())",
            "data-placeholder=move || is_empty().then_some(CHAT_COMPOSER_PLACEHOLDER)",
            "is_empty().then(|| view! { <br class=\"ProseMirror-trailingBreak\" /> })",
            "disabled=move || send_disabled().then_some(\"\")",
            "disabled=move || tier_disabled().then_some(\"\")",
            "data-disabled=move || send_disabled().then_some(\"\")",
            "data-disabled=move || tier_disabled().then_some(\"\")",
            "on:click=move |_| submit()",
        ] {
            assert!(view.contains(binding), "missing binding {binding}");
        }
        assert_eq!(
            view.matches("disabled=\"\"").count(),
            0,
            "a static disabled attribute replaces the measured state"
        );
    }

    #[test]
    fn the_queued_list_collapses_at_three_and_labels_its_toggle() {
        assert_eq!(CHAT_QUEUED_COLLAPSED_COUNT, 3);
        assert_eq!(queued_visible_count(1, false), 1);
        assert_eq!(queued_visible_count(3, false), 3);
        assert_eq!(queued_visible_count(4, false), 3);
        assert_eq!(queued_visible_count(4, true), 4);
        assert_eq!(queued_visible_count(9, true), 9);
        assert_eq!(queued_toggle(3, false), None);
        assert_eq!(queued_toggle(4, false).as_deref(), Some("1 more"));
        assert_eq!(queued_toggle(6, false).as_deref(), Some("3 more"));
        assert_eq!(
            queued_toggle(6, true).as_deref(),
            Some(CHAT_QUEUED_SHOW_LESS)
        );
    }

    #[test]
    fn an_empty_queue_adds_nothing_to_the_composer_area() {
        let block = html(|| view! { <ChatComposerBlock /> }.into_view().to_html());
        let alone = html(|| {
            view! {
                <ChatComposer
                    draft=RwSignal::new(String::new())
                    focused=RwSignal::new(false)
                    running=RwSignal::new(false)
                    queued=RwSignal::new(Vec::<String>::new())
                    models_available=RwSignal::new(false)
                    inbox_enabled=RwSignal::new(false)
                />
            }
            .into_view()
            .to_html()
        });
        assert_eq!(count(&block), count(&alone), "{block}");
        assert!(!block.contains(CHAT_QUEUED_ARIA_LABEL));
    }

    #[test]
    fn the_queued_list_renders_the_reference_controls() {
        let collapsed = html(|| {
            view! {
                <ChatQueuedRuns
                    queued=RwSignal::new(vec![
                        String::from("first"),
                        String::from("second"),
                        String::from("third"),
                        String::from("fourth"),
                    ])
                    expanded=RwSignal::new(false)
                />
            }
            .into_view()
            .to_html()
        });
        let nodes = rendered_nodes(&collapsed);
        assert!(
            collapsed.contains("aria-label=\"Queued messages\""),
            "{collapsed}"
        );
        assert!(collapsed.contains(CHAT_QUEUED_HEADING));
        assert!(
            collapsed.contains(">4<"),
            "the header count is the list length"
        );
        let rows = nodes
            .iter()
            .filter(|node| node.attribute("class") == Some("chat-queued-item"))
            .count();
        assert_eq!(rows, 3, "a collapsed list shows three rows: {collapsed}");
        assert_eq!(CHAT_QUEUED_REMOVE_LABEL, "Remove queued message");
        let removes = nodes
            .iter()
            .filter(|node| node.attribute("aria-label") == Some("Remove queued message"))
            .count();
        assert_eq!(removes, 3);
        assert!(collapsed.contains("1 more"));
        assert!(collapsed.contains("aria-controls=\"chat-queued-messages\""));
        assert!(collapsed.contains("aria-expanded=\"false\""));
        assert!(collapsed.contains("tabler-icon-corner-down-right"));
        assert!(collapsed.contains("tabler-icon-trash"));
        assert!(!collapsed.contains("fourth"));

        let open = html(|| {
            view! {
                <ChatQueuedRuns
                    queued=RwSignal::new(vec![
                        String::from("first"),
                        String::from("second"),
                        String::from("third"),
                        String::from("fourth"),
                    ])
                    expanded=RwSignal::new(true)
                />
            }
            .into_view()
            .to_html()
        });
        let open_rows = rendered_nodes(&open)
            .iter()
            .filter(|node| node.attribute("class") == Some("chat-queued-item"))
            .count();
        assert_eq!(open_rows, 4, "{open}");
        assert!(open.contains(CHAT_QUEUED_SHOW_LESS));
        assert!(open.contains("aria-expanded=\"true\""));
        assert!(!open.contains("more<"));

        let within_window = html(|| {
            view! {
                <ChatQueuedRuns
                    queued=RwSignal::new(vec![
                        String::from("first"),
                        String::from("second"),
                    ])
                    expanded=RwSignal::new(false)
                />
            }
            .into_view()
            .to_html()
        });
        assert!(!within_window.contains("aria-controls"), "{within_window}");
        assert!(!within_window.contains("more<"));
    }
}
