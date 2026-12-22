use pob_core::Game;
use serde_json::{Value, json};

use super::super::tests::{TestResult, asc_node, test_class, test_data, test_node};
use super::power_stat::PowerStat;
use super::{MAX_ANOINT_WORKERS, rank_anoints};
use crate::build_state::gems::edits_tests::{active_gem, spell_skill};
use crate::{BuildState, CancelToken, GameData, ItemCraftPatch, evaluate_build};

fn notable(id: u32, name: &str, stats: &[&str], recipe: &[&str]) -> Value {
    let mut node = test_node(id, name, "notable", &[], stats);
    node["group_id"] = json!(1);
    if !recipe.is_empty() {
        node["recipe"] = json!(recipe);
    }
    node
}

fn spell_data(
    game: Game,
) -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut skill = spell_skill("Firebolt", 100.0, &["Fire"], &json!([]));
    if game == Game::Poe2 {
        let skill_data = |key: &str| {
            json!({"groups": [], "mods": [{"name": "SkillData", "mod_type": "LIST",
                   "value": {"key": key}, "flags": 0, "keyword_flags": 0, "tags": []}]})
        };
        skill["stat_sets"][0]["stat_map"] = json!({
            "spell_minimum_base_fire_damage": skill_data("FireMin"),
            "spell_maximum_base_fire_damage": skill_data("FireMax"),
        });
    }
    Ok(serde_json::from_value(pob_fixtures::complete_game_data(
        json!({
            "game": game,
            "upstream_commit": "test",
            "bases": [],
            "gems": [active_gem("Firebolt", "Firebolt")],
            "skills": [skill]
        }),
    ))?)
}

fn anoint_data(game: Game, with_recipes: bool) -> Result<GameData, Box<dyn std::error::Error>> {
    let (class_name, asc_name, version) = match game {
        Game::Poe1 => ("Marauder", "Juggernaut", "3_30"),
        Game::Poe2 => ("Sorceress", "Stormweaver", "0_5"),
    };
    let r = |oils: &[&'static str]| -> Vec<&'static str> {
        if with_recipes {
            oils.to_vec()
        } else {
            Vec::new()
        }
    };
    let (oil_life, oil_dps, oil_small, oil_tie_b, oil_tie_a, oil_tree, oil_other) = match game {
        Game::Poe1 => (
            r(&["GoldenOil", "SilverOil", "AmberOil"]),
            r(&["CrimsonOil", "OpalescentOil", "AzureOil"]),
            r(&["ClearOil", "SepiaOil", "AmberOil"]),
            r(&["VerdantOil", "AmberOil", "AmberOil"]),
            r(&["VerdantOil", "ClearOil", "ClearOil"]),
            r(&["TealOil", "AmberOil", "AmberOil"]),
            r(&["IndigoOil", "AzureOil", "ClearOil"]),
        ),
        Game::Poe2 => (
            r(&["Isolation", "Suffering", "Fear"]),
            r(&["Paranoia", "Greed", "Envy"]),
            r(&["Ire", "Guilt", "Greed"]),
            r(&["Despair", "Guilt", "Ire"]),
            r(&["Disgust", "Ire", "Ire"]),
            r(&["Fear", "Greed", "Guilt"]),
            r(&["Envy", "Disgust", "Ire"]),
        ),
    };
    let mut asc = asc_node(100, "Ascendant Power", "notable", asc_name, &[]);
    asc["stats"] = json!(["+500 to maximum Life"]);
    let mut cluster_notable = test_node(
        101,
        "Cluster Notable",
        "notable",
        &[],
        &["+400 to maximum Life"],
    );
    cluster_notable["group_id"] = Value::Null;
    let nodes = vec![
        test_node(1, "Start", "class_start", &[2], &[]),
        test_node(2, "Small Travel", "normal", &[10], &["+5 to Strength"]),
        notable(10, "Allocated Life", &["+60 to maximum Life"], &oil_tree),
        notable(11, "Titan Blood", &["+120 to maximum Life"], &oil_life),
        notable(
            12,
            "Blazing Heart",
            &["50% increased Spell Damage"],
            &oil_dps,
        ),
        notable(13, "Modest Vigour", &["+30 to maximum Life"], &oil_small),
        notable(14, "Tie Beta", &["+25 to maximum Life"], &oil_tie_b),
        notable(15, "Tie Alpha", &["+25 to maximum Life"], &oil_tie_a),
        notable(
            16,
            "Other Gear Notable",
            &["+200 to maximum Life"],
            &oil_other,
        ),
        notable(17, "No Recipe Notable", &["+999 to maximum Life"], &[]),
        test_node(
            18,
            "Big Keystone",
            "keystone",
            &[],
            &["+300 to maximum Life"],
        ),
        test_node(19, "Life Mastery", "mastery", &[], &[]),
        asc,
        cluster_notable,
    ];
    let mut game_data = test_data(
        game,
        version,
        &[test_class(1, class_name, 1, &[asc_name])],
        &json!([{"id": 1, "x": 0.0, "y": 0.0, "orbits": [0], "nodes": [1]}]),
        &nodes,
    )?;
    game_data.data = spell_data(game)?;
    crate::tests::with_test_bases(game_data)
}

pub(super) fn build_xml(
    game: Game,
    amulet_anoint: Option<&str>,
    extra_items: &str,
    extra_slots: &str,
) -> String {
    let (root, class, tag, tree) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder", "crafted", "3_30"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress", "enchant", "0_5"),
    };
    let amulet = amulet_anoint.map_or_else(String::new, |anoint| {
        let implicit_block = if anoint.is_empty() {
            "Implicits: 0".to_owned()
        } else {
            format!("Implicits: 1\n{{{tag}}}Allocates {anoint}")
        };
        format!(
            "<Item id=\"1\">Rarity: RARE\nTest Charm\nAmber Amulet\n{implicit_block}\n+15 to maximum Life</Item>"
        )
    });
    let amulet_slot = if amulet_anoint.is_some() {
        "<Slot name=\"Amulet\" itemId=\"1\"/>"
    } else {
        ""
    };
    format!(
        "<{root}>\
         <Build level=\"50\" className=\"{class}\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"{tree}\" classId=\"1\" nodes=\"1,2,10\"/></Tree>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">\
         <Skill enabled=\"true\" includeInFullDPS=\"true\">\
         <Gem nameSpec=\"Firebolt\" skillId=\"Firebolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
         </Skill></SkillSet></Skills>\
         <Items activeItemSet=\"1\">{amulet}{extra_items}\
         <ItemSet id=\"1\">{amulet_slot}{extra_slots}</ItemSet></Items>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">\
         <Input name=\"enemyPhysicalDamage\" number=\"1000\"/>\
         </ConfigSet></Config>\
         </{root}>"
    )
}

pub(super) fn state_for(
    game: Game,
    with_recipes: bool,
    xml: &str,
) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(anoint_data(game, with_recipes)?);
    state.import_build(xml)?;
    Ok(state)
}

#[test]
fn ranks_life_ehp_and_dps_deterministically_for_both_games() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let xml = build_xml(game, Some(""), "", "");
        let state = state_for(game, true, &xml)?;
        let before_doc = state.active_build().cloned();
        let snapshot = state.anoint_ranking_snapshot(0)?;

        let life = rank_anoints(&snapshot, PowerStat::Life, None, &CancelToken::new())?;
        assert_eq!(life.stat, PowerStat::Life);
        assert!(life.used_recipe_filter);
        assert_eq!(life.current_anoint, None);
        assert!(life.baseline_value > 0.0);

        let names: Vec<&str> = life.entries.iter().map(|e| e.name.as_str()).collect();
        // Excluded: Allocated Life (tree), Ascendant Power (ascendancy), Cluster Notable & No
        // Recipe Notable (no recipe), Big Keystone (keystone), Life Mastery (mastery).
        assert_eq!(
            names,
            [
                "Other Gear Notable",
                "Titan Blood",
                "Modest Vigour",
                "Tie Alpha",
                "Tie Beta",
                "Blazing Heart",
            ]
        );
        assert!(life.entries[0].delta > life.entries[1].delta);
        assert!(life.entries[0].relative_delta.is_some_and(|r| r > 0.0));
        // Tie Alpha and Tie Beta have identical delta and tie-break alphabetically.
        assert!((life.entries[3].delta - life.entries[4].delta).abs() < 1e-9);

        // Single-worker and parallel runs produce identical results.
        let single = snapshot.compute_on(PowerStat::Life, None, 1, &CancelToken::new())?;
        let multi = snapshot.compute_on(
            PowerStat::Life,
            None,
            MAX_ANOINT_WORKERS,
            &CancelToken::new(),
        )?;
        assert_eq!(single, multi);

        // EHP ranks highest-life notable first with positive delta.
        let ehp = rank_anoints(&snapshot, PowerStat::Ehp, None, &CancelToken::new())?;
        assert_eq!(ehp.entries[0].name, "Other Gear Notable");
        assert!(ehp.entries[0].delta > 0.0);

        // CombinedDps ranks the spell-damage notable first with positive delta.
        let dps = rank_anoints(&snapshot, PowerStat::CombinedDps, None, &CancelToken::new())?;
        assert_eq!(dps.entries[0].name, "Blazing Heart");
        assert!(dps.entries[0].delta > 0.0);

        // Snapshot ranking never mutates state or undo history.
        assert_eq!(state.active_build().cloned(), before_doc);
        assert!(!state.can_undo());
        assert!(!state.is_dirty());
    }
    Ok(())
}

#[test]
fn replacing_existing_amulet_anoint_computes_net_delta_and_matches_craft() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let xml = build_xml(game, Some("Titan Blood"), "", "");
        let mut state = state_for(game, true, &xml)?;
        let snapshot = state.anoint_ranking_snapshot(0)?;
        let result = rank_anoints(&snapshot, PowerStat::Life, None, &CancelToken::new())?;

        assert_eq!(result.current_anoint.as_deref(), Some("Titan Blood"));
        let by_name = |name: &str| {
            result
                .entries
                .iter()
                .find(|entry| entry.name == name)
                .cloned()
        };
        let stronger = by_name("Other Gear Notable").ok_or("missing Other Gear Notable")?;
        let current = by_name("Titan Blood").ok_or("missing Titan Blood")?;
        let weaker = by_name("Modest Vigour").ok_or("missing Modest Vigour")?;

        assert!(stronger.delta > 0.0);
        assert_eq!(current.delta, 0.0);
        assert!(!current.delta.is_sign_negative());
        assert_eq!(current.relative_delta, Some(0.0));
        assert!(weaker.delta < 0.0);
        assert!(weaker.relative_delta.is_some_and(|r| r < 0.0));

        // Verify each entry's delta matches actually applying `update_item_craft`.
        for entry in [stronger, current, weaker] {
            state.update_item_craft(
                1,
                ItemCraftPatch {
                    anoint: Some(crate::AnointPatch {
                        slot: 0,
                        notable: Some(entry.name.clone()),
                    }),
                    ..ItemCraftPatch::default()
                },
            )?;
            let after = evaluate_build(
                state.active_build().ok_or("no build")?,
                state.game_data(game).ok_or("no game data")?,
            )?;
            let expected = after.stat("Life").ok_or("missing Life")? - result.baseline_value;
            assert!((entry.delta - expected).abs() < 1e-6);
            if state.can_undo() {
                state.undo()?;
            }
        }
    }
    Ok(())
}

#[test]
fn excludes_other_item_anoint_and_inactive_weapon_set_stays_eligible() -> TestResult {
    // PoE 1: another equipped item (Body Armor) allocates `Other Gear Notable`.
    let poe1_extra_item = "<Item id=\"2\">Rarity: UNIQUE\nSporeguard\nSaint's Hauberk\n\
                           Implicits: 1\n{crafted}Allocates Other Gear Notable</Item>";
    let poe1_extra_slot = "<Slot name=\"Body Armour\" itemId=\"2\"/>";
    let poe1_xml = build_xml(Game::Poe1, Some(""), poe1_extra_item, poe1_extra_slot);
    let poe1_state = state_for(Game::Poe1, true, &poe1_xml)?;
    let poe1_res = rank_anoints(
        &poe1_state.anoint_ranking_snapshot(0)?,
        PowerStat::Life,
        None,
        &CancelToken::new(),
    )?;
    assert!(
        poe1_res
            .entries
            .iter()
            .all(|entry| entry.name != "Other Gear Notable"),
        "notable already granted by another equipped item must be excluded"
    );

    // PoE 2: notable 10 is in active weapon set 1 (excluded), notable 13 is in inactive weapon
    // set 2 (remains eligible because it is inactive in weapon set 1).
    let poe2_xml = "<PathOfBuilding2>\
        <Build level=\"50\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"1,2,10,13\">\
        <WeaponSet1 nodes=\"10\"/><WeaponSet2 nodes=\"13\"/></Spec></Tree>\
        <Items activeItemSet=\"1\"><ItemSet id=\"1\" useSecondWeaponSet=\"false\"/></Items>\
        </PathOfBuilding2>";
    let poe2_state = state_for(Game::Poe2, true, poe2_xml)?;
    let poe2_res = rank_anoints(
        &poe2_state.anoint_ranking_snapshot(0)?,
        PowerStat::Life,
        None,
        &CancelToken::new(),
    )?;
    assert!(poe2_res.entries.iter().all(|e| e.node_id != 10));
    assert!(poe2_res.entries.iter().any(|e| e.node_id == 13));
    Ok(())
}

#[test]
fn builds_without_equipped_amulet_rank_notables_cleanly() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let xml = build_xml(game, None, "", "");
        let state = state_for(game, true, &xml)?;
        let snapshot = state.anoint_ranking_snapshot(0)?;
        let result = rank_anoints(&snapshot, PowerStat::Life, None, &CancelToken::new())?;

        assert_eq!(result.current_anoint, None);
        let top = result.entries.first().ok_or("expected ranked notables")?;
        assert_eq!(top.name, "Other Gear Notable");
        assert!(top.delta > 0.0);
    }
    Ok(())
}

#[test]
fn recipe_filter_and_legacy_fallback_modes() -> TestResult {
    let xml = build_xml(Game::Poe1, None, "", "");

    // With recipes: `No Recipe Notable` (id 17) is excluded.
    let with_recipes = state_for(Game::Poe1, true, &xml)?;
    let recipe_res = rank_anoints(
        &with_recipes.anoint_ranking_snapshot(0)?,
        PowerStat::Life,
        None,
        &CancelToken::new(),
    )?;
    assert!(recipe_res.used_recipe_filter);
    assert!(recipe_res.entries.iter().all(|e| e.node_id != 17));
    assert_eq!(
        recipe_res
            .entries
            .iter()
            .find(|e| e.name == "Titan Blood")
            .map(|e| e.recipe.as_slice()),
        Some(
            &[
                "GoldenOil".to_owned(),
                "SilverOil".to_owned(),
                "AmberOil".to_owned(),
            ][..]
        )
    );

    // Without recipes: falls back to regular grouped notables (includes id 17, still excludes
    // ungrouped cluster notable id 101 and ascendancy notable id 100).
    let without_recipes = state_for(Game::Poe1, false, &xml)?;
    let fallback_res = rank_anoints(
        &without_recipes.anoint_ranking_snapshot(0)?,
        PowerStat::Life,
        None,
        &CancelToken::new(),
    )?;
    assert!(!fallback_res.used_recipe_filter);
    assert!(fallback_res.entries.iter().any(|e| e.node_id == 17));
    assert!(fallback_res.entries.iter().all(|e| e.node_id != 101));
    assert!(fallback_res.entries.iter().all(|e| e.node_id != 100));
    Ok(())
}

#[test]
fn query_filters_by_name_stats_and_recipe_for_both_games() -> TestResult {
    // PoE 1
    let poe1 = state_for(Game::Poe1, true, &build_xml(Game::Poe1, None, "", ""))?;
    let snap1 = poe1.anoint_ranking_snapshot(0)?;
    let all1 = rank_anoints(&snap1, PowerStat::Life, Some("   "), &CancelToken::new())?;
    assert_eq!(all1.entries.len(), snap1.candidate_count(None)?);

    let by_name = rank_anoints(&snap1, PowerStat::Life, Some("tItAn"), &CancelToken::new())?;
    assert_eq!(
        by_name
            .entries
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        ["Titan Blood"]
    );
    let by_stat = rank_anoints(
        &snap1,
        PowerStat::CombinedDps,
        Some("spell damage"),
        &CancelToken::new(),
    )?;
    assert_eq!(
        by_stat
            .entries
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        ["Blazing Heart"]
    );
    let by_oil = rank_anoints(&snap1, PowerStat::Life, Some("golden"), &CancelToken::new())?;
    assert_eq!(
        by_oil
            .entries
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        ["Titan Blood"]
    );

    // PoE 2: filter by Distilled Emotion name.
    let poe2 = state_for(Game::Poe2, true, &build_xml(Game::Poe2, None, "", ""))?;
    let snap2 = poe2.anoint_ranking_snapshot(0)?;
    let by_emotion = rank_anoints(
        &snap2,
        PowerStat::CombinedDps,
        Some("pArAnOiA"),
        &CancelToken::new(),
    )?;
    assert_eq!(
        by_emotion
            .entries
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        ["Blazing Heart"]
    );
    Ok(())
}

#[test]
fn batch_cache_serves_all_stats_and_invalidates_on_edit() -> TestResult {
    let xml = build_xml(Game::Poe1, Some(""), "", "");
    let mut state = state_for(Game::Poe1, true, &xml)?;

    assert!(
        state
            .cached_anoint_ranking(PowerStat::Life, 0, None)?
            .is_none()
    );
    let snapshot = state.anoint_ranking_snapshot(0)?;
    let batch = snapshot.compute_batch(PowerStat::Life, &CancelToken::new())?;
    state.store_anoint_ranking(&batch);

    // Switching stat hits the cache and query filtering works on cached entries.
    let cached_dps = state
        .cached_anoint_ranking(PowerStat::CombinedDps, 0, Some("spell damage"))?
        .ok_or("expected cached CombinedDps")?;
    assert_eq!(
        cached_dps
            .entries
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        ["Blazing Heart"]
    );

    // Editing the build invalidates the cache and ignores stale batches.
    state.toggle_passive_node(13, 0)?;
    assert!(
        state
            .cached_anoint_ranking(PowerStat::Life, 0, None)?
            .is_none()
    );
    state.store_anoint_ranking(&batch);
    assert!(
        state
            .cached_anoint_ranking(PowerStat::Life, 0, None)?
            .is_none()
    );
    Ok(())
}

#[test]
fn ranks_the_candidates_of_a_later_anoint_of_the_amulet() -> TestResult {
    let xml = build_xml(Game::Poe1, Some("Titan Blood"), "", "").replace(
        "{crafted}Allocates Titan Blood",
        "{crafted}Allocates Titan Blood\n{crafted}Allocates Modest Vigour\n\
         Can have a second Enchantment Modifier",
    );
    let state = state_for(Game::Poe1, true, &xml)?;
    let result = rank_anoints(
        &state.anoint_ranking_snapshot(1)?,
        PowerStat::Life,
        None,
        &CancelToken::new(),
    )?;

    assert_eq!(result.current_anoint.as_deref(), Some("Modest Vigour"));
    let names: Vec<&str> = result.entries.iter().map(|e| e.name.as_str()).collect();
    // The first anoint keeps Titan Blood, so it is not a candidate for the second.
    assert!(!names.contains(&"Titan Blood"));
    let current = result
        .entries
        .iter()
        .find(|entry| entry.name == "Modest Vigour")
        .ok_or("missing Modest Vigour")?;
    assert_eq!(current.delta, 0.0);
    let stronger = result
        .entries
        .iter()
        .find(|entry| entry.name == "Other Gear Notable")
        .ok_or("missing Other Gear Notable")?;
    assert!(stronger.delta > 0.0);
    Ok(())
}
