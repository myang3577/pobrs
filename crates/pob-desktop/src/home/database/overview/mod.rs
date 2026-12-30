//! The start of the page: each type of entry with its count, one click away.

mod gear;
mod results;
pub(super) mod viewed;

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, Role, SharedString, Stateful, Window,
    div, prelude::*, px,
};
use pob_format::localize_number;
use pob_session::database::{DatabaseCategory, EntryFilter, EntryId};
use rubigo::{Button, FocusableRow, IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::DatabasePage;
use super::catalog::{CategoryRows, FilterRows, Row};
use super::render::{render_icon, row_content};
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::colors::tone_color;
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

/// The icon of the panel of `category` and the tone of its color.
pub(super) const fn category_icon(category: DatabaseCategory) -> (IconName, &'static str) {
    match category {
        DatabaseCategory::Gems => (IconName::Gem, "gem"),
        DatabaseCategory::Uniques | DatabaseCategory::Bases | DatabaseCategory::Modifiers => {
            (IconName::Shirt, "unique")
        }
        DatabaseCategory::Passives => (IconName::Waypoints, "rare"),
        DatabaseCategory::Atlas => (IconName::Map, "unique"),
        DatabaseCategory::Keywords => (IconName::BookOpen, "currency"),
        DatabaseCategory::Runes => (IconName::Zap, "es"),
        DatabaseCategory::Tattoos => (IconName::Brush, "custom"),
        DatabaseCategory::Pantheon => (IconName::Crown, "spirit"),
        DatabaseCategory::Monsters => (IconName::Skull, "life"),
    }
}

/// `count` with its noun.
pub(super) fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{} {noun}{plural}", localize_number(&count.to_string()))
}

/// A button of the size of its content.
fn tile(id: String, label: String, theme: &Theme) -> Stateful<Div> {
    let selector = id.clone();
    let hover = theme.controls.button.bg.hover;
    div()
        .id(SharedString::from(id))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(label)
        .focusable_row(theme)
        .rounded(theme.border.radius)
        .cursor_pointer()
        .bg(theme.colors.raised)
        .hover(move |style| style.bg(hover))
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
        let width = Rc::clone(&self.overview_width);
        let page = cx.entity().downgrade();
        let probe = bounds_probe(move |bounds, cx| {
            if width.replace(bounds.size.width) != bounds.size.width {
                let _ = page.update(cx, |_, cx| cx.notify());
            }
        });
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

    fn render_types(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let viewed = self.render_viewed(window, cx);
        let gems = self.render_gems(window, cx);
        let passives = self.render_passives(window, cx);
        let atlas = self.render_small_category(DatabaseCategory::Atlas, window, cx);
        let gear = self.render_gear(window, cx);
        let others: Vec<AnyElement> = [
            DatabaseCategory::Runes,
            DatabaseCategory::Tattoos,
            DatabaseCategory::Pantheon,
            DatabaseCategory::Monsters,
            DatabaseCategory::Keywords,
        ]
        .into_iter()
        .filter_map(|category| self.render_small_category(category, window, cx))
        .collect();
        let row = || div().flex().flex_wrap().gap(px(GAP_PX));
        div()
            .flex()
            .flex_col()
            .gap(px(GAP_PX))
            .children(viewed)
            .child(row().children(gems).children(passives))
            .children(atlas.map(|atlas| row().child(atlas)))
            .children(gear)
            .child(row().children(others))
            .into_any_element()
    }

    /// The button that opens the entry `id`, whose row is `row`.
    pub(super) fn render_entry_button(
        button: String,
        id: EntryId,
        row: &Row,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let content = row_content(row, window, cx);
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
        let (icon, tone) = category_icon(category);
        let color = tone_color(Some(tone), Theme::get(cx).colors.accent);
        let count = localize_number(&rows.rows.len().to_string());
        Panel::new(category.label()).icon(icon, color).action(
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
