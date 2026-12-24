//! The shared items (upstream `SharedItemListControl`): items that all builds of a game share.

use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use pob_session::assets::item_art::ItemArtSource;
use pob_session::library::SharedItemView;
use pob_session::views::items::card::ItemDisplay;
use pob_session::views::items::pool::{EMPTY_SHARED_TEXT, shared_delete_message};
use rubigo::{Button, IconName, Panel};

use super::ItemsTab;
use super::confirm::ConfirmAction;
use super::drag::{DraggedItem, drag_ghost};
use super::hover::HoverPlace;
use super::layout::gear_hue;
use super::pool::{ListRow, is_delete_key, list_notice, row_list};
use crate::session::{SessionController, SharedItemList};
use crate::widgets::colors;

/// A shared item and the slots of the build that accept it.
#[derive(Debug, Clone)]
pub(super) struct SharedEntry {
    pub(super) item: SharedItemView,
    pub(super) slots: Vec<String>,
}

/// The state of the shared items.
#[derive(Default)]
pub(super) struct SharedState {
    items: Vec<SharedEntry>,
    error: Option<String>,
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
    /// item there, so the selection of a shared item and a waiting removal of one end.
    pub(super) fn on_library_changed(&mut self, cx: &mut Context<Self>) {
        if self
            .confirm
            .as_ref()
            .is_some_and(|confirm| matches!(confirm.action, ConfirmAction::RemoveShared(_)))
        {
            self.confirm = None;
        }
        if matches!(self.selection, HoverPlace::Shared(_)) {
            self.select_first_slot(cx);
        }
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
            self.sync_shared_upgrades(cx);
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
            }
            Err(error) => self.shared.error = Some(error),
        }
        if matches!(self.hover.place, Some((HoverPlace::Shared(_), ..))) {
            self.refresh_hover(cx);
        }
        self.sync_selection(cx);
        self.sync_shared_upgrades(cx);
        cx.notify();
    }

    /// The IDs of the shared items.
    pub(super) fn shared_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.shared.items.iter().map(|entry| entry.item.id)
    }

    /// Shared item `id` with its slots.
    pub(super) fn shared_entry(&self, id: u32) -> Option<&SharedEntry> {
        self.shared.items.iter().find(|entry| entry.item.id == id)
    }

    /// The text of shared item `id`.
    pub(super) fn shared_raw(&self, id: u32) -> Option<&str> {
        self.shared_entry(id).map(|entry| entry.item.raw.as_str())
    }

    /// Gives the shared items to the upgrades.
    fn sync_shared_upgrades(&self, cx: &mut Context<Self>) {
        let items = self
            .shared
            .items
            .iter()
            .map(|entry| (entry.item.clone(), entry.slots.clone()))
            .collect();
        self.upgrades
            .update(cx, |upgrades, cx| upgrades.set_shared(items, cx));
    }

    /// Adds a copy of shared item `id` to the build.
    pub(super) fn add_shared_to_build(&mut self, id: u32, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(move |session| session.add_shared_item(id), cx);
        });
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
        self.change_shared(
            move |session, slots, done, cx| session.delete_shared_item(id, slots, done, cx),
            cx,
        );
    }

    /// Asks to remove shared item `id`.
    pub(super) fn request_remove_shared(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some(entry) = self.shared_entry(id) else {
            return;
        };
        let message = shared_delete_message(&entry.item.name);
        self.ask("Delete item", message, ConfirmAction::RemoveShared(id), cx);
    }

    /// The "Shared items" panel.
    pub(super) fn render_shared(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let error = self
            .shared
            .error
            .clone()
            .map(|error| div().text_color(colors::danger()).child(error));
        let empty = self
            .shared
            .items
            .is_empty()
            .then(|| list_notice(EMPTY_SHARED_TEXT, cx));
        let rows: Vec<AnyElement> = self
            .shared
            .items
            .iter()
            .map(|entry| self.render_shared_row(entry, window, cx))
            .collect();
        let panel = Panel::new("Shared items")
            .icon(IconName::PackagePlus, gear_hue())
            .children(error)
            .children(empty)
            .child(row_list("shared-rows", &self.shared.scroll, rows));
        div()
            .id("shared-items")
            .debug_selector(|| "shared-items".to_owned())
            .flex_none()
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
            .child(panel)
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
        let display = ItemDisplay::parse(&raw, None);
        let delete = Button::new(
            SharedString::from(format!("shared-delete-{id}")),
            format!("Delete {}", display.name),
        )
        .icon_only(IconName::Trash2)
        .compact()
        .on_click(cx.listener(move |tab, _, _, cx| {
            cx.stop_propagation();
            tab.request_remove_shared(id, cx);
        }));
        let row = ListRow {
            place: HoverPlace::Shared(id),
            selector: format!("shared-row-{id}"),
            name: entry.item.name.clone(),
            detail: None,
            raw: raw.clone(),
            art: self.row_art(ItemArtSource::text(&raw), None, window, cx),
            delete,
        };
        let drag = DraggedItem::Shared {
            id,
            name: entry.item.name.clone(),
            raw: raw.clone(),
            slots: entry.slots.clone(),
        };
        let row = self
            .render_list_row(row, window, cx)
            .on_click(cx.listener(move |tab, event: &ClickEvent, _, cx| {
                tab.select_place(HoverPlace::Shared(id), cx);
                if event.click_count() == 2 {
                    tab.open_item_text(raw.clone(), cx);
                }
            }))
            .on_key_down(cx.listener(move |tab, event: &KeyDownEvent, _, cx| {
                if is_delete_key(event) {
                    cx.stop_propagation();
                    tab.request_remove_shared(id, cx);
                }
            }))
            .on_drag(drag, drag_ghost);
        Self::with_item_menu(row, HoverPlace::Shared(id), cx).into_any_element()
    }
}
