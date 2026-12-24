//! Stat changes of an item in each place that it fits.

use pob_core::Game;
use serde_json::{Value, json};

use super::{ComparedItem, ItemChange, ItemComparison};
use crate::build_state::gems::edits_tests::{active_gem, spell_skill};
use crate::tests::edit::{doc, state_with};
use crate::tests::game_data;
use crate::{BuildError, BuildState, CancelToken, CustomModifierInput, RankingPlace};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn base(name: &str, item_type: &str) -> Value {
    json!({ "name": name, "item_type": item_type, "req_level": 1, "req_str": 0, "req_dex": 0,
        "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "tags": [], "implicit_mod_types": [] })
}

/// A build with the items of `items`, as pairs of slot and item text.
fn build(game: Game, items: &[(&str, &str)]) -> Result<BuildState, Box<dyn std::error::Error>> {
    let (root, class) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress"),
    };
    let numbered = || (1..).zip(items);
    let texts: Vec<_> = numbered()
        .map(|(id, (_, text))| format!("<Item id=\"{id}\">Rarity: {text}</Item>"))
        .collect();
    let slots: Vec<_> = numbered()
        .map(|(id, (slot, _))| format!("<Slot name=\"{slot}\" itemId=\"{id}\" active=\"true\"/>"))
        .collect();
    let (texts, slots) = (texts.concat(), slots.concat());
    let mut state = state_with(&format!(
        "<{root}><Build level=\"50\" className=\"{class}\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\">{texts}<ItemSet id=\"1\">{slots}</ItemSet></Items></{root}>"
    ))?;
    let mut data = game_data(game)?;
    let bases = json!([
        base("Gold Ring", "Ring"),
        base("Short Bow", "Bow"),
        base("Withered Wand", "Wand"),
        base("Shortbow", "Bow"),
        base("Hardwood Targe", "Shield"),
        base("Garment", "Body Armour"),
        base("Sleek Jacket", "Body Armour"),
        base("Emerald", "Jewel"),
        base("Corsair Sword", "One Handed Sword"),
        base("Serrated Quiver", "Quiver"),
        base("Buckler", "Shield"),
        base("Stygian Vise", "Belt"),
        base("Ghastly Eye Jewel", "Jewel"),
        base("Wild Charm", "Charm"),
    ]);
    // Reading the data builds the index of the base names.
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": game, "upstream_commit": "test", "bases": bases,
        "skills": [spell_skill("Spark", 10.0, &["Projectile"], &json!([]))],
        "gems": [active_gem("Spark", "Spark")]
    })))?;
    state.load_game_data(data);
    Ok(state)
}

/// The change, the slot, the replaced item, and the change of life of a comparison.
type Change = (ItemChange, String, Option<String>, f64);

/// The change, the slot, the replaced item, and the change of life of each comparison.
fn compare(
    state: &BuildState,
    item: &ComparedItem,
    slot: Option<&str>,
) -> Result<Vec<Change>, BuildError> {
    let comparisons = state.item_comparison_snapshot(item, slot)?.compute()?;
    Ok(changes(comparisons))
}

/// The change, the slot, the replaced item, and the change of life of each of `comparisons`.
fn changes(comparisons: Vec<ItemComparison>) -> Vec<Change> {
    comparisons
        .into_iter()
        .map(|entry| {
            let life = entry.deltas.iter().find(|delta| delta.stat == "Life");
            (
                entry.change,
                entry.slot,
                entry.replaced,
                life.map_or(0.0, |delta| delta.delta),
            )
        })
        .collect()
}

fn slots_of(state: &BuildState, text: &str) -> Result<Vec<String>, BuildError> {
    let comparisons = compare(state, &ComparedItem::Text(format!("Rarity: {text}")), None)?;
    Ok(comparisons.into_iter().map(|(_, slot, ..)| slot).collect())
}

#[test]
fn a_worn_ring_shows_its_removal_and_the_other_ring_slots() -> TestResult {
    let state = build(
        Game::Poe1,
        &[
            ("Ring 1", "RARE\nFirst\nGold Ring\n+30 to maximum Life"),
            ("Ring 2", "UNIQUE\nSecond\nGold Ring\n+10 to maximum Life"),
        ],
    )?;
    let before = doc(&state)?.clone();
    assert_eq!(
        compare(&state, &ComparedItem::Id(1), None)?,
        [
            (ItemChange::Remove, "Ring 1".to_owned(), None, -30.0),
            (
                ItemChange::Equip,
                "Ring 2".to_owned(),
                Some("Second".to_owned()),
                20.0
            ),
        ]
    );
    let only = compare(&state, &ComparedItem::Id(1), Some("Ring 2"))?;
    assert_eq!(only.len(), 1);
    assert_eq!(doc(&state)?, &before);
    assert!(!state.can_undo());
    assert!(matches!(
        state.item_comparison_snapshot(&ComparedItem::Id(9), None),
        Err(BuildError::InvalidInput(_) | BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn a_mod_compares_the_item_with_and_without_it_in_the_same_slot() -> TestResult {
    let worn = "RARE\nWorn\nGold Ring\n+30 to maximum Life";
    let state = build(Game::Poe1, &[("Ring 1", worn)])?;
    let draft = "Rarity: RARE\nDraft\nGold Ring";
    let modified = format!("{draft}\n+5 to maximum Life");
    let snapshot = state.mod_comparison_snapshot(draft, &modified, Some("Ring 1"))?;
    let ring = |replaced: &str, life| {
        let replaced = Some(replaced.to_owned());
        (ItemChange::Equip, "Ring 1".to_owned(), replaced, life)
    };
    assert_eq!(changes(snapshot.compute()?), [ring("Draft", 5.0)]);
    // Against the build as it is, the worn ring also leaves the slot.
    let equipped = compare(&state, &ComparedItem::Text(modified), Some("Ring 1"))?;
    assert_eq!(equipped, [ring("Worn", -25.0)]);
    Ok(())
}

#[test]
fn an_empty_slot_comes_first() -> TestResult {
    let state = build(
        Game::Poe1,
        &[("Ring 1", "RARE\nFirst\nGold Ring\n+30 to maximum Life")],
    )?;
    let slots = slots_of(&state, "RARE\nNew\nGold Ring\n+5 to maximum Life")?;
    assert_eq!(slots, ["Ring 2", "Ring 1"]);
    Ok(())
}

#[test]
fn the_third_ring_and_tree_slots_need_the_build() -> TestResult {
    let mut state = build(Game::Poe1, &[])?;
    let ring = "RARE\nNew\nGold Ring\n+5 to maximum Life";
    assert_eq!(slots_of(&state, ring)?, ["Ring 1", "Ring 2"]);
    state.set_custom_modifier_blocks(vec![CustomModifierInput {
        title: String::new(),
        text: "+1 Ring Slot".to_owned(),
        enabled: true,
    }])?;
    assert_eq!(slots_of(&state, ring)?, ["Ring 1", "Ring 2", "Ring 3"]);
    Ok(())
}

#[test]
fn the_off_hand_follows_the_weapon_in_the_main_hand() -> TestResult {
    let state = build(Game::Poe1, &[("Weapon 1", "RARE\nBow\nShort Bow")])?;
    assert_eq!(
        slots_of(&state, "RARE\nNew\nSerrated Quiver")?,
        ["Weapon 2"]
    );
    assert_eq!(
        slots_of(&state, "RARE\nNew\nBuckler")?,
        Vec::<String>::new()
    );
    assert_eq!(slots_of(&state, "RARE\nNew\nCorsair Sword")?, ["Weapon 1"]);
    Ok(())
}

#[test]
fn a_jewel_fits_the_sockets_of_equipment() -> TestResult {
    let state = build(
        Game::Poe1,
        &[(
            "Belt",
            "RARE\nGlyph Cord\nStygian Vise\nHas 1 Abyssal Socket",
        )],
    )?;
    assert_eq!(
        slots_of(&state, "RARE\nEye\nGhastly Eye Jewel\n+20 to maximum Life")?,
        ["Belt Abyssal Socket 1"]
    );
    Ok(())
}

#[test]
fn a_limited_unique_replaces_only_itself() -> TestResult {
    let ring = "UNIQUE\nOnly One\nGold Ring\nLimited to: 1\n+30 to maximum Life";
    let state = build(
        Game::Poe1,
        &[("Ring 1", ring), ("Ring 2", "RARE\nOther\nGold Ring")],
    )?;
    assert_eq!(slots_of(&state, ring)?, ["Ring 1"]);
    Ok(())
}

#[test]
fn a_charm_shows_the_change_of_turning_it_on_or_off() -> TestResult {
    let charm = "UNIQUE\nTest Charm\nWild Charm";
    let state = build(Game::Poe2, &[("Charm 1", charm)])?;
    assert_eq!(
        compare(&state, &ComparedItem::Id(1), None)?,
        [(ItemChange::Deactivate, "Charm 1".to_owned(), None, 0.0)]
    );
    let other = ComparedItem::Text(format!("Rarity: {charm}"));
    assert_eq!(
        compare(&state, &other, None)?,
        [(ItemChange::Activate, String::new(), None, 0.0)]
    );
    Ok(())
}

#[test]
fn compares_and_ranks_weapons_in_the_set_selected_by_the_main_skill() -> TestResult {
    let mut state = build(
        Game::Poe2,
        &[
            (
                "Weapon 1",
                "RARE\nFirst\nWithered Wand\n+10 to maximum Life",
            ),
            (
                "Weapon 1 Swap",
                "RARE\nSecond\nWithered Wand\n+30 to maximum Life",
            ),
        ],
    )?;
    let skills = pob_core::build_xml::BuildDocument::parse(
        r#"<PathOfBuilding2><Build/><Skills><Skill enabled="true" set1="false" set2="true">
        <Gem nameSpec="Spark" skillId="Spark" level="1" enabled="true"/>
        </Skill></Skills></PathOfBuilding2>"#,
    )?;
    let build = state.active_build_mut()?;
    build.skill_sets = skills.skill_sets;
    build.meta.main_socket_group = 1;
    assert_eq!(build.item_sets[0].weapon_set, 1);

    let preview = state.item_affix_previews(1, &[])?;
    assert_eq!(preview.slot.as_deref(), Some("Weapon 1 Swap"));

    let worn = compare(&state, &ComparedItem::Id(2), None)?;
    assert_eq!(
        worn,
        [(ItemChange::Remove, "Weapon 1 Swap".to_owned(), None, -30.0)]
    );
    let upgrade = "Rarity: RARE\nUpgrade\nWithered Wand\n+50 to maximum Life".to_owned();
    let ranking = state
        .item_ranking_snapshot(
            &["Life"],
            vec![upgrade.clone()],
            RankingPlace::Fitting(None),
        )?
        .compute(&CancelToken::new())?;
    assert_eq!(ranking.changes, [[Some(20.0)]]);
    let inactive = state
        .item_ranking_snapshot(
            &["Life"],
            vec![upgrade],
            RankingPlace::Fitting(Some("Weapon 1".to_owned())),
        )?
        .compute(&CancelToken::new())?;
    assert_eq!(inactive.changes, [[None]]);
    Ok(())
}

#[test]
fn poe2_off_hand_uses_the_same_pairing_for_the_selector_equip_and_comparisons() -> TestResult {
    let mut state = build(
        Game::Poe2,
        &[
            ("Weapon 1", "NORMAL\nShortbow"),
            ("Weapon 1 Swap", "NORMAL\nWithered Wand"),
        ],
    )?;
    let targe = "RARE\nShield\nHardwood Targe";
    let raw = format!("Rarity: {targe}");
    let id = state.add_item(&raw)?;
    let build = doc(&state)?;
    let game_data = state.game_data(Game::Poe2);
    let item = build
        .items
        .iter()
        .find(|item| item.id == id)
        .ok_or("no shield")?;
    let slots = ["Weapon 2".to_owned(), "Weapon 2 Swap".to_owned()];
    assert_eq!(
        crate::compatible_build_item_slots(build, game_data, item, &slots),
        ["Weapon 2 Swap"]
    );
    assert_eq!(slots_of(&state, targe)?, Vec::<String>::new());
    assert_eq!(
        state
            .item_ranking_snapshot(
                &["BlockChance"],
                vec![raw.clone()],
                RankingPlace::Fitting(None)
            )?
            .compute(&CancelToken::new())?
            .changes,
        [[None]]
    );
    assert!(matches!(
        state.equip_pool_item(id, "Weapon 2"),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.equip_custom_item("Weapon 2", &raw),
        Err(BuildError::InvalidInput(_))
    ));
    state.equip_pool_item(id, "Weapon 2 Swap")?;
    Ok(())
}

#[test]
fn arcane_archery_allows_a_wand_in_the_bows_off_hand() -> TestResult {
    let mut state = build(Game::Poe2, &[("Weapon 1", "NORMAL\nShortbow")])?;
    let wand = "NORMAL\nWithered Wand";
    assert_eq!(slots_of(&state, wand)?, ["Weapon 1"]);
    state.set_custom_modifier_blocks(vec![CustomModifierInput {
        title: String::new(),
        text: "You can equip a Wand while wielding a Bow".to_owned(),
        enabled: true,
    }])?;
    let slots = slots_of(&state, wand)?;
    assert!(slots.iter().any(|slot| slot == "Weapon 2"));
    state.equip_custom_item("Weapon 2", &format!("Rarity: {wand}"))?;
    Ok(())
}

#[test]
fn poe2_gear_socket_follows_the_parent_and_keeps_the_saved_jewel() -> TestResult {
    let socket = "Body Armour Jewel Socket 1";
    let emerald = "RARE\nDusk Stone\nEmerald\n+20 to maximum Life";
    let mut state = build(
        Game::Poe2,
        &[
            (
                "Body Armour",
                "UNIQUE\nTabula Rasa\nGarment\nSockets: J J J J J J",
            ),
            (socket, emerald),
        ],
    )?;
    let available = |state: &BuildState| -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let output = state.evaluate_active_build()?.ok_or("missing output")?;
        Ok(crate::equipment_slots(
            doc(state)?,
            state.game_data(Game::Poe2),
            &output,
        ))
    };
    assert!(available(&state)?.iter().any(|slot| slot == socket));
    let loss = compare(&state, &ComparedItem::Id(2), Some(socket))?;
    assert!(
        loss.iter()
            .any(|(change, _, _, life)| *change == ItemChange::Remove && *life < 0.0)
    );

    state.equip_custom_item("Body Armour", "Rarity: NORMAL\nSleek Jacket")?;
    assert!(!available(&state)?.iter().any(|slot| slot == socket));
    assert_eq!(slots_of(&state, emerald)?, Vec::<String>::new());
    assert_eq!(
        state
            .item_ranking_snapshot(
                &["Life"],
                vec![format!("Rarity: {emerald}")],
                RankingPlace::Fitting(Some(socket.to_owned()))
            )?
            .compute(&CancelToken::new())?
            .changes,
        [[None]]
    );
    assert!(matches!(
        state.equip_pool_item(2, socket),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(
        doc(&state)?.item_sets[0]
            .slots
            .iter()
            .any(|slot| slot.name == socket && slot.item_id == 2)
    );

    state.equip_pool_item(1, "Body Armour")?;
    assert!(available(&state)?.iter().any(|slot| slot == socket));
    assert_eq!(compare(&state, &ComparedItem::Id(2), Some(socket))?, loss);
    Ok(())
}
