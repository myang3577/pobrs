//! Drawing of the tab: the search and the config set, the strip of the changed options, and the
//! panels of options in their columns.

pub(super) mod art;
mod entry;
mod icon;
mod sets;
mod strip;
pub(crate) mod tooltip;

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div, prelude::*, px, relative,
};
use pob_data_gen::game_data::ConfigOptionKind;
use rubigo::{Button, IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::catalog::Catalog;
use super::page::columns::{GAP, TILES};
use super::page::{Block, Group, Page};
use super::subject::Subject;
use super::{ConfigTab, ToggleShowAllOptions};
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::form::muted;

/// Padding of the tab.
const PAGE_PADDING: f32 = 16.;
/// Gap between the tiles of a panel.
const TILE_GAP: f32 = 7.;
/// Width of the search field.
const SEARCH_WIDTH: f32 = 260.;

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

impl ConfigTab {
    fn render_search(&self, cx: &Context<Self>) -> Div {
        let searching = !self.search.read(cx).text().is_empty();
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
                        .child(
                            Button::new("config-search-clear", "Clear the search")
                                .icon_only(IconName::X)
                                .on_click(cx.listener(|tab, _, window, cx| {
                                    tab.clear_search(window, cx);
                                })),
                        ),
                )
            })
    }

    fn render_top_row(&self, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(GAP))
            .child(self.render_search(cx))
            .children(self.render_set_select(cx))
            .child(div().flex_1())
            .child(
                div().debug_selector(|| "config-show-all".to_owned()).child(
                    Button::new("config-show-all", "Show all options")
                        .icon(IconName::Layers)
                        .pressed(self.show_all)
                        .tooltip("Show the options that the build does not use")
                        .on_click(cx.listener(|tab, _, window, cx| {
                            tab.toggle_show_all_options(&ToggleShowAllOptions, window, cx);
                        })),
                ),
            )
            .child(Self::render_more_menu(cx))
    }

    fn render_block(&self, block: &Block, subject: Subject, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(TILE_GAP))
            .children(block.heading.as_ref().map(|heading| {
                div()
                    .text_size(theme.text.compact)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_muted)
                    .child(heading.trim_end_matches(':').to_owned())
            }))
            .when(!block.tiles.is_empty(), |blocks| {
                blocks.child(
                    div()
                        .grid()
                        .grid_cols(u16::try_from(TILES).unwrap_or(1))
                        .gap(px(TILE_GAP))
                        .children(
                            block
                                .tiles
                                .iter()
                                .map(|entry| self.render_tile(entry, subject, cx)),
                        ),
                )
            })
            .when(!block.rows.is_empty(), |blocks| {
                blocks.child(
                    div().flex().flex_col().gap(px(4.)).children(
                        block
                            .rows
                            .iter()
                            .map(|entry| self.render_row(entry, subject, cx)),
                    ),
                )
            })
    }

    fn render_group(&self, group: &Group, open: bool, cx: &Context<Self>) -> Panel {
        let subject = group.subject;
        let title = subject.title();
        let (icon, action) = if open {
            (IconName::ChevronDown, "Hide the options")
        } else {
            (IconName::ChevronRight, "Show the options")
        };
        let toggle = div()
            .debug_selector(move || format!("config-section-{title}"))
            .child(
                Button::new(
                    SharedString::from(format!("config-section-{title}")),
                    action,
                )
                .icon_only(icon)
                .aria_label(format!("{action} of {title}"))
                .compact()
                .on_click(cx.listener(move |tab, _, _, cx| tab.toggle_group(subject, cx))),
            );
        Panel::new(title)
            .icon(subject.icon(), subject.color())
            .action(toggle)
            .when(open, |panel| {
                let body: Vec<AnyElement> = if subject == Subject::CustomModifiers {
                    vec![self.custom.clone().into_any_element()]
                } else {
                    group
                        .blocks
                        .iter()
                        .map(|block| self.render_block(block, subject, cx).into_any_element())
                        .collect()
                };
                panel.child(div().flex().flex_col().gap(px(GAP)).children(body))
            })
    }

    /// Brings the page and the controls up to date with the build. Returns whether there is a
    /// page.
    fn sync_page(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(sections) = self.catalog.sections() else {
            return false;
        };
        let session = self.session.read(cx);
        let Some(build) = session
            .build()
            .filter(|build| Some(build.game) == self.catalog_game)
        else {
            return false;
        };
        let page = Page::new(&sections, build, query, self.show_all);
        self.unfiltered =
            (!query.is_empty()).then(|| Page::new(&sections, build, "", self.show_all));
        for (_, entry) in page.entries() {
            self.sync_row_focus(&entry.option.option.id, window, cx);
            if entry.option.option.kind != ConfigOptionKind::Check {
                self.sync_control(&entry.option, false, window, cx);
            }
            if let Some(count) = &entry.count {
                self.sync_row_focus(&count.option.id, window, cx);
                self.sync_control(count, true, window, cx);
            }
        }
        self.page = page;
        self.sync_art(cx);
        self.queue_effects(window, cx);
        true
    }

    fn render_panels(&mut self, searching: bool, cx: &Context<Self>) -> Div {
        let columns = self.columns.place(&self.page.groups);
        let tab = cx.weak_entity();
        div()
            .relative()
            .flex()
            .items_start()
            .gap(px(GAP))
            .child(bounds_probe(move |bounds, cx| {
                let tab = tab.clone();
                cx.defer(move |cx| {
                    let _ = tab.update(cx, |tab, cx| {
                        if tab.columns.set_width(bounds.size.width) {
                            cx.notify();
                        }
                    });
                });
            }))
            .children(columns.into_iter().map(|column| {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(GAP))
                    .children(column.into_iter().map(|index| {
                        let group = &self.page.groups[index];
                        let open = searching || !self.collapsed.contains(&group.subject);
                        self.render_group(group, open, cx)
                    }))
            }))
    }
}

impl Render for ConfigTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let (size, line_height) = (theme.text.size, theme.text.line_height);
        let notice = notice(&self.catalog);
        let query = self.query(cx);
        let content: Vec<AnyElement> = if self.sync_page(&query, window, cx) {
            vec![
                self.render_top_row(cx).into_any_element(),
                self.render_strip(self.whole_page(), cx).into_any_element(),
                self.render_panels(!query.is_empty(), cx).into_any_element(),
            ]
        } else {
            Vec::new()
        };
        div()
            .id("config-tab")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .bg(Theme::get(cx).colors.background)
            .text_size(size)
            .line_height(relative(line_height))
            .child(
                div()
                    .scroll_area("config-tab-scroll", ScrollAxes::Vertical, &self.scroll)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(GAP))
                    .p(px(PAGE_PADDING))
                    .children(content)
                    .children(notice.map(|notice| muted(notice, cx))),
            )
            .child(
                Scrollbar::vertical("config-tab-scrollbar", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
    }
}
