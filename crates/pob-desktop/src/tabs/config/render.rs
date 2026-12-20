//! Drawing of the tab: the config set, the search row, and the sections in their columns.

use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, deferred, div, prelude::*, px, relative,
};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};
use pob_session::views::config_tab::layout::{SECTION_GAP, SECTION_WIDTH};
use pob_session::views::config_tab::tooltip::{TooltipLine, TooltipTone};
use rubigo::{Button, Checkbox, FocusableRow, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::ConfigTab;
use super::catalog::Catalog;
use super::row::{OptionModel, RowModel, SectionModel, section_models, tooltip_lines};
use crate::widgets::colors;
use crate::widgets::context_menu::object_menu;
use crate::widgets::form::muted;

/// Padding of the tab.
const PANEL_PADDING: f32 = 16.;
/// Gap between the rows of the tab.
const PANEL_GAP: f32 = 12.;
/// Gap between the columns of sections.
const COLUMN_GAP: f32 = 10.;
/// Padding of a section box.
const SECTION_PADDING_X: f32 = 12.;
const SECTION_PADDING_Y: f32 = 8.;
/// Gap between the label and the control of a row.
const ROW_GAP: f32 = 8.;
/// Width of the rows: the section without its border and padding.
const ROW_WIDTH: f32 = SECTION_WIDTH - 2. - 2. * SECTION_PADDING_X;
/// Width of the label column (2fr of the row).
const LABEL_WIDTH: f32 = (ROW_WIDTH - ROW_GAP) * 2. / 3.;
/// Width of the control column (1fr of the row).
const CONTROL_WIDTH: f32 = ROW_WIDTH - ROW_GAP - LABEL_WIDTH;
/// Width of the search field.
const SEARCH_WIDTH: f32 = 360.;
/// Least width of an option tooltip (18rem).
pub(super) const TOOLTIP_MIN_WIDTH: f32 = 288.;
/// Text size of an option tooltip (0.85rem).
pub(super) const TOOLTIP_TEXT_SIZE: f32 = 13.6;

/// The notice of the catalog, if any.
fn notice(catalog: &Catalog) -> Option<String> {
    match catalog {
        Catalog::Unloaded => Some("Config options require game data.".to_owned()),
        Catalog::Loading { .. } => Some("Loading config options...".to_owned()),
        Catalog::Failed(error) => Some(format!("Could not load config options: {error}")),
        Catalog::Ready(sections) if sections.is_empty() => {
            Some("No config options found.".to_owned())
        }
        Catalog::Ready(_) => None,
    }
}

/// The color of a label: green when a source grants the condition, red when invalid.
fn label_color(option: &OptionModel, normal: Hsla) -> Hsla {
    if option.invalid {
        colors::danger()
    } else if option.active_source {
        colors::ok()
    } else {
        normal
    }
}

/// A frame around a control whose value is not the default (red when invalid). It takes no
/// space, as a CSS outline.
fn changed_outline(option: &OptionModel, theme: &Theme) -> Option<Div> {
    option.value.changed.then(|| {
        let color = if option.invalid {
            colors::danger()
        } else {
            theme.colors.accent
        };
        div()
            .absolute()
            .inset(px(-1.))
            .border_1()
            .border_color(color)
    })
}

fn tooltip_line(line: &TooltipLine, theme: &Theme) -> Div {
    let color = match line.tone {
        TooltipTone::Plain => theme.colors.text,
        TooltipTone::Tip => colors::ok(),
        TooltipTone::Danger => colors::danger(),
    };
    div().text_color(color).child(line.text.clone())
}

/// The help of an option below its row (`.config-option-tooltip`).
pub(crate) fn option_tooltip(lines: &[TooltipLine], theme: &Theme) -> Div {
    div()
        .absolute()
        .min_w(px(TOOLTIP_MIN_WIDTH))
        .px(px(9.6))
        .py(px(6.4))
        .bg(theme.colors.surface)
        .border_1()
        .border_color(theme.colors.border_strong)
        .text_size(px(TOOLTIP_TEXT_SIZE))
        .line_height(relative(theme.text.line_height))
        .children(lines.iter().map(|line| tooltip_line(line, theme)))
}

/// The frame of a section: its border, its padding, and its summary line.
fn section_frame(id: SharedString, name: &str, theme: &Theme) -> (Div, gpui::Stateful<Div>) {
    let frame = div()
        .relative()
        .w(px(SECTION_WIDTH))
        .px(px(SECTION_PADDING_X))
        .py(px(SECTION_PADDING_Y))
        .border_1()
        .border_color(colors::border());
    let summary = div()
        .id(id)
        .focusable_row(theme)
        .cursor_pointer()
        .text_color(theme.colors.accent)
        .child(name.to_owned());
    (frame, summary)
}

impl ConfigTab {
    fn render_search_row(&self, cx: &mut Context<Self>) -> Div {
        let searching = !self.search.read(cx).text().is_empty();
        let label = if self.show_all {
            "Hide Ineligible Configurations"
        } else {
            "Show All Configurations"
        };
        div()
            .flex()
            .items_end()
            .gap(px(PANEL_GAP))
            .child(
                div()
                    .relative()
                    .w(px(SEARCH_WIDTH))
                    .child(self.search.clone())
                    .when(searching, |field| {
                        field.child(
                            div()
                                .debug_selector(|| "config-search-clear".to_owned())
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .right_0()
                                .child(Button::new("config-search-clear", "×").on_click(
                                    cx.listener(|tab, _, window, cx| tab.clear_search(window, cx)),
                                )),
                        )
                    }),
            )
            .child(
                div().debug_selector(|| "config-show-all".to_owned()).child(
                    Button::new("config-show-all", label)
                        .on_click(cx.listener(|tab, _, _, cx| tab.toggle_show_all(cx))),
                ),
            )
    }

    fn render_tooltip(&self, option: &OptionModel, cx: &Context<Self>) -> Option<AnyElement> {
        let id = &option.option.id;
        if !self.hover.shows(id) {
            return None;
        }
        let build = self.session.read(cx).build()?;
        let theme = Theme::get(cx);
        let lines = tooltip_lines(option, self.hover.pointed(id), build);
        let diff = self.preview.read(cx).diff(option.diff_heading(), cx);
        if lines.is_empty() && diff.is_none() {
            return None;
        }
        let tooltip = option_tooltip(&lines, theme).children(diff);
        // An open list covers the space below the row.
        let tooltip = if self.hover.list_open(id) {
            tooltip.top_0().left(px(ROW_WIDTH + 8.))
        } else {
            tooltip.top_full().left_0()
        };
        Some(
            deferred(tooltip.debug_selector(|| "config-option-tooltip".to_owned()))
                .with_priority(rubigo::layers::TOOLTIP)
                .into_any_element(),
        )
    }

    fn render_check(option: &OptionModel, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let id = option.option.id.clone();
        let checked = option.shown == "true";
        let debug_id = id.clone();
        let toggle = {
            let (tab, id) = (cx.weak_entity(), id.clone());
            move |checked: bool, cx: &mut gpui::App| {
                let _ = tab.update(cx, |tab, cx| {
                    tab.apply(&id, Some(&ConfigOptionValue::Bool(checked)), cx);
                });
            }
        };
        let label_toggle = toggle.clone();
        div()
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .child(
                div()
                    .id(SharedString::from(format!("config-check-label-{id}")))
                    .w(px(LABEL_WIDTH))
                    .text_right()
                    .cursor_pointer()
                    .text_color(label_color(option, theme.colors.text))
                    .on_click(move |_, _, cx| label_toggle(!checked, cx))
                    .child(option.option.label.clone()),
            )
            .child(
                div()
                    .debug_selector(|| format!("config-check-{debug_id}"))
                    .relative()
                    .size(theme.space.checkbox)
                    .child(
                        Checkbox::new(
                            SharedString::from(format!("config-check-{id}")),
                            "",
                            checked,
                        )
                        .aria_label(option.option.label.clone())
                        .on_change(move |checked, _, cx| toggle(*checked, cx)),
                    )
                    .children(changed_outline(option, theme)),
            )
            .into_any_element()
    }

    fn render_field(&self, option: &OptionModel, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let control = self
            .controls
            .get(&option.option.id)
            .map(super::option::OptionControl::element);
        let id = option.option.id.clone();
        div()
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .child(
                div()
                    .w(px(LABEL_WIDTH))
                    .text_right()
                    .text_color(label_color(option, theme.colors.text_muted))
                    .child(option.option.label.clone()),
            )
            .child(
                div()
                    .debug_selector(|| format!("config-control-{id}"))
                    .relative()
                    .w(px(CONTROL_WIDTH))
                    .children(control)
                    .children(changed_outline(option, theme)),
            )
            .into_any_element()
    }

    fn render_option(&self, option: &OptionModel, cx: &Context<Self>) -> AnyElement {
        let id = option.option.id.clone();
        let control = if option.option.kind == ConfigOptionKind::Check {
            Self::render_check(option, cx)
        } else {
            self.render_field(option, cx)
        };
        let tab = cx.entity().downgrade();
        let menu_id = id.clone();
        let row = div()
            .id(SharedString::from(format!("config-option-{id}")))
            .debug_selector(|| format!("config-option-{id}"))
            .relative()
            .py(px(3.2))
            .when_some(self.row_focus.get(&id), |row, focus| {
                row.track_focus(&focus.handle)
            })
            .on_hover(cx.listener(move |tab, hovered: &bool, _, cx| {
                tab.set_hovered(&id, *hovered, cx);
            }))
            .child(control)
            .children(self.render_tooltip(option, cx));
        let menu_key = SharedString::from(format!("config-menu-{menu_id}"));
        object_menu(menu_key, row, move |_, cx| {
            tab.update(cx, |tab, cx| tab.option_menu(&menu_id, cx))
                .unwrap_or_default()
        })
        .into_any_element()
    }

    fn render_section(&self, section: &SectionModel, open: bool, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let name = section.name.clone();
        let (frame, summary) = section_frame(
            SharedString::from(format!("config-section-{name}")),
            &section.name,
            theme,
        );
        let summary = summary
            .debug_selector(|| format!("config-section-{name}"))
            .on_click(cx.listener(move |tab, _, _, cx| tab.toggle_section(&name, cx)));
        let body: Vec<AnyElement> = if !open {
            Vec::new()
        } else if section.is_custom() {
            vec![self.custom.clone().into_any_element()]
        } else {
            section
                .rows
                .iter()
                .map(|row| match row {
                    RowModel::Heading(label) => div()
                        .mt(px(6.4))
                        .mb(px(1.6))
                        .font_weight(FontWeight::BOLD)
                        .child(label.clone())
                        .into_any_element(),
                    RowModel::Option(option) => self.render_option(option, cx),
                })
                .collect()
        };
        frame
            .child(
                self.layout
                    .measure_section(&section.name, cx, |tab| &mut tab.layout),
            )
            .child(summary)
            .children(body)
    }

    fn render_catalog(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let sections = self.catalog.sections()?;
        let query = self.query(cx);
        let frame = {
            let session = self.session.read(cx);
            let build = session
                .build()
                .filter(|build| Some(build.game) == self.catalog_game)?;
            section_models(&sections, build, &query, self.show_all)
        };
        for option in frame.iter().flat_map(|section| &section.rows) {
            if let RowModel::Option(option) = option {
                self.sync_row_focus(&option.option.id, window, cx);
                if option.option.kind != ConfigOptionKind::Check {
                    self.sync_control(option, window, cx);
                }
            }
        }
        self.frame = frame;
        let searching = !query.is_empty();
        let columns = self.layout.columns(
            self.frame
                .iter()
                .map(|section| (section.column, section.name.as_str())),
        );
        Some(
            div()
                .relative()
                .flex()
                .items_start()
                .gap(px(COLUMN_GAP))
                .child(
                    self.layout
                        .measure_grid(&self.scroll, cx, |tab| &mut tab.layout),
                )
                .children(columns.into_iter().map(|column| {
                    div().flex().flex_col().gap(px(SECTION_GAP)).children(
                        column.into_iter().filter_map(|index| {
                            let section = self.frame.get(index)?;
                            let open = self.is_open(&section.name, searching);
                            Some(self.render_section(section, open, cx))
                        }),
                    )
                })),
        )
    }
}

impl Render for ConfigTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let (size, line_height) = (theme.text.size, theme.text.line_height);
        let notice = notice(&self.catalog);
        let catalog = self.render_catalog(window, cx);
        div()
            .id("config-tab")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .text_size(size)
            .line_height(relative(line_height))
            .child(self.layout.measure_view(cx, |tab| &mut tab.layout))
            .child(
                div()
                    .scroll_area("config-tab-scroll", ScrollAxes::Vertical, &self.scroll)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(PANEL_GAP))
                    .p(px(PANEL_PADDING))
                    .child(self.selector.clone())
                    .children(notice.map(|notice| muted(notice, cx)))
                    .when(catalog.is_some(), |panel| {
                        panel.child(self.render_search_row(cx))
                    })
                    .children(catalog),
            )
            .child(
                Scrollbar::vertical("config-tab-scrollbar", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
    }
}
