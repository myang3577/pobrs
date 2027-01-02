//! Modifiers that scale with Tribute, in each step of the calculation that reads them.

use pob_poe2::calc::CalcOutput;

use crate::common::builders::num;
use crate::common::real_data::eval_real;

/// A build with 255 Tribute, Rage, and the custom modifier `line`, which uses Purity of Fire.
fn output(line: &str) -> Result<CalcOutput, String> {
    let skills = r#"<SkillSet id="1"><Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Purity of Fire" skillId="PurityOfFirePlayer" level="20" enabled="true"/></Skill></SkillSet>"#;
    let config = format!(
        r#"<Input name="usePowerCharges" boolean="true"/><Input name="customMods" string="+255 to Tribute&#10;Gain 1 Rage when you kill an Enemy&#10;{line}"/>"#
    );
    eval_real("", "", skills, &config)
}

#[test]
fn rage_and_auras_read_tribute() -> Result<(), String> {
    let change = |line: &str, stat: &str| -> Result<(f64, f64), String> {
        Ok((num(&output("")?, stat)?, num(&output(line)?, stat)?))
    };
    let (rage, more_rage) = change("+1 to Maximum Rage per 50 Tribute", "MaximumRage")?;
    assert_eq!(more_rage - rage, 5.0);

    let aura = "15% increased Aura Magnitudes if you have at least 100 Tribute";
    let (fire, more_fire) = change(aura, "FireResist")?;
    assert!(more_fire > fire, "{fire} {more_fire}");
    Ok(())
}

#[test]
fn modifiers_per_charge_count_the_maximum_charges_of_tribute() -> Result<(), String> {
    let life = "10% increased maximum Life per Power Charge";
    let power = "+1 to Maximum Power Charges if you have at least 100 Tribute";
    let plain = num(&output("")?, "Life")?;
    let charged = num(&output(life)?, "Life")?;
    let one_more = num(&output(&format!("{life}&#10;{power}"))?, "Life")?;
    // Each of the 3 charges gives a tenth, and the Tribute gives a fourth charge.
    assert!((one_more - charged - (charged - plain) / 3.0).abs() <= 1.0);
    Ok(())
}

/// Upstream sums the attributes before Tribute (`CalcPerform.lua:690-696`).
#[test]
fn attributes_do_not_read_tribute() -> Result<(), String> {
    let strength = num(&output("")?, "Str")?;
    let out = output("+2 to Strength per 25 Tribute")?;
    assert_eq!(num(&out, "Str")?, strength);
    assert_eq!(num(&out, "Tribute")?, 255.0);
    Ok(())
}
