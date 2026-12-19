//! Unit tests for `PoE` 1 Enchant Item backend queries and edits.

use pob_core::Game;
use pob_core::build_xml::{GemSpec, SkillGroup, SkillSet, Unmodeled};

use super::{load_game_data, poe1_data};
use crate::build_state::items::craft::tests::{TestResult, craft_build, raw};
use crate::item_craft_state_with_data;

#[test]
fn poe1_helmet_enchantments_mark_build_skills_and_apply_or_remove() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nMind Crown\nHubris Circlet\nImplicits: 1\n+5 to Intelligence",
    )?;
    load_game_data(&mut state, Game::Poe1, poe1_data())?;
    state.active_build_mut()?.skill_sets.push(SkillSet {
        id: 1,
        title: None,
        groups: vec![SkillGroup {
            gems: vec![GemSpec {
                name_spec: "Fireball".to_owned(),
                gem_id: Some("Metadata/Items/Gems/SkillGemFireball".to_owned()),
                ..GemSpec::default()
            }],
            ..SkillGroup::default()
        }],
        unmodeled: Unmodeled::default(),
    });

    let catalog = state.item_enchantments(1)?;
    assert_eq!(catalog.skills.len(), 2);
    assert_eq!(catalog.skills[0].skill, "Arc");
    assert!(!catalog.skills[0].used_in_build);
    assert_eq!(catalog.skills[1].skill, "Fireball");
    assert!(catalog.skills[1].used_in_build);
    assert_eq!(catalog.skills[1].sources[0].source_id, "ENDGAME");
    assert_eq!(catalog.skills[1].sources[1].source_id, "MERCILESS");

    let previews =
        state.enchant_item_previews(1, 0, &["40% increased Fireball Damage".to_owned()])?;
    assert!(
        previews.texts[0]
            .as_deref()
            .is_some_and(|t| t.contains("{crafted}40% increased Fireball Damage"))
    );

    state.enchant_item(1, 0, Some("40% increased Fireball Damage"))?;
    assert!(
        raw(&state)?
            .text
            .contains("Implicits: 2\n{crafted}40% increased Fireball Damage\n+5 to Intelligence")
    );

    state.enchant_item(1, 0, Some("15% increased Arc Damage"))?;
    assert!(
        raw(&state)?
            .text
            .contains("{crafted}15% increased Arc Damage")
    );
    assert!(!raw(&state)?.text.contains("Fireball Damage"));

    state.enchant_item(1, 0, None)?;
    assert!(
        raw(&state)?
            .text
            .contains("Implicits: 1\n+5 to Intelligence")
    );
    assert!(!raw(&state)?.text.contains("{crafted}"));
    Ok(())
}

#[test]
fn poe1_two_line_and_second_slot_enchantments_match_upstream() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nWind Walkers\nSorcerer Boots\nImplicits: 0",
    )?;
    load_game_data(&mut state, Game::Poe1, poe1_data())?;
    let two_line = "+8% chance to Suppress Spell Damage if you've/taken Spell Damage Recently";
    state.enchant_item(1, 0, Some(two_line))?;
    let text = &raw(&state)?.text;
    assert!(text.contains("Implicits: 2"));
    assert!(text.contains("{crafted}+8% chance to Suppress Spell Damage if you've"));
    assert!(text.contains("{crafted}taken Spell Damage Recently"));
    state.enchant_item(1, 0, None)?;
    assert!(raw(&state)?.text.contains("Implicits: 0"));
    assert!(!raw(&state)?.text.contains("Suppress"));

    let mut two_slot = craft_build(
        Game::Poe1,
        "Rarity: UNIQUE\nCowl\nHubris Circlet\nImplicits: 0\nCan have a second Enchantment Modifier",
    )?;
    load_game_data(&mut two_slot, Game::Poe1, poe1_data())?;
    let craft = item_craft_state_with_data(
        Game::Poe1,
        raw(&two_slot)?,
        two_slot.game_data(Game::Poe1).map(|b| &b.data),
    );
    assert_eq!(craft.enchant_slots, 2);
    two_slot.enchant_item(1, 0, Some("40% increased Fireball Damage"))?;
    two_slot.enchant_item(1, 1, Some("15% increased Arc Damage"))?;
    assert!(raw(&two_slot)?.text.contains("Implicits: 2"));
    two_slot.enchant_item(1, 1, None)?;
    assert!(raw(&two_slot)?.text.contains("Fireball Damage"));
    assert!(!raw(&two_slot)?.text.contains("Arc Damage"));
    Ok(())
}
