//! Opt-in breakdowns for the main skill and player defences.

pub(super) mod defence;
pub(super) mod offence;
pub(super) mod survivability;

use std::fmt;

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::{CalcMode, CalcRequest, Game};

use super::{Poe2GameData, calculate_with, setup};

/// Calculated stats for which the breakdown API can report modifiers.
pub const SUPPORTED_BREAKDOWN_STATS: &[&str] = &[
    "Str",
    "Dex",
    "Int",
    "Life",
    "Mana",
    "Spirit",
    "EnergyShield",
    "Armour",
    "Evasion",
    "Ward",
    "FireResist",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "BlockChance",
    "DeflectChance",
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
    "SpellBlockChance",
    "SpellSuppressionChance",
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
    "LifeLeechGainRate",
    "ManaLeechGainRate",
    "EnergyShieldLeechGainRate",
];

/// Reason a build cannot be used for a stat breakdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalcError {
    /// The document belongs to another game.
    WrongGame,
    /// No class in the passive tree matches the build.
    UnknownClass,
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongGame => f.write_str("build is not a PoE 2 build"),
            Self::UnknownClass => f.write_str("class not found in the passive tree"),
        }
    }
}

impl std::error::Error for CalcError {}

/// Calculates the modifier breakdown of a supported `PoE` 2 `mainOutput` stat in `mode`.
///
/// Returns `Ok(None)` for an unsupported stat or an absent numeric output.
///
/// # Errors
///
/// Returns an error when a supported stat is requested for another game or an unknown class.
pub fn stat_breakdown(
    build: &BuildDocument,
    data: &Poe2GameData<'_>,
    mode: CalcMode,
    stat_key: &str,
) -> Result<Option<StatBreakdown>, CalcError> {
    if !SUPPORTED_BREAKDOWN_STATS.contains(&stat_key) {
        return Ok(None);
    }
    if build.game != Game::Poe2 {
        return Err(CalcError::WrongGame);
    }
    if setup::resolve_class(build, data.tree).is_none() {
        return Err(CalcError::UnknownClass);
    }
    let mut breakdown = StatBreakdown::new(stat_key);
    let request = CalcRequest {
        mode,
        ..CalcRequest::default()
    };
    let result = calculate_with(build, *data, Some(&mut breakdown), &request);
    offence::capture_output(&mut breakdown, &result.output);
    let value = result.output.number(stat_key).or_else(|| match stat_key {
        "Accuracy" => result
            .output
            .number("MainHand.Accuracy")
            .or_else(|| result.output.number("OffHand.Accuracy")),
        "AverageHit" => result
            .output
            .number("MainHand.AverageHit")
            .or_else(|| result.output.number("OffHand.AverageHit"))
            .map(|_| breakdown.final_value),
        _ => None,
    });
    Ok(value.filter(|value| value.is_finite()).map(|value| {
        breakdown.final_value = value;
        breakdown
    }))
}
