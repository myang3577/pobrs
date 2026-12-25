//! The sets and the main skill of the compared build, and the labeled fields that the views of
//! the page share.

pub(super) mod sets;
mod skill;

use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use rubigo::{IconName, Panel, Select, Theme};

use self::sets::SetSelects;
use super::{CompareTab, ComparedBuilds};
use crate::dialogs::form_helpers::labeled_field;
use crate::sidebar::main_skill::{MainSkillControls, MainSkillNames, MainSkillTarget};
use crate::widgets::form::muted;

/// Lowest and greatest width of a field. The fields of a row go to the next line where it is
/// narrow.
const FIELD_MIN_WIDTH: f32 = 150.;
const FIELD_MAX_WIDTH: f32 = 300.;
/// Space between the fields.
const FIELD_GAP: f32 = 10.;

/// A row of fields.
pub(in crate::tabs::compare) fn fields() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_end()
        .gap_x(px(FIELD_GAP))
        .gap_y(px(8.))
}

/// `control` under its label, as wide as the row lets it be.
pub(in crate::tabs::compare) fn field(
    label: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    field_cell(labeled_field(label, control, cx))
}

/// A cell of a row of fields for a control without a label.
fn field_cell(control: impl IntoElement) -> Div {
    div()
        .flex_1()
        .min_w(px(FIELD_MIN_WIDTH))
        .max_w(px(FIELD_MAX_WIDTH))
        .child(control)
}

/// `child` with a debug selector, so that tests find it.
pub(crate) fn probe(selector: &'static str, child: impl IntoElement) -> Div {
    div()
        .debug_selector(move || selector.to_owned())
        .child(child)
}

/// The stateful controls of the compared build.
pub(super) struct CompareBars {
    pub(super) sets: SetSelects,
    pub(super) skill: MainSkillControls,
}

impl CompareBars {
    pub(super) fn new(
        model: &Entity<ComparedBuilds>,
        window: &mut Window,
        cx: &mut Context<CompareTab>,
    ) -> (Self, Vec<Subscription>) {
        let (sets, subscriptions) = SetSelects::new(cx);
        let skill = MainSkillControls::new(
            MainSkillTarget::Compared(model.clone()),
            MainSkillNames::COMPARED,
            window,
            cx,
            |tab| &mut tab.bars.skill,
        );
        (Self { sets, skill }, subscriptions)
    }

    /// Shows the compared build of `model` in the controls.
    pub(super) fn sync(&mut self, model: &Entity<ComparedBuilds>, cx: &mut App) {
        let (compared, revision) = {
            let model = model.read(cx);
            (model.compared().cloned(), model.revision())
        };
        if let Some(build) = &compared {
            self.sets.sync(build, cx);
            let no_skills = build.skills.is_empty();
            self.skill
                .group_select
                .update(cx, |select, cx| select.set_disabled(no_skills, cx));
        }
        self.skill.sync(compared.as_ref(), revision, cx);
    }

    /// The sets and the main skill of the compared build.
    pub(super) fn render(&self, cx: &Context<CompareTab>) -> AnyElement {
        let theme = Theme::get(cx);
        div()
            .debug_selector(|| "compare-setup".to_owned())
            .child(
                Panel::new("Other build's setup")
                    .icon(IconName::Layers, theme.colors.text_muted)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(muted(
                                "Pick what to compare against. This won't change your build.",
                                cx,
                            ))
                            .child(skill::render(&self.skill, cx))
                            .child(self.sets.render(cx)),
                    ),
            )
            .into_any_element()
    }
}

/// A list of the compared build.
fn bar_select(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<CompareTab>,
) -> Entity<Select> {
    cx.new(|cx| Select::new(id, Vec::new(), cx).aria_label(label).compact())
}
