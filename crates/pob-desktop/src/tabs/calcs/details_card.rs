//! The skill that the Calcs tab calculates: the search, the socket group with its tooltip, the
//! skill choices, the minion choices, and the calculation mode.

use gpui::{Context, Div, Entity, IntoElement, Stateful, Task, deferred, div, prelude::*, px};
use pob_build::{GroupGemStates, MinionSource, MonsterLibrary};
use pob_core::Game;
use pob_session::BuildView;
use pob_session::views::calcs_tab::{CalcsOptions, label_matches_search, socket_group_row_label};
use rubigo::{Button, Checkbox, FocusableRow, Icon, IconName, Select, TextTooltip, Theme, layers};

use super::card::{card_frame, table_cell};
use super::cells::{active_outline, search_match_color};
use super::details::{mode_control, shows_stat_sets};
use super::inspection::Inspected;
use super::{CalcsTab, OpenMonsterLibrary};
use crate::sidebar::group_tooltip::{GroupTooltipLine, group_tooltip_lines, render_group_tooltip};
use crate::widgets::colors;

const SEARCH_WIDTH: f32 = 150.0;
const GROUP_WIDTH: f32 = 170.0;
const SKILL_WIDTH: f32 = 150.0;
const MINION_WIDTH: f32 = 150.0;
/// Most width of a list that grows with the page.
const MAX_LIST_WIDTH: f32 = 340.0;
/// Height of a control, for a field that has no label above it.
const CONTROL_HEIGHT: f32 = 28.0;

pub(crate) const SHOW_MINION_HELP: &str = "Show stats for the minion instead of the player.";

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

    /// A control below its label, which has the color of a match when the search finds it.
    fn field(&self, label: &str, control: impl IntoElement, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let color = if label_matches_search(label, &self.search_query(cx)) {
            search_match_color()
        } else {
            theme.colors.text_muted
        };
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(theme.text.small)
                    .text_color(color)
                    .child(label.to_owned()),
            )
            .child(control)
    }

    /// The field of a list that grows from `width`.
    fn list_field(
        &self,
        label: &str,
        select: &Entity<Select>,
        width: f32,
        cx: &Context<Self>,
    ) -> Div {
        grow(self.field(label, select.clone(), cx), width)
    }

    fn render_search(&self, cx: &Context<Self>) -> Stateful<Div> {
        let theme = Theme::get(cx);
        let show_clear = self.search_hovered && !self.search.read(cx).text().is_empty();
        div()
            .id("calcs-search")
            .debug_selector(|| "calcs-search".to_owned())
            .relative()
            .on_hover(cx.listener(|tab, hovered: &bool, _, cx| {
                tab.search_hovered = *hovered;
                cx.notify();
            }))
            .child(self.search.clone())
            .when(show_clear, |search| {
                search.child(
                    div()
                        .id("calcs-search-clear")
                        .debug_selector(|| "calcs-search-clear".to_owned())
                        .role(gpui::Role::Button)
                        .aria_label("Clear search")
                        .absolute()
                        .right(px(4.))
                        .top(px(4.))
                        .size(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme.border.radius)
                        .bg(theme.colors.surface)
                        .focusable_row(theme)
                        .cursor_pointer()
                        .on_click(cx.listener(|tab, _, window, cx| tab.clear_search(window, cx)))
                        .child(
                            Icon::new(IconName::X)
                                .size(px(14.))
                                .color(theme.colors.text_muted),
                        ),
                )
            })
    }

    fn render_group(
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
        let control = div()
            .id("calcs-socket-group-wrap")
            .relative()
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
        grow(self.field(&label, control, cx), GROUP_WIDTH)
    }

    fn render_choices(
        &self,
        build: &BuildView,
        inspected: &Inspected<'_>,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let mut fields = Vec::new();
        let Some(choices) = inspected.choices.filter(|_| self.group_index(cx).is_some()) else {
            return fields;
        };
        if shows_stat_sets(build.game, &choices.stat_sets) {
            fields.push(self.list_field("Stat set", &self.details.stat_set, SKILL_WIDTH, cx));
        }
        if choices.parts.len() > 1 {
            fields.push(self.list_field("Skill part", &self.details.part, SKILL_WIDTH, cx));
        }
        if choices.stages.is_some() {
            fields.push(self.field("Skill stages", count_box(&self.details.stages), cx));
        }
        if choices.mines.is_some() {
            fields.push(self.field("Active mines", count_box(&self.details.mines), cx));
        }
        fields
    }

    fn render_minion_toggle(&self, cx: &Context<Self>) -> Div {
        let tab = cx.entity().downgrade();
        let checkbox = Checkbox::new(
            "calcs-show-minion-check",
            "Show minion stats",
            self.options.show_minion,
        )
        .on_change(move |checked, _, cx| {
            let checked = *checked;
            let _ = tab.update(cx, |tab, cx| {
                let options = CalcsOptions {
                    show_minion: checked,
                    ..tab.options
                };
                tab.set_options(options, cx);
            });
        });
        div().flex().items_center().h(px(CONTROL_HEIGHT)).child(
            div()
                .id("calcs-show-minion")
                .tooltip(|_, cx| cx.new(|_| TextTooltip(SHOW_MINION_HELP.into())).into())
                .child(checkbox),
        )
    }

    fn render_minion(
        &self,
        build: &BuildView,
        inspected: &Inspected<'_>,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let mut fields = Vec::new();
        if inspected.has_minion {
            fields.push(self.render_minion_toggle(cx));
        }
        let minion = inspected
            .choices
            .filter(|_| self.group_index(cx).is_some())
            .and_then(|choices| choices.minion.as_ref());
        let Some(minion) = minion else {
            return fields;
        };
        let details = &self.details;
        fields.push(self.list_field("Minion", &details.minion, MINION_WIDTH, cx));
        fields.extend(self.render_library_button(build.game, minion.source, cx));
        if !minion.skills.is_empty() {
            let skill = &details.minion_skill;
            fields.push(self.list_field("Minion skill", skill, MINION_WIDTH, cx));
        }
        if shows_stat_sets(build.game, &minion.stat_sets) {
            let set = &details.minion_stat_set;
            fields.push(self.list_field("Minion skill stat set", set, MINION_WIDTH, cx));
        }
        fields
    }

    fn render_library_button(
        &self,
        game: Game,
        source: MinionSource,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let (library, label) = match source {
            MinionSource::Specters if game == Game::Poe1 || !self.options.show_minion => {
                (MonsterLibrary::Specters, "Manage Spectres...")
            }
            MinionSource::Beasts if game == Game::Poe2 && !self.options.show_minion => {
                (MonsterLibrary::Beasts, "Manage Beasts...")
            }
            _ => return None,
        };
        let button = Button::new("calcs-manage-monsters", label)
            .compact()
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenMonsterLibrary(library))));
        Some(
            div()
                .debug_selector(|| "calcs-manage-monsters".to_owned())
                .child(button),
        )
    }

    /// Renders the controls for `build`, which the tab calculated with `inspected`.
    pub(super) fn render_skill(
        &self,
        build: &BuildView,
        inspected: &Inspected<'_>,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let group_index = self.group_index(cx);
        let has_group = group_index.is_some_and(|index| index < build.skills.len());
        let search = self
            .field("Find a stat", self.render_search(cx), cx)
            .w(px(SEARCH_WIDTH));
        let mut fields = vec![search, self.render_group(build, group_index, cx)];
        if has_group {
            let skill = &self.details.active_skill;
            fields.push(self.list_field("Active skill", skill, SKILL_WIDTH, cx));
        }
        fields.extend(self.render_choices(build, inspected, cx));
        fields.extend(self.render_minion(build, inspected, cx));
        fields.push(self.field("Calculation mode", mode_control(&self.details.mode), cx));
        card_frame(theme)
            .flex_row()
            .flex_wrap()
            .items_end()
            .gap_x(px(12.))
            .gap_y(px(8.))
            .px(theme.space.lg)
            .py(px(10.))
            .children(fields)
    }
}

/// A field that grows from `width` with the page.
fn grow(field: Div, width: f32) -> Div {
    field
        .flex_basis(px(width))
        .flex_grow(1.)
        .min_w_0()
        .max_w(px(MAX_LIST_WIDTH))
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
