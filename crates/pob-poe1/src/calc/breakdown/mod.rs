//! Opt-in breakdown of a player or main skill stat.

use std::cell::OnceCell;

use pob_core::CalcMode;
use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;

use crate::calc::{CalcError, Poe1CalcOutput, Poe1GameData, setup};

pub(super) mod calcs;
pub(super) mod defense;
pub(super) mod offense;
pub(super) mod survivability;

pub(super) use self::defense::{DefenseStage, item_source};

/// Calculated stats for which the breakdown API can report modifiers and formula inputs.
pub const SUPPORTED_BREAKDOWN_STATS: &[&str] = &[
    "Str",
    "Dex",
    "Int",
    "Life",
    "Mana",
    "EnergyShield",
    "Armour",
    "Evasion",
    "Ward",
    "FireResist",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "BlockChance",
    "SpellBlockChance",
    "SpellSuppressionChance",
    "MovementSpeedMod",
    "Speed",
    "CritChance",
    "CritMultiplier",
    "Accuracy",
    "AverageDamage",
    "TotalDPS",
    "HitChance",
    "AccuracyHitChance",
    "AverageHit",
    "CombinedDPS",
    "FullDPS",
    "TotalDotDPS",
    "IgniteDPS",
    "BleedDPS",
    "PoisonDPS",
    "TotalPoisonDPS",
    "ImpaleDPS",
    "PhysicalDamageReduction",
    "MeleeEvadeChance",
    "EffectiveMovementSpeedMod",
    "TotalEHP",
    "PhysicalMaximumHitTaken",
    "FireMaximumHitTaken",
    "ColdMaximumHitTaken",
    "LightningMaximumHitTaken",
    "ChaosMaximumHitTaken",
    "LifeRegen",
    "ManaRegen",
    "EnergyShieldRegen",
    "LifeRecharge",
    "EnergyShieldRecharge",
];

/// Calculates the modifier breakdown for a supported `mainOutput` stat in `mode`.
///
/// Returns `Ok(None)` for an unsupported stat or an absent numeric output.
///
/// # Errors
///
/// Returns the calculation setup error if a supported stat cannot be evaluated.
pub fn stat_breakdown(
    build: &BuildDocument,
    data: &Poe1GameData<'_>,
    mode: CalcMode,
    stat_key: &str,
) -> Result<Option<StatBreakdown>, CalcError> {
    stat_breakdown_with(build, data, (mode, None), stat_key)
}

/// Calculates the modifier breakdown for a supported `mainOutput` stat in `mode`, with the group
/// `calcs_group` of the active skill set and its Calcs tab choices as the main group, or with the
/// main group when it is `None`.
///
/// Returns `Ok(None)` for an unsupported stat or an absent numeric output.
///
/// # Errors
///
/// Returns the calculation setup error if a supported stat cannot be evaluated.
pub fn stat_breakdown_with(
    build: &BuildDocument,
    data: &Poe1GameData<'_>,
    (mode, calcs_group): (CalcMode, Option<usize>),
    stat_key: &str,
) -> Result<Option<StatBreakdown>, CalcError> {
    let calcs = calcs_group.and_then(|group| build.with_calcs_group(group));
    let build = calcs.as_ref().unwrap_or(build);
    if !SUPPORTED_BREAKDOWN_STATS.contains(&stat_key) {
        return Ok(None);
    }
    let own_doc = OnceCell::new();
    let mut env = setup::build_env(build, &own_doc, data, (mode, None, None))?;
    let mut out = Poe1CalcOutput::default();
    let mut breakdown = StatBreakdown::new(stat_key);
    if offense::is_offense(stat_key) {
        super::defense::calculate(&mut env, &mut out);
        super::offense::breakdown(&mut env, &mut out, &mut breakdown);
        offense::capture_output(&mut breakdown, &out, env.constants.misc.dot_dps_cap);
    } else {
        super::defense::calculate_with(&mut env, &mut out, Some(&mut breakdown));
    }
    // An attack has some stats for its weapons only.
    let mut values = ["", "MainHand.", "OffHand."]
        .into_iter()
        .filter_map(|hand| out.stats.get(&format!("{hand}{stat_key}")));
    Ok(values
        .next()
        .copied()
        .filter(|value| value.is_finite())
        .map(|value| {
            breakdown.final_value = value;
            breakdown
        }))
}
