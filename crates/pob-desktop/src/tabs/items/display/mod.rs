//! The right column: the display item (its buttons, its controls, and its card), or "Create
//! custom...", the tip, and the shared items while no item is open. Items open as the display item
//! by a double-click in a list, the `E` key over a slot, or a paste.

mod buttons;

use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyElement, App, Context, Entity, IntoElement, ParentElement, Styled, Window, div, px};
use pob_app::ComparedItem;
use pob_data_gen::assets::GameAssetManifest;
use pob_workbench::views::items::pool::DISPLAY_ITEM_TIP;
use rubigo::Theme;

use super::ItemsTab;
use crate::widgets::item_card::{ItemCardView, PreviewTarget};
use crate::workbench::{EditOutcome, WorkbenchStore};

/// The asset manifest of the active game of `store`.
pub(super) fn game_manifest(
    store: &Entity<WorkbenchStore>,
    cx: &App,
) -> Option<Arc<GameAssetManifest>> {
    let store = store.read(cx);
    store
        .workbench()
        .game_asset_manifest(store.active_game())
        .ok()
        .flatten()
}

impl ItemsTab {
    /// The asset manifest of the active game.
    pub(super) fn manifest(&self, cx: &App) -> Option<Arc<GameAssetManifest>> {
        game_manifest(&self.store, cx)
    }

    /// Shows a copy of build item `id` as the display item.
    pub(super) fn open_build_item(&mut self, id: u32, cx: &mut Context<Self>) {
        let tab = cx.entity().downgrade();
        self.store.update(cx, |store, cx| {
            store.run_edit_then(
                move |wb| wb.open_build_item(id),
                move |outcome, store, cx| opened(&tab, &outcome, store, cx),
                cx,
            );
        });
    }

    /// Shows item text as the display item. The text first takes what it takes from the equipped
    /// item of its slot (`ItemsTabClass:CreateDisplayItemFromRaw`).
    pub(super) fn open_item_text(&mut self, raw: String, cx: &mut Context<Self>) {
        let tab = cx.entity().downgrade();
        self.store.update(cx, |store, cx| {
            store.run_edit_then(
                move |wb| {
                    let text = wb.updated_item_text(&raw).unwrap_or(raw);
                    wb.open_item_text(&text)
                },
                move |outcome, store, cx| opened(&tab, &outcome, store, cx),
                cx,
            );
        });
    }

    /// Asks for the stat changes of the display item.
    pub(super) fn sync_display_preview(&mut self, cx: &mut Context<Self>) {
        let show = self.show_diffs(cx);
        let target = self.build(cx).and_then(|build| {
            let item = build.display_item.as_ref()?;
            Some(PreviewTarget {
                raw: item.raw.clone(),
                item: ComparedItem::Text(item.raw.clone()),
                card: build.item_cards.get(&item.id).cloned(),
                compare: true,
                slot: None,
                base: None,
            })
        });
        let store = self.store.clone();
        self.display_preview.set(
            target.as_ref(),
            show,
            &store,
            |tab: &mut Self| &mut tab.display_preview,
            cx,
        );
    }

    /// The right column.
    pub(super) fn render_details(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let status = self.clipboard_status.clone().map(|status| {
            div()
                .my(px(4.))
                .text_color(theme.colors.text_muted)
                .child(status)
        });
        let mut column = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .min_w(px(462.))
            .flex_1();
        let display = self.build(cx).and_then(|build| build.display_item.clone());
        let Some(item) = display else {
            let tip = div()
                .flex()
                .flex_col()
                .text_color(theme.colors.text_muted)
                .children(
                    DISPLAY_ITEM_TIP
                        .iter()
                        .map(|line| div().my(px(14.)).child(*line)),
                );
            column = column
                .child(self.render_create_row(cx))
                .child(tip)
                .children(status);
            if self.build(cx).is_some() {
                column = column.child(self.render_shared(window, cx));
            }
            return column.into_any_element();
        };
        let busy = self.store.read(cx).has_pending_edits();
        let buttons = Self::render_display_buttons(&item, busy, cx);
        let controls = self.render_item_controls(&item, busy, cx);
        let store = self.store.clone();
        let item_id = item.id;
        let toggle = Rc::new(move |line: usize, _: &mut Window, cx: &mut App| {
            store.update(cx, |store, cx| {
                store.run_edit(move |wb| wb.toggle_item_mod_line(item_id, line), cx);
            });
        });
        let card = ItemCardView::new(item.raw.clone(), self.display_preview.card().cloned())
            .id("display-item-card")
            .manifest(self.manifest(cx))
            .base(
                item.craft_state.base_name.clone(),
                item.craft_state.base_lines.clone(),
            )
            .diffs(self.display_preview.diffs())
            .on_toggle_line(toggle);
        column
            .children(status)
            .child(buttons)
            .children(controls)
            .child(div().flex().child(card))
            .into_any_element()
    }
}

/// Counts an opened display item, so the tab scrolls to it.
fn opened(
    tab: &gpui::WeakEntity<ItemsTab>,
    outcome: &EditOutcome,
    store: &mut WorkbenchStore,
    cx: &mut Context<WorkbenchStore>,
) {
    match outcome {
        EditOutcome::Applied => {
            let _ = tab.update(cx, |tab, cx| {
                tab.open_count += 1;
                cx.notify();
            });
        }
        EditOutcome::Failed(message) => store.set_error(message.clone(), cx),
        EditOutcome::Dropped => {}
    }
}
