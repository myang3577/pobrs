//! Whole-line specials for attribute bonuses, Intensity limits, support effects, Malediction,
//! damage taken as another type, and enemy debuffs from ailments (`ModParser.lua:3806, 4430-4436`).

use pob_core::mod_db::{Mod, ModTag, ModType};

use super::super::extra::title;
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

fn enemy_condition(var: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some("enemy".to_owned()),
        var: Some(var.to_owned()),
        neg: false,
    }
}

/// Enemies that you ignite take increased damage (`EnemyModifier` of `DamageTaken`).
fn ignited_enemies_take_damage(c: &Captures) -> Vec<Mod> {
    let inner = Mod::number("DamageTaken", ModType::Inc, num(c));
    vec![wrap_aura_mod(
        inner,
        "EnemyModifier",
        false,
        vec![enemy_condition("Ignited")],
    )]
}

fn ignited_enemies_convert_physical(c: &Captures) -> Vec<Mod> {
    vec![wrap_aura_mod(
        Mod::number("PhysicalDamageConvertToFire", ModType::Base, num(c)),
        "EnemyModifier",
        false,
        vec![enemy_condition("Ignited")],
    )]
}

/// Covers enemies in ash or frost (`CoveredInAshEffect`, `CoveredInFrostEffect`). The effect is a
/// fixed 20 and ignores the duration of the line.
fn covered_in(effect: &str, tags: Vec<ModTag>) -> Vec<Mod> {
    let mut m = Mod::number(effect, ModType::Base, 20.0);
    m.tags = tags;
    vec![m]
}

/// `#% of <type> and <type> damage from hits taken as <type> damage` (`ModParser.lua:5487`).
fn two_types_from_hits_taken_as(c: &Captures) -> Vec<Mod> {
    let (Some(to), Some(sources)) = (c.texts.get(2), c.texts.get(..2)) else {
        return Vec::new();
    };
    let name = |from: &String| format!("{}DamageFromHitsTakenAs{}", title(from), title(to));
    sources
        .iter()
        .map(|from| Mod::number(&name(from), ModType::Base, num(c)))
        .collect()
}

pub(in crate::mod_parser) static ATTRIBUTE_SPECIALS: &[(&str, Build)] = &[
    (
        "enemies ignited by you have #% of physical damage they deal converted to fire",
        ignited_enemies_convert_physical,
    ),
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
        "enemies ignited by you during effect take #% increased damage",
        ignited_enemies_take_damage,
    ),
    (
        "enemies ignited by you during flask effect take #% increased damage",
        ignited_enemies_take_damage,
    ),
    (
        "left ring slot: cover enemies in ash for # seconds when you ignite them",
        |_| {
            covered_in(
                "CoveredInAshEffect",
                vec![ModTag::SlotNumber { num: 1 }, enemy_condition("Ignited")],
            )
        },
    ),
    (
        "right ring slot: cover enemies in frost for # seconds when you freeze them",
        |_| {
            covered_in(
                "CoveredInFrostEffect",
                vec![ModTag::SlotNumber { num: 2 }, enemy_condition("Frozen")],
            )
        },
    ),
    (
        "cover enemies in ash for # seconds when you ignite them",
        |_| covered_in("CoveredInAshEffect", vec![enemy_condition("Ignited")]),
    ),
    (
        "cover enemies in frost for # seconds when you freeze them",
        |_| covered_in("CoveredInFrostEffect", vec![enemy_condition("Frozen")]),
    ),
    ("nearby enemies are covered in ash", |_| {
        covered_in("CoveredInAshEffect", Vec::new())
    }),
    ("your warcries cover enemies in ash for # seconds", |_| {
        covered_in(
            "CoveredInAshEffect",
            vec![ModTag::condition("UsedWarcryRecently")],
        )
    }),
    (
        "#% of @ and @ damage from hits taken as @ damage",
        two_types_from_hits_taken_as,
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
