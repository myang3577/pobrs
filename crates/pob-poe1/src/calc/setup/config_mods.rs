//! Configuration inputs that add modifiers instead of state (`ConfigOptions.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType};

use crate::calc::config::Config;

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
    ] {
        if enabled {
            db.add_mod(Mod::flag(flag).with_source("Config"));
        }
    }
    add_skill_multipliers(db, config);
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
    add_spider_web(db, config);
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
            config.number(input)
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
        if let Some(m) = crate::calc::modlib::spider_web_stacks_mod(stacks) {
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
