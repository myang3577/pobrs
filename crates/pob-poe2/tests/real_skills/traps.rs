//! The Trap keyword of 1.0 Traps (`TestTrapKeyword_spec.lua`).

use pob_core::build_xml::BuildDocument;
use pob_poe2::calc::{CalcResult, group_active_skill_entries};

use super::{Build, Group, num, real_data};

/// Fire Trap with the extra modifiers `mods`, with the skill `id` of the gem as main skill.
fn fire_trap(id: &str, mods: &[&str]) -> Result<CalcResult, String> {
    trap_group(id, &[("Fire Trap", 20)], mods)
}

fn trap_group(
    id: &str,
    gems: &'static [(&'static str, u32)],
    mods: &[&str],
) -> Result<CalcResult, String> {
    let group = Group::new(gems);
    let data = &real_data()?.data;
    let xml = format!(
        r#"<PathOfBuilding2><Build level="1" className="Ranger" mainSocketGroup="1"/>
        <Skills activeSkillSet="1"><SkillSet id="1">{}</SkillSet></Skills></PathOfBuilding2>"#,
        group.xml(data)?
    );
    let doc = BuildDocument::parse(&xml).map_err(|err| err.to_string())?;
    let main = group_active_skill_entries(data, &doc.skill_sets[0].groups[0])
        .iter()
        .position(|(_, skill)| skill.id == id)
        .ok_or_else(|| format!("no {id}"))?;
    Build::new(&[group.main(main + 1)])
        .items(&[("Weapon 1", "Rarity: NORMAL\nBasket Trap")])
        .custom_mods(mods)
        .calculate()
}

#[test]
fn trap_throwing_cooldown_recovery_applies_to_the_trap_throw() -> Result<(), String> {
    let cooldown = |mods: &[&str]| -> Result<f64, String> {
        fire_trap("FireTrapThrowPlayer", mods)?
            .output
            .number("Cooldown")
            .ok_or_else(|| "no Cooldown".to_owned())
    };
    let base = cooldown(&[])?;
    let faster = cooldown(&["100% increased Cooldown Recovery Rate for throwing Traps"])?;
    assert!((faster - base / 2.0).abs() <= 0.01, "{faster} {base}");
    Ok(())
}

#[test]
fn increased_trap_damage_applies_to_the_damage_of_a_thrown_trap() -> Result<(), String> {
    let damage = |mods: &[&str]| num(&fire_trap("FireTrapPlayer", mods)?, "AverageDamage");
    let base = damage(&[])?;
    assert!(base > 0.0);
    let doubled = damage(&["100% increased Trap Damage"])?;
    // The damage of each hit is rounded.
    assert!(
        (doubled - base * 2.0).abs() <= base * 0.02,
        "{doubled} {base}"
    );
    Ok(())
}

#[test]
fn multitrap_lowers_the_damage_of_the_supported_trap() -> Result<(), String> {
    let damage = |gems: &'static [(&'static str, u32)]| {
        num(&trap_group("FireTrapPlayer", gems, &[])?, "AverageDamage")
    };
    let base = damage(&[("Fire Trap", 20)])?;
    let supported = damage(&[("Fire Trap", 20), ("Multitrap", 1)])?;
    // The damage of each hit is rounded.
    assert!(
        (supported - base * 0.8).abs() <= base * 0.02,
        "{supported} {base}"
    );
    Ok(())
}
