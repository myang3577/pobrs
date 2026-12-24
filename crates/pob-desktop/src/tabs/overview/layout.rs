//! The columns of the page: one in a narrow window, two from about 860 px, and three in a wide
//! window.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, IntoElement, Pixels, Render, Window, div, prelude::*, px, relative,
};
use rubigo::{IconName, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::damage::render_damage;
use super::defenses::render_defenses;
use super::parts::{go, note, panel};
use super::problems::render_problems;
use super::survival::render_survival;
use super::{Facts, OverviewEvent, OverviewTab, Uncalculated};
use crate::dialogs::quick_switcher::SwitcherTarget;
use crate::rail::Page;
use crate::widgets::breakdown::bounds_probe;

const PADDING: f32 = 16.;
const GAP: f32 = 14.;
/// The least widths of the page with two and with three columns.
const TWO_COLUMNS: f32 = 760.;
const THREE_COLUMNS: f32 = 1500.;

/// The number of columns of a page of `width`.
pub(super) fn column_count(width: Pixels) -> usize {
    match f32::from(width) {
        width if width >= THREE_COLUMNS => 3,
        width if width >= TWO_COLUMNS => 2,
        _ => 1,
    }
}

/// A column of panels. The last panel takes the rest of the height, so that the columns end on
/// one line.
fn column(panels: Vec<AnyElement>) -> Div {
    let last = panels.len().saturating_sub(1);
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(px(GAP))
        .children(panels.into_iter().enumerate().map(|(index, panel)| {
            let mut frame = div().flex().flex_none().child(panel);
            if index == last {
                frame.style().flex_grow = Some(1.);
            }
            frame
        }))
}

fn columns(columns: impl IntoIterator<Item = Vec<AnyElement>>) -> Div {
    div()
        .flex()
        .items_stretch()
        .gap(px(GAP))
        .children(columns.into_iter().map(|panels| column(panels).flex_1()))
}

/// Why the page has no numbers, with what it knows of the character.
fn render_uncalculated(of: &Uncalculated, cx: &Context<OverviewTab>) -> AnyElement {
    let theme = Theme::get(cx);
    panel(
        of.character.clone(),
        IconName::Info,
        theme.colors.text_muted,
    )
    .action(go(
        "overview-open-builds",
        "Open builds",
        Page::Builds.icon(),
        OverviewEvent::Open(SwitcherTarget::Page(Page::Builds)),
        cx,
    ))
    .child(
        div()
            .debug_selector(|| "overview-uncalculated".to_owned())
            .child(of.points.clone())
            .child(note(
                "The numbers need the game data. The Builds page shows why it did not load.",
                theme,
            )),
    )
    .into_any_element()
}

impl OverviewTab {
    fn render_panels(&self, facts: &Facts, window: &Window, cx: &mut Context<Self>) -> Div {
        let evaluated = facts.uncalculated.is_none();
        let header = facts
            .uncalculated
            .as_ref()
            .map(|character| render_uncalculated(character, cx));
        let damage = render_damage(facts.damage.as_ref(), evaluated, cx);
        let survival = render_survival(facts.survival.as_ref(), cx);
        let problems = render_problems(&facts.problems, evaluated, cx);
        let main_skill = self.render_main_skill(facts.main_skill.as_ref(), window, cx);
        let gear = self.render_gear(&facts.gear, window, cx);
        let defenses =
            (!facts.defenses.resistances.is_empty()).then(|| render_defenses(&facts.defenses, cx));
        let header = header.map(|header| column(vec![header]));
        let page = div().flex().flex_col().gap(px(GAP)).children(header);
        // Before the first paint, the window without the rails and the stats list is the best
        // guess.
        let measured = self.width.get();
        let width = if measured > px(0.) {
            measured
        } else {
            window.viewport_size().width - px(420.)
        };
        match column_count(width) {
            1 => page.child(column(
                [damage, survival, problems, main_skill, gear]
                    .into_iter()
                    .chain(defenses)
                    .collect(),
            )),
            2 => page
                .child(columns([
                    vec![damage, problems],
                    [survival]
                        .into_iter()
                        .chain(defenses)
                        .chain([main_skill])
                        .collect(),
                ]))
                .child(column(vec![gear])),
            _ => page.child(columns([
                vec![damage, problems],
                [survival].into_iter().chain(defenses).collect(),
                vec![main_skill, gear],
            ])),
        }
    }

    /// Measures the page, and draws it again when a new width changes the columns.
    fn width_probe(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (width, tab) = (Rc::clone(&self.width), cx.entity().downgrade());
        bounds_probe(move |bounds, cx| {
            let before = width.replace(bounds.size.width);
            if column_count(before) != column_count(bounds.size.width) {
                // A window ignores a redraw request while it draws.
                let tab = tab.clone();
                cx.defer(move |cx| {
                    let _ = tab.update(cx, |_, cx| cx.notify());
                });
            }
        })
    }
}

impl Render for OverviewTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let facts = self.facts(cx);
        if let Some(facts) = &facts {
            self.sync_tiles(facts, window, cx);
        }
        let panels = facts.map(|facts| self.render_panels(&facts, window, cx));
        let card = self.render_hover_card(window, cx);
        let theme = Theme::get(cx);
        div()
            .id("overview-tab")
            .debug_selector(|| "overview-tab".to_owned())
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(theme.colors.background)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .text_color(theme.colors.text)
            .child(self.width_probe(cx))
            .child(
                div()
                    .scroll_area("overview-scroll", ScrollAxes::Vertical, &self.scroll)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .p(px(PADDING))
                    .children(panels),
            )
            .child(
                Scrollbar::vertical("overview-scrollbar", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
            .children(card)
    }
}
