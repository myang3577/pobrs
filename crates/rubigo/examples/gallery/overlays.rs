use gpui::{
    App, AppContext, Context, Entity, IntoElement, Render, SharedString, Subscription, WeakEntity,
    Window, div, prelude::*, px,
};
use rubigo::{
    Button, ContextMenu, IconName, Label, List, ListEvent, Menu, MenuItem, Modal, Select,
    SelectEntry, SelectEvent, SelectOption, SelectPlacement, TextInput, Theme, Toasts,
};

use super::view::{row, section};

const LIST_ITEMS: &[&str] = &[
    "Acorn", "Amber", "Anchor", "Apricot", "Ash", "Aspen", "Atlas", "Aurora", "Basalt", "Birch",
    "Bramble", "Breeze", "Brook", "Canyon", "Cedar", "Chalk", "Cinder", "Clover", "Cobalt",
    "Compass", "Copper", "Coral", "Creek", "Cypress", "Dahlia", "Delta", "Drift", "Dune", "Echo",
    "Elder", "Elm", "Ember", "Estuary", "Falcon", "Fern", "Fjord", "Flint", "Forest", "Frost",
    "Garnet", "Glacier", "Gorse", "Granite", "Grove", "Harbor", "Hazel", "Heather", "Horizon",
    "Indigo", "Iron", "Island", "Ivory", "Jade", "Jasper", "Juniper", "Kelp", "Kestrel", "Lagoon",
    "Larch", "Lichen", "Linden", "Lotus", "Maple", "Marble", "Meadow", "Mesa", "Mica", "Mist",
    "Moss", "Nebula", "Nettle", "Ochre", "Olive", "Onyx", "Orchard", "Osprey", "Pebble", "Pine",
    "Plover", "Poplar", "Quartz", "Quill", "Rapids", "Raven", "Reed", "Ridge", "River", "Rowan",
    "Saffron", "Sage", "Sand", "Sequoia", "Shale", "Sierra", "Slate", "Sorrel", "Spruce", "Stone",
    "Summit", "Thistle",
];

/// Selects, virtual list, menus, and modal dialog examples.
pub(super) struct Overlays {
    standard_select: Entity<Select>,
    filter_select: Entity<Select>,
    disabled_select: Entity<Select>,
    undimmed_select: Entity<Select>,
    list: Entity<List>,
    modal_input: Entity<TextInput>,
    modal_select: Entity<Select>,
    modal_open: bool,
    pinned: bool,
    select_status: SharedString,
    list_status: SharedString,
    overlay_status: SharedString,
    _subscriptions: Vec<Subscription>,
}

impl Overlays {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let standard_select = Self::build_standard_select(cx);
        let filter_select = Self::build_filter_select(cx);
        let locked = |id: &'static str, label: &'static str, dim: bool, cx: &mut Context<Self>| {
            cx.new(|cx| {
                Select::new(id, vec![SelectEntry::option("Locked value")], cx)
                    .selected(Some(0))
                    .disabled(true)
                    .dim_when_disabled(dim)
                    .aria_label(label)
            })
        };
        let disabled_select = locked("gallery-disabled-select", "Disabled select", true, cx);
        let undimmed_select = locked(
            "gallery-undimmed-select",
            "Disabled select, not dimmed",
            false,
            cx,
        );
        let list = Self::build_list(cx);
        let modal_input = cx.new(|cx| TextInput::new(window, cx).placeholder("Dialog input"));
        let modal_select = cx.new(|cx| {
            Select::new(
                "modal-select",
                vec![
                    SelectEntry::option("Keep draft"),
                    SelectEntry::option("Publish now"),
                    SelectEntry::option("Schedule later"),
                ],
                cx,
            )
            .selected(Some(0))
            .placement(SelectPlacement::Below)
            .aria_label("Dialog mode")
        });
        let subscriptions = Self::subscribe(&standard_select, &filter_select, &list, cx);

        Self {
            standard_select,
            filter_select,
            disabled_select,
            undimmed_select,
            list,
            modal_input,
            modal_select,
            modal_open: false,
            select_status: "Open a select with click, Enter, Space, or arrow keys.".into(),
            list_status: "Selected: Acorn (type letters to jump, Enter or double-click activates)."
                .into(),
            pinned: false,
            overlay_status: "Open the menu, right-click the surface, or open the modal.".into(),
            _subscriptions: subscriptions,
        }
    }

    fn build_standard_select(cx: &mut Context<Self>) -> Entity<Select> {
        let entries = vec![
            SelectEntry::heading("Standard"),
            SelectEntry::Option(SelectOption::new("Compact").tooltip("Dense layout for toolbars.")),
            SelectEntry::Option(
                SelectOption::new("Default").tooltip("Balanced spacing for desktop panels."),
            ),
            SelectEntry::disabled_option("Archived (disabled)"),
            SelectEntry::separator(),
            SelectEntry::heading("Extended"),
            SelectEntry::Option(
                SelectOption::new("Spacious").tooltip("Extra padding for wide viewports."),
            ),
            SelectEntry::Option(SelectOption::new("Full width")),
        ];
        cx.new(|cx| {
            Select::new("gallery-select", entries, cx)
                .selected(Some(2))
                .aria_label("Layout density")
        })
    }

    fn build_filter_select(cx: &mut Context<Self>) -> Entity<Select> {
        let entries = LIST_ITEMS
            .iter()
            .copied()
            .map(SelectEntry::option)
            .collect();
        cx.new(|cx| {
            Select::new("gallery-filter-select", entries, cx)
                .selected(Some(0))
                .filterable(true)
                .filter_placeholder("Filter items...")
                .aria_label("Filterable item")
        })
    }

    fn build_list(cx: &mut Context<Self>) -> Entity<List> {
        cx.new(|cx| {
            List::new(
                "gallery-list",
                LIST_ITEMS.len(),
                |ix, state, _, cx| {
                    let theme = Theme::get(cx);
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .w_full()
                        .child(LIST_ITEMS[ix])
                        .child(
                            div()
                                .font_family(theme.text.mono_family.clone())
                                .text_size(theme.text.small)
                                .text_color(if state.selected {
                                    theme.colors.text
                                } else {
                                    theme.colors.text_dim
                                })
                                .child(format!("#{:03}", ix + 1)),
                        )
                        .into_any_element()
                },
                cx,
            )
            .selected(Some(0))
            .aria_label("Sample virtual list")
            .row_disabled(|ix, _| ix == 3)
            .type_to_find(|ix, _| LIST_ITEMS[ix].into())
        })
    }

    fn subscribe(
        standard_select: &Entity<Select>,
        filter_select: &Entity<Select>,
        list: &Entity<List>,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.subscribe(standard_select, |this, select, event, cx| {
                match event {
                    SelectEvent::Change(_) => {
                        let label = select.read(cx).selected_label().unwrap_or("none");
                        this.select_status = format!("Standard select: {label}").into();
                    }
                    SelectEvent::Point(Some(ix)) => {
                        this.select_status = format!("Pointed entry #{ix}").into();
                    }
                    SelectEvent::Point(None) => {}
                }
                cx.notify();
            }),
            cx.subscribe(filter_select, |this, select, event, cx| {
                if let SelectEvent::Change(_) = event {
                    let label = select.read(cx).selected_label().unwrap_or("none");
                    this.select_status = format!("Filterable select: {label}").into();
                    cx.notify();
                }
            }),
            cx.subscribe(list, |this, _, event, cx| {
                match event {
                    ListEvent::Select(Some(ix)) => {
                        this.list_status = format!("Selected: {}", LIST_ITEMS[*ix]).into();
                    }
                    ListEvent::Select(None) => {
                        this.list_status = "Selection cleared".into();
                    }
                    ListEvent::Activate(ix) => {
                        this.list_status = format!("Activated: {}", LIST_ITEMS[*ix]).into();
                    }
                }
                cx.notify();
            }),
        ]
    }

    fn menu_items(entity: &WeakEntity<Self>, cx: &App) -> Vec<MenuItem> {
        let pinned = entity.upgrade().is_some_and(|this| this.read(cx).pinned);
        let rename = entity.clone();
        let duplicate = entity.clone();
        let pin = entity.clone();
        let remove = entity.clone();
        vec![
            MenuItem::action("Rename", move |_, cx| {
                let _ = rename.update(cx, |this, cx| {
                    this.overlay_status = "Menu action: Rename".into();
                    cx.notify();
                });
            })
            .icon(IconName::Pencil)
            .shortcut("F2"),
            MenuItem::action("Duplicate", move |_, cx| {
                let _ = duplicate.update(cx, |this, cx| {
                    this.overlay_status = "Menu action: Duplicate".into();
                    cx.notify();
                });
            })
            .icon(IconName::CopyPlus)
            .shortcut("⌘D"),
            MenuItem::action("Archive", |_, _| {}).disabled(true),
            MenuItem::separator(),
            MenuItem::action("Pinned", move |_, cx| {
                let _ = pin.update(cx, |this, cx| {
                    this.pinned = !this.pinned;
                    this.overlay_status = format!("Pinned: {}", this.pinned).into();
                    cx.notify();
                });
            })
            .checked(pinned),
            MenuItem::separator(),
            MenuItem::action("Delete", move |_, cx| {
                let _ = remove.update(cx, |this, cx| {
                    this.overlay_status = "Menu action: Delete".into();
                    cx.notify();
                });
            })
            .icon(IconName::Trash2)
            .danger(),
        ]
    }
}

impl Render for Overlays {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let entity = cx.weak_entity();
        let button_entity = entity.clone();
        let context_entity = entity;

        let selects = section("Selects", cx)
            .child(
                row(cx)
                    .flex_wrap()
                    .child(select_cell("Standard", &self.standard_select, cx))
                    .child(select_cell("Filterable", &self.filter_select, cx))
                    .child(select_cell("Disabled", &self.disabled_select, cx))
                    .child(select_cell(
                        "Disabled, not dimmed",
                        &self.undimmed_select,
                        cx,
                    )),
            )
            .child(Label::new(self.select_status.clone()).muted());

        let virtual_list = section("Virtual list", cx)
            .child(div().w(px(320.)).h(px(144.)).child(self.list.clone()))
            .child(Label::new(self.list_status.clone()).muted());

        let menus_and_modal = section("Menus, modal, and toasts", cx)
            .child(
                row(cx)
                    .flex_wrap()
                    .child(Menu::new("gallery-menu", "Actions", move |_, cx| {
                        Self::menu_items(&button_entity, cx)
                    }))
                    .child(ContextMenu::new(
                        "gallery-ctx",
                        div()
                            .px(theme.space.md)
                            .py(theme.space.sm)
                            .bg(theme.colors.surface)
                            .border(theme.border.width)
                            .border_color(theme.colors.hairline)
                            .child(
                                Label::new("Right-click here, or focus inside and press Shift+F10")
                                    .muted(),
                            ),
                        move |_, cx| Self::menu_items(&context_entity, cx),
                    ))
                    .child(
                        Button::new("open-modal", "Open modal").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.modal_open = true;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        Button::new("show-toast", "Show toast").on_click(|_, window, cx| {
                            let window = window.window_handle().window_id();
                            Toasts::add(window, "Saved\nThe changes are in the file.", cx);
                        }),
                    ),
            )
            .child(Label::new(self.overlay_status.clone()).muted());

        div()
            .flex()
            .flex_col()
            .gap(theme.space.xl)
            .child(selects)
            .child(virtual_list)
            .child(menus_and_modal)
            .when(self.modal_open, |el| {
                let close_entity = cx.weak_entity();
                el.child(
                    Modal::new("gallery-modal", "Confirm action")
                        .w(px(420.))
                        .on_close(move |_, cx| {
                            let _ = close_entity.update(cx, |this, cx| {
                                this.modal_open = false;
                                this.overlay_status = "Modal closed".into();
                                cx.notify();
                            });
                        })
                        .child(Label::new(
                            "Focus stays trapped inside this dialog. Escape closes it.",
                        ))
                        .child(self.modal_input.clone())
                        .child(self.modal_select.clone())
                        .footer(Button::new("modal-cancel", "Cancel").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.modal_open = false;
                                this.overlay_status = "Modal canceled".into();
                                cx.notify();
                            },
                        )))
                        .footer(Button::new("modal-confirm", "Apply").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.modal_open = false;
                                this.overlay_status = "Modal applied".into();
                                cx.notify();
                            },
                        ))),
                )
            })
    }
}

fn select_cell(name: &'static str, select: &Entity<Select>, cx: &Context<Overlays>) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .w(px(200.))
        .gap(Theme::get(cx).space.xs)
        .child(Label::new(name).muted())
        .child(select.clone())
}
