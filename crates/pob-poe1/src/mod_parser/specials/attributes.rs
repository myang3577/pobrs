//! Whole-line specials for attribute bonuses, Intensity limits, support effects, and Malediction.

use pob_core::mod_db::{Mod, ModTag, ModType};

use super::super::pipeline::wrap_aura_mod;
use super::super::scan::Captures;
use super::super::special::num;

type Build = fn(&Captures) -> Vec<Mod>;

fn intensity_limit(c: &Captures) -> Vec<Mod> {
    vec![Mod::number(
        "Multiplier:IntensityLimit",
        ModType::Base,
        num(c),
    )]
}

fn nightblade_elusive_effect(c: &Captures) -> Vec<Mod> {
    vec![Mod::number(
        "NightbladeSupportedElusiveEffect",
        ModType::Inc,
        num(c),
    )]
}

/// Gives enemies Malediction when `condition` holds on them (`EnemyModifier` of `HasMalediction`).
fn malediction(condition: Option<&str>) -> Vec<Mod> {
    let mut inner = Mod::flag("HasMalediction");
    if let Some(var) = condition {
        inner = inner.with_tag(ModTag::condition(var));
    }
    vec![wrap_aura_mod(inner, "EnemyModifier", false, Vec::new())]
}

pub(in crate::mod_parser) static ATTRIBUTE_SPECIALS: &[(&str, Build)] = &[
    ("gain no inherent bonuses from attributes", |_| {
        vec![Mod::flag("NoAttributeBonuses")]
    }),
    ("gain no inherent bonuses from strength", |_| {
        vec![Mod::flag("NoStrengthAttributeBonuses")]
    }),
    ("gain no inherent bonuses from dexterity", |_| {
        vec![Mod::flag("NoDexterityAttributeBonuses")]
    }),
    ("gain no inherent bonuses from intelligence", |_| {
        vec![Mod::flag("NoIntelligenceAttributeBonuses")]
    }),
    (
        "skills supported by intensify have +# to maximum intensity",
        intensity_limit,
    ),
    (
        "skills supported by nightblade have #% increased effect of elusive",
        nightblade_elusive_effect,
    ),
    ("nearby enemies have malediction", |_| malediction(None)),
    ("enemies blinded by you have malediction", |_| {
        malediction(Some("Blinded"))
    }),
    (
        "enemies ignited by you during effect have malediction",
        |_| malediction(Some("Ignited")),
    ),
    (
        "profane ground you create inflicts malediction on enemies",
        |_| malediction(Some("OnProfaneGround")),
    ),
    (
        "spells which can gain intensity have +# to maximum intensity",
        intensity_limit,
    ),
];
