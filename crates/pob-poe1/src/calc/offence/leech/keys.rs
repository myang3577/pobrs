//! Static modifier and output key tables for per-resource leech, on-hit, and on-kill recovery.

/// Index of the output table: `0` is top-level, `1` is `MainHand.`, `2` is `OffHand.`.
pub(super) const GLOBAL_TABLE: usize = 0;

/// Per-hand output table selector for leech stats.
#[derive(Clone, Copy)]
pub(in crate::calc::offence) enum HandTable {
    Main = 1,
    Off = 2,
}

/// Hit average damage output keys for each damage type in `DAMAGE_TYPES` order.
pub(super) const HIT_AVG_KEYS: [&str; 5] = [
    "PhysicalHitAverage",
    "LightningHitAverage",
    "ColdHitAverage",
    "FireHitAverage",
    "ChaosHitAverage",
];

/// Crit average damage output keys for each damage type in `DAMAGE_TYPES` order.
pub(super) const CRIT_AVG_KEYS: [&str; 5] = [
    "PhysicalCritAverage",
    "LightningCritAverage",
    "ColdCritAverage",
    "FireCritAverage",
    "ChaosCritAverage",
];

/// Static modifier names and output keys for one leeched resource.
pub(super) struct Resource {
    pub name: &'static str,
    pub leech_mod: &'static str,
    pub elem_leech_mod: &'static str,
    pub type_leech_mods: [&'static str; 5],
    pub cannot_leech: &'static str,
    pub cannot_leech_from_self: &'static str,
    pub cannot_gain: &'static str,
    pub self_damage_leech: &'static str,
    pub per_use_data: &'static str,
    pub max_instance: &'static str,
    pub instant_mod: &'static str,
    pub on_hit_mod: &'static str,
    pub self_on_hit_mod: &'static str,
    pub on_kill_mod: &'static str,
    pub leech_rate_mod: &'static str,
    pub max_rate: &'static str,
    pub recovery_rate_mod: &'static str,
    pub leech_instance_rate: &'static str,
    pub leech_rate: &'static str,
    pub leech_per_hit: &'static str,
    pub leech_gain_rate: &'static str,
    pub leech_gain_per_hit: &'static str,
    /// Keys indexed by table: `[global, MainHand, OffHand]`.
    pub leech: [&'static str; 3],
    pub leech_instant: [&'static str; 3],
    pub leech_instant_proportion: [&'static str; 3],
    pub leech_duration: [&'static str; 3],
    pub leech_instances: [&'static str; 3],
    pub leech_instant_rate: [&'static str; 3],
    pub on_hit: [&'static str; 3],
    pub on_hit_rate: [&'static str; 3],
    pub on_kill: [&'static str; 3],
}

macro_rules! resource_keys {
    ($name:literal, $lower:literal) => {
        Resource {
            name: $name,
            leech_mod: concat!("Damage", $name, "Leech"),
            elem_leech_mod: concat!("ElementalDamage", $name, "Leech"),
            type_leech_mods: [
                concat!("PhysicalDamage", $name, "Leech"),
                concat!("LightningDamage", $name, "Leech"),
                concat!("ColdDamage", $name, "Leech"),
                concat!("FireDamage", $name, "Leech"),
                concat!("ChaosDamage", $name, "Leech"),
            ],
            cannot_leech: concat!("CannotLeech", $name),
            cannot_leech_from_self: concat!("CannotLeech", $name, "FromSelf"),
            cannot_gain: concat!("CannotGain", $name),
            self_damage_leech: concat!("SelfDamage", $name, "Leech"),
            per_use_data: concat!($lower, "LeechPerUse"),
            max_instance: concat!("Max", $name, "LeechInstance"),
            instant_mod: concat!("Instant", $name, "Leech"),
            on_hit_mod: concat!($name, "OnHit"),
            self_on_hit_mod: concat!("Self", $name, "OnHit"),
            on_kill_mod: concat!($name, "OnKill"),
            leech_rate_mod: concat!($name, "LeechRate"),
            max_rate: concat!("Max", $name, "LeechRate"),
            recovery_rate_mod: concat!($name, "RecoveryRateMod"),
            leech_instance_rate: concat!($name, "LeechInstanceRate"),
            leech_rate: concat!($name, "LeechRate"),
            leech_per_hit: concat!($name, "LeechPerHit"),
            leech_gain_rate: concat!($name, "LeechGainRate"),
            leech_gain_per_hit: concat!($name, "LeechGainPerHit"),
            leech: [
                concat!($name, "Leech"),
                concat!("MainHand.", $name, "Leech"),
                concat!("OffHand.", $name, "Leech"),
            ],
            leech_instant: [
                concat!($name, "LeechInstant"),
                concat!("MainHand.", $name, "LeechInstant"),
                concat!("OffHand.", $name, "LeechInstant"),
            ],
            leech_instant_proportion: [
                concat!($name, "LeechInstantProportion"),
                concat!("MainHand.", $name, "LeechInstantProportion"),
                concat!("OffHand.", $name, "LeechInstantProportion"),
            ],
            leech_duration: [
                concat!($name, "LeechDuration"),
                concat!("MainHand.", $name, "LeechDuration"),
                concat!("OffHand.", $name, "LeechDuration"),
            ],
            leech_instances: [
                concat!($name, "LeechInstances"),
                concat!("MainHand.", $name, "LeechInstances"),
                concat!("OffHand.", $name, "LeechInstances"),
            ],
            leech_instant_rate: [
                concat!($name, "LeechInstantRate"),
                concat!("MainHand.", $name, "LeechInstantRate"),
                concat!("OffHand.", $name, "LeechInstantRate"),
            ],
            on_hit: [
                concat!($name, "OnHit"),
                concat!("MainHand.", $name, "OnHit"),
                concat!("OffHand.", $name, "OnHit"),
            ],
            on_hit_rate: [
                concat!($name, "OnHitRate"),
                concat!("MainHand.", $name, "OnHitRate"),
                concat!("OffHand.", $name, "OnHitRate"),
            ],
            on_kill: [
                concat!($name, "OnKill"),
                concat!("MainHand.", $name, "OnKill"),
                concat!("OffHand.", $name, "OnKill"),
            ],
        }
    };
}

pub(super) const RESOURCES: [Resource; 3] = [
    resource_keys!("Life", "life"),
    resource_keys!("EnergyShield", "energyshield"),
    resource_keys!("Mana", "mana"),
];
