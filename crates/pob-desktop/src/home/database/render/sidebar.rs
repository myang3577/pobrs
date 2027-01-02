//! The list of the categories at the left side of the page, in their groups.

use std::iter::once;

use gpui::{
    Context, Div, FontWeight, Role, SharedString, Stateful, accesskit::Toggled, div, prelude::*,
    px, relative,
};
use pob_core::Game;
use pob_format::localize_number;
use pob_session::database::{CategoryGroup, DatabaseCategory};
use rubigo::{FocusableRow, Icon, IconName, ScrollArea, ScrollAxes, Scrollbar, Theme};

use crate::app::rail::with_tooltip;
use crate::assets::row_icon::{Picture, RowIcon};
use crate::home::database::{Catalog, DatabasePage};
use crate::widgets::form::muted;

const WIDTH_PX: f32 = 188.;
/// A narrower page shows only the pictures of the categories.
const LABELS_MIN_PX: f32 = 1000.;
const ICONS_WIDTH_PX: f32 = 50.;
const ICON_PX: f32 = 26.;

/// A row of the sidebar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SidebarRow {
    Overview,
    /// The name of a group.
    Group(CategoryGroup),
    Category(DatabaseCategory),
}

fn sidebar_rows(game: Game) -> impl Iterator<Item = SidebarRow> {
    let groups = CategoryGroup::ALL.into_iter().flat_map(move |group| {
        let categories = group.categories(game).map(SidebarRow::Category);
        once(SidebarRow::Group(group)).chain(categories)
    });
    once(SidebarRow::Overview).chain(groups)
}

impl DatabasePage {
    /// Scrolls the sidebar to the category that shows.
    pub(in crate::home::database) fn show_in_sidebar(&self) {
        let shown = self.shown.place.category;
        let shown = shown.map_or(SidebarRow::Overview, SidebarRow::Category);
        let index = sidebar_rows(self.shown.game).position(|row| row == shown);
        if let Some(index) = index {
            self.sidebar_scroll.scroll_to_item(index);
        }
    }

    /// The overview and the categories, each with its number of matches while the user searches.
    pub(super) fn render_sidebar(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let has_labels = self.has_labels();
        let overview = || {
            entry("database-show-overview", "Overview".into(), has_labels, cx)
                .map(|row| self.mark(row, None, cx))
                .on_click(cx.listener(|this, _, window, cx| this.show_overview(window, cx)))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_center()
                        .w(px(ICON_PX))
                        .child(
                            Icon::new(IconName::LayoutDashboard)
                                .size(px(18.))
                                .color(theme.colors.text_muted),
                        ),
                )
                .when(has_labels, |row| row.child("Overview"))
                .into_any_element()
        };
        let header = |group: CategoryGroup| {
            if has_labels {
                muted(group.label(), cx)
                    .px(theme.space.sm)
                    .pt(theme.space.md)
                    .pb(theme.space.xs)
                    .text_size(theme.text.small)
                    .font_weight(FontWeight::SEMIBOLD)
            } else {
                div()
                    .my(theme.space.sm)
                    .border_t_1()
                    .border_color(theme.colors.hairline)
            }
            .flex_none()
            .into_any_element()
        };
        let rows = sidebar_rows(self.shown.game).map(|row| match row {
            SidebarRow::Overview => overview(),
            SidebarRow::Group(group) => header(group),
            SidebarRow::Category(category) => self.render_category(category, cx).into_any_element(),
        });
        let scroll = &self.sidebar_scroll;
        div()
            .relative()
            .flex_none()
            .w(px(if has_labels { WIDTH_PX } else { ICONS_WIDTH_PX }))
            .min_h_0()
            .child(
                div()
                    .scroll_area("database-sidebar", ScrollAxes::Vertical, scroll)
                    .size_full()
                    .flex()
                    .flex_col()
                    .pr(theme.space.sm)
                    .children(rows),
            )
            .child(
                Scrollbar::vertical("database-sidebar-y", scroll)
                    .overlay()
                    .auto_hide(),
            )
    }

    /// The row of `category`.
    fn render_category(&self, category: DatabaseCategory, cx: &Context<Self>) -> Stateful<Div> {
        let matches = self.matches.iter();
        let count = matches
            .filter(|(matched, _)| *matched == category)
            .map(|(_, matches)| localize_number(&matches.rows.len().to_string()))
            .next();
        let theme = Theme::get(cx);
        let has_labels = self.has_labels();
        let rows = self.shown.rows_of(category);
        let icon = rows.map_or(RowIcon::None, |rows| rows.icon.clone());
        let label = match &count {
            Some(count) => format!("{} ({count})", category.label()),
            None => category.label().to_owned(),
        };
        let count = count.map(|count| {
            let selector = move || format!("database-matches-{category:?}");
            muted(count, cx).debug_selector(selector)
        });
        entry(
            &format!("database-category-{category:?}"),
            label.into(),
            has_labels,
            cx,
        )
        .map(|row| self.mark(row, Some(category), cx))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.choose_category(category, window, cx);
        }))
        .child(Picture {
            icon,
            size: ICON_PX,
        })
        .when(has_labels, |row| {
            row.child(div().flex_1().min_w_0().child(category.label()))
        })
        .when(!has_labels, |row| {
            row.flex_col()
                .justify_center()
                .gap_0()
                .py(theme.space.xs)
                .text_size(theme.text.small)
                .line_height(relative(1.2))
        })
        .children(count)
    }

    /// Whether the names of the categories show. The pictures come with the entries.
    fn has_labels(&self) -> bool {
        let has_pictures = matches!(self.shown.catalog, Catalog::Ready(_));
        !has_pictures || self.page_width.get() >= px(LABELS_MIN_PX)
    }

    /// Marks `row` when the list of `category` shows. `None` is the overview.
    fn mark(
        &self,
        row: Stateful<Div>,
        category: Option<DatabaseCategory>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let raised = Theme::get(cx).colors.raised;
        let is_shown = self.shown.place.category == category;
        row.aria_toggled(Toggled::from(is_shown))
            .when(is_shown, |row| row.bg(raised))
            .when(!is_shown, |row| row.hover(move |style| style.bg(raised)))
    }
}

/// An empty row of the sidebar. A row without a label has it as a tooltip.
fn entry(
    id: &str,
    label: SharedString,
    has_label: bool,
    cx: &Context<DatabasePage>,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let selector = id.to_owned();
    div()
        .id(SharedString::from(id.to_owned()))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(label.clone())
        .focusable_row(theme)
        .flex()
        .flex_none()
        .items_center()
        .gap(theme.space.sm)
        .min_h(px(34.))
        .px(theme.space.sm)
        .rounded(theme.border.radius)
        .cursor_pointer()
        .when(!has_label, |row| with_tooltip(row, label))
}
