//! The scroll area of the Calcs tab: the search field at the top left and the cards in upstream's
//! columns (`CalcsTab:Draw`). The layout measures the cards and the area after each paint.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, Pixels, Size, Stateful, Window, div, prelude::*, px,
};
use pob_build::CalcSectionView;
use pob_session::views::calcs_tab::{
    CalcsLayout, LayoutCard, estimate_card_height, layout_calc_cards,
};
use rubigo::{FocusableRow, ScrollArea, ScrollAxes, ScrollKeys, Scrollbar, Theme};

use super::CalcsTab;
use super::card::{CardCells, CardContext, PopOut, StatProbe, render_section_card};
use super::inspection::Inspected;
use crate::widgets::breakdown::bounds_probe;

/// Id of the `View Skill Details` card in the layout.
const SKILL_SELECT_ID: &str = "SkillSelect";
const SKILL_SELECT_ROWS_ESTIMATE: usize = 10;
const SEARCH_WIDTH: f32 = 260.0;
const SEARCH_HEIGHT: f32 = 20.0;

/// The sizes that the last paint measured.
#[derive(Default)]
pub(super) struct GridMeasure {
    heights: Rc<RefCell<HashMap<String, f32>>>,
    viewport: Rc<Cell<Size<Pixels>>>,
}

fn estimated_height(section: &CalcSectionView) -> f32 {
    if section
        .sub_sections
        .first()
        .is_some_and(|sub| sub.collapsed)
    {
        return estimate_card_height(1, 0);
    }
    let rows = section
        .sub_sections
        .iter()
        .filter(|sub| !sub.collapsed)
        .map(|sub| sub.rows.len())
        .sum();
    estimate_card_height(section.sub_sections.len(), rows)
}

impl GridMeasure {
    fn layout(&self, details: Option<bool>, sections: &[&CalcSectionView]) -> CalcsLayout {
        let heights = self.heights.borrow();
        let measured = |id: &str| heights.get(id).copied();
        let mut cards = Vec::with_capacity(sections.len() + 1);
        if let Some(collapsed) = details {
            let rows = if collapsed {
                0
            } else {
                SKILL_SELECT_ROWS_ESTIMATE
            };
            cards.push(LayoutCard {
                id: SKILL_SELECT_ID.to_owned(),
                group: 1,
                width: 3,
                height: measured(SKILL_SELECT_ID).unwrap_or_else(|| estimate_card_height(1, rows)),
            });
        }
        cards.extend(sections.iter().map(|section| LayoutCard {
            id: section.id.clone(),
            group: section.group,
            width: section.width,
            height: measured(&section.id).unwrap_or_else(|| estimated_height(section)),
        }));
        let viewport = self.viewport.get();
        layout_calc_cards(
            &cards,
            f32::from(viewport.width),
            f32::from(viewport.height),
        )
    }

    /// A probe that keeps the height of the card `id` and repaints the tab when it changed.
    fn height_probe(&self, id: String, cx: &Context<CalcsTab>) -> impl IntoElement {
        let heights = Rc::clone(&self.heights);
        repaint_probe(cx, move |bounds| {
            let height = f32::from(bounds.size.height).ceil();
            let changed = height > 0.0 && heights.borrow().get(&id) != Some(&height);
            if changed {
                heights.borrow_mut().insert(id.clone(), height);
            }
            changed
        })
    }

    fn viewport_probe(&self, cx: &Context<CalcsTab>) -> impl IntoElement {
        let viewport = Rc::clone(&self.viewport);
        repaint_probe(cx, move |bounds| {
            viewport.replace(bounds.size) != bounds.size
        })
    }
}

/// A probe that repaints the tab when `changed` says that the new bounds change the layout.
fn repaint_probe(
    cx: &Context<CalcsTab>,
    changed: impl Fn(Bounds<Pixels>) -> bool + 'static,
) -> impl IntoElement {
    let tab = cx.entity().downgrade();
    bounds_probe(move |bounds, cx| {
        if changed(bounds) {
            let _ = tab.update(cx, |_, cx| cx.notify());
        }
    })
}

fn slot(x: f32, y: f32, width: f32) -> Div {
    div().absolute().left(px(x)).top(px(y)).w(px(width))
}

impl CalcsTab {
    fn render_search(&self, cx: &Context<Self>) -> Stateful<Div> {
        let theme = Theme::get(cx);
        let show_clear = self.search_hovered && !self.search.read(cx).text().is_empty();
        div()
            .id("calcs-search")
            .debug_selector(|| "calcs-search".to_owned())
            .absolute()
            .left(px(4.))
            .top(px(5.))
            .w(px(SEARCH_WIDTH))
            .h(px(SEARCH_HEIGHT))
            .flex()
            .items_center()
            .on_hover(cx.listener(|tab, hovered: &bool, _, cx| {
                tab.search_hovered = *hovered;
                cx.notify();
            }))
            .child(div().w_full().child(self.search.clone()))
            .when(show_clear, |search| {
                search.child(
                    div()
                        .id("calcs-search-clear")
                        .debug_selector(|| "calcs-search-clear".to_owned())
                        .role(gpui::Role::Button)
                        .aria_label("Clear search")
                        .absolute()
                        .right(px(2.))
                        .top(px(2.))
                        .size(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.52))
                        .text_color(theme.controls.button.text.normal)
                        .focusable_row(theme)
                        .cursor_pointer()
                        .hover(|style| style.text_color(gpui::white()))
                        .on_click(cx.listener(|tab, _, window, cx| tab.clear_search(window, cx)))
                        .child("x"),
                )
            })
    }

    const fn cells(&self) -> CardCells<'_, Self> {
        CardCells {
            focus: &self.focus,
            get: |tab| &mut tab.focus,
        }
    }

    fn pop_out(&self, section: &CalcSectionView) -> PopOut {
        let overlays = self.overlays.clone();
        let section = section.clone();
        let target = self
            .query
            .as_ref()
            .map_or_default(|query| query.target.clone());
        Rc::new(move |bounds, window, cx| {
            let (section, target) = (section.clone(), target.clone());
            overlays.update(cx, |overlays, cx| {
                overlays.open(section, bounds, target, window, cx);
            });
        })
    }

    fn render_cards(
        &self,
        inspected: &Inspected<'_>,
        details: Option<AnyElement>,
        cx: &Context<Self>,
    ) -> Div {
        let overlays = self.overlays.read(cx);
        let popped_out = overlays.popped_out();
        let collapse = overlays.collapse().clone();
        let sections: Vec<&CalcSectionView> = inspected
            .sections
            .iter()
            .filter(|section| !popped_out.contains(&section.id))
            .collect();
        let details_collapsed = details.as_ref().map(|_| self.details_collapsed(cx));
        let layout = self.grid.layout(details_collapsed, &sections);
        let search = self.search_query(cx);
        let flash_probe: Option<StatProbe> = self.scrolls_to_stat().then(|| {
            let tab = cx.entity().downgrade();
            Rc::new(move |bounds, cx: &mut App| {
                let _ = tab.update(cx, |tab, cx| tab.scroll_to_stat(bounds, cx));
            }) as StatProbe
        });
        let mut area = div()
            .relative()
            .w_full()
            .min_w(px(layout.total_width))
            .h(px(layout.total_height));
        if let (Some(details), Some(place)) = (details, layout.positions.get(SKILL_SELECT_ID)) {
            area = area.child(
                slot(place.x, place.y, place.width)
                    .child(details)
                    .child(self.grid.height_probe(SKILL_SELECT_ID.to_owned(), cx)),
            );
        }
        for section in sections {
            let Some(place) = layout.positions.get(&section.id) else {
                continue;
            };
            let context = CardContext {
                id_prefix: "grid",
                search: &search,
                in_overlay: false,
                overlays: &self.overlays,
                collapse: &collapse,
                pop_out: Some(self.pop_out(section)),
                flash: self.flashed_stat(),
                flash_probe: flash_probe.clone(),
            };
            let card = render_section_card(section, &context, self.cells(), cx);
            area = area.child(
                slot(place.x, place.y, place.width)
                    .child(card)
                    .child(self.grid.height_probe(section.id.clone(), cx)),
            );
        }
        area
    }

    pub(super) fn render_grid(&self, _: &mut Window, cx: &Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let cards = session.build().map(|build| {
            let inspected = self.inspection.inspected(self.query.as_ref(), build);
            let details = build.evaluated.then(|| {
                self.render_details(build, &inspected, cx)
                    .into_any_element()
            });
            self.render_cards(&inspected, details, cx)
        });
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .scroll_area("calcs-scroll", ScrollAxes::Both, &self.scroll)
                    .scroll_keys(&self.scroll_focus, &self.scroll)
                    .relative()
                    .size_full()
                    .child(self.grid.viewport_probe(cx))
                    .child(self.render_search(cx))
                    .children(cards),
            )
            .child(Scrollbar::vertical("calcs-scrollbar-y", &self.scroll).overlay())
            .child(Scrollbar::horizontal("calcs-scrollbar-x", &self.scroll).overlay())
    }
}
