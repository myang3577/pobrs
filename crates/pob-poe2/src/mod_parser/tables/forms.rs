//! Modifier forms: the wording of the value of a line (`formList` upstream).

use pob_core::mod_parser::forms::{self, AddedDamage, Form as SharedForm};

/// The form of a line.
#[derive(Debug, Clone, Copy)]
pub(in crate::mod_parser) enum Form {
    /// A form that both games have.
    Shared(SharedForm),
    GrantsGlobal,
    Chance,
    /// Added Thorns damage with a minimum and a maximum.
    Thorns,
    /// Thorns damage from 1 to 1.
    ThornsOfOne,
    /// Thorns damage with a minimum and a maximum that are percents of maximum Life.
    ThornsOfLife,
    Immune,
}

/// Patterns of all forms.
pub(super) fn all() -> Vec<(&'static str, Form)> {
    let shared = forms::FORMS
        .iter()
        .map(|&(key, form)| (key, Form::Shared(form)));
    shared.chain(FORMS.iter().copied()).collect()
}

/// Patterns of the forms that only `PoE` 2 has.
static FORMS: &[(&str, Form)] = &[
    ("^you have (%d+)%% more", Form::Shared(SharedForm::More)),
    ("^you have (%d+)%% less", Form::Shared(SharedForm::Less)),
    (
        "^gains? ([%d%.]+)%% of their",
        Form::Shared(SharedForm::Gain),
    ),
    ("^gains? ([%d%.]+)%% ?o?f?", Form::Shared(SharedForm::Gain)),
    ("^gains? ([%d%.]+)", Form::Shared(SharedForm::Gain)),
    ("^grants ([%d%.]+) additional", Form::GrantsGlobal),
    ("^a? ?([%+%-]?%d+)%% chance", Form::Chance),
    ("^([%+%-]?%d+)%% additional chance", Form::Chance),
    (
        "^([%d%.]+) (.+) regeneration per second",
        Form::Shared(SharedForm::RegenFlat),
    ),
    (
        "^([%d%.]+)%% (.+) regeneration per second",
        Form::Shared(SharedForm::RegenPercent),
    ),
    (
        "^([%d%.]+)%% of (.+) regeneration per second",
        Form::Shared(SharedForm::RegenPercent),
    ),
    (
        "(%d+) to (%d+) additional attack (%a+) damage",
        Form::Shared(SharedForm::Damage(AddedDamage::Attacks)),
    ),
    ("(%d+) to (%d+) (%a+) thorns damage", Form::Thorns),
    ("gain (%a+) thorns damage", Form::ThornsOfOne),
    (
        "gain (%a+) thorns damage equal to (%d+)%% %- (%d+)%% of maximum life",
        Form::ThornsOfLife,
    ),
    ("^immunity to ", Form::Immune),
    ("^immune to being ", Form::Immune),
    ("^immune to ", Form::Immune),
    ("^cannot be ", Form::Immune),
];
