//! The shown list of the switcher: the rows that match, under a header per group. The groups come
//! in the order of their best row, so the best match stays first.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyElement, App, Context, Entity, FontWeight, Hsla, SharedString, div, prelude::*, px};
use rubigo::{Icon, IconName, List, Theme};
use rustc_hash::FxHashMap;

use super::QuickSwitcher;
use super::rows::{SwitcherGroup, SwitcherRow};
use crate::assets::row_icon::{Picture, RowIcon};
use crate::rail::Page;
use crate::widgets::colors;

const ROW_HEIGHT: f32 = 28.;
const ICON_SIZE: f32 = 14.;
/// The width of the pictures of the rows. Each row and header keeps the space, so the names align.
const PICTURE_SIZE: f32 = 20.;

/// The pictures of the rows, by row key.
pub(super) type RowIcons = FxHashMap<SharedString, RowIcon>;

/// An entry of the shown list.
#[derive(Debug, Clone)]
pub(super) enum ShownEntry {
    /// The header of a group, which nothing selects.
    Header(SwitcherGroup),
    /// A row that the user can run.
    Row(SwitcherRow),
}

/// The rows of `order` (indices of `rows`, the best first) under a header per group. The groups
/// come in the order of their first row, and the rows of a group keep their order.
#[must_use]
pub(super) fn grouped(rows: &[SwitcherRow], order: &[usize]) -> Vec<ShownEntry> {
    let mut groups: Vec<SwitcherGroup> = Vec::new();
    for row in order.iter().filter_map(|&index| rows.get(index)) {
        if !groups.contains(&row.group) {
            groups.push(row.group);
        }
    }
    let mut entries = Vec::with_capacity(order.len() + groups.len());
    for group in groups {
        entries.push(ShownEntry::Header(group));
        entries.extend(
            order
                .iter()
                .filter_map(|&index| rows.get(index))
                .filter(|row| row.group == group)
                .cloned()
                .map(ShownEntry::Row),
        );
    }
    entries
}

/// The icon of `group` and its color: the accent for the groups of the app, and the color of the
/// game for the parts of the build.
fn group_icon(group: SwitcherGroup, theme: &Theme) -> (IconName, Hsla) {
    let tone = |name: &str| colors::tone_color(Some(name), theme.colors.accent);
    match group {
        SwitcherGroup::Command => (IconName::Command, theme.colors.accent),
        SwitcherGroup::Page => (IconName::PanelsTopLeft, theme.colors.accent),
        SwitcherGroup::Window => (IconName::AppWindow, theme.colors.accent),
        SwitcherGroup::Build => (IconName::File, theme.colors.accent),
        SwitcherGroup::Loadout => (IconName::Layers, tone("currency")),
        SwitcherGroup::Skill => (IconName::Gem, tone("gem")),
        SwitcherGroup::Item => (IconName::Shirt, tone("unique")),
        SwitcherGroup::Passive => (IconName::Waypoints, tone("rare")),
        SwitcherGroup::Stat => (IconName::Calculator, tone("es")),
        SwitcherGroup::Config => (IconName::SlidersHorizontal, tone("custom")),
        SwitcherGroup::Database(_) => (Page::Database.icon(), theme.colors.accent),
    }
}

/// The list of the shown entries. Each entry reads the shared entries when it draws.
pub(super) fn new_list(
    shown: &Rc<RefCell<Vec<ShownEntry>>>,
    icons: &Rc<RefCell<RowIcons>>,
    cx: &mut Context<QuickSwitcher>,
) -> Entity<List> {
    let render = Rc::clone(shown);
    let headers = Rc::clone(shown);
    let icons = Rc::clone(icons);
    cx.new(|cx| {
        List::new(
            "quick-switcher-list",
            0,
            move |index, _, _, cx| match render.borrow().get(index) {
                Some(ShownEntry::Header(group)) => render_header(*group, cx),
                Some(ShownEntry::Row(row)) => {
                    render_row(index, row, icons.borrow().get(&row.key), cx)
                }
                None => div().into_any_element(),
            },
            cx,
        )
        .row_height(px(ROW_HEIGHT))
        .header_rows(move |index, _| {
            matches!(headers.borrow().get(index), Some(ShownEntry::Header(_)))
        })
        .aria_label("Quick switcher results")
        .empty_text("No matches")
    })
}

/// The header of `group`: its icon, its name, and its `is:` flag at the right.
fn render_header(group: SwitcherGroup, cx: &App) -> AnyElement {
    let theme = Theme::get(cx);
    let (icon, color) = group_icon(group, theme);
    div()
        .flex()
        .items_center()
        .gap(theme.space.sm)
        .w_full()
        .pt(px(4.))
        .text_size(theme.text.small)
        .child(
            div()
                .flex()
                .flex_none()
                .justify_center()
                .w(px(PICTURE_SIZE))
                .child(Icon::new(icon).size(px(ICON_SIZE)).color(color)),
        )
        .child(
            div()
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text_muted)
                .child(group.label()),
        )
        .child(
            div()
                .flex_none()
                .text_color(theme.colors.text_dim)
                .child(format!("is:{}", group.flag())),
        )
        .into_any_element()
}

/// A row under the name of its group header, with its picture under the icon of the header.
fn render_row(index: usize, row: &SwitcherRow, icon: Option<&RowIcon>, cx: &App) -> AnyElement {
    let theme = Theme::get(cx);
    let icon = icon.filter(|icon| icon.is_of_entry());
    div()
        .debug_selector(move || format!("quick-switcher-row-{index}"))
        .flex()
        .items_center()
        .gap(theme.space.md)
        .w_full()
        .min_w_0()
        .whitespace_nowrap()
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(theme.space.sm)
                .child(Picture {
                    icon: icon.cloned().unwrap_or(RowIcon::None),
                    size: PICTURE_SIZE,
                })
                .child(row.title.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .children(row.detail.clone()),
        )
        .children(row.keys.clone().map(|keys| {
            div()
                .flex_none()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(keys)
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{ShownEntry, grouped};
    use crate::dialogs::quick_switcher::rows::{SwitcherGroup, SwitcherRow};
    use crate::rail::Page;
    use crate::tabs::TabId;

    fn text(entries: &[ShownEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| match entry {
                ShownEntry::Header(group) => format!("# {}", group.label()),
                ShownEntry::Row(row) => row.title.to_string(),
            })
            .collect()
    }

    #[test]
    fn the_groups_come_in_the_order_of_their_best_row() {
        let mut stat = SwitcherRow::page(Page::Tab(TabId::Tree));
        stat.title = "Life".into();
        stat.group = SwitcherGroup::Stat;
        let rows = vec![
            SwitcherRow::page(Page::Tab(TabId::Tree)),
            SwitcherRow::page(Page::Tab(TabId::Calcs)),
            stat,
        ];
        // The stat is the best match, then a tab, then the stat group is done.
        let entries = grouped(&rows, &[2, 1, 0]);
        assert_eq!(
            text(&entries),
            ["# Calcs Stats", "Life", "# Pages", "Calcs", "Tree"]
        );
        assert!(grouped(&rows, &[]).is_empty());
    }
}
