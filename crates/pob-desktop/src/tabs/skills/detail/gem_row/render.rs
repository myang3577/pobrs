//! Rendering of one gem row: its columns, and a second line for the settings that few gems have.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    div, prelude::*, px, rgba,
};
use pob_build::GemUpdate;
use pob_core::Game;
use pob_session::views::skill_views::GemView;
use rubigo::{Button, Checkbox, IconName, Theme};

use super::super::previews::{bounds_probe, tooltip_below};
use super::{ACTIONS_COL_W, GemRowControls, LockedQualityTooltip, NUM_COL_W, name_column};
use crate::tabs::skills::detail::gem_icon::ROW_ICON_PX;
use crate::widgets::colors;
use crate::widgets::context_menu::object_menu;
use crate::widgets::gem_tooltip::render_gem_quality_tooltip;

impl GemRowControls {
    /// The Vaal skills, the corruption of a `PoE` 2 gem, and the error of the gem.
    fn render_second_line(&self, gem: &GemView, game: Game, cx: &Context<Self>) -> Option<Div> {
        let corruption = game == Game::Poe2 && gem.corruption.is_some() && !gem.is_support;
        if gem.vaal_skills.is_empty() && !corruption && gem.err_msg.is_none() {
            return None;
        }
        let theme = Theme::get(cx);
        let (gi, idx) = (self.group_index, self.gem_index);
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .pl(px(ROW_ICON_PX + 6.))
            .pb(px(6.))
            .when(corruption, |row| {
                row.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(theme.text.small)
                        .text_color(theme.colors.text_muted)
                        .child("Corruption")
                        .child(div().w(px(136.)).child(self.corruption_select.clone())),
                )
            })
            .when_some(gem.err_msg.clone(), |row, error| {
                row.child(
                    div()
                        .text_size(theme.text.small)
                        .text_color(colors::danger())
                        .child(error),
                )
            });
        for (skill_idx, skill) in gem.vaal_skills.iter().enumerate() {
            let label = format!("Enable {}", skill.name);
            row = row.child(
                Checkbox::new(
                    SharedString::from(format!("gem-vaal-{gi}-{idx}-{skill_idx}")),
                    label,
                    skill.enabled,
                )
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
        let socket = (self.group_index, self.gem_index);
        let sync = self.quality_lock.sync(window, cx, || {
            (hovered_quality && has_content).then(|| LockedQualityTooltip {
                socket,
                name_spec: gem.map_or_default(|gem| gem.name_spec.clone()),
                bounds: self.quality_bounds.get(),
                tooltip: self.quality_tooltip.clone(),
                deltas: self.quality_deltas.clone(),
            })
        });
        let tip: Option<AnyElement> = if sync.locked
            && let Some(locked) = self.quality_lock.locked()
        {
            render_gem_quality_tooltip(locked.tooltip.as_ref(), &locked.deltas, cx)
                .map(|card| tooltip_below(locked.bounds, self.quality_lock.frame(card)))
        } else if !self.quality_lock.blocked_by_other(window, cx) && self.hovered_quality {
            render_gem_quality_tooltip(self.quality_tooltip.as_ref(), &self.quality_deltas, cx)
                .map(|card| tooltip_below(self.quality_bounds.get(), card))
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
            .when_some(socket_border, |el, col| {
                el.rounded(theme.border.radius).border_1().border_color(col)
            })
            .child(bounds_probe(Rc::clone(&self.quality_bounds)))
            .child(self.quality_field.clone())
            .when_some(tip, ParentElement::child)
            .into_any_element()
    }

    /// The toggle of the gem, with the change of the stats as its tooltip.
    fn render_enabled_toggle(
        &mut self,
        gem: &GemView,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (gi, idx) = (self.group_index, self.gem_index);
        let (heading, label, icon) = if gem.enabled {
            (
                "Disabling this gem will give you",
                "Disable gem",
                IconName::Eye,
            )
        } else {
            (
                "Enabling this gem will give you",
                "Enable gem",
                IconName::EyeOff,
            )
        };
        let tip = self.enabled_hover.render_tooltip(heading, window, cx);
        let cell = div()
            .id(SharedString::from(format!("gem-enabled-{gi}-{idx}")))
            .debug_selector(move || format!("skills-gem-enabled-{idx}"));
        self.enabled_trigger
            .track(cell, cx)
            .relative()
            .flex_none()
            .child(self.enabled_hover.bounds_probe())
            .child(
                Button::new(
                    SharedString::from(format!("gem-enabled-btn-{gi}-{idx}")),
                    label,
                )
                .icon_only(icon)
                .own_tooltip()
                .compact()
                .disabled(gem.is_granted)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.toggle_gem(gi, idx, cx));
                })),
            )
            .when_some(tip, ParentElement::child)
            .into_any_element()
    }

    fn render_remove_button(&self, gem: &GemView, cx: &Context<Self>) -> Div {
        let (gi, idx) = (self.group_index, self.gem_index);
        div()
            .debug_selector(move || format!("skills-gem-remove-{idx}"))
            .flex_none()
            .child(
                Button::new(
                    SharedString::from(format!("gem-remove-{gi}-{idx}")),
                    "Remove this gem.",
                )
                .icon_only(IconName::Trash2)
                .compact()
                .disabled(gem.is_granted)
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
        let idx = self.gem_index;
        let quality_cell = self.render_quality_cell(game, gem.as_ref(), window, cx);
        let toggle = gem
            .as_ref()
            .map(|gem| self.render_enabled_toggle(gem, window, cx));
        let remove = gem.as_ref().map(|gem| self.render_remove_button(gem, cx));

        let cells = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .when(gem.as_ref().is_some_and(|gem| !gem.enabled), |cells| {
                cells.opacity(0.6)
            })
            .child(name_column().child(self.select.clone()))
            .when(gem.is_some(), |cells| {
                cells
                    .child(
                        div()
                            .debug_selector(move || format!("skills-gem-level-{idx}"))
                            .w(px(NUM_COL_W))
                            .flex_none()
                            .child(self.level_field.clone()),
                    )
                    .child(quality_cell)
                    .child(self.render_gain_cell(gem.as_ref(), game, cx))
            });
        let main_row = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .py(px(4.))
            .when(self.highlighted, |el| el.bg(rgba(0x4c_ae_6a_40)))
            .child(cells)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .gap(px(4.))
                    .w(px(ACTIONS_COL_W))
                    .children(toggle)
                    .children(remove),
            );

        let second_line = gem
            .as_ref()
            .and_then(|gem| self.render_second_line(gem, game, cx));
        let row = cx.entity().downgrade();
        let main_row = object_menu(("gem-menu", idx), main_row, move |_, cx| {
            row.update(cx, |row, cx| row.gem_menu(cx))
                .unwrap_or_default()
        });
        div()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(theme.colors.hairline)
            .child(main_row)
            .children(second_line)
    }
}
