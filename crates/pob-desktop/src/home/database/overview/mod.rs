//! The start of the page: each type of entry with its count, one click away.

mod gear;
mod results;
pub(super) mod viewed;

use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, Stateful, Window, div, prelude::*, px,
};
use pob_format::localize_number;
use pob_session::database::{CategoryGroup, DatabaseCategory, EntryFilter, EntryId};
use rubigo::{Button, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::DatabasePage;
use super::catalog::{CategoryRows, FilterRows, Row};
use super::render::{row_content, tile, width_probe};
use crate::assets::row_icon::{Picture, render_icon};
use crate::widgets::form::muted;

/// The most width of the page.
pub(super) const PAGE_WIDTH_PX: f32 = 1400.;
pub(super) const GAP_PX: f32 = 12.;
/// The space between the buttons of a panel.
pub(super) const BUTTON_GAP_PX: f32 = 6.;
/// The least width of the panels of the gems and the passives.
const WIDE_PANEL_MIN_PX: f32 = 420.;
/// The least width of the panels of the small categories.
const PANEL_MIN_PX: f32 = 250.;
const CLASS_WIDTH_PX: f32 = 70.;
const PORTRAIT_PX: f32 = 60.;
/// The size of the picture of a category before its name.
const TITLE_ICON_PX: f32 = 28.;

/// The gem tags that show. The list of the gems can filter by each tag.
const TAGS: [&str; 17] = [
    "Fire",
    "Cold",
    "Lightning",
    "Chaos",
    "Physical",
    "Projectile",
    "Melee",
    "Minion",
    "Aura",
    "Trap",
    "Totem",
    "Warcry",
    "Curse",
    "Movement",
    "Grenade",
    "Shapeshift",
    "Travel",
];

/// The keywords that show, by name.
const KEYWORDS: [&str; 12] = [
    "Blind",
    "Bitterblood",
    "Breach",
    "Despair",
    "Elusive",
    "Lucky",
    "Mana Leech",
    "Physical Thorns",
    "Poison",
    "Soul Eater",
    "Thorns",
    "Unholy Might",
];

/// The number of columns of at least `min` pixels that fit in `width`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "A window has at most a few dozen columns."
)]
pub(super) fn columns(width: f32, min: f32, gap: f32) -> u16 {
    ((width + gap) / (min + gap)).floor().max(1.) as u16
}

/// An empty panel with the picture and the name of the category of `rows`.
pub(super) fn category_title(rows: &CategoryRows) -> Panel {
    Panel::new(rows.category.label()).picture(Picture {
        icon: rows.icon.clone(),
        size: TITLE_ICON_PX,
    })
}

/// `count` with its noun.
pub(super) fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{} {noun}{plural}", localize_number(&count.to_string()))
}

/// The rows of a panel.
pub(super) fn lines() -> Div {
    div().flex().flex_col().gap(px(10.))
}

fn buttons() -> Div {
    div().flex().flex_wrap().gap(px(BUTTON_GAP_PX))
}

impl DatabasePage {
    /// The search over the whole width, then the types of entries or the results.
    pub(super) fn render_overview(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let body = if self.is_searching() {
            self.render_results(window, cx)
        } else {
            self.render_types(window, cx)
        };
        let probe = width_probe(&self.overview_width, cx);
        let scroll = &self.overview_scroll;
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .scroll_area("database-overview", ScrollAxes::Vertical, scroll)
                    .debug_selector(|| "database-overview".to_owned())
                    .size_full()
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .max_w(px(PAGE_WIDTH_PX))
                            .mx_auto()
                            .child(probe)
                            .child(body),
                    ),
            )
            .child(
                Scrollbar::vertical("database-overview-y", scroll)
                    .overlay()
                    .auto_hide(),
            )
            .into_any_element()
    }

    /// The width of the content at the last paint.
    pub(super) fn content_width(&self) -> f32 {
        self.overview_width.get().into()
    }

    /// The groups of the categories, each under its name.
    fn render_types(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let viewed = self.render_viewed(window, cx);
        let mut groups = Vec::new();
        for group in CategoryGroup::ALL {
            let panels = self.render_group(group, window, cx);
            let theme = Theme::get(cx);
            groups.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP_PX))
                    .child(
                        div()
                            .pt(theme.space.sm)
                            .text_size(theme.text.heading)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(group.label()),
                    )
                    .child(panels),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(GAP_PX))
            .children(viewed)
            .children(groups)
            .into_any_element()
    }

    /// The panels of `group`. The item types have one panel for their uniques, bases, and
    /// modifiers.
    fn render_group(&self, group: CategoryGroup, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut panels = Vec::new();
        for category in group.categories(self.shown.game) {
            panels.extend(match category {
                DatabaseCategory::Gems => self.render_gems(window, cx),
                DatabaseCategory::Passives => self.render_passives(window, cx),
                DatabaseCategory::Uniques => self.render_gear(window, cx),
                DatabaseCategory::Bases | DatabaseCategory::Modifiers => None,
                _ => self.render_small_category(category, window, cx),
            });
        }
        div().flex().flex_wrap().gap(px(GAP_PX)).children(panels)
    }

    /// The button that opens the entry `id`, whose row is `row`.
    pub(super) fn render_entry_button(
        button: String,
        id: EntryId,
        row: &Row,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let content = row_content(row, cx);
        let theme = Theme::get(cx);
        tile(button, row.entry.name.clone(), theme)
            .min_w_0()
            .px(theme.space.md)
            .py(theme.space.xs)
            .bg(gpui::transparent_black())
            .child(content)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_entry(id.clone(), window, cx);
            }))
    }

    /// The panel of `category` with its icon, and the button that shows all of its entries.
    fn category_panel(rows: &CategoryRows, cx: &Context<Self>) -> Panel {
        let category = rows.category;
        let count = localize_number(&rows.rows.len().to_string());
        category_title(rows).action(
            Button::new(
                format!("database-all-{category:?}"),
                format!("Show all {count}"),
            )
            .compact()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_list(category, None, window, cx);
            })),
        )
    }

    /// The button that shows the entries of `category` that pass `choice`, with their count.
    fn render_filter(
        category: DatabaseCategory,
        choice: &FilterRows,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let icon = render_icon(&choice.icon, 20., window, cx);
        let theme = Theme::get(cx);
        let label = choice.filter.label().into_owned();
        let count = localize_number(&choice.count.to_string());
        Self::filter_tile(category, &choice.filter, cx)
            .flex()
            .items_center()
            .gap(px(BUTTON_GAP_PX))
            .px(theme.space.md)
            .py(theme.space.xs)
            .children(icon)
            .child(label)
            .child(muted(count, cx).text_size(theme.text.small))
    }

    /// An empty button that shows the entries of `category` that pass `filter`.
    fn filter_tile(
        category: DatabaseCategory,
        filter: &EntryFilter,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let label = filter.label().into_owned();
        let filter = filter.clone();
        tile(
            format!("database-filter-{category:?}-{label}"),
            label,
            Theme::get(cx),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.open_list(category, Some(filter.clone()), window, cx);
        }))
    }

    /// The gems by attribute, by type, and by tag.
    fn render_gems(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let gems = self.shown.rows_of(DatabaseCategory::Gems)?;
        let (mut attributes, mut kinds, mut tags) = (Vec::new(), Vec::new(), Vec::new());
        for choice in &gems.filters {
            match &choice.filter {
                EntryFilter::Attribute(_) => {
                    attributes.push(Self::render_attribute(choice, window, cx));
                }
                EntryFilter::Tag(tag) if !TAGS.contains(&tag.as_str()) => {}
                EntryFilter::GemTier { .. } => {}
                EntryFilter::Tag(_) => {
                    tags.push(Self::render_filter(gems.category, choice, window, cx));
                }
                _ => {
                    kinds.push(Self::render_filter(gems.category, choice, window, cx));
                }
            }
        }
        Some(
            Self::category_panel(gems, cx)
                .flex_1()
                .min_w(px(WIDE_PANEL_MIN_PX))
                .child(
                    lines()
                        .child(div().flex().gap(px(BUTTON_GAP_PX)).children(attributes))
                        .child(buttons().children(kinds))
                        .child(buttons().children(tags)),
                )
                .into_any_element(),
        )
    }

    fn render_attribute(
        choice: &FilterRows,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let icon = render_icon(&choice.icon, 38., window, cx);
        let theme = Theme::get(cx);
        Self::filter_tile(DatabaseCategory::Gems, &choice.filter, cx)
            .flex()
            .flex_1()
            .items_center()
            .gap(theme.space.md)
            .min_w_0()
            .p(theme.space.md)
            .children(icon)
            .child(
                div()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(choice.color.unwrap_or(theme.colors.text))
                            .child(choice.filter.label().into_owned()),
                    )
                    .child(muted(counted(choice.count, "gem"), cx).text_size(theme.text.small)),
            )
    }

    /// The passives by class and by type.
    fn render_passives(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let passives = self.shown.rows_of(DatabaseCategory::Passives)?;
        let (mut classes, mut kinds) = (Vec::new(), Vec::new());
        for choice in &passives.filters {
            match choice.filter {
                EntryFilter::Class(_) => classes.push(Self::render_class(choice, window, cx)),
                // The class of an ascendancy leads to it.
                EntryFilter::Ascendancy(_) => {}
                _ => kinds.push(Self::render_filter(passives.category, choice, window, cx)),
            }
        }
        Some(
            Self::category_panel(passives, cx)
                .flex_1()
                .min_w(px(WIDE_PANEL_MIN_PX))
                .child(
                    lines()
                        .child(buttons().children(classes))
                        .child(buttons().children(kinds)),
                )
                .into_any_element(),
        )
    }

    fn render_class(choice: &FilterRows, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let portrait = render_icon(&choice.icon, PORTRAIT_PX, window, cx);
        let theme = Theme::get(cx);
        Self::filter_tile(DatabaseCategory::Passives, &choice.filter, cx)
            .flex()
            .flex_col()
            .items_center()
            .gap(theme.space.xs)
            .w(px(CLASS_WIDTH_PX))
            .py(theme.space.sm)
            .children(portrait)
            .child(
                div()
                    .text_size(theme.text.small)
                    .child(choice.filter.label().into_owned()),
            )
    }

    /// The panel of a category without art of its own, or `None` when the game does not have it.
    fn render_small_category(
        &self,
        category: DatabaseCategory,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let rows = self.shown.rows_of(category)?;
        let choices: Vec<_> = rows
            .filters
            .iter()
            .map(|choice| Self::render_filter(category, choice, window, cx))
            .collect();
        let is_keywords = category == DatabaseCategory::Keywords;
        let keywords = rows
            .rows
            .iter()
            .filter(|row| is_keywords && KEYWORDS.contains(&row.entry.name.as_str()));
        let keywords: Vec<_> = keywords
            .map(|row| {
                let id = EntryId {
                    category,
                    key: row.entry.key.clone(),
                };
                let name = row.entry.name.clone();
                Button::new(format!("database-keyword-{}", row.entry.key), name)
                    .compact()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_entry(id.clone(), window, cx);
                    }))
            })
            .collect();
        let note = (category == DatabaseCategory::Monsters).then(|| monster_note(cx));
        Some(
            Self::category_panel(rows, cx)
                .flex_1()
                .min_w(px(PANEL_MIN_PX))
                .child(
                    lines()
                        .child(buttons().children(choices).children(keywords))
                        .children(note),
                )
                .into_any_element(),
        )
    }
}

/// Which monsters the database has.
pub(super) fn monster_note(cx: &App) -> Div {
    muted("Only the monsters that you can raise as Spectres.", cx)
}
