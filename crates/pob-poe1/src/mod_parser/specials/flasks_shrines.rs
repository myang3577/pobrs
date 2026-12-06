//! Whole-line specials for flask charge generation and shrine buffs.

use pob_core::mod_db::{Mod, ModTag, ModType, StatThresholdTag};

use super::super::scan::Captures;
use super::super::special::num;
use super::capitalized_words;

type Build = fn(&Captures) -> Vec<Mod>;

/// Condition of a shrine buff: `lesser massive` becomes `Condition:LesserMassiveShrine`.
fn shrine_condition(name: &str) -> String {
    let words = capitalized_words(name);
    format!("Condition:{}Shrine", words.collect::<String>())
}

fn shrine_buff(c: &Captures) -> Vec<Mod> {
    vec![Mod::flag(&shrine_condition(&c.texts[0]))]
}

fn shrine_buff_without_flasks(c: &Captures) -> Vec<Mod> {
    vec![Mod::flag(&shrine_condition(&c.texts[0])).with_tag(ModTag::not_condition("UsingFlask"))]
}

/// Charges per second of `# charges every # seconds` (`ModParser.lua:5281`).
fn charges_per_second(stat: &str, c: &Captures) -> Mod {
    Mod::number(stat, ModType::Base, num(c) / c.nums[1])
}

fn charges_per_second_one(stat: &str, c: &Captures) -> Mod {
    Mod::number(stat, ModType::Base, 1.0 / num(c))
}

fn flask_charges(c: &Captures) -> Vec<Mod> {
    vec![charges_per_second("FlaskChargesGenerated", c)]
}

fn flask_charge(c: &Captures) -> Vec<Mod> {
    vec![charges_per_second_one("FlaskChargesGenerated", c)]
}

fn utility_flask_charges(c: &Captures) -> Vec<Mod> {
    vec![charges_per_second("UtilityFlaskChargesGenerated", c)]
}

fn life_flask_charges(c: &Captures) -> Vec<Mod> {
    vec![charges_per_second("LifeFlaskChargesGenerated", c)]
}

fn low_life_life_flask_charges(c: &Captures) -> Vec<Mod> {
    vec![charges_per_second("LifeFlaskChargesGenerated", c).with_tag(ModTag::condition("LowLife"))]
}

fn unused_life_flask_charges(c: &Captures) -> Vec<Mod> {
    vec![
        charges_per_second("LifeFlaskChargesGenerated", c)
            .with_tag(ModTag::not_condition("UsingLifeFlask")),
    ]
}

fn mana_flask_charges(c: &Captures) -> Vec<Mod> {
    vec![charges_per_second("ManaFlaskChargesGenerated", c)]
}

fn charges_per_empty_slot(c: &Captures) -> Vec<Mod> {
    vec![charges_per_second("FlaskChargesGeneratedPerEmptyFlask", c)]
}

pub(in crate::mod_parser) static FLASK_CHARGE_SPECIALS: &[(&str, Build)] = &[
    ("you can have an additional tincture active", |_| {
        vec![Mod::number("TinctureLimit", ModType::Base, 1.0)]
    }),
    ("you can have # additional tinctures active", |c| {
        vec![Mod::number("TinctureLimit", ModType::Base, num(c))]
    }),
    (
        "tinctures inflict weeping wounds instead of mana burn",
        |_| vec![Mod::flag("Condition:WeepingWoundsInsteadOfManaBurn")],
    ),
    ("tincture effects also apply to ranged weapons", |_| {
        vec![Mod::flag("TinctureRangedWeapons")]
    }),
    (
        "magic utility flasks applied to you have #% increased effect",
        |c| {
            vec![
                Mod::number("MagicUtilityFlaskEffect", ModType::Inc, num(c)).with_tag(
                    ModTag::ActorCondition {
                        actor: Some("player".to_owned()),
                        var: None,
                        neg: false,
                    },
                ),
            ]
        },
    ),
    ("flasks gain # charge every # seconds", flask_charges),
    ("flasks gain # charges every # seconds", flask_charges),
    ("flasks gain a charge every # seconds", flask_charge),
    (
        "utility flasks gain # charge every # seconds",
        utility_flask_charges,
    ),
    (
        "utility flasks gain # charges every # seconds",
        utility_flask_charges,
    ),
    (
        "life flasks gain # charge every # seconds",
        life_flask_charges,
    ),
    (
        "life flasks gain # charges every # seconds",
        life_flask_charges,
    ),
    (
        "while on low life, life flasks gain # charges every # seconds",
        low_life_life_flask_charges,
    ),
    (
        "life flasks gain # charge every # seconds if you haven't used a life flask recently",
        unused_life_flask_charges,
    ),
    (
        "life flasks gain # charges every # seconds if you haven't used a life flask recently",
        unused_life_flask_charges,
    ),
    (
        "mana flasks gain # charge every # seconds",
        mana_flask_charges,
    ),
    (
        "mana flasks gain # charges every # seconds",
        mana_flask_charges,
    ),
    (
        "flasks gain # charges per empty flask slot every # seconds",
        charges_per_empty_slot,
    ),
    (
        "effect is not removed when unreserved mana is filled",
        |_| vec![Mod::flag("ManaFlaskEffectNotRemoved")],
    ),
    (
        "mana flask effects are not removed when unreserved mana is filled",
        |_| vec![Mod::flag("ManaFlaskEffectNotRemoved")],
    ),
    (
        "life flask effects are not removed when unreserved life is filled",
        |_| vec![Mod::flag("LifeFlaskEffectNotRemoved")],
    ),
];

fn immune_while_using_flask(stat: &str) -> Vec<Mod> {
    vec![Mod::flag(stat).with_tag(ModTag::condition("UsingFlask"))]
}

/// Flask lines that grant immunity to an ailment (`ModParser.lua:5002`).
pub(in crate::mod_parser) static FLASK_IMMUNITY_SPECIALS: &[(&str, Build)] = &[
    (
        "grants immunity to ignite for # seconds if used while ignited",
        |_| immune_while_using_flask("IgniteImmune"),
    ),
    (
        "grants immunity to bleeding for # seconds if used while bleeding",
        |_| immune_while_using_flask("BleedImmune"),
    ),
    (
        "grants immunity to corrupted blood for # seconds if used while affected by corrupted blood",
        |_| immune_while_using_flask("CorruptedBloodImmune"),
    ),
    (
        "grants immunity to poison for # seconds if used while poisoned",
        |_| immune_while_using_flask("PoisonImmune"),
    ),
    (
        "grants immunity to freeze for # seconds if used while frozen",
        |_| immune_while_using_flask("FreezeImmune"),
    ),
    (
        "grants immunity to chill for # seconds if used while chilled",
        |_| immune_while_using_flask("ChillImmune"),
    ),
    (
        "grants immunity to shock for # seconds if used while shocked",
        |_| immune_while_using_flask("ShockImmune"),
    ),
];

const ELEMENTS: [&str; 3] = ["Lightning", "Cold", "Fire"];

/// One modifier per element, active when the element's uncapped resistance is the lowest
/// (`upper`) or highest of the three. Ties pass (`ModParser.lua:5231-5240`).
fn per_extreme_resist(stat_suffix: &str, mod_type: ModType, value: f64, upper: bool) -> Vec<Mod> {
    ELEMENTS
        .iter()
        .map(|element| {
            let stat = format!("{element}ResistTotal");
            ELEMENTS.iter().filter(|other| *other != element).fold(
                Mod::number(&format!("{element}{stat_suffix}"), mod_type, value),
                |m, other| {
                    m.with_tag(ModTag::StatThreshold(StatThresholdTag {
                        stat: stat.clone(),
                        threshold: 0.0,
                        upper,
                        threshold_stat: Some(format!("{other}ResistTotal")),
                    }))
                },
            )
        })
        .collect()
}

fn lowest_resist_damage_taken(c: &Captures) -> Vec<Mod> {
    per_extreme_resist("DamageTaken", ModType::Inc, -num(c), true)
}

fn highest_resist_penetration(c: &Captures) -> Vec<Mod> {
    per_extreme_resist("Penetration", ModType::Base, num(c), false)
}

/// The Wise Oak lines that depend on the lowest or highest uncapped elemental resistance.
pub(in crate::mod_parser) static FLASK_RESIST_SPECIALS: &[(&str, Build)] = &[
    (
        "during effect, #% reduced damage taken of each element for which your uncapped elemental resistance is lowest",
        lowest_resist_damage_taken,
    ),
    (
        "during flask effect, #% reduced damage taken of each element for which your uncapped elemental resistance is lowest",
        lowest_resist_damage_taken,
    ),
    (
        "during effect, damage penetrates #% resistance of each element for which your uncapped elemental resistance is highest",
        highest_resist_penetration,
    ),
    (
        "during flask effect, damage penetrates #% resistance of each element for which your uncapped elemental resistance is highest",
        highest_resist_penetration,
    ),
    (
        "during effect, damage penetrates #% of resistance of each element for which your uncapped elemental resistance is highest",
        highest_resist_penetration,
    ),
    (
        "during flask effect, damage penetrates #% of resistance of each element for which your uncapped elemental resistance is highest",
        highest_resist_penetration,
    ),
];

pub(in crate::mod_parser) static SHRINE_SPECIALS: &[(&str, Build)] = &[
    ("you have * shrine buff", shrine_buff),
    (
        "you have * shrine buff while affected by no flasks",
        shrine_buff_without_flasks,
    ),
    (
        "players have * shrine buff while affected by no flasks",
        shrine_buff_without_flasks,
    ),
];
