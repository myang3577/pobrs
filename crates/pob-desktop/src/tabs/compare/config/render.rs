//! Drawing of the Config view: the header in 2 rows, the names of both builds, and the section
//! boxes in their columns with the controls of both builds.

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, deferred, div, prelude::*, px, relative,
};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};
use pob_session::views::compare::config::SECTION_WIDTH;
use pob_session::views::compare::primary_label;
use rubigo::{Button, Checkbox, Theme};

use super::CompareConfig;
use super::frame::{RowFrame, SectionFrame, Side, section_frames};
use crate::tabs::config::option::OptionControl;
use crate::tabs::config::render::tooltip::option_tooltip;
use crate::tabs::config::row::tooltip_lines;
use crate::widgets::colors;
use crate::widgets::context_menu::object_menu;
use crate::widgets::form::{FIELD_WIDTH, PARAGRAPH_MARGIN, muted};

/// Gap between the rows of the header (0.3rem) and between its columns (0.6rem).
const HEADER_ROW_GAP: f32 = 4.8;
const HEADER_COLUMN_GAP: f32 = 9.6;
/// Height of a cell of the header, the height of a button.
const HEADER_CELL_HEIGHT: f32 = 28.;
/// Gap between the names of the builds (2rem).
const HEADS_GAP: f32 = 32.;
/// Gap between the columns of sections.
const COLUMN_GAP: f32 = 10.;
/// Padding of a section box (0.5rem 0.75rem).
const SECTION_PADDING_X: f32 = 12.;
const SECTION_PADDING_Y: f32 = 8.;
/// Width of the control of each build (10rem).
const CONTROL_WIDTH: f32 = 160.;
/// Gap between the cells of a row (0.5rem).
const CELL_GAP: f32 = 8.;
/// Width of the bar that marks a row that differs.
const DIFF_BAR: f32 = 2.;

/// A cell of the header, as tall as a button.
fn header_cell(child: impl IntoElement) -> Div {
    div()
        .h(px(HEADER_CELL_HEIGHT))
        .flex()
        .items_center()
        .child(child)
}

impl CompareConfig {
    fn render_header(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let toggle = if self.show_all {
            "Hide Ineligible Configurations"
        } else {
            "Show All Configurations"
        };
        let config_set = div()
            .flex()
            .items_center()
            .gap(px(4.9))
            .text_size(theme.text.compact)
            .child(
                div()
                    .text_color(theme.colors.text_muted)
                    .child("Config set:"),
            )
            .child(
                div()
                    .min_w(px(140.))
                    .child(self.selector.read(cx).select().clone()),
            );
        let column = || div().flex().flex_col().gap(px(HEADER_ROW_GAP));
        div()
            .flex()
            .gap(px(HEADER_COLUMN_GAP))
            .child(column().child(header_cell(config_set)).child(header_cell(
                div().w(px(FIELD_WIDTH)).child(self.search.clone()),
            )))
            .child(
                column()
                    .child(header_cell(
                        div()
                            .debug_selector(|| "compare-config-copy".to_owned())
                            .child(
                                Button::new(
                                    "compare-config-copy",
                                    "Copy Config from Compare Build",
                                )
                                .on_click(cx.listener(|view, _, _, cx| view.copy_config(cx))),
                            ),
                    ))
                    .child(header_cell(
                        div()
                            .debug_selector(|| "compare-config-show-all".to_owned())
                            .child(
                                Button::new("compare-config-show-all", toggle).on_click(
                                    cx.listener(|view, _, _, cx| view.toggle_show_all(cx)),
                                ),
                            ),
                    )),
            )
    }

    fn render_heads(&self, cx: &Context<Self>) -> Div {
        let model = self.model.read(cx);
        let primary = model
            .session()
            .read(cx)
            .build()
            .map_or_default(primary_label);
        let compared = model.active_label().unwrap_or_default().to_owned();
        div()
            .my(px(PARAGRAPH_MARGIN))
            .flex()
            .justify_end()
            .gap(px(HEADS_GAP))
            .child(primary)
            .child(compared)
    }

    fn render_check(row: &RowFrame, side: Side, cx: &Context<Self>) -> AnyElement {
        let option = row.side(side);
        let id = option.option.id.clone();
        let checked = option.shown == "true";
        let view = cx.weak_entity();
        let selector = format!("compare-config-check-{}-{id}", side.slug());
        div()
            .debug_selector(move || selector)
            .size(Theme::get(cx).space.checkbox)
            .child(
                Checkbox::new(
                    SharedString::from(format!("compare-config-check-{}-{id}", side.slug())),
                    "",
                    checked,
                )
                .aria_label(side.name())
                .on_change(move |checked, _, cx| {
                    let _ = view.update(cx, |view, cx| {
                        view.apply(side, &id, Some(&ConfigOptionValue::Bool(*checked)), cx);
                    });
                }),
            )
            .into_any_element()
    }

    fn render_cell(&self, row: &RowFrame, side: Side, cx: &Context<Self>) -> Div {
        let control = if row.primary.option.kind == ConfigOptionKind::Check {
            Some(Self::render_check(row, side, cx))
        } else {
            self.controls
                .get(&(side, row.id().to_owned()))
                .map(|control| control.element().into_any_element())
        };
        let selector = format!("compare-config-control-{}-{}", side.slug(), row.id());
        div()
            .debug_selector(move || selector)
            .w(px(CONTROL_WIDTH))
            .flex_none()
            .flex()
            .items_center()
            .children(control)
    }

    fn render_tooltip(&self, row: &RowFrame, cx: &Context<Self>) -> Option<AnyElement> {
        if self.hovered.as_deref() != Some(row.id()) {
            return None;
        }
        let build = self.model.read(cx).session().read(cx).build()?;
        let lines = tooltip_lines(&row.primary, None, build);
        if lines.is_empty() {
            return None;
        }
        let tooltip = option_tooltip(&lines, Theme::get(cx))
            .top_full()
            .left_0()
            .debug_selector(|| "compare-config-tooltip".to_owned());
        Some(
            deferred(tooltip)
                .with_priority(rubigo::layers::TOOLTIP)
                .into_any_element(),
        )
    }

    fn render_row(&self, row: &RowFrame, cx: &Context<Self>) -> AnyElement {
        let id = row.id().to_owned();
        let selector = format!("compare-config-row-{id}");
        let differs = format!("compare-config-differs-{id}");
        let marked = row.differs.then(|| {
            div()
                .debug_selector(move || differs)
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(px(DIFF_BAR))
                .bg(colors::warn())
        });
        let (view, menu_id) = (cx.entity().downgrade(), id.clone());
        let el = div()
            .id(SharedString::from(format!("compare-config-row-{id}")))
            .debug_selector(move || selector)
            .relative()
            .when_some(self.row_focus.get(&id), |row, focus| {
                row.track_focus(&focus.handle)
            })
            .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
                view.set_hovered(&id, *hovered, cx);
            }))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(CELL_GAP))
                    .when(row.differs, |cells| cells.bg(colors::panel_raised()))
                    .children(marked)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(row.primary.option.label.clone()),
                    )
                    .children(Side::BOTH.map(|side| self.render_cell(row, side, cx))),
            )
            .children(self.render_tooltip(row, cx));
        let key = SharedString::from(format!("compare-config-menu-{menu_id}"));
        object_menu(key, el, move |_, cx| {
            view.update(cx, |view, cx| view.option_menu(&menu_id, cx))
                .unwrap_or_default()
        })
        .into_any_element()
    }

    fn render_section(&self, section: &SectionFrame, cx: &Context<Self>) -> Div {
        let selector = format!("compare-config-section-{}", section.name);
        div()
            .debug_selector(move || selector)
            .relative()
            .w(px(SECTION_WIDTH))
            .px(px(SECTION_PADDING_X))
            .py(px(SECTION_PADDING_Y))
            .border_1()
            .border_color(colors::border())
            .flex()
            .flex_col()
            .child(
                self.layout
                    .measure_section(&section.name, cx, |view| &mut view.layout),
            )
            .child(
                div()
                    .w_full()
                    .mb(px(4.8))
                    .font_weight(FontWeight::BOLD)
                    .child(section.title.clone()),
            )
            .children(section.rows.iter().map(|row| self.render_row(row, cx)))
    }

    /// Brings the frame and the controls of its rows up to date with both builds.
    fn sync_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sections) = self.catalog.sections() else {
            self.frame.clear();
            return;
        };
        let query = self.search.read(cx).text().to_string();
        let frame = {
            let model = self.model.read(cx);
            let (Some(primary), Some(compared)) =
                (model.session().read(cx).build(), model.compared())
            else {
                self.frame.clear();
                return;
            };
            section_frames(&sections, primary, compared, &query, self.show_all)
        };
        for row in frame.iter().flat_map(|section| &section.rows) {
            self.sync_row(row, window, cx);
        }
        self.frame = frame;
    }

    fn sync_row(&mut self, row: &RowFrame, window: &mut Window, cx: &mut Context<Self>) {
        let id = row.id().to_owned();
        if !self.row_focus.contains_key(&id) {
            let owned = id.clone();
            let focus = super::FocusWithin::new(window, cx, move |view: &mut Self, focused, cx| {
                view.set_hovered(&owned, focused, cx);
            });
            self.row_focus.insert(id.clone(), focus);
        }
        if row.primary.option.kind == ConfigOptionKind::Check {
            return;
        }
        for side in Side::BOTH {
            let option = row.side(side);
            let key = (side, id.clone());
            if !self.controls.contains_key(&key) {
                let owned = id.clone();
                let control = OptionControl::new(
                    option,
                    SharedString::from(format!("compare-config-{}-{id}", side.slug())),
                    side.name().into(),
                    false,
                    window,
                    cx,
                    move |view: &mut Self, input, cx| view.input(side, &owned, input, cx),
                );
                self.controls.insert(key.clone(), control);
            }
            if let Some(control) = self.controls.get_mut(&key) {
                control.sync(option, cx);
            }
        }
    }

    fn render_sections(&self, cx: &Context<Self>) -> Div {
        let columns = self.layout.columns(
            self.frame
                .iter()
                .map(|section| (section.column, section.name.as_str())),
        );
        div()
            .relative()
            .flex()
            .items_start()
            .gap(px(COLUMN_GAP))
            .child(
                self.layout
                    .measure_grid(&self.scroll, cx, |view| &mut view.layout),
            )
            .children(columns.into_iter().map(|column| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(pob_session::views::compare::config::SECTION_GAP))
                    .children(column.into_iter().filter_map(|index| {
                        self.frame
                            .get(index)
                            .map(|section| self.render_section(section, cx))
                    }))
            }))
    }
}

impl Render for CompareConfig {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_frame(window, cx);
        let theme = Theme::get(cx);
        let empty = self.frame.is_empty();
        div()
            .id("compare-config")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .child(self.layout.measure_view(cx, |view| &mut view.layout))
            .child(
                div()
                    .id("compare-config-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(self.render_header(cx))
                    .child(self.render_heads(cx))
                    .child(self.render_sections(cx))
                    .when(empty, |view| {
                        view.child(muted("No configuration options to display.", cx))
                    }),
            )
    }
}
