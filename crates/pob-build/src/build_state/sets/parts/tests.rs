//! Parts of a build in the open build, on the small tree and data of the planner export tests.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput};
use serde_json::json;

use crate::export::planner_test_data;
use crate::{BuildError, BuildState, SetKind};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ALL: [SetKind; 4] = [
    SetKind::TreeSpec,
    SetKind::SkillSet,
    SetKind::ItemSet,
    SetKind::ConfigSet,
];

/// The open build: one set of each kind, and an item that has the ID of an item of [`SOURCE`].
const OPEN: &str = r#"<PathOfBuilding2><Build level="20" className="Sorceress" targetVersion="0_1"/>
<Tree activeSpec="1"><Spec title="Mine" treeVersion="0_5" classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1" title="Mine"/></Skills>
<Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Iron Hat</Item><ItemSet id="1" title="Mine"><Slot name="Helmet" itemId="1"/></ItemSet></Items>
<Config activeConfigSet="1"><ConfigSet id="1" title="Mine"/></Config></PathOfBuilding2>"#;

/// A build whose second sets are active. Its groups are of an item, of a jewel, and of the user.
const SOURCE: &str = r#"<PathOfBuilding2><Build level="90" className="Sorceress" mainSocketGroup="2" targetVersion="0_1">
<Spectre id="Ghost"/></Build>
<Tree activeSpec="2"><Spec treeVersion="0_5" classId="1" nodes="1"/>
<Spec title="Endgame" treeVersion="0_5" classId="1" nodes="1,2,3"><Sockets><Socket nodeId="3" itemId="7"/></Sockets></Spec></Tree>
<Skills activeSkillSet="2"><SkillSet id="1"/><SkillSet id="2" title="Endgame">
<Skill enabled="true" source="Item:1:Hale Iron Hat"><Gem nameSpec="Spell Totem" skillId="SpellTotemPlayer" enabled="true"/></Skill>
<Skill enabled="true"><Gem nameSpec="Spark" skillId="SparkPlayer" gemId="Metadata/Items/Gems/SkillGemSpark" level="20" enabled="true" skillMinionItemSet="2"/></Skill>
</SkillSet></Skills>
<Items activeItemSet="2"><Item id="1">Rarity: MAGIC
Hale Iron Hat</Item><Item id="7">Rarity: NORMAL
Ruby</Item><Item id="8">Rarity: NORMAL
Iron Hat</Item>
<ItemSet id="1"><Slot name="Helmet" itemId="8"/></ItemSet>
<ItemSet id="2" title="Default"><Slot name="Helmet" itemId="1"/><Slot name="Gloves" itemId="0"/></ItemSet></Items>
<Config activeConfigSet="1"><ConfigSet id="1"><Input name="enemyLevel" number="84"/></ConfigSet></Config></PathOfBuilding2>"#;

fn open_build() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(planner_test_data()?);
    state.import_build(OPEN)?;
    state.mark_saved("Main");
    Ok(state)
}

fn doc(state: &BuildState) -> Result<&BuildDocument, BuildError> {
    state.active_build().ok_or(BuildError::NoActiveBuild)
}

#[test]
fn each_part_is_a_new_active_set_in_one_undo_step() -> TestResult {
    let mut state = open_build()?;
    let before = doc(&state)?.clone();
    assert_eq!(state.import_build_parts(SOURCE, &ALL)?, [""; 0]);

    let after = doc(&state)?;
    // The name of the loadout has the version of its old tree, and links the sets to it.
    let linked = Some("[0_5] Mine".to_owned());
    let mut kept = before.clone();
    kept.skill_sets[0].title.clone_from(&linked);
    kept.item_sets[0].title.clone_from(&linked);
    kept.config_sets[0].title = linked;
    assert_eq!(after.specs[0], kept.specs[0]);
    assert_eq!(after.skill_sets[0], kept.skill_sets[0]);
    assert_eq!(after.item_sets[0], kept.item_sets[0]);
    assert_eq!(after.config_sets[0], kept.config_sets[0]);
    assert_eq!(after.items[0], before.items[0]);
    assert_eq!(after.meta.specters, ["Ghost"]);
    assert_eq!(after.meta.level, 20, "the level stays");
    assert_eq!(
        [
            after.active_spec,
            after.active_skill_set,
            after.active_item_set,
            after.active_config_set,
        ],
        [2; 4]
    );
    let titles = [
        &after.specs[1].title,
        &after.skill_sets[1].title,
        &after.item_sets[1].title,
        &after.config_sets[1].title,
    ];
    let titles = titles.map(|title| title.as_deref().unwrap_or_default());
    assert_eq!(titles, ["Endgame", "Endgame", "Imported", "Imported"]);

    let text = |id: u32| {
        let item = after.items.iter().find(|item| item.id == id);
        item.map(|item| item.text.as_str())
    };
    let [helmet, gloves] = after.item_sets[1].slots.as_slice() else {
        return Err("expected two slots".into());
    };
    assert_eq!(text(helmet.item_id), Some("Rarity: MAGIC\nHale Iron Hat"));
    assert_eq!(gloves.item_id, 0);
    assert_eq!(
        text(after.specs[1].sockets[&3]),
        Some("Rarity: NORMAL\nRuby")
    );
    assert_eq!(after.items.len(), 3, "the items of the other sets stay out");
    let gem = after.skill_sets[1]
        .groups
        .iter()
        .flat_map(|group| &group.gems)
        .find(|gem| gem.name_spec == "Spark")
        .ok_or("no Spark")?;
    assert_eq!(gem.skill_minion_item_set, Some(2));
    assert!(matches!(
        after.config_sets[1].inputs.as_slice(),
        [ConfigInput::Number { name, value }] if name == "enemyLevel" && (*value - 84.).abs() < f64::EPSILON
    ));
    assert_eq!(state.active_build_name(), Some("Main"));
    assert!(state.is_dirty());

    state.undo()?;
    assert_eq!(doc(&state)?, &before);
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn only_the_chosen_parts_change_the_build() -> TestResult {
    let mut state = open_build()?;
    let before = doc(&state)?.clone();
    state.import_build_parts(SOURCE, &[SetKind::SkillSet])?;
    let after = doc(&state)?;
    assert_eq!(after.specs, before.specs);
    assert_eq!(after.items, before.items);
    assert_eq!(after.item_sets, before.item_sets);
    assert_eq!(after.config_sets, before.config_sets);
    let [group] = after.skill_sets[1].groups.as_slice() else {
        return Err("the group of the item that did not come goes".into());
    };
    assert_eq!(group.gems[0].name_spec, "Spark");
    assert_eq!(group.gems[0].skill_minion_item_set, None);
    assert_eq!(
        after.meta.main_socket_group, 1,
        "Spark stays the main skill"
    );
    Ok(())
}

#[test]
fn a_build_of_the_other_game_and_broken_text_change_nothing() -> TestResult {
    let mut state = open_build()?;
    let before = doc(&state)?.clone();
    let poe1 = r#"<PathOfBuilding><Build level="1"/></PathOfBuilding>"#;
    for input in [poe1, "not a build"] {
        assert!(state.import_build_parts(input, &ALL).is_err(), "{input}");
        assert_eq!(doc(&state)?, &before);
    }
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn a_preview_tells_what_the_build_has() -> TestResult {
    let state = open_build()?;
    let preview = state.preview_build_input(SOURCE)?;
    assert_eq!(preview.game, Game::Poe2);
    assert_eq!(preview.class_name.as_deref(), Some("Sorceress"));
    assert_eq!((preview.level, preview.item_count), (Some(90), 1));
    assert_eq!(preview.name, None);
    assert_eq!(preview.parts, ALL);

    let empty = state.preview_build_input(
        r#"<PathOfBuilding2><Build level="1"/><Tree><Spec treeVersion="0_5" classId="1" nodes="1"/></Tree></PathOfBuilding2>"#,
    )?;
    assert_eq!(empty.parts, []);

    let planner = json!({"name": "Frost Mage", "passives": ["life1"],
        "skills": ["Metadata/Items/Gems/SkillGemSpark"]});
    let planner = state.preview_build_input(&planner.to_string())?;
    assert_eq!(planner.name.as_deref(), Some("Frost Mage"));
    assert_eq!(planner.level, None);
    assert_eq!(planner.parts, [SetKind::TreeSpec, SetKind::SkillSet]);
    Ok(())
}
