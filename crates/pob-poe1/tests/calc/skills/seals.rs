//! Seals of the Unleash supports (`CalcOffence.lua:948-985`).

use pob_poe1::calc::Poe1CalcOutput;
use serde_json::json;

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, run_with_mods, spell_group,
};
use crate::{Spec, TestResult, data};

/// A spell with a cast time of 1 second that gains a seal every `cooldown` seconds.
fn spell_with_seals(
    cooldown: f64,
    config: &[&str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let spell = SkillSpec {
        types: &["Spell", "Damage", "CanRapidFire"],
        ..SkillSpec::spell("SealedSpell", "spell_min_fire", [100.0, 100.0], "FireMin")
    };
    add_skill(&mut bundle, &spell)?;
    let groups = spell_group("SealedSpell", 1);
    let spec = Spec {
        groups: &groups,
        config,
        ..Spec::default()
    };
    let mods = [
        ("HasSeals", "FLAG", json!(true)),
        ("SealCount", "BASE", json!(3.0)),
        ("SealGainFrequency", "BASE", json!(cooldown)),
        ("SealRepeatPenalty", "MORE", json!(-50.0)),
    ];
    run_with_mods(bundle, &mods, &spec, &[START_NODE])
}

#[test]
fn seals_repeat_the_spell_with_less_damage() -> TestResult {
    let out = spell_with_seals(0.55, &[])?;
    assert_close(out.stat("SealCooldown"), 0.55);
    assert_close(out.stat("SealMax"), 3.0);
    assert_close(out.stat("TimeMaxSeals"), 1.65);
    // The spell gains 1 / 0.55 seals for each 1.1 casts, at half damage.
    let repeats = 0.5 / 0.55 / 1.1;
    assert_close(
        out.stat("TotalDPS"),
        out.stat("AverageDamage") * out.stat("Speed") * (1.0 + repeats),
    );
    // Three hits in a burst, and the repeats deal half damage.
    assert_close(
        out.stat("AverageBurstDamage"),
        out.stat("AverageDamage") * 2.0,
    );
    Ok(())
}

#[test]
fn a_spell_can_wait_for_all_seals() -> TestResult {
    let out = spell_with_seals(0.5, &[r#"<Input name="waitForMaxSeals" boolean="true"/>"#])?;
    assert_close(out.stat("HitTime"), 1.5);
    assert_close(out.stat("TotalDPS"), out.stat("AverageDamage") * 2.5 / 1.5);
    Ok(())
}
