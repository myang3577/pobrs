//! The bars above the views of the Compare tab: "Compare with:", "Import...", and "Remove"; the
//! tree, skill, item, and config set of the compared build; and its main skill.

pub(super) mod sets;
mod skill;

use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use rubigo::{Button, Checkbox, Select, SelectEntry, SelectEvent, Theme};

use self::sets::SetSelects;
use super::{CompareTab, ComparedBuilds};
use crate::sidebar::main_skill::{MainSkillControls, MainSkillNames, MainSkillTarget};

/// Most width of a list of the bars, as a native drop-down that fits its widest option.
pub(crate) const LIST_MAX_WIDTH: f32 = 360.;

/// A row of labelled controls with the hairline under it (`.compare-bar`).
pub(super) fn bar(cx: &App) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(12.8))
        .gap_y(px(8.))
        .pb(px(6.4))
        .border_b_1()
        .border_color(Theme::get(cx).colors.hairline)
}

/// A label before its control (`.header-field`).
pub(in crate::tabs::compare) fn field(
    label: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .items_center()
        .gap(px(5.6))
        .text_size(theme.text.compact)
        .child(
            div()
                .text_color(theme.colors.text_muted)
                .child(label.into()),
        )
        .child(control)
}

/// `checkbox` with the label of a `.header-field`: muted and compact.
pub(in crate::tabs::compare) fn field_checkbox(checkbox: Checkbox, cx: &App) -> Checkbox {
    let theme = Theme::get(cx);
    checkbox
        .text_color(theme.colors.text_muted)
        .text_size(theme.text.compact)
}

/// `child` with a debug selector, so that tests find it.
pub(crate) fn probe(selector: &'static str, child: impl IntoElement) -> Div {
    div()
        .debug_selector(move || selector.to_owned())
        .child(child)
}

/// A list of the bars that fits its widest option.
pub(super) fn bar_select(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<CompareTab>,
) -> Entity<Select> {
    cx.new(|cx| {
        Select::new(id, Vec::new(), cx)
            .aria_label(label)
            .compact()
            .fit_widest_option(px(LIST_MAX_WIDTH))
    })
}

/// The stateful controls of the bars.
pub(super) struct CompareBars {
    pub(super) compare_with: Entity<Select>,
    pub(super) sets: SetSelects,
    pub(super) skill: MainSkillControls,
}

impl CompareBars {
    pub(super) fn new(
        model: &Entity<ComparedBuilds>,
        window: &mut Window,
        cx: &mut Context<CompareTab>,
    ) -> (Self, Vec<Subscription>) {
        let compare_with = bar_select("compare-with", "Compare with", cx);
        let (sets, mut subscriptions) = SetSelects::new(cx);
        let skill = MainSkillControls::new(
            MainSkillTarget::Compared(model.clone()),
            MainSkillNames::COMPARED,
            window,
            cx,
            |tab| &mut tab.bars.skill,
        );
        subscriptions.push(cx.subscribe(&compare_with, |tab, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                tab.model.update(cx, |model, cx| model.select(index, cx));
            }
        }));
        let bars = Self {
            compare_with,
            sets,
            skill,
        };
        (bars, subscriptions)
    }

    /// Shows the compared builds of `model` in the controls.
    pub(super) fn sync(&mut self, model: &Entity<ComparedBuilds>, cx: &mut App) {
        let (labels, active, compared, revision) = {
            let model = model.read(cx);
            (
                model.labels().to_vec(),
                model.active(),
                model.compared().cloned(),
                model.revision(),
            )
        };
        let entries = if labels.is_empty() {
            vec![SelectEntry::option("")]
        } else {
            labels.into_iter().map(SelectEntry::option).collect()
        };
        self.compare_with.update(cx, |select, cx| {
            let empty = active.is_none();
            select.set_entries(entries, cx);
            select.set_selected(Some(active.unwrap_or(0)), cx);
            select.set_disabled(empty, cx);
        });
        if let Some(build) = &compared {
            self.sets.sync(build, cx);
            let no_skills = build.skills.is_empty();
            self.skill
                .group_select
                .update(cx, |select, cx| select.set_disabled(no_skills, cx));
        }
        self.skill.sync(compared.as_ref(), revision, cx);
    }

    /// "Compare with:", "Import...", and "Remove".
    pub(super) fn render_builds(
        &self,
        has_build: bool,
        has_compared: bool,
        cx: &Context<CompareTab>,
    ) -> impl IntoElement {
        bar(cx)
            .id("compare-builds-bar")
            .child(field(
                "Compare with:",
                probe("compare-with", self.compare_with.clone()),
                cx,
            ))
            .child(probe(
                "compare-import",
                Button::new("compare-import", "Import...")
                    .compact()
                    .disabled(!has_build)
                    .on_click(cx.listener(|tab, _, window, cx| tab.open_import(window, cx))),
            ))
            .child(probe(
                "compare-remove",
                Button::new("compare-remove", "Remove")
                    .compact()
                    .disabled(!has_compared)
                    .on_click(cx.listener(|tab, _, _, cx| {
                        tab.model.update(cx, ComparedBuilds::remove_shown);
                    })),
            ))
    }

    /// The sets and the main skill of the compared build.
    pub(super) fn render_compared(&self, cx: &Context<CompareTab>) -> Vec<AnyElement> {
        vec![
            self.sets.render(cx).into_any_element(),
            skill::render(&self.skill, cx).into_any_element(),
        ]
    }
}
