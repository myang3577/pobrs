//! The shared items (upstream `SharedItemListControl`): items that all builds of a game share.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use pob_session::assets::item_art::ItemArtSource;
use pob_session::library::SharedItemView;
use pob_session::views::items::pool::EMPTY_SHARED_TEXT;
use rubigo::{Button, ScrollArea, ScrollAxes, Theme};

use super::ItemsTab;
use super::confirm::ConfirmAction;
use super::drag::{DraggedItem, drag_ghost};
use super::hover::{BoundsCell, HoverPlace, probe};
use super::pool::{LIST_MAX_HEIGHT, is_delete_key, list_row, list_section};
use crate::assets::item_art::{item_art_asset, render_item_art_thumb};
use crate::session::{SessionController, SharedItemList};
use crate::widgets::colors;
use crate::widgets::item_card::item_name_color;

/// A shared item and the slots of the build that accept it.
#[derive(Debug, Clone)]
struct SharedEntry {
    item: SharedItemView,
    slots: Vec<String>,
}

/// The state of the shared items.
#[derive(Default)]
pub(super) struct SharedState {
    items: Vec<SharedEntry>,
    error: Option<String>,
    selected: Option<u32>,
    list_bounds: BoundsCell,
    scroll: ScrollHandle,
}

impl ItemsTab {
    /// Reads the shared items again.
    pub(super) fn reload_shared(&mut self, cx: &mut Context<Self>) {
        self.change_shared(
            |session, slots, done, cx| session.list_shared_items(slots, done, cx),
            cx,
        );
    }

    /// Reads the shared items of the new user folder. An ID of the old folder can name another
    /// item there, so the shared item selection and a waiting removal of a shared item end.
    pub(super) fn on_library_changed(&mut self, cx: &mut Context<Self>) {
        if self
            .confirm
            .as_ref()
            .is_some_and(|confirm| matches!(confirm.action, ConfirmAction::RemoveShared(_)))
        {
            self.confirm = None;
        }
        self.shared.selected = None;
        self.reload_shared(cx);
        cx.notify();
    }

    /// Runs a queued read or change of the shared items and shows the list that it returns.
    fn change_shared(
        &mut self,
        change: impl FnOnce(
            &mut SessionController,
            Vec<String>,
            Box<dyn FnOnce(Result<SharedItemList, String>, &mut App)>,
            &mut Context<SessionController>,
        ),
        cx: &mut Context<Self>,
    ) {
        let Some(slots) = self.build(cx).map(|build| build.equipment_slots.clone()) else {
            self.shared.items.clear();
            return;
        };
        let tab = cx.weak_entity();
        let on_done = Box::new(
            move |result: Result<SharedItemList, String>, cx: &mut App| {
                let _ = tab.update(cx, |tab, cx| tab.show_shared(result, cx));
            },
        );
        self.session
            .update(cx, |session, cx| change(session, slots, on_done, cx));
    }

    fn show_shared(&mut self, result: Result<SharedItemList, String>, cx: &mut Context<Self>) {
        match result {
            Ok(items) => {
                self.shared.items = items
                    .into_iter()
                    .map(|(item, slots)| SharedEntry { item, slots })
                    .collect();
                self.shared.error = None;
                let selected = self.shared.selected;
                if !self
                    .shared
                    .items
                    .iter()
                    .any(|e| Some(e.item.id) == selected)
                {
                    self.shared.selected = None;
                }
            }
            Err(error) => self.shared.error = Some(error),
        }
        if matches!(self.hover.place, Some((HoverPlace::Shared(_), ..))) {
            self.refresh_hover(cx);
        }
        cx.notify();
    }

    /// The text of shared item `id`.
    /// The IDs of the shared items.
    pub(super) fn shared_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.shared.items.iter().map(|entry| entry.item.id)
    }

    pub(super) const fn shared_list_bounds(&self) -> &BoundsCell {
        &self.shared.list_bounds
    }

    pub(super) fn shared_raw(&self, id: u32) -> Option<&str> {
        self.shared
            .items
            .iter()
            .find(|entry| entry.item.id == id)
            .map(|entry| entry.item.raw.as_str())
    }

    pub(super) fn shared_names(&self) -> Vec<String> {
        self.shared
            .items
            .iter()
            .map(|entry| entry.item.name.clone())
            .collect()
    }

    /// Adds a copy of build item `id` to the shared items.
    pub(super) fn share_item(&mut self, id: u32, cx: &mut Context<Self>) {
        self.change_shared(
            move |session, slots, done, cx| session.share_item(id, slots, done, cx),
            cx,
        );
    }

    /// Adds item text to the shared items.
    pub(super) fn share_text(&mut self, raw: String, cx: &mut Context<Self>) {
        self.change_shared(
            move |session, slots, done, cx| session.share_item_text(raw, slots, done, cx),
            cx,
        );
    }

    /// Removes shared item `id`.
    pub(super) fn remove_shared(&mut self, id: u32, cx: &mut Context<Self>) {
        if self.shared.selected == Some(id) {
            self.shared.selected = None;
        }
        self.change_shared(
            move |session, slots, done, cx| session.delete_shared_item(id, slots, done, cx),
            cx,
        );
    }

    /// Selects shared item `id`.
    pub(super) fn select_shared(&mut self, id: u32) {
        self.shared.selected = Some(id);
    }

    /// Asks to remove the selected shared item.
    pub(super) fn request_remove_shared(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self
            .shared
            .items
            .iter()
            .find(|entry| Some(entry.item.id) == self.shared.selected)
        else {
            return;
        };
        let message = format!(
            "Are you sure you want to remove '{}' from the shared item list?",
            entry.item.name
        );
        let id = entry.item.id;
        self.ask("Delete Item", message, ConfirmAction::RemoveShared(id), cx);
    }

    /// The shared items section.
    pub(super) fn render_shared(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let selected = self.shared.selected;
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child("Shared items:")
            .child(
                Button::new("shared-delete", "Delete")
                    .disabled(selected.is_none())
                    .on_click(cx.listener(|tab, _, _, cx| tab.request_remove_shared(cx))),
            );
        let error = self.shared.error.clone().map(|error| {
            div()
                .px(px(12.))
                .py(px(8.))
                .border_1()
                .border_color(colors::danger())
                .text_color(colors::danger())
                .child(error)
        });
        let empty = self.shared.items.is_empty().then(|| {
            div()
                .my(px(14.))
                .text_color(theme.colors.text_muted)
                .child(EMPTY_SHARED_TEXT)
        });
        let rows: Vec<AnyElement> = self
            .shared
            .items
            .iter()
            .map(|entry| self.render_shared_row(entry, window, cx))
            .collect();
        let hovered = matches!(self.hover.place, Some((HoverPlace::Shared(_), ..)));
        let card = hovered
            .then(|| self.render_hover_card(window, cx))
            .flatten();
        list_section(cx)
            .id("shared-items")
            .debug_selector(|| "shared-items".to_owned())
            .can_drop(|dragged, _, _| {
                dragged
                    .downcast_ref::<DraggedItem>()
                    .is_some_and(|item| !matches!(item, DraggedItem::Shared { .. }))
            })
            .on_drop(
                cx.listener(|tab, dragged: &DraggedItem, _, cx| match dragged {
                    DraggedItem::Pool { id, .. } => tab.share_item(*id, cx),
                    DraggedItem::Catalog { item, .. } => tab.share_text(item.raw.clone(), cx),
                    DraggedItem::Shared { .. } => {}
                }),
            )
            .child(header)
            .children(error)
            .children(empty)
            .child(
                div()
                    .id("shared-list")
                    .relative()
                    .child(probe(&self.shared.list_bounds))
                    .child(
                        div()
                            .scroll_area("shared-rows", ScrollAxes::Vertical, &self.shared.scroll)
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

    fn render_shared_row(
        &self,
        entry: &SharedEntry,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = entry.item.id;
        let raw = entry.item.raw.clone();
        let open_raw = raw.clone();
        let bounds = Rc::clone(&self.shared.list_bounds);
        let drag = DraggedItem::Shared {
            id,
            name: entry.item.name.clone(),
            raw: raw.clone(),
            slots: entry.slots.clone(),
        };
        let art_path = {
            let session = self.session.read(cx);
            item_art_asset(
                session.build_session(),
                session.active_game(),
                ItemArtSource::text(&raw),
            )
            .map(|art| art.path)
        };
        let icon = art_path
            .as_ref()
            .and_then(|path| render_item_art_thumb(path, 20., window, cx));
        let row = list_row(
            SharedString::from(format!("shared-row-{id}")),
            self.shared.selected == Some(id),
            cx,
        );
        let (row, _) = self.hover.rows.track(&HoverPlace::Shared(id), row, cx);
        let row = row
            .debug_selector(move || format!("shared-row-{id}"))
            .text_color(item_name_color(&raw))
            .children(icon)
            .child(div().min_w_0().truncate().child(entry.item.name.clone()))
            .on_hover(cx.listener(move |tab, hovered: &bool, _, cx| {
                tab.set_hover(HoverPlace::Shared(id), *hovered, Rc::clone(&bounds), cx);
            }))
            .on_click(cx.listener(move |tab, event: &ClickEvent, _, cx| {
                tab.shared.selected = Some(id);
                cx.notify();
                if event.click_count() == 2 {
                    tab.open_item_text(open_raw.clone(), cx);
                }
            }))
            .on_key_down(cx.listener(move |tab, event: &KeyDownEvent, _, cx| {
                if is_delete_key(event) {
                    cx.stop_propagation();
                    tab.shared.selected = Some(id);
                    tab.request_remove_shared(cx);
                }
            }))
            .on_drag(drag, drag_ghost);
        Self::with_item_menu(row, HoverPlace::Shared(id), cx).into_any_element()
    }
}
