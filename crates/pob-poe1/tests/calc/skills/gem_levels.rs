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
    Ok(crate::calc::fixtures::run_with_mods(data()?, &[], &spec, &nodes)?.stat(stat))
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
