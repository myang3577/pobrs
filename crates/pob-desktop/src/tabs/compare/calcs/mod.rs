//! The Calcs view of the Compare tab (`CompareTab:DrawCalcs`): a skill header for each build, the
//! buffs and curses of both, and the rows of their sections side by side. A hovered row shows its
//! breakdown for both builds; in `PoE` 2 a click pins it.

mod breakdown;
pub(in crate::tabs::compare) mod fetch;
mod focus;
mod sections;
pub(in crate::tabs::compare) mod side;

use std::collections::BTreeMap;

use gpui::{
    App, Context, Entity, IntoElement, MouseButton, Render, ScrollHandle, Subscription, Window,
    div, prelude::*, px,
};
use pob_core::Game;
use pob_session::views::compare::calcs::{
    CompareCalcRow, CompareCalcSection, EffectLine, compare_calc_sections, next_pinned,
    shown_effect_lines,
};
use rubigo::{Checkbox, ScrollArea, ScrollAxes, Scrollbar, Theme};

use self::fetch::{Differences, RowBreakdowns};
use self::focus::FocusKey;
use self::side::{CalcsSide, Side, SideChanged};
use super::ComparedBuilds;
use crate::tabs::calcs::cells::{CellFocus, hover_breakdown};
use crate::widgets::form;
use crate::widgets::input::focus_within::FocusTargets;

const ONLY_DIFFERENCES_HELP: &str =
    "Show only rows that differ between both builds. Disable to include unchanged rows.";

/// The Calcs view of the Compare tab. Its choices stay while another view shows.
pub(crate) struct CompareCalcs {
    model: Entity<ComparedBuilds>,
    pub(in crate::tabs::compare) primary: Entity<CalcsSide>,
    pub(in crate::tabs::compare) compared: Entity<CalcsSide>,
    active: bool,
    pub(in crate::tabs::compare) only_differences: bool,
    differences: Differences,
    hovered: Option<CompareCalcRow>,
    pub(in crate::tabs::compare) pinned: Option<CompareCalcRow>,
    pub(in crate::tabs::compare) breakdowns: RowBreakdowns,
    primary_effects: CellFocus,
    compared_effects: CellFocus,
    /// The row labels and lines whose focus counts as a hover.
    focus: FocusTargets<FocusKey>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

/// Text size of the buff and curse lines (`14px`).
const EFFECT_TEXT_SIZE: f32 = 14.;

impl CompareCalcs {
    /// The view of the builds of `model`.
    pub(crate) fn new(
        model: Entity<ComparedBuilds>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let primary = cx.new(|cx| CalcsSide::new(Side::Primary, model.clone(), window, cx));
        let compared = cx.new(|cx| CalcsSide::new(Side::Compared, model.clone(), window, cx));
        let session = model.read(cx).session().clone();
        let subscriptions = vec![
            cx.subscribe(&primary, |view, _, _: &SideChanged, cx| view.sync(cx)),
            cx.subscribe(&compared, |view, _, _: &SideChanged, cx| view.sync(cx)),
        ];
        Self {
            primary_effects: CellFocus::new(session.clone(), cx, |view| &mut view.primary_effects),
            compared_effects: CellFocus::new(session, cx, |view| &mut view.compared_effects),
            model,
            primary,
            compared,
            active: false,
            only_differences: true,
            differences: Differences::default(),
            hovered: None,
            pinned: None,
            breakdowns: RowBreakdowns::default(),
            focus: FocusTargets::default(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Sets whether the view shows. Only a shown view calculates the builds.
    pub(crate) fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.active == active {
            return;
        }
        self.active = active;
        for side in [&self.primary, &self.compared] {
            side.update(cx, |side, cx| side.set_active(active, cx));
        }
        if !active {
            self.hovered = None;
            self.pinned = None;
            self.primary_effects.dismiss(cx);
            self.compared_effects.dismiss(cx);
        }
        self.sync(cx);
    }

    /// The row whose breakdown shows: the pinned row, else the hovered row.
    pub(in crate::tabs::compare) fn shown_row(&self) -> Option<&CompareCalcRow> {
        self.pinned.as_ref().or(self.hovered.as_ref())
    }

    fn game(&self, cx: &App) -> Option<Game> {
        self.primary.read(cx).build(cx).map(|build| build.game)
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let primary = self.primary.read(cx).query().cloned();
        let compared = self.compared.read(cx).query().cloned();
        self.primary_effects
            .set_query(primary.clone(), cx, |view| &mut view.primary_effects);
        self.compared_effects
            .set_query(compared.clone(), cx, |view| &mut view.compared_effects);
        let queries = primary.zip(compared).filter(|_| self.active);
        let differences = queries.clone().filter(|_| self.only_differences);
        self.differences
            .request(&self.model, differences, cx, |view| &mut view.differences);
        let cell = self.shown_row().and_then(|row| row.cell_id.clone());
        self.breakdowns
            .request(&self.model, queries.zip(cell), cx, |view| {
                &mut view.breakdowns
            });
        cx.notify();
    }

    pub(in crate::tabs::compare) fn set_only_differences(
        &mut self,
        only: bool,
        cx: &mut Context<Self>,
    ) {
        self.only_differences = only;
        self.sync(cx);
    }

    /// The sections of both builds that the view shows.
    pub(in crate::tabs::compare) fn sections(&self, cx: &App) -> Vec<CompareCalcSection> {
        let (primary, compared) = (self.primary.read(cx), self.compared.read(cx));
        let (Some(own), Some(other)) = (primary.inspected(cx), compared.inspected(cx)) else {
            return Vec::new();
        };
        let differing = self.only_differences.then(|| self.differences.differing());
        compare_calc_sections(own.sections, other.sections, differing)
    }

    /// Whether both builds and the rows whose breakdowns differ are calculated.
    pub(in crate::tabs::compare) fn loaded(&self, cx: &App) -> bool {
        self.primary.read(cx).is_loaded()
            && self.compared.read(cx).is_loaded()
            && !self.differences.is_loading()
    }

    fn hover_row(&mut self, row: &CompareCalcRow, hovered: bool, cx: &mut Context<Self>) {
        if hovered && row.cell_id.is_some() {
            self.hovered = Some(row.clone());
        } else if !hovered && self.hovered.as_ref().is_some_and(|last| last.is(row)) {
            self.hovered = None;
        } else {
            return;
        }
        self.sync(cx);
    }

    /// A click on `row`, or on no row for `None`. In `PoE` 2 it pins the breakdown of the row, or
    /// unpins it.
    fn click_row(&mut self, row: Option<&CompareCalcRow>, cx: &mut Context<Self>) {
        if self.game(cx) != Some(Game::Poe2) {
            return;
        }
        let pinned = next_pinned(self.pinned.as_ref(), row);
        if pinned != self.pinned {
            self.pinned = pinned;
            self.sync(cx);
        }
    }

    /// The buff and curse lines that show, with the text of each build where it has one.
    fn effect_lines<'a>(&self, cx: &'a App) -> Vec<(EffectLine, [Option<&'a str>; 2])> {
        static EMPTY: BTreeMap<String, String> = BTreeMap::new();
        let strings = |side: &Entity<CalcsSide>| {
            side.read(cx)
                .inspected(cx)
                .and_then(|inspected| inspected.strings)
                .unwrap_or(&EMPTY)
        };
        let (own, other) = (strings(&self.primary), strings(&self.compared));
        let text = |strings: &'a BTreeMap<String, String>, line: EffectLine| {
            strings
                .get(line.output)
                .map(String::as_str)
                .filter(|text| !text.is_empty())
        };
        shown_effect_lines(own, other)
            .into_iter()
            .map(|line| (line, [text(own, line), text(other, line)]))
            .collect()
    }

    /// The breakdown of the buff and curse lines of `side`.
    fn effects(side: Side) -> fn(&mut Self) -> &mut CellFocus {
        match side {
            Side::Primary => |view| &mut view.primary_effects,
            Side::Compared => |view| &mut view.compared_effects,
        }
    }

    fn render_effect_lines(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .text_size(px(EFFECT_TEXT_SIZE))
            .children(self.effect_lines(cx).into_iter().map(|(line, texts)| {
                div().flex().gap(px(16.)).children(
                    Side::BOTH
                        .into_iter()
                        .zip(texts)
                        .map(|(side, text)| self.effect_line(line, side, text, cx)),
                )
            }))
    }

    fn effect_line(
        &self,
        line: EffectLine,
        side: Side,
        text: Option<&str>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let cell = div().flex_1().min_w_0();
        let Some(text) = text else {
            return cell;
        };
        let content = format!("{}: {text}", line.label);
        let Some(breakdown) = line.breakdown else {
            return cell.child(content);
        };
        let id = format!("{}-{}", side.prefix(), line.output);
        let target = div().child(hover_breakdown(
            id.into(),
            breakdown,
            content,
            cx,
            Self::effects(side),
        ));
        let key = FocusKey::Effect {
            side,
            cell: breakdown,
        };
        cell.child(self.focus.track(&key, target, cx).0)
    }
}

impl Render for CompareCalcs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sections = self.sections(cx);
        self.sync_focus(&sections, window, cx);
        let theme = Theme::get(cx);
        let no_differences = sections.is_empty() && self.only_differences && self.loaded(cx);
        let only = Checkbox::new(
            "compare-calcs-only-differences",
            "Show only differences",
            self.only_differences,
        )
        .label_before()
        .on_change(cx.listener(|view, checked: &bool, _, cx| {
            view.set_only_differences(*checked, cx);
        }));
        let content = div()
            .scroll_area("compare-calcs", ScrollAxes::Vertical, &self.scroll)
            .flex()
            .flex_col()
            .size_full()
            .text_color(theme.colors.text)
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(div().flex_1().min_w_0().child(self.primary.clone()))
                    .child(div().flex_1().min_w_0().child(self.compared.clone())),
            )
            .child(self.render_effect_lines(cx))
            .child(
                div().flex().child(
                    form::with_tooltip(
                        "compare-calcs-only-differences-help",
                        ONLY_DIFFERENCES_HELP,
                        only,
                    )
                    .debug_selector(|| "compare-calcs-only-differences".to_owned()),
                ),
            )
            .children(self.differences.error().map(form::error_banner))
            .child(self.render_sections(&sections, cx))
            .when(no_differences, |content| {
                content.child(form::muted("No differences.", cx).my(px(14.)))
            });
        div()
            .relative()
            .flex_1()
            .size_full()
            .min_h_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.click_row(None, cx)),
            )
            .on_mouse_down_out(cx.listener(|view, _, _, cx| view.click_row(None, cx)))
            .child(content)
            .child(
                Scrollbar::vertical("compare-calcs-scrollbar", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
            .children(self.render_breakdown(window, cx))
            .child(self.primary_effects.popup().clone())
            .child(self.compared_effects.popup().clone())
    }
}
