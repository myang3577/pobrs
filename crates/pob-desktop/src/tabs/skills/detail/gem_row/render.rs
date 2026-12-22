//! Rendering of one gem table row (cells, socket match border, tooltips, and Vaal skill toggles).

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    anchored, deferred, div, point, prelude::*, px, rgba,
};
use pob_build::GemUpdate;
use pob_core::Game;
use pob_session::views::skill_views::GemView;
use pob_session::views::skill_views::display::{gem_count_tooltip, shows_gem_count};
use rubigo::{Button, Checkbox, Theme};

use super::super::previews::bounds_probe;
use super::{
    CORRUPT_COL_W, ENABLED_COL_W, GemRowControls, LockedQualityTooltip, NAME_COL_W, NUM_COL_W,
    REMOVE_COL_W,
};
use crate::widgets::colors;
use crate::widgets::context_menu::object_menu;
use crate::widgets::gem_tooltip::render_gem_quality_tooltip;
use rubigo::TextTooltip;

impl GemRowControls {
    fn render_vaal_rows(&self, gem: &GemView, cx: &Context<Self>) -> Option<Div> {
        if gem.vaal_skills.is_empty() {
            return None;
        }
        let (gi, idx) = (self.group_index, self.gem_index);
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .pl(px(REMOVE_COL_W + 4.))
            .py(px(2.));
        for (skill_idx, skill) in gem.vaal_skills.iter().enumerate() {
            let label = format!("Enable {}:", skill.name);
            row = row.child(
                Checkbox::new(
                    SharedString::from(format!("gem-vaal-{gi}-{idx}-{skill_idx}")),
                    label,
                    skill.enabled,
                )
                .label_before()
                .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                    let patch = if skill_idx == 0 {
                        GemUpdate {
                            enable_global1: Some(*checked),
                            ..GemUpdate::default()
                        }
                    } else {
                        GemUpdate {
                            enable_global2: Some(*checked),
                            ..GemUpdate::default()
                        }
                    };
                    this.session
                        .update(cx, |session, cx| session.update_gem(gi, idx, patch, cx));
                })),
            );
        }
        Some(row)
    }

    fn render_quality_cell(
        &mut self,
        game: Game,
        gem: Option<&GemView>,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let socket_border = (game == Game::Poe1 && self.matches_socket)
            .then(|| gem.and_then(|g| g.color.as_deref()))
            .flatten()
            .map(|c| colors::gem_color(Some(c), theme.colors.text));
        let hovered_quality = self.hovered_quality;
        let has_content = self
            .quality_tooltip
            .as_ref()
            .is_some_and(|t| !t.quality_lines.is_empty())
            || !self.quality_deltas.is_empty();
        let sync = self.quality_lock.sync(window, cx, || {
            (hovered_quality && has_content).then(|| LockedQualityTooltip {
                bounds: self.quality_bounds.get(),
                tooltip: self.quality_tooltip.clone(),
                deltas: self.quality_deltas.clone(),
            })
        });
        let tip: Option<AnyElement> = if sync.locked
            && let Some(locked) = self.quality_lock.locked()
        {
            render_gem_quality_tooltip(locked.tooltip.as_ref(), &locked.deltas, cx).map(|card| {
                deferred(
                    anchored()
                        .position(point(locked.bounds.left(), locked.bounds.bottom() + px(4.)))
                        .snap_to_window_with_margin(px(8.))
                        .child(div().occlude().child(card)),
                )
                .with_priority(rubigo::layers::TOOLTIP)
                .into_any_element()
            })
        } else if !self.quality_lock.blocked_by_other(window, cx) && self.hovered_quality {
            render_gem_quality_tooltip(self.quality_tooltip.as_ref(), &self.quality_deltas, cx).map(
                |card| {
                    let bounds = self.quality_bounds.get();
                    deferred(
                        anchored()
                            .position(point(bounds.left(), bounds.bottom() + px(4.)))
                            .snap_to_window_with_margin(px(8.))
                            .child(card),
                    )
                    .with_priority(rubigo::layers::TOOLTIP)
                    .into_any_element()
                },
            )
        } else {
            None
        };

        let cell = div().id(SharedString::from(format!(
            "gem-qual-{}-{}",
            self.group_index, self.gem_index
        )));
        self.quality_trigger
            .track(cell, cx)
            .relative()
            .w(px(NUM_COL_W))
            .flex_none()
            .when_some(socket_border, |el, col| el.border_1().border_color(col))
            .child(bounds_probe(Rc::clone(&self.quality_bounds)))
            .child(self.quality_field.clone())
            .when_some(tip, ParentElement::child)
            .into_any_element()
    }

    fn render_enabled_cell(
        &mut self,
        gem: Option<&GemView>,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (gi, idx) = (self.group_index, self.gem_index);
        let Some(gem) = gem else {
            self.enabled_hover.clear_cached();
            return div()
                .w(px(ENABLED_COL_W))
                .flex_none()
                .flex()
                .justify_center()
                .items_center()
                .child(
                    Checkbox::new(
                        SharedString::from(format!("gem-enabled-chk-{gi}-{idx}")),
                        "",
                        false,
                    )
                    .disabled(true),
                )
                .into_any_element();
        };
        let heading = if gem.enabled {
            "Disabling this gem will give you"
        } else {
            "Enabling this gem will give you"
        };
        let tip = self.enabled_hover.render_tooltip(heading, window, cx);

        let cell = div().id(SharedString::from(format!("gem-enabled-{gi}-{idx}")));
        self.enabled_trigger
            .track(cell, cx)
            .relative()
            .w(px(ENABLED_COL_W))
            .flex_none()
            .flex()
            .justify_center()
            .items_center()
            .child(self.enabled_hover.bounds_probe())
            .child(
                Checkbox::new(
                    SharedString::from(format!("gem-enabled-chk-{gi}-{idx}")),
                    "",
                    gem.enabled,
                )
                .disabled(gem.is_granted)
                .on_change(cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.toggle_gem(gi, idx, cx));
                })),
            )
            .when_some(tip, ParentElement::child)
            .into_any_element()
    }
    fn render_remove_button(&self, can_remove: bool, cx: &Context<Self>) -> Div {
        let (gi, idx) = (self.group_index, self.gem_index);
        div()
            .debug_selector(move || format!("skills-gem-remove-{idx}"))
            .w(px(REMOVE_COL_W))
            .flex_none()
            .flex()
            .justify_center()
            .child(
                Button::new(SharedString::from(format!("gem-remove-{gi}-{idx}")), "x")
                    .compact()
                    .tooltip("Remove this gem.")
                    .w(px(20.))
                    .h(px(20.))
                    .disabled(!can_remove)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.session
                            .update(cx, |session, cx| session.remove_gem(gi, idx, cx));
                    })),
            )
    }
}

impl Render for GemRowControls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let game = self.session.read(cx).active_game();
        let gem = self.gem.clone();
        let disabled_row = gem.as_ref().is_some_and(|g| !g.enabled);
        let can_remove = gem.as_ref().is_some_and(|g| !g.is_granted);
        let (gi, idx) = (self.group_index, self.gem_index);
        let show_count = gem.as_ref().is_some_and(shows_gem_count);
        let show_corrupt = game == Game::Poe2
            && gem
                .as_ref()
                .is_some_and(|g| g.corruption.is_some() && !g.is_support);
        let count_tip = gem_count_tooltip(game);
        let quality_cell = self.render_quality_cell(game, gem.as_ref(), window, cx);
        let enabled_cell = self.render_enabled_cell(gem.as_ref(), window, cx);

        let mut cells = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .flex_1()
            .when(disabled_row, |el| el.opacity(0.6))
            .child(
                div()
                    .w(px(NAME_COL_W))
                    .flex_none()
                    .child(self.select.clone()),
            )
            .child(
                div()
                    .debug_selector(move || format!("skills-gem-level-{idx}"))
                    .w(px(NUM_COL_W))
                    .flex_none()
                    .child(self.level_field.clone()),
            )
            .child(quality_cell)
            .child(enabled_cell)
            .child(
                div()
                    .id(SharedString::from(format!("gem-count-{gi}-{idx}")))
                    .w(px(NUM_COL_W))
                    .flex_none()
                    .when(show_count, |el| {
                        el.tooltip(move |_, cx| {
                            cx.new(|_| TextTooltip(SharedString::from(count_tip)))
                                .into()
                        })
                        .child(self.count_field.clone())
                    }),
            );

        if game == Game::Poe2 {
            cells = cells.child(
                div()
                    .w(px(CORRUPT_COL_W))
                    .flex_none()
                    .when(show_corrupt, |el| el.child(self.corruption_select.clone())),
            );
        }
        if let Some(err) = gem.as_ref().and_then(|g| g.err_msg.as_ref()) {
            cells = cells.child(
                div()
                    .text_size(theme.text.small)
                    .text_color(colors::danger())
                    .child(err.clone()),
            );
        }

        let main_row = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .py(px(1.))
            .when(self.highlighted, |el| el.bg(rgba(0x4c_ae_6a_40)))
            .child(self.render_remove_button(can_remove, cx))
            .child(cells);

        let vaal_row = gem.as_ref().and_then(|g| self.render_vaal_rows(g, cx));
        let row = cx.entity().downgrade();
        let main_row = object_menu(("gem-menu", idx), main_row, move |_, cx| {
            row.update(cx, |row, cx| row.gem_menu(cx))
                .unwrap_or_default()
        });
        div()
            .flex()
            .flex_col()
            .child(main_row)
            .when_some(vaal_row, ParentElement::child)
    }
}
