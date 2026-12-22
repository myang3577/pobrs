//! Base modifiers and weapon of a minion (`calcs.initModDB` in `CalcSetup.lua:34-133`,
//! `initMinionModDB` in `CalcPerform.lua:1193-1267`, and `CalcActiveSkill.lua:761-796`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType};
use pob_data_gen::constants::{MonsterTable, Poe1Constants, Poe1MonsterConstants};

use super::kind::MinionKind;
use crate::calc::buffs::stat_map::convert_static_mods;
use crate::calc::constants::{moving_enemy_bleed_damage, seed_actor, seed_minion_conditions};
use crate::calc::modlib::{self, round};
use crate::calc::setup::Env;
use crate::calc::weapon::WeaponData;

const SOURCE: &str = "Base";

/// Attack time of a monster without one, in seconds.
const SHORTEST_ATTACK_TIME: f64 = 1e-6;

/// Critical strike chance of the attacks of a minion.
const ATTACK_CRIT_CHANCE: f64 = 5.0;

fn base(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Base, value).with_source(SOURCE)
}

/// The life table of the minion. A hostile minion has the life of a monster
/// (`CalcActiveSkill.lua:761-765`).
fn life_table<'c>(kind: &MinionKind<'_>, constants: &'c Poe1Constants) -> &'c MonsterTable {
    let tables = &constants.monster_tables;
    if kind.def.hostile {
        return &tables.life;
    }
    match kind.def.life_scaling.as_deref() {
        Some("AltLife1") => &tables.life_alt_1,
        Some("AltLife2") => &tables.life_alt_2,
        _ if kind.is_specter => &tables.life,
        _ => &tables.ally_life,
    }
}

/// Adds the base modifiers of the minion `kind` at `level` to `db`.
pub(super) fn add_base_mods(db: &mut ModDB<'_>, env: &Env<'_>, kind: &MinionKind<'_>, level: u32) {
    let (def, constants) = (kind.def, env.constants);
    let tables = &constants.monster_tables;
    db.state.set_multiplier("Level", f64::from(level));
    for tag in &def.monster_tags {
        db.state.set_condition(&format!("MonsterTag:{tag}"), true);
    }
    seed_actor(db, constants);
    seed_minion_conditions(db);
    // A hostile minion has the life of a monster of the map level of the enemy
    // (`CalcPerform.lua:1199-1210`).
    let map_life = if def.hostile {
        constants
            .map_level_multipliers
            .life
            .at_level(env.enemy_level)
    } else {
        1.0
    };
    let life = life_table(kind, constants).at_level(level) * def.life * map_life;
    db.add_mod(base("Life", life.floor()));
    if let Some(share) = def.energy_shield {
        let table = if kind.is_specter || def.hostile {
            life_table(kind, constants)
        } else {
            &tables.ally_life
        };
        let ratio = constants.game_constants.energy_shield_ratio_of_life / 100.0;
        let energy_shield = (table.at_level(level) * def.life).floor() * (share * ratio) * map_life;
        db.add_mod(base("EnergyShield", energy_shield.floor()));
    }
    let armor = tables.armor.at_level(level) * def.armor.unwrap_or(1.0);
    let evasion = tables.evasion.at_level(level) * def.evasion.unwrap_or(1.0);
    for (name, value) in [
        ("Armour", round(armor)),
        ("Evasion", round(evasion)),
        ("FireResist", def.fire_resist),
        ("ColdResist", def.cold_resist),
        ("LightningResist", def.lightning_resist),
        ("ChaosResist", def.chaos_resist),
        ("ProjectileCount", 1.0),
    ] {
        db.add_mod(base(name, value));
    }
    db.add_mod(accuracy(env));
    add_monster_constants(db, &constants.monster);
    db.add_mod(moving_enemy_bleed_damage());
    let source = format!("Minion:{}", def.name);
    db.add_list(&convert_static_mods(&def.mod_list, &source));
}

/// Adds the strength that the player gives to its minions.
pub(super) fn add_strength(db: &mut ModDB<'_>, env: &Env<'_>) {
    let global = EvalConfig::default();
    let share = env
        .db
        .sum(ModType::Base, &["StrengthAddedToMinions"], &global);
    if share > 0.0 {
        let player_str = env.db.state.stats.get("Str").copied().unwrap_or(0.0);
        let strength = round(player_str * share / 100.0);
        db.add_mod(Mod::number("Str", ModType::Base, strength).with_source("Player"));
    }
}

/// Adds the share of the resistances that the player gives to its minions.
pub(super) fn add_resistances(db: &mut ModDB<'_>, env: &Env<'_>) {
    let global = EvalConfig::default();
    for entry in env
        .db
        .tabulate(Some(ModType::Base), &["ResistanceAddedToMinions"], &global)
    {
        let Some(share) = entry.value.as_number() else {
            continue;
        };
        for kind in ["Fire", "Cold", "Lightning", "Chaos"] {
            let name = format!("{kind}Resist");
            let own = env.db.state.stats.get(&name).copied().unwrap_or(0.0);
            let added = (own * share / 100.0).floor();
            db.add_mod(Mod::number(&name, ModType::Base, added).with_source("Player"));
        }
    }
}

/// Minion attacks always hit unless the minion uses the accuracy of the player.
fn accuracy(env: &Env<'_>) -> Mod {
    let global = EvalConfig::default();
    if !env.db.flag(&["MinionAccuracyEqualsAccuracy"], &global) {
        return Mod::flag("CannotBeEvaded").with_source("Minion Attacks always hit");
    }
    // Upstream reads the accuracy before it adds the accuracy of the dexterity
    // (`CalcPerform.lua:1215, 2016`).
    let flat: f64 = env
        .db
        .tabulate(Some(ModType::Base), &["Accuracy"], &global)
        .iter()
        .filter(|tab| tab.source_mod.source.as_deref() != Some("Dexterity"))
        .filter_map(|tab| tab.value.as_number())
        .sum();
    let flat = if flat == 0.0 {
        0.0
    } else {
        flat * modlib::modifier(&env.db, &global, &["Accuracy"])
    };
    let dex = modlib::value(&env.db, &global, "Dex");
    let per_dex = env
        .db
        .override_val(&["DexAccBonusOverride"], &global)
        .and_then(|v| v.as_number())
        .unwrap_or(env.constants.misc.accuracy_per_dex_base);
    Mod::number("Accuracy", ModType::Base, flat + dex * per_dex).with_source("Player")
}

/// Monster constants of the minions of the player.
fn add_monster_constants(db: &mut ModDB<'_>, monster: &Poe1MonsterConstants) {
    let number =
        |name: &str, kind: ModType, value: f64| Mod::number(name, kind, value).with_source(SOURCE);
    let power = ModTag::multiplier("PowerCharge");
    let frenzy = ModTag::multiplier("FrenzyCharge");
    let endurance = ModTag::multiplier("EnduranceCharge");
    let mods = [
        base(
            "CritMultiplier",
            monster.base_critical_strike_multiplier - 100.0,
        ),
        base("DotMultiplier", monster.critical_ailment_dot_multiplier)
            .with_tag(ModTag::condition("CriticalStrike")),
        base("MonsterBleedDamage", monster.bleeding_damage_final),
        base("MonsterIgniteDamage", monster.ignite_damage_final),
        base("MonsterPoisonDamage", monster.poison_damage_final),
        base("MaximumFortification", monster.base_max_fortification),
        base("ActiveTrapLimit", monster.base_number_of_traps_allowed),
        base(
            "ActiveMineLimit",
            monster.base_number_of_remote_mines_allowed,
        ),
        base(
            "ActiveBrandLimit",
            monster.base_total_number_of_sigils_allowed,
        ),
        number(
            "CritChance",
            ModType::Inc,
            monster.critical_strike_chance_per_power_charge,
        )
        .with_tag(power),
        number(
            "Speed",
            ModType::Inc,
            monster.base_attack_speed_per_frenzy_charge,
        )
        .with_flags(ModFlags::ATTACK)
        .with_tag(frenzy.clone()),
        number(
            "Speed",
            ModType::Inc,
            monster.base_cast_speed_per_frenzy_charge,
        )
        .with_flags(ModFlags::CAST)
        .with_tag(frenzy.clone()),
        number(
            "Damage",
            ModType::More,
            monster.damage_final_per_frenzy_charge,
        )
        .with_tag(frenzy),
        base(
            "PhysicalDamageReduction",
            monster.physical_damage_reduction_per_endurance_charge,
        )
        .with_tag(endurance.clone()),
        base(
            "ElementalDamageReduction",
            monster.elemental_damage_reduction_per_endurance_charge,
        )
        .with_tag(endurance),
    ];
    db.add_list(&mods);
}

/// Weapon of a minion that uses no item: its base damage at `level`, spread around the average.
pub(super) fn own_weapon(kind: &MinionKind<'_>, level: u32, env: &Env<'_>) -> WeaponData {
    let def = kind.def;
    let tables = &env.constants.monster_tables;
    let table = if kind.is_specter || def.hostile {
        &tables.damage
    } else {
        &tables.ally_damage
    };
    let mut damage = table.at_level(level) * def.damage;
    if !def.base_damage_ignores_attack_speed {
        damage *= def.attack_time;
    }
    let item_type = def.weapon_type.clone().unwrap_or_else(|| "None".to_owned());
    let mut weapon = WeaponData {
        type_info: env.data.weapon_type(&item_type).cloned(),
        item_type,
        damage: [(0.0, 0.0); 5],
        // Some monsters have no attack time, and attack as often as the server allows.
        attack_rate: 1.0 / def.attack_time.max(SHORTEST_ATTACK_TIME),
        attack_speed_inc: 0.0,
        crit_chance: ATTACK_CRIT_CHANCE,
        range: def.attack_range,
        range_bonus: 0.0,
        counts_as_all_1h: false,
    };
    weapon.damage[0] = (
        round(damage * (1.0 - def.damage_spread)),
        round(damage * (1.0 + def.damage_spread)),
    );
    weapon
}
