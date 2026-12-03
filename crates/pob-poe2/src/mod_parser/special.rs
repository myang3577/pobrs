//! Lines with fixed wording that name their own mods (`specialModList` upstream).

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModFlags, ModTag, ModType, ModValue};

use super::ParseResult;
use crate::calc::skill_type_id;

/// Mods of a line with a fixed wording. `#` in a template stands for a number.
enum Special {
    /// One `Base` mod per name, valued with the number of the line.
    Base(&'static [&'static str]),
    /// One `Base` mod per name, valued with `-number`.
    NegBase(&'static [&'static str]),
    /// One `Inc` mod per name, valued with the number of the line.
    Increased(&'static [&'static str]),
    /// One `Inc` mod per name, valued with `-number`.
    Reduced(&'static [&'static str]),
    /// One `Max` mod with a fixed value.
    Maximum(&'static str, f64),
    /// One `Base` mod per name, with a fixed value.
    Fixed(&'static [(&'static str, f64)]),
    /// An `Override` mod with a fixed value, and optional flags.
    Override(&'static str, f64, &'static [&'static str]),
    /// An `Override` mod valued with the number of the line.
    OverrideValue(&'static str),
    /// An `Override` mod valued with the number and gated on a `SkillType`.
    OverrideSkillType(&'static str, &'static str),
    /// An `Inc` mod valued with the number and gated on a `SkillType`.
    IncreasedSkillType(&'static str, &'static str),
    /// A `SkillData` `List` entry (key) valued with the number and gated on a `SkillType`.
    SkillDataSkillType(&'static str, &'static str),
    /// Flags only.
    Flags(&'static [&'static str]),
    /// A flag gated on a `SkillType`.
    FlagSkillType(&'static str, &'static str),
    /// Fixed `More` mods and flags.
    MoreAndFlags(&'static [(&'static str, f64)], &'static [&'static str]),
    /// One `More` mod per name, valued with the number of the line.
    More(&'static [&'static str]),
}

/// Fixed wordings, in lower case.
static SPECIALS: &[(&str, Special)] = &[
    (
        "convert #% of maximum energy shield to maximum mana",
        Special::Base(&["EnergyShieldConvertToMana"]),
    ),
    (
        "converts all energy shield to mana",
        Special::Fixed(&[("EnergyShieldConvertToMana", 100.0)]),
    ),
    (
        "#% of maximum life converted to energy shield",
        Special::Base(&["LifeConvertToEnergyShield"]),
    ),
    (
        "convert all armour to evasion rating",
        Special::Fixed(&[("ArmourConvertToEvasion", 100.0)]),
    ),
    (
        "converts all evasion rating to armour",
        Special::Fixed(&[("EvasionConvertToArmour", 100.0)]),
    ),
    ("removes all mana", Special::Override("Mana", 0.0, &[])),
    ("you have no mana", Special::Override("Mana", 0.0, &[])),
    ("you have no spirit", Special::Override("Spirit", 0.0, &[])),
    (
        "no inherent mana regeneration",
        Special::Flags(&["Condition:NoInherentManaRegen"]),
    ),
    (
        "your life cannot change while you have energy shield",
        Special::Flags(&["EternalLife"]),
    ),
    (
        "maximum block chance is #%",
        Special::OverrideValue("BlockChanceMax"),
    ),
    (
        "you take #% of damage from blocked hits",
        Special::Base(&["BlockEffect"]),
    ),
    (
        "skill mana costs converted to life costs",
        Special::Fixed(&[("HybridManaAndLifeCost_Life", 100.0)]),
    ),
    (
        "all mage's legacies have #% increased effect per duplicate mage's legacy you have",
        Special::Increased(&["MagesLegacyEffect"]),
    ),
    (
        "removes all mana. spend life instead of mana for skills",
        Special::Override("Mana", 0.0, &["CostLifeInsteadOfMana"]),
    ),
    // `ModCache.lua:8574` overrides Life. The keystone's other line sets `ChaosInoculation`.
    ("maximum life is 1", Special::Override("Life", 1.0, &[])),
    (
        "gain no inherent bonus from strength",
        Special::Flags(&["NoStrBonusToLife"]),
    ),
    (
        "gain no inherent bonus from intelligence",
        Special::Flags(&["NoIntBonusToMana"]),
    ),
    ("onslaught", Special::Flags(&["Condition:Onslaught"])),
    (
        "gain the benefits of bonded modifiers on runes and idols",
        Special::Flags(&["CanUseBonded"]),
    ),
    (
        "maximum life becomes 1, immune to chaos damage",
        Special::MoreAndFlags(&[("ChaosDamageTaken", -100.0)], &["ChaosInoculation"]),
    ),
    (
        "immune to chaos damage",
        Special::MoreAndFlags(&[("ChaosDamageTaken", -100.0)], &["ChaosInoculation"]),
    ),
    (
        "immune to chaos damage and bleeding",
        Special::MoreAndFlags(
            &[("ChaosDamageTaken", -100.0)],
            &["ChaosInoculation", "BleedImmune"],
        ),
    ),
    (
        "all damage is taken from mana before life",
        Special::Fixed(&[("DamageTakenFromManaBeforeLife", 100.0)]),
    ),
    (
        "inherent life granted by strength is halved",
        Special::Flags(&["HalvesLifeFromStrength"]),
    ),
    (
        "has +# to evasion rating per player level",
        Special::Base(&["EvasionPerLevel"]),
    ),
    (
        "has +# to maximum energy shield per player level",
        Special::Base(&["EnergyShieldPerLevel"]),
    ),
    (
        "has #% increased elemental damage",
        Special::Increased(&["LocalElementalDamage"]),
    ),
    (
        "action speed cannot be modified to below base value",
        Special::Maximum("MinimumActionSpeed", 100.0),
    ),
    (
        "cannot be slowed to below base speed",
        Special::Maximum("MinimumActionSpeed", 100.0),
    ),
    (
        "your speed is unaffected by slows",
        Special::Flags(&["UnaffectedBySlows"]),
    ),
    (
        "cannot recover life other than from leech",
        Special::Flags(&["CannotRecoverLifeOutsideLeech", "NoLifeRegen"]),
    ),
    ("cannot be stunned", Special::Flags(&["StunImmune"])),
    ("culling strike", Special::Flags(&["CanCull"])),
    ("cannot leech life", Special::Flags(&["CannotLeechLife"])),
    ("cannot leech mana", Special::Flags(&["CannotLeechMana"])),
    (
        "#% increased minion duration",
        Special::IncreasedSkillType("Duration", "CreatesMinion"),
    ),
    (
        "increases and reductions to projectile speed also apply to damage with bows",
        Special::Flags(&["ProjectileSpeedAppliesToBowDamage"]),
    ),
    ("immune to hinder", Special::Flags(&["HinderImmune"])),
    ("you cannot be hindered", Special::Flags(&["HinderImmune"])),
    ("immune to maim", Special::Flags(&["MaimImmune"])),
    ("you cannot be maimed", Special::Flags(&["MaimImmune"])),
    (
        "cannot be knocked back",
        Special::Flags(&["KnockbackImmune"]),
    ),
    (
        "corrupted blood cannot be inflicted on you",
        Special::Flags(&["CorruptedBloodImmune"]),
    ),
    ("immune to exposure", Special::Flags(&["ExposureImmune"])),
    ("immune to freeze", Special::Flags(&["FreezeImmune"])),
    ("immune to chill", Special::Flags(&["ChillImmune"])),
    ("immune to ignite", Special::Flags(&["IgniteImmune"])),
    ("immune to shock", Special::Flags(&["ShockImmune"])),
    ("immune to poison", Special::Flags(&["PoisonImmune"])),
    ("immune to bleeding", Special::Flags(&["BleedImmune"])),
    (
        "you are immune to bleeding",
        Special::Flags(&["BleedImmune"]),
    ),
    (
        "effect is not removed when unreserved life is filled",
        Special::Flags(&["LifeFlaskEffectNotRemoved"]),
    ),
    (
        "life flask effects are not removed when unreserved life is filled",
        Special::Flags(&["LifeFlaskEffectNotRemoved"]),
    ),
    (
        "effect is not removed when unreserved mana is filled",
        Special::Flags(&["ManaFlaskEffectNotRemoved"]),
    ),
    (
        "ignore all movement penalties from armour",
        Special::Flags(&["Condition:IgnoreMovementPenalties"]),
    ),
    (
        "cannot recharge energy shield",
        Special::Flags(&["NoEnergyShieldRecharge"]),
    ),
    (
        "energy shield does not recharge",
        Special::Flags(&["NoEnergyShieldRecharge"]),
    ),
    (
        "cannot have energy shield",
        Special::Flags(&["CannotHaveES"]),
    ),
    (
        "enemy critical hit chance against you is unlucky",
        Special::Flags(&["EnemyUnluckyCrit"]),
    ),
    (
        "hits have #% increased critical hit chance against you",
        Special::Increased(&["EnemyCritChance"]),
    ),
    (
        "hits have #% reduced critical hit chance against you",
        Special::Reduced(&["EnemyCritChance"]),
    ),
    (
        "hits against you have #% reduced critical damage bonus",
        Special::Reduced(&["EnemyHitCritMultiplier"]),
    ),
    (
        "hits against you have #% increased critical damage bonus",
        Special::Increased(&["EnemyHitCritMultiplier"]),
    ),
    (
        "hits against you have no critical damage bonus",
        Special::Fixed(&[("ReduceCritExtraDamage", 100.0)]),
    ),
    (
        "you take #% reduced extra damage from critical hits",
        Special::Base(&["ReduceCritExtraDamage"]),
    ),
    (
        "you take #% increased extra damage from critical hits",
        Special::NegBase(&["ReduceCritExtraDamage"]),
    ),
    (
        "take no extra damage from critical hits",
        Special::Fixed(&[("ReduceCritExtraDamage", 100.0)]),
    ),
    (
        "your critical damage bonus is #%",
        Special::OverrideValue("CritMultiplier"),
    ),
    (
        "base critical hit chance for spells is #%",
        Special::OverrideSkillType("CritChanceBase", "Spell"),
    ),
    (
        "mana reservation of herald skills is always #%",
        Special::SkillDataSkillType("ManaReservationPercentForced", "Herald"),
    ),
    (
        "#% increased bonuses gained from equipped quiver",
        Special::Increased(&["EffectOfBonusesFromQuiver"]),
    ),
    (
        "bifurcates critical hits",
        Special::Flags(&["BifurcateCrit"]),
    ),
    (
        "inevitable critical hits",
        Special::Flags(&["InevitableCriticalHits"]),
    ),
    (
        "chance to hit with attacks can exceed 100%",
        Special::FlagSkillType("Condition:HitChanceCanExceed100", "Attack"),
    ),
    (
        "gain deflection rating equal to #% of evasion rating",
        Special::Base(&["EvasionGainAsDeflection"]),
    ),
    (
        "gain deflection rating equal to #% of armour",
        Special::Base(&["ArmourGainAsDeflection"]),
    ),
    (
        "gain #% of maximum life as extra maximum runic ward",
        Special::Base(&["LifeGainAsWard"]),
    ),
    (
        "chance to deflect is lucky",
        Special::Flags(&["DeflectIsLucky"]),
    ),
    (
        "prevent #% of damage from deflected hits",
        Special::Base(&["DeflectEffect"]),
    ),
    (
        "has no attribute requirements",
        Special::Flags(&["NoAttributeRequirements"]),
    ),
    (
        "ignore attribute requirements",
        Special::Flags(&["IgnoreAttributeRequirements"]),
    ),
    (
        "attribute requirements of gems can be satisfied by your highest attribute",
        Special::Flags(&["GemAttributeRequirementsSatisfiedByHighestAttribute"]),
    ),
    (
        "equipment and skill gems have #% reduced attribute requirements",
        Special::Reduced(&["GlobalAttributeRequirements"]),
    ),
    (
        "equipment and skill gems have #% increased attribute requirements",
        Special::Increased(&["GlobalAttributeRequirements"]),
    ),
    (
        "skill gems have #% more attribute requirements",
        Special::More(&["GlobalGemAttributeRequirements"]),
    ),
    (
        "skill gems have no attribute requirements",
        Special::MoreAndFlags(&[("GlobalGemAttributeRequirements", -100.0)], &[]),
    ),
    (
        "triple attribute requirements of martial weapons",
        Special::MoreAndFlags(&[("GlobalWeaponAttributeRequirements", 200.0)], &[]),
    ),
    (
        "strength can satisfy other attribute requirements of melee weapons and melee skills",
        Special::Flags(&["StrengthSatisfiesMeleeWeaponsAndSkills"]),
    ),
];

/// Reads the number of `line` for a `template` with one `#`. A template without `#` gives 0.
fn match_template(line: &str, template: &str) -> Option<f64> {
    let Some((head, tail)) = template.split_once('#') else {
        return (line == template).then_some(0.0);
    };
    let number = line.strip_prefix(head)?.strip_suffix(tail)?;
    number.strip_prefix('+').unwrap_or(number).parse().ok()
}

/// Parses `#% of <src> damage [from hits ]taken as <dst> damage` and excess-hit-to-crit lines.
pub(super) fn parse_extra_special(lower: &str) -> Option<ParseResult> {
    if let Some(num) = match_template(
        lower,
        "gain additional critical hit chance equal to #% of excess chance to hit with attacks",
    ) {
        return Some(ParseResult {
            mods: vec![
                Mod::number("CritChance", ModType::Base, 0.01 * num)
                    .with_flags(ModFlags::NONE)
                    .with_tag(ModTag::multiplier("ExcessHitChance"))
                    .with_tag(ModTag::SkillType {
                        skill_type: skill_type_id("Attack"),
                        neg: false,
                    }),
            ],
            unparsed_remainder: None,
        });
    }
    if let Some(flask) = lower.strip_prefix("legacy of ")
        && !flask.is_empty()
        && flask.chars().all(|c| c.is_ascii_alphabetic())
    {
        let mut chars = flask.chars();
        let name = chars
            .next()
            .map_or_default(|c| c.to_uppercase().chain(chars).collect::<String>());
        return Some(ParseResult {
            mods: vec![
                Mod::number(&format!("LegacyOf{name}"), ModType::Base, 1.0),
                Mod::flag("MagebloodEquipped"),
            ],
            unparsed_remainder: None,
        });
    }
    parse_taken_as(lower).or_else(|| super::special_extra::parse_real_build_line(lower))
}

pub(super) fn damage_type_name(word: &str) -> Option<&'static str> {
    match word {
        "physical" => Some("Physical"),
        "fire" => Some("Fire"),
        "cold" => Some("Cold"),
        "lightning" => Some("Lightning"),
        "chaos" => Some("Chaos"),
        _ => None,
    }
}

fn parse_taken_as(lower: &str) -> Option<ParseResult> {
    let (num_str, rest) = lower.split_once("% of ")?;
    let amount: f64 = num_str.parse().ok()?;
    let (src_word, tail) = rest.split_once(" damage ")?;
    let src = damage_type_name(src_word)?;
    let (from_hits, after_taken) = if let Some(s) = tail.strip_prefix("from hits taken as ") {
        (true, s)
    } else {
        let s = tail.strip_prefix("taken as ")?;
        (false, s)
    };
    let kind = if from_hits {
        "DamageFromHitsTakenAs"
    } else {
        "DamageTakenAs"
    };
    if after_taken == "damage of a random element" {
        let share = amount / 3.0;
        let mods = ["Fire", "Cold", "Lightning"]
            .into_iter()
            .map(|dst| Mod::number(&format!("{src}{kind}{dst}"), ModType::Base, share))
            .collect();
        return Some(ParseResult {
            mods,
            unparsed_remainder: None,
        });
    }
    let dst_word = after_taken.strip_suffix(" damage").unwrap_or(after_taken);
    let dst = damage_type_name(dst_word)?;
    Some(ParseResult {
        mods: vec![Mod::number(
            &format!("{src}{kind}{dst}"),
            ModType::Base,
            amount,
        )],
        unparsed_remainder: None,
    })
}

/// Parses a line with a fixed wording. Returns `None` for other lines.
pub(super) fn parse_special_line(lower: &str) -> Option<ParseResult> {
    if let Some(res) = parse_extra_special(lower) {
        return Some(res);
    }
    let (special, number) = SPECIALS
        .iter()
        .find_map(|(template, special)| Some((special, match_template(lower, template)?)))?;
    let mods = match special {
        Special::Base(names) => names
            .iter()
            .map(|name| Mod::number(name, ModType::Base, number))
            .collect(),
        Special::NegBase(names) => names
            .iter()
            .map(|name| Mod::number(name, ModType::Base, -number))
            .collect(),
        Special::Increased(names) => names
            .iter()
            .map(|name| Mod::number(name, ModType::Inc, number))
            .collect(),
        Special::Reduced(names) => names
            .iter()
            .map(|name| Mod::number(name, ModType::Inc, -number))
            .collect(),
        Special::Maximum(name, value) => vec![Mod::number(name, ModType::Max, *value)],
        Special::Fixed(list) => list
            .iter()
            .map(|(name, value)| Mod::number(name, ModType::Base, *value))
            .collect(),
        Special::Override(name, value, flags) => {
            let mut mods = vec![Mod::number(name, ModType::Override, *value)];
            mods.extend(flags.iter().map(|flag| Mod::flag(flag)));
            mods
        }
        Special::OverrideValue(name) => vec![Mod::number(name, ModType::Override, number)],
        Special::OverrideSkillType(name, st) => vec![
            Mod::number(name, ModType::Override, number).with_tag(ModTag::SkillType {
                skill_type: skill_type_id(st),
                neg: false,
            }),
        ],
        Special::IncreasedSkillType(name, st) => vec![
            Mod::number(name, ModType::Inc, number).with_tag(ModTag::SkillType {
                skill_type: skill_type_id(st),
                neg: false,
            }),
        ],
        Special::SkillDataSkillType(key, st) => {
            let entry = BTreeMap::from([
                ("key".to_owned(), ModValue::Text((*key).to_owned())),
                ("value".to_owned(), ModValue::Number(number)),
            ]);
            vec![
                Mod::new("SkillData", ModType::List, ModValue::ListEntry(entry)).with_tag(
                    ModTag::SkillType {
                        skill_type: skill_type_id(st),
                        neg: false,
                    },
                ),
            ]
        }
        Special::Flags(flags) => flags.iter().map(|flag| Mod::flag(flag)).collect(),
        Special::FlagSkillType(flag, st) => vec![Mod::flag(flag).with_tag(ModTag::SkillType {
            skill_type: skill_type_id(st),
            neg: false,
        })],
        Special::MoreAndFlags(more, flags) => {
            let mut mods: Vec<Mod> = more
                .iter()
                .map(|(name, value)| Mod::number(name, ModType::More, *value))
                .collect();
            mods.extend(flags.iter().map(|flag| Mod::flag(flag)));
            mods
        }
        Special::More(names) => names
            .iter()
            .map(|name| Mod::number(name, ModType::More, number))
            .collect(),
    };
    Some(ParseResult {
        mods,
        unparsed_remainder: None,
    })
}
