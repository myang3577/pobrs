//! The right column: the display item (its buttons, its controls, and its card), or "Create
//! custom...", the tip, and the shared items while no item is open. Items open as the display item
//! by a double-click in a list, the `E` key over a slot, or a paste.

mod buttons;
mod menu;

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Subscription, Window, div, px,
};
use pob_build::ComparedItem;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::assets::item_art::ItemArtSource;
use pob_session::views::items::pool::DISPLAY_ITEM_TIP;
use rubigo::Theme;

use super::ItemsTab;
use super::controls::ItemControls;
use crate::assets::item_art::item_art_asset_path;
use crate::session::{EditOutcome, SessionController};
use crate::widgets::context_menu::object_menu;
use crate::widgets::item_card::{ItemCardView, PreviewTarget};

/// The asset manifest of the active game of `session`.
pub(super) fn game_manifest(
    session: &Entity<SessionController>,
    cx: &App,
) -> Option<Arc<GameAssetManifest>> {
    let session = session.read(cx);
    session
        .build_session()
        .assets()
        .game_asset_manifest(session.active_game())
        .ok()
        .flatten()
}

/// Resolves the canonical GPUI item art asset path for an item of the active game of `session`.
pub(super) fn active_item_art(
    session: &Entity<SessionController>,
    source: ItemArtSource<'_>,
    cx: &App,
) -> Option<SharedString> {
    let session = session.read(cx);
    item_art_asset_path(session.build_session(), session.active_game(), source)
}

/// The controls of the open display item, which last until another item opens.
pub(super) struct OpenControls {
    /// The `open_count` of the item.
    open_count: u64,
    item_id: u32,
    view: Entity<ItemControls>,
    _subscription: Subscription,
}

impl ItemsTab {
    /// Makes the controls of the open display item, or drops them when no item is open.
    pub(super) fn sync_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let item_id = self
            .build(cx)
            .and_then(|build| build.display_item.as_ref())
            .map(|item| item.id);
        let Some(item_id) = item_id else {
            self.controls = None;
            return;
        };
        let current = self
            .controls
            .as_ref()
            .is_some_and(|open| open.item_id == item_id && open.open_count == self.open_count);
        if current {
            return;
        }
        let session = self.session.clone();
        let view = cx.new(|cx| ItemControls::new(session, item_id, window, cx));
        let subscription = cx.subscribe_in(&view, window, |tab, _, event, window, cx| {
            tab.on_controls_event(event, window, cx);
        });
        self.controls = Some(OpenControls {
            open_count: self.open_count,
            item_id,
            view,
            _subscription: subscription,
        });
    }

    /// The asset manifest of the active game.
    pub(super) fn manifest(&self, cx: &App) -> Option<Arc<GameAssetManifest>> {
        game_manifest(&self.session, cx)
    }

    /// Shows a copy of build item `id` as the display item.
    pub(crate) fn open_build_item(&mut self, id: u32, cx: &mut Context<Self>) {
        let tab = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.run_edit_then(
                move |session| session.open_build_item(id),
                move |outcome, session, cx| opened(&tab, &outcome, session, cx),
                cx,
            );
        });
    }

    /// Shows item text as the display item. The text first takes what it takes from the equipped
    /// item of its slot (`ItemsTabClass:CreateDisplayItemFromRaw`).
    pub(super) fn open_item_text(&mut self, raw: String, cx: &mut Context<Self>) {
        let tab = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.run_edit_then(
                move |session| {
                    let text = session.updated_item_text(&raw).unwrap_or(raw);
                    session.open_item_text(&text)
                },
                move |outcome, session, cx| opened(&tab, &outcome, session, cx),
                cx,
            );
        });
    }

    /// Asks for the stat changes of the display item.
    pub(super) fn sync_display_preview(&mut self, cx: &mut Context<Self>) {
        let target = self.build(cx).and_then(|build| {
            let item = build.display_item.as_ref()?;
            Some(PreviewTarget {
                raw: item.raw.clone(),
                item: ComparedItem::Text(item.raw.clone()),
                card: build.item_cards.get(&item.id).cloned(),
                compare: true,
                slot: None,
                base: None,
                selected_variant: item.controls.selected_variant,
            })
        });
        let session = self.session.clone();
        self.display_preview.set(
            target.as_ref(),
            &session,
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
            // Paragraph margins of 14 px that collapse into one gap.
            let tip = div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .text_color(theme.colors.text_muted)
                .children(DISPLAY_ITEM_TIP.iter().map(|line| div().child(*line)));
            column = column
                .child(self.render_create_row(cx))
                .child(tip)
                .children(status);
            if self.build(cx).is_some() {
                column = column.child(self.render_shared(window, cx));
            }
            return column.into_any_element();
        };
        let busy = self.session.read(cx).has_pending_edits();
        let buttons = Self::render_display_buttons(&item, busy, cx);
        let controls = self
            .controls
            .as_ref()
            .filter(|controls| controls.item_id == item.id)
            .map(|controls| controls.view.clone());
        let session = self.session.clone();
        let item_id = item.id;
        let toggle = Rc::new(move |line: usize, _: &mut Window, cx: &mut App| {
            session.update(cx, |session, cx| {
                session.run_edit(
                    move |session| session.toggle_item_mod_line(item_id, line),
                    cx,
                );
            });
        });
        let tab = cx.entity().downgrade();
        let display_card = self.display_preview.card().cloned();
        let art = active_item_art(
            &self.session,
            ItemArtSource {
                raw: &item.raw,
                base_name: Some(&item.craft_state.base_name),
                base_id: display_card
                    .as_ref()
                    .and_then(|card| card.base_id.as_deref()),
                selected_variant: item.controls.selected_variant,
            },
            cx,
        );
        let card = ItemCardView::new(item.raw.clone(), display_card)
            .id("display-item-card")
            .manifest(self.manifest(cx))
            .item_art(art)
            .base(
                item.craft_state.base_name.clone(),
                item.craft_state.base_lines.clone(),
            )
            .diffs(self.display_preview.diffs())
            .skills(self.display_preview.skills())
            .on_toggle_line(toggle);
        column
            .children(status)
            .child(buttons)
            .children(controls)
            .child(object_menu(
                "display-item-menu",
                div().flex().child(card),
                move |_, cx| {
                    tab.update(cx, |tab, cx| tab.display_item_menu(cx))
                        .unwrap_or_default()
                },
            ))
            .into_any_element()
    }
}

/// Counts an opened display item, so the tab scrolls to it.
fn opened(
    tab: &gpui::WeakEntity<ItemsTab>,
    outcome: &EditOutcome,
    session: &mut SessionController,
    cx: &mut Context<SessionController>,
) {
    match outcome {
        EditOutcome::Applied => {
            let _ = tab.update(cx, |tab, cx| {
                tab.open_count += 1;
                cx.notify();
            });
        }
        EditOutcome::Failed(message) => session.set_error(message.clone(), cx),
        EditOutcome::Dropped => {}
    }
}
