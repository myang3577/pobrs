//! The editor of the open item: its controls and its card, with the buttons that save or drop it
//! below them.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, ParentElement, Styled, Subscription, WeakEntity,
    Window, div, px,
};
use pob_build::ComparedItem;
use pob_session::assets::item_art::ItemArtSource;
use pob_session::views::DisplayItemView;
use rubigo::{IconName, Panel};

use super::super::ItemsTab;
use super::super::controls::ItemControls;
use super::super::hover::HoverPlace;
use super::super::layout::gear_hue;
use super::{active_item_art, page_panel};
use crate::session::{EditOutcome, SessionController};
use crate::widgets::context_menu::object_menu;
use crate::widgets::item_card::{ItemCardView, PreviewTarget};

/// Width of the controls. The width of the card changes with its stat changes, and a slider has to
/// stay under the pointer then.
const CONTROLS_WIDTH: f32 = 520.;

/// The controls of the open item, which last until another item opens.
pub(in super::super) struct OpenControls {
    /// The `open_count` of the item.
    open_count: u64,
    item_id: u32,
    view: Entity<ItemControls>,
    _subscription: Subscription,
}

impl ItemsTab {
    /// Makes the controls of the open item, or drops them when no item is open.
    pub(in super::super) fn sync_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    /// Opens a copy of build item `id` in the editor, and selects the place of the item.
    pub(crate) fn open_build_item(&mut self, id: u32, cx: &mut Context<Self>) {
        self.select_place(HoverPlace::Pool(id), cx);
        let tab = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.run_edit_then(
                move |session| session.open_build_item(id),
                move |outcome, session, cx| opened(&tab, &outcome, session, cx),
                cx,
            );
        });
    }

    /// Opens item text in the editor. The text first takes what it takes from the equipped item
    /// of its slot (`ItemsTabClass:CreateDisplayItemFromRaw`).
    pub(in super::super) fn open_item_text(&mut self, raw: String, cx: &mut Context<Self>) {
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

    /// Asks for the stat changes of the open item.
    pub(in super::super) fn sync_display_preview(&mut self, cx: &mut Context<Self>) {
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

    /// The panel of the open item.
    pub(super) fn render_editor(
        &self,
        item: &DisplayItemView,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = if item.saved_id.is_some() {
            "Edit item"
        } else {
            "New item"
        };
        let controls = self
            .controls
            .as_ref()
            .filter(|controls| controls.item_id == item.id)
            .map(|controls| {
                div()
                    .flex_none()
                    .w(px(CONTROLS_WIDTH))
                    .max_w_full()
                    .child(controls.view.clone())
            });
        let card = self.editor_card(item, cx);
        let tab = cx.entity().downgrade();
        let body = div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(14.))
            .pb(px(10.))
            .children(controls)
            .child(object_menu(
                "display-item-menu",
                div().flex().child(card),
                move |_, cx| {
                    tab.update(cx, |tab, cx| tab.display_item_menu(cx))
                        .unwrap_or_default()
                },
            ));
        let busy = self.session.read(cx).has_pending_edits();
        let footer = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(self.render_status(cx))
            .child(Self::render_editor_buttons(item, busy, cx));
        page_panel(
            Panel::new(title).icon(IconName::Pencil, gear_hue()),
            &self.editor_scroll,
            body,
            footer,
            cx,
        )
    }

    /// The card of the open item, whose modifier lines turn off and on by a click.
    fn editor_card(&self, item: &DisplayItemView, cx: &Context<Self>) -> ItemCardView {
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
        let computed = self.display_preview.card().cloned();
        let art = active_item_art(
            &self.session,
            ItemArtSource {
                raw: &item.raw,
                base_name: Some(&item.craft_state.base_name),
                base_id: computed.as_ref().and_then(|card| card.base_id.as_deref()),
                selected_variant: item.controls.selected_variant,
            },
            cx,
        );
        ItemCardView::new(item.raw.clone(), computed)
            .id("display-item-card")
            .manifest(self.manifest(cx))
            .item_art(art)
            .base(
                item.craft_state.base_name.clone(),
                item.craft_state.base_lines.clone(),
            )
            .diffs(self.display_preview.diffs())
            .skills(self.display_preview.skills())
            .on_toggle_line(toggle)
    }
}

/// Counts an opened item, so that the editor shows its top with new controls.
fn opened(
    tab: &WeakEntity<ItemsTab>,
    outcome: &EditOutcome,
    session: &mut SessionController,
    cx: &mut Context<SessionController>,
) {
    match outcome {
        EditOutcome::Applied => {
            let _ = tab.update(cx, |tab, cx| {
                tab.open_count += 1;
                tab.editor_scroll.set_offset(gpui::Point::default());
                cx.notify();
            });
        }
        EditOutcome::Failed(message) => session.set_error(message.clone(), cx),
        EditOutcome::Dropped => {}
    }
}
