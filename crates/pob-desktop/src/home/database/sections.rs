//! The sections beside the card: the tables, the links, and the affixes with their tiers.

use std::collections::BTreeMap;

use gpui::{AnyElement, Context, Div, FontWeight, Role, Stateful, div, prelude::*, px, rgb};
use pob_build::{AffixGroupOption, AffixTierOption};
use pob_format::localize_number;
use pob_session::database::{AffixList, DetailSection, EntryLink, SectionBody, Table};
use rubigo::{Button, FocusableRow, Icon, IconName, Theme};

use super::DatabasePage;
use super::details::EntryView;
use super::levels::render_gem_levels;
use super::quality::{render_gem_effects, render_quality};
use crate::widgets::form::muted;
use crate::widgets::keywords::KeywordText;

/// The color of a modifier line, as on an item.
const MODIFIER_COLOR: u32 = 0x0088_88ff;
/// The width of the weights, which fits a range.
const WEIGHT_PX: f32 = 84.;
/// The least width of the prefixes and of the suffixes. On a narrow page, the suffixes go below.
const AFFIXES_MIN_PX: f32 = 320.;

/// The weights that depend on the skill of a cluster jewel ([`SectionBody::Affixes`]).
type WeightRanges = BTreeMap<String, (u32, u32)>;

impl DatabasePage {
    /// The section `index` of `view`.
    pub(super) fn render_section(
        view: &EntryView,
        index: usize,
        section: &DetailSection,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let is_open = view.open_sections.contains(&index);
        let theme = Theme::get(cx);
        let title = div()
            .text_size(theme.text.section)
            .font_weight(FontWeight::SEMIBOLD)
            .child(section.title.clone());
        let count = match &section.body {
            SectionBody::Links(links) => Some(links.len()),
            SectionBody::Affixes { lists, .. } => {
                Some(lists.iter().map(|list| list.groups.len()).sum::<usize>())
            }
            SectionBody::GemEffects(groups) => {
                Some(groups.iter().map(|group| group.gems.len()).sum())
            }
            SectionBody::Lines(_)
            | SectionBody::Table(_)
            | SectionBody::GemLevels(_)
            | SectionBody::Quality { .. } => None,
        };
        let count = count.map(|count| muted(localize_number(&count.to_string()), cx));
        let header = div()
            .id("title")
            .debug_selector(move || format!("database-section-{index}"))
            .role(Role::Button)
            .aria_label(section.title.clone())
            .aria_expanded(is_open)
            .focusable_row(theme)
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(theme.border.radius)
            .cursor_pointer()
            .hover(|style| style.bg(theme.colors.raised))
            .child(chevron(is_open, theme))
            .child(title)
            .children(count)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_section(index, cx)));
        let body = is_open.then(|| match &section.body {
            SectionBody::Lines(lines) => render_lines(lines),
            SectionBody::Table(table) => render_table(table, theme),
            SectionBody::GemLevels(tables) => render_gem_levels(tables, &view.level_scrolls, theme),
            SectionBody::Links(links) => render_links(links, cx),
            SectionBody::Quality { normal, additional } => {
                render_quality(normal, additional.as_ref(), cx)
            }
            SectionBody::GemEffects(groups) => render_gem_effects(&view.effects, groups, cx),
            SectionBody::Affixes {
                lists,
                has_weights,
                weight_ranges,
            } => {
                let weights = has_weights.then_some(weight_ranges);
                render_affixes(view, index, lists, weights, cx)
            }
        });
        div()
            .id(("database-section", index))
            .flex()
            .flex_col()
            .gap(px(8.))
            .min_w_0()
            .child(header)
            .children(body)
    }
}

pub(super) fn chevron(is_open: bool, theme: &Theme) -> Icon {
    let icon = if is_open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    Icon::new(icon).size(px(14.)).color(theme.colors.text_muted)
}

fn render_lines(lines: &[String]) -> AnyElement {
    let lines = lines.iter().enumerate();
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .children(lines.map(|(index, line)| KeywordText::new(index, line.clone())))
        .into_any_element()
}

fn render_links(links: &[EntryLink], cx: &Context<DatabasePage>) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .gap(px(6.))
        .children(links.iter().enumerate().map(|(index, link)| {
            let id = link.id.clone();
            Button::new(("database-link", index), link.name.clone())
                .compact()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_entry(id.clone(), window, cx);
                }))
        }))
        .into_any_element()
}

fn render_table(table: &Table, theme: &Theme) -> AnyElement {
    let row = |cells: Vec<String>| {
        div()
            .flex()
            .gap(px(8.))
            .px(px(8.))
            .py(px(3.))
            .children(cells.into_iter().map(|cell| {
                div()
                    .flex_1()
                    .min_w_0()
                    .text_align(gpui::TextAlign::Right)
                    .child(cell)
            }))
    };
    let names = table.columns.iter().map(|name| (*name).to_owned());
    let header = row(names.collect())
        .text_color(theme.colors.text_muted)
        .border_b_1()
        .border_color(theme.colors.hairline);
    let rows = table.rows.iter().enumerate().map(|(index, cells)| {
        row(cells.clone()).when(index % 2 == 1, |row| row.bg(theme.colors.surface))
    });
    div()
        .flex()
        .flex_col()
        .child(header)
        .children(rows)
        .into_any_element()
}

/// The prefixes with the suffixes beside them, then the modifiers that are neither.
fn render_affixes(
    view: &EntryView,
    section: usize,
    lists: &[AffixList],
    weights: Option<&WeightRanges>,
    cx: &Context<DatabasePage>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let mut first = 0;
    let lists = lists.iter().map(|list| {
        let start = first;
        first += list.groups.len();
        let title = list.title.map(|title| {
            let count = localize_number(&list.groups.len().to_string());
            div()
                .debug_selector(move || format!("database-{title}-{section}"))
                .flex()
                .gap(px(8.))
                .px(px(8.))
                .py(px(6.))
                .border_b_1()
                .border_color(theme.colors.hairline)
                .bg(theme.colors.surface)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title)
                .child(muted(count, cx))
        });
        let groups = list.groups.iter().enumerate().map(|(offset, group)| {
            let position = start + offset;
            let is_open = view.open_affixes.contains(&(section, position));
            render_affix((section, position), group, weights, is_open, cx)
        });
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_w(px(AFFIXES_MIN_PX))
            .children(title)
            .children(groups)
    });
    div()
        .flex()
        .flex_wrap()
        .items_start()
        .gap(px(16.))
        .children(lists)
        .into_any_element()
}

/// An affix with its best tier, and all its tiers while it is open.
fn render_affix(
    (section, index): (usize, usize),
    group: &AffixGroupOption,
    weights: Option<&WeightRanges>,
    is_open: bool,
    cx: &Context<DatabasePage>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let count = group.tiers.len();
    let tiers = if count == 1 {
        "1 tier".to_owned()
    } else {
        format!("{count} tiers")
    };
    let row = div()
        .id(("database-affix", index))
        .debug_selector(move || format!("database-affix-{section}-{index}"))
        .role(Role::Button)
        .aria_label(group.display_label.clone())
        .aria_expanded(is_open)
        .focusable_row(theme)
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(8.))
        .py(px(5.))
        .rounded(theme.border.radius)
        .cursor_pointer()
        .hover(|style| style.bg(theme.colors.raised))
        .child(chevron(is_open, theme))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(rgb(MODIFIER_COLOR))
                .child(group.display_label.clone()),
        )
        .child(muted(tiers, cx).flex_none())
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_affix(section, index, cx)));
    div()
        .border_b_1()
        .border_color(theme.colors.hairline)
        .child(row)
        .when(is_open, |affix| {
            affix.child(render_tiers(&group.tiers, weights, theme))
        })
        .into_any_element()
}

/// The weight of `tier`, or its lowest and highest one.
fn weight(tier: &AffixTierOption, ranges: Option<&WeightRanges>) -> String {
    let number = |weight: u32| localize_number(&weight.to_string());
    match ranges.and_then(|ranges| ranges.get(&tier.id)) {
        Some(&(low, high)) => format!("{}-{}", number(low), number(high)),
        None => number(tier.weight),
    }
}

/// The tiers of an affix, the best first, with their weights when `weights` is there.
fn render_tiers(tiers: &[AffixTierOption], weights: Option<&WeightRanges>, theme: &Theme) -> Div {
    let muted_color = theme.colors.text_muted;
    let row = |level: String, lines: Vec<String>, name: String, weight: String| {
        div()
            .flex()
            .gap(px(12.))
            .py(px(3.))
            .child(div().flex_none().w(px(42.)).child(level))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .children(lines)
                    .when(!name.is_empty(), |cell| {
                        cell.child(div().text_color(muted_color).child(name))
                    }),
            )
            .when(weights.is_some(), |row| {
                row.child(
                    div()
                        .flex_none()
                        .w(px(WEIGHT_PX))
                        .text_align(gpui::TextAlign::Right)
                        .child(weight),
                )
            })
    };
    let header = row(
        "Level".to_owned(),
        vec!["Modifier".to_owned()],
        String::new(),
        "Weight".to_owned(),
    )
    .text_color(theme.colors.text_muted);
    let rows = tiers.iter().map(|tier| {
        row(
            tier.level.to_string(),
            tier.lines.clone(),
            tier.affix_name.clone(),
            weight(tier, weights),
        )
    });
    div()
        .pl(px(30.))
        .pr(px(8.))
        .pb(px(8.))
        .text_size(theme.text.small)
        .child(header)
        .children(rows)
}
