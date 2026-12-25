//! The unarmed attack of the class of the build (`data.unarmedWeaponData`), from the client
//! `Characters` table.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::SkillDef;

use super::super::mechanics::WEAPON_DAMAGE_COUNT;
use crate::calc::items::Weapon;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill, SkillSetup};

const ONE_HAND_MACE: &str = "One Hand Mace";

/// The unarmed attack of the class of the build.
pub(in crate::calc::offense) fn unarmed_weapon(env: &Env, constants: &Poe2Constants) -> Weapon {
    let class = constants.characters.get(env.class_id);
    let crit = constants.character.unarmed_base_critical_strike_chance / 100.0;
    let mut damage = vec![(0.0, 0.0); WEAPON_DAMAGE_COUNT];
    damage[0] = class.map_or((0.0, 0.0), |class| {
        (f64::from(class.min_damage), f64::from(class.max_damage))
    });
    Weapon {
        kind: "None".to_owned(),
        type_info: None,
        damage,
        crit_chance: crit,
        attack_rate: class.map_or(0.0, |class| class.unarmed_attack_rate),
        local_speed_inc: 0.0,
        range: 6.0,
        reload_time: None,
        accuracy: 0.0,
    }
}

/// The unarmed attack with the damage of Facebreaker, for a skill that a One Hand Mace can use
/// (`CalcSetup.lua:2319-2325`, `CalcOffence.lua:2780-2785`).
pub(in crate::calc::offense) fn facebreaker_weapon(
    env: &Env,
    skill: &SkillDef,
    setup: &SkillSetup,
    unarmed: &Weapon,
) -> Option<Weapon> {
    let cfg = EvalConfig::default();
    if env.gear.weapon.is_some()
        || setup.skill_flags.contains("unarmed")
        || !skill.weapon_types.iter().any(|kind| kind == ONE_HAND_MACE)
        || !env.db.flag(&["UseFacebreakerItemDamage"], &cfg)
    {
        return None;
    }
    let bound = |kind: &str, bound: &str| {
        let name = format!("Facebreaker{kind}{bound}");
        env.db.sum(ModType::Base, &[name.as_str()], &cfg)
    };
    Some(Weapon {
        damage: ["Physical", "Fire", "Cold", "Lightning", "Chaos"]
            .into_iter()
            .map(|kind| (bound(kind, "Min"), bound(kind, "Max")))
            .collect(),
        ..unarmed.clone()
    })
}

/// The physical damage that Hollow Palm Technique adds to skills that would use a Quarterstaff
/// (`CalcActiveSkill.lua:969-976`).
pub(in crate::calc::offense) fn hollow_palm_mods(
    db: &ModDB<'_>,
    cfg: &EvalConfig,
    skill: &SkillDef,
    level: u32,
    constants: &Poe2Constants,
) -> Vec<Mod> {
    let uses = |weapon: &str| skill.weapon_types.iter().any(|kind| kind == weapon);
    let facebreaker =
        uses(ONE_HAND_MACE) && db.flag(&["UseFacebreakerItemDamage"], &EvalConfig::default());
    if !db.get_condition("HollowPalm", &EvalConfig::default())
        || facebreaker
        || !(uses("Quarterstaff") || db.flag(&["UseHollowPalmDamage"], cfg))
    {
        return Vec::new();
    }
    let damage = usize::try_from(level.saturating_sub(1))
        .ok()
        .and_then(|index| constants.hollow_palm_added_phys.get(index));
    let [min, max] = damage.copied().unwrap_or_default();
    [("PhysicalMin", min), ("PhysicalMax", max)]
        .into_iter()
        .map(|(name, value)| {
            Mod::number(name, ModType::Base, value)
                .with_flags(ModFlags::ATTACK)
                .with_source("Hollow Palm Technique")
        })
        .collect()
}

/// Concoctions require an empty main hand but supply their own damage and attack time
/// (`CalcActiveSkill.lua:568-573`).
pub(in crate::calc::offense) fn apply_replace_unarmed(
    env: &Env,
    main: &MainSkill<'_>,
    main_weapon: &Weapon,
    constants: &Poe2Constants,
    setup: &mut SkillSetup,
    level_bonus: f64,
) -> u32 {
    let level = skill::gem_level(
        main.skill,
        main.gem,
        level_bonus + setup.support_level_bonus,
    );
    if main_weapon.kind != "None"
        || !(setup.skill_flags.contains("attack") || setup.skill_flags.contains("dotFromAttack"))
    {
        return level;
    }
    let Some(set) = main.skill.stat_sets.get(setup.stat_set_index) else {
        return level;
    };
    let quality = main.gem.and_then(|g| g.quality).unwrap_or(0) + setup.support_quality_bonus;
    let stats = skill::instance_stats(
        main.skill,
        set,
        level,
        quality,
        env.gemling_quality(),
        constants.game_constants.skill_damage_base_effectiveness,
        main.minion.map(|m| f64::from(m.level)),
    );
    let replaces = stats
        .get("replace_main_hand_unarmed_attack_stats_with_nothing_type")
        .is_some_and(|&v| (v - 1.0).abs() < f64::EPSILON);
    let attack_time = stats
        .get("main_hand_base_weapon_attack_duration_ms")
        .copied()
        .filter(|&ms| ms > 0.0);
    if replaces && let Some(attack_time) = attack_time {
        setup.skill_flags.insert("replaceUnarmed".to_owned());
        setup.data.insert("attackTime".to_owned(), attack_time);
    }
    level
}

/// Synthetic weapon for unarmed attacks that supply their own damage and attack time
/// (`skillFlags.replaceUnarmed` upstream, used by Concoctions).
pub(in crate::calc::offense) fn replaced_unarmed_weapon(attack_time_ms: f64) -> Weapon {
    Weapon {
        kind: "None".to_owned(),
        type_info: None,
        damage: vec![(0.0, 0.0); WEAPON_DAMAGE_COUNT],
        crit_chance: 0.0,
        attack_rate: 1000.0 / attack_time_ms,
        local_speed_inc: 0.0,
        range: 0.0,
        reload_time: None,
        accuracy: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use pob_data_gen::constants::CharacterClasses;

    use super::*;

    fn unarmed(class_id: u32, constants: &Poe2Constants) -> Weapon {
        let mut env = Env::new(constants, &crate::mod_parser::ModParser::empty());
        env.class_id = class_id;
        unarmed_weapon(&env, constants)
    }

    /// Upstream copies a maximum of 6 for class id 0 (which it calls Scion) and has no Templar
    /// row; the client has 8 for the Marauder (id 0) and 6 for the Templar (id 5).
    #[test]
    fn the_marauder_and_the_templar_use_the_client_damage() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants().map_err(|err| err.to_string())?;
        for (class_id, max) in [(0, 8.0), (5, 6.0), (7, 5.0)] {
            let weapon = unarmed(class_id, &constants);
            assert_eq!(weapon.damage[0], (2.0, max), "class {class_id}");
            assert!((weapon.attack_rate - 1.65).abs() < 1e-12);
        }
        Ok(())
    }

    #[test]
    fn the_unarmed_attack_follows_the_exported_class_row() -> Result<(), String> {
        let mut constants = pob_fixtures::poe2_constants().map_err(|err| err.to_string())?;
        let mut marauder = constants.characters.get(0).cloned().ok_or("no Marauder")?;
        (
            marauder.min_damage,
            marauder.max_damage,
            marauder.unarmed_attack_rate,
        ) = (3, 12, 2.0);
        constants.characters = CharacterClasses::try_from(vec![marauder])?;
        let weapon = unarmed(0, &constants);
        assert_eq!(weapon.damage[0], (3.0, 12.0));
        assert!((weapon.attack_rate - 2.0).abs() < 1e-12);
        Ok(())
    }
}
