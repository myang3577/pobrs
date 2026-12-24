//! Layout of the Calcs tab: the search and the skill at the top, the list of the subjects at the
//! left, and the cards of the chosen subject at the right. While the search has text, the page
//! shows the matches of every subject.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, IntoElement, Pixels, Render, Window, div, prelude::*, px,
};
use pob_build::CalcSectionView;
use pob_format::search::SearchQuery;
use pob_session::views::calcs_tab::{
    CalcSubject, balanced_columns, card_rows, column_count, match_count,
};
use rubigo::{ScrollArea, ScrollAxes, ScrollKeys, Scrollbar, Theme};

use super::CalcsTab;
use super::card::{
    CardCells, CardContext, PopOut, StatProbe, card_frame, is_collapsed, render_section_card,
};
use super::inspection::InspectStatus;
use super::subjects::Content;
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::form::muted;

const PAGE_PADDING: f32 = 16.0;
const GAP: f32 = 12.0;
/// Most width of a card with rows of a label and a value, so that both stay near each other.
const MAX_COLUMN_WIDTH: f32 = 480.0;
/// Most width of a card with a table.
const MAX_TABLE_WIDTH: f32 = 1100.0;

/// The width of the card area at the last paint.
pub(super) type AreaWidth = Rc<Cell<Pixels>>;

impl CalcsTab {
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

    /// A probe that repaints the page when the width of the card area changes the columns.
    fn width_probe(&self, cx: &Context<Self>) -> impl IntoElement {
        let width = Rc::clone(&self.area_width);
        let tab = cx.entity().downgrade();
        bounds_probe(move |bounds, cx| {
            let columns = |width: Pixels| column_count(width.into(), GAP);
            let next = bounds.size.width - px(PAGE_PADDING);
            if columns(width.replace(next)) != columns(next) {
                let _ = tab.update(cx, |_, cx| cx.notify());
            }
        })
    }

    /// The cards of `sections`: the tables at the full width, then the other cards in columns.
    fn render_cards(
        &self,
        sections: &[&CalcSectionView],
        search: &SearchQuery,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let theme = Theme::get(cx);
        let collapse = self.overlays.read(cx).collapse();
        let flash_probe: Option<StatProbe> = self.scrolls_to_stat().then(|| {
            let tab = cx.entity().downgrade();
            Rc::new(move |bounds, cx: &mut App| {
                let _ = tab.update(cx, |tab, cx| tab.scroll_to_stat(bounds, cx));
            }) as StatProbe
        });
        let card = |section: &CalcSectionView| {
            let context = CardContext {
                id_prefix: "grid",
                search,
                overlays: &self.overlays,
                collapse,
                pop_out: Some(self.pop_out(section)),
                flash: self.flash_target(),
                flash_probe: flash_probe.clone(),
            };
            card_frame(theme).child(render_section_card(section, &context, self.cells(), cx))
        };
        let (tables, narrow): (Vec<&CalcSectionView>, Vec<&CalcSectionView>) =
            sections.iter().partition(|section| section.width > 1);
        let heights: Vec<usize> = narrow
            .iter()
            .map(|section| {
                if search.is_empty() {
                    let collapsed = |id: &str| {
                        let sub = section.sub_sections.iter().find(|sub| sub.id == id);
                        sub.is_some_and(|sub| is_collapsed(collapse, &section.id, sub))
                    };
                    card_rows(section, collapsed)
                } else {
                    match_count(section, search)
                }
            })
            .collect();
        let count = column_count(self.area_width.get().into(), GAP);
        let columns = balanced_columns(&heights, count).into_iter().map(|cards| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .max_w(px(MAX_COLUMN_WIDTH))
                .gap(px(GAP))
                .children(cards.into_iter().map(|index| card(narrow[index])))
        });
        let columns = div().flex().items_start().gap(px(GAP)).children(columns);
        let mut cards: Vec<Div> = tables
            .into_iter()
            .map(|section| card(section).max_w(px(MAX_TABLE_WIDTH)))
            .collect();
        if !narrow.is_empty() {
            cards.push(columns);
        }
        cards
    }

    /// The cards of the chosen subject, or the matches of the search, or a note without them.
    fn render_content(&self, content: Content<'_>, cx: &Context<Self>) -> Vec<Div> {
        let search = self.search_query(cx);
        let subject = content.shown_subject(self.subject);
        let popped_out = self.overlays.read(cx).popped_out();
        let sections: Vec<&CalcSectionView> = if search.is_empty() {
            subject.sections(content.sections)
        } else {
            let matches = |section: &&CalcSectionView| match_count(section, &search) > 0;
            content.sections.iter().filter(matches).collect()
        };
        let shows_effects = if search.is_empty() {
            subject == CalcSubject::Effects && !content.effects.is_empty()
        } else {
            content.matches(CalcSubject::Effects, &search) > 0
        };
        if sections.is_empty() && !shows_effects {
            let note = match self.inspection.status(self.query.as_ref()) {
                InspectStatus::Loading => "Calculating...".to_owned(),
                InspectStatus::Failed(error) => format!("The calculation failed: {error}"),
                InspectStatus::Ready if search.is_empty() => "This skill has no stats.".to_owned(),
                InspectStatus::Ready => "No stat matches the search.".to_owned(),
            };
            return vec![muted(note, cx).debug_selector(|| "calcs-note".to_owned())];
        }
        let on_page: Vec<&CalcSectionView> = sections
            .iter()
            .copied()
            .filter(|section| !popped_out.contains(&section.id))
            .collect();
        let hidden = sections.len() - on_page.len();
        let mut cards = self.render_cards(&on_page, &search, cx);
        if shows_effects {
            cards.push(self.render_effects(content.effects, &search, cx));
        }
        if hidden > 0 {
            let note = if hidden == 1 {
                "1 card is popped out. Close it to show it here.".to_owned()
            } else {
                format!("{hidden} cards are popped out. Close them to show them here.")
            };
            cards.push(muted(note, cx));
        }
        cards
    }

    fn render_body(&self, content: Content<'_>, cx: &Context<Self>) -> Div {
        let cards = div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .pr(px(PAGE_PADDING))
            .pb(px(PAGE_PADDING))
            .children(self.render_content(content, cx));
        let area = div()
            .scroll_area("calcs-scroll", ScrollAxes::Vertical, &self.scroll)
            .scroll_keys(&self.scroll_focus, &self.scroll)
            .size_full()
            .child(cards);
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .items_start()
            .gap(px(GAP))
            .child(
                div()
                    .h_full()
                    .flex_none()
                    .pb(px(PAGE_PADDING))
                    .child(self.render_subjects(content, cx)),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.width_probe(cx))
                    .child(area)
                    .child(
                        Scrollbar::vertical("calcs-scrollbar-y", &self.scroll)
                            .overlay()
                            .auto_hide(),
                    ),
            )
    }

    fn render_page(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let build = self.session.read(cx).build()?;
        if !build.evaluated {
            return None;
        }
        let inspected = self.inspection.inspected(self.query.as_ref(), build);
        let effects = self.effect_lines(&inspected);
        let content = Content {
            sections: inspected.sections,
            effects: &effects,
        };
        let page = div()
            .flex()
            .flex_col()
            .size_full()
            .gap(px(GAP))
            .pt(px(PAGE_PADDING))
            .pl(px(PAGE_PADDING))
            .child(
                div()
                    .flex_none()
                    .pr(px(PAGE_PADDING))
                    .child(self.render_skill(build, &inspected, cx)),
            )
            .child(self.render_body(content, cx));
        Some(page.into_any_element())
    }
}

impl Render for CalcsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("calcs-tab")
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .children(self.render_page(cx))
            .child(self.focus.popup().clone())
    }
}
