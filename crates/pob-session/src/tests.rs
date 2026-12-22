use std::sync::Arc;

use pob_build::GameData;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(crate) const POE1_XML: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2\"/></Tree>\
    <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\" \
    slot=\"Weapon 1\" label=\"Main\"><Gem nameSpec=\"Cleave\" level=\"20\" \
    quality=\"5\" enabled=\"true\" count=\"1\"/></Skill></SkillSet></Skills>\
    <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nDoom Bite\nSteel Ring\n\
    +10 to Strength</Item><ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/>\
    <Slot name=\"Ring 2\" itemId=\"0\"/></ItemSet></Items>\
    <Config><Input name=\"enemyIsBoss\" string=\"Pinnacle\"/>\
    <Input name=\"usePowerCharges\" boolean=\"true\"/></Config>\
    <Notes>Leveling notes</Notes></PathOfBuilding>";

pub(crate) fn test_data_internal(game: Game) -> Result<GameData, Box<dyn std::error::Error>> {
    let tree = pob_fixtures::desktop_tree(game)?;
    let data = pob_fixtures::desktop_game_data(game)?;
    let constants = pob_fixtures::constants(game)?;
    let mod_parser = pob_build::GameModParser::from_tree(&data, &tree, &constants);
    Ok(GameData {
        constants,
        data,
        display: pob_fixtures::display(game)?,
        keywords: Arc::new(pob_fixtures::keywords(game)?),
        mod_parser,
        game,
        trees: [(tree.tree_version.clone(), tree.clone())]
            .into_iter()
            .collect(),
        tree,
    })
}

const POE2_XML: &str = "<PathOfBuilding2><Build level=\"12\" className=\"Sorceress\" \
    ascendClassName=\"Stormweaver\" mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"1\" nodes=\"\"/></Tree></PathOfBuilding2>";

#[test]
fn session_switches_games() {
    let state = test_state();
    let initial = state.status();
    assert_eq!(
        initial.ok().map(|s| s.session_status.active_game),
        Some(Game::Poe1)
    );

    let switched = state.switch_game(Game::Poe2);
    assert_eq!(
        switched.ok().map(|s| s.session_status.active_game),
        Some(Game::Poe2)
    );
}

#[test]
fn import_build_switches_game_and_reports_metadata() {
    let state = test_state();
    let summary = state.import_build(POE2_XML);
    assert_eq!(
        summary.ok(),
        Some(BuildImportSummary {
            game: Game::Poe2,
            class_name: Some("Sorceress".to_owned()),
            ascend_class_name: Some("Stormweaver".to_owned()),
            level: 12,
            evaluated: false,
            warnings: Vec::new(),
        })
    );
    assert_eq!(
        state.status().ok().map(|s| s.session_status.active_game),
        Some(Game::Poe2)
    );
}

#[test]
fn import_build_rejects_invalid_input() {
    let state = test_state();
    let err = state.import_build("not a build");
    assert!(err.is_err_and(|message| message.to_string().contains("share code")));
    assert_eq!(
        state.status().ok().map(|s| s.session_status.active_game),
        Some(Game::Poe1)
    );
}

#[test]
fn new_state_starts_with_clean_level_one_poe1_build() -> TestResult {
    let view = test_state().build_view()?.ok_or("missing build view")?;
    assert_eq!(view.game, Game::Poe1);
    assert_eq!(view.class_name.as_deref(), Some("Marauder"));
    assert_eq!(view.level, 1);
    assert!(!view.session.is_dirty);
    Ok(())
}

#[test]
fn build_view_reports_sections_without_game_data() -> TestResult {
    let state = test_state();
    state.import_build(POE1_XML)?;
    let view = state.build_view()?.ok_or("missing build view")?;

    assert_eq!(view.game, Game::Poe1);
    assert_eq!(view.class_name.as_deref(), Some("Marauder"));
    assert_eq!(view.level, 30);
    assert!(!view.evaluated);
    assert!(view.stats.is_empty());
    assert_eq!(view.allocated_nodes, vec![1, 2]);
    assert_eq!(view.notes, "Leveling notes");
    assert_eq!(view.skills.len(), 1);
    assert_eq!(view.skills[0].slot.as_deref(), Some("Weapon 1"));
    assert_eq!(view.skills[0].gems[0].name_spec, "Cleave");
    assert_eq!(view.skills[0].gems[0].quality, Some(5));
    assert_eq!(view.items.len(), 1);
    assert_eq!(view.items[0].slot, "Ring 1");
    assert_eq!(view.items[0].title, "Doom Bite — Steel Ring");
    assert!(view.items[0].raw.contains("+10 to Strength"));
    let config: Vec<_> = view
        .config
        .iter()
        .map(|c| (c.name.as_str(), c.value.as_str()))
        .collect();
    assert_eq!(
        config,
        vec![("enemyIsBoss", "Pinnacle"), ("usePowerCharges", "true")]
    );
    Ok(())
}

#[test]
fn build_view_includes_calculated_stats_once_data_is_loaded() -> TestResult {
    let state = test_state();
    state.import_build(POE1_XML)?;
    state
        .lock()?
        .load_game_data(test_data_internal(Game::Poe1)?);
    let view = state.build_view()?.ok_or("missing build view")?;

    assert!(view.evaluated);
    assert!(view.stats.contains_key("Life"));
    Ok(())
}

/// A new window session of new sessions, with the user data in `user_folder`.
pub(crate) fn open_session(user_folder: &std::path::Path) -> BuildSession {
    Sessions::new(user_folder, AssetStore::default())
        .open(SessionKind::Window, Game::Poe1)
        .1
}

/// A state whose user folder is never created.
pub(crate) fn test_state() -> BuildSession {
    open_session(&std::env::temp_dir().join("pobrs-unused-user-folder"))
}

/// Selects class `class` of the tree of the active spec, as a pick in the class drop-downs does.
pub(crate) fn select_class(
    state: &BuildSession,
    class: pob_build::ClassPick,
) -> Result<BuildView, SessionError> {
    state.make_tree_choice(&edit::tree_choices::TreeChoice::Class(
        pob_build::ClassChange {
            class,
            connect: false,
            node_id: None,
        },
    ))
}

/// [`test_data_internal`] with bases of these names and item types, which give the items of a
/// test their item types.
pub(crate) fn test_data_with_bases(
    game: Game,
    bases: &[(&str, &str)],
) -> Result<GameData, Box<dyn std::error::Error>> {
    let mut data = test_data_internal(game)?;
    let mut bundle = serde_json::to_value(&data.data)?;
    bundle["bases"] = bases
        .iter()
        .map(|&(name, item_type)| pob_fixtures::item_base(name, item_type, &[]))
        .collect();
    data.data = serde_json::from_value(bundle)?;
    Ok(data)
}

/// [`loaded_state`] with the `PoE` 1 ring bases of the tests.
pub(crate) fn loaded_state_with_rings() -> Result<BuildSession, Box<dyn std::error::Error>> {
    let state = loaded_state()?;
    let rings = [("Steel Ring", "Ring"), ("Iron Ring", "Ring")];
    state
        .lock()?
        .load_game_data(test_data_with_bases(Game::Poe1, &rings)?);
    Ok(state)
}

pub(crate) fn loaded_state() -> Result<BuildSession, Box<dyn std::error::Error>> {
    let state = test_state();
    state.import_build(POE1_XML)?;
    state
        .lock()?
        .load_game_data(test_data_internal(Game::Poe1)?);
    Ok(state)
}

#[test]
fn toggle_skill_group_and_gem_return_the_updated_view() -> TestResult {
    let state = loaded_state()?;
    let group = state.toggle_skill_group(0)?;
    assert!(!group.skills[0].enabled);
    let gem = state.toggle_gem(0, 0)?;
    assert!(!gem.skills[0].gems[0].enabled);
    assert!(state.toggle_gem(0, 5).is_err());
    assert!(state.toggle_skill_group(5).is_err());
    Ok(())
}

#[test]
fn update_notes_returns_the_updated_view() -> TestResult {
    let state = loaded_state()?;
    assert_eq!(
        state.update_notes("New notes".to_owned())?.notes,
        "New notes"
    );
    assert_eq!(state.update_notes(String::new())?.notes, "");
    Ok(())
}

#[test]
fn switch_game_starts_a_blank_build_only_for_the_other_game() -> TestResult {
    let state = loaded_state()?;
    state.switch_game(Game::Poe1)?;
    let same = state.build_view()?.ok_or("missing build view")?;
    assert_eq!((same.game, same.level), (Game::Poe1, 30));

    let status = state.switch_game(Game::Poe2)?;
    assert_eq!(status.session_status.active_game, Game::Poe2);
    let other = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(other.game, Game::Poe2);
    assert_eq!(other.class_name.as_deref(), Some("Warrior"));
    assert_eq!(other.level, 1);
    assert!(!other.session.is_dirty);
    Ok(())
}

#[test]
fn export_build_returns_xml_and_a_share_code_that_imports_back() -> TestResult {
    let state = loaded_state()?;
    state.toggle_passive_node(3, 0)?;
    let exported = state.export_build()?;
    assert!(exported.xml.starts_with("<PathOfBuilding>"));
    assert!(exported.xml.contains("nodes=\"1,2,3\""));

    let other = test_state();
    other.import_build(&exported.share_code)?;
    let view = other.build_view()?.ok_or("missing build view")?;
    assert_eq!(view.allocated_nodes, vec![1, 2, 3]);
    assert_eq!(view.notes, "Leveling notes");
    assert_eq!(view.skills[0].gems[0].name_spec, "Cleave");
    Ok(())
}

#[test]
fn a_handle_of_a_replaced_build_changes_nothing() -> TestResult {
    let state = test_state();
    let handle = state.for_generation(state.revision()?.generation);
    assert_eq!(
        handle.update_notes("Old build".to_owned())?.notes,
        "Old build"
    );

    state.import_build(POE1_XML)?;
    let edit = handle.update_notes("Old build again".to_owned());
    assert!(matches!(edit, Err(SessionError::BuildReplaced)), "{edit:?}");
    let view = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(view.notes, "Leveling notes");
    Ok(())
}

#[expect(clippy::panic, reason = "The test edit panics on purpose.")]
fn fail() -> Result<(), BuildError> {
    panic!("edit failed")
}

#[test]
fn a_panic_under_the_session_lock_keeps_the_last_good_build() -> TestResult {
    let state = test_state();
    state.import_build(POE1_XML)?;
    state.update_notes("Saved notes".to_owned())?;
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Ok(mut build) = state.lock() {
            let _ = build.edit_batch(|build| {
                build.update_notes("Lost notes".to_owned())?;
                fail()
            });
        }
    }));
    assert!(panicked.is_err());
    assert!(state.state.is_poisoned());

    let view = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(view.notes, "Saved notes");
    assert!(view.session.is_dirty);
    assert!(!state.state.is_poisoned());
    assert_eq!(state.update_notes("Next".to_owned())?.notes, "Next");
    Ok(())
}
