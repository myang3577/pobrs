//! Totem limit, placement, and modifier outputs of the main skill (`CalcOffence.lua:1918`).

use pob_core::build_xml::GemSpec;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use crate::calc::breakdown::calcs::offense::skill_kinds;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

use super::{
    MainSkill, SkillSetup, effect_level_cfg, gem_def, gem_level, gem_skill, instance_stats,
    link_supports, selected_stat_set_index,
};
use crate::calc::buffs::{merge_mod, scale_in, skill_cfg};
use pob_data_gen::constants::{MonsterTable, Poe2Constants};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use std::collections::BTreeSet;

/// `calcLib.mod` of one stat: increased and more modifiers as one factor.
fn stat_factor(db: &dyn ModStore, cfg: &EvalConfig, stat: &str) -> f64 {
    let inc = db.sum(ModType::Inc, &[stat], cfg);
    db.more(&[stat], cfg) * (1.0 + inc / 100.0)
}

/// Active totem limit of the skill.
pub(in crate::calc) fn active_limit(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let names = ["ActiveTotemLimit", "ActiveBallistaLimit"];
    match db.override_val(&names, cfg) {
        Some(ModValue::Number(n)) => n,
        _ => db.sum(ModType::Base, &names, cfg) * stat_factor(db, cfg, "ActiveTotemLimit"),
    }
}

/// Whether the player uses the skill `main` through a totem. This is the `totem` flag of its setup:
/// a `totem` base flag of its stat set, or a linked support that adds the flag (`addFlags`).
pub(in crate::calc) fn is_totem(main: &MainSkill<'_>, data: &GameDataBundle) -> bool {
    const TOTEM: &str = "totem";
    let set = main
        .skill
        .stat_sets
        .get(selected_stat_set_index(main.skill, main.gem));
    let flags = set.map_or(&[][..], |set| &set.base_flags);
    if flags.iter().any(|flag| flag == TOTEM) {
        return true;
    }
    let mut types = main.skill.skill_types.iter().cloned().collect();
    link_supports(main.group_gems, data, main.skill, &mut types)
        .iter()
        .any(|(support, _)| support.add_flags.iter().any(|flag| flag == TOTEM))
}

/// Number of summoned totems. The configuration input overrides the totem limit.
pub(in crate::calc) fn summoned(env: &Env, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    env.config
        .number("TotemsSummoned")
        .unwrap_or_else(|| active_limit(db, cfg))
}

/// Number of summoned totems of a totem skill, or `None` for any other skill.
pub(in crate::calc) fn active_count(
    env: &Env,
    setup: &SkillSetup,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<f64> {
    setup
        .skill_flags
        .contains("totem")
        .then(|| summoned(env, db, cfg))
}

/// Sets the `TotemsSummoned` stat of a totem skill, which `per Summoned Totem` mods read.
/// Returns whether the skill is a totem skill.
pub(in crate::calc) fn publish_summoned(
    env: &Env,
    setup: &SkillSetup,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
) {
    if setup.skill_flags.contains("totem") {
        let summoned = summoned(env, db, cfg);
        db.state.set_stat("TotemsSummoned", summoned);
    }
}

/// `data.totemLifeMult[activeSkill.skillTotemId]` (`SkillTotemVariations` × `MonsterVarieties`).
fn totem_life_mult(skill: &SkillDef, constants: &Poe2Constants) -> Option<f64> {
    let totem_id = skill.skill_totem_id?;
    constants.totem_life_mult.get(&totem_id).copied()
}

/// Totem monster of a totem skill (`getTotemBaseStats`, `CalcActiveSkill.lua:365,687`).
pub(in crate::calc) struct TotemMonster {
    /// Monster level (`skillData.totemLevel`). Defaults to 1.
    pub level: f64,
    /// `data.totemLifeMult` of the totem type.
    pub life_mult: f64,
    /// Totem limit that the gem that makes the skill a totem skill adds.
    pub limit: Option<Mod>,
}

/// Meta gem whose own stats set the totem limit of the spells that it supports.
const SPELL_TOTEM: &str = "SummonMetaTotemSpellTotemPlayer";

/// Totem limit that the Spell Totem meta gem adds to a supported skill
/// (`CalcActiveSkill.lua:745-752`).
fn spell_totem_limit(
    totem: &SkillDef,
    gem: &GemSpec,
    level: u32,
    include_alt_quality: bool,
) -> Option<Mod> {
    if totem.id != SPELL_TOTEM {
        return None;
    }
    let set = totem.stat_sets.first()?;
    let quality = gem.quality.unwrap_or(0);
    let limit = instance_stats(totem, set, level, quality, include_alt_quality, 1.0, None)
        .remove("base_number_of_totems_allowed")?;
    let source = format!("Skill:{}", totem.id);
    Some(Mod::number("ActiveTotemLimit", ModType::Base, limit).with_source(&source))
}

/// Finds the totem monster of a totem skill. The gem that makes the skill a totem skill, with the
/// gem levels of items, selects the monster level. The totem type comes from the skill, or else
/// from the skill of that gem, such as the meta gem a skill is socketed in.
pub(in crate::calc) fn totem_monster(
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    db: &ModDB<'_>,
    item_levels: f64,
    include_alt_quality: bool,
) -> TotemMonster {
    let has_type = |kind: &str| main.skill.skill_types.iter().any(|t| t == kind);
    let (level, base, limit) = if has_type("SummonsTotem") {
        (
            Some(gem_level(main.skill, main.gem, item_levels)),
            None,
            None,
        )
    } else if has_type("UsedByTotem") {
        // Secondary skills of a totem gem (such as `SiegeBallistaProjectilePlayer`) inherit the
        // `skillTotemId` of their gem's primary granted effect (`CalcActiveSkill.lua:373-376`).
        let base = main.gem.and_then(|gem| gem_skill(data, gem));
        (
            Some(gem_level(main.skill, main.gem, item_levels)),
            base,
            None,
        )
    } else {
        let mut types: BTreeSet<String> = main.skill.skill_types.iter().cloned().collect();
        link_supports(main.group_gems, data, main.skill, &mut types)
            .into_iter()
            .find(|(support, _)| support.add_skill_types.iter().any(|t| t == "UsedByTotem"))
            .map_or((None, None, None), |(support, gem)| {
                // The support belongs to a meta gem, which takes the gem levels of items. The
                // types that the other supports add count as well, as for any skill of the
                // group.
                let source = gem_skill(data, gem).unwrap_or(support);
                let mut types: BTreeSet<String> = source.skill_types.iter().cloned().collect();
                link_supports(main.group_gems, data, source, &mut types);
                let bonus = effect_level_cfg(
                    source,
                    gem_def(data, gem),
                    skill_cfg(source, &types),
                    main.from_item,
                )
                .map_or(0.0, |cfg| db.sum(ModType::Base, &["GemLevel"], &cfg));
                let level = gem_level(support, Some(gem), bonus);
                let limit = spell_totem_limit(source, gem, level, include_alt_quality);
                (Some(level), Some(source), limit)
            })
    };
    let life_mult = totem_life_mult(main.skill, constants)
        .or_else(|| base.and_then(|skill| totem_life_mult(skill, constants)))
        .unwrap_or(1.0);
    TotemMonster {
        // A skill without a totem of a known level gives a totem of monster level 1.
        level: level.map_or(1.0, |level| {
            constants.monster_tables.minion_level.at_level(level)
        }),
        life_mult,
        limit,
    }
}

/// What the life of a totem depends on.
struct TotemLife<'a> {
    /// `skillData.totemLevel`.
    level: Option<f64>,
    /// `data.totemLifeMult` of the totem type.
    life_mult: f64,
    /// Life of allied monsters by level.
    ally_life: &'a MonsterTable,
}

impl TotemLife<'_> {
    /// Life of an allied monster of the totem level (`data.monsterAllyLifeTable`).
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The monster level is a small positive whole number."
    )]
    fn monster_life(&self) -> Option<f64> {
        let level = self.level?.round() as u32;
        Some(self.ally_life.at_level(level))
    }

    /// Base life of the totem monster, scaled by the life multiplier of its totem type
    /// (`data.totemLifeMult`), rounded down.
    fn base(&self) -> Option<f64> {
        Some((self.monster_life()? * self.life_mult).floor())
    }
}

/// Writes the totem outputs of a totem skill.
pub(in crate::calc) fn record(
    out: &mut CalcOutput,
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    constants: &Poe2Constants,
) {
    let life = TotemLife {
        level: setup.data.get("totemLevel").copied(),
        life_mult: setup.data.get("totemLifeMult").copied().unwrap_or(1.0),
        ally_life: &constants.monster_tables.ally_life,
    };
    let base_time = db.sum(ModType::Base, &["TotemPlacementTime"], cfg);
    let action_speed = out.number("ActionSpeedMod").unwrap_or(1.0);
    let speed = if base_time > 0.0 {
        stat_factor(db, cfg, "TotemPlacementSpeed") / base_time * action_speed
    } else {
        0.0
    };
    out.set("TotemPlacementSpeed", speed);
    if speed > 0.0 {
        out.set("TotemPlacementTime", 1.0 / speed);
    }
    out.set("ActiveTotemLimit", active_limit(db, cfg));
    let totems = summoned(env, db, cfg);
    out.set("TotemsSummoned", totems);
    let life_mod = stat_factor(db, cfg, "TotemLife");
    out.set("TotemLifeMod", life_mod);
    let total_life = life.base().map(|base| (base * life_mod).round());
    if let Some(total) = total_life {
        out.set("TotemLife", total);
    }
    for (key, stat) in [
        ("TotemEnergyShield", "TotemEnergyShield"),
        ("TotemBlockChance", "TotemBlockChance"),
        ("TotemArmour", "TotemArmour"),
    ] {
        out.set(key, db.sum(ModType::Base, &[stat], cfg));
    }
    if let Some(b) = out.breakdown() {
        let placement = skill_kinds::TotemPlacement {
            base: if base_time > 0.0 {
                1.0 / base_time
            } else {
                0.0
            },
            modifiers: (
                db.sum(ModType::Inc, &["TotemPlacementSpeed"], cfg),
                db.more(&["TotemPlacementSpeed"], cfg),
            ),
            action_speed,
            speed,
        };
        skill_kinds::totem_placement(b, &placement);
        let configured = env.config.number("TotemsSummoned").is_some();
        skill_kinds::active_totem_limit(b, totems, configured);
        for (name, stat) in [
            ("TotemLifeMod", "TotemLife"),
            ("TotemEnergyShield", "TotemEnergyShield"),
            ("TotemBlockChance", "TotemBlockChance"),
            ("TotemArmour", "TotemArmour"),
        ] {
            skill_kinds::modifiers(b, (db, cfg), name, &[stat]);
        }
        if let (Some(level), Some(total)) = (life.level, total_life) {
            let monster = life.monster_life().unwrap_or(0.0);
            skill_kinds::totem_life(b, (level, monster), (life.life_mult, life_mod), total);
        }
    }
    let action_speed = 1.0
        + env
            .db
            .sum(ModType::Inc, &["TotemActionSpeed"], &EvalConfig::default())
            / 100.0;
    out.set("TotemActionSpeed", action_speed);
}

/// Scale of the totem copy of an aura: `AuraEffect`, `BuffEffect`, `AuraBuffEffect`, and
/// `Magnitude` of the skill, but not the effects on self (`CalcPerform.lua:2358-2361`).
fn aura_scale(skill_db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let names = ["AuraEffect", "BuffEffect", "AuraBuffEffect"];
    let inc = skill_db.sum(ModType::Inc, &names, cfg);
    let scale =
        (1.0 + inc / 100.0) * skill_db.more(&names, cfg) * stat_factor(skill_db, cfg, "Magnitude");
    scale.max(0.0)
}

/// Adds the totem copy of an aura modifier to the merged totem buff of the aura
/// (`CalcPerform.lua:2366-2381`). The copy is the scaled defenses and resistances of the aura,
/// renamed with the `Totem` prefix. The merge keeps the highest value of each modifier.
pub(in crate::calc) fn merge_totem_aura(
    player_db: &ModDB<'_>,
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
    modifier: &Mod,
    dest: &mut Vec<Mod>,
) {
    let is_defense = matches!(
        modifier.name.as_str(),
        "EnergyShield" | "Armour" | "Evasion"
    ) || modifier.name.ends_with("Resist")
        || modifier.name.ends_with("ResistMax");
    if !is_defense {
        return;
    }
    let mut copy = scale_in(player_db, modifier.clone(), aura_scale(skill_db, cfg));
    copy.name = format!("Totem{}", modifier.name);
    merge_mod(dest, copy);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Merged totem copies of the given auras, as skills with the given modifiers cast them.
    fn totem_copies(skill_mods: &[Mod], auras: &[Mod]) -> Vec<Mod> {
        let player_db = ModDB::new();
        let mut skill_db = ModDB::with_parent(&player_db);
        skill_db.add_list(skill_mods);
        let mut dest = Vec::new();
        for aura in auras {
            merge_totem_aura(
                &player_db,
                &skill_db,
                &EvalConfig::default(),
                aura,
                &mut dest,
            );
        }
        dest
    }

    fn number(m: &Mod) -> f64 {
        match m.value {
            ModValue::Number(n) => n,
            _ => f64::NAN,
        }
    }

    #[test]
    fn totem_copy_scales_by_aura_effect_but_not_effect_on_self() {
        let aura = Mod::number("FireResist", ModType::Base, 20.0);
        let skill = [
            Mod::number("AuraEffect", ModType::Inc, 50.0),
            Mod::number("AuraEffectOnSelf", ModType::Inc, 100.0),
            Mod::number("BuffEffectOnSelf", ModType::Inc, 100.0),
            Mod::number("SkillAuraEffectOnSelf", ModType::Inc, 100.0),
        ];
        let copies = totem_copies(&skill, &[aura]);
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].name, "TotemFireResist");
        assert_eq!(number(&copies[0]), 30.0);
    }

    #[test]
    fn totem_copy_scales_by_magnitude_and_ignores_other_modifiers() {
        let skill = [Mod::number("Magnitude", ModType::Inc, 100.0)];
        let auras = [
            Mod::number("Armour", ModType::Base, 10.0),
            Mod::number("Life", ModType::Base, 10.0),
        ];
        let copies = totem_copies(&skill, &auras);
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].name, "TotemArmour");
        assert_eq!(number(&copies[0]), 20.0);
    }

    #[test]
    fn duplicate_totem_auras_merge_to_the_highest_value() {
        let auras = [
            Mod::number("ColdResist", ModType::Base, 20.0),
            Mod::number("ColdResist", ModType::Base, 35.0),
            Mod::number("ColdResist", ModType::Base, 10.0),
        ];
        let copies = totem_copies(&[], &auras);
        assert_eq!(copies.len(), 1);
        assert_eq!(number(&copies[0]), 35.0);
    }

    #[test]
    fn totem_life_mult_reads_exported_constants_by_skill_totem_id() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants_with(serde_json::json!({
            "totem_life_mult": { "15": 1.75 }
        }))
        .map_err(|err| err.to_string())?;
        let mut skill: SkillDef =
            serde_json::from_value(pob_fixtures::complete_skill(serde_json::json!({
                "id": "AnyTotemSkill",
                "name": "Any Totem",
                "is_support": false,
                "skill_totem_id": 15,
                "skill_types": ["SummonsTotem"],
                "require_skill_types": [],
                "add_skill_types": [],
                "exclude_skill_types": [],
                "quality_stats": [],
                "alt_quality_stats": [],
                "levels": [],
                "stat_sets": []
            })))
            .map_err(|err| err.to_string())?;
        assert_eq!(totem_life_mult(&skill, &constants), Some(1.75));
        skill.skill_totem_id = None;
        assert_eq!(totem_life_mult(&skill, &constants), None);
        Ok(())
    }
}
