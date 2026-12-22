//! `PoE` 2 weapon, armor, flask, and charm base stat builders.

use std::collections::HashMap;

use pob_game_files::{DatRow, DatTable};

use super::shared::{CommonTables, RuleState};
use crate::extract::attack_rate_from_speed;
use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::csd_format::{
    FormatterLookups, StatRange, describe_stats, lua_round,
};
use crate::extract::tables::{col_int, col_int_list, col_interval, col_key, col_key_list, col_str};
use crate::game_data::{ArmorStats, FlaskStats, WeaponStats};

#[derive(Default)]
struct WeaponElementalMods {
    conv: [i32; 4],
    added_min: [i32; 4],
    added_max: [i32; 4],
    total_conv: i32,
}

/// Builds `PoE` 2 weapon stats, applying hidden elemental conversion and added-damage implicits.
pub(super) fn build_weapon(
    common: &CommonTables,
    row_idx: usize,
    implicit_mod_keys: &[usize],
) -> Result<Option<WeaponStats>, String> {
    let Some(row) = common.weapon_row(row_idx) else {
        return Ok(None);
    };
    let elem = weapon_elemental_mods(common, implicit_mod_keys)?;
    let dmg_min = f64::from(col_int(row, "DamageMin")?);
    let dmg_max = f64::from(col_int(row, "DamageMax")?);
    let total_f = f64::from(elem.total_conv);
    let factor = if elem.total_conv > 100 {
        100.0 / total_f
    } else {
        1.0
    };
    let phys_frac = 1.0 - (total_f / 100.0).min(1.0);
    let scale = |v: f64, frac: f64| if frac == 0.0 { 0.0 } else { (v * frac).floor() };
    let elem_dmg = |idx: usize| {
        let frac = f64::from(elem.conv[idx]) * factor / 100.0;
        let lo = if elem.added_min[idx] != 0 {
            f64::from(elem.added_min[idx])
        } else {
            scale(dmg_min, frac)
        };
        let hi = if elem.added_max[idx] != 0 {
            f64::from(elem.added_max[idx])
        } else {
            scale(dmg_max, frac)
        };
        (lo, hi)
    };
    let (fire_min, fire_max) = elem_dmg(0);
    let (cold_min, cold_max) = elem_dmg(1);
    let (lightning_min, lightning_max) = elem_dmg(2);
    let (chaos_min, chaos_max) = elem_dmg(3);
    let speed = f64::from(col_int(row, "Speed")?);
    let reload = col_int(row, "ReloadTime")?;
    Ok(Some(WeaponStats {
        phys_min: scale(dmg_min, phys_frac),
        phys_max: scale(dmg_max, phys_frac),
        fire_min,
        fire_max,
        cold_min,
        cold_max,
        lightning_min,
        lightning_max,
        chaos_min,
        chaos_max,
        crit_chance_base: f64::from(col_int(row, "CritChance")?) / 100.0,
        attack_rate_base: attack_rate_from_speed(speed),
        range: f64::from(col_int(row, "Range")?),
        reload_time_base: (reload > 0).then(|| lua_round(f64::from(reload) / 1000.0, Some(2))),
    }))
}

fn weapon_elemental_mods(
    common: &CommonTables,
    implicit_mod_keys: &[usize],
) -> Result<WeaponElementalMods, String> {
    let mut acc = WeaponElementalMods::default();
    for &mod_key in implicit_mod_keys {
        let Some(mod_row) = common.mods.row(mod_key) else {
            continue;
        };
        for i in 1..=6 {
            let Some(stat_row) =
                col_key(mod_row, &format!("Stat{i}"))?.and_then(|k| common.stats.row(k))
            else {
                continue;
            };
            let stat_id = col_str(stat_row, "Id")?;
            let (value, _) = col_interval(mod_row, &format!("Stat{i}Value"))?;
            record_weapon_stat(&mut acc, &stat_id, value);
        }
    }
    Ok(acc)
}

fn record_weapon_stat(acc: &mut WeaponElementalMods, stat_id: &str, value: i32) {
    match stat_id {
        "local_weapon_implicit_hidden_%_base_damage_is_fire" => add_conv(acc, 0, value),
        "local_weapon_implicit_hidden_%_base_damage_is_cold" => add_conv(acc, 1, value),
        "local_weapon_implicit_hidden_%_base_damage_is_lightning" => add_conv(acc, 2, value),
        "local_weapon_implicit_hidden_%_base_damage_is_chaos" => add_conv(acc, 3, value),
        "local_weapon_implicit_hidden_added_minimum_fire_damage" => acc.added_min[0] += value,
        "local_weapon_implicit_hidden_added_minimum_cold_damage" => acc.added_min[1] += value,
        "local_weapon_implicit_hidden_added_minimum_lightning_damage" => acc.added_min[2] += value,
        "local_weapon_implicit_hidden_added_minimum_chaos_damage" => acc.added_min[3] += value,
        "local_weapon_implicit_hidden_added_maximum_fire_damage" => acc.added_max[0] += value,
        "local_weapon_implicit_hidden_added_maximum_cold_damage" => acc.added_max[1] += value,
        "local_weapon_implicit_hidden_added_maximum_lightning_damage" => acc.added_max[2] += value,
        "local_weapon_implicit_hidden_added_maximum_chaos_damage" => acc.added_max[3] += value,
        _ => {}
    }
}

const fn add_conv(acc: &mut WeaponElementalMods, idx: usize, value: i32) {
    acc.conv[idx] += value;
    acc.total_conv += value;
}

/// Builds `PoE` 2 armor stats (fixed values written to both min and max).
pub(super) fn build_armor(
    common: &CommonTables,
    row_idx: usize,
) -> Result<Option<ArmorStats>, String> {
    let Some(row) = common.armor_row(row_idx) else {
        return Ok(None);
    };
    let armor = f64::from(col_int(row, "Armour")?.max(0));
    let evasion = f64::from(col_int(row, "Evasion")?.max(0));
    let energy_shield = f64::from(col_int(row, "EnergyShield")?.max(0));
    let ward = f64::from(col_int(row, "Ward")?.max(0));
    let raw_penalty = col_int(row, "MovementPenalty")?;
    Ok(Some(ArmorStats {
        armor_min: armor,
        armor_max: armor,
        evasion_min: evasion,
        evasion_max: evasion,
        energy_shield_min: energy_shield,
        energy_shield_max: energy_shield,
        ward_min: ward,
        ward_max: ward,
        block_chance: common.shield_block(row_idx)?,
        movement_penalty: if raw_penalty == 0 {
            0.0
        } else {
            -f64::from(raw_penalty) / 10_000.0
        },
    }))
}

/// Builds `PoE` 2 flask or charm stats.
pub(super) fn build_flask_or_charm(
    common: &CommonTables,
    utility_buffs: &DatTable,
    lookups: &FormatterLookups,
    stat_desc: &StatDescriptorTable,
    state: &RuleState,
    row_idx: usize,
    base_id: &str,
) -> Result<(Option<FlaskStats>, Option<FlaskStats>), String> {
    if state.item_type != "Flask" && state.item_type != "Charm" {
        return Ok((None, None));
    }
    let Some(flask_row) = common
        .flask_by_base
        .get(&row_idx)
        .and_then(|&idx| common.flasks.row(idx))
    else {
        return Ok((None, None));
    };
    let (life, mana, duration, charges_used, charges_max) =
        common.flask_vitals(flask_row, base_id)?;
    let buff = describe_utility_buffs(common, utility_buffs, lookups, stat_desc, flask_row)?;
    let flask_stats = FlaskStats {
        life,
        mana,
        duration,
        charges_used,
        charges_max,
        buff,
    };
    if state.item_type == "Charm" {
        Ok((None, Some(flask_stats)))
    } else {
        Ok((Some(flask_stats), None))
    }
}

fn describe_utility_buffs(
    common: &CommonTables,
    utility_buffs: &DatTable,
    lookups: &FormatterLookups,
    stat_desc: &StatDescriptorTable,
    flask_row: DatRow<'_>,
) -> Result<Vec<String>, String> {
    let utility_buff_keys = col_key_list(flask_row, "UtilityBuffs")?;
    if utility_buff_keys.is_empty() {
        return Ok(Vec::new());
    }
    let mut buff_stats = HashMap::new();
    for buff_key in utility_buff_keys {
        let Some(ubuff_row) = utility_buffs.row(buff_key) else {
            continue;
        };
        let Some(def_row) =
            col_key(ubuff_row, "BuffDefinitionsKey")?.and_then(|k| common.buff_defs.row(k))
        else {
            continue;
        };
        collect_buff_def_stats(common, ubuff_row, def_row, &mut buff_stats)?;
    }
    Ok(describe_stats(stat_desc, &buff_stats, lookups).lines)
}

fn collect_buff_def_stats(
    common: &CommonTables,
    ubuff_row: DatRow<'_>,
    def_row: DatRow<'_>,
    buff_stats: &mut HashMap<String, StatRange>,
) -> Result<(), String> {
    let stat_values = col_int_list(ubuff_row, "StatValues")?;
    for (i, stat_key) in col_key_list(def_row, "GrantedStats")?
        .into_iter()
        .enumerate()
    {
        if let Some(stat_row) = common.stats.row(stat_key)
            && let Some(&val) = stat_values.get(i)
        {
            let v = f64::from(val);
            buff_stats.insert(col_str(stat_row, "Id")?, StatRange { min: v, max: v });
        }
    }
    for stat_key in col_key_list(def_row, "GrantedFlags")? {
        if let Some(stat_row) = common.stats.row(stat_key) {
            buff_stats.insert(col_str(stat_row, "Id")?, StatRange { min: 1.0, max: 1.0 });
        }
    }
    Ok(())
}
