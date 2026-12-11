//! Config inputs of single skills (`ConfigOptions.lua`).

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModDB, ModStore, ModTag, ModType, ModValue, SkillNameTag};

use super::super::config::Config;

/// Radius of the enemy for each `enemySizePreset`.
const ENEMY_RADII: [(&str, f64); 4] = [
    ("Small", 2.0),
    ("Medium", 3.0),
    ("Large", 5.0),
    ("Huge", 11.0),
];

/// A skill name, and whether the option also applies to its transfigured versions.
type Skill = (&'static str, bool);

/// Inputs that set a `SkillData` value of a skill.
const SKILL_DATA: [(&str, &str, Option<Skill>); 10] = [
    ("detonateDeadCorpseLife", "corpseLife", None),
    (
        "darkPactSkeletonLife",
        "skeletonLife",
        Some(("Dark Bargain", false)),
    ),
    ("hoaOverkill", "hoaOverkill", Some(("Herald of Ash", false))),
    (
        "manabondMissingUnreservedManaPercentage",
        "ManabondMissingUnreservedManaPercentage",
        Some(("Manabond", false)),
    ),
    (
        "MoltenShellDamageMitigated",
        "MoltenShellDamageMitigated",
        Some(("Molten Shell", false)),
    ),
    (
        "ShrapnelBallistaProjectileOverlap",
        "ShrapnelBallistaProjectileOverlap",
        Some(("Shrapnel Ballista", true)),
    ),
    (
        "stormRainBeamOverlap",
        "beamOverlapMultiplier",
        Some(("Storm Rain", false)),
    ),
    (
        "stormRainActiveArrows",
        "activeArrowMultiplier",
        Some(("Storm Rain of the Conduit", false)),
    ),
    (
        "tornadoShotSecondaryHitChance",
        "tornadoShotSecondaryHitChance",
        Some(("Tornado Shot", false)),
    ),
    (
        "toxicRainPodOverlap",
        "podOverlapMultiplier",
        Some(("Toxic Rain", true)),
    ),
];

/// Inputs that let a skill ignore its cooldown, and whether they are on by default.
const COOLDOWN_BYPASS: [(&str, Skill, bool); 4] = [
    ("ColdSnapBypassCD", ("Cold Snap", true), false),
    (
        "ConcPathBypassCD",
        ("Consecrated Path of Endurance", false),
        true,
    ),
    ("FlickerStrikeBypassCD", ("Flicker Strike", true), true),
    ("VigilantStrikeBypassCD", ("Vigilant Strike", false), true),
];

fn skill_tag((name, include_transfigured): Skill) -> ModTag {
    ModTag::SkillName(SkillNameTag {
        skill_names: vec![name.to_owned()],
        neg: false,
        summon_skill: false,
        include_transfigured,
    })
}

/// Adds the modifiers of the config inputs of single skills.
pub(super) fn apply(db: &mut ModDB<'_>, config: &Config) {
    for (input, key, skill) in SKILL_DATA {
        if let Some(value) = config.count(input) {
            let entry = BTreeMap::from([
                ("key".to_owned(), ModValue::Text(key.to_owned())),
                ("value".to_owned(), ModValue::Number(value)),
            ]);
            let mut data = Mod::new("SkillData", ModType::List, ModValue::ListEntry(entry))
                .with_source("Config");
            data.tags.extend(skill.map(skill_tag));
            db.add_mod(data);
        }
    }
    for (input, skill, default) in COOLDOWN_BYPASS {
        if config.flag_or(input, default) {
            db.add_mod(
                Mod::number("CooldownRecovery", ModType::Override, 0.0)
                    .with_source("Config")
                    .with_tag(skill_tag(skill)),
            );
        }
    }
    for input in ["MomentumStacks", "TraumaStacks"] {
        if let Some(stacks) = config.count(input) {
            db.add_mod(
                Mod::number(&format!("Multiplier:{input}"), ModType::Base, stacks)
                    .with_source("Config")
                    .with_tag(ModTag::condition("Combat")),
            );
        }
    }
    add_enemy_radius(db, config);
}

fn add_enemy_radius(db: &mut ModDB<'_>, config: &Config) {
    let preset = config.text("enemySizePreset").unwrap_or("Medium");
    let radius = ENEMY_RADII.iter().find(|(name, _)| *name == preset);
    if let Some((_, radius)) = radius {
        db.add_mod(Mod::number("EnemyRadius", ModType::Base, *radius).with_source("Config"));
    }
    if let Some(radius) = config.input_number("enemyRadius") {
        let radius = radius.max(1.0);
        db.add_mod(Mod::number("EnemyRadius", ModType::Override, radius).with_source("Config"));
    }
}
