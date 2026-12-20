use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use pob_core::tree_url::{TreeUrlError, decode_tree_url, encode_tree_url};
use serde_json::json;

use super::super::class_switch::tests::{MARAUDER_JUGG_XML, migration_data};
use super::super::cluster_tests::{CLUSTER_XML, cluster_data, mounted_entrance};
use super::super::tests::{
    TestResult, asc_node, test_class, test_data, test_data_with_masteries, test_node,
};
use crate::evaluate::active_spec;
use crate::{BuildError, BuildState};

fn title() -> String {
    "Imported".to_owned()
}

fn sorted_spec_nodes(state: &BuildState) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let spec = active_spec(state.active_build().ok_or("missing build")?).ok_or("spec")?;
    let mut nodes = spec.nodes.clone();
    nodes.sort_unstable();
    Ok(nodes)
}

/// Imports a Marauder (class 1) tree URL with `nodes` and `mastery_effects` and returns the spec.
fn import_marauder_url(
    state: &mut BuildState,
    nodes: Vec<u32>,
    mastery_effects: Vec<(u32, u32)>,
) -> Result<TreeSpec, Box<dyn std::error::Error>> {
    let spec = TreeSpec {
        class_id: Some(1),
        nodes,
        mastery_effects,
        ..TreeSpec::default()
    };
    state.import_tree_url(&encode_tree_url(&spec)?, title())?;
    Ok(active_spec(state.active_build().ok_or("missing build")?)
        .ok_or("spec")?
        .clone())
}

#[test]
fn tree_url_round_trip_keeps_bloodline_start_and_nodes() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(migration_data()?);
    state.import_build(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\" \
         ascendClassName=\"Juggernaut\"/><Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" \
         ascendClassId=\"1\" secondaryAscendClassId=\"5\" nodes=\"1,2,3,10,11,40,41\" \
         masteryEffects=\"{3,500}\"/></Tree></PathOfBuilding>",
    )?;
    let original = sorted_spec_nodes(&state)?;

    let url = state.export_active_tree_url()?;
    let decoded = decode_tree_url(Game::Poe1, &url)?;
    // Like upstream `EncodeURL`, the URL has no start nodes (1, 10, and bloodline start 40).
    assert_eq!(decoded.nodes, vec![2, 3, 11, 41]);
    assert_eq!(decoded.secondary_ascend_class_id, 5);

    // Import into a Witch build: like `SelectSecondaryAscendClass`, the bloodline start returns.
    state.set_build_header(Some(50), "Witch", None, None)?;
    state.import_tree_url(&url, title())?;
    assert_eq!(sorted_spec_nodes(&state)?, original);
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!(doc.meta.class_name.as_deref(), Some("Marauder"));
    let spec = active_spec(doc).ok_or("spec")?;
    assert_eq!(spec.secondary_ascend_class_id, 5);
    assert_eq!(spec.mastery_effects, vec![(3, 500)]);
    assert_eq!(state.export_active_tree_url()?, url);
    Ok(())
}

#[test]
fn tree_url_import_drops_unknown_nodes_and_invalid_mastery_effects() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(migration_data()?);
    state.import_build(MARAUDER_JUGG_XML)?;
    let spec = import_marauder_url(&mut state, vec![2, 3, 999, 65_540], vec![(3, 777)])?;
    // Node 999 is not in the tree, and no cluster jewel generates node 65540.
    assert_eq!(spec.nodes, vec![1, 2, 3]);
    assert_eq!(spec.mastery_effects, Vec::<(u32, u32)>::new());
    Ok(())
}

#[test]
fn tree_url_import_drops_cluster_nodes_because_the_new_spec_has_no_jewels() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(cluster_data()?);
    state.import_build(CLUSTER_XML)?;
    let (_, entrance) = mounted_entrance(&state)?;
    state.toggle_passive_node(entrance, 0)?;
    let spec = import_marauder_url(&mut state, vec![2, 2491, entrance], Vec::new())?;
    assert_eq!(spec.nodes, vec![1, 2, 2491]);
    assert!(spec.sockets.is_empty());
    Ok(())
}

/// A Marauder build with the trees `test` and `3_28`.
fn state_with_old_tree() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    let mut game_data = migration_data()?;
    let mut old_tree = game_data.tree.clone();
    old_tree.tree_version = "3_28".to_owned();
    game_data.trees.insert("3_28".to_owned(), old_tree);
    state.load_game_data(game_data);
    state.import_build(MARAUDER_JUGG_XML)?;
    Ok(state)
}

/// A tree URL of a Witch (class 3) with node 21.
fn witch_url() -> Result<String, TreeUrlError> {
    encode_tree_url(&TreeSpec {
        class_id: Some(3),
        nodes: vec![21],
        ..TreeSpec::default()
    })
}

#[test]
fn tree_url_import_adds_a_spec_of_the_tree_version_in_the_url() -> TestResult {
    let mut state = state_with_old_tree()?;
    let before = state.active_build().cloned().ok_or("missing build")?;
    let witch = witch_url()?;

    state.import_tree_url(&witch, " Plan ".to_owned())?;
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!((doc.specs.len(), doc.active_spec), (2, 2));
    assert_eq!(doc.specs[0], before.specs[0]);
    assert_eq!(doc.specs[1].title.as_deref(), Some("Plan"));
    assert_eq!(doc.specs[1].tree_version.as_deref(), Some("test"));
    assert_eq!(doc.meta.class_name.as_deref(), Some("Witch"));

    let versioned = witch.replace("passive-skill-tree/", "passive-skill-tree/3.28.0/");
    state.import_tree_url(&versioned, title())?;
    let spec = &state.active_build().ok_or("missing build")?.specs[2];
    assert_eq!(spec.tree_version.as_deref(), Some("3_28"));

    let unknown = witch.replace("passive-skill-tree/", "passive-skill-tree/3.15.0/");
    assert!(state.import_tree_url(&unknown, title()).is_err());
    assert!(matches!(
        state.import_tree_url(&witch, "  ".to_owned()),
        Err(BuildError::InvalidInput(_))
    ));
    state.undo()?;
    state.undo()?;
    assert_eq!(state.active_build(), Some(&before));
    Ok(())
}

/// The poeskilltree.com and poeplanner.com links of upstream `TreeTab:OpenImportPopup`.
#[test]
fn tree_links_of_poeskilltree_and_poeplanner_import_as_upstream() -> TestResult {
    let mut state = state_with_old_tree()?;
    let witch = witch_url()?;
    let payload = witch.rsplit('/').next().ok_or("payload")?;
    let imported = |state: &BuildState| -> Result<TreeSpec, Box<dyn std::error::Error>> {
        Ok(active_spec(state.active_build().ok_or("missing build")?)
            .ok_or("spec")?
            .clone())
    };

    state.import_tree_url(
        &format!("https://poeskilltree.com/?v=3.28.0#{payload}"),
        title(),
    )?;
    let spec = imported(&state)?;
    assert_eq!(spec.tree_version.as_deref(), Some("3_28"));
    assert!(spec.nodes.contains(&21));
    let ruthless = format!("https://poeskilltree.com/?v=3.28.0-ruthless#{payload}");
    assert!(matches!(
        state.import_tree_url(&ruthless, title()),
        Err(BuildError::UnknownTreeVersion { .. })
    ));

    // Poeplanner tree ID 47 is 3_28. The Witch (class 3) has node 21.
    let planner = "https://poeplanner.com/AAAAAAAALwADAAABABUAAAAAAAAA";
    state.import_tree_url(planner, title())?;
    let spec = imported(&state)?;
    assert_eq!(spec.tree_version.as_deref(), Some("3_28"));
    assert_eq!(spec.class_id, Some(3));
    assert!(spec.nodes.contains(&21));
    Ok(())
}

/// The target tree does not have node 3, so an import into it loses the node.
#[test]
fn tree_url_round_trip_keeps_an_older_tree() -> TestResult {
    for (game, root, old, target) in [
        (Game::Poe1, "PathOfBuilding", "3_29", "3_30"),
        (Game::Poe2, "PathOfBuilding2", "0_4", "0_5"),
    ] {
        let class = test_class(1, "Witch", 1, &[]);
        let start = test_node(1, "Start", "class_start", &[2], &[]);
        let small = test_node(2, "Small", "normal", &[], &[]);
        let old_nodes = [
            start.clone(),
            test_node(2, "Small", "normal", &[3], &[]),
            test_node(3, "Old", "normal", &[2], &[]),
        ];
        let game_data_for = |version, nodes: &[_]| {
            test_data(
                game,
                version,
                std::slice::from_ref(&class),
                &json!([]),
                nodes,
            )
        };
        let mut game_data = game_data_for(target, &[start, small])?;
        game_data
            .trees
            .extend(game_data_for(old, &old_nodes)?.trees);
        let mut state = BuildState::new();
        state.load_game_data(game_data);
        state.import_build(&format!(
            "<{root}><Build level=\"9\" className=\"Witch\"/><Tree activeSpec=\"1\">\
             <Spec treeVersion=\"{old}\" classId=\"1\" nodes=\"1,2,3\"/></Tree></{root}>"
        ))?;

        let url = state.export_active_tree_url()?;
        assert_eq!(
            url.contains("/passive-skill-tree/3.29.0/"),
            game == Game::Poe1
        );
        let unversioned = url.replace("3.29.0/", "");
        for url in [url, unversioned] {
            state.import_tree_url(&url, title())?;
            let spec = active_spec(state.active_build().ok_or("missing build")?).ok_or("spec")?;
            assert_eq!(spec.tree_version.as_deref(), Some(old), "{url}");
            assert_eq!(spec.nodes, [1, 2, 3], "{url}");
        }
    }
    Ok(())
}

/// An official ruthless link has no release, so it imports onto the ruthless variant of the
/// target tree (upstream `validateTreeVersion`), also from a build on the normal tree.
#[test]
fn tree_url_round_trip_keeps_a_ruthless_tree() -> TestResult {
    let class = test_class(1, "Witch", 1, &[]);
    let start = test_node(1, "Start", "class_start", &[2], &[]);
    let game_data_for = |version, nodes: &[_]| {
        test_data(
            Game::Poe1,
            version,
            std::slice::from_ref(&class),
            &json!([]),
            nodes,
        )
    };
    let small = test_node(2, "Small", "normal", &[], &[]);
    let mut game_data = game_data_for("3_30", &[start.clone(), small])?;
    let ruthless_nodes = [
        start,
        test_node(2, "Small", "normal", &[3], &[]),
        test_node(3, "Ruthless", "normal", &[2], &[]),
    ];
    game_data
        .trees
        .extend(game_data_for("3_30_ruthless", &ruthless_nodes)?.trees);
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    let build = |version: &str| {
        format!(
            "<PathOfBuilding><Build level=\"9\" className=\"Witch\"/><Tree activeSpec=\"1\">\
             <Spec treeVersion=\"{version}\" classId=\"1\" nodes=\"1,2,3\"/></Tree>\
             </PathOfBuilding>"
        )
    };
    state.import_build(&build("3_30_ruthless"))?;
    let url = state.export_active_tree_url()?;
    assert!(url.contains("/passive-skill-tree/ruthless/"), "{url}");

    state.import_build(&build("3_30"))?;
    state.import_tree_url(&url, title())?;
    let spec = active_spec(state.active_build().ok_or("missing build")?).ok_or("spec")?;
    assert_eq!(spec.tree_version.as_deref(), Some("3_30_ruthless"));
    assert_eq!(spec.nodes, [1, 2, 3]);
    assert_eq!(state.export_active_tree_url()?, url);
    Ok(())
}

#[test]
fn poe2_tree_url_import_clears_secondary_ascendancy() -> TestResult {
    let game_data = test_data_with_masteries(
        Game::Poe2,
        "test",
        &[test_class(1, "Sorceress", 1, &["Stormweaver"])],
        &json!([]),
        &[
            test_node(1, "Int Start", "class_start", &[2], &[]),
            test_node(2, "Int Hub", "normal", &[], &["+5 to Intelligence"]),
            asc_node(10, "Stormweaver", "ascendancy_start", "Stormweaver", &[]),
        ],
        &json!({}),
    )?;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(
        "<PathOfBuilding2><Build level=\"30\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let url_spec = TreeSpec {
        class_id: Some(1),
        ascend_class_id: Some(1),
        secondary_ascend_class_id: 5,
        nodes: vec![2],
        ..TreeSpec::default()
    };
    state.import_tree_url(&encode_tree_url(&url_spec)?, title())?;

    let spec = active_spec(state.active_build().ok_or("missing build")?).ok_or("spec")?;
    assert_eq!(spec.secondary_ascend_class_id, 0);
    assert_eq!(spec.nodes, vec![1, 10, 2]);
    let exported = decode_tree_url(Game::Poe2, &state.export_active_tree_url()?)?;
    assert_eq!(exported.secondary_ascend_class_id, 0);
    Ok(())
}

#[test]
fn tree_url_import_updates_class_clears_weapon_sets_undoes_and_evaluates() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(migration_data()?);
    let initial = state.import_build(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"test\" classId=\"1\" nodes=\"1,2\">\
         <WeaponSet1 nodes=\"2\"/></Spec></Tree></PathOfBuilding>",
    )?;
    let initial_int = initial.output.and_then(|out| out.stat("Int"));
    let url = encode_tree_url(&TreeSpec {
        class_id: Some(3),
        ascend_class_id: Some(1),
        nodes: vec![21],
        ..TreeSpec::default()
    })?;

    state.import_tree_url(&url, title())?;
    let output = state.evaluate_active_build()?.ok_or("no output")?;
    assert!(state.is_dirty());
    let doc = state.active_build().ok_or("missing build")?;
    assert_eq!(doc.meta.class_name.as_deref(), Some("Witch"));
    assert_eq!(doc.meta.ascend_class_name.as_deref(), Some("Necromancer"));
    let spec = active_spec(doc).ok_or("spec")?;
    assert_eq!(spec.nodes, vec![20, 30, 21]);
    assert_eq!(spec.weapon_sets, BTreeMap::new());
    assert_eq!(initial_int, Some(15.0));
    assert_eq!(output.stat("Int"), Some(25.0));

    state.undo()?;
    assert!(!state.is_dirty());
    let undone = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(undone.nodes, vec![1, 2]);
    assert_eq!(undone.weapon_sets.get(&1), Some(&vec![2]));
    state.redo()?;
    assert_eq!(sorted_spec_nodes(&state)?, vec![20, 21, 30]);
    Ok(())
}

#[test]
fn tree_url_import_rejects_invalid_input_and_missing_game_data() -> TestResult {
    let mut no_data = BuildState::new();
    assert!(matches!(
        no_data.import_tree_url("AAAABgEAAAAA", title()),
        Err(BuildError::NoActiveBuild)
    ));
    no_data.import_build(MARAUDER_JUGG_XML)?;
    let before = no_data.active_build().cloned();
    assert!(matches!(
        no_data.import_tree_url("AAAABgMAAAAA", title()),
        Err(BuildError::GameDataNotLoaded(Game::Poe1))
    ));
    assert_eq!(no_data.active_build().cloned(), before);
    assert!(!no_data.can_undo());

    let mut state = BuildState::new();
    state.load_game_data(migration_data()?);
    state.import_build(MARAUDER_JUGG_XML)?;
    let before = state.active_build().cloned();
    assert!(matches!(
        state.import_tree_url("not!valid!url", title()),
        Err(BuildError::TreeUrl(TreeUrlError::InvalidBase64(_)))
    ));
    let invalid_specs = [(99, 0, 0), (3, 2, 0), (1, 0, 9)];
    for (class_id, ascend_class_id, secondary_ascend_class_id) in invalid_specs {
        let spec = TreeSpec {
            class_id: Some(class_id),
            ascend_class_id: Some(ascend_class_id),
            secondary_ascend_class_id,
            ..TreeSpec::default()
        };
        assert!(matches!(
            state.import_tree_url(&encode_tree_url(&spec)?, title()),
            Err(BuildError::InvalidInput(_))
        ));
    }
    assert_eq!(state.active_build().cloned(), before);
    assert!(!state.can_undo());
    Ok(())
}

/// A legacy spec with only a `<URL>` gets the class, the start node, and the nodes of the URL
/// on load (`PassiveSpec:DecodeURL`), and a save writes them.
#[test]
fn a_spec_with_only_a_url_gets_its_class_and_nodes() -> TestResult {
    let url = encode_tree_url(&TreeSpec {
        class_id: Some(1),
        nodes: vec![2, 2491],
        ..TreeSpec::default()
    })?;
    let mut state = BuildState::new();
    state.load_game_data(cluster_data()?);
    state.import_build(&format!(
        "<PathOfBuilding><Build level=\"1\"/><Tree><Spec treeVersion=\"3_30\" title=\"Old\"><URL>{url}</URL></Spec>\
         </Tree></PathOfBuilding>"
    ))?;
    assert_eq!(sorted_spec_nodes(&state)?, [1, 2, 2491]);
    let spec = active_spec(state.active_build().ok_or("missing build")?).ok_or("spec")?;
    assert_eq!(spec.class_id, Some(1));
    assert!(state.export_build_xml()?.contains("nodes=\"1,2,2491\""));
    Ok(())
}
