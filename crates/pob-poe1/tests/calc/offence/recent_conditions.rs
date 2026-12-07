//! Conditions that the main skill implies in combat, and the Brand and stance config inputs.

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_bundle, gem};
use crate::{Spec, TestResult, data};

const MODS: &str = r#"<Input name="customMods" string="+1 to Dexterity if you've Cast a Spell Recently&#10;+2 to Dexterity if you've Hit Recently&#10;+4 to Dexterity if you've Used a Minion Skill Recently"/>"#;

/// Dexterity from the recent-use modifiers when `skill` is the main skill with `support`.
fn recent_use_dexterity(
    skill: &SkillSpec<'_>,
    base_flags: &[&str],
    support: Option<&SkillSpec<'_>>,
) -> Result<f64, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    add_skill(&mut bundle, skill)?;
    if let Some(support) = support {
        add_skill(&mut bundle, support)?;
    }
    let main = bundle
        .skills
        .iter_mut()
        .find(|def| def.id == skill.id)
        .ok_or("missing main skill")?;
    let set = main.stat_sets.first_mut().ok_or("missing stat set")?;
    set.base_flags
        .extend(base_flags.iter().map(|flag| (*flag).to_owned()));
    let gems = support.map_or_else(
        || gem(skill.id),
        |s| format!("{}{}", gem(skill.id), gem(s.id)),
    );
    let groups = format!(r#"<Skill enabled="true" mainActiveSkill="1" slot="">{gems}</Skill>"#);
    let run = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            groups: &groups,
            config,
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle, true)?.stat("Dex"))
    };
    Ok(run(&[MODS])? - run(&[])?)
}

fn spell<'a>(types: &'a [&'a str]) -> SkillSpec<'a> {
    SkillSpec {
        types,
        ..SkillSpec::spell(
            "RecentSpell",
            "spell_minimum_base_fire_damage",
            [10.0, 10.0],
            "FireMin",
        )
    }
}

#[test]
fn a_hitting_spell_implies_cast_and_hit_recently() -> TestResult {
    let dex = recent_use_dexterity(&spell(&["Spell", "Damage"]), &[], None)?;
    assert_eq!(dex, 3.0);
    Ok(())
}

#[test]
fn a_non_hitting_spell_implies_cast_but_not_hit_recently() -> TestResult {
    let dex = recent_use_dexterity(&spell(&["Spell"]), &[], None)?;
    assert_eq!(dex, 1.0);
    Ok(())
}

#[test]
fn totems_mines_and_traps_imply_no_recent_use() -> TestResult {
    for ground in ["SummonsTotem", "RemoteMined", "Trapped"] {
        let dex = recent_use_dexterity(&spell(&["Spell", "Damage", ground]), &[], None)?;
        assert_eq!(dex, 0.0, "{ground}");
    }
    Ok(())
}

#[test]
fn a_triggered_main_skill_is_not_used_but_still_hits() -> TestResult {
    let support = SkillSpec {
        add: &["Triggered"],
        ..SkillSpec::support(
            "TriggerSupport",
            &[],
            "cooldown_speed",
            [1.0, 1.0],
            "CooldownRecovery",
            "INC",
        )
    };
    let dex = recent_use_dexterity(&spell(&["Spell", "Damage"]), &[], Some(&support))?;
    assert_eq!(dex, 2.0);
    Ok(())
}

#[test]
fn a_minion_skill_implies_use_unless_the_minion_is_permanent() -> TestResult {
    let temporary = recent_use_dexterity(&spell(&["Spell", "Damage"]), &["minion"], None)?;
    assert_eq!(temporary, 7.0);
    let permanent = recent_use_dexterity(
        &spell(&["Spell", "Damage"]),
        &["minion", "permanentMinion"],
        None,
    )?;
    assert_eq!(permanent, 3.0);
    Ok(())
}

#[test]
fn active_brands_are_capped_by_the_brand_limit() -> TestResult {
    let mut bundle = data()?;
    let brand = SkillSpec {
        types: &["Spell", "Brand"],
        ..SkillSpec::spell(
            "TestBrand",
            "spell_minimum_base_fire_damage",
            [3.0, 3.0],
            "ActiveBrandLimit",
        )
    };
    add_skill(&mut bundle, &brand)?;
    let groups = format!(
        r#"<Skill enabled="true" mainActiveSkill="1" slot="">{}</Skill>"#,
        gem("TestBrand")
    );
    let per_brand = r#"<Input name="customMods" string="+1 to Dexterity per Brand"/>"#;
    let dex = |brands: u32| -> Result<f64, Box<dyn std::error::Error>> {
        let count = format!(r#"<Input name="ActiveBrands" number="{brands}"/>"#);
        let spec = Spec {
            groups: &groups,
            config: &[per_brand, &count],
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle, true)?.stat("Dex"))
    };
    let base = dex(0)?;
    assert_eq!(dex(2)? - base, 2.0);
    // The configured count is capped by the largest Brand limit.
    let capped = dex(50)? - base;
    assert!((2.0..50.0).contains(&capped), "capped at {capped}");
    Ok(())
}

#[test]
fn sand_stance_config_enables_sand_stance_modifiers() -> TestResult {
    let sand = r#"<Input name="customMods" string="+7 to Dexterity while in Sand Stance"/>"#;
    let stance = r#"<Input name="bloodSandStance" string="SAND"/>"#;
    let dex = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            config,
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &data()?, true)?.stat("Dex"))
    };
    let base = dex(&[])?;
    assert_eq!(dex(&[sand])?, base);
    assert_eq!(dex(&[sand, stance])?, base + 7.0);
    Ok(())
}

/// Dexterity of a build without game data and with config `config`.
fn dexterity(config: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    let spec = Spec {
        config,
        ..Spec::default()
    };
    Ok(crate::run(&spec, &[START_NODE])?.stat("Dex"))
}

#[test]
fn thrown_trap_or_mine_input_sets_the_trap_or_mine_thrown_recently_condition() -> TestResult {
    let mods = r#"<Input name="customMods" string="+7 to Dexterity if you've thrown a Trap or Mine Recently"/>"#;
    let thrown = r#"<Input name="conditionThrownTrapOrMineRecently" boolean="true"/>"#;
    assert_eq!(dexterity(&[mods, thrown])? - dexterity(&[mods])?, 7.0);
    Ok(())
}

#[test]
fn crit_recently_input_also_sets_skill_crit_recently() -> TestResult {
    let mods = r#"<Input name="customMods" string="+7 to Dexterity if your Skills have dealt a Critical Strike Recently"/>"#;
    let crit = r#"<Input name="conditionCritRecently" boolean="true"/>"#;
    assert_eq!(dexterity(&[mods, crit])? - dexterity(&[mods])?, 7.0);
    Ok(())
}
