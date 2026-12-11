//! Shapes of a modifier line (`formList`): what the numbers of the line mean.

use pob_core::mod_db::KeywordFlags;

use crate::mod_parser::scan::Entry;

const ATTACK: u64 = KeywordFlags::ATTACK.bits();
const SPELL: u64 = KeywordFlags::SPELL.bits();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::mod_parser) enum Form {
    Increased,
    Reduced,
    More,
    Less,
    /// A flat value or a chance.
    Base,
    Gain,
    Lose,
    /// A value that a weapon grants to its own hits.
    Grants,
    /// A value that a weapon takes from its own hits.
    Removes,
    /// A condition that the line turns on.
    Flag,
    /// A cost after multipliers.
    TotalCost,
    /// A cost that multipliers do not change.
    BaseCost,
    Penetrate,
    RegenFlat,
    RegenPercent,
    DegenFlat,
    DegenPercent,
    /// Damage taken per second.
    Degen,
    /// Added damage with a minimum and a maximum.
    Damage,
    /// Added damage for the skills with one of these keyword flags.
    DamageTo(u64),
    Override,
    Doubled,
}

/// Pattern of each form.
pub(in crate::mod_parser) static FORMS: &[Entry<Form>] = &[
    ("^(%d+)%% increased", Form::Increased),
    ("^(%d+)%% faster", Form::Increased),
    ("^(%d+)%% reduced", Form::Reduced),
    ("^(%d+)%% slower", Form::Reduced),
    ("^(%d+)%% more", Form::More),
    ("^(%d+)%% less", Form::Less),
    ("^([%+%-][%d%.]+)%%?", Form::Base),
    ("^([%+%-][%d%.]+)%%? to", Form::Base),
    ("^([%+%-]?[%d%.]+)%%? of", Form::Base),
    ("^([%+%-][%d%.]+)%%? base", Form::Base),
    ("^([%+%-]?[%d%.]+)%%? additional", Form::Base),
    ("(%d+) additional hits?", Form::Base),
    ("(%d+) additional times?", Form::Base),
    ("^throw up to (%d+)", Form::Base),
    ("^you gain ([%d%.]+)", Form::Gain),
    ("^gains? ([%d%.]+)%% of", Form::Gain),
    ("^gain ([%d%.]+)", Form::Gain),
    ("^gain %+(%d+)%% to", Form::Gain),
    ("^you lose ([%d%.]+)", Form::Lose),
    ("^loses? ([%d%.]+)%% of", Form::Lose),
    ("^lose ([%d%.]+)", Form::Lose),
    ("^lose %+(%d+)%% to", Form::Lose),
    ("^grants ([%d%.]+)", Form::Grants),
    ("^removes? ([%d%.]+) ?o?f? ?y?o?u?r?", Form::Removes),
    ("^(%d+)", Form::Base),
    ("^([%+%-]?%d+)%% chance", Form::Base),
    ("^([%+%-]?%d+)%% chance to gain ", Form::Flag),
    ("^([%+%-]?%d+)%% additional chance", Form::Base),
    ("costs? ([%+%-]?%d+)", Form::TotalCost),
    ("skills cost ([%+%-]?%d+)", Form::BaseCost),
    ("penetrates? (%d+)%%", Form::Penetrate),
    ("penetrates (%d+)%% of", Form::Penetrate),
    ("penetrates (%d+)%% of enemy", Form::Penetrate),
    ("^([%d%.]+) (.+) regenerated per second", Form::RegenFlat),
    (
        "^([%d%.]+)%% (.+) regenerated per second",
        Form::RegenPercent,
    ),
    (
        "^([%d%.]+)%% of (.+) regenerated per second",
        Form::RegenPercent,
    ),
    ("^regenerate ([%d%.]+) (.-) per second", Form::RegenFlat),
    (
        "^regenerate ([%d%.]+)%% (.-) per second",
        Form::RegenPercent,
    ),
    (
        "^regenerate ([%d%.]+)%% of (.-) per second",
        Form::RegenPercent,
    ),
    (
        "^regenerate ([%d%.]+)%% of your (.-) per second",
        Form::RegenPercent,
    ),
    (
        "^you regenerate ([%d%.]+)%% of (.-) per second",
        Form::RegenPercent,
    ),
    ("^([%d%.]+) (.+) lost per second", Form::DegenFlat),
    ("^([%d%.]+)%% (.+) lost per second", Form::DegenPercent),
    ("^([%d%.]+)%% of (.+) lost per second", Form::DegenPercent),
    ("^lose ([%d%.]+) (.-) per second", Form::DegenFlat),
    ("^lose ([%d%.]+)%% (.-) per second", Form::DegenPercent),
    ("^lose ([%d%.]+)%% of (.-) per second", Form::DegenPercent),
    (
        "^lose ([%d%.]+)%% of your (.-) per second",
        Form::DegenPercent,
    ),
    (
        "^you lose ([%d%.]+)%% of (.-) per second",
        Form::DegenPercent,
    ),
    ("^([%d%.]+) (%a+) damage taken per second", Form::Degen),
    ("^([%d%.]+) (%a+) damage per second", Form::Degen),
    ("(%d+) to (%d+) added (%a+) damage", Form::Damage),
    ("(%d+)%-(%d+) added (%a+) damage", Form::Damage),
    ("(%d+) to (%d+) additional (%a+) damage", Form::Damage),
    ("(%d+)%-(%d+) additional (%a+) damage", Form::Damage),
    ("^(%d+) to (%d+) (%a+) damage", Form::Damage),
    ("adds (%d+) to (%d+) (%a+) damage", Form::Damage),
    ("adds (%d+)%-(%d+) (%a+) damage", Form::Damage),
    (
        "adds (%d+) to (%d+) (%a+) damage to attacks",
        Form::DamageTo(ATTACK),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to attacks",
        Form::DamageTo(ATTACK),
    ),
    (
        "adds (%d+) to (%d+) (%a+) attack damage",
        Form::DamageTo(ATTACK),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) attack damage",
        Form::DamageTo(ATTACK),
    ),
    (
        "(%d+) to (%d+) added attack (%a+) damage",
        Form::DamageTo(ATTACK),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to spells",
        Form::DamageTo(SPELL),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to spells",
        Form::DamageTo(SPELL),
    ),
    (
        "adds (%d+) to (%d+) (%a+) spell damage",
        Form::DamageTo(SPELL),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) spell damage",
        Form::DamageTo(SPELL),
    ),
    (
        "(%d+) to (%d+) added spell (%a+) damage",
        Form::DamageTo(SPELL),
    ),
    ("(%d+) to (%d+) spell (%a+) damage", Form::DamageTo(SPELL)),
    (
        "adds (%d+) to (%d+) (%a+) damage to attacks and spells",
        Form::DamageTo(ATTACK | SPELL),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to attacks and spells",
        Form::DamageTo(ATTACK | SPELL),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to spells and attacks",
        Form::DamageTo(ATTACK | SPELL),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to spells and attacks",
        Form::DamageTo(ATTACK | SPELL),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to hits",
        Form::DamageTo(ATTACK | SPELL),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to hits",
        Form::DamageTo(ATTACK | SPELL),
    ),
    ("^you have ", Form::Flag),
    ("^have ", Form::Flag),
    ("^you are ", Form::Flag),
    ("^are ", Form::Flag),
    ("^gain ", Form::Flag),
    ("^you gain ", Form::Flag),
    ("is (%-?%d+)%%? ", Form::Override),
    ("is doubled", Form::Doubled),
    ("doubles?", Form::Doubled),
    ("causes? double", Form::Doubled),
];
