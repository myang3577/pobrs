//! Rows of the `View Skill Details` card, and the socket group tooltip of its Socket Group row.

use gpui::{AnyElement, Context, Div, Entity, IntoElement, Task, deferred, div, prelude::*, px};
use pob_build::{GroupGemStates, MinionSource, MonsterLibrary};
use pob_core::Game;
use pob_session::BuildView;
use pob_session::views::calcs_tab::{
    EFFECT_ROWS, MINION_PREFIX, label_matches_search, section_width_px, socket_group_row_label,
};
use rubigo::{Button, Checkbox, Select, Theme, layers};

use super::card::{
    LABEL_COLUMN_WIDTH, card_frame, card_header, card_title, header_button, row_label, table_cell,
    toggle_label,
};
use super::cells::{active_outline, breakdown_button, search_match_color};
use super::details::{mode_control, shows_stat_sets};
use super::inspection::Inspected;
use super::{CalcsTab, OpenMonsterLibrary};
use crate::sidebar::group_tooltip::{GroupTooltipLine, group_tooltip_lines, render_group_tooltip};
use crate::widgets::colors;
use rubigo::TextTooltip;

pub(crate) const SHOW_MINION_HELP: &str = "Show stats for the minion instead of the player.";
const DETAILS_WIDTH_COLUMNS: u32 = 3;

/// The socket group tooltip of the Socket Group row, loaded on hover.
#[derive(Default)]
pub(super) struct GroupTooltip {
    hovered: bool,
    loaded: Option<(usize, u64, Vec<GroupTooltipLine>)>,
    task: Option<Task<()>>,
}

impl CalcsTab {
    fn hover_group(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.group_tooltip.hovered = hovered;
        cx.notify();
        let (Some(group_index), true) = (self.group_index(cx), hovered) else {
            return;
        };
        let session = self.session.read(cx);
        let revision = session.build_revision();
        let Some(group) = session
            .build()
            .and_then(|build| build.skills.get(group_index))
            .cloned()
        else {
            return;
        };
        if self
            .group_tooltip
            .loaded
            .as_ref()
            .is_some_and(|(index, at, _)| *index == group_index && *at == revision)
        {
            return;
        }
        let fetch = session.query(
            move |session| session.skill_group_gem_states(group_index),
            cx,
        );
        self.group_tooltip.task = Some(cx.spawn(async move |tab, cx| {
            let states: Option<GroupGemStates> = fetch.await.ok();
            let _ = tab.update(cx, |tab, cx| {
                if let Some(states) = states {
                    let lines = group_tooltip_lines(&group, &states);
                    tab.group_tooltip.loaded = Some((group_index, revision, lines));
                    cx.notify();
                }
            });
        }));
    }

    fn group_tooltip_lines(
        &self,
        group_index: Option<usize>,
        cx: &Context<Self>,
    ) -> Option<&[GroupTooltipLine]> {
        let revision = self.session.read(cx).build_revision();
        let (index, at, lines) = self.group_tooltip.loaded.as_ref()?;
        let shown = self.group_tooltip.hovered
            && !self.details.group.read(cx).is_open()
            && group_index == Some(*index)
            && *at == revision
            && !lines.is_empty();
        shown.then_some(lines.as_slice())
    }

    fn label_cell(&self, label: &str, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let color = if label_matches_search(label, &self.search_query(cx), false) {
            search_match_color()
        } else {
            theme.colors.text_muted
        };
        row_label(label, color, LABEL_COLUMN_WIDTH)
    }

    fn detail_row(&self, label: &str, value: impl IntoElement, cx: &Context<Self>) -> Div {
        self.outlined_row(label, value, false, cx)
    }

    /// A row whose value cell has the green outline of an open breakdown when `active`.
    fn outlined_row(
        &self,
        label: &str,
        value: impl IntoElement,
        active: bool,
        cx: &Context<Self>,
    ) -> Div {
        detail_row(self.label_cell(label, cx), value, active)
    }

    fn select_row(
        &self,
        label: &str,
        select: &Entity<Select>,
        width: f32,
        cx: &Context<Self>,
    ) -> Div {
        self.detail_row(label, div().w(px(width)).child(select.clone()), cx)
    }

    fn render_group_row(
        &self,
        build: &BuildView,
        group_index: Option<usize>,
        cx: &Context<Self>,
    ) -> Div {
        let group = group_index.and_then(|index| build.skills.get(index));
        let label = socket_group_row_label(build.game, group, build.sets.weapon_set_count);
        let tooltip = self
            .group_tooltip_lines(group_index, cx)
            .map(|lines| render_group_tooltip(lines, cx));
        let wrap = div()
            .id("calcs-socket-group-wrap")
            .relative()
            .w(px(300.))
            .on_hover(cx.listener(|tab, hovered: &bool, _, cx| tab.hover_group(*hovered, cx)))
            .child(self.details.group.clone())
            .children(tooltip.map(|tooltip| {
                deferred(
                    div()
                        .absolute()
                        .top_full()
                        .left_0()
                        .mt(px(2.))
                        .child(tooltip),
                )
                .with_priority(layers::TOOLTIP)
            }));
        self.detail_row(&label, wrap, cx)
    }

    fn render_choice_rows(
        &self,
        build: &BuildView,
        inspected: &Inspected<'_>,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let mut rows = Vec::new();
        let Some(choices) = inspected.choices.filter(|_| self.group_index(cx).is_some()) else {
            return rows;
        };
        if shows_stat_sets(build.game, &choices.stat_sets) {
            rows.push(self.select_row("Stat Set", &self.details.stat_set, 300.0, cx));
        }
        if choices.parts.len() > 1 {
            rows.push(self.select_row("Skill Part", &self.details.part, 250.0, cx));
        }
        if choices.stages.is_some() {
            rows.push(self.detail_row("Skill Stages", count_box(&self.details.stages), cx));
        }
        if choices.mines.is_some() {
            rows.push(self.detail_row("Active Mines", count_box(&self.details.mines), cx));
        }
        rows
    }

    fn render_minion_rows(
        &self,
        build: &BuildView,
        inspected: &Inspected<'_>,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let mut rows = Vec::new();
        if inspected.has_minion {
            let tab = cx.entity().downgrade();
            let checkbox = div()
                .id("calcs-show-minion")
                .tooltip(|_, cx| cx.new(|_| TextTooltip(SHOW_MINION_HELP.into())).into())
                .child(
                    Checkbox::new("calcs-show-minion-check", "", self.options.show_minion)
                        .on_change(move |checked, _, cx| {
                            let checked = *checked;
                            let _ = tab.update(cx, |tab, cx| {
                                let options = pob_session::views::calcs_tab::CalcsOptions {
                                    show_minion: checked,
                                    ..tab.options
                                };
                                tab.set_options(options, cx);
                            });
                        }),
                );
            rows.push(self.detail_row("Show Minion Stats", checkbox, cx));
        }
        let minion = inspected
            .choices
            .filter(|_| self.group_index(cx).is_some())
            .and_then(|choices| choices.minion.as_ref());
        let Some(minion) = minion else {
            return rows;
        };
        rows.push(self.select_row("Minion", &self.details.minion, 160.0, cx));
        if let Some(row) = self.render_library_row(build.game, minion.source, cx) {
            rows.push(row);
        }
        if !minion.skills.is_empty() {
            rows.push(self.select_row("Minion Skill", &self.details.minion_skill, 200.0, cx));
        }
        if shows_stat_sets(build.game, &minion.stat_sets) {
            rows.push(self.select_row(
                "Minion Skill Stat Set",
                &self.details.minion_stat_set,
                200.0,
                cx,
            ));
        }
        rows
    }

    fn render_library_row(
        &self,
        game: Game,
        source: MinionSource,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let (library, label, button) = match source {
            MinionSource::Specters if game == Game::Poe1 || !self.options.show_minion => (
                MonsterLibrary::Specters,
                "Spectre Library",
                "Manage Spectres...",
            ),
            MinionSource::Beasts if game == Game::Poe2 && !self.options.show_minion => {
                (MonsterLibrary::Beasts, "Beast Library", "Manage Beasts...")
            }
            _ => return None,
        };
        let button = div()
            .debug_selector(|| "calcs-manage-monsters".to_owned())
            .child(
                Button::new("calcs-manage-monsters", button)
                    .compact()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(OpenMonsterLibrary(library));
                    })),
            );
        Some(self.detail_row(label, button, cx))
    }

    fn render_effect_rows(&self, inspected: &Inspected<'_>, cx: &Context<Self>) -> Vec<Div> {
        let theme = Theme::get(cx);
        let prefix = if self.options.show_minion && inspected.has_minion {
            MINION_PREFIX
        } else {
            ""
        };
        EFFECT_ROWS
            .iter()
            .filter(|row| row.modes.contains(&self.options.mode))
            .map(|row| {
                let text = inspected
                    .strings
                    .and_then(|strings| strings.get(&format!("{prefix}{}", row.output)))
                    .cloned()
                    .unwrap_or_default();
                let cell = row
                    .breakdown
                    .filter(|_| !text.is_empty())
                    .map(|breakdown| format!("{prefix}{breakdown}"));
                let value: AnyElement = match &cell {
                    Some(cell) => breakdown_button(
                        format!("calcs-effect-{}", row.output).into(),
                        cell,
                        text.clone(),
                        text,
                        &self.focus,
                        cx,
                        |tab| &mut tab.focus,
                    ),
                    None => div().child(text).into_any_element(),
                };
                let active = cell
                    .as_deref()
                    .is_some_and(|cell| self.focus.is_active(cell));
                self.outlined_row(row.label, value, active, cx)
                    .text_color(theme.colors.text)
            })
            .collect()
    }

    /// Renders the card for `build`, which the tab calculated with `inspected`.
    pub(super) fn render_details(
        &self,
        build: &BuildView,
        inspected: &Inspected<'_>,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let collapsed = self.details_collapsed(cx);
        let group_index = self.group_index(cx);
        let title_color = theme.colors.accent;
        let toggle = header_button(
            "calcs-skill-details-toggle",
            if collapsed { "+" } else { "-" },
            toggle_label(collapsed, "View Skill Details"),
            theme,
        )
        .on_click(cx.listener(move |tab, _, _, cx| tab.collapse_details(!collapsed, cx)))
        .into_any_element();
        let card =
            card_frame(px(section_width_px(DETAILS_WIDTH_COLUMNS)), theme).child(card_header(
                div().child(card_title("View Skill Details", title_color)),
                vec![toggle],
            ));
        if collapsed {
            return card;
        }
        let mut rows = vec![self.render_group_row(build, group_index, cx)];
        if group_index.is_some_and(|index| index < build.skills.len()) {
            rows.push(self.select_row("Active Skill", &self.details.active_skill, 300.0, cx));
        }
        rows.extend(self.render_choice_rows(build, inspected, cx));
        rows.extend(self.render_minion_rows(build, inspected, cx));
        rows.push(self.detail_row("Calculation Mode", mode_control(&self.details.mode), cx));
        rows.extend(self.render_effect_rows(inspected, cx));
        card.child(
            div()
                .flex()
                .flex_col()
                .text_color(theme.colors.text)
                .children(rows),
        )
    }
}

/// The box of a count field of a skill details table.
pub(crate) fn count_box(field: &Entity<rubigo::NumberField>) -> Div {
    div().w(px(84.)).child(field.clone())
}

/// A row of a skill details table: the `label` cell and the cell of `value`, which has the green
/// outline of an open breakdown when `active`.
pub(crate) fn detail_row(label: Div, value: impl IntoElement, active: bool) -> Div {
    div().flex().child(label.items_center()).child(
        table_cell(0.0)
            .flex_1()
            .w_auto()
            .min_w_0()
            .flex()
            .items_center()
            .border_l_1()
            .border_color(colors::border())
            .child(div().flex_1().min_w_0().child(value))
            .children(active_outline(active)),
    )
}
