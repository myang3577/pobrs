//! Drawing of the Skills view: the names of both builds, then each pair of groups in two columns.

use std::collections::HashMap;

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div, prelude::*, px, relative, rgba,
};
use pob_core::Game;
use pob_session::BuildView;
use pob_session::views::compare::skills::{
    GemEntry, GemStatus, GroupPair, group_heading, group_pairs, level_text, support_highlight,
};
use rubigo::{IconName, Panel, Theme};

use super::{CompareSkills, HoveredGem};
use crate::assets::item_art::{base_art_path, item_art_manifest, render_item_art_thumb};
use crate::tabs::compare::layout::build_names;
use crate::widgets::colors;
use crate::widgets::slot_icon::{equipped_item_hint, render_slot_icon};

/// Gap between the two columns (1rem).
const COLUMN_GAP: f32 = 16.;
/// Padding above and below a pair.
const PAIR_PADDING: f32 = 10.;
/// Size of the slot icon of a `PoE` 1 heading.
const ICON_SIZE: f32 = 16.;
/// Size of the art of a gem, and the space after it.
const GEM_PX: f32 = 20.;
const GEM_GAP: f32 = 6.;
/// Background of a highlighted gem.
const HIGHLIGHT: u32 = 0x54_ff_54_40;

/// The loaded art of the gems that show.
type GemArt = HashMap<HoveredGem, AnyElement>;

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
        art: &mut GemArt,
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
                .pl(px(GEM_PX + GEM_GAP))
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
            .items_center()
            .py(px(1.))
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
            .child(
                div()
                    .size(px(GEM_PX))
                    .mr(px(GEM_GAP))
                    .flex_none()
                    .children(art.remove(&hovered)),
            )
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
        let slot = group.slot.as_deref().filter(|slot| !slot.is_empty());
        let icon = slot.filter(|_| build.game == Game::Poe1).and_then(|slot| {
            render_slot_icon(
                self.manifest.as_deref(),
                slot,
                equipped_item_hint(build, slot),
                ICON_SIZE,
            )
        });
        div()
            .mb(px(5.))
            .flex()
            .items_center()
            .gap(px(4.))
            .font_weight(FontWeight::SEMIBOLD)
            .children(icon)
            .child(group_heading(group))
    }

    fn render_column(&self, column: &Column<'_>, art: &mut GemArt, cx: &Context<Self>) -> Div {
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
                        .map(|entry| self.render_gem(column, group_index, entry, art, cx)),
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
        art: &mut GemArt,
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
            .child(column_cell(self.render_column(&column(true), art, cx)))
            .child(column_cell(self.render_column(&column(false), art, cx)))
    }
}

impl CompareSkills {
    /// The art of the gems of `keys`.
    fn gem_art(&self, keys: &[HoveredGem], window: &Window, cx: &mut Context<Self>) -> GemArt {
        let model = self.model.read(cx);
        let session = model.session().read(cx);
        let (Some(primary), Some(compared)) = (session.build(), model.compared()) else {
            return GemArt::new();
        };
        let Some(manifest) = item_art_manifest(session.build_session(), primary.game) else {
            return GemArt::new();
        };
        let pairs = group_pairs(&primary.skills, &compared.skills);
        let paths: Vec<_> = keys
            .iter()
            .filter_map(|key| {
                let pair = pairs.get(key.pair)?;
                let (build, entries) = if key.primary {
                    (primary, &pair.primary_gems)
                } else {
                    (compared, &pair.compared_gems)
                };
                let gem = entries.get(key.entry)?.gem?;
                let gem = build.skills.get(key.group_index)?.gems.get(gem)?;
                let path = base_art_path(&manifest, gem.base_id.as_deref()?)?;
                Some((*key, path))
            })
            .collect();
        paths
            .into_iter()
            .filter_map(|(key, path)| {
                Some((key, render_item_art_thumb(&path, GEM_PX, window, cx)?))
            })
            .collect()
    }

    /// The gems that have a name to hover or focus.
    fn gem_keys(&self, cx: &gpui::App) -> Vec<HoveredGem> {
        let model = self.model.read(cx);
        let primary = model.session().read(cx).build();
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

impl Render for CompareSkills {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let keys = self.gem_keys(cx);
        let mut art = self.gem_art(&keys, window, cx);
        self.focus
            .sync(keys, window, cx, |view, gem, focused, _, cx| {
                view.set_hovered(*gem, focused, cx);
            });
        let theme = Theme::get(cx);
        let model = self.model.read(cx);
        let primary = model.session().read(cx).build();
        let (Some(primary), Some(compared)) = (primary, model.compared()) else {
            return div().id("compare-skills");
        };
        let names = build_names(model, cx).map(column_cell);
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
                Panel::new("Skill groups")
                    .icon(IconName::Gem, theme.colors.text_muted)
                    .child(columns().pb(px(8.)).children(names))
                    .children(
                        pairs
                            .iter()
                            .enumerate()
                            .map(|pair| self.render_pair((primary, compared), pair, &mut art, cx)),
                    ),
            )
    }
}
