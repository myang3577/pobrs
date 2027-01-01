//! The sections of an entry: their titles, the tables, and the links.

pub(super) mod quality;

use gpui::{AnyElement, App, Context, Div, FontWeight, Role, Stateful, div, prelude::*, px};
use pob_format::localize_number;
use pob_session::database::{DetailSection, EntryLink, SectionBody, Table};
use rubigo::{Button, FocusableRow, Icon, IconName, Theme};

use self::quality::{render_effect_list, render_quality};
use super::DatabasePage;
use super::details::EntryView;
use super::gem::levels::render_gem_levels;
use super::modifiers::{render_affixes, render_influence, render_modifiers, symbol};
use super::unique::{render_conquered, render_foulborn};
use crate::widgets::form::muted;
use crate::widgets::keywords::KeywordText;

impl DatabasePage {
    /// The section `index` of `view`.
    pub(in crate::home::database) fn render_section(
        view: &EntryView,
        index: usize,
        section: &DetailSection,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let is_open = view.open_sections.contains(&index);
        let theme = Theme::get(cx);
        let count = match &section.body {
            SectionBody::Links(links) => Some(links.len()),
            SectionBody::Foulborn(mods) => Some(mods.len()),
            SectionBody::Conquered(passives) => Some(passives.len()),
            SectionBody::Affixes { lists, .. } => {
                Some(lists.iter().map(|list| list.groups.len()).sum::<usize>())
            }
            SectionBody::Modifiers { lists, .. } => {
                Some(lists.iter().map(|list| list.rows.len()).sum())
            }
            SectionBody::Effects { groups, .. } => {
                Some(groups.iter().map(|group| group.rows.len()).sum())
            }
            SectionBody::Lines(_)
            | SectionBody::Table(_)
            | SectionBody::GemLevels(_)
            | SectionBody::Quality { .. } => None,
        };
        let symbol = symbol(view.manifest.as_deref(), section);
        let header = section_title(&section.title, is_open, symbol, count, cx)
            .debug_selector(move || format!("database-section-{index}"))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_section(index, cx)));
        let body = is_open.then(|| match &section.body {
            SectionBody::Lines(lines) => render_lines(lines, theme),
            SectionBody::Table(table) => render_table(table, theme),
            SectionBody::GemLevels(tables) => render_gem_levels(tables, &view.level_scrolls, theme),
            SectionBody::Links(links) => render_links(links, cx),
            SectionBody::Foulborn(mods) => render_foulborn(mods, theme),
            SectionBody::Conquered(passives) => render_conquered(passives, theme),
            SectionBody::Quality { normal, additional } => {
                render_quality(normal, additional.as_ref(), cx)
            }
            SectionBody::Effects { note, groups } => {
                render_effect_list(&view.effects, note.as_deref(), groups, cx)
            }
            SectionBody::Affixes { .. } => render_affixes(view, index, section, cx),
            SectionBody::Modifiers { .. } => render_modifiers(view, index, section, cx),
        });
        let is_affixes = matches!(
            section.body,
            SectionBody::Affixes { .. } | SectionBody::Modifiers { .. }
        );
        let influence = is_affixes.then(|| render_influence(view, index, section, cx));
        div()
            .id(("database-section", index))
            .flex()
            .flex_col()
            .min_w_0()
            .map(|panel| {
                if is_affixes {
                    panel
                        .rounded(theme.border.panel_radius)
                        .border(theme.border.width)
                        .border_color(theme.colors.hairline)
                } else {
                    panel.gap(px(8.))
                }
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(is_affixes, |line| {
                        line.px(px(8.)).py(px(6.)).bg(theme.colors.surface)
                    })
                    .child(header.flex_1())
                    .children(influence.flatten()),
            )
            .children(body)
    }
}

/// The title that opens and closes a section.
pub(in crate::home::database) fn section_title(
    title: &str,
    is_open: bool,
    symbol: Option<AnyElement>,
    count: Option<usize>,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    div()
        .id("title")
        .role(Role::Button)
        .aria_label(title.to_owned())
        .aria_expanded(is_open)
        .focusable_row(theme)
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(theme.border.radius)
        .cursor_pointer()
        .hover(|style| style.bg(theme.colors.raised))
        .child(chevron(is_open, theme))
        .children(symbol)
        .child(
            div()
                .text_size(theme.text.section)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_owned()),
        )
        .children(count.map(|count| muted(localize_number(&count.to_string()), cx)))
}

pub(in crate::home::database) fn chevron(is_open: bool, theme: &Theme) -> Icon {
    let icon = if is_open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    Icon::new(icon).size(px(14.)).color(theme.colors.text_muted)
}

fn render_lines(lines: &[String], theme: &Theme) -> AnyElement {
    let lines = lines.iter().enumerate();
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .children(lines.map(|(index, line)| {
            let Some((heading, stats)) = line.split_once('\n') else {
                return KeywordText::new(index, line.clone()).into_any_element();
            };
            div()
                .flex()
                .flex_col()
                .when(index > 0, |group| group.mt(px(8.)))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(heading.to_owned()),
                )
                .child(
                    div()
                        .text_color(theme.colors.text_muted)
                        .child(KeywordText::new(index, stats.to_owned())),
                )
                .into_any_element()
        }))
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
