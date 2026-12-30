//! Tests for the options of a passive and the passives that it unlocks.

use gpui::TestAppContext;
use pob_core::Game;
use pob_data_gen::tree::{NodeVariant, PassiveTreeData, TreeNode, VariantRequirement};
use pob_session::database::{DatabaseCategory, EntryCard, SectionBody};
use pob_session::views::tree::nodes::NodeChoice;

use super::{click, open_page};

const WARBAND: u32 = 20;
const FORGE: u32 = 21;

/// Adds a passive with two options to `tree`, and a passive that needs the first option.
pub(super) fn add_warband(tree: &mut PassiveTreeData) {
    let brute = tree.nodes.iter().find(|node| node.name == "Brute").cloned();
    let Some(brute) = brute else {
        return;
    };
    let option = |effect_id, name: &str| NodeVariant {
        effect_id,
        name: name.to_owned(),
        stats: vec![format!("Grants Skill: Level {effect_id} Spark")],
        icon: None,
        reminder_text: Vec::new(),
    };
    let passive = |id, name: &str| TreeNode {
        id,
        name: name.to_owned(),
        in_edges: Vec::new(),
        out_edges: Vec::new(),
        ..brute.clone()
    };
    let warband = TreeNode {
        stats: Vec::new(),
        variants: vec![option(1, "Redblade"), option(2, "Mutewind")],
        ..passive(WARBAND, "Warband")
    };
    let forge = TreeNode {
        variant_requirement: Some(VariantRequirement {
            node_id: WARBAND,
            effect_id: Some(1),
        }),
        ..passive(FORGE, "Warband Forge")
    };
    tree.nodes.extend([warband, forge]);
}

#[gpui::test]
fn a_passive_with_options_opens_a_passive_that_an_option_unlocks(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_passive_options", cx) else {
        return;
    };
    test.switch_game(Game::Poe2);
    click(test.cx, "rail-item-database");
    click(test.cx, "database-all-Passives");
    test.search("mutewind");
    let passive = |id: u32| Some((DatabaseCategory::Passives, id.to_string()));
    assert_eq!(test.selected(), passive(WARBAND));
    let options = test.page.read_with(test.cx, |page, _| {
        let EntryCard::Passive(card) = &page.entry()?.card else {
            return None;
        };
        match &card.node.choice {
            Some(NodeChoice::Variant { variants }) => Some(variants.len()),
            _ => None,
        }
    });
    assert_eq!(options, Some(2));

    // The list comes before the long cards of the skills.
    let list = test.cx.debug_bounds("database-listed-0-0");
    let skills = test.cx.debug_bounds("database-skills");
    let is_first = list.zip(skills).map(|(list, skills)| {
        let is_beside = skills.left() >= list.right();
        is_beside || skills.top() >= list.bottom()
    });
    assert_eq!(is_first, Some(true));

    click(test.cx, "database-listed-0-0");
    assert_eq!(test.selected(), passive(FORGE));
    let unlocked_by = test.page.read_with(test.cx, |page, _| {
        let section = page.entry()?.sections.first()?;
        match &section.body {
            SectionBody::Links(links) => Some(links.first()?.name.clone()),
            _ => None,
        }
    });
    assert_eq!(unlocked_by.as_deref(), Some("Warband: Redblade"));
}
