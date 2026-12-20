//! Timeless Jewel Seed Finder modal (`PoE` 1 only).

mod actions;
mod columns;
mod controls;
mod panes;
mod queries;
mod results;
pub(crate) mod saved;
pub(crate) mod search_list;
pub(crate) mod state;
mod trade;

use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement, Styled, Window, div, prelude::*, px,
};
use rubigo::{Button, Modal, Theme};

pub(crate) use self::state::TimelessFinderEntity;
use crate::session::SessionController;
use crate::tabs::tree::TreeTab;
use crate::widgets::colors;

/// Manages the open/closed lifecycle of the Timeless Jewel Finder modal scoped to a build
/// generation.
#[derive(Default)]
pub(crate) struct TimelessFinderHost {
    entity: Option<Entity<TimelessFinderEntity>>,
}

impl TimelessFinderHost {
    #[must_use]
    pub(crate) const fn is_open(&self) -> bool {
        self.entity.is_some()
    }

    #[cfg(test)]
    pub(crate) const fn entity(&self) -> Option<&Entity<TimelessFinderEntity>> {
        self.entity.as_ref()
    }

    /// Opens the Timeless Jewel Finder modal for the current build.
    pub(crate) fn open(
        &mut self,
        session: Entity<SessionController>,
        tree: Entity<TreeTab>,
        window: &mut Window,
        cx: &mut gpui::App,
    ) {
        self.entity = Some(cx.new(|cx| TimelessFinderEntity::new(session, tree, window, cx)));
    }

    /// Closes the modal.
    pub(crate) fn close(&mut self) -> bool {
        self.entity.take().is_some()
    }

    /// Closes the modal if the build generation changed (loading/switching builds), while keeping
    /// it open when the same build is edited (such as applying a timeless seed).
    pub(crate) fn sync_generation(&mut self, generation: u64, cx: &gpui::App) {
        if let Some(entity) = &self.entity
            && entity.read(cx).build_generation != generation
        {
            self.entity = None;
        }
    }

    /// Renders the modal when open.
    pub(crate) fn render<V: 'static>(
        &self,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> Option<AnyElement> {
        let entity = self.entity.as_ref()?.clone();
        let owner_close = cx.entity().downgrade();
        let owner_cancel = cx.entity().downgrade();
        let theme = Theme::get(cx);
        let state = entity.read(cx);
        let alert = state
            .catalog_error
            .clone()
            .or_else(|| state.op_error.clone());
        let catalog_pending = state.catalog_pending;
        let missing_lut = state
            .current_conqueror()
            .filter(|c| !c.lut_available)
            .and_then(|_| state.current_jewel().map(|j| j.name.clone()));
        let can_search = state.search_request().is_some() && state.op_pending.is_none();
        let search_entity = entity.clone();
        let reset_entity = entity.clone();

        Some(
            Modal::new("timeless-finder-modal", "Find a Timeless Jewel")
                .close_button(false)
                .w(px(1060.))
                .on_close(move |_, cx| {
                    let _ = owner_close.update(cx, |view, cx| {
                        access(view).close();
                        cx.notify();
                    });
                })
                .when_some(alert, |modal, msg| {
                    modal.child(
                        div()
                            .px(px(8.))
                            .py(px(5.))
                            .border_1()
                            .border_color(colors::danger())
                            .text_color(colors::danger())
                            .text_size(theme.text.compact)
                            .child(msg),
                    )
                })
                .when(catalog_pending, |modal| {
                    modal.child(
                        div()
                            .text_size(theme.text.compact)
                            .text_color(theme.colors.text_muted)
                            .child("Loading jewel catalog…"),
                    )
                })
                .when_some(missing_lut, |modal, name| {
                    modal.child(
                        div()
                            .text_size(theme.text.compact)
                            .text_color(theme.colors.text_muted)
                            .child(format!("Lookup table missing for {name}.")),
                    )
                })
                .child(entity)
                .footer(
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .gap(px(10.))
                        .child(
                            Button::new("tf-search-btn", "Search")
                                .disabled(!can_search)
                                .on_click(move |_, _, cx| {
                                    search_entity.update(cx, TimelessFinderEntity::run_search);
                                }),
                        )
                        .child(
                            Button::new("tf-reset-btn", "Reset").on_click(move |_, _, cx| {
                                reset_entity.update(cx, TimelessFinderEntity::reset_all);
                            }),
                        )
                        .child(
                            Button::new("tf-cancel-btn", "Cancel").on_click(move |_, _, cx| {
                                let _ = owner_cancel.update(cx, |view, cx| {
                                    access(view).close();
                                    cx.notify();
                                });
                            }),
                        ),
                )
                .into_any_element(),
        )
    }
}

impl Render for TimelessFinderEntity {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let disabled = self.op_pending.is_some();
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .w_full()
            .min_w_0()
            .child(columns::render_columns(self, disabled, cx))
            .child(panes::render_panes(self, disabled, cx))
            .child(self.render_trade(cx))
    }
}
