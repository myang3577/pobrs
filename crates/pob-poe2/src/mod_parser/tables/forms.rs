//! Modifier forms: the wording of the value of a line (`formList` upstream).

/// Which damage gets an added damage range.
#[derive(Debug, Clone, Copy)]
pub(in crate::mod_parser) enum Damage {
    /// Damage that the rest of the line selects.
    Hits,
    Attacks,
    Spells,
    AttacksAndSpells,
    Thorns,
    /// Thorns damage from 1 to 1.
    ThornsOfOne,
}

/// The form of a line.
#[derive(Debug, Clone, Copy)]
pub(in crate::mod_parser) enum Form {
    Increased,
    Reduced,
    More,
    Less,
    Base,
    Gain,
    Lose,
    /// A modifier of the attacks of the weapon.
    Grants,
    GrantsGlobal,
    /// A negative modifier of the attacks of the weapon.
    Removes,
    Chance,
    Flag,
    TotalCost,
    BaseCost,
    Penetration,
    RegenFlat,
    RegenPercent,
    DegenFlat,
    DegenPercent,
    Degen,
    Damage(Damage),
    Override,
    Doubled,
    Immune,
}

pub(super) static FORMS: &[(&str, Form)] = &[
    ("^(%d+)%% increased", Form::Increased),
    ("^(%d+)%% faster", Form::Increased),
    ("^(%d+)%% reduced", Form::Reduced),
    ("^(%d+)%% slower", Form::Reduced),
    ("^(%d+)%% more", Form::More),
    ("^you have (%d+)%% more", Form::More),
    ("^(%d+)%% less", Form::Less),
    ("^you have (%d+)%% less", Form::Less),
    ("^([%+%-][%d%.]+)%%?", Form::Base),
    ("^([%+%-][%d%.]+)%%? to", Form::Base),
    ("^([%+%-]?[%d%.]+)%%? of", Form::Base),
    ("^([%+%-][%d%.]+)%%? base", Form::Base),
    ("^([%+%-]?[%d%.]+)%%? additional", Form::Base),
    ("(%d+) additional hits?", Form::Base),
    ("^throw up to (%d+)", Form::Base),
    ("^you gain ([%d%.]+)", Form::Gain),
    ("^gains? ([%d%.]+)%% of their", Form::Gain),
    ("^gains? ([%d%.]+)%% ?o?f?", Form::Gain),
    ("^gains? ([%d%.]+)", Form::Gain),
    ("^gain %+(%d+)%% to", Form::Gain),
    ("^you lose ([%d%.]+)", Form::Lose),
    ("^loses? ([%d%.]+)%% of", Form::Lose),
    ("^lose ([%d%.]+)", Form::Lose),
    ("^lose %+(%d+)%% to", Form::Lose),
    ("^grants ([%d%.]+)", Form::Grants),
    ("^grants ([%d%.]+) additional", Form::GrantsGlobal),
    ("^removes? ([%d%.]+) ?o?f? ?y?o?u?r?", Form::Removes),
    ("^(%d+)", Form::Base),
    ("^a? ?([%+%-]?%d+)%% chance", Form::Chance),
    ("^([%+%-]?%d+)%% chance to gain ", Form::Flag),
    ("^([%+%-]?%d+)%% additional chance", Form::Chance),
    ("costs? ([%+%-]?%d+)", Form::TotalCost),
    ("skills cost ([%+%-]?%d+)", Form::BaseCost),
    ("penetrates? (%d+)%%", Form::Penetration),
    ("penetrates (%d+)%% of", Form::Penetration),
    ("penetrates (%d+)%% of enemy", Form::Penetration),
    ("^([%d%.]+) (.+) regeneration per second", Form::RegenFlat),
    (
        "^([%d%.]+)%% (.+) regeneration per second",
        Form::RegenPercent,
    ),
    (
        "^([%d%.]+)%% of (.+) regeneration per second",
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
    (
        "(%d+) to (%d+) added (%a+) damage",
        Form::Damage(Damage::Hits),
    ),
    (
        "(%d+)%-(%d+) added (%a+) damage",
        Form::Damage(Damage::Hits),
    ),
    (
        "(%d+) to (%d+) additional (%a+) damage",
        Form::Damage(Damage::Hits),
    ),
    (
        "(%d+)%-(%d+) additional (%a+) damage",
        Form::Damage(Damage::Hits),
    ),
    ("^(%d+) to (%d+) (%a+) damage", Form::Damage(Damage::Hits)),
    (
        "adds (%d+) to (%d+) (%a+) damage",
        Form::Damage(Damage::Hits),
    ),
    ("adds (%d+)%-(%d+) (%a+) damage", Form::Damage(Damage::Hits)),
    (
        "adds (%d+) to (%d+) (%a+) damage to attacks",
        Form::Damage(Damage::Attacks),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to attacks",
        Form::Damage(Damage::Attacks),
    ),
    (
        "adds (%d+) to (%d+) (%a+) attack damage",
        Form::Damage(Damage::Attacks),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) attack damage",
        Form::Damage(Damage::Attacks),
    ),
    (
        "(%d+) to (%d+) added attack (%a+) damage",
        Form::Damage(Damage::Attacks),
    ),
    (
        "(%d+) to (%d+) additional attack (%a+) damage",
        Form::Damage(Damage::Attacks),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to spells",
        Form::Damage(Damage::Spells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to spells",
        Form::Damage(Damage::Spells),
    ),
    (
        "adds (%d+) to (%d+) (%a+) spell damage",
        Form::Damage(Damage::Spells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) spell damage",
        Form::Damage(Damage::Spells),
    ),
    (
        "(%d+) to (%d+) added spell (%a+) damage",
        Form::Damage(Damage::Spells),
    ),
    (
        "(%d+) to (%d+) (%a+) thorns damage",
        Form::Damage(Damage::Thorns),
    ),
    (
        "gain (%a+) thorns damage",
        Form::Damage(Damage::ThornsOfOne),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to attacks and spells",
        Form::Damage(Damage::AttacksAndSpells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to attacks and spells",
        Form::Damage(Damage::AttacksAndSpells),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to spells and attacks",
        Form::Damage(Damage::AttacksAndSpells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to spells and attacks",
        Form::Damage(Damage::AttacksAndSpells),
    ),
    (
        "adds (%d+) to (%d+) (%a+) damage to hits",
        Form::Damage(Damage::AttacksAndSpells),
    ),
    (
        "adds (%d+)%-(%d+) (%a+) damage to hits",
        Form::Damage(Damage::AttacksAndSpells),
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
    ("^immunity to ", Form::Immune),
    ("^immune to being ", Form::Immune),
    ("^immune to ", Form::Immune),
    ("^cannot be ", Form::Immune),
];
