//! Drawing of the item pool.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, img,
    prelude::FluentBuilder, px, rgb,
};
use pob_core::Game;
use pob_session::views::items::BuildItemView;
use pob_session::views::items::card::build_item_icon;
use pob_session::views::items::pool::{
    ANY_LOADOUT, EMPTY_POOL_TEXT, NO_FILTER_MATCH_TEXT, socketed_ids, unused_item_ids, usage_suffix,
};
use rubigo::{Button, ScrollArea, ScrollAxes, Theme};

use super::super::ItemsTab;
use super::super::drag::{DraggedItem, drag_ghost};
use super::super::hover::{HoverPlace, probe, tagged};
use crate::assets::asset_path;
use crate::assets::item_art::{item_art_asset_path, render_item_art_thumb};
use crate::widgets::item_card::item_name_color;

/// Height of the scrolling pool and shared lists (`19.25rem`).
pub(in super::super) const LIST_MAX_HEIGHT: f32 = 308.;

/// The flex weights of the toolbar controls.
const TOOLBAR_WEIGHTS: [f32; 5] = [110., 42., 84., 58., 50.];

/// A section box of the item lists.
pub(in super::super) fn list_section(cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(12.))
        .bg(theme.colors.surface)
        .border_1()
        .border_color(crate::widgets::colors::border())
}

/// Whether `event` is the Delete or Backspace key with no modifier, which deletes the focused row.
pub(in super::super) fn is_delete_key(event: &KeyDownEvent) -> bool {
    let keystroke = &event.keystroke;
    matches!(keystroke.key.as_str(), "delete" | "backspace") && !keystroke.modifiers.modified()
}

/// A row of an item list: `selected` rows have an accent border.
pub(in super::super) fn list_row(
    id: SharedString,
    selected: bool,
    cx: &App,
) -> gpui::Stateful<Div> {
    let theme = Theme::get(cx);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(5.6))
        .px(px(5.6))
        .py(px(4.))
        .bg(rgb(0x0014_1416))
        .border_1()
        .border_color(if selected {
            theme.colors.accent
        } else {
            crate::widgets::colors::border()
        })
        .cursor_pointer()
        .hover(|style| style.bg(theme.controls.button.bg.hover))
}

/// The item type icon of a row.
pub(in super::super) fn row_icon(
    game: Game,
    key: Option<&str>,
    cx: &App,
    tab: &ItemsTab,
) -> Option<AnyElement> {
    let manifest = tab.manifest(cx)?;
    let path = manifest.ui_icons.get(key?)?;
    Some(
        img(SharedString::from(asset_path(game, path)))
            .size(px(16.))
            .flex_none()
            .into_any_element(),
    )
}

fn weighted(el: impl IntoElement, weight: f32) -> Div {
    let mut cell = div().min_w_0().flex_basis(px(0.));
    cell.style().flex_grow = Some(weight);
    cell.child(el)
}

impl ItemsTab {
    /// The item pool section.
    /// The loadout filter, Sort, Del Unused, Del All, and Delete (`ItemListControl.lua`).
    fn render_pool_toolbar(
        &self,
        can_edit: bool,
        count: usize,
        unused: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let has_selection = self.selected_pool_item(cx).is_some();
        let toolbar_button = |id: &'static str, label: &'static str, enabled: bool| {
            Button::new(id, label)
                .px_0()
                .whitespace_nowrap()
                .disabled(!enabled)
        };
        let buttons = [
            toolbar_button("pool-sort", "Sort", can_edit && count > 0)
                .on_click(cx.listener(|tab, _, _, cx| tab.sort_pool(cx))),
            toolbar_button("pool-del-unused", "Del Unused", can_edit && unused > 0)
                .on_click(cx.listener(|tab, _, _, cx| tab.delete_unused(cx))),
            toolbar_button("pool-del-all", "Del All", can_edit && count > 0)
                .on_click(cx.listener(|tab, _, _, cx| tab.request_delete_all(cx))),
            toolbar_button("pool-delete", "Delete", can_edit && has_selection)
                .on_click(cx.listener(|tab, _, _, cx| tab.delete_selected_pool_item(cx))),
        ];
        let mut toolbar = div().flex().items_center().gap(px(4.)).child(weighted(
            self.pool.loadout.select().clone(),
            TOOLBAR_WEIGHTS[0],
        ));
        let ids = [
            "pool-sort",
            "pool-del-unused",
            "pool-del-all",
            "pool-delete",
        ];
        for ((button, weight), id) in buttons.into_iter().zip(&TOOLBAR_WEIGHTS[1..]).zip(ids) {
            toolbar = toolbar.child(weighted(tagged(id.to_owned(), button), *weight));
        }
        toolbar
    }

    pub(in super::super) fn render_pool(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let can_edit = self.pool_can_edit(cx);
        let (count, unused) = self.build(cx).map_or((0, 0), |build| {
            let socketed = socketed_ids(&build.jewel_sockets);
            (
                build.all_items.len(),
                unused_item_ids(&build.all_items, &socketed).len(),
            )
        });
        let toolbar = self.render_pool_toolbar(can_edit, count, unused, cx);
        let visible: Vec<BuildItemView> =
            self.visible_pool_items(cx).into_iter().cloned().collect();
        let theme = Theme::get(cx);
        let empty = visible.is_empty().then(|| {
            let text = if count == 0 {
                EMPTY_POOL_TEXT
            } else {
                NO_FILTER_MATCH_TEXT
            };
            div()
                .my(px(14.))
                .text_color(theme.colors.text_muted)
                .child(text)
        });
        let rows: Vec<AnyElement> = visible
            .iter()
            .map(|item| self.render_pool_row(item, can_edit, window, cx))
            .collect();
        let hovered = matches!(self.hover.place, Some((HoverPlace::Pool(_), ..)));
        let card = hovered
            .then(|| self.render_hover_card(window, cx))
            .flatten();
        list_section(cx)
            .id("item-pool")
            .debug_selector(|| "item-pool".to_owned())
            .can_drop(move |dragged, _, _| {
                can_edit
                    && dragged
                        .downcast_ref::<DraggedItem>()
                        .is_some_and(|item| !matches!(item, DraggedItem::Pool { .. }))
            })
            .on_drop(cx.listener(|tab, dragged: &DraggedItem, _, cx| {
                tab.add_dropped_item(dragged, cx);
            }))
            .child(toolbar)
            .children(empty)
            .child(
                div()
                    .id("pool-list")
                    .relative()
                    .child(probe(&self.pool.list_bounds))
                    .child(
                        div()
                            .scroll_area("pool-rows", ScrollAxes::Vertical, &self.pool.scroll)
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .max_h(px(LIST_MAX_HEIGHT))
                            .children(rows),
                    ),
            )
            .children(card)
            .into_any_element()
    }

    fn pool_row_icon(
        &self,
        game: Game,
        item: &BuildItemView,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (has_item_art, art_path) = {
            let session = self.session.read(cx).build_session();
            let has_manifest = session
                .assets()
                .item_art_manifest(game)
                .ok()
                .flatten()
                .is_some();
            let path = has_manifest
                .then(|| {
                    item_art_asset_path(
                        session,
                        game,
                        &item.raw,
                        Some(&item.craft_state.base_name),
                        item.base_id.as_deref(),
                    )
                })
                .flatten();
            (has_manifest, path)
        };
        if has_item_art {
            art_path
                .as_ref()
                .and_then(|path| render_item_art_thumb(path, 20., window, cx))
        } else {
            row_icon(game, build_item_icon(game, item), cx, self)
        }
    }

    fn render_pool_row(
        &self,
        item: &BuildItemView,
        can_edit: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((game, suffix)) = self.build(cx).map(|build| {
            let socketed = socketed_ids(&build.jewel_sockets);
            (build.game, usage_suffix(item, &build.sets, &socketed))
        }) else {
            return div().into_any_element();
        };
        let icon = self.pool_row_icon(game, item, window, cx);
        let theme = Theme::get(cx);
        let id = item.id;
        let bounds = Rc::clone(&self.pool.list_bounds);
        let click_item = item.clone();
        let aux_item = item.clone();
        let can_reorder = self.pool.choice == ANY_LOADOUT;
        let drag = DraggedItem::Pool {
            id,
            name: item.name.clone(),
            slots: item.compatible_slots.clone(),
        };
        let row = list_row(
            SharedString::from(format!("pool-row-{id}")),
            self.pool.selected == Some(id),
            cx,
        );
        let (row, _) = self.hover.rows.track(&HoverPlace::Pool(id), row, cx);
        let row = row
            .debug_selector(move || format!("pool-row-{id}"))
            .text_color(item_name_color(&item.raw))
            .children(icon)
            .child(div().min_w_0().truncate().child(item.name.clone()))
            .children(suffix.map(|suffix| {
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_color(theme.colors.text_muted)
                    .child(suffix)
            }))
            .on_hover(cx.listener(move |tab, hovered: &bool, _, cx| {
                tab.set_hover(HoverPlace::Pool(id), *hovered, Rc::clone(&bounds), cx);
            }))
            .on_click(cx.listener(move |tab, event: &ClickEvent, _, cx| {
                tab.click_pool_item(&click_item, event.modifiers(), cx);
                if event.click_count() == 2 && can_edit {
                    tab.open_build_item(id, cx);
                }
            }))
            .on_aux_click(cx.listener(move |tab, event: &ClickEvent, _, cx| {
                if let Some(modifiers) =
                    crate::widgets::input::pointer::ctrl_click_modifiers(event, cx)
                {
                    tab.click_pool_item(&aux_item, modifiers, cx);
                }
            }))
            .on_key_down(cx.listener(move |tab, event: &KeyDownEvent, _, cx| {
                if is_delete_key(event) {
                    cx.stop_propagation();
                    tab.pool.selected = Some(id);
                    tab.delete_selected_pool_item(cx);
                }
            }))
            .when(can_edit, |row| row.on_drag(drag, drag_ghost))
            .can_drop(move |dragged, _, _| {
                dragged
                    .downcast_ref::<DraggedItem>()
                    .is_some_and(|dragged| match dragged {
                        DraggedItem::Pool { id: dragged, .. } => can_reorder && *dragged != id,
                        DraggedItem::Catalog { .. } | DraggedItem::Shared { .. } => can_edit,
                    })
            })
            .on_drop(cx.listener(move |tab, dragged: &DraggedItem, _, cx| {
                cx.stop_propagation();
                match dragged {
                    DraggedItem::Pool { id: dragged, .. } => tab.move_pool_item(*dragged, id, cx),
                    DraggedItem::Catalog { .. } | DraggedItem::Shared { .. } => {
                        tab.add_dropped_item(dragged, cx);
                    }
                }
            }));
        Self::with_item_menu(row, HoverPlace::Pool(id), cx).into_any_element()
    }

    /// Adds an item dropped from a database or the shared items to the pool.
    pub(in super::super) fn add_dropped_item(
        &mut self,
        dragged: &DraggedItem,
        cx: &mut Context<Self>,
    ) {
        match dragged {
            DraggedItem::Pool { .. } => {}
            DraggedItem::Catalog { item, .. } => {
                let raw = item.raw.clone();
                self.session.update(cx, |session, cx| {
                    session.run_edit(move |session| session.add_item(&raw), cx);
                });
            }
            DraggedItem::Shared { id, .. } => {
                let id = *id;
                self.session.update(cx, |session, cx| {
                    session.run_edit(move |session| session.add_shared_item(id), cx);
                });
            }
        }
    }

    /// Equips an item dropped on `slot`.
    pub(in super::super) fn drop_on_slot(
        &mut self,
        slot: &str,
        dragged: &DraggedItem,
        cx: &mut Context<Self>,
    ) {
        match dragged {
            DraggedItem::Pool { id, .. } => self.equip_slot(slot, Some(*id), cx),
            DraggedItem::Catalog { item, .. } => self.equip_custom(slot, item.raw.clone(), cx),
            DraggedItem::Shared { raw, .. } => self.equip_custom(slot, raw.clone(), cx),
        }
    }

    /// Adds item text to the build and equips it in `slot`.
    pub(in super::super) fn equip_custom(
        &mut self,
        slot: &str,
        raw: String,
        cx: &mut Context<Self>,
    ) {
        let slot = slot.to_owned();
        self.session.update(cx, |session, cx| {
            session.run_edit(move |session| session.equip_custom_item(&slot, &raw), cx);
        });
    }
}
