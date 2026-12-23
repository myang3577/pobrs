//! Character constants that the `PoE` 1 engine reads.

use serde::Deserialize;

/// Entries of upstream `data.characterConstants`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Poe1CharacterConstants {
    /// Base duration of an impale in milliseconds.
    pub impaled_debuff_base_duration_ms: f64,
    /// Base maximum Soul Eater stacks.
    pub soul_eater_maximum_stacks: f64,
    /// Base life gained per level.
    pub life_per_level: f64,
    /// Base mana gained per level.
    pub mana_per_level: f64,
    /// Base accuracy rating gained per level.
    pub accuracy_rating_per_level: f64,
    /// Base evasion rating.
    pub base_evasion_rating: f64,
    /// Base critical strike multiplier in percent, including the original hit.
    pub base_critical_strike_multiplier: f64,
    /// Damage over time multiplier of ailments from critical strikes.
    #[serde(rename = "critical_ailment_dot_multiplier_+")]
    pub critical_ailment_dot_multiplier: f64,
    /// Base maximum resistance in percent.
    #[serde(rename = "base_maximum_all_resistances_%")]
    pub base_maximum_all_resistances: f64,
    /// Base maximum attack block chance in percent.
    #[serde(rename = "maximum_block_%")]
    pub maximum_block: f64,
    /// Base maximum spell block chance in percent.
    #[serde(rename = "base_maximum_spell_block_%")]
    pub base_maximum_spell_block: f64,
    /// Base active totem limit.
    pub base_number_of_totems_allowed: f64,
    /// Base active trap limit.
    pub base_number_of_traps_allowed: f64,
    /// Base active mine limit.
    pub base_number_of_remote_mines_allowed: f64,
    /// Base active brand limit.
    pub base_total_number_of_sigils_allowed: f64,
    /// Highest number of Scorching Ray stages.
    pub max_fire_beam_stacks: f64,
    /// Number of hits that trigger one impale.
    pub impaled_debuff_number_of_reflected_hits: f64,
    /// Maximum power charges.
    pub max_power_charges: f64,
    /// Maximum frenzy charges.
    pub max_frenzy_charges: f64,
    /// Maximum endurance charges.
    pub max_endurance_charges: f64,
    /// Maximum Inspiration charges.
    pub maximum_righteous_charges: f64,
    /// Maximum Blood Charges.
    pub maximum_blood_scythe_charges: f64,
    /// Maximum life recovery from leech per minute in percent.
    #[serde(rename = "maximum_life_leech_rate_%_per_minute")]
    pub maximum_life_leech_rate: f64,
    /// Maximum mana recovery from leech per minute in percent.
    #[serde(rename = "maximum_mana_leech_rate_%_per_minute")]
    pub maximum_mana_leech_rate: f64,
    /// Maximum energy shield recovery from leech per minute in percent.
    #[serde(rename = "maximum_energy_shield_leech_rate_%_per_minute")]
    pub maximum_energy_shield_leech_rate: f64,
    /// Maximum life recovery per leech instance in percent.
    #[serde(rename = "maximum_life_leech_amount_per_leech_%_max_life")]
    pub maximum_life_leech_instance: f64,
    /// Maximum mana recovery per leech instance in percent.
    #[serde(rename = "maximum_mana_leech_amount_per_leech_%_max_mana")]
    pub maximum_mana_leech_instance: f64,
    /// Maximum energy shield recovery per leech instance in percent.
    #[serde(rename = "maximum_energy_shield_leech_amount_per_leech_%_max_energy_shield")]
    pub maximum_energy_shield_leech_instance: f64,
    /// Base maximum Rage.
    pub maximum_rage: f64,
    /// Time in milliseconds after the last Rage gain before Rage starts to decay.
    pub rage_loss_delay_ms: f64,
    /// Base maximum Fortification.
    pub base_max_fortification: f64,
    /// Chance to deal triple damage per Brutal Charge in percent.
    #[serde(rename = "chance_to_deal_triple_damage_%_per_brutal_charge")]
    pub chance_to_deal_triple_damage_per_brutal_charge: f64,
    /// More ailment damage per Affliction Charge in percent.
    #[serde(rename = "ailment_damage_+%_final_per_affliction_charge")]
    pub ailment_damage_per_affliction_charge: f64,
    /// More non-damaging ailment effect per Affliction Charge in percent.
    #[serde(rename = "non_damaging_ailment_effect_+%_final_per_affliction_charge")]
    pub non_damaging_ailment_effect_per_affliction_charge: f64,
    /// Elemental damage recouped as energy shield per Absorption Charge in percent.
    #[serde(
        rename = "elemental_damage_taken_goes_to_energy_shield_over_4_seconds_%_per_absorption_charge"
    )]
    pub elemental_energy_shield_recoup_per_absorption_charge: f64,
    /// Physical damage gained as extra cold damage per Brine Charge in percent.
    #[serde(rename = "physical_damage_%_to_add_as_cold_per_brine_charge")]
    pub physical_damage_as_cold_per_brine_charge: f64,
    /// Physical damage gained as extra lightning damage per Brine Charge in percent.
    #[serde(rename = "physical_damage_%_to_add_as_lightning_per_brine_charge")]
    pub physical_damage_as_lightning_per_brine_charge: f64,
    /// Increased critical strike chance per power charge in percent.
    #[serde(rename = "critical_strike_chance_+%_per_power_charge")]
    pub critical_strike_chance_per_power_charge: f64,
    /// Increased attack speed per frenzy charge in percent.
    #[serde(rename = "base_attack_speed_+%_per_frenzy_charge")]
    pub attack_speed_per_frenzy_charge: f64,
    /// Increased cast speed per frenzy charge in percent.
    #[serde(rename = "base_cast_speed_+%_per_frenzy_charge")]
    pub cast_speed_per_frenzy_charge: f64,
    /// More damage per frenzy charge in percent.
    #[serde(rename = "object_inherent_damage_+%_final_per_frenzy_charge")]
    pub damage_per_frenzy_charge: f64,
    /// Physical damage reduction per endurance charge in percent.
    #[serde(rename = "physical_damage_reduction_%_per_endurance_charge")]
    pub physical_damage_reduction_per_endurance_charge: f64,
    /// Elemental damage reduction per endurance charge in percent.
    #[serde(rename = "elemental_damage_reduction_%_per_endurance_charge")]
    pub elemental_damage_reduction_per_endurance_charge: f64,
    /// More attack speed while dual wielding in percent.
    #[serde(rename = "dual_wield_inherent_attack_speed_+%_final")]
    pub dual_wield_attack_speed: f64,
    /// Base block chance while dual wielding in percent.
    #[serde(rename = "inherent_block_while_dual_wielding_%")]
    pub dual_wield_block: f64,
    /// More damage taken from hits per Fortification in percent.
    #[serde(rename = "damage_taken_when_hit_+%_final_per_fortification")]
    pub fortification_hit_damage_taken: f64,
}
