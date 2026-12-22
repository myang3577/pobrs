//! Energy shield recharge and Low Life thresholds that the client constants give.

use crate::common::builders::num;
use crate::common::client_constants::eval_with_constants;
use crate::common::{fire_spell, gem_slot};
use pob_data_gen::constants::Poe2Constants;
use pob_poe2::calc::CalcOutput;
use serde_json::json;

/// A build with a spell and the config `config`, after `change` edits the constants.
fn eval(config: &str, change: impl FnOnce(&mut Poe2Constants)) -> Result<CalcOutput, String> {
    eval_with_constants(
        &json!([fire_spell("TestSpell", 1.0, 1.0)]),
        (&gem_slot("TestSpell", false), config),
        change,
    )
}

fn custom_mods(line: &str) -> String {
    format!(r#"<Input name="customMods" string="{line}"/>"#)
}

/// `BaseShieldRegenCooldownTimeMs` gives the base energy shield recharge delay.
#[test]
fn energy_shield_recharge_delay_follows_the_client() -> Result<(), String> {
    let faster = custom_mods("25% faster start of Energy Shield Recharge");
    let delay = |ms: f64| -> Result<f64, String> {
        let out = eval(&faster, |constants| {
            constants
                .game_constants
                .base_energy_shield_recharge_delay_ms = ms;
        })?;
        num(&out, "EnergyShieldRechargeDelay")
    };
    assert!((delay(4000.0)? - 4.0 / 1.25).abs() < 1e-9);
    assert!((delay(5000.0)? - 5.0 / 1.25).abs() < 1e-9);
    Ok(())
}

/// `DefaultLowStatusThresholdPercent` gives the Low Life threshold.
#[test]
fn low_life_threshold_follows_the_client() -> Result<(), String> {
    let low_life = |percent: f64| -> Result<f64, String> {
        let out = eval("", |constants| {
            constants
                .game_constants
                .default_low_status_threshold_percent = percent;
        })?;
        num(&out, "LowLifePercentage")
    };
    assert!((low_life(35.0)? - 35.0).abs() < 1e-9);
    assert!((low_life(50.0)? - 50.0).abs() < 1e-9);
    Ok(())
}
