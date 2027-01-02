//! The largest number that a config option states: the limit of its modifiers, or else of its
//! help text.

use pob_data_gen::game_data::{ConfigOption, ConfigOptionKind};

/// The help text before the limit. "Base maximum Gale Force is 10" is no limit, because modifiers
/// of the build change it.
const PHRASES: [&str; 3] = ["up to ", "Maximum ", "maximum is "];

/// The largest number of `option` that has an effect, if the option states one.
pub(super) fn stated_limit(option: &ConfigOption) -> Option<f64> {
    if matches!(
        option.kind,
        ConfigOptionKind::Check | ConfigOptionKind::List
    ) {
        return None;
    }
    // Upstream cuts some counts of recent events to 100, but the game has no such limit.
    if option.name.ends_with("Recently") {
        return None;
    }
    option
        .effects
        .iter()
        .filter_map(|effect| effect.amount.as_ref())
        .filter(|amount| amount.input == option.name && amount.scale > 0.)
        .filter_map(|amount| Some((amount.max? - amount.offset) / amount.scale))
        .reduce(f64::max)
        .or_else(|| limit_in(option.tooltip.as_deref()?))
}

/// The number after one of the [`PHRASES`] in `text`. A percentage is the size of an effect.
fn limit_in(text: &str) -> Option<f64> {
    PHRASES.iter().find_map(|phrase| {
        text.match_indices(phrase).find_map(|(at, _)| {
            let rest = &text[at + phrase.len()..];
            let digits = rest.trim_start_matches(|digit: char| digit.is_ascii_digit());
            (!digits.starts_with('%'))
                .then(|| rest[..rest.len() - digits.len()].parse().ok())
                .flatten()
        })
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use pob_data_gen::game_data::ConfigSection;
    use serde::Deserialize;

    use super::{limit_in, stated_limit};

    const POE1: [(&str, f64); 26] = [
        ("OverloadedIntensity", 3.),
        ("aspectOfLunarisLunarProtection", 8.),
        ("aspectOfLunarisLunarResistance", 8.),
        ("aspectOfSolarisSunscaldStacks", 5.),
        ("barkskinStacks", 10.),
        ("bloodsoakedBannerStages", 10.),
        ("conditionCorruptingCryStages", 10.),
        ("configResonanceCount", 50.),
        ("configUnholyResonanceCount", 50.),
        ("fleshrendStacks", 3.),
        ("manabondMissingUnreservedManaPercentage", 100.),
        ("missingUnreservedLifePercent", 100.),
        ("multiplierBarnacleStacks", 10.),
        ("multiplierDefiance", 10.),
        ("multiplierFragileRegrowth", 10.),
        ("multiplierRampage", 1000.),
        ("multiplierRuptureStacks", 4.),
        ("multiplierSextant", 5.),
        ("multiplierWitheredStackCount", 15.),
        ("multiplierWitheredStackCountSelf", 15.),
        ("multiplierWoCExpiredDuration", 100.),
        ("overrideCruelty", 40.),
        ("overrideSpiritInfusion", 10.),
        ("raiseSpectreBladeVortexBladeCount", 5.),
        ("shardsConsumed", 12.),
        ("steelWards", 6.),
    ];

    const POE2: [(&str, f64); 30] = [
        ("configMistRavenCount", 30.),
        ("configResonanceCount", 300.),
        ("configSpectralWolfCount", 10.),
        ("enemyCriticalWeaknessStacks", 10.),
        ("manabondMissingUnreservedManaPercentage", 100.),
        ("multiplierCurrentLifePercentage", 100.),
        ("multiplierCurrentManaPercentage", 100.),
        ("multiplierDarkWhisper", 10.),
        ("multiplierDefiance", 10.),
        ("multiplierFaerieFireStackCount", 10.),
        ("multiplierFragileRegrowth", 10.),
        ("multiplierIncisionStackCount", 10.),
        ("multiplierLeviathanScale", 10.),
        ("multiplierRampage", 1000.),
        ("multiplierRuptureStacks", 3.),
        ("multiplierSatiated", 10.),
        ("multiplierSoulEater", 50.),
        ("multiplierTailwind", 10.),
        ("multiplierWitheredStackCount", 10.),
        ("multiplierWitheredStackCountSelf", 10.),
        ("multiplierWoCExpiredDuration", 100.),
        ("overrideCruelty", 40.),
        ("purpleFlameStacks", 10.),
        ("pustuleDamageTaken", 100.),
        ("raiseSpectreBladeVortexBladeCount", 5.),
        ("raiseSpidersSpiderCount", 20.),
        ("shardsConsumed", 12.),
        ("steelWards", 6.),
        ("stoicismSeconds", 20.),
        ("whirlwindStages", 4.),
    ];

    /// The part of the exported game data with the options.
    #[derive(Deserialize)]
    struct Exported {
        config_options: Vec<ConfigSection>,
    }

    fn limits(game: &str) -> Result<BTreeMap<String, f64>, Box<dyn std::error::Error>> {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let exported: Exported =
            serde_json::from_slice(&std::fs::read(data.join(format!("game-data-{game}.json")))?)?;
        let options = exported
            .config_options
            .iter()
            .flat_map(|section| &section.options);
        Ok(options
            .filter_map(|option| Some((option.name.clone(), stated_limit(option)?)))
            .collect())
    }

    #[test]
    fn the_options_of_both_games_state_these_limits() -> Result<(), Box<dyn std::error::Error>> {
        let expected = |limits: &[(&str, f64)]| {
            let limits = limits.iter();
            limits
                .map(|(name, limit)| ((*name).to_owned(), *limit))
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(limits("poe1")?, expected(&POE1));
        assert_eq!(limits("poe2")?, expected(&POE2));
        Ok(())
    }

    #[test]
    fn the_help_states_a_limit_without_a_percentage() {
        for (text, limit) in [
            ("Gained when you take Damage, up to 8 stacks", Some(8.)),
            ("Maximum 10 stacks.", Some(10.)),
            ("Default is 1; maximum is 5", Some(5.)),
            ("up to 40% more damage, up to 3 times", Some(3.)),
            ("grants up to 40% more damage", None),
            ("up to a base of 45 stacks", None),
            ("Base maximum Gale Force is 10.", None),
            ("Maximum is limited by the number of Projectiles", None),
        ] {
            assert_eq!(limit_in(text), limit, "{text}");
        }
    }
}
