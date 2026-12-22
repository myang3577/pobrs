//! The effects of each active skill of a socket group, as the group tooltip shows them
//! (`activeSkill.effectList`): the active effect, then the supports in upstream order.

use pob_core::skills::gem_state::{ActiveSkillEffects, GroupGemStates, InactiveGem, SkillEffect};
use pob_poe1::calc::{Poe1GameData, gem_states};

use crate::calc::fixtures::START_NODE;
use crate::{Gear, Spec, TestResult, build_xml, constants, data, item, tree};

fn gem(name: &str, level: u32) -> String {
    format!(
        "<Gem nameSpec=\"{name}\" skillId=\"{name}\" level=\"{level}\" quality=\"0\" \
         enabled=\"true\" count=\"1\"/>"
    )
}

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// The gem states of the first group, with `item_lines` on the weapon of the group.
fn states(item_lines: &[&str], group: &str) -> Res<GroupGemStates> {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", item_lines),
    }];
    let spec = Spec {
        gear: &gear,
        groups: group,
        ..Spec::default()
    };
    let doc = build_xml(&spec)?;
    let constants = constants()?;
    let (data, tree) = (data()?, tree(&[START_NODE])?);
    let game = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        parser: crate::parser(),
    };
    Ok(gem_states(&doc, game, 0)?)
}

/// The effects of each active skill of the first group, as `(name, gem, level, quality)`.
fn effects(item_lines: &[&str], group: &str) -> Res<Vec<Vec<Row>>> {
    let states = states(item_lines, group)?;
    let row = |effect: &SkillEffect| {
        let SkillEffect {
            name,
            gem,
            level,
            quality,
            ..
        } = effect;
        (name.clone(), *gem, *level, *quality)
    };
    let skill = |skill: &ActiveSkillEffects| skill.effects.iter().map(row).collect();
    Ok(states.active_skills.iter().map(skill).collect())
}

type Row = (String, Option<usize>, u32, u32);

fn row(name: &str, gem: Option<usize>, level: u32) -> Row {
    (name.to_owned(), gem, level, 0)
}

/// `CalcSetup.lua:1737-1749` adds the supports of the item, then the imbued support, before the
/// gems of the group. They have no gem and quality 0.
#[test]
fn supports_of_the_item_and_the_imbued_support_come_before_the_gems() -> TestResult {
    let gems = [
        gem("Determination", 1),
        gem("TestStrike", 1),
        gem("Added Fire", 1),
    ];
    let group = format!(
        "<Skill enabled=\"true\" slot=\"Weapon 1\" imbuedSupport=\"Brutality\">{}</Skill>",
        gems.concat()
    );
    let item_support = "Socketed Gems are Supported by Level 2 TestAuraSupport";
    assert_eq!(
        effects(&[item_support], &group)?,
        [
            vec![
                row("Determination", Some(0), 1),
                row("TestAuraSupport", None, 2),
            ],
            vec![
                row("TestStrike", Some(1), 1),
                row("Brutality", None, 1),
                row("Added Fire", Some(2), 1),
            ],
        ]
    );
    Ok(())
}

fn weapon_group(gems: &[String]) -> String {
    format!(
        "<Skill enabled=\"true\" slot=\"Weapon 1\">{}</Skill>",
        gems.concat()
    )
}

/// Why the second gem of the group does nothing, and the effects of the active skill.
fn support_gem(item_support: &str, level: u32, name: &str) -> Res<(Option<InactiveGem>, Vec<Row>)> {
    let group = weapon_group(&[gem("Determination", 1), gem(name, level)]);
    let states = states(&[item_support], &group)?;
    let inactive = states.gems.get(1).ok_or("no gem")?.inactive;
    let skill = effects(&[item_support], &group)?.into_iter().next();
    Ok((inactive, skill.ok_or("no active skill")?))
}

/// `addBestSupport` (`CalcSetup.lua:440`) keeps the better of an item support and the same
/// socketed support. The socketed gem that it drops is superseded.
#[test]
fn a_socketed_support_is_superseded_by_a_better_item_support() -> TestResult {
    let item_support = "Socketed Gems are Supported by Level 2 TestAuraSupport";
    assert_eq!(
        support_gem(item_support, 1, "TestAuraSupport")?,
        (
            Some(InactiveGem::Superseded),
            vec![
                row("Determination", Some(0), 1),
                row("TestAuraSupport", None, 2),
            ]
        )
    );
    // The same level keeps the item support, which comes first.
    assert_eq!(
        support_gem(item_support, 2, "TestAuraSupport")?.0,
        Some(InactiveGem::Superseded)
    );
    let weaker = "Socketed Gems are Supported by Level 1 TestAuraSupport";
    assert_eq!(
        support_gem(weaker, 2, "TestAuraSupport")?,
        (
            None,
            vec![
                row("Determination", Some(0), 1),
                row("TestAuraSupport", Some(1), 2),
            ]
        )
    );
    Ok(())
}

/// The plus version of a support replaces it at any level.
#[test]
fn a_socketed_support_is_superseded_by_its_plus_version_on_the_item() -> TestResult {
    let item_support = "Socketed Gems are Supported by Level 1 AwakenedTestAuraSupport";
    let (inactive, _) = support_gem(item_support, 2, "TestAuraSupport")?;
    assert_eq!(inactive, Some(InactiveGem::Superseded));
    Ok(())
}
