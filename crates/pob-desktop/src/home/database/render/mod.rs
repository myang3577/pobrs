//! The layout of the page and the rows of its list.

mod sidebar;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Hsla, IntoElement, Pixels, Render, Role, SharedString, Stateful,
    Window, div, prelude::*, px,
};
use pob_session::database::{DatabaseCategory, DetailSection, SectionBody};
use rubigo::{FocusableRow, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::catalog::Row;
use super::details::{DetailsState, EntryView};
use super::gem::levels::is_wide_level_tables;
use super::overview::monster_note;
use super::skills::{are_skills_last, render_minions, render_skills};
use super::{CONTEXT, Catalog, DatabasePage, SelectNextEntry, SelectPreviousEntry};
use crate::assets::row_icon::Picture;
use crate::header::game_metadata::game_label;
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::form::{error_banner, muted};

/// The most width of the search.
const SEARCH_MAX_PX: f32 = 620.;
/// The width of the list.
const LIST_WIDTH_PX: f32 = 280.;
/// The size of the picture of a row.
const ICON_PX: f32 = 32.;
/// The least width of the sections. A narrow page puts them below the card.
const SECTIONS_MIN_PX: f32 = 320.;

/// A button of the size of its content.
pub(super) fn tile(id: String, label: String, theme: &Theme) -> Stateful<Div> {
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

/// The lightness of a colored text on a button.
const TEXT_LIGHTNESS: f32 = 0.62;

/// The color `color` of a name, light enough for small text on a button.
pub(super) fn on_button(color: Hsla) -> Hsla {
    Hsla {
        l: color.l.max(TEXT_LIGHTNESS),
        ..color
    }
}

/// The picture, the name, and the detail of an entry.
pub(super) fn row_content(row: &Row, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let line = || div().overflow_hidden().text_ellipsis().whitespace_nowrap();
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .w_full()
        .when(row.icon.is_of_entry(), |line| {
            line.child(Picture {
                icon: row.icon.clone(),
                size: ICON_PX,
            })
        })
        .child(
            div()
                .flex()
                .flex_1()
                .flex_col()
                .min_w_0()
                .child(
                    line()
                        .text_color(row.color.unwrap_or(theme.colors.text))
                        .child(row.entry.name.clone()),
                )
                .child(
                    line()
                        .text_size(theme.text.small)
                        .text_color(theme.colors.text_muted)
                        .child(row.entry.detail.clone()),
                ),
        )
}

impl DatabasePage {
    /// The filter and the entries.
    fn render_list(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let has_filters = self
            .shown
            .category()
            .is_some_and(|rows| rows.filters.len() > 1);
        let note = (self.shown.place.category == Some(DatabaseCategory::Monsters))
            .then(|| monster_note(cx));
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(8.))
            .w(px(LIST_WIDTH_PX))
            .min_h_0()
            .when(has_filters, |column| {
                column.child(self.filter_select.clone())
            })
            .children(note)
            .child(div().flex_1().min_h_0().child(self.list.clone()))
    }

    /// The selected entry.
    fn render_details(view: &EntryView, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let card = Self::render_card(view, window, cx);
        let skills = render_skills(&view.card, Theme::get(cx));
        let minions = render_minions(view, cx);
        let (skills_first, skills_last) = if are_skills_last(&view.card) {
            (None, skills)
        } else {
            (skills, None)
        };
        // Affixes (two columns) and wide level tables need the whole width below the card.
        let full_width = |section: &DetailSection| match &section.body {
            SectionBody::Affixes { .. } | SectionBody::Modifiers { .. } => true,
            SectionBody::GemLevels(tables) => is_wide_level_tables(tables),
            _ => false,
        };
        let beside = view.sections.iter().position(full_width);
        let beside = beside.unwrap_or(view.sections.len());
        let column = |indexes: std::ops::Range<usize>| {
            let sections = view.sections.iter().enumerate();
            let sections = sections.skip(indexes.start).take(indexes.len());
            div().flex().flex_col().gap(px(20.)).min_w_0().children(
                sections.map(|(index, section)| Self::render_section(view, index, section, cx)),
            )
        };
        let row = div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(24.))
            .child(
                div()
                    .flex_none()
                    .max_w_full()
                    .debug_selector(|| "database-card".to_owned())
                    .child(card),
            )
            .children(skills_first)
            .when(beside > 0 || minions.is_some(), |row| {
                row.child(
                    div()
                        .flex_1()
                        .min_w(px(SECTIONS_MIN_PX))
                        .flex()
                        .flex_col()
                        .gap(px(20.))
                        .children(minions)
                        .child(column(0..beside)),
                )
            })
            .children(skills_last);
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(row)
            .child(column(beside..view.sections.len()))
            .children(view.wiki.as_ref().map(|wiki| wiki.render(cx)))
            .into_any_element()
    }

    /// The right side: the selected entry.
    fn render_entry(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let body = match &self.details.state {
            DetailsState::Ready(view) => Self::render_details(view, window, cx),
            DetailsState::Failed(error) => {
                error_banner(format!("Couldn't show this entry: {error}")).into_any_element()
            }
            DetailsState::Empty => div().into_any_element(),
        };
        // The odds stay in view while the player goes through the modifiers.
        let odds = match &self.details.state {
            DetailsState::Ready(view) => {
                let odds = view.odds.as_ref();
                odds.and_then(|odds| odds.render(&view.sections, cx))
            }
            _ => None,
        };
        let scroll = &self.details.scroll;
        let entry = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .scroll_area("database-details", ScrollAxes::Vertical, scroll)
                    .debug_selector(|| "database-details".to_owned())
                    .size_full()
                    .child(div().flex().flex_col().gap(px(12.)).pr(px(12.)).child(body)),
            )
            .child(
                Scrollbar::vertical("database-details-y", scroll)
                    .overlay()
                    .auto_hide(),
            );
        div()
            .flex()
            .flex_1()
            .flex_col()
            .gap(px(12.))
            .min_w_0()
            .min_h_0()
            .children(odds)
            .child(entry)
            .into_any_element()
    }

    /// Why no entries show.
    fn render_notice(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let game = self.shown.game;
        let label = game_label(game);
        let session = self.session.read(cx);
        match &self.shown.catalog {
            Catalog::Ready(_) => None,
            Catalog::Loading(None)
                if !session.is_loading_startup() && !session.is_data_loaded(game) =>
            {
                let text = format!("{label} game data isn't loaded. All builds shows the reason.");
                Some(error_banner(text).into_any_element())
            }
            Catalog::Loading(_) => Some(muted("Loading...", cx).into_any_element()),
            Catalog::Failed(error) => {
                let text = format!("Couldn't load the {label} database: {error}");
                Some(error_banner(text).into_any_element())
            }
        }
    }
}

/// An element that keeps `width` at the width of its parent.
pub(super) fn width_probe(
    width: &Rc<Cell<Pixels>>,
    cx: &Context<DatabasePage>,
) -> impl IntoElement + use<> {
    let width = Rc::clone(width);
    let page = cx.entity().downgrade();
    bounds_probe(move |bounds, cx| {
        if width.replace(bounds.size.width) != bounds.size.width {
            // A notification during the paint does not draw another frame.
            let page = page.clone();
            cx.spawn(async move |cx| page.update(cx, |_, cx| cx.notify()))
                .detach_and_log_err(cx);
        }
    })
}

impl Render for DatabasePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = if let Some(notice) = self.render_notice(cx) {
            notice
        } else if self.shown.place.category.is_none() {
            self.render_overview(window, cx)
        } else {
            div()
                .flex()
                .flex_1()
                .gap(px(24.))
                .min_h_0()
                .child(self.render_list(cx))
                .child(self.render_entry(window, cx))
                .into_any_element()
        };
        let probe = width_probe(&self.page_width, cx);
        let search = div()
            .flex_none()
            .w_full()
            .max_w(px(SEARCH_MAX_PX))
            .child(self.search.clone());
        div()
            .key_context(CONTEXT)
            .debug_selector(|| "database-page".to_owned())
            .on_action(cx.listener(|this, _: &SelectPreviousEntry, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNextEntry, _, cx| this.step(1, cx)))
            .relative()
            .flex()
            .flex_1()
            .gap(px(16.))
            .min_w_0()
            .min_h_0()
            .p(px(16.))
            .child(probe)
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .gap(px(12.))
                    .min_w_0()
                    .min_h_0()
                    .child(search)
                    .child(body),
            )
    }
}
