//! The classes and ascendancies of the tree of the active spec on the committed game data, and
//! their selection by ID (upstream `buildMode:UpdateClassDropdowns`).

use std::error::Error;
use std::path::Path;
use std::sync::OnceLock;

use pob_build::{
    BuildError, BuildState, ClassChange, ClassOption, ClassPick, GameData, active_spec,
    class_options, selected_class,
};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;

type TestResult = Result<(), Box<dyn Error>>;

fn game_data(game: Game) -> Result<&'static GameData, String> {
    static POE1: OnceLock<Result<GameData, String>> = OnceLock::new();
    static POE2: OnceLock<Result<GameData, String>> = OnceLock::new();
    let cell = match game {
        Game::Poe1 => &POE1,
        Game::Poe2 => &POE2,
    };
    cell.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        GameData::load_from_dir(game, &dir).map_err(|err| err.to_string())
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// A state with a build of `class_id` on tree `version` and no allocated node.
fn state(
    game: Game,
    version: &str,
    class_id: u32,
    ascend_class_id: u32,
) -> Result<BuildState, Box<dyn Error>> {
    let root = match game {
        Game::Poe1 => "PathOfBuilding",
        Game::Poe2 => "PathOfBuilding2",
    };
    let mut state = BuildState::new();
    state.load_game_data(game_data(game)?.clone());
    state.import_build(&format!(
        "<{root}><Build level=\"1\"/><Tree activeSpec=\"1\"><Spec treeVersion=\"{version}\" \
         classId=\"{class_id}\" ascendClassId=\"{ascend_class_id}\" nodes=\"\"/></Tree></{root}>"
    ))?;
    Ok(state)
}

fn options(state: &BuildState) -> Result<Vec<ClassOption>, Box<dyn Error>> {
    let doc = state.active_build().ok_or("no build")?;
    Ok(class_options(doc, game_data(doc.game)?))
}

fn ascendancies<'a>(options: &'a [ClassOption], class: &str) -> Vec<(u32, &'a str)> {
    options
        .iter()
        .find(|option| option.name == class)
        .map_or_else(Vec::new, |option| {
            option
                .ascendancies
                .iter()
                .map(|asc| (asc.id, asc.name.as_str()))
                .collect()
        })
}

fn change(class_id: u32, ascend_class_id: u32) -> ClassChange {
    ClassChange {
        class: ClassPick {
            class_id,
            ascend_class_id,
        },
        connect: false,
        node_id: None,
    }
}

#[test]
fn the_poe2_1_0_tree_lists_the_duelist_and_the_shadow() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe2)?.clone());
    state.new_build(Game::Poe2)?;
    let options = options(&state)?;
    let names: Vec<&str> = options.iter().map(|option| option.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Druid",
            "Duelist",
            "Huntress",
            "Mercenary",
            "Monk",
            "Ranger",
            "Shadow",
            "Sorceress",
            "Warrior",
            "Witch"
        ]
    );
    assert_eq!(
        ascendancies(&options, "Duelist"),
        [(1, "Master at Arms"), (2, "Knight")]
    );
    assert_eq!(
        ascendancies(&options, "Shadow"),
        [(1, "Assassin"), (2, "Infiltrator")]
    );

    for (class_id, ascend_class_id, class, ascendancy, internal_id) in [
        (4, 2, "Shadow", "Infiltrator", "Shadow2"),
        (3, 2, "Duelist", "Knight", "Duelist2"),
    ] {
        state.change_class(&change(class_id, ascend_class_id))?;
        let doc = state.active_build().ok_or("no build")?;
        assert_eq!(doc.meta.class_name.as_deref(), Some(class));
        assert_eq!(doc.meta.ascend_class_name.as_deref(), Some(ascendancy));
        assert_eq!(
            selected_class(doc, game_data(Game::Poe2)?),
            Some(ClassPick {
                class_id,
                ascend_class_id
            })
        );
        let saved = BuildDocument::parse(&state.export_build_xml()?)?;
        let spec = active_spec(&saved).ok_or("no spec")?;
        assert_eq!(spec.class_internal_id, Some(class_id));
        assert_eq!(spec.ascendancy_internal_id.as_deref(), Some(internal_id));
    }
    Ok(())
}

#[test]
fn the_poe1_3_24_tree_lists_the_raider() -> TestResult {
    let options = options(&state(Game::Poe1, "3_24", 2, 0)?)?;
    assert_eq!(
        ascendancies(&options, "Ranger"),
        [(1, "Raider"), (2, "Deadeye"), (3, "Pathfinder")]
    );
    assert_eq!(ascendancies(&options, "Scion"), [(1, "Ascendant")]);
    Ok(())
}

/// The two Scion ascendancies of the alternate tree have the same name, as upstream `tree.lua`.
/// Only the first one has nodes there.
#[test]
fn each_ascendancy_with_the_same_name_can_be_selected() -> TestResult {
    const ASCENDANT_START: u32 = 35754;
    let mut state = state(Game::Poe1, "3_28_alternate", 0, 0)?;
    assert_eq!(
        ascendancies(&options(&state)?, "Scion"),
        [(1, "Scavenger"), (2, "Scavenger")]
    );
    let game_data = game_data(Game::Poe1)?;
    for (ascend_class_id, has_start) in [(1, true), (2, false), (1, true)] {
        state.change_class(&change(0, ascend_class_id))?;
        let doc = state.active_build().ok_or("no build")?;
        assert_eq!(
            selected_class(doc, game_data),
            Some(ClassPick {
                class_id: 0,
                ascend_class_id
            })
        );
        assert_eq!(doc.meta.ascend_class_name.as_deref(), Some("Scavenger"));
        let spec = active_spec(doc).ok_or("no spec")?;
        assert_eq!(
            spec.nodes.contains(&ASCENDANT_START),
            has_start,
            "{ascend_class_id}"
        );
    }
    Ok(())
}

#[test]
fn a_conversion_to_a_tree_without_the_class_fails() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe2)?.clone());
    state.new_build(Game::Poe2)?;
    state.change_class(&change(3, 2))?;
    let before = state.active_build().cloned();
    let result = state.convert_tree_spec("0_5", false);
    assert!(
        matches!(&result, Err(BuildError::InvalidInput(message))
            if message.contains("Duelist") && message.contains("0.5")),
        "{result:?}"
    );
    assert_eq!(state.active_build().cloned(), before);
    Ok(())
}

#[test]
fn a_conversion_to_a_tree_without_the_ascendancy_clears_it() -> TestResult {
    let mut state = state(Game::Poe1, "3_28", 0, 2)?;
    state.convert_tree_spec("3_24", false)?;
    let doc = state.active_build().ok_or("no build")?;
    assert_eq!(doc.meta.class_name.as_deref(), Some("Scion"));
    assert_eq!(doc.meta.ascend_class_name, None);
    assert_eq!(active_spec(doc).ok_or("no spec")?.ascend_class_id, Some(0));
    Ok(())
}
