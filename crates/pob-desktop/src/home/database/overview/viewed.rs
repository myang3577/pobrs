//! The entries that the user viewed last. The settings keep them for the next launch.

use std::sync::Arc;
use std::time::Duration;

use gpui::{AnyElement, App, Context, IntoElement, Window, div, prelude::*, px};
use pob_session::database::EntryId;
use rubigo::{IconName, Panel, Theme};

use super::{BUTTON_GAP_PX, columns};
use crate::home::database::DatabasePage;
use crate::home::database::catalog::Row;

/// How long an entry shows before the user viewed it. The keys of the list go past many entries.
pub(in crate::home::database) const VIEW_TIME: Duration = Duration::from_secs(1);
/// The least width of an entry.
const ENTRY_MIN_PX: f32 = 230.;

impl DatabasePage {
    /// Stops the time of a view when another page hides this one.
    pub(crate) fn leave(&mut self) {
        self.viewing = None;
    }

    /// Stops the time of a view when its entry no longer shows.
    pub(in crate::home::database) fn check_viewing(&mut self) {
        let selected = self.selected_id();
        self.viewing
            .take_if(|(id, _)| selected.as_ref() != Some(&*id));
    }

    /// Counts the selected entry as viewed after [`VIEW_TIME`], unless another one shows then.
    pub(in crate::home::database) fn view_selected(&mut self, cx: &Context<Self>) {
        self.viewing = self.selected_id().map(|id| {
            let viewed = id.clone();
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(VIEW_TIME).await;
                let _ = this.update(cx, |this, cx| {
                    this.viewing = None;
                    this.record_view(viewed, cx);
                });
            });
            (id, task)
        });
    }

    /// Puts the entry `id` of the active game first in the viewed entries.
    pub(in crate::home::database) fn record_view(&self, id: EntryId, cx: &Context<Self>) {
        let game = self.shown.game;
        let session = self.session.read(cx);
        let written = session.query(
            move |session| session.remember_database_viewed(game, id),
            cx,
        );
        cx.spawn(async move |this, cx| {
            // The app works without the list, so an error of the settings file does not show.
            let _ = written.await;
            let _ = this.update(cx, |this, cx| {
                this.load_viewed(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::home::database) fn load_viewed(&mut self, cx: &App) {
        let session = self.session.read(cx).build_session();
        self.viewed = session.database_viewed(self.shown.game);
    }

    /// The entries that the user viewed last, in one row.
    pub(in crate::home::database) fn render_viewed(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let rows: Vec<(EntryId, Arc<Row>)> = self
            .viewed
            .iter()
            .filter_map(|id| Some((id.clone(), self.row(id)?)))
            .collect();
        if rows.is_empty() {
            return None;
        }
        let padding = 2. * f32::from(Theme::get(cx).space.lg);
        let count = columns(self.content_width() - padding, ENTRY_MIN_PX, BUTTON_GAP_PX);
        let entries: Vec<_> = rows
            .into_iter()
            .take(count.into())
            .enumerate()
            .map(|(index, (id, row))| {
                let background = Theme::get(cx).colors.background;
                Self::render_entry_button(format!("database-viewed-{index}"), id, &row, window, cx)
                    .bg(background)
            })
            .collect();
        let accent = Theme::get(cx).colors.accent;
        Some(
            Panel::new("Viewed last")
                .icon(IconName::History, accent)
                .child(
                    div()
                        .grid()
                        .grid_cols(count)
                        .gap(px(BUTTON_GAP_PX))
                        .children(entries),
                )
                .into_any_element(),
        )
    }
}
