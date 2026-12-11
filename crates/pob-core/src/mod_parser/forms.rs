//! Shapes of a modifier line (`formList` upstream): what the numbers of the line mean.

use crate::mod_db::KeywordFlags;

/// Which damage gets an added damage range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddedDamage {
    /// Damage that the rest of the line selects.
    Hits,
    /// Damage of attacks.
    Attacks,
    /// Damage of spells.
    Spells,
    /// Damage of attacks and spells.
    AttacksAndSpells,
}

impl AddedDamage {
    /// Keyword flags of a line that has no phrase for flags.
    #[must_use]
    pub fn keyword_flags(self) -> KeywordFlags {
        match self {
            Self::Hits => KeywordFlags::NONE,
            Self::Attacks => KeywordFlags::ATTACK,
            Self::Spells => KeywordFlags::SPELL,
            Self::AttacksAndSpells => KeywordFlags::ATTACK | KeywordFlags::SPELL,
        }
    }
}

/// The form of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// A positive `INC` value.
    Increased,
    /// A negative `INC` value.
    Reduced,
    /// A positive `MORE` value.
    More,
    /// A negative `MORE` value.
    Less,
    /// A flat value or a chance.
    Base,
    /// A flat value that the line adds.
    Gain,
    /// A flat value that the line removes.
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
    /// A penetration of resistances.
    Penetration,
    /// A flat regeneration per second.
    RegenFlat,
    /// A percentage regeneration per second.
    RegenPercent,
    /// A flat loss per second.
    DegenFlat,
    /// A percentage loss per second.
    DegenPercent,
    /// Damage taken per second.
    Degen,
    /// Added damage with a minimum and a maximum.
    Damage(AddedDamage),
    /// A value that replaces the value of the stat.
    Override,
    /// A value that is doubled.
    Doubled,
}

/// The Lua pattern of each form that both games have.
pub static FORMS: &[(&str, Form)] = &[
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
    ("^throw up to (%d+)", Form::Base),
    ("^you gain ([%d%.]+)", Form::Gain),
    ("^gain %+(%d+)%% to", Form::Gain),
    ("^you lose ([%d%.]+)", Form::Lose),
    ("^loses? ([%d%.]+)%% of", Form::Lose),
    ("^lose ([%d%.]+)", Form::Lose),
    ("^lose %+(%d+)%% to", Form::Lose),
    ("^grants ([%d%.]+)", Form::Grants),
    ("^removes? ([%d%.]+) ?o?f? ?y?o?u?r?", Form::Removes),
    ("^(%d+)", Form::Base),
    ("^([%+%-]?%d+)%% chance to gain ", Form::Flag),
    ("costs? ([%+%-]?%d+)", Form::TotalCost),
    ("skills cost ([%+%-]?%d+)", Form::BaseCost),
    ("penetrates? (%d+)%%", Form::Penetration),
    ("penetrates (%d+)%% of", Form::Penetration),
    ("penetrates (%d+)%% of enemy", Form::Penetration),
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
    (
        "(%d+) to (%d+) added (%a+) damage",
        Form::Damage(AddedDamage::Hits),
    ),
    (
        "(%d+)%-(%d+) added (%a+) damage",
        Form::Damage(AddedDamage::Hits),
    ),
    (
        "(%d+) to (%d+) additional (%a+) damage",
        Form::Damage(AddedDamage::Hits),
    ),
    (
        "(%d+)%-(%d+) additional (%a+) damage",
        Form::Damage(AddedDamage::Hits),
    ),
    (
        "^(%d+) to (%d+) (%a+) damage",
        Form::Damage(AddedDamage::Hits),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage",
        Form::Damage(AddedDamage::Hits),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage",
        Form::Damage(AddedDamage::Hits),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to attacks",
        Form::Damage(AddedDamage::Attacks),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to attacks",
        Form::Damage(AddedDamage::Attacks),
    ),
    (
        "adds (%d+) to (%d+) (%a+) attack damage",
        Form::Damage(AddedDamage::Attacks),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) attack damage",
        Form::Damage(AddedDamage::Attacks),
    ),
    (
        "(%d+) to (%d+) added attack (%a+) damage",
        Form::Damage(AddedDamage::Attacks),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to spells",
        Form::Damage(AddedDamage::Spells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to spells",
        Form::Damage(AddedDamage::Spells),
    ),
    (
        "adds (%d+) to (%d+) (%a+) spell damage",
        Form::Damage(AddedDamage::Spells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) spell damage",
        Form::Damage(AddedDamage::Spells),
    ),
    (
        "(%d+) to (%d+) added spell (%a+) damage",
        Form::Damage(AddedDamage::Spells),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to attacks and spells",
        Form::Damage(AddedDamage::AttacksAndSpells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to attacks and spells",
        Form::Damage(AddedDamage::AttacksAndSpells),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to spells and attacks",
        Form::Damage(AddedDamage::AttacksAndSpells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to spells and attacks",
        Form::Damage(AddedDamage::AttacksAndSpells),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to hits",
        Form::Damage(AddedDamage::AttacksAndSpells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to hits",
        Form::Damage(AddedDamage::AttacksAndSpells),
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
