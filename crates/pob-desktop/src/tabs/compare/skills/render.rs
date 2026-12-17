//! Drawing of the Skills view: the names of both builds, then each pair of groups in two columns.

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div, prelude::*, px, relative, rgba,
};
use pob_core::Game;
use pob_workbench::BuildView;
use pob_workbench::views::compare::primary_label;
use pob_workbench::views::compare::skills::{
    GemEntry, GemStatus, GroupPair, group_heading, group_pairs, level_text, support_highlight,
};
use rubigo::Theme;

use super::{CompareSkills, HoveredGem};
use crate::widgets::colors;
use crate::widgets::slot_icon::{equipped_item_hint, render_slot_icon};

/// Gap between the two columns (1rem).
const COLUMN_GAP: f32 = 16.;
/// Padding above and below a pair (0.3rem).
const PAIR_PADDING: f32 = 4.8;
/// Size of the slot icon box of a `PoE` 1 heading.
const ICON_SIZE: f32 = 16.;
/// Text size and margin of the names of the builds (`h3`).
const HEAD_SIZE: f32 = 16.38;
/// Margin of a group heading (`h4`).
const HEADING_MARGIN: f32 = 18.62;
/// Background of a highlighted gem.
const HIGHLIGHT: u32 = 0x54_ff_54_40;

/// One build of a pair: its group, its gems, and the highlighted entries.
struct Column<'a> {
    build: &'a BuildView,
    primary: bool,
    pair: usize,
    group_index: Option<usize>,
    gems: &'a [GemEntry],
    highlighted: Vec<usize>,
}

/// Two columns of the same width.
fn columns() -> Div {
    div().flex().gap(px(COLUMN_GAP))
}

fn column_cell(child: impl IntoElement) -> Div {
    div().flex_1().flex_basis(px(0.)).min_w_0().child(child)
}

impl CompareSkills {
    fn render_gem(
        &self,
        column: &Column<'_>,
        group_index: usize,
        (index, entry): (usize, &GemEntry),
        cx: &Context<Self>,
    ) -> AnyElement {
        let side = if column.primary {
            "primary"
        } else {
            "compared"
        };
        let selector = format!(
            "compare-skills-{side}-{}-{}-{}",
            column.pair,
            status_slug(entry.status),
            entry.name
        );
        if entry.status == GemStatus::Missing {
            return div()
                .debug_selector(move || selector)
                .text_color(colors::compare_removed())
                .child(format!("- {}", entry.name))
                .into_any_element();
        }
        let group = column.build.skills.get(group_index);
        let gem = entry
            .gem
            .and_then(|gem| group.and_then(|group| group.gems.get(gem)));
        let highlighted = column.highlighted.contains(&index);
        let hovered = HoveredGem {
            primary: column.primary,
            group_index,
            pair: column.pair,
            entry: index,
        };
        let highlight_selector = format!("compare-skills-highlight-{side}-{}-{index}", column.pair);
        let name_selector = format!("compare-skills-name-{side}-{}-{index}", column.pair);
        div()
            .debug_selector(move || selector)
            .flex()
            .when(gem.is_some_and(|gem| !gem.enabled), |row| row.opacity(0.5))
            .when(highlighted, |row| {
                row.relative().child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(rgba(HIGHLIGHT))
                        .debug_selector(move || highlight_selector),
                )
            })
            .when(entry.status == GemStatus::Additional, |row| {
                row.child(div().text_color(colors::compare_added()).child("+ "))
            })
            .child({
                let name = div()
                    .id(SharedString::from(format!(
                        "compare-skills-gem-{side}-{}-{index}",
                        column.pair
                    )))
                    .debug_selector(move || name_selector)
                    .on_hover(cx.listener(move |view, over: &bool, _, cx| {
                        view.set_hovered(hovered, *over, cx);
                    }))
                    .child(entry.name.clone());
                self.focus.track(&hovered, name, cx).0
            })
            .children(gem.map(|gem| level_text(gem, column.build.game)))
            .into_any_element()
    }

    fn render_heading(&self, build: &BuildView, group_index: usize) -> Div {
        let Some(group) = build.skills.get(group_index) else {
            return div();
        };
        let icon = (build.game == Game::Poe1).then(|| {
            let slot = group.slot.as_deref().filter(|slot| !slot.is_empty());
            div()
                .flex_none()
                .size(px(ICON_SIZE))
                .children(slot.and_then(|slot| {
                    render_slot_icon(
                        self.manifest.as_deref(),
                        slot,
                        equipped_item_hint(build, slot),
                        ICON_SIZE,
                    )
                }))
        });
        div()
            .my(px(HEADING_MARGIN))
            .flex()
            .items_center()
            .gap(px(2.))
            .font_weight(FontWeight::BOLD)
            .children(icon)
            .child(group_heading(group))
    }

    fn render_column(&self, column: &Column<'_>, cx: &Context<Self>) -> Div {
        let Some(group_index) = column
            .group_index
            .filter(|index| *index < column.build.skills.len())
        else {
            return div();
        };
        div()
            .child(self.render_heading(column.build, group_index))
            .child(
                div().flex().flex_col().children(
                    column
                        .gems
                        .iter()
                        .enumerate()
                        .map(|entry| self.render_gem(column, group_index, entry, cx)),
                ),
            )
    }

    /// The entries of the pair `index` to highlight on its `primary` side.
    fn highlighted(
        &self,
        builds: (&BuildView, &BuildView),
        (index, pair): (usize, &GroupPair),
        primary: bool,
        cx: &gpui::App,
    ) -> Vec<usize> {
        let Some((hovered, states)) = self.hovered_states(cx) else {
            return Vec::new();
        };
        if hovered.pair != index || hovered.primary != primary {
            return Vec::new();
        }
        let (build, entries) = if primary {
            (builds.0, &pair.primary_gems)
        } else {
            (builds.1, &pair.compared_gems)
        };
        build
            .skills
            .get(hovered.group_index)
            .map_or_default(|group| support_highlight(entries, &group.gems, states, hovered.entry))
    }

    fn render_pair(
        &self,
        builds: (&BuildView, &BuildView),
        (index, pair): (usize, &GroupPair),
        cx: &Context<Self>,
    ) -> Div {
        let column = |primary: bool| Column {
            build: if primary { builds.0 } else { builds.1 },
            primary,
            pair: index,
            group_index: if primary {
                pair.primary_index
            } else {
                pair.compared_index
            },
            gems: if primary {
                &pair.primary_gems
            } else {
                &pair.compared_gems
            },
            highlighted: self.highlighted(builds, (index, pair), primary, cx),
        };
        columns()
            .py(px(PAIR_PADDING))
            .border_t_1()
            .border_color(colors::border())
            .child(column_cell(self.render_column(&column(true), cx)))
            .child(column_cell(self.render_column(&column(false), cx)))
    }
}

impl CompareSkills {
    /// The gems that have a name to hover or focus.
    fn gem_keys(&self, cx: &gpui::App) -> Vec<HoveredGem> {
        let model = self.model.read(cx);
        let primary = model.store().read(cx).build();
        let (Some(primary), Some(compared)) = (primary, model.compared()) else {
            return Vec::new();
        };
        gem_keys(&group_pairs(&primary.skills, &compared.skills))
    }
}

/// The gems of `pairs` that have a name to hover or focus.
fn gem_keys(pairs: &[GroupPair]) -> Vec<HoveredGem> {
    let mut keys = Vec::new();
    for (pair, groups) in pairs.iter().enumerate() {
        let sides = [
            (true, groups.primary_index, &groups.primary_gems),
            (false, groups.compared_index, &groups.compared_gems),
        ];
        for (primary, group_index, gems) in sides {
            let Some(group_index) = group_index else {
                continue;
            };
            keys.extend(
                gems.iter()
                    .enumerate()
                    .filter(|(_, entry)| entry.status != GemStatus::Missing)
                    .map(|(entry, _)| HoveredGem {
                        primary,
                        group_index,
                        pair,
                        entry,
                    }),
            );
        }
    }
    keys
}

const fn status_slug(status: GemStatus) -> &'static str {
    match status {
        GemStatus::Common => "common",
        GemStatus::Additional => "additional",
        GemStatus::Missing => "missing",
    }
}

fn head(text: String) -> Div {
    div()
        .my(px(HEAD_SIZE))
        .text_size(px(HEAD_SIZE))
        .font_weight(FontWeight::BOLD)
        .child(text)
}

impl Render for CompareSkills {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let keys = self.gem_keys(cx);
        self.focus
            .sync(keys, window, cx, |view, gem, focused, _, cx| {
                view.set_hovered(*gem, focused, cx);
            });
        let theme = Theme::get(cx);
        let model = self.model.read(cx);
        let primary = model.store().read(cx).build();
        let (Some(primary), Some(compared)) = (primary, model.compared()) else {
            return div().id("compare-skills");
        };
        let compared_label = model.active_label().unwrap_or_default().to_owned();
        let pairs = group_pairs(&primary.skills, &compared.skills);
        div()
            .id("compare-skills")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .child(
                columns()
                    .child(column_cell(
                        head(primary_label(primary)).text_color(colors::compare_added()),
                    ))
                    .child(column_cell(head(compared_label))),
            )
            .children(
                pairs
                    .iter()
                    .enumerate()
                    .map(|pair| self.render_pair((primary, compared), pair, cx)),
            )
    }
}
