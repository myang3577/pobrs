//! The item types of the overview.

use gpui::{AnyElement, Context, Div, Hsla, IntoElement, Window, div, prelude::*, px};
use pob_format::localize_number;
use pob_session::database::{DatabaseCategory, EntryFilter};
use rubigo::{Button, IconName, Panel, Theme};

use super::{BUTTON_GAP_PX, GAP_PX, columns, counted, lines};
use crate::home::database::DatabasePage;
use crate::home::database::catalog::{CategoryRows, FilterRows, RowIcon};
use crate::home::database::render::render_icon;
use crate::widgets::colors::tone_color;
use crate::widgets::form::muted;

/// The width of the name of a row of item types.
const GEAR_LABEL_PX: f32 = 84.;
/// The least width of an item type, which has the counts of its uniques and its bases, and the
/// button for its modifiers.
const GEAR_MIN_PX: f32 = 284.;
const GEAR_ICON_PX: f32 = 44.;

/// The item types in rows, as a player looks for them. Other types go at the end.
const GEAR: [(&str, &[&str]); 4] = [
    (
        "Armour",
        &[
            "Body Armour",
            "Helmet",
            "Gloves",
            "Boots",
            "Shield",
            "Tower Shield",
            "Crest Shield",
            "Targe",
            "Buckler",
            "Focus",
        ],
    ),
    (
        "Weapons",
        &[
            "One Handed Sword",
            "One Hand Sword",
            "Two Handed Sword",
            "Two Hand Sword",
            "One Handed Axe",
            "One Hand Axe",
            "Two Handed Axe",
            "Two Hand Axe",
            "One Handed Mace",
            "One Hand Mace",
            "Two Handed Mace",
            "Two Hand Mace",
            "Quarterstaff",
            "Spear",
            "Flail",
            "Dagger",
            "Claw",
            "Bow",
            "Crossbow",
            "Staff",
            "Wand",
            "Sceptre",
            "Talisman",
        ],
    ),
    ("Jewellery", &["Amulet", "Ring", "Belt", "Quiver", "Jewel"]),
    ("Other", &["Flask", "Charm", "Tincture"]),
];

/// The lightness of a colored text on a button.
const TEXT_LIGHTNESS: f32 = 0.62;

/// The color `color` of a name, light enough for small text on a button.
fn on_button(color: Hsla) -> Hsla {
    Hsla {
        l: color.l.max(TEXT_LIGHTNESS),
        ..color
    }
}

/// The picture of an item type with the filters `uniques`, `bases`, and `modifiers`. A base shows
/// the type better than a unique.
fn type_icon([uniques, bases, modifiers]: [Option<&FilterRows>; 3]) -> Option<&RowIcon> {
    [bases, modifiers, uniques]
        .into_iter()
        .flatten()
        .map(|choice| &choice.icon)
        .find(|icon| !matches!(icon, RowIcon::None))
}

impl DatabasePage {
    /// The item types, each with its uniques, its base items, and its modifiers.
    pub(in crate::home::database) fn render_gear(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let uniques = self.shown.rows_of(DatabaseCategory::Uniques)?;
        let bases = self.shown.rows_of(DatabaseCategory::Bases)?;
        let modifiers = self.shown.rows_of(DatabaseCategory::Modifiers)?;
        let mut types: Vec<&str> = bases
            .filters
            .iter()
            .chain(&uniques.filters)
            .chain(&modifiers.filters)
            .filter_map(|choice| match &choice.filter {
                EntryFilter::Kind(name) => Some(name.as_str()),
                _ => None,
            })
            .collect();
        types.sort_unstable();
        types.dedup();
        let (known, other): (Vec<&str>, Vec<&str>) = types
            .into_iter()
            .partition(|name| GEAR.iter().any(|(_, names)| names.contains(name)));
        let padding = 2. * f32::from(Theme::get(cx).space.lg);
        let width = self.content_width() - padding - GEAR_LABEL_PX - GAP_PX;
        let count = columns(width, GEAR_MIN_PX, BUTTON_GAP_PX);
        let last = GEAR.len() - 1;
        let mut rows = Vec::new();
        for (index, (label, names)) in GEAR.iter().enumerate() {
            let rest = if index == last { other.as_slice() } else { &[] };
            let names = names.iter().filter(|name| known.contains(name)).chain(rest);
            let tiles: Vec<Div> = names
                .map(|name| Self::render_item_type(name, [uniques, bases, modifiers], window, cx))
                .collect();
            if tiles.is_empty() {
                continue;
            }
            rows.push(
                div()
                    .flex()
                    .gap(px(GAP_PX))
                    .child(
                        muted(*label, cx)
                            .flex_none()
                            .w(px(GEAR_LABEL_PX))
                            .pt(px(8.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .grid()
                            .grid_cols(count)
                            .gap(px(BUTTON_GAP_PX))
                            .children(tiles),
                    ),
            );
        }
        let color = tone_color(Some("unique"), Theme::get(cx).colors.accent);
        let mut panel = Panel::new("Gear").icon(IconName::Shirt, color);
        for list in [uniques, bases, modifiers] {
            let category = list.category;
            let label = if category == DatabaseCategory::Modifiers {
                "All modifiers".to_owned()
            } else {
                format!(
                    "All {} {}",
                    localize_number(&list.rows.len().to_string()),
                    category.label().to_lowercase()
                )
            };
            panel = panel.action(
                Button::new(format!("database-all-{category:?}"), label)
                    .compact()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_list(category, None, window, cx);
                    })),
            );
        }
        Some(panel.child(lines().children(rows)).into_any_element())
    }

    /// The item type `name` with a button for each of `lists` that has it.
    fn render_item_type(
        name: &str,
        lists: [&CategoryRows; 3],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let filter = EntryFilter::Kind(name.to_owned());
        let choices = lists.map(|rows| (rows.category, rows.filter(&filter)));
        let icon = type_icon(choices.map(|(_, choice)| choice))
            .and_then(|icon| render_icon(icon, GEAR_ICON_PX, window, cx));
        let theme = Theme::get(cx);
        let counts = choices.into_iter().filter_map(|(category, choice)| {
            let (choice, filter) = (choice?, filter.clone());
            let (label, color) = match category {
                DatabaseCategory::Uniques => {
                    (counted(choice.count, "unique"), choice.color.map(on_button))
                }
                DatabaseCategory::Modifiers => ("Modifiers".to_owned(), None),
                _ => (counted(choice.count, "base"), None),
            };
            Some(
                Button::new(
                    format!("database-filter-{category:?}-{name}"),
                    label.clone(),
                )
                .compact()
                .aria_label(format!("{name}, {label}"))
                .px(theme.space.sm)
                .py(px(1.))
                .text_size(theme.text.small)
                .text_color(color.unwrap_or(theme.colors.text))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_list(category, Some(filter.clone()), window, cx);
                })),
            )
        });
        div()
            .flex()
            .items_center()
            .gap(theme.space.sm)
            .min_w_0()
            .p(theme.space.xs)
            .rounded(theme.border.radius)
            .bg(theme.colors.background)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(GEAR_ICON_PX))
                    .children(icon),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.space.xxs)
                    .min_w_0()
                    .child(name.to_owned())
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(theme.space.xs)
                            .children(counts),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_type_has_the_picture_of_a_base() {
        let choice = |icon| FilterRows {
            filter: EntryFilter::Kind("Shield".to_owned()),
            count: 1,
            icon,
            color: None,
        };
        let item = |path: &'static str| choice(RowIcon::Item(path.into()));
        let path = |choices| match type_icon(choices) {
            Some(RowIcon::Item(path)) => Some(path.to_string()),
            _ => None,
        };
        let (unique, base, pool) = (item("unique"), item("base"), item("pool"));
        let shown = path([Some(&unique), Some(&base), Some(&pool)]);
        assert_eq!(shown.as_deref(), Some("base"));
        // A type without bases of its own, such as the affinities.
        let shown = path([None, None, Some(&pool)]);
        assert_eq!(shown.as_deref(), Some("pool"));
        let shown = path([Some(&unique), Some(&choice(RowIcon::None)), None]);
        assert_eq!(shown.as_deref(), Some("unique"));
    }
}
