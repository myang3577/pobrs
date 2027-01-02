//! Constants that the `PoE` 2 engine reads. A bundle that lacks one of them does not load.

use std::collections::BTreeMap;

use pob_core::Game;
use serde::Deserialize;

use super::{CharacterClasses, HighPrecisionMod, MonsterTable, SkillStatMapping};

/// Character, monster, and skill stat constants of `PoE` 2.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Poe2Constants {
    /// Game the data belongs to.
    pub game: Game,
    /// Upstream commit the bundle was exported from.
    pub upstream_commit: String,
    /// Upstream `data.goldRespecPrices`: the gold that one passive point refund costs, by
    /// character level from 1.
    pub gold_respec_prices: Vec<u32>,
    /// Upstream `data.hollowPalmAddedPhys`: the lowest and the highest physical damage that Hollow
    /// Palm Technique adds, by skill level from 1.
    pub hollow_palm_added_phys: Vec<[f64; 2]>,
    /// Upstream `data.inevitableCritDamageBonusPerReroll`: additive critical damage bonus penalty
    /// per reroll of Inevitable Critical Hits, in percent.
    pub inevitable_crit_damage_bonus_per_reroll: f64,
    /// Upstream `data.misc`.
    #[serde(rename = "misc_constants")]
    pub misc: Poe2MiscConstants,
    /// Upstream `data.gameConstants`.
    pub game_constants: Poe2GameConstants,
    /// Upstream `data.characterConstants`.
    #[serde(rename = "character_constants")]
    pub character: Poe2CharacterConstants,
    /// The character classes of the client `Characters` table.
    pub characters: CharacterClasses,
    /// Upstream `data.monsterConstants`.
    #[serde(rename = "monster_constants")]
    pub monster: Poe2MonsterConstants,
    /// Intrinsic stats of player minions from `PlayerMinionIntrinsicStats.datc64`.
    pub player_minion_intrinsic_stats: Poe2MinionIntrinsicStats,
    /// Totem life multipliers by `SkillTotem` id (`SkillTotemVariations` × `MonsterVarieties`).
    pub totem_life_mult: BTreeMap<u32, f64>,
    /// Inherent shapeshift form stats from `ShapeShiftForms.datc64`.
    pub shapeshift_forms: Poe2ShapeshiftForms,
    /// Monster values by level.
    pub monster_tables: Poe2MonsterTables,
    /// Skill stat id to modifier mapping.
    pub skill_stat_map: BTreeMap<String, SkillStatMapping>,
    /// Upstream `data.highPrecisionMods`.
    pub high_precision_mods: Vec<HighPrecisionMod>,
}

/// Entries of upstream `data.misc`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Poe2MiscConstants {
    /// Accuracy rating per dexterity.
    pub accuracy_per_dex_base: f64,
    /// Ratio of incoming damage to armor in the damage reduction formula.
    #[serde(rename = "ArmourRatio")]
    pub armor_ratio: f64,
    /// Base mana regenerated per second as a share of the pool.
    pub mana_regen_base: f64,
    /// Highest maximum resistance in percent.
    pub max_resist_cap: f64,
    /// Lowest resistance in percent.
    pub resist_floor: f64,
    /// Highest enemy level.
    pub max_enemy_level: u32,
    /// Multiplier of the damage of an enemy that is not a boss.
    #[serde(rename = "normalEnemyDPSMult")]
    pub normal_enemy_dps_mult: f64,
    /// Multiplier of the damage of a standard boss.
    #[serde(rename = "stdBossDPSMult")]
    pub std_boss_dps_mult: f64,
    /// Multiplier of the damage of a Pinnacle boss.
    #[serde(rename = "pinnacleBossDPSMult")]
    pub pinnacle_boss_dps_mult: f64,
    /// Multiplier of the damage of an Uber boss.
    #[serde(rename = "uberBossDPSMult")]
    pub uber_boss_dps_mult: f64,
    /// Resistance penetration of a Pinnacle boss in percent.
    #[serde(rename = "pinnacleBossPen")]
    pub pinnacle_boss_pen: f64,
    /// Resistance penetration of an Uber boss in percent.
    #[serde(rename = "uberBossPen")]
    pub uber_boss_pen: f64,
    /// Maximum resistance of an enemy in percent.
    pub enemy_max_resist: f64,
    /// Highest damage bonus against negative armor in percent.
    #[serde(rename = "NegArmourDmgBonusCap")]
    pub neg_armor_dmg_bonus_cap: f64,
    /// Server ticks per second.
    pub server_tick_rate: f64,
    /// Base radius in which enemies surround the player.
    pub surrounded_radius_base: f64,
    /// Highest block chance in percent.
    pub block_chance_cap: f64,
    /// Highest attack dodge chance in percent.
    pub dodge_chance_cap: f64,
    /// Highest spell suppression chance in percent.
    pub suppression_chance_cap: f64,
    /// Base spell suppression effect in percent.
    pub suppression_effect: f64,
    /// Highest chance to avoid damage in percent.
    pub avoid_chance_cap: f64,
    /// Highest damage reduction in percent.
    pub damage_reduction_cap: f64,
    /// Highest deflection chance in percent.
    pub deflection_chance_cap: f64,
    /// Base effect of a deflection in percent.
    pub deflect_effect: f64,
    /// Highest effect of Temporal Chains in percent.
    pub temporal_chains_effect_cap: f64,
    /// Lowest multiplier of the rate at which effects expire.
    pub buff_expiration_slow_cap: f64,
    /// Base energy shield recharge per second as a share of the pool.
    pub energy_shield_recharge_base: f64,
    /// Distance at which the accuracy penalty starts.
    pub accuracy_falloff_start: f64,
    /// Distance at which the accuracy penalty is highest.
    pub accuracy_falloff_end: f64,
    /// Highest accuracy penalty from distance in percent.
    pub max_accuracy_range_penalty: f64,
    /// The scaling of damage in player versus player combat.
    #[serde(flatten)]
    pub pvp: super::PvpConstants,
    /// Stun multiplier of physical damage.
    pub physical_stun_mult: f64,
    /// Stun multiplier of melee damage.
    pub melee_stun_mult: f64,
    /// Base stun chance multiplier in percent.
    pub stun_base_mult: f64,
    /// Stun chance in percent below which a hit does not stun.
    pub min_stun_chance_needed: f64,
    /// Base stun duration in seconds.
    pub stun_base_duration: f64,
    /// Highest damage over time per second.
    pub dot_dps_cap: f64,
    /// Highest hit damage that leech uses.
    pub leech_dmg_cap: f64,
    /// Base duration of a leech instance in seconds.
    pub leech_base_duration: f64,
    /// Base bleeding damage per second as a share of the hit damage.
    pub bleed_percent_base: f64,
    /// Base bleeding duration in seconds.
    pub bleed_duration_base: f64,
    /// Base poison damage per second as a share of the hit damage.
    pub poison_percent_base: f64,
    /// Base poison duration in seconds.
    pub poison_duration_base: f64,
    /// Base ignite damage per second as a share of the hit damage.
    pub ignite_percent_base: f64,
    /// Base ignite duration in seconds.
    pub ignite_duration_base: f64,
    /// Base minion revival time in seconds.
    pub minion_revival_time_base: f64,
    /// Base companion revival time in seconds.
    pub companion_revival_time_base: f64,
    /// Base stun duration of minions in seconds.
    pub minion_base_stun_duration: f64,
    /// Damage multiplier of specters and tamed beasts.
    #[serde(rename = "SpectreBeastDamageFixup")]
    pub specter_beast_damage_fixup: f64,
    /// Number of passes of the maximum hit search.
    #[serde(rename = "maxHitSmoothingPasses")]
    pub max_hit_smoothing_passes: f64,
    /// Highest number of iterations of the effective hit pool search.
    #[serde(rename = "ehpCalcMaxIterationsToCalc")]
    pub ehp_calc_max_iterations_to_calc: f64,
    /// Highest damage of the effective hit pool search.
    #[serde(rename = "ehpCalcMaxDamage")]
    pub ehp_calc_max_damage: f64,
    /// Speed-up factor of the effective hit pool search.
    #[serde(rename = "ehpCalcSpeedUp")]
    pub ehp_calc_speed_up: f64,
    /// Highest ratio of a stat to its value before an item change, for the trade search.
    #[serde(rename = "maxStatIncrease")]
    pub max_stat_increase: f64,
}

/// Entries of upstream `data.gameConstants`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Poe2GameConstants {
    /// Base damage of a skill at level 1.
    pub skill_damage_base_effectiveness: f64,
    /// Gold cost of an ascendancy point refund, in passive point refunds.
    pub ascendancy_respec_cost: u32,
    /// Base maximum rage.
    pub base_maximum_rage: f64,
    /// Time in milliseconds after a rage gain before rage starts to decay.
    pub base_rage_loss_delay_ms: f64,
    /// Rage lost per minute while rage decays.
    pub base_rage_loss_per_minute: f64,
    /// Percent of a pool at or below which the pool is low (Low Life, Low Mana).
    pub default_low_status_threshold_percent: f64,
    /// Base time in milliseconds before energy shield starts to recharge.
    #[serde(rename = "BaseShieldRegenCooldownTimeMs")]
    pub base_energy_shield_recharge_delay_ms: f64,
    /// More life and damage of Gigantic minions in percent.
    pub gigantic_magnitude: f64,
    /// Character level at which the endgame starts.
    pub endgame_start_level: u32,
    /// Base ward regeneration per minute in percent.
    pub base_ward_regeneration_percent_per_minute: f64,
    /// Number of enemies that surround the player.
    pub base_required_enemies_to_be_considered_surrounded: f64,
    /// Highest evade chance in percent.
    pub default_max_evade_chance_percent: f64,
    /// Culling threshold of a normal enemy in percent.
    pub culling_strike_normal_threshold: f64,
    /// Culling threshold of a rare enemy in percent.
    pub culling_strike_rare_threshold: f64,
    /// Culling threshold of a unique enemy in percent.
    pub culling_strike_unique_threshold: f64,
    /// Multiplier of the chance to ignite.
    pub ignite_chance_multiplier: f64,
    /// Multiplier of the chance to shock.
    pub shock_chance_multiplier: f64,
    /// Base flammability duration in seconds.
    pub base_flammability_duration: f64,
    /// Base shock magnitude in percent.
    pub base_shock_magnitude: f64,
    /// Base shock duration in seconds.
    pub base_shock_duration: f64,
    /// Highest chill effect in percent.
    pub chill_max_effect: f64,
    /// Multiplier of the chill effect.
    pub chill_effect_multiplier: f64,
    /// Base chill duration in seconds.
    pub base_chill_duration: f64,
    /// Freeze buildup per damage.
    pub freeze_damage_scale: f64,
    /// Electrocute buildup per damage.
    pub electrocute_damage_scale: f64,
    /// Heavy stun buildup per damage.
    pub heavy_stun_damage_scale: f64,
    /// Pin buildup per damage.
    pub pin_damage_scale: f64,
    /// Increase of the freeze threshold after a freeze in percent.
    pub freeze_threshold_modifier: f64,
    /// Duration in seconds of the freeze threshold increase.
    pub freeze_modifier_duration: f64,
    /// Base freeze duration in seconds.
    pub freeze_duration: f64,
    /// Increased area of effect of ancestrally boosted slams in percent.
    pub ancestral_boost_area_plus_percent: f64,
    /// More damage of ancestrally boosted slams in percent.
    pub ancestral_boost_damage_plus_percent_final: f64,
    /// Physical damage that Lunaris Boost converts to cold damage in percent.
    #[serde(rename = "LunarisBoostPhysicalDamagePercentToConvertToCold")]
    pub lunaris_boost_physical_to_cold: f64,
    /// Increased freeze buildup of Lunaris Boost in percent.
    #[serde(rename = "LunarisBoostFreezeBuildupPluspercent")]
    pub lunaris_boost_freeze_buildup: f64,
    /// Increased flammability on an actor that is Covered in Ash, in percent.
    pub covered_in_ash_flammability_on_self_to_apply: f64,
    /// Highest number of Satiated stacks.
    pub satiation_base_maximum_stacks: f64,
    /// Increased maximum life for each Satiated stack in percent.
    pub satiation_base_maximum_life_plus_percent_per_stack: f64,
    /// Damage gained as extra physical damage for each Satiated stack in percent.
    pub satiation_base_percent_damage_gained_as_phys_per_stack: f64,
    /// Base more spell damage of Mysticism in percent.
    pub mysticism_buff_more_spell_damage: f64,
    /// Share of maximum life that gives base player ailment threshold.
    pub player_ailment_threshold_life_factor: f64,
    /// Base increased physical damage taken while armour is fully broken in percent.
    pub sundered_armour_increased_physical_damage_taken: f64,
    /// Base extra chaos damage of Unholy Might in percent.
    pub unholy_might_base_magnitude: f64,
    /// Base number of active traps a player can have placed at a time
    /// (`GameConstants.TrapBaseLimit`).
    pub trap_base_limit: f64,
    /// Extra physical damage of Bloodwell for each flask charge that it consumes, in percent.
    pub bloodwell_magnitude_per_charges_multiplier: f64,
}

/// Entries of upstream `data.characterConstants`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Poe2CharacterConstants {
    /// Base life gained per level.
    pub life_per_level: f64,
    /// Base mana gained per level.
    pub mana_per_level: f64,
    /// Base accuracy rating gained per level.
    pub accuracy_rating_per_level: f64,
    /// Base evasion rating.
    pub base_evasion_rating: f64,
    /// Base critical damage bonus in percent.
    pub base_critical_hit_damage_bonus: f64,
    /// Base maximum resistance in percent.
    #[serde(rename = "base_maximum_all_resistances_%")]
    pub base_maximum_all_resistances: f64,
    /// Base maximum attack and spell block chance in percent.
    #[serde(rename = "object_inherent_base_maximum_block_%_from_ot")]
    pub base_maximum_block: f64,
    /// Increased movement speed while sprinting in percent.
    #[serde(rename = "sprint_movement_speed_+%")]
    pub sprint_movement_speed: f64,
    /// Maximum Inspiration charges.
    pub maximum_righteous_charges: f64,
    /// Maximum Blood Charges.
    pub maximum_blood_scythe_charges: f64,
    /// Base number of weapon sets.
    pub base_number_of_weapon_sets: u32,
    /// Base presence radius.
    pub base_presence_radius: f64,
    /// Maximum power charges.
    pub max_power_charges: f64,
    /// Maximum frenzy charges.
    pub max_frenzy_charges: f64,
    /// Maximum endurance charges.
    pub max_endurance_charges: f64,
    /// Maximum Fortification stacks.
    pub base_max_fortification: f64,
    /// More stun buildup of physical damage in percent.
    #[serde(rename = "physical_hit_damage_stun_multiplier_+%_final_from_ot")]
    pub physical_hit_damage_stun_multiplier: f64,
    /// More stun buildup of melee damage in percent.
    #[serde(rename = "melee_hit_damage_stun_multiplier_+%_final_from_ot")]
    pub melee_hit_damage_stun_multiplier: f64,
    /// Critical hit chance of an unarmed attack in hundredths of a percent.
    pub unarmed_base_critical_strike_chance: f64,
}

impl Poe2GameConstants {
    /// Share of a pool at or below which the pool is low (upstream `data.misc.LowPoolThreshold`).
    #[must_use]
    pub fn low_pool_threshold(&self) -> f64 {
        self.default_low_status_threshold_percent / 100.0
    }

    /// Base energy shield recharge delay in seconds (upstream
    /// `data.misc.EnergyShieldRechargeDelay`).
    #[must_use]
    pub fn energy_shield_recharge_delay(&self) -> f64 {
        self.base_energy_shield_recharge_delay_ms / 1000.0
    }
}

impl Poe2CharacterConstants {
    /// Number of weapon sets of the character (upstream `ItemsTab:GetWeaponSetCount`): the base
    /// sets, one more with `AdditionalWeaponSet`, and all sets while the third set is active.
    #[must_use]
    pub fn weapon_set_count(&self, third_set_active: bool, additional_set: bool) -> u32 {
        if third_set_active {
            MAX_WEAPON_SETS
        } else {
            (self.base_number_of_weapon_sets + u32::from(additional_set)).min(MAX_WEAPON_SETS)
        }
    }
}

/// Weapon sets that a build has slots for: `Weapon 1` to `Weapon 2 Set 3`.
const MAX_WEAPON_SETS: u32 = 3;

/// Entries of upstream `data.monsterConstants`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Poe2MonsterConstants {
    /// Critical damage bonus in percent.
    pub base_critical_hit_damage_bonus: f64,
    /// Highest physical damage reduction in percent.
    #[serde(rename = "maximum_physical_damage_reduction_%")]
    pub maximum_physical_damage_reduction: f64,
    /// Stun multiplier of physical hits in percent.
    #[serde(rename = "physical_hit_damage_stun_multiplier_+%_final_from_ot")]
    pub physical_hit_damage_stun_multiplier: f64,
    /// Stun multiplier of melee hits in percent.
    #[serde(rename = "melee_hit_damage_stun_multiplier_+%_final_from_ot")]
    pub melee_hit_damage_stun_multiplier: f64,
    /// Base duration of a stun of a monster in milliseconds.
    pub stun_base_duration_override_ms: f64,
}

impl Poe2MonsterConstants {
    /// Base duration of a stun of a monster in seconds.
    #[must_use]
    pub fn stun_base_duration(&self) -> f64 {
        self.stun_base_duration_override_ms / 1000.0
    }
}

/// Monster values by level.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Poe2MonsterTables {
    /// Buildup threshold of freeze, electrocution, stun, and pin.
    #[serde(rename = "monsterPoiseThresholdTable")]
    pub poise_threshold: MonsterTable,
    /// Ailment threshold.
    #[serde(rename = "monsterAilmentThresholdTable")]
    pub ailment_threshold: MonsterTable,
    /// Armor.
    #[serde(rename = "monsterArmourTable")]
    pub armor: MonsterTable,
    /// Accuracy rating.
    #[serde(rename = "monsterAccuracyTable")]
    pub accuracy: MonsterTable,
    /// Evasion rating.
    #[serde(rename = "monsterEvasionTable")]
    pub evasion: MonsterTable,
    /// Leech resistance in hundredths of a percent.
    #[serde(rename = "monsterLeechResistanceTable")]
    pub leech_resistance: MonsterTable,
    /// Damage of a monster that fights for the player.
    #[serde(rename = "monsterAllyDamageTable")]
    pub ally_damage: MonsterTable,
    /// Monster level of a minion by the level of its skill.
    #[serde(rename = "minionLevelTable")]
    pub minion_level: MonsterTable,
    /// Life.
    #[serde(rename = "monsterLifeTable")]
    pub life: MonsterTable,
    /// Life of a monster that fights for the player.
    #[serde(rename = "monsterAllyLifeTable")]
    pub ally_life: MonsterTable,
    /// Hit damage.
    #[serde(rename = "monsterDamageTable")]
    pub damage: MonsterTable,
}

/// Intrinsic stats of player minions (`PlayerMinionIntrinsicStats.datc64`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Poe2MinionIntrinsicStats {
    /// Additional critical hit damage bonus in percent on top of monster base.
    pub base_critical_hit_damage_bonus: f64,
}

/// Inherent stats of Bear form (`ShapeShiftForms` row `"WereBear"`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct BearFormStats {
    /// Base armor per character level (`physical_damage_reduction_rating_per_level`).
    pub physical_damage_reduction_rating_per_level: f64,
    /// Percent of armor applying to elemental damage taken
    /// (`armour_%_applies_to_fire_cold_lightning_damage`).
    #[serde(rename = "armour_%_applies_to_fire_cold_lightning_damage")]
    pub armour_applies_to_elemental_damage: f64,
}

/// Inherent stats of Wolf form (`ShapeShiftForms` row `"Wolf"`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct WolfFormStats {
    /// Increased movement speed in percent (`wolf_movement_velocity_+%_when_not_sprinting`).
    #[serde(rename = "wolf_movement_velocity_+%_when_not_sprinting")]
    pub movement_speed: f64,
}

/// Inherent stats of Wyvern form (`ShapeShiftForms` row `"Wyvern"`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct WyvernFormStats {
    /// Faster start of energy shield recharge in percent (`energy_shield_delay_-%`).
    #[serde(rename = "energy_shield_delay_-%")]
    pub energy_shield_recharge_faster: f64,
    /// Increased stun threshold in percent (`stun_threshold_+%`).
    #[serde(rename = "stun_threshold_+%")]
    pub stun_threshold: f64,
    /// Increased ailment threshold in percent (`ailment_threshold_+%`).
    #[serde(rename = "ailment_threshold_+%")]
    pub ailment_threshold: f64,
}

/// Inherent stats of `PoE` 2 shapeshift forms (`ShapeShiftForms.datc64`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Poe2ShapeshiftForms {
    /// Bear form stats.
    #[serde(rename = "WereBear")]
    pub bear: BearFormStats,
    /// Wolf form stats.
    #[serde(rename = "Wolf")]
    pub wolf: WolfFormStats,
    /// Wyvern form stats.
    #[serde(rename = "Wyvern")]
    pub wyvern: WyvernFormStats,
}
