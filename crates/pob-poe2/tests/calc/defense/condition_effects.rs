//! Effects of conditions on the player and the enemy (`CalcSetup.lua`, `calcs.initModDB`).

use crate::common::builders::num;
use crate::common::{eval_build, eval_simple, fire_spell, gem_slot};
use pob_poe2::calc::CalcOutput;
use serde_json::json;

/// Calculates a build without skills and items.
pub(super) fn eval(config: &str) -> Result<CalcOutput, String> {
    eval_build(&json!([]), &json!([]), "", "", config)
}

fn check(option: &str) -> String {
    format!(r#"<Input name="{option}" boolean="true"/>"#)
}

#[test]
fn a_debilitated_or_intimidated_enemy_deals_less_damage() -> Result<(), String> {
    for option in ["conditionEnemyDebilitated", "conditionEnemyIntimidated"] {
        let out = eval(&check(option))?;
        assert_eq!(num(&out, "PhysicalEnemyDamageMult")?, 0.9, "{option}");
    }
    Ok(())
}

#[test]
fn an_intimidated_enemy_takes_more_damage() -> Result<(), String> {
    let skills = json!([fire_spell("TestSpell", 100.0, 100.0)]);
    let hit = |config: &str| {
        let out = eval_simple(&skills, &gem_slot("TestSpell", false), config)?;
        num(&out, "AverageHit")
    };
    let intimidated = hit(&check("conditionEnemyIntimidated"))?;
    assert!((intimidated / hit("")? - 1.1).abs() < 1e-9, "{intimidated}");
    Ok(())
}

#[test]
fn blind_lowers_the_accuracy_and_evasion_of_the_player() -> Result<(), String> {
    let evasion = r#"<Input name="customMods" string="+1000 to Evasion Rating"/>"#;
    let plain = num(&eval(evasion)?, "Evasion")?;
    let blind = eval(&format!("{evasion}{}", check("conditionBlinded")))?;
    assert_eq!(num(&blind, "Evasion")?, (plain * 0.8).round());
    Ok(())
}

#[test]
fn a_level_below_the_one_of_the_boss_does_not_lower_its_damage() -> Result<(), String> {
    let low = eval(r#"<Input name="enemyLevel" number="5"/>"#)?;
    let damage = "PhysicalEnemyDamage";
    assert_eq!(num(&low, damage)?, num(&eval("")?, damage)?);
    Ok(())
}

/// Upstream `TestDefence_spec.lua`: "keeps reserved Life without granting Low Life under Chaos
/// Inoculation".
#[test]
fn reserving_the_life_of_chaos_inoculation_does_not_grant_low_life() -> Result<(), String> {
    let mods = |lines: &[&str]| {
        format!(
            r#"<Input name="customMods" string="{}"/>"#,
            lines.join("&#10;")
        )
    };
    let low_life_fire = "+20% to Fire Resistance while on Low Life";
    let ci = "Maximum Life becomes 1, Immune to Chaos Damage";
    let out = eval(&mods(&[ci, "Reserves 25% of Life", low_life_fire]))?;
    assert_eq!(num(&out, "LifeReserved")?, 1.0);
    assert_eq!(num(&out, "LifeUnreserved")?, 0.0);
    let base = eval(&mods(&[ci]))?;
    assert_eq!(num(&out, "FireResist")?, num(&base, "FireResist")?);
    // Without Chaos Inoculation, the same reservation leaves 75% of Life, which is not Low Life,
    // while a reservation of all but 1 point of Life is.
    let reserved = eval(&mods(&["Reserves 90% of Life", low_life_fire]))?;
    assert_eq!(
        num(&reserved, "FireResist")?,
        num(&eval(&mods(&[]))?, "FireResist")? + 20.0
    );
    Ok(())
}

#[test]
fn pain_attunement_requires_low_life_and_recent_hit_and_scales_enemy_crit_more()
-> Result<(), String> {
    // Ported from upstream `spec/System/TestDefence_spec.lua` (commit a895ab752).
    let cond_opt = |name: &str, cond: &str| {
        let modifier = crate::common::builders::mod_json(
            &format!("Condition:{cond}"),
            "FLAG",
            &json!(true),
            &json!([]),
        );
        json!({
            "id": name, "name": name, "label": name, "kind": "check",
            "choices": [], "default": null, "placeholder": null, "tooltip": null,
            "visibility": [], "implies": [], "hide_if_invalid": false,
            "show_all": "everywhere", "zero_applies": false, "has_apply": true,
            "effects": [{
                "enemy": false, "replaces": false, "source": "Config",
                "amount": null, "requires": null, "modifier": modifier
            }]
        })
    };
    let data = json!({
        "skills": [fire_spell("TestSpell", 100.0, 100.0)],
        "config_options": [{
            "name": "Combat",
            "headings": [],
            "options": [
                cond_opt("conditionLowLife", "LowLife"),
                cond_opt("conditionBeenHitRecently", "BeenHitRecently")
            ]
        }]
    });
    let custom = concat!(
        "20% more Damage for 8 seconds when you are Hit by an Enemy when on Low Life&#10;",
        "Hits against you have 50% more Critical Damage Bonus&#10;",
        "Hits against you have 20% reduced Critical Damage Bonus&#10;",
        "Cannot Evade enemy Attacks"
    );
    let run = |low_life: bool, been_hit: bool| -> Result<(f64, f64), String> {
        let cfg = format!(
            r#"<Input name="enemyCritChance" number="100"/>
               <Input name="enemyCritDamage" number="100"/>
               <Input name="conditionLowLife" boolean="{low_life}"/>
               <Input name="conditionBeenHitRecently" boolean="{been_hit}"/>
               <Input name="customMods" string="{custom}"/>"#
        );
        let out =
            crate::common::eval_build_with_data(&data, "", &gem_slot("TestSpell", false), &cfg)?;
        Ok((num(&out, "AverageHit")?, num(&out, "EnemyCritEffect")?))
    };
    let (base_hit, crit_effect) = run(false, false)?;
    // 1 + 1.0 * (100 * 0.8 * 1.5 / 100) = 2.2
    assert!((crit_effect - 2.2).abs() < 1e-6, "got {crit_effect}");
    assert!((run(true, false)?.0 - base_hit).abs() < 1e-6);
    assert!((run(false, true)?.0 - base_hit).abs() < 1e-6);
    assert!((run(true, true)?.0 / base_hit - 1.2).abs() < 1e-6);
    Ok(())
}

#[test]
fn active_mark_sets_marked_without_setting_cursed_on_enemy() -> Result<(), String> {
    let mark = crate::common::global_mod_skill(
        "TestMark",
        &["Spell", "Mark", "AppliesCurse"],
        ("mark_taken", 0.0),
        ("DamageTaken", "INC"),
        ("Curse", "Test Mark"),
    );
    let skills = json!([fire_spell("TestSpell", 100.0, 100.0), mark]);
    let skills_xml = format!(
        "{}{}",
        gem_slot("TestSpell", false),
        gem_slot("TestMark", true)
    );
    let cursed_mod =
        r#"<Input name="customMods" string="Enemies you Curse take 50% increased Damage"/>"#;
    let marked_mod =
        r#"<Input name="customMods" string="Enemies you Mark take 50% increased Damage"/>"#;
    let plain = num(&eval_simple(&skills, &skills_xml, "")?, "AverageHit")?;
    let with_cursed = num(
        &eval_simple(&skills, &skills_xml, cursed_mod)?,
        "AverageHit",
    )?;
    let with_marked = num(
        &eval_simple(&skills, &skills_xml, marked_mod)?,
        "AverageHit",
    )?;
    assert!(
        (with_cursed - plain).abs() < 1e-6,
        "Mark must not set Cursed"
    );
    assert!(
        (with_marked / plain - 1.5).abs() < 1e-6,
        "Mark must set Marked"
    );
    Ok(())
}

/// A blinded enemy cannot inflict the damaging ailments of the wording on the player, so the
/// player avoids them (`ModParser.lua:5406`, `CalcDefence.lua:1971-1976`).
#[test]
fn a_blinded_enemy_cannot_inflict_damaging_ailments() -> Result<(), String> {
    let wording = r#"<Input name="customMods" string="Targets Blinded by you cannot inflict Damaging Ailments"/>"#;
    let plain = eval(wording)?;
    let blinded = eval(&format!("{wording}{}", check("conditionEnemyBlinded")))?;
    for ailment in ["Bleed", "Poison", "Ignite"] {
        let stat = format!("{ailment}AvoidChance");
        assert_eq!(num(&plain, &stat)?, 0.0, "{stat}");
        assert_eq!(num(&blinded, &stat)?, 100.0, "{stat}");
    }
    assert_eq!(num(&blinded, "ShockAvoidChance")?, 0.0);
    Ok(())
}
