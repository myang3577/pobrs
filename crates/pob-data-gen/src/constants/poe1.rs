//! Constants that the `PoE` 1 engine reads. A bundle that lacks one of them does not load.

use std::collections::BTreeMap;

use pob_core::Game;
use serde::Deserialize;

use super::{
    CharacterClasses, HighPrecisionMod, MapLevelMultipliers, MonsterTable, Poe1CharacterConstants,
    SkillStatMapping,
};

/// Character, monster, and skill stat constants of `PoE` 1.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Poe1Constants {
    /// Game the data belongs to.
    pub game: Game,
    /// Upstream commit the bundle was exported from.
    pub upstream_commit: String,
    /// Upstream `data.goldRespecPrices`: the gold that one passive point refund costs, by
    /// character level from 1.
    pub gold_respec_prices: Vec<u32>,
    /// Upstream `data.misc`.
    #[serde(rename = "misc_constants")]
    pub misc: Poe1MiscConstants,
    /// Upstream `data.gameConstants`.
    pub game_constants: Poe1GameConstants,
    /// Upstream `data.characterConstants`.
    #[serde(rename = "character_constants")]
    pub character: Poe1CharacterConstants,
    /// The character classes of the client `Characters` table.
    pub characters: CharacterClasses,
    /// Upstream `data.monsterConstants`.
    #[serde(rename = "monster_constants")]
    pub monster: Poe1MonsterConstants,
    /// Monster values by level.
    pub monster_tables: Poe1MonsterTables,
    /// Monster multipliers by map area level.
    pub map_level_multipliers: MapLevelMultipliers,
    /// Pinnacle and Uber boss armor and evasion means (`MonsterTypes` of
    /// `data-src/poe1/bosses.toml`).
    pub boss_stats: Poe1BossStats,
    /// Skill stat id to modifier mapping.
    pub skill_stat_map: BTreeMap<String, SkillStatMapping>,
    /// Upstream `data.highPrecisionMods`.
    pub high_precision_mods: Vec<HighPrecisionMod>,
}

/// Entries of upstream `data.misc`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Poe1MiscConstants {
    /// Lowest multiplier of the rate at which buffs expire.
    pub buff_expiration_slow_cap: f64,
    /// Highest effect of Temporal Chains in percent.
    pub temporal_chains_effect_cap: f64,
    /// Base attachment range of a brand.
    pub brand_attachment_range_base: f64,
    /// Maximum travel distance of a projectile.
    pub projectile_distance_cap: f64,
    /// Accuracy rating per dexterity.
    pub accuracy_per_dex_base: f64,
    /// Quality that a gem gains in a socket of its color.
    pub matching_socket_quality_bonus: u32,
    /// Base mana regenerated per second as a share of the pool.
    pub mana_regen_base: f64,
    /// Base maximum enemy resistance in percent.
    pub enemy_max_resist: f64,
    /// Highest maximum resistance in percent.
    pub max_resist_cap: f64,
    /// Base Fortification duration in seconds.
    pub fortify_base_duration: f64,
    /// Time between server ticks in seconds.
    pub server_tick_time: f64,
    /// Base bleeding damage per second in percent of the hit damage.
    pub bleed_percent_base: f64,
    /// Base bleeding duration in seconds.
    pub bleed_duration_base: f64,
    /// Base ignite damage per second as a share of the hit damage.
    pub ignite_percent_base: f64,
    /// Base ignite duration in seconds.
    pub ignite_duration_base: f64,
    /// Base poison damage per second as a share of the hit damage.
    pub poison_percent_base: f64,
    /// Base poison duration in seconds.
    pub poison_duration_base: f64,
    /// Share of the hit damage that an impale stores.
    pub impale_stored_damage_base: f64,
    /// Base recovery per second of one leech instance as a share of the pool.
    pub leech_rate_base: f64,
    /// Highest damage over time per second.
    pub dot_dps_cap: f64,
    /// Highest enemy level.
    pub max_enemy_level: u32,
    /// Multiplier of the damage of a Pinnacle boss.
    #[serde(rename = "pinnacleBossDPSMult")]
    pub pinnacle_boss_dps_mult: f64,
    /// Multiplier of the damage of a standard boss.
    #[serde(rename = "stdBossDPSMult")]
    pub std_boss_dps_mult: f64,
    /// Multiplier of the damage of an Uber boss.
    #[serde(rename = "uberBossDPSMult")]
    pub uber_boss_dps_mult: f64,
    /// Resistance penetration of a Pinnacle boss in percent.
    #[serde(rename = "pinnacleBossPen")]
    pub pinnacle_boss_pen: f64,
    /// Resistance penetration of an Uber boss in percent.
    #[serde(rename = "uberBossPen")]
    pub uber_boss_pen: f64,
    /// Highest physical damage reduction of an enemy in percent.
    pub enemy_physical_damage_reduction_cap: f64,
    /// Lowest resistance in percent.
    pub resist_floor: f64,
    /// Share of a pool increase that a Transfiguration keystone adds to damage.
    pub transfiguration: f64,
    /// Share of a pool below which the pool is low.
    pub low_pool_threshold: f64,
    /// Base stun duration in seconds.
    pub stun_base_duration: f64,
    /// Server ticks per second.
    pub server_tick_rate: f64,
    /// Stun multiplier of damage that is not melee damage.
    pub stun_not_melee_damage_mult: f64,
    /// Base stun chance multiplier in percent.
    pub stun_base_mult: f64,
    /// Stun chance in percent below which a hit does not stun.
    pub min_stun_chance_needed: f64,
    /// Highest block chance in percent.
    pub block_chance_cap: f64,
    /// Highest spell suppression chance in percent.
    pub suppression_chance_cap: f64,
    /// Base spell suppression effect in percent.
    pub suppression_effect: f64,
    /// Highest attack dodge chance in percent.
    pub dodge_chance_cap: f64,
    /// Highest chance to avoid damage in percent.
    pub avoid_chance_cap: f64,
    /// Highest damage reduction in percent.
    pub damage_reduction_cap: f64,
    /// Highest evade chance in percent.
    pub evade_chance_cap: f64,
    /// Base energy shield recharge per second as a share of the pool.
    pub energy_shield_recharge_base: f64,
    /// Base energy shield recharge delay in seconds.
    pub energy_shield_recharge_delay: f64,
    /// Base ward recharge delay in seconds.
    pub ward_recharge_delay: f64,
    /// Base trigger radius of a trap.
    pub trap_trigger_radius_base: f64,
    /// Base detonation radius of a mine.
    pub mine_detonation_radius_base: f64,
    /// Base radius of the aura of a mine.
    pub mine_aura_radius_base: f64,
    /// Highest damage of the effective hit pool search.
    #[serde(rename = "ehpCalcMaxDamage")]
    pub ehp_calc_max_damage: f64,
    /// Highest number of iterations of the effective hit pool search.
    #[serde(rename = "ehpCalcMaxIterationsToCalc")]
    pub ehp_calc_max_iterations_to_calc: u32,
    /// Speed-up factor of the effective hit pool search.
    #[serde(rename = "ehpCalcSpeedUp")]
    pub ehp_calc_speed_up: f64,
    /// Number of passes of the maximum hit search.
    #[serde(rename = "maxHitSmoothingPasses")]
    pub max_hit_smoothing_passes: u32,
    /// Highest ratio of a stat to its value before an item change, for the trade search.
    #[serde(rename = "maxStatIncrease")]
    pub max_stat_increase: f64,
    /// The scaling of damage in player versus player combat.
    #[serde(flatten)]
    pub pvp: super::PvpConstants,
}

/// Entries of upstream `data.gameConstants`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Poe1GameConstants {
    /// Base damage of a skill at level 1.
    pub skill_damage_base_effectiveness: f64,
    /// Base damage that a skill gains per level.
    pub skill_damage_incremental_effectiveness: f64,
    /// Energy shield of a monster in percent of its life, for an energy shield multiplier of 1.
    pub energy_shield_ratio_of_life: f64,
    /// Gold cost of an ascendancy point refund, in passive point refunds.
    pub ascendancy_respec_cost: u32,
}

/// Entries of upstream `data.monsterConstants`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Poe1MonsterConstants {
    /// Critical strike multiplier in percent.
    pub base_critical_strike_multiplier: f64,
    /// Damage over time multiplier of ailments from critical strikes.
    #[serde(rename = "critical_ailment_dot_multiplier_+")]
    pub critical_ailment_dot_multiplier: f64,
    /// More damage with Bleeding that a monster inflicts.
    #[serde(rename = "monster_bleeding_damage_+%_final")]
    pub bleeding_damage_final: f64,
    /// More damage with Ignite that a monster inflicts.
    #[serde(rename = "monster_ignite_damage_+%_final")]
    pub ignite_damage_final: f64,
    /// More damage with Poison that a monster inflicts.
    #[serde(rename = "monster_poison_damage_+%_final")]
    pub poison_damage_final: f64,
    /// Increased critical strike chance per power charge.
    #[serde(rename = "critical_strike_chance_+%_per_power_charge")]
    pub critical_strike_chance_per_power_charge: f64,
    /// Increased attack speed per frenzy charge.
    #[serde(rename = "base_attack_speed_+%_per_frenzy_charge")]
    pub base_attack_speed_per_frenzy_charge: f64,
    /// Increased cast speed per frenzy charge.
    #[serde(rename = "base_cast_speed_+%_per_frenzy_charge")]
    pub base_cast_speed_per_frenzy_charge: f64,
    /// More damage per frenzy charge.
    #[serde(rename = "object_inherent_damage_+%_final_per_frenzy_charge")]
    pub damage_final_per_frenzy_charge: f64,
    /// Physical damage reduction per endurance charge.
    #[serde(rename = "physical_damage_reduction_%_per_endurance_charge")]
    pub physical_damage_reduction_per_endurance_charge: f64,
    /// Elemental damage reduction of a player minion per endurance charge.
    #[serde(rename = "elemental_damage_reduction_%_per_endurance_charge_if_player_minion")]
    pub elemental_damage_reduction_per_endurance_charge: f64,
    /// Maximum fortification.
    pub base_max_fortification: f64,
    /// Base active trap limit.
    pub base_number_of_traps_allowed: f64,
    /// Base active mine limit.
    pub base_number_of_remote_mines_allowed: f64,
    /// Base active brand limit.
    pub base_total_number_of_sigils_allowed: f64,
    /// Number of hits that trigger one impale.
    pub impaled_debuff_number_of_reflected_hits: f64,
}

/// Monster values by level.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Poe1MonsterTables {
    /// Ailment threshold.
    #[serde(rename = "monsterAilmentThresholdTable")]
    pub ailment_threshold: MonsterTable,
    /// Hit damage.
    #[serde(rename = "monsterDamageTable")]
    pub damage: MonsterTable,
    /// Life.
    #[serde(rename = "monsterLifeTable")]
    pub life: MonsterTable,
    /// Life of a monster with the life scaling `AltLife1`.
    #[serde(rename = "monsterLifeTable2")]
    pub life_alt_1: MonsterTable,
    /// Life of a monster with the life scaling `AltLife2`.
    #[serde(rename = "monsterLifeTable3")]
    pub life_alt_2: MonsterTable,
    /// Armor.
    #[serde(rename = "monsterArmourTable")]
    pub armor: MonsterTable,
    /// Evasion rating.
    #[serde(rename = "monsterEvasionTable")]
    pub evasion: MonsterTable,
    /// Accuracy rating.
    #[serde(rename = "monsterAccuracyTable")]
    pub accuracy: MonsterTable,
    /// Life of a monster that fights for the player.
    #[serde(rename = "monsterAllyLifeTable")]
    pub ally_life: MonsterTable,
    /// Damage of a monster that fights for the player.
    #[serde(rename = "monsterAllyDamageTable")]
    pub ally_damage: MonsterTable,
    /// Extra damage in percent that monsters deal with converted physical damage.
    #[serde(rename = "monsterPhysConversionMultiTable")]
    pub phys_conversion_multi: MonsterTable,
}

/// Pinnacle and Uber boss armor and evasion multiplier means in percent
/// (upstream `data.bossStats`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, Deserialize)]
pub struct Poe1BossStats {
    /// Mean Pinnacle boss armor multiplier in percent (`PinnacleArmourMean`).
    pub pinnacle_armor_mean: f64,
    /// Mean Pinnacle boss evasion multiplier in percent (`PinnacleEvasionMean`).
    pub pinnacle_evasion_mean: f64,
    /// Mean Uber boss armor multiplier in percent (`UberArmourMean`).
    pub uber_armor_mean: f64,
    /// Mean Uber boss evasion multiplier in percent (`UberEvasionMean`).
    pub uber_evasion_mean: f64,
}
