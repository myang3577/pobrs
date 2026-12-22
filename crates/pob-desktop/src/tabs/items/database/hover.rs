//! Hover preview card and Alt-lock for [`DatabaseBrowser`].

use gpui::{AnyElement, App, Context, Window};
use pob_session::views::items::database::DatabaseKind;

use super::picker::Picker;
use super::{DatabaseBrowser, DatabaseEvent, LockedDbCard};
use crate::assets::item_art::item_art_asset_path;
use crate::widgets::item_card::{ItemCardView, PreviewTarget, floating_card};
use crate::widgets::keywords::LockStep;

impl DatabaseBrowser {
    pub(super) fn sync_hover_lock(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        match self.lock.step(window, cx) {
            LockStep::Capture => {
                let captured = self.hovered.and_then(|(kind, _)| {
                    let picker = self.pickers.get(&kind)?;
                    Some(LockedDbCard {
                        anchor: picker.list_bounds.get(),
                        card: self.build_card(picker, cx)?,
                    })
                });
                self.lock.capture(captured, cx)
            }
            LockStep::Locked => true,
            LockStep::Unlocked => {
                self.apply_live_hover(cx);
                false
            }
            LockStep::Idle => false,
        }
    }

    fn apply_live_hover(&mut self, cx: &mut Context<Self>) {
        let target = self.hovered.and_then(|(kind, index)| {
            self.item_at(kind, index).map(|item| {
                PreviewTarget::text(&item.raw).with_base(&item.base_name, &item.base_lines)
            })
        });
        let raw = target.as_ref().map(|target| target.raw.clone());
        cx.emit(DatabaseEvent::Hover(raw));
        let session = self.session.clone();
        self.preview.set(
            target.as_ref(),
            &session,
            |this: &mut Self| &mut this.preview,
            cx,
        );
    }

    pub(super) fn hover_row(
        &mut self,
        kind: DatabaseKind,
        index: usize,
        hovered: bool,
        window: Option<&Window>,
        cx: &mut Context<Self>,
    ) {
        let locked = match window {
            Some(window) => self.sync_hover_lock(window, cx),
            None => self.lock.is_locked(),
        };
        if hovered {
            self.hovered = Some((kind, index));
        } else if self.hovered == Some((kind, index)) {
            self.hovered = None;
        } else {
            return;
        }
        if !locked {
            self.apply_live_hover(cx);
        }
        cx.notify();
    }

    pub(super) fn build_card(&self, picker: &Picker, cx: &App) -> Option<ItemCardView> {
        let target = self.preview.target()?;
        let computed = self.preview.card().cloned();
        let build_session = self.session.read(cx).build_session();
        let manifest = build_session
            .assets()
            .game_asset_manifest(self.game)
            .ok()
            .flatten();
        let art = item_art_asset_path(
            build_session,
            self.game,
            target.art_source(computed.as_ref()),
        );
        let mut card = ItemCardView::new(target.raw.clone(), computed)
            .id("db-hover-card")
            .manifest(manifest)
            .item_art(art)
            .ranges(picker.kind == DatabaseKind::Unique)
            .database(true)
            .diffs(self.preview.diffs())
            .skills(self.preview.skills());
        if let Some((base_name, base_lines)) = &target.base {
            card = card.base(base_name.clone(), base_lines.clone());
        }
        Some(card)
    }

    pub(super) fn render_card(
        &self,
        picker: &Picker,
        window: &Window,
        cx: &App,
    ) -> Option<AnyElement> {
        let card = self.build_card(picker, cx)?;
        Some(floating_card(picker.list_bounds.get(), card, window))
    }
}
