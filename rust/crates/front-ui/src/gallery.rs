use std::collections::BTreeSet;

use leptos::children::ToChildren;
use leptos::prelude::*;

use crate::components::table::display_value;
use crate::components::{
    AppHeader, Avatar, AvatarSize, AvatarVariant, Badge, BadgeTone, BadgeVariant, Breadcrumb,
    BreadcrumbItem, Button, ButtonColor, ButtonSize, ButtonVariant, Checkbox, Chip, ChipColor,
    ChipShape, ChipSize, ChipVariant, Collapsible, IconButton, Input, InputSize, ListItem, Menu,
    MenuItemDef, Modal, ModalSize, NavigationDrawer, Popover, PopoverPlacement, RecordTable,
    Select, SelectItem, Separator, SidePanel, Skeleton, Switch, TabItem, TabList, TabPanel,
    TableColumn, TableRow, Tabs, Tag, TagVariant, Textarea, ThemeScope, Toast, ToastTone,
    ToastViewport, Tooltip, TooltipSide,
};
use crate::icons::{
    CustomIcon, Icon, IconAddressBook, IconBrandAnthropic, IconChartBarHorizontal, IconLockCustom,
    IconProviderOpenai, IconSparkle2, IconStroke, IllustrationIconUser, ThinkingOrbitLoaderIcon,
    CUSTOM_ICON_DEFS,
};
use crate::tokens::Scheme;

fn demo_columns() -> Vec<TableColumn> {
    vec![
        TableColumn::new("name", "Name"),
        TableColumn::new("email", "Email"),
        TableColumn::new("company", "Company"),
    ]
}

fn demo_rows() -> Vec<TableRow> {
    vec![
        TableRow::new(
            "person-1",
            vec![
                leptos::serde_json::json!("Ada Lovelace"),
                leptos::serde_json::json!("ada@example.com"),
                leptos::serde_json::json!("Analytical Engines"),
            ],
        ),
        TableRow::new(
            "person-2",
            vec![
                leptos::serde_json::json!("Grace Hopper"),
                leptos::serde_json::json!("grace@example.com"),
                leptos::serde_json::json!("Compilers Inc"),
            ],
        ),
        TableRow::new(
            "person-3",
            vec![
                leptos::serde_json::json!("Katherine Johnson"),
                leptos::serde_json::json!("katherine@example.com"),
                leptos::serde_json::json!("Orbital Research"),
            ],
        ),
        TableRow::new(
            "person-4",
            vec![
                leptos::serde_json::json!("Margaret Hamilton"),
                leptos::serde_json::json!("margaret@example.com"),
                leptos::serde_json::json!("Flight Software"),
            ],
        ),
    ]
}

fn demo_select_items() -> Vec<SelectItem> {
    vec![
        SelectItem::new("Open"),
        SelectItem::selected("In progress"),
        SelectItem {
            label: "Closed".to_string(),
            selected: false,
            disabled: false,
        },
    ]
}

fn demo_menu_items() -> Vec<MenuItemDef> {
    vec![
        MenuItemDef::new("Edit"),
        MenuItemDef::new("Duplicate"),
        MenuItemDef {
            disabled: false,
            accent: "danger",
            ..MenuItemDef::new("Delete")
        },
    ]
}

pub fn gallery_section(scheme: Scheme) -> impl IntoView {
    let cols = demo_columns();
    let select_items = demo_select_items();
    let menu_items = demo_menu_items();
    let (select_open, set_select_open) = signal(false);
    let (menu_open, set_menu_open) = signal(false);
    let (side_panel_open, set_side_panel_open) = signal(false);
    let (drawer_collapsed, set_drawer_collapsed) = signal(true);
    let (popover_open, set_popover_open) = signal(false);
    let (modal_open, set_modal_open) = signal(false);
    let (backdropless_open, set_backdropless_open) = signal(false);
    let (details_open, set_details_open) = signal(true);
    let (toast_visible, set_toast_visible) = signal(true);
    let (auto_toast_visible, set_auto_toast_visible) = signal(true);
    let menu_trigger_ref = NodeRef::<leptos::html::Button>::new();
    let (selected_ids, set_selected_ids) = signal(BTreeSet::new());
    let (sort_column, set_sort_column) = signal(String::from("name"));
    let (sort_ascending, set_sort_ascending) = signal(true);
    let (last_action, set_last_action) =
        signal(String::from("Try sorting, selection, or row activation"));
    let sorted_rows = move || {
        let mut rows = demo_rows();
        let column = sort_column.get();
        let column_index = ["name", "email", "company"]
            .iter()
            .position(|key| *key == column)
            .unwrap_or(0);
        let ascending = sort_ascending.get();
        rows.sort_by(|left, right| {
            let ordering = left.cells[column_index]
                .to_string()
                .cmp(&right.cells[column_index].to_string());
            if ascending {
                ordering
            } else {
                ordering.reverse()
            }
        });
        rows
    };
    let on_sort = Callback::new(move |key: String| {
        if sort_column.get() == key {
            set_sort_ascending.update(|ascending| *ascending = !*ascending);
        } else {
            set_sort_column.set(key.clone());
            set_sort_ascending.set(true);
        }
        set_last_action.set(format!("Sorted by {key}"));
    });
    let on_select = Callback::new(move |(id, selected): (String, bool)| {
        if selected {
            set_selected_ids.update(|ids| {
                ids.insert(id.clone());
            });
        } else {
            set_selected_ids.update(|ids| {
                ids.remove(&id);
            });
        }
        set_last_action.set(format!("{id} selected: {selected}"));
    });
    let on_row_click = Callback::new(move |id: String| set_last_action.set(format!("Opened {id}")));
    let reset_table = move |_: leptos::web_sys::MouseEvent| {
        set_selected_ids.set(BTreeSet::new());
        set_sort_column.set(String::from("name"));
        set_sort_ascending.set(true);
        set_last_action.set(String::from("Table reset"));
    };
    let render_cell = Callback::new(
        move |(_, column, value): (usize, usize, leptos::serde_json::Value)| {
            if column == 0 {
                view! { <span class="gallery-record-name">{display_value(&value)}</span> }
                    .into_any()
            } else if column == 2 {
                view! { <span class="gallery-company-badge">{display_value(&value)}</span> }
                    .into_any()
            } else {
                view! { <span>{display_value(&value)}</span> }.into_any()
            }
        },
    );
    let table_columns = cols.clone();
    let table_view = Callback::new(move |_: ()| {
        view! {
            <RecordTable
                columns=table_columns.clone()
                total_rows=4
                data=sorted_rows()
                checkbox_column=true
                selected_ids=selected_ids.get()
                on_select=on_select
                on_row_click=on_row_click
                on_sort=on_sort
                sort_column=sort_column.get()
                sort_ascending=sort_ascending.get()
                render_cell=render_cell
            />
        }
    });
    view! {
        <ThemeScope scheme=scheme class="gallery">
            <AppHeader><strong>{"Nudge front-ui"}</strong></AppHeader>
            <div class="gallery-grid">
                <section class="gallery-cell">
                    <h3>{"Buttons"}</h3>
                    <div class="gallery-row">
                        <Button variant=ButtonVariant::Solid color=ButtonColor::Accent size=ButtonSize::Sm>{"Accent solid"}</Button>
                        <Button variant=ButtonVariant::Outline>{"Neutral outline"}</Button>
                        <Button variant=ButtonVariant::Soft>{"Soft"}</Button>
                        <Button variant=ButtonVariant::Ghost>{"Ghost"}</Button>
                        <Button variant=ButtonVariant::Link>{"Link"}</Button>
                        <Button color=ButtonColor::Danger variant=ButtonVariant::Solid>{"Danger"}</Button>
                        <Button color=ButtonColor::Success>{"Success"}</Button>
                    </div>
                </section>
                <section class="gallery-cell">
                    <h3>{"Icon buttons & icons"}</h3>
                    <div class="gallery-row">
                        <IconButton><Icon name="search" stroke=IconStroke::Sm/></IconButton>
                        <IconButton tooltip="Add"><Icon name="plus"/></IconButton>
                        <Icon name="user"/>
                        <Icon name="building-skyscraper"/>
                        <Icon name="mail"/>
                        <Icon name="lock"/>
                        <Icon name="settings"/>
                        <Icon name="calendar"/>
                        <Icon name="table"/>
                        <Icon name="filter"/>
                        <Icon name="bell"/>
                        <IconAddressBook/>
                        <IconLockCustom/>
                        <IconBrandAnthropic/>
                        <IconProviderOpenai color="#123456"/>
                        <IllustrationIconUser/>
                        <IconSparkle2/>
                        <ThinkingOrbitLoaderIcon/>
                        <IconChartBarHorizontal/>
                    </div>
                </section>
                <section class="gallery-cell">
                    <h3>{"Custom icon catalog (46)"}</h3>
                    <div class="gallery-row">
                        <For
                            each=|| CUSTOM_ICON_DEFS
                            key=|def| def.name
                            children=move |def| {
                                view! { <span title=def.name><CustomIcon name=def.name /></span> }
                            }
                        />
                    </div>
                </section>
                <section class="gallery-cell">
                    <h3>{"Chips & tags"}</h3>
                    <div class="gallery-row">
                        <Chip variant=ChipVariant::Solid shape=ChipShape::Round size=ChipSize::Md>{"Solid chip"}</Chip>
                        <Chip variant=ChipVariant::Soft color=ChipColor::Secondary>{"Soft chip"}</Chip>
                        <Chip variant=ChipVariant::Outline>{"Outline chip"}</Chip>
                        <Tag>{"Gray tag"}</Tag>
                        <Tag color="blue" variant=TagVariant::Outline>{"Blue tag"}</Tag>
                        <Tag color="red">{"Red tag"}</Tag>
                        <Tag weight=crate::components::TagWeight::Medium>{"Medium"}</Tag>
                    </div>
                </section>
                <section class="gallery-cell">
                    <h3>{"Inputs & select"}</h3>
                    <div class="gallery-row">
                        <Input placeholder="Text input"/>
                        <Input placeholder="Small input" size=InputSize::Sm/>
                        <Select placeholder="Pick a status" open=select_open on_open_change=move |next| set_select_open.set(next) items=select_items.clone() group_label="Status"/>
                    </div>
                </section>
                <section class="gallery-cell">
                    <h3>{"Forms & status"}</h3>
                    <div class="gallery-row">
                        <Textarea value="Notes" placeholder="Add notes" rows=3/>
                        <Checkbox checked=true label="Subscribe"/>
                        <Switch checked=true label="Notifications"/>
                        <Badge label="New" tone=BadgeTone::Accent variant=BadgeVariant::Soft/>
                        <Badge label="Open" tone=BadgeTone::Success variant=BadgeVariant::Outline/>
                        <Badge label="Review" tone=BadgeTone::Warning variant=BadgeVariant::Solid/>
                        <Separator/>
                    </div>
                </section>
                <section class="gallery-cell">
                    <h3>{"Tabs"}</h3>
                    <Tabs default_value="table">
                        <div class="gallery-row">
                            <TabList tabs=vec![TabItem::new("table","Table"), TabItem::new("kanban","Kanban"), TabItem::new("calendar","Calendar")] />
                        </div>
                        <TabPanel value="table">{"Table panel"}</TabPanel>
                        <TabPanel value="kanban">{"Kanban panel"}</TabPanel>
                        <TabPanel value="calendar">{"Calendar panel"}</TabPanel>
                    </Tabs>
                </section>
                <section class="gallery-cell">
                    <h3>{"Avatars"}</h3>
                    <div class="gallery-row">
                        <Avatar name="tony" size=AvatarSize::Lg shape=crate::components::AvatarShape::Circle/>
                        <Avatar name="Alice"/>
                        <Avatar name="Bob" variant=AvatarVariant::Outline/>
                        <Avatar name="" size=AvatarSize::Sm/>
                    </div>
                </section>
                <section class="gallery-cell">
                    <h3>{"Menu & tooltip"}</h3>
                    <div class="gallery-row">
                        <button node_ref=menu_trigger_ref class="t-button" type="button" on:click=move |_| set_menu_open.set(!menu_open.get())>{"Menu"}</button>
                        <Menu items=menu_items.clone() group_label="Actions" open=menu_open trigger_ref=menu_trigger_ref on_close=move |_| set_menu_open.set(false)/>
                        <Tooltip
                            content="Keyboard shortcut: Ctrl+S"
                            trigger=view! { <button class="t-button" type="button">"Shortcut"</button> }.into_any()
                            side=TooltipSide::Top
                            with_exit_animation=true
                        />
                    </div>
                </section>
                <section class="gallery-cell">
                    <h3>{"Modal & side panel"}</h3>
                    <div class="gallery-row">
                        <Button variant=ButtonVariant::Outline on_click=Callback::new(move |_| set_side_panel_open.set(true))>
                            {"Open side panel"}
                        </Button>
                        <Button variant=ButtonVariant::Outline on_click=Callback::new(move |_| set_modal_open.set(true))>
                            {"Open modal"}
                        </Button>
                        <Modal title="Create view" size=ModalSize::Md open=modal_open on_open_change=move |next| set_modal_open.set(next) description="Choose a view type">{"Modal body"}</Modal>
                        <Button variant=ButtonVariant::Outline on_click=Callback::new(move |_| set_backdropless_open.set(true))>
                            {"Open backdrop-less modal"}
                        </Button>
                        <Modal title="Inline editor" size=ModalSize::Sm backdrop=false open=backdropless_open on_open_change=move |next| set_backdropless_open.set(next) description="Clicks outside the popup reach the page behind it">{"Backdrop-less body"}</Modal>
                        <SidePanel open=side_panel_open width=400u32>
                            <div class="gallery-side-panel-content">
                                <button class="t-button" type="button" on:click=move |_| set_side_panel_open.set(false)>{"Close side panel"}</button>
                                <span>"Side panel content"</span>
                            </div>
                        </SidePanel>
                    </div>
                </section>
                <section class="gallery-cell gallery-cell-wide">
                    <h3>{"Records table"}</h3>
                    <Breadcrumb items=vec![
                        BreadcrumbItem::new("Workspace", "/"),
                        BreadcrumbItem::new("People", "/object/people"),
                        BreadcrumbItem::current("All people"),
                    ]/>
                    <div class="gallery-row gallery-table-actions">
                        <Button variant=ButtonVariant::Outline size=ButtonSize::Sm on_click=Callback::new(reset_table)>
                            {"Reset table"}
                        </Button>
                    </div>
                    {move || table_view.run(())}
                    <p class="gallery-action-status" aria-live="polite">{move || last_action.get()}</p>
                </section>
                <section class="gallery-cell">
                    <h3>{"Navigation & feedback"}</h3>
                    <div class="gallery-row">
                        <Popover
                            open=popover_open
                            on_open_change=move |next| set_popover_open.set(next)
                            placement=PopoverPlacement::BottomStart
                            trigger=view! { "Actions" }.into_any()
                            content=ChildrenFn::to_children(move || view! {
                                <div class="gallery-popover-menu">
                                    <ListItem title="Profile settings" href="/settings"/>
                                    <ListItem title="Notification preferences" href="/settings"/>
                                    <ListItem title="Open nested modal" on_click=Callback::new(move |_| set_modal_open.set(true))/>
                                </div>
                            })
                        />
                        <Collapsible
                            open=details_open
                            on_open_change=move |next| set_details_open.set(next)
                            trigger=view! { "Details" }.into_any()
                            content=view! { "Collapsible record details" }.into_any()
                        />
                    </div>
                    <ToastViewport>
                        <Show when=move || toast_visible.get() fallback=|| ()>
                            <Toast
                                title="Changes saved"
                                description="The record is up to date."
                                tone=ToastTone::Success
                                duration=5000
                                on_dismiss=move |_| set_toast_visible.set(false)
                            />
                        </Show>
                        <Show when=move || auto_toast_visible.get() fallback=|| ()>
                            <Toast
                                title="Auto dismiss"
                                duration=1000
                                on_dismiss=move |_| set_auto_toast_visible.set(false)
                            />
                        </Show>
                    </ToastViewport>
                </section>
                <section class="gallery-cell">
                    <h3>{"Table row skeleton"}</h3>
                    <div class="gallery-row">
                        <Skeleton width="120px" height="16px"/>
                        <Skeleton width="56px" height="16px" animated=false/>
                    </div>
                    <button class="t-button" type="button" on:click=move |_| set_drawer_collapsed.update(|collapsed| *collapsed = !*collapsed)>{"Toggle navigation drawer"}</button>
                    <RecordTable columns=cols.clone() total_rows=10 checkbox_column=true/>
                    <NavigationDrawer collapsed=drawer_collapsed/>
                </section>
            </div>
        </ThemeScope>
    }
}

pub fn gallery_page() -> impl IntoView {
    view! {
        <main class="gallery-page">
            {gallery_section(Scheme::Light)}
            {gallery_section(Scheme::Dark)}
        </main>
    }
}

pub fn render_gallery() -> String {
    Owner::default().with(|| gallery_page().into_view().to_html())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_renders_all_primitives_in_light_and_dark() {
        let html = render_gallery();
        assert_eq!(
            html.matches("class=\"light gallery\"").count(),
            1,
            "exactly one light scope"
        );
        assert_eq!(
            html.matches("class=\"dark gallery\"").count(),
            1,
            "exactly one dark scope"
        );
        assert!(html.contains("Nudge front-ui"), "app header");
        assert!(html.contains("Buttons"), "button section");
        assert!(html.contains(">Accent solid<"), "button");
        assert!(html.contains(">Soft chip<"), "chip");
        assert!(html.contains(">Blue tag<"), "tag");
        assert!(html.contains("Pick a status"), "select");
        assert!(html.contains(">Notes</textarea>"), "textarea");
        assert!(html.contains(">Subscribe<"), "checkbox");
        assert!(html.contains("role=\"switch\""), "switch");
        assert!(html.contains(">New<"), "badge");
        assert!(
            html.contains("data-orientation=\"horizontal\""),
            "separator"
        );
        assert!(html.contains(">Table panel<"), "tab panel");
        assert!(
            html.contains(
                "t-avatar-fallback\" style=\"display: flex; font-weight: var(--t-font-weight-medium);\">T<"
            ),
            "avatar initial"
        );
        assert!(html.contains(">Menu<"), "menu trigger");
        assert!(html.contains(">Open modal<"), "modal trigger");
        assert!(html.contains("Side panel content"), "side panel");
        assert!(html.contains(">Shortcut<"), "tooltip trigger");
        assert!(html.contains("aria-label=\"Breadcrumb\""), "breadcrumb");
        assert!(html.contains(">All people<"), "current breadcrumb");
        assert!(html.contains(">Reset table<"), "table reset action");
        assert!(html.contains(">Actions<"), "popover trigger");
        assert!(
            html.contains("aria-haspopup=\"dialog\" aria-expanded=\"false\""),
            "popover content linkage"
        );
        assert!(
            html.contains("Collapsible record details"),
            "collapsible body"
        );
        assert!(html.contains("Changes saved"), "toast");
        assert!(
            html.contains("aria-live=\"polite\""),
            "table action feedback"
        );
    }

    #[test]
    fn gallery_renders_icons_inline() {
        let html = render_gallery();
        assert!(html.contains("tabler-icon-search"), "search icon");
        assert!(
            html.contains("tabler-icon-building-skyscraper"),
            "company icon"
        );
        assert!(html.contains("tabler-icon-mail"), "mail icon");
        assert!(html.contains("tabler-icon-bell"), "bell icon");
        assert!(html.matches("<svg").count() >= 10, "icons rendered inline");
    }

    #[test]
    fn gallery_table_emits_slot_rows() {
        let html = render_gallery();
        assert!(html.contains("data-row-slot"), "slot-indexed rows");
        assert!(html.contains(">Name<"), "table header label");
        assert!(html.contains(">Email<"), "second column");
        assert_eq!(html.matches("data-row-id=\"person-1\"").count(), 2);
        assert!(
            html.contains("gallery-record-name\">Ada Lovelace"),
            "custom name cell"
        );
        assert!(html.contains("class=\"t-table-sort\""), "sortable headers");
        assert!(html.contains("Select row 0"), "selection controls");
    }

    #[test]
    fn gallery_carries_no_comments() {
        let html = render_gallery().replace("<!>", "");
        let first_comment = html.find("<!--").map(|index| &html[index..index + 80]);
        assert!(
            first_comment.is_none(),
            "R-001: no HTML comments in rendered gallery: {first_comment:?}"
        );
    }

    #[test]
    fn theme_classes_match_generated_sheets() {
        let light_sheet = std::fs::read_to_string(format!(
            "{}/theme/generated/tokens-light.css",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let dark_sheet = std::fs::read_to_string(format!(
            "{}/theme/generated/tokens-dark.css",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        assert!(light_sheet.starts_with("@layer twenty-ui {\n  .light {"));
        assert!(dark_sheet.starts_with("@layer twenty-ui {\n  .dark {"));
        let html = render_gallery();
        assert!(
            html.contains("class=\"light gallery\""),
            "light scope class emitted"
        );
        assert!(
            html.contains("class=\"dark gallery\""),
            "dark scope class emitted"
        );
    }
}
