//! Level, weapon, and base modifiers of a minion (`CalcActiveSkill.lua:974-1024` and
//! `CalcPerform.lua:1117-1251`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::SkillDef;

use super::super::SkillSetup;
use super::kind::{MinionKind, Origin};
use crate::calc::items::{WEAPON_DAMAGE, Weapon};
use crate::calc::setup::{Env, SPELL_DODGE_CHANCE_MAX, actor_base_mods};
use crate::calc::stat_map;

/// Level of the minions that a skill of level `skill_level` summons, between 1 and 100.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The minion level is a small positive whole number."
)]
pub(in crate::calc) fn minion_level(
    env: &Env,
    setup: &SkillSetup,
    skill_level: u32,
    constants: &Poe2Constants,
) -> u32 {
    let data = |key: &str| setup.data.get(key).copied();
    let set = |key: &str| data(key).filter(|value| *value != 0.0);
    let by_skill_level = || constants.monster_tables.minion_level.at_level(skill_level);
    let level = if set("minionLevelIsEnemyLevel").is_some() {
        f64::from(env.enemy_level)
    } else if set("minionLevelIsTriggeredSkillLevel").is_some() {
        by_skill_level()
    } else if let Some(limit) = set("minionLevelIsPlayerLevel") {
        f64::from(env.level).min(limit)
    } else {
        data("minionLevel").unwrap_or_else(by_skill_level)
    };
    level.clamp(1.0, 100.0) as u32
}

/// Rounds half away from zero to two decimals, as `PoB` `round(value, 2)` does.
fn round_2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Weapon of a minion: its base damage at `level`, spread around the average.
pub(super) fn minion_weapon(
    kind: &MinionKind<'_>,
    level: u32,
    constants: &Poe2Constants,
) -> Weapon {
    let def = kind.def;
    let table = if kind.origin.is_monster() {
        &constants.monster_tables.damage
    } else {
        &constants.monster_tables.ally_damage
    };
    let mut damage = table.at_level(level).floor() * def.damage;
    if !def.base_damage_ignores_attack_speed {
        damage *= def.attack_time;
    }
    let mut damages = vec![(0.0, 0.0); WEAPON_DAMAGE.len()];
    damages[0] = (
        (damage * (1.0 - def.damage_spread)).floor(),
        (damage * (1.0 + def.damage_spread)).floor(),
    );
    Weapon {
        kind: def.weapon_type.clone().unwrap_or_else(|| "None".to_owned()),
        type_info: kind.weapon_type.cloned(),
        damage: damages,
        crit_chance: def.crit_chance.unwrap_or_default(),
        attack_rate: 1.0 / def.attack_time,
        local_speed_inc: 0.0,
        range: def.attack_range.unwrap_or_default(),
        reload_time: None,
        accuracy: 0.0,
    }
}

/// Damage multiplier of monsters, which brings the monster damage table to the level of the table
/// of allied monsters (`hiddenDamageFixup`).
fn monster_damage_more(level: u32, constants: &Poe2Constants) -> f64 {
    let tables = &constants.monster_tables;
    let ratio = tables.ally_damage.at_level(level) / tables.damage.at_level(level);
    (round_2(ratio * constants.misc.specter_beast_damage_fixup) - 1.0) * 100.0
}

/// Base modifiers of a minion of `kind` at `level` that the skill `summon` summons.
pub(super) fn base_mods(
    env: &Env,
    kind: &MinionKind<'_>,
    summon: &SkillDef,
    level: u32,
    constants: &Poe2Constants,
) -> Vec<Mod> {
    let def = kind.def;
    let tables = &constants.monster_tables;
    let base = |name: &str, value: f64| Mod::number(name, ModType::Base, value).with_source("Base");
    let mut mods = actor_base_mods(env, constants);
    mods.extend([
        base("SpellDodgeChanceMax", SPELL_DODGE_CHANCE_MAX),
        base(
            "Life",
            (tables.ally_life.at_level(level) * def.life).floor(),
        ),
        base(
            "Armour",
            (tables.armor.at_level(level) * def.armor.unwrap_or(1.0)).round(),
        ),
        base(
            "Evasion",
            (tables.evasion.at_level(level) * def.evasion.unwrap_or(1.0)).round(),
        ),
        base(
            "CritMultiplier",
            constants.monster.base_critical_hit_damage_bonus
                + constants
                    .player_minion_intrinsic_stats
                    .base_critical_hit_damage_bonus,
        ),
        base("ProjectileCount", 1.0),
        Mod::number(
            "PhysicalHeavyStunBuildup",
            ModType::More,
            constants.monster.physical_hit_damage_stun_multiplier,
        )
        .with_source("Physical Damage"),
        Mod::number(
            "EnemyHeavyStunBuildup",
            ModType::More,
            constants.monster.melee_hit_damage_stun_multiplier,
        )
        .with_source("Melee Damage")
        .with_flags(ModFlags::MELEE),
    ]);
    if let Some(share) = def.energy_shield {
        mods.push(base("LifeConvertToEnergyShield", share * 100.0));
    }
    let resists = match (kind.origin, def.companion) {
        (Origin::Beast, Some(beast)) => [
            beast.fire_resist,
            beast.cold_resist,
            beast.lightning_resist,
            beast.chaos_resist,
        ],
        _ => [
            def.fire_resist,
            def.cold_resist,
            def.lightning_resist,
            def.chaos_resist,
        ],
    };
    for (name, value) in ["FireResist", "ColdResist", "LightningResist", "ChaosResist"]
        .into_iter()
        .zip(resists)
    {
        mods.push(base(name, value));
    }
    mods.extend(damage_mods(kind, summon, level, constants));
    mods.extend(stat_map::convert_static_mods(&def.mod_list, "Minion"));
    mods.extend(player_stat_mods(env, summon));
    mods
}

/// Modifiers of the minion type to its damage.
fn damage_mods(
    kind: &MinionKind<'_>,
    summon: &SkillDef,
    level: u32,
    constants: &Poe2Constants,
) -> Vec<Mod> {
    let mut mods = Vec::new();
    if kind.origin.is_monster() {
        let more = monster_damage_more(level, constants);
        mods.push(Mod::number("Damage", ModType::More, more).with_source("Hidden Level Scaling"));
    }
    // The damage multiplier of the minion scales its added attack damage as well
    // (`CalcActiveSkill.lua:722`).
    if !["Spectre", "Companion"]
        .iter()
        .any(|name| summon.name.contains(name))
    {
        let more = (kind.def.damage - 1.0) * 100.0;
        mods.push(
            Mod::number("AddedDamage", ModType::More, more)
                .with_source("Damage Multiplier")
                .with_flags(ModFlags::ATTACK),
        );
    }
    mods
}

/// Stats of the player that its modifiers give to the minion.
fn player_stat_mods(env: &Env, summon: &SkillDef) -> Vec<Mod> {
    let cfg = EvalConfig::default();
    let val = |name: &str| env.db.combine(&[name], &cfg);
    let mut mods = Vec::new();
    if env.db.flag(&["MinionAccuracyEqualsAccuracy"], &cfg) {
        let per_dex = env
            .db
            .override_val(&["DexAccBonusOverride"], &cfg)
            .and_then(|value| value.as_number())
            .unwrap_or(env.misc.accuracy_per_dex_base);
        let accuracy = val("Accuracy") + val("Dex") * per_dex;
        mods.push(Mod::number("Accuracy", ModType::Base, accuracy).with_source("Player"));
    } else {
        mods.push(Mod::flag("CannotBeEvaded").with_source("Base"));
    }
    let is_companion = summon.skill_types.iter().any(|kind| kind == "Companion");
    for (flag, applies, stat, share) in [
        ("StrengthAddedToMinions", true, "Str", 1.0),
        ("StrengthAddedToCompanions", is_companion, "Str", 1.0),
        ("HalfStrengthAddedToMinions", true, "Str", 0.5),
        ("DexterityAddedToMinions", true, "Dex", 1.0),
        ("DexterityAddedToCompanions", is_companion, "Dex", 1.0),
    ] {
        if applies && env.db.flag(&[flag], &cfg) {
            let value = (val(stat) * share).round();
            mods.push(Mod::number(stat, ModType::Base, value).with_source("Player"));
        }
    }
    mods
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{Mod, ModStore, ModType};
    use pob_data_gen::constants::Poe2Constants;
    use pob_data_gen::game_data::{MinionDef, SkillDef};
    use serde_json::json;

    use super::super::kind::{MinionKind, Origin};
    use super::{base_mods, minion_level, minion_weapon};
    use crate::calc::setup::Env;
    use crate::calc::skill::SkillSetup;

    fn constants() -> Result<Poe2Constants, String> {
        let mut ally = vec![10.0; 20];
        ally[19] = 50.39;
        let mut monster = vec![20.0; 20];
        monster[19] = 100.9;
        pob_fixtures::poe2_constants_with(json!({
            "monster_tables": {
                "monsterAllyDamageTable": ally,
                "monsterDamageTable": monster,
                "minionLevelTable": [1.0, 20.0]
            },
            "misc_constants": { "SpectreBeastDamageFixup": 1.25 }
        }))
        .map_err(|e| e.to_string())
    }

    fn zapper() -> Result<MinionDef, String> {
        serde_json::from_value(json!({
            "fire_resist": 10, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0,
            "companion": { "fire_resist": 50, "cold_resist": 0, "lightning_resist": 0,
                           "chaos_resist": 0, "reservation": 30 },
            "hostile": false, "monster_tags": [], "skill_list": [],
            "name": "Living Lightning", "life": 1.0, "damage": 0.35, "damage_spread": 0.8,
            "attack_time": 2.0, "base_damage_ignores_attack_speed": true
        }))
        .map_err(|e| e.to_string())
    }

    fn summon(name: &str) -> Result<SkillDef, String> {
        serde_json::from_value(pob_fixtures::complete_skill(json!({
            "quality_stats": [], "alt_quality_stats": [], "id": name, "name": name,
            "is_support": false, "skill_types": ["Companion"], "require_skill_types": [],
            "add_skill_types": [], "exclude_skill_types": [], "levels": [], "stat_sets": []
        })))
        .map_err(|e| e.to_string())
    }

    fn value(mods: &[Mod], name: &str, kind: ModType) -> Option<f64> {
        mods.iter()
            .find(|m| m.name == name && m.mod_type == kind)
            .and_then(|m| m.value.as_number())
    }

    #[test]
    fn minion_weapon_floors_spread_base_physical_damage() -> Result<(), String> {
        // Living Lightning at level 20: floor(50.39) = 50, damage = 0.35, spread = 0.8 -> (3, 31).
        let (constants, mut def) = (constants()?, zapper()?);
        let weapon = |def: &MinionDef, origin| {
            minion_weapon(
                &MinionKind {
                    id: "Zapper",
                    def,
                    origin,
                    weapon_type: None,
                },
                20,
                &constants,
            )
        };
        let summoned = weapon(&def, Origin::Summoned);
        assert_eq!(summoned.damage[0], (3.0, 31.0));
        assert_eq!(summoned.attack_rate, 0.5);
        // A specter uses the monster damage table: floor(100.9) = 100.
        assert_eq!(weapon(&def, Origin::Specter).damage[0], (6.0, 63.0));
        def.base_damage_ignores_attack_speed = false;
        assert_eq!(weapon(&def, Origin::Summoned).damage[0], (6.0, 63.0));
        Ok(())
    }

    #[test]
    fn monsters_have_hidden_damage_scaling_and_beast_resistances() -> Result<(), String> {
        let (constants, def) = (constants()?, zapper()?);
        let parser = crate::mod_parser::ModParser::empty();
        let env = Env::new(&constants, &parser);
        let mods = |origin, name: &str| -> Result<Vec<Mod>, String> {
            let kind = MinionKind {
                id: "Zapper",
                def: &def,
                origin,
                weapon_type: None,
            };
            Ok(base_mods(&env, &kind, &summon(name)?, 20, &constants))
        };
        let summoned = mods(Origin::Summoned, "Summon")?;
        assert_eq!(value(&summoned, "Damage", ModType::More), None);
        assert_eq!(value(&summoned, "AddedDamage", ModType::More), Some(-65.0));
        assert_eq!(value(&summoned, "FireResist", ModType::Base), Some(10.0));
        // round(50.39 / 100.9 * 1.25, 2) = 0.62
        let beast = mods(Origin::Beast, "Companion: {0}")?;
        assert_eq!(value(&beast, "Damage", ModType::More), Some(-38.0));
        assert_eq!(value(&beast, "AddedDamage", ModType::More), None);
        assert_eq!(value(&beast, "FireResist", ModType::Base), Some(50.0));
        Ok(())
    }

    fn summoned_zapper(def: &MinionDef) -> MinionKind<'_> {
        MinionKind {
            id: "Zapper",
            def,
            origin: Origin::Summoned,
            weapon_type: None,
        }
    }

    #[test]
    fn minion_accuracy_of_the_player_reads_the_dexterity_bonus() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants_with(json!({
            "misc_constants": { "AccuracyPerDexBase": 5 }
        }))
        .map_err(|e| e.to_string())?;
        let def = zapper()?;
        let kind = summoned_zapper(&def);
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&constants, &parser);
        env.db.add_list(&[
            Mod::flag("MinionAccuracyEqualsAccuracy"),
            Mod::number("Accuracy", ModType::Base, 100.0),
            Mod::number("Dex", ModType::Base, 10.0),
        ]);
        let accuracy = |env: &Env| -> Result<Option<f64>, String> {
            let mods = base_mods(env, &kind, &summon("Summon")?, 20, &constants);
            Ok(value(&mods, "Accuracy", ModType::Base))
        };
        assert_eq!(accuracy(&env)?, Some(150.0));
        env.db
            .add_mod(Mod::number("DexAccBonusOverride", ModType::Override, 2.0));
        assert_eq!(accuracy(&env)?, Some(120.0));
        Ok(())
    }

    #[test]
    fn minion_level_follows_the_skill_the_enemy_or_the_player() -> Result<(), String> {
        let constants = constants()?;
        let parser = crate::mod_parser::ModParser::empty();
        let env = Env {
            level: 30,
            enemy_level: 82,
            ..Env::new(&constants, &parser)
        };
        let level = |data: &[(&str, f64)]| {
            let setup = SkillSetup {
                data: data.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
                ..SkillSetup::default()
            };
            minion_level(&env, &setup, 2, &constants)
        };
        assert_eq!(level(&[]), 20);
        assert_eq!(level(&[("minionLevel", 120.0)]), 100);
        assert_eq!(level(&[("minionLevelIsEnemyLevel", 1.0)]), 82);
        assert_eq!(level(&[("minionLevelIsPlayerLevel", 75.0)]), 30);
        assert_eq!(level(&[("minionLevelIsPlayerLevel", 25.0)]), 25);
        Ok(())
    }

    #[test]
    fn minion_crit_multiplier_reads_exported_intrinsic_stats() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants_with(json!({
            "monster_constants": { "base_critical_hit_damage_bonus": 30 },
            "player_minion_intrinsic_stats": { "base_critical_hit_damage_bonus": 95 }
        }))
        .map_err(|err| err.to_string())?;
        let def = zapper()?;
        let kind = summoned_zapper(&def);
        let parser = crate::mod_parser::ModParser::empty();
        let env = Env::new(&constants, &parser);
        let mods = base_mods(&env, &kind, &summon("Summon")?, 20, &constants);
        assert_eq!(value(&mods, "CritMultiplier", ModType::Base), Some(125.0));
        Ok(())
    }
}
