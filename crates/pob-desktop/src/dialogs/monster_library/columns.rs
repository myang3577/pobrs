//! Columns 1 and 2 of [`super::MonsterLibraryModal`]: Chosen monsters, Available monsters, search,
//! sort, and category filters.

use gpui::{
    ClickEvent, Context, Div, FontWeight, IntoElement, KeyDownEvent, ParentElement, Render, Role,
    SharedString, Stateful, Styled, Window, div, prelude::*, px,
};
use pob_build::{MonsterLibrary, MonsterOption};
use pob_core::Game;
use pob_session::views::skill_views::monsters::{MONSTER_CATEGORIES, monster_category_label};
use rubigo::{Button, Checkbox, FocusableRow, Theme};

use super::MonsterLibraryModal;
use super::tooltip::render_monster_tooltip;
use crate::actions::in_text_control;
use crate::dialogs::form_helpers::style_selectable_row;
use crate::widgets::colors;
use rubigo::TextTooltip;

const LIST_HEIGHT_PX: f32 = 216.0;

fn column_header(
    heading: &'static str,
    btn_id: &'static str,
    btn_label: &'static str,
    selector: &'static str,
    disabled: bool,
    on_click: impl Fn(&mut MonsterLibraryModal, &mut Context<MonsterLibraryModal>) + 'static,
    cx: &Context<MonsterLibraryModal>,
) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .child(
            div()
                .text_size(theme.text.compact)
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading),
        )
        .child(
            div().debug_selector(move || selector.to_owned()).child(
                Button::new(btn_id, btn_label)
                    .compact()
                    .disabled(disabled)
                    .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx))),
            ),
        )
}

fn monster_listbox(
    id: &'static str,
    aria_label: &'static str,
    cx: &Context<MonsterLibraryModal>,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    div()
        .id(id)
        .role(Role::ListBox)
        .aria_label(aria_label)
        .h(px(LIST_HEIGHT_PX))
        .overflow_y_scroll()
        .p(px(3.))
        .border_1()
        .border_color(colors::border())
        .bg(theme.colors.background)
        .flex()
        .flex_col()
        .gap(px(2.))
}

struct MonsterRowSpec {
    id: SharedString,
    selector: String,
    label: String,
    is_selected: bool,
    hover_monster: Option<MonsterOption>,
    game: Game,
}

fn monster_row(
    spec: MonsterRowSpec,
    on_click: impl Fn(
        &mut MonsterLibraryModal,
        &ClickEvent,
        &mut Window,
        &mut Context<MonsterLibraryModal>,
    ) + 'static,
    cx: &Context<MonsterLibraryModal>,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let selector = spec.selector;
    let mut row = style_selectable_row(
        div()
            .id(spec.id)
            .debug_selector(move || selector.clone())
            .role(Role::ListBoxOption)
            .w_full()
            .px(px(5.))
            .py(px(2.))
            .text_size(theme.text.compact)
            .focusable_row(theme)
            .cursor_pointer(),
        spec.is_selected,
        cx,
    )
    .on_click(cx.listener(on_click))
    .child(spec.label);

    if let Some(monster) = spec.hover_monster {
        let game = spec.game;
        row = row.tooltip(move |_, cx| {
            let m = monster.clone();
            cx.new(move |_| MonsterTooltipView { monster: m, game })
                .into()
        });
    }
    row
}

/// Renders Column 1: `Spectres in Build:` / `Beasts in Build:` + `Remove` + list.
pub(super) fn render_chosen_column(
    modal: &MonsterLibraryModal,
    chosen_monsters: &[(String, Option<&MonsterOption>)],
    game: Game,
    cx: &Context<MonsterLibraryModal>,
) -> Div {
    let heading = match modal.library {
        MonsterLibrary::Specters => "Spectres in Build:",
        MonsterLibrary::Beasts => "Beasts in Build:",
    };
    let can_remove = modal.selected_chosen.is_some();
    let mut list = monster_listbox("monster-chosen-list", heading, cx)
        .track_focus(&modal.chosen_focus)
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if !in_text_control(window)
                && matches!(event.keystroke.key.as_str(), "delete" | "backspace")
                && this.remove_selected_chosen(cx)
            {
                cx.stop_propagation();
            }
        }));

    for (idx, (id, monster_opt)) in chosen_monsters.iter().enumerate() {
        let label = monster_opt.map_or_else(|| id.clone(), |m| m.name.clone());
        let is_selected = modal.selected_chosen.as_deref() == Some(id.as_str());
        let row_id = id.clone();
        list = list.child(monster_row(
            MonsterRowSpec {
                id: SharedString::from(format!("monster-chosen-{idx}")),
                selector: format!("monster-chosen-row-{idx}"),
                label,
                is_selected,
                hover_monster: (*monster_opt).cloned(),
                game,
            },
            // The row keeps the focus; Delete reaches the list through it.
            move |this, _, _, cx| this.select_chosen(row_id.clone(), cx),
            cx,
        ));
    }

    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .min_w_0()
        .child(column_header(
            heading,
            "monster-remove",
            "Remove",
            "monster-remove-btn",
            !can_remove,
            |this, cx| {
                this.remove_selected_chosen(cx);
            },
            cx,
        ))
        .child(list)
}

/// Renders Column 2: `Available Spectres:` / `Available Beasts:`, sort/search, list, and filters.
pub(super) fn render_available_column(
    modal: &MonsterLibraryModal,
    visible: &[&MonsterOption],
    game: Game,
    cx: &Context<MonsterLibraryModal>,
) -> Div {
    let theme = Theme::get(cx);
    let heading = match modal.library {
        MonsterLibrary::Specters => "Available Spectres:",
        MonsterLibrary::Beasts => "Available Beasts:",
    };
    let can_add = modal.can_add_selected(visible);

    let mut col = div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .min_w_0()
        .child(column_header(
            heading,
            "monster-add",
            "Add",
            "monster-add-btn",
            !can_add,
            MonsterLibraryModal::add_selected_source,
            cx,
        ))
        .child(modal.sort_select.clone())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(div().flex_1().min_w_0().child(modal.search_input.clone()))
                .child(div().w(px(86.)).child(modal.search_mode_select.clone())),
        );

    if modal.loading {
        col = col.child(
            div()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child("Loading monsters..."),
        );
    } else if let Some(err) = &modal.load_error {
        col = col.child(
            div()
                .text_size(theme.text.small)
                .text_color(colors::danger())
                .child(format!("Could not load monsters: {err}")),
        );
    }

    col = col
        .child(render_available_list(modal, visible, game, cx))
        .child(render_filter_controls(modal, game, cx));
    col
}

fn render_available_list(
    modal: &MonsterLibraryModal,
    visible: &[&MonsterOption],
    game: Game,
    cx: &Context<MonsterLibraryModal>,
) -> Div {
    let mut list = monster_listbox("monster-available-list", "Available monsters", cx);

    for (idx, monster) in visible.iter().enumerate() {
        let is_selected = modal.selected_source.as_deref() == Some(monster.id.as_str());
        let monster_id = monster.id.clone();
        list = list.child(monster_row(
            MonsterRowSpec {
                id: SharedString::from(format!("monster-avail-{idx}")),
                selector: format!("monster-available-row-{idx}"),
                label: monster.name.clone(),
                is_selected,
                hover_monster: Some((*monster).clone()),
                game,
            },
            move |this, event, _, cx| {
                this.select_source(monster_id.clone(), cx);
                if event.click_count() == 2 {
                    this.add_monster_id(monster_id.clone(), cx);
                }
            },
            cx,
        ));
    }

    div().child(list)
}

fn render_filter_controls(
    modal: &MonsterLibraryModal,
    game: Game,
    cx: &Context<MonsterLibraryModal>,
) -> Div {
    let show_all_label = match (game, modal.library) {
        (Game::Poe1, _) => "Show All:",
        (Game::Poe2, MonsterLibrary::Specters) => "Show All Spectres:",
        (Game::Poe2, MonsterLibrary::Beasts) => "Show All Beasts:",
    };
    let show_all_tip = match modal.library {
        MonsterLibrary::Specters => {
            "By default only recommended Spectres are shown. Enable this box to show all Spectres."
        }
        MonsterLibrary::Beasts => {
            "By default only recommended Beasts are shown. Enable this box to show all Beasts."
        }
    };

    let mut flags = div()
        .flex()
        .flex_wrap()
        .justify_end()
        .items_center()
        .gap(px(10.));

    if game == Game::Poe1 {
        flags = flags.child(
            div()
                .id("monster-corpse-only-wrap")
                .tooltip(|_, cx| {
                    cx.new(|_| {
                        TextTooltip(SharedString::from(
                            "Hide Spectres found in Acts or Maps and only show Itemised Corpses \
                             obtainable through trade or Rituals.",
                        ))
                    })
                    .into()
                })
                .child(
                    Checkbox::new(
                        "monster-corpse-only",
                        "Corpse Only:",
                        modal.filter.corpses_only,
                    )
                    .label_before()
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        this.filter.corpses_only = *checked;
                        cx.notify();
                    })),
                ),
        );
    }

    flags = flags.child(
        div()
            .id("monster-show-all-wrap")
            .tooltip(move |_, cx| {
                cx.new(|_| TextTooltip(SharedString::from(show_all_tip)))
                    .into()
            })
            .child(
                Checkbox::new("monster-show-all", show_all_label, modal.filter.show_all)
                    .label_before()
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        this.filter.show_all = *checked;
                        cx.notify();
                    })),
            ),
    );

    let mut box_el = div().flex().flex_col().gap(px(6.)).child(flags);

    if modal.library == MonsterLibrary::Specters {
        let mut row1 = div().flex().gap(px(6.));
        let mut row2 = div().flex().gap(px(6.));
        for (idx, &category) in MONSTER_CATEGORIES.iter().enumerate() {
            let label = monster_category_label(category);
            let check = Checkbox::new(
                SharedString::from(format!("monster-cat-{label}")),
                label,
                modal.filter.category_enabled(category),
            )
            .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                this.filter.set_category(category, *checked);
                cx.notify();
            }));
            let cell = div().flex_1().child(check);
            if idx < 3 {
                row1 = row1.child(cell);
            } else {
                row2 = row2.child(cell);
            }
        }
        box_el = box_el.child(div().flex().flex_col().gap(px(4.)).child(row1).child(row2));
    }
    box_el
}

struct MonsterTooltipView {
    monster: MonsterOption,
    game: Game,
}

impl Render for MonsterTooltipView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        render_monster_tooltip(&self.monster, self.game, cx)
    }
}
