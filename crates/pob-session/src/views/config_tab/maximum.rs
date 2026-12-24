//! The largest value that a number option can have in the build.

use pob_build::ConfigOptionView;

use crate::BuildView;

/// The options whose maximum is a stat of the build, with the stat.
const STATS: &[(&str, &str)] = &[
    ("overridePowerCharges", "PowerChargesMax"),
    ("overrideFrenzyCharges", "FrenzyChargesMax"),
    ("overrideEnduranceCharges", "EnduranceChargesMax"),
    ("overrideSiphoningCharges", "SiphoningChargesMax"),
    ("overrideChallengerCharges", "ChallengerChargesMax"),
    ("overrideBlitzCharges", "BlitzChargesMax"),
    ("overrideInspirationCharges", "InspirationChargesMax"),
    ("overrideBrineCharges", "BrineChargesMax"),
    ("overrideBloodCharges", "BloodChargesMax"),
    ("overrideSpiritCharges", "SpiritChargesMax"),
    ("overrideSpiritInfusion", "SpiritInfusionsMax"),
    ("overrideCrabBarriers", "CrabBarriersMax"),
    ("minionsOverridePowerCharges", "Minion.PowerChargesMax"),
    ("minionsOverrideFrenzyCharges", "Minion.FrenzyChargesMax"),
    (
        "minionsOverrideEnduranceCharges",
        "Minion.EnduranceChargesMax",
    ),
    ("overrideFortification", "MaximumFortification"),
    ("multiplierRage", "MaximumRage"),
    ("conditionShockEffect", "MaximumShock"),
    ("conditionEnemyChilledEffect", "MaximumChill"),
    ("conditionScorchedEffect", "MaximumScorch"),
    ("conditionBrittleEffect", "MaximumBrittle"),
    ("conditionSapEffect", "MaximumSap"),
    ("overrideBuffBlinded", "BlindEffectMod"),
    ("multiplierImpalesOnEnemy", "ImpaleStacksMax"),
    ("multiplierBleedsOnEnemy", "BleedStacksMax"),
    ("TotemsSummoned", "ActiveTotemLimit"),
    ("ActiveBrands", "ActiveBrandLimit"),
];

/// Ghost Shrouds have a fixed maximum, which no stat of the build gives.
const GHOST_SHROUDS: (&str, f64) = ("overrideGhostShrouds", 3.);

/// The largest value of `option` in `build`: the one that the build has now, or else the one that
/// the option states. `None` when it is not known.
#[must_use]
pub fn maximum(option: &ConfigOptionView, build: &BuildView) -> Option<f64> {
    let (shrouds, most) = GHOST_SHROUDS;
    STATS
        .iter()
        .find(|(name, _)| *name == option.name)
        .and_then(|(_, stat)| build.stats.get(*stat).copied())
        .or(option.limit)
        .or_else(|| (option.name == shrouds).then_some(most))
}

/// A maximum as text, with one decimal at most.
#[must_use]
pub fn maximum_text(maximum: f64) -> String {
    // Adding zero turns -0 into 0.
    ((maximum * 10.).round() / 10. + 0.).to_string()
}

#[cfg(test)]
mod tests {
    use pob_data_gen::game_data::ConfigOptionKind;

    use super::super::tests::{TestResult, build, option};
    use super::*;

    fn named(name: &str, limit: Option<f64>) -> ConfigOptionView {
        ConfigOptionView {
            name: name.to_owned(),
            limit,
            ..option("1", ConfigOptionKind::Count)
        }
    }

    #[test]
    fn the_build_gives_the_maximum_before_the_option() -> TestResult {
        let mut build = build()?;
        let power = named("overridePowerCharges", None);
        build.stats.insert("PowerChargesMax".to_owned(), 5.);
        assert_eq!(maximum(&power, &build), Some(5.));
        build.stats.insert("PowerChargesMax".to_owned(), 7.);
        assert_eq!(maximum(&power, &build), Some(7.));
        build.stats.remove("PowerChargesMax");
        assert_eq!(maximum(&power, &build), None);

        let infusion = named("overrideSpiritInfusion", Some(10.));
        build.stats.insert("SpiritInfusionsMax".to_owned(), 12.);
        assert_eq!(maximum(&infusion, &build), Some(12.));
        build.stats.remove("SpiritInfusionsMax");
        assert_eq!(maximum(&infusion, &build), Some(10.));

        assert_eq!(
            maximum(&named("overrideGhostShrouds", None), &build),
            Some(3.)
        );
        assert_eq!(maximum(&named("multiplierNearbyAlly", None), &build), None);
        Ok(())
    }

    #[test]
    fn a_maximum_has_one_decimal_at_most() {
        assert_eq!(maximum_text(5.), "5");
        assert_eq!(maximum_text(109.999_999), "110");
        assert_eq!(maximum_text(37.55), "37.6");
    }
}
