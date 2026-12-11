//! Shapes of a modifier line (`formList`): what the numbers of the line mean.

use pob_core::mod_parser::forms::{AddedDamage, Form};

use crate::mod_parser::scan::Entry;

/// Patterns of the forms that only `PoE` 1 has.
pub(in crate::mod_parser) static FORMS: &[Entry<Form>] = &[
    ("(%d+) additional times?", Form::Base),
    ("^gains? ([%d%.]+)%% of", Form::Gain),
    ("^gain ([%d%.]+)", Form::Gain),
    ("^([%+%-]?%d+)%% chance", Form::Base),
    ("^([%+%-]?%d+)%% additional chance", Form::Base),
    ("^([%d%.]+) (.+) regenerated per second", Form::RegenFlat),
    (
        "^([%d%.]+)%% (.+) regenerated per second",
        Form::RegenPercent,
    ),
    (
        "(%d+) to (%d+) spell (%a+) damage",
        Form::Damage(AddedDamage::Spells),
    ),
];
