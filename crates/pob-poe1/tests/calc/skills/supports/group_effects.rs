//! The effects of each active skill of a socket group, as the group tooltip shows them
//! (`activeSkill.effectList`): the active effect, then the supports in upstream order.

use pob_core::skills::gem_state::{ActiveSkillEffects, SkillEffect};
use pob_poe1::calc::{Poe1GameData, gem_states};

use crate::calc::fixtures::START_NODE;
use crate::{Gear, Spec, TestResult, build_xml, constants, data, item, tree};

fn gem(name: &str, level: u32) -> String {
    format!(
        "<Gem nameSpec=\"{name}\" skillId=\"{name}\" level=\"{level}\" quality=\"0\" \
         enabled=\"true\" count=\"1\"/>"
    )
}

/// The effects of each active skill of the first group, as `(name, gem, level, quality)`.
fn effects(item_lines: &[&str], group: &str) -> Result<Vec<Vec<Row>>, Box<dyn std::error::Error>> {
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
    };
    let states = gem_states(&doc, game, 0)?;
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
