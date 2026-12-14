//! Tests for the choices of skills and minions, and for groups that items and passives grant.

use pob_core::Game;
use serde_json::json;

use super::super::*;
use crate::edit_tests::{doc, state_with};
use crate::tests::{bundle, bundle_with_tree, tree_fixture};
use crate::{CalcsSkillTarget, MinionChoices, MinionSource, SkillChoices, calcs_view};

type Failure = Box<dyn std::error::Error>;
type TestResult = Result<(), Failure>;

fn skill(id: &str, name: &str, extra: &serde_json::Value) -> serde_json::Value {
    let stat_set = |label: &str| {
        json!({"label": label, "base_effectiveness": null, "incremental_effectiveness": null,
            "stat_keys": [], "constant_stats": [], "stat_map": {}, "levels": [], "base_flags": []})
    };
    let mut skill = json!({
        "id": id, "name": name, "is_support": false, "cast_time": 1.0, "skill_types": ["Minion"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [], "quality_stats": [], "alt_quality_stats": [],
        "stat_sets": [stat_set("First"), stat_set("Second")],
    });
    for (key, value) in extra.as_object().into_iter().flatten() {
        skill[key] = value.clone();
    }
    skill
}

fn minion(name: &str, category: Option<&str>) -> serde_json::Value {
    let monster = category.map(|category| {
        json!({"category": category, "spawn_locations": ["The Den"],
            "recommended_spectre": true, "recommended_beast": false, "itemised_corpse": false})
    });
    json!({"name": name, "life": 1, "damage": 1, "attack_time": 1, "fire_resist": 0,
        "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0,
        "base_damage_ignores_attack_speed": false, "hostile": false, "spectre_reservation": 50,
        "companion": {"fire_resist": 30, "cold_resist": 0, "lightning_resist": 0,
            "chaos_resist": 0, "reservation": 40},
        "skill_list": ["Bite", "Roar"], "monster": monster})
}

const BUILD: &str = r#"<PathOfBuilding2><Build level="80" className="Sorceress" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="0_5" nodes="1"/></Tree>
<Items activeItemSet="1"><Item id="7">Rarity: RARE
Cold Crown
Iron Crown
Grants Skill: Level 1 Wolves</Item><ItemSet id="1"><Slot name="Helmet" itemId="7"/></ItemSet><ItemSet id="4" title="Guard"/></Items>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true"><Gem nameSpec="Spectre" skillId="SpectrePlayer" level="1"/></Skill>
<Skill enabled="true"><Gem nameSpec="Wolves" skillId="WolvesPlayer" level="1"/></Skill>
<Skill enabled="true" slot="Helmet" source="Item:7:Cold Crown"><Gem nameSpec="Wolves" skillId="WolvesPlayer" level="1"/></Skill>
<Skill enabled="true" slot="Ring 1" source="Item:9:Lost Band"><Gem nameSpec="Wolves" skillId="WolvesPlayer" level="1"/></Skill>
</SkillSet><SkillSet id="2">
<Skill enabled="true"><Gem nameSpec="Wolves" skillId="WolvesPlayer" level="1"/></Skill>
</SkillSet></Skills></PathOfBuilding2>"#;

fn loaded_state() -> Result<AppState, Box<dyn std::error::Error>> {
    let mut game = bundle(Game::Poe2)?;
    game.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test",
        "skills": [
            skill("SpectrePlayer", "Spectre: {0}", &json!({})),
            skill("WolvesPlayer", "Wolves", &json!({"minion_list": ["Wolf", "Bear"], "origin": "item",
                "levels": [{"level": 1, "level_requirement": 0, "stat_interpolation": [],
                    "cost": {}, "reservation": {}}]})),
            skill("Bite", "Bite", &json!({})),
            skill("Roar", "Roar", &json!({})),
        ],
        "gems": [{"id": "SkillGemWolves", "name": "Wolves", "granted_effect_id": "WolvesPlayer",
            "additional_granted_effect_ids": [], "tags": [], "req_str": 0, "req_dex": 0,
            "req_int": 0, "natural_max_level": 1, "is_support": false}],
        "minions": {"Wolf": minion("Wolf", None), "Bear": minion("Bear", None),
            "Ghost": minion("Ghost", Some("Undead")), "Boar": minion("Boar", Some("Beast"))},
    })))?;
    let mut state = state_with(BUILD)?;
    state.load_bundle(game);
    Ok(state)
}

fn choices(state: &AppState) -> Result<SkillChoices, String> {
    let output = state
        .evaluate_active_build()
        .map_err(|err| err.to_string())?;
    output
        .and_then(|out| out.skill_choices)
        .ok_or_else(|| "no choices".to_owned())
}

#[test]
fn minion_choices_follow_the_skill_and_its_gem() -> TestResult {
    let mut state = loaded_state()?;
    state.set_main_socket_group(2)?;
    let all = choices(&state)?;
    assert_eq!(all.stat_sets, ["First", "Second"]);
    let minion = all.minion.ok_or("no minion")?;
    let names: Vec<_> = minion.options.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["Wolf", "Bear"]);
    assert_eq!(minion.selected.as_deref(), Some("Wolf"));
    assert_eq!(minion.skills, ["Bite", "Roar"]);
    assert_eq!((minion.skill, minion.stat_set), (1, 1));

    state.update_main_skill_choices(&SkillChoicesUpdate {
        stat_set: Some(2),
        minion: Some("Bear".to_owned()),
        minion_skill: Some(2),
        minion_stat_set: Some(2),
        ..SkillChoicesUpdate::default()
    })?;
    let all = choices(&state)?;
    assert_eq!(all.stat_set, 2);
    let minion = all.minion.ok_or("no minion")?;
    assert_eq!(minion.selected.as_deref(), Some("Bear"));
    assert_eq!((minion.skill, minion.stat_set), (2, 2));
    Ok(())
}

#[test]
fn a_choice_changes_the_last_group_after_a_switch_to_a_shorter_skill_set() -> TestResult {
    let mut state = loaded_state()?;
    state.set_main_socket_group(2)?;
    state.set_active_skill_set(2)?;
    // Upstream keeps the number of the main group in the list (`CalcSetup.lua:1083-1086`).
    assert_eq!(doc(&state)?.meta.main_socket_group, 1);

    state.update_main_skill_choices(&SkillChoicesUpdate {
        stat_set: Some(2),
        minion: Some("Bear".to_owned()),
        ..SkillChoicesUpdate::default()
    })?;
    let all = choices(&state)?;
    let minion = all.minion.ok_or("no minion")?;
    assert_eq!(
        (all.stat_set, minion.selected.as_deref()),
        (2, Some("Bear"))
    );
    Ok(())
}

#[test]
fn choices_that_do_not_exist_are_errors() -> TestResult {
    let mut state = loaded_state()?;
    let invalid = [
        SkillChoicesUpdate {
            skill_part: Some(2),
            ..SkillChoicesUpdate::default()
        },
        SkillChoicesUpdate {
            stat_set: Some(3),
            ..SkillChoicesUpdate::default()
        },
        SkillChoicesUpdate {
            minion: Some("Nobody".to_owned()),
            ..SkillChoicesUpdate::default()
        },
        SkillChoicesUpdate {
            minion_item_set: Some(9),
            ..SkillChoicesUpdate::default()
        },
        SkillChoicesUpdate {
            stages: PatchField::Set(1000),
            ..SkillChoicesUpdate::default()
        },
    ];
    for update in invalid {
        assert!(
            state.update_main_skill_choices(&update).is_err(),
            "{update:?}"
        );
    }
    assert!(!state.is_dirty());
    Ok(())
}

/// The choices that the Calcs tab shows for a group of the active build.
fn calcs_choices(state: &AppState, group_index: usize) -> Result<SkillChoices, Failure> {
    let game = state.bundle(Game::Poe2).ok_or("no bundle")?;
    let target = CalcsSkillTarget {
        group_index: Some(group_index),
        ..CalcsSkillTarget::default()
    };
    let view = calcs_view(doc(state)?, game, &target, None)?;
    Ok(view.output.skill_choices.ok_or("no choices")?)
}

#[test]
fn the_calcs_tab_saves_its_choices_apart_from_the_main_choices() -> TestResult {
    let mut state = loaded_state()?;
    state.set_main_socket_group(2)?;
    let before = doc(&state)?.clone();
    let main = choices(&state)?;
    assert_eq!(calcs_choices(&state, 1)?, main);

    let update: SkillChoicesUpdate = serde_json::from_value(json!({
        "stat_set": 2, "stages": 5, "mines": 3, "minion": "Bear", "minion_skill": 2,
        "minion_stat_set": 2, "minion_item_set": 4, "skill_part": 1,
    }))?;
    state.update_calcs_skill_choices(1, Some(1), &update)?;
    assert_eq!(choices(&state)?, main);
    let calcs = calcs_choices(&state, 1)?;
    assert_eq!(calcs.stat_set, 2);
    let minion = calcs.minion.as_ref().ok_or("no minion")?;
    assert_eq!(minion.selected.as_deref(), Some("Bear"));
    assert_eq!((minion.skill, minion.stat_set), (2, 2));

    let saved = state.export_build_xml()?;
    for part in [
        r#"mainActiveSkillCalcs="1""#,
        r#"skillPartCalcs="1""#,
        r#"skillStageCountCalcs="5""#,
        r#"skillMineCountCalcs="3""#,
        r#"skillMinionCalcs="Bear""#,
        r#"skillMinionSkillCalcs="2""#,
        r#"skillMinionItemSetCalcs="4""#,
        r#"<StatSetCalcsIndex grantedEffect="WolvesPlayer" index="2"/>"#,
        r#"<MinionSkillIndexLookupCalcs grantedEffect="WolvesPlayer">"#,
    ] {
        assert!(saved.contains(part), "{part} is not in {saved}");
    }
    let mut reopened = loaded_state()?;
    reopened.import_build(&saved)?;
    assert_eq!(doc(&reopened)?.skill_sets, doc(&state)?.skill_sets);
    assert_eq!(choices(&reopened)?, main);
    assert_eq!(calcs_choices(&reopened, 1)?, calcs);

    state.undo()?;
    assert_eq!(doc(&state)?, &before);
    Ok(())
}

#[test]
fn libraries_list_monsters_and_feed_the_spectre_choices() -> TestResult {
    let mut state = loaded_state()?;
    let ids = |library| -> Vec<String> {
        let catalog = state.list_monsters(Game::Poe2, library);
        catalog
            .monsters
            .into_iter()
            .map(|monster| monster.id)
            .collect()
    };
    assert_eq!(ids(MonsterLibrary::Spectres), ["Boar", "Ghost"]);
    assert_eq!(ids(MonsterLibrary::Beasts), ["Boar"]);
    let beast_catalog = state.list_monsters(Game::Poe2, MonsterLibrary::Beasts);
    assert_eq!(beast_catalog.level_tables.len(), 50);
    assert_eq!(beast_catalog.es_ratio, 100.0);
    let boar = &beast_catalog.monsters[0];
    assert_eq!((boar.fire_resist, boar.reservation), (30.0, Some(40.0)));
    assert_eq!(boar.skill_names, ["Bite", "Roar"]);
    assert_eq!(boar.spectre_reservation, Some(50.0));
    assert_eq!(boar.companion_reservation, Some(40.0));
    assert!(!boar.recommended);

    let minion = choices(&state)?.minion.ok_or("no minion")?;
    assert!(minion.options.is_empty() && minion.selected.is_none());
    let ghosts = ["Ghost", "Boar", "Ghost"].map(str::to_owned).to_vec();
    state.set_monster_library(MonsterLibrary::Spectres, ghosts)?;
    assert_eq!(doc(&state)?.meta.spectres, ["Ghost", "Boar"]);
    let minion = choices(&state)?.minion.ok_or("no minion")?;
    assert_eq!(minion.selected.as_deref(), Some("Ghost"));
    for (library, id) in [
        (MonsterLibrary::Spectres, "Wolf"),
        (MonsterLibrary::Beasts, "Ghost"),
    ] {
        assert!(
            state
                .set_monster_library(library, vec![id.to_owned()])
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn a_group_of_an_item_cannot_be_deleted_or_changed() -> TestResult {
    let mut state = loaded_state()?;
    let build = doc(&state)?.clone();
    let groups = &build.skill_sets[0].groups;
    let sources: Vec<_> = groups
        .iter()
        .map(|group| group_source(None, group))
        .collect();
    // The plain Wolves group adopts the group of the helmet, and the group of the ring that the
    // build does not have goes (`CalcSetup.lua:1960-1970`, `:2133-2152`).
    let cold_crown = GroupSource {
        name: "Cold Crown, Iron Crown".to_owned(),
    };
    assert_eq!(sources, [None, Some(cold_crown)]);

    assert!(state.remove_skill_group(1).is_err());
    assert!(state.remove_gem(1, 0).is_err());
    assert!(state.toggle_gem(1, 0).is_err());
    let level = GemUpdate {
        level: Some(3),
        ..GemUpdate::default()
    };
    assert!(state.update_gem(1, 0, level).is_err());
    assert_eq!(doc(&state)?, &build);

    // The user can use the group, and in PoE 2 can add supports to it.
    state.set_skill_group_full_dps(1, true)?;
    state.add_gem(1, &GemPick::named("Wolves"), Some(1), Some(0))?;
    state.remove_gem(1, 1)?;
    Ok(())
}

#[test]
fn a_gem_corruption_sets_the_level_change() -> TestResult {
    let mut state = loaded_state()?;
    for (corruption, expected) in [
        (GemCorruption::LevelUp, (true, 1)),
        (GemCorruption::LevelDown, (true, -1)),
        (GemCorruption::Corrupted, (true, 0)),
        (GemCorruption::None, (false, 0)),
    ] {
        state.update_gem(
            0,
            0,
            GemUpdate {
                corruption: Some(corruption),
                ..GemUpdate::default()
            },
        )?;
        let gem = &doc(&state)?.skill_sets[0].groups[0].gems[0];
        assert_eq!((gem.corrupted, gem.corrupt_level), expected);
        assert_eq!(GemCorruption::of(gem), corruption);
    }
    Ok(())
}

fn poe1_choices(gem: &str) -> Result<SkillChoices, Failure> {
    let parts = json!([{"name": "Hit", "flags": {}}, {"name": "Beam", "flags": {"stages": true}}]);
    let mut beam = skill("Beam", "Beam", &json!({"parts": parts}));
    let mut mine = skill("Mine", "Mine", &json!({"skill_types": ["RemoteMined"]}));
    let mut spectre = skill("Spectre", "Raise Spectre", &json!({}));
    for (skill, flag) in [
        (&mut beam, "spell"),
        (&mut mine, "mine"),
        (&mut spectre, "spectre"),
    ] {
        skill["stat_sets"] = json!([skill["stat_sets"][0]]);
        skill["stat_sets"][0]["base_flags"] = json!([flag]);
    }
    let guard = json!({"minion_list": ["Wolf"], "minion_item_source": "item_set"});
    let mut game = bundle(Game::Poe1)?;
    game.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test",
        "skills": [beam, mine, spectre, skill("Guard", "Guard", &guard),
            skill("Wolves", "Wolves", &json!({"minion_list": ["Wolf", "Bear"]})),
            skill("Bite", "Bite", &json!({})), skill("Roar", "Roar", &json!({}))],
        "minions": {"Wolf": minion("Wolf", None), "Bear": minion("Bear", None)},
    })))?;
    let mut state = state_with(&format!(
        "<PathOfBuilding><Build level=\"80\" className=\"Marauder\" mainSocketGroup=\"1\">\
         <Spectre id=\"Bear\"/></Build><Tree activeSpec=\"1\"><Spec classId=\"1\"/></Tree>\
         <Items activeItemSet=\"1\"><ItemSet id=\"1\"/><ItemSet id=\"4\" title=\"Guard\"/></Items>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">{gem}</Skill>\
         </SkillSet></Skills></PathOfBuilding>"
    ))?;
    state.load_bundle(game);
    Ok(choices(&state)?)
}

#[test]
fn poe1_skills_have_parts_stages_and_mines() -> TestResult {
    let hit = poe1_choices(r#"<Gem nameSpec="Beam" skillId="Beam" level="1"/>"#)?;
    assert_eq!(hit.parts, ["Hit", "Beam"]);
    assert_eq!((hit.part, hit.stages, hit.mines), (1, None, None));
    let beam = r#"<Gem nameSpec="Beam" skillId="Beam" level="1" skillPart="2"/>"#;
    assert_eq!(poe1_choices(beam)?.stages, Some(1));
    let beam =
        r#"<Gem nameSpec="Beam" skillId="Beam" level="1" skillPart="2" skillStageCount="6"/>"#;
    assert_eq!(poe1_choices(beam)?.stages, Some(6));
    let mine = poe1_choices(r#"<Gem nameSpec="Mine" skillId="Mine" level="1"/>"#)?;
    assert_eq!((mine.mines, mine.stages), (Some(0), None));
    assert!(mine.parts.is_empty() && mine.minion.is_none());
    Ok(())
}

#[test]
fn poe1_minions_are_those_of_the_skill_the_spectres_or_an_item_set() -> TestResult {
    let minion = |gem: &str| poe1_choices(gem)?.minion.ok_or_else(|| "no minion".into());
    let wolves: Result<MinionChoices, Failure> = minion(
        r#"<Gem nameSpec="Wolves" skillId="Wolves" level="1" skillMinion="Bear" skillMinionSkill="9"/>"#,
    );
    let wolves = wolves?;
    assert_eq!(wolves.source, MinionSource::Skill);
    assert_eq!(wolves.selected.as_deref(), Some("Bear"));
    assert_eq!((wolves.skills.len(), wolves.skill), (2, 2));

    let spectres = minion(r#"<Gem nameSpec="Spectre" skillId="Spectre" level="1"/>"#)?;
    assert_eq!(spectres.source, MinionSource::Spectres);
    assert_eq!(spectres.selected.as_deref(), Some("Bear"));

    let gem = r#"<Gem nameSpec="Guard" skillId="Guard" level="1" skillMinionItemSet="4"/>"#;
    let guard = minion(gem)?;
    assert_eq!(guard.source, MinionSource::ItemSets);
    assert_eq!(guard.selected.as_deref(), Some("4"));
    let names: Vec<_> = guard.options.iter().map(|set| set.name.as_str()).collect();
    assert_eq!(names, ["Default Item Set", "Guard"]);
    Ok(())
}

/// The sources of the groups of the active skill set, and the main group number.
fn sources(state: &AppState) -> Result<(Vec<Option<&str>>, u32), Failure> {
    let doc = doc(state)?;
    let sources = doc.skill_sets[0].groups.iter();
    let sources = sources.map(|group| group.source.as_deref()).collect();
    Ok((sources, doc.meta.main_socket_group))
}

#[test]
fn the_groups_of_items_come_with_the_game_data_and_are_no_edit() -> TestResult {
    let state = loaded_state()?;
    let crown = Some("Item:7:Cold Crown, Iron Crown");
    assert_eq!(sources(&state)?, (vec![None, crown], 1));
    assert!(!state.is_dirty());
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn the_group_of_an_item_goes_with_the_item_and_comes_back_with_undo() -> TestResult {
    let mut state = loaded_state()?;
    state.set_main_socket_group(2)?;
    let with_crown = (vec![None, Some("Item:7:Cold Crown, Iron Crown")], 2);
    assert_eq!(sources(&state)?, with_crown);

    // The number of the main group stays in the list (`CalcSetup.lua:1083`, `:2133-2152`).
    state.unequip_slot("Helmet")?;
    let without_crown = (vec![None], 1);
    assert_eq!(sources(&state)?, without_crown);
    state.undo()?;
    assert_eq!(sources(&state)?, with_crown);
    state.redo()?;
    assert_eq!(sources(&state)?, without_crown);
    Ok(())
}

#[test]
fn a_gem_of_the_tree_takes_the_level_that_the_auto_mode_sets() -> TestResult {
    // The level of a granted gem follows the character level (`getGrantedSkillLevel` with
    // `build.characterLevel`), and an edit moves that level in the auto mode.
    let level = |level, requirement| {
        json!({"level": level, "level_requirement": requirement,
        "stat_interpolation": [], "cost": {}, "reservation": {}})
    };
    let mut game = bundle_with_tree(
        Game::Poe2,
        tree_fixture(Game::Poe2, "0_5", "Sorceress", "Grants Skill: Barrier"),
    )?;
    game.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test",
        "skills": [skill("BarrierPlayer", "Barrier",
            &json!({"origin": "passive", "levels": [level(1, 0), level(2, 2)]}))],
        "gems": [{"id": "SkillGemBarrier", "name": "Barrier", "granted_effect_id": "BarrierPlayer",
            "additional_granted_effect_ids": [], "tags": [], "req_str": 0, "req_dex": 0,
            "req_int": 0, "natural_max_level": 2, "is_support": false}],
    })))?;
    let mut state = state_with(
        r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="1"
characterLevelAutoMode="true"/><Tree activeSpec="1"><Spec classId="1" treeVersion="0_5" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"/></Skills></PathOfBuilding2>"#,
    )?;
    state.load_bundle(game);
    assert_eq!(doc(&state)?.meta.level, 1);

    state.toggle_passive_node(2, 0)?;
    let doc = doc(&state)?;
    assert_eq!(doc.meta.level, 3);
    let gems: Vec<_> = doc.skill_sets[0]
        .groups
        .iter()
        .map(|group| &group.gems)
        .collect();
    assert_eq!(gems.len(), 1);
    assert_eq!(gems[0][0].level, Some(2));
    Ok(())
}

#[test]
fn poe1_monster_catalog_includes_stats_block_movement_and_level_tables() -> TestResult {
    let mut game = bundle(Game::Poe1)?;
    game.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test",
        "skills": [
            skill("RaiseSpectre", "Raise Spectre", &json!({
                "stat_sets": [{
                    "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
                    "stat_keys": ["base_number_of_spectres_allowed", "raised_spectre_level"],
                    "constant_stats": [], "stat_map": {}, "base_flags": [],
                    "levels": [{"level": 1, "stat_interpolation": [1, 1], "values": [1.0, 28.0]}],
                }]
            })),
            skill("FlameBreath", "Flame Breath", &json!({})),
        ],
        "minions": {
            "ShieldBear": {
                "name": "Shield Bear", "life": 2.5, "energy_shield": 0.4,
                "armour": 0.75, "evasion": 0.25, "damage": 1.2, "attack_time": 1.5,
                "base_movement_speed": 33.0,
                "fire_resist": 40, "cold_resist": 20, "lightning_resist": 10, "chaos_resist": 0,
                "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false,
                "skill_list": ["FlameBreath"],
                "mod_list": [
                    {"name": "BlockChance", "mod_type": "BASE", "value": 25, "flags": 0, "keyword_flags": 0, "tags": []},
                    {"name": "SpellBlockChance", "mod_type": "BASE", "value": 15, "flags": 0, "keyword_flags": 0, "tags": []},
                ],
                "monster": {"category": "Beast", "spawn_locations": ["The Forest"],
                    "recommended_spectre": true, "recommended_beast": false, "itemised_corpse": true},
            }
        },
    })))?;
    let mut state = AppState::new();
    state.load_bundle(game);
    let catalog = state.list_monsters(Game::Poe1, MonsterLibrary::Spectres);
    assert_eq!(catalog.level_tables.len(), 40);
    assert_eq!(catalog.es_ratio, 40.0);
    let bear = &catalog.monsters[0];
    assert_eq!(bear.skill_names, ["Flame Breath"]);
    assert_eq!(bear.base_movement_speed, Some(33.0));
    assert_eq!((bear.block_chance, bear.spell_block_chance), (25.0, 15.0));
    assert_eq!(
        (bear.life, bear.energy_shield, bear.armour, bear.evasion),
        (2.5, Some(0.4), Some(0.75), Some(0.25))
    );
    assert!(bear.itemised_corpse);
    Ok(())
}
