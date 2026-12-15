//! Gem level keywords, socket limits, and global effects.

use crate::{Gear, Node, Spec, TestResult, data};

use crate::calc::fixtures::{START_NODE, run_with_extra_bases};

/// Main skill stat with one notable that has the given lines.
fn main_skill_stat(
    stat: &str,
    lines: &'static [&'static str],
) -> Result<f64, Box<dyn std::error::Error>> {
    let nodes = [START_NODE, Node(2, "Gems", "notable", lines)];
    let spec = Spec {
        skill: true,
        nodes: &[2],
        ..Spec::default()
    };
    // A level that the skill does not have becomes one that it has (`calcLib.validateGemLevel`).
    let mut bundle = data()?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    let mut second = skill.levels[0].clone();
    second.level = 2;
    skill.levels.push(second);
    Ok(crate::calc::fixtures::run_with_mods(bundle, &[], &spec, &nodes)?.stat(stat))
}

#[test]
fn gem_level_keywords_match_every_word_or_the_gem_name() -> TestResult {
    let level = |lines: &'static [&'static str]| main_skill_stat("GemLevel", lines);
    let base = level(&["+0 to Level of all Spell Skill Gems"])?;
    assert_eq!(
        level(&["+1 to Level of all Melee Attack Skill Gems"])?,
        base + 1.0
    );
    assert_eq!(
        level(&["+1 to Level of all Attack Skill Gems"])?,
        base + 1.0
    );
    assert_eq!(level(&["+1 to Level of all TestStrike Gems"])?, base + 1.0);
    assert_eq!(
        level(&["+1 to Level of all Spell Attack Skill Gems"])?,
        base
    );
    Ok(())
}

#[test]
fn quality_of_all_skill_gems_raises_the_main_skill_quality() -> TestResult {
    let quality = |lines: &'static [&'static str]| main_skill_stat("GemQuality", lines);
    let base = quality(&["+0% to Quality of all Skill Gems"])?;
    assert_eq!(
        quality(&["+30% to Quality of all Skill Gems"])?,
        base + 30.0
    );
    Ok(())
}

fn gloves_group(attrs: &str, gem: &str) -> String {
    format!(
        "<Skill enabled=\"true\" slot=\"Gloves\" {attrs}><Gem nameSpec=\"{gem}\" skillId=\"{gem}\" \
         level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>"
    )
}

fn crit_reduction(sockets: &str, groups: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let node = Node(
        2,
        "NoCrit",
        "notable",
        &[
            "Take no extra damage from Critical Strikes if you have equipped Gloves with no Socketed Gems",
        ],
    );
    let gear = [Gear {
        slot: "Gloves",
        text: format!(
            "Rarity: RARE\nTest Item\nTest Gloves\n{sockets}Item Level: 80\nImplicits: 0\n"
        ),
    }];
    let spec = Spec {
        nodes: &[2],
        gear: &gear,
        groups,
        ..Spec::default()
    };
    let out = run_with_extra_bases(&spec, &[START_NODE, node], &[("Test Gloves", "Gloves")])?;
    Ok(out.stat("CritExtraDamageReduction"))
}

#[test]
fn socketed_gems_skip_disabled_generated_and_unknown_gems_and_cap_by_sockets() -> TestResult {
    let enabled = gloves_group("", "TestStrike");
    let disabled = enabled.replace("enabled=\"true\" slot", "enabled=\"false\" slot");
    let generated = gloves_group("source=\"Item:1:Test Gloves\"", "TestStrike");
    let unknown = gloves_group("", "NoSuchGem");
    let sockets = "Sockets: R-G-B\n";
    assert_eq!(crit_reduction(sockets, "")?, 100.0);
    assert_eq!(crit_reduction(sockets, &enabled)?, 0.0);
    assert_eq!(crit_reduction(sockets, &disabled)?, 100.0);
    assert_eq!(crit_reduction(sockets, &generated)?, 100.0);
    assert_eq!(crit_reduction(sockets, &unknown)?, 100.0);
    // Without sockets, no gem fits the item.
    assert_eq!(crit_reduction("", &enabled)?, 100.0);
    Ok(())
}

#[test]
fn legacy_gem_id_resolves_variant_for_matching_socket_quality() -> TestResult {
    let mut bundle = data()?;
    bundle.gems.extend([
        serde_json::from_value(serde_json::json!({
            "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
            "id": "Metadata/Items/Gems/SkillGemVulnerability",
            "game_id": "Metadata/Items/Gems/SkillGemVulnerability",
            "name": "Vulnerability",
            "granted_effect_id": "Vulnerability",
            "secondary_granted_effect_id": null,
            "tags": ["strength", "curse", "hex"],
            "req_str": 100, "req_dex": 0, "req_int": 0,
            "natural_max_level": 20, "tag_string": "", "is_lineage": false, "is_support": false
        }))?,
        serde_json::from_value(serde_json::json!({
            "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
            "id": "Metadata/Items/Gems/SkillGemDespair",
            "game_id": "Metadata/Items/Gems/SkillGemDespair",
            "name": "Despair",
            "granted_effect_id": "Despair",
            "secondary_granted_effect_id": null,
            "tags": ["intelligence", "curse", "hex", "chaos"],
            "req_str": 0, "req_dex": 0, "req_int": 100,
            "natural_max_level": 20, "tag_string": "", "is_lineage": false, "is_support": false
        }))?,
    ]);
    for (id, color) in [("Vulnerability", "red"), ("Despair", "blue")] {
        let mut skill = crate::calc::skill_fixtures::empty_skill(
            id,
            false,
            &["Spell", "AppliesCurse", "Hex"],
            &[],
        );
        skill["cast_time"] = serde_json::json!(0.5);
        skill["color"] = serde_json::json!(color);
        bundle.skills.push(serde_json::from_value(skill)?);
    }
    let bundle: pob_data_gen::game_data::GameDataBundle =
        serde_json::from_value(serde_json::to_value(&bundle)?)?;
    let boots = [Gear {
        slot: "Boots",
        text: "Rarity: RARE\nTest Boots\nPlate Greaves\nSockets: B\nItem Level: 80\nImplicits: 0\n"
            .to_owned(),
    }];
    let despair = r#"<Skill enabled="true" mainActiveSkill="1" slot="Boots"><Gem gemId="Metadata/Items/Gems/SkillGemVulnerability" nameSpec="Despair" skillId="Despair" variantId="Despair" level="1" quality="20" enabled="true" count="1"/></Skill>"#;
    let vuln = r#"<Skill enabled="true" mainActiveSkill="1" slot="Boots"><Gem gemId="Metadata/Items/Gems/SkillGemVulnerability" nameSpec="Vulnerability" skillId="Vulnerability" variantId="Vulnerability" level="1" quality="20" enabled="true" count="1"/></Skill>"#;
    let despair_out = crate::calc::fixtures::eval_bundle(
        &Spec {
            gear: &boots,
            groups: despair,
            ..Spec::default()
        },
        &[START_NODE],
        &bundle,
    )?;
    let vuln_out = crate::calc::fixtures::eval_bundle(
        &Spec {
            gear: &boots,
            groups: vuln,
            ..Spec::default()
        },
        &[START_NODE],
        &bundle,
    )?;
    // Blue socket matches Despair (+10 quality) despite legacy SkillGemVulnerability gemId.
    assert_eq!(despair_out.stat("GemQuality"), 30.0);
    assert_eq!(vuln_out.stat("GemQuality"), 20.0);
    Ok(())
}
