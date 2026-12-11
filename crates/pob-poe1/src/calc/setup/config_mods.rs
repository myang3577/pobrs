//! Configuration inputs that add modifiers instead of state (`ConfigOptions.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType};

use crate::calc::config::Config;
use crate::calc::modlib;

/// Config inputs that add modifiers instead of state (`ConfigOptions.lua` `apply`).
pub(super) fn apply(db: &mut ModDB<'_>, enemy_db: &mut ModDB<'_>, config: &Config) {
    let delirious_damage = config.delirious().1;
    if delirious_damage > 0.0 {
        enemy_db.add_mod(
            Mod::number("Damage", ModType::Inc, delirious_damage).with_source("Delirious"),
        );
    }
    // The mace mastery culling strike needs always-stunning hits (`ConfigOptions.lua:1724`).
    if config.flag("conditionHitsAlwaysStun") {
        db.add_mod(
            Mod::number("CullPercent", ModType::Max, 10.0)
                .with_source("Config")
                .with_tag(ModTag::condition("Combat"))
                .with_tag(ModTag::condition("maceMasteryStunCullSpecced")),
        );
    }
    for (enabled, flag) in [
        (
            config.text("bloodSandStance") == Some("SAND"),
            "Condition:SandStance",
        ),
        (
            config.flag("flameWallAddedDamage"),
            "Condition:FlameWallAddedDamage",
        ),
        (
            config.text("warcryMode") == Some("MAX"),
            "Condition:WarcryMaxHit",
        ),
        (
            config.text("prideEffect") == Some("MAX"),
            "Condition:PrideMaxEffect",
        ),
        (
            config.flag_or("targetBrandedEnemy", true),
            "Condition:TargetingBrandedEnemy",
        ),
    ] {
        if enabled {
            db.add_mod(Mod::flag(flag).with_source("Config"));
        }
    }
    add_skill_multipliers(db, config);
    add_minion_config(db, config);
    if let Some(count) = config.input_number("witchhuntersPyreBurningDebuffs") {
        db.state.set_multiplier(
            "WitchhuntersPyreAdditionalBurningDebuff",
            (count - 1.0).max(0.0),
        );
    }
    for (input, name) in [
        ("overrideBleedStackPotential", "BleedStackPotentialOverride"),
        (
            "overrideIgniteStackPotential",
            "IgniteStackPotentialOverride",
        ),
    ] {
        if let Some(potential) = config.input_number(input)
            && potential > 0.0
        {
            db.add_mod(Mod::number(name, ModType::Override, potential).with_source("Config"));
        }
    }
    for name in [
        "TotalMinionLife",
        "TotalSpectreLife",
        "TotalTotemLife",
        "TotalRadianceSentinelLife",
        "TotalVoidSpawnLife",
        "TotalStoneGolemLife",
        "TotalVaalRejuvenationTotemLife",
    ] {
        if let Some(life) = config.input_number(name) {
            db.add_mod(Mod::number(name, ModType::Override, life).with_source("Config"));
        }
    }
    if let Some(life) = config.input_number("minionPactLife") {
        db.add_mod(Mod::number("Multiplier:MinionLife", ModType::Base, life).with_source("Config"));
    }
    add_spider_web(db, config);
}

fn apply_nearby_multiplier(db: &mut ModDB<'_>, enemy_db: &mut ModDB<'_>, name: &str, value: f64) {
    if name == "NearbyEnemies" || name == "NearbyRareOrUniqueEnemies" {
        db.add_mod(
            Mod::number("Multiplier:NearbyEnemies", ModType::Base, value).with_source("Config"),
        );
    }
    if name == "NearbyRareOrUniqueEnemies" {
        db.state
            .set_condition("AtMostOneNearbyRareOrUniqueEnemy", value <= 1.0);
        if value >= 1.0 {
            enemy_db
                .state
                .set_condition("NearbyRareOrUniqueEnemy", true);
        }
    }
}

/// Sets the `multiplier*` config inputs (`ConfigOptions.lua`).
pub(super) fn apply_multipliers(db: &mut ModDB<'_>, enemy_db: &mut ModDB<'_>, config: &Config) {
    for (name, value) in config.multipliers() {
        if matches!(name, "WitheredStackCount" | "ImpalesOnEnemy") {
            continue;
        }
        // Summoned-minion config inputs override computed counts when non-zero
        // (`ConfigOptions.lua:1162-1170`).
        if matches!(
            name,
            "SummonedMinion" | "NonVaalSummonedMinion" | "PermanentMinion"
        ) {
            if value != 0.0 {
                db.add_mod(
                    Mod::number(&format!("Multiplier:{name}"), ModType::Override, value)
                        .with_source("Config")
                        .with_tag(ModTag::condition("Combat")),
                );
            }
            continue;
        }
        let key = match name {
            "Rage" => "RageStack",
            "SoulEater" => "SoulEaterStack",
            "Channelling" => "ChannellingTime",
            other => other,
        };
        apply_nearby_multiplier(db, enemy_db, name, value);
        if name != "NearbyEnemies" {
            db.state.set_multiplier(key, value);
        }
        // `implyCond = "Channelling"` (`ConfigOptions.lua:1297`).
        if name == "Channelling" && value > 0.0 {
            db.state.set_condition("Channelling", true);
        }
    }
}

fn add_skill_multipliers(db: &mut ModDB<'_>, config: &Config) {
    for (input, multiplier, cap) in [
        ("intensifyIntensity", "Multiplier:Intensity", f64::INFINITY),
        ("OverloadedIntensity", "Multiplier:OverloadedIntensity", 3.0),
        (
            "configUnholyResonanceCount",
            "Multiplier:UnholyResonanceCount",
            50.0,
        ),
        (
            "sigilOfPowerStages",
            "Multiplier:SigilOfPowerStage",
            f64::INFINITY,
        ),
    ] {
        let count = if input == "sigilOfPowerStages" {
            config.number(input).or(Some(1.0))
        } else {
            config.input_number(input)
        };
        if let Some(count) = count {
            db.add_mod(
                Mod::number(multiplier, ModType::Base, count.clamp(0.0, cap)).with_source("Config"),
            );
        }
    }
}

fn add_spider_web(db: &mut ModDB<'_>, config: &Config) {
    if let Some(stacks) = config.number("aspectOfTheSpiderWebStacks") {
        if let Some(m) = modlib::spider_web_stacks_mod(stacks) {
            db.add_mod(m);
        }
        if stacks > 0.0 {
            db.state.set_condition("AspectOfTheSpiderActive", true);
        }
    }
}

pub(super) fn add_infinite_warcry_power(db: &mut ModDB<'_>) {
    if db.flag(&["WarcryInfinitePower"], &EvalConfig::default()) {
        db.add_mod(Mod::number("WarcryPower", ModType::Override, 999_999.0));
        db.state.set_multiplier("WarcryPower", 999_999.0);
    }
}

/// Minion config inputs, added as `MinionModifier` lists
/// (`ConfigOptions.lua:203-208, 452-456, 999-1016, 1039-1041`).
fn add_minion_config(db: &mut ModDB<'_>, config: &Config) {
    let combat = || ModTag::condition("Combat");
    let mut inner: Vec<Mod> = Vec::new();
    for (input, name) in [
        ("minionsConditionFullLife", "Condition:FullLife"),
        ("minionsConditionLowLife", "Condition:LowLife"),
    ] {
        if config.flag(input) {
            inner.push(Mod::flag(name).with_source("Config"));
        }
    }
    if config.flag("minionBuffOnslaught") {
        inner.push(
            Mod::flag("Condition:Onslaught")
                .with_source("Config")
                .with_tag(combat()),
        );
    }
    for charge in ["Power", "Frenzy", "Endurance"] {
        if !config.flag(&format!("minionsUse{charge}Charges")) {
            continue;
        }
        inner.push(
            Mod::flag(&format!("Use{charge}Charges"))
                .with_source("Config")
                .with_tag(combat()),
        );
        if let Some(count) = config.input_number(&format!("minionsOverride{charge}Charges")) {
            inner.push(
                Mod::number(&format!("{charge}Charges"), ModType::Override, count)
                    .with_source("Config")
                    .with_tag(combat()),
            );
        }
    }
    if config.flag("feedingFrenzyFeedingFrenzyActive") {
        db.add_mod(Mod::flag("Condition:FeedingFrenzyActive").with_source("Config"));
        for (name, mod_type) in [
            ("Damage", ModType::More),
            ("MovementSpeed", ModType::Inc),
            ("Speed", ModType::Inc),
        ] {
            inner.push(Mod::number(name, mod_type, 10.0).with_source("Feeding Frenzy"));
        }
    }
    for m in inner {
        db.add_mod(modlib::minion_modifier(m, "Config"));
    }
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

    use super::add_skill_multipliers;
    use crate::calc::config::Config;

    fn multiplier(config_set: &str, name: &str) -> Result<f64, Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(&format!(
            "<PathOfBuilding><Build className=\"Witch\"/><Config><ConfigSet id=\"1\">\
             {config_set}</ConfigSet></Config></PathOfBuilding>"
        ))?;
        let mut db = ModDB::new();
        add_skill_multipliers(&mut db, &Config::from_document(&doc));
        Ok(db.sum(ModType::Base, &[name], &EvalConfig::default()))
    }

    #[test]
    fn unholy_resonance_count_is_clamped() -> Result<(), Box<dyn std::error::Error>> {
        let count = |value: &str| {
            multiplier(
                &format!(r#"<Input name="configUnholyResonanceCount" number="{value}"/>"#),
                "Multiplier:UnholyResonanceCount",
            )
        };
        assert_eq!(count("30")?, 30.0);
        assert_eq!(count("80")?, 50.0);
        assert_eq!(count("-5")?, 0.0);
        Ok(())
    }

    #[test]
    fn sigil_of_power_stages_fall_back_to_the_placeholder() -> Result<(), Box<dyn std::error::Error>>
    {
        let stages = |config_set: &str| multiplier(config_set, "Multiplier:SigilOfPowerStage");
        let placeholder = r#"<Placeholder name="sigilOfPowerStages" number="3"/>"#;
        assert_eq!(stages(placeholder)?, 3.0);
        let input = r#"<Input name="sigilOfPowerStages" number="0"/>"#;
        assert_eq!(stages(&format!("{placeholder}{input}"))?, 0.0);
        Ok(())
    }
}
