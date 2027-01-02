//! The list of the categories at the left side of the page, in their groups.

use gpui::{Context, Div, FontWeight, Role, SharedString, Stateful, div, prelude::*, px};
use pob_format::localize_number;
use pob_session::database::{CategoryGroup, DatabaseCategory};
use rubigo::{FocusableRow, Icon, IconName, ScrollArea, ScrollAxes, Scrollbar, Theme};

use crate::app::rail::with_tooltip;
use crate::assets::row_icon::{Picture, RowIcon};
use crate::home::database::DatabasePage;
use crate::widgets::form::muted;

const WIDTH_PX: f32 = 188.;
/// A narrower page shows only the pictures of the categories.
const LABELS_MIN_PX: f32 = 1000.;
const ICONS_WIDTH_PX: f32 = 50.;
const ICON_PX: f32 = 26.;

impl DatabasePage {
    /// The overview and the categories, each with its number of matches while the user searches.
    pub(super) fn render_sidebar(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let has_labels = self.has_labels();
        let overview = entry("database-overview", "Overview", has_labels, cx)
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
            .when(has_labels, |row| row.child("Overview"));
        let groups = CategoryGroup::ALL.into_iter().map(|group| {
            let categories = group.categories(self.shown.game);
            div()
                .flex()
                .flex_col()
                .child(if has_labels {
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
                })
                .children(categories.map(|category| self.render_category(category, cx)))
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
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .pr(theme.space.sm)
                            .child(overview)
                            .children(groups),
                    ),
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
        let has_labels = self.has_labels();
        let rows = self.shown.rows_of(category);
        let icon = rows.map_or(RowIcon::None, |rows| rows.icon.clone());
        entry(
            &format!("database-category-{category:?}"),
            category.label(),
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
                .children(count.map(|count| muted(count, cx)))
        })
    }

    /// Whether the page is wide enough for the names of the categories.
    fn has_labels(&self) -> bool {
        self.page_width.get() >= px(LABELS_MIN_PX)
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
        row.aria_selected(is_shown)
            .when(is_shown, |row| row.bg(raised))
            .when(!is_shown, |row| row.hover(move |style| style.bg(raised)))
    }
}

/// An empty row of the sidebar. A row without a label has it as a tooltip.
fn entry(
    id: &str,
    label: &'static str,
    has_label: bool,
    cx: &Context<DatabasePage>,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let selector = id.to_owned();
    div()
        .id(SharedString::from(id.to_owned()))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(label)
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
