//! Tests for the poe.ninja filters that match a build.

use pob_core::Game;
use pob_core::build_xml::SkillCount;
use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

use super::{PoeNinjaSearch, SimilarBuildFilters};
use crate::BuildView;
use crate::tests::{POE1_XML, test_state};
use crate::views::jewel_views::{JewelItemView, TreeJewelSocketView};
use crate::views::skill_views::{GemFields, GemView, SkillGroupView};
use crate::views::tree::nodes::tree_node_view;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The `PoE` 1 test build: a Marauder with one Cleave group and a rare ring. Without game data,
/// each enabled gem whose name does not end with " Support" grants an active skill.
fn base_build() -> Result<BuildView, Box<dyn std::error::Error>> {
    let state = test_state();
    state.import_build(POE1_XML)?;
    Ok(state.build_view()?.ok_or("no build view")?)
}

fn build_with(edit: impl FnOnce(&mut BuildView)) -> Result<BuildView, Box<dyn std::error::Error>> {
    let mut build = base_build()?;
    edit(&mut build);
    Ok(build)
}

fn tree() -> Result<PassiveTreeData, Box<dyn std::error::Error>> {
    Ok(pob_fixtures::desktop_tree(Game::Poe1)?)
}

fn filters(build: &BuildView) -> Result<SimilarBuildFilters, Box<dyn std::error::Error>> {
    Ok(SimilarBuildFilters::of(build, Some(&tree()?)))
}

fn active(name: &str) -> GemView {
    GemView {
        name_spec: name.to_owned(),
        level: Some(20),
        quality: None,
        fields: GemFields::ALL,
        enabled: true,
        count: SkillCount::ONE,
        is_support: false,
        skill_id: None,
        base_id: None,
        color: None,
        uncut_support_level: None,
        vaal_skills: Vec::new(),
        corruption: None,
        is_granted: false,
        err_msg: None,
    }
}

fn support(name: &str) -> GemView {
    GemView {
        is_support: true,
        ..active(name)
    }
}

fn disabled(gem: GemView) -> GemView {
    GemView {
        enabled: false,
        ..gem
    }
}

/// A group of `gems` whose enabled active gems grant its active skills. `edit` sets the other
/// values.
fn group(
    template: &SkillGroupView,
    gems: Vec<GemView>,
    edit: impl FnOnce(&mut SkillGroupView),
) -> SkillGroupView {
    let active_skill_gems: Vec<usize> = (0..gems.len())
        .filter(|&index| gems[index].enabled && !gems[index].is_support)
        .collect();
    let mut group = SkillGroupView {
        enabled: true,
        source: None,
        main_active_skill: 1,
        active_skills: active_skill_gems
            .iter()
            .map(|&index| gems[index].name_spec.clone())
            .collect(),
        active_skill_gems,
        gems,
        ..template.clone()
    };
    edit(&mut group);
    group
}

/// The test build with the skill groups that `groups` makes from a template group.
fn build_with_groups(
    main_socket_group: u32,
    groups: impl FnOnce(&SkillGroupView) -> Vec<SkillGroupView>,
) -> Result<BuildView, Box<dyn std::error::Error>> {
    let mut build = base_build()?;
    let template = build.skills.first().ok_or("no skill group")?.clone();
    build.skills = groups(&template);
    build.main_socket_group = main_socket_group;
    Ok(build)
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

#[test]
fn reads_the_class_main_skill_and_nothing_else_from_the_test_build() -> TestResult {
    assert_eq!(
        filters(&base_build()?)?,
        SimilarBuildFilters {
            classes: names(&["Marauder"]),
            main_skill: Some("Cleave".to_owned()),
            ..SimilarBuildFilters::default()
        }
    );
    Ok(())
}

#[test]
fn uses_the_ascendancy_else_the_class() -> TestResult {
    let ascendant = build_with(|build| build.ascend_class_name = Some("Juggernaut".to_owned()))?;
    assert_eq!(filters(&ascendant)?.classes, names(&["Juggernaut"]));
    let none = build_with(|build| build.ascend_class_name = Some("None".to_owned()))?;
    assert_eq!(filters(&none)?.classes, names(&["Marauder"]));
    let classless = build_with(|build| build.class_name = None)?;
    assert_eq!(filters(&classless)?.classes, Vec::<String>::new());
    Ok(())
}

/// A Herald of Ash group, then a Flame Dash and Cyclone group with `main_active_skill`.
fn herald_and_movement_groups(
    template: &SkillGroupView,
    main_active_skill: u32,
) -> Vec<SkillGroupView> {
    vec![
        group(template, vec![active("Herald of Ash")], |_| {}),
        group(
            template,
            vec![active("Flame Dash"), active("Cyclone")],
            |group| group.main_active_skill = main_active_skill,
        ),
    ]
}

#[test]
fn takes_the_chosen_main_active_skill_of_the_main_socket_group() -> TestResult {
    let build = build_with_groups(2, |template| herald_and_movement_groups(template, 2))?;
    assert_eq!(filters(&build)?.main_skill.as_deref(), Some("Cyclone"));
    Ok(())
}

#[test]
fn has_no_main_skill_when_the_main_socket_group_has_no_active_skill() -> TestResult {
    let build = build_with_groups(1, |template| {
        vec![group(template, vec![support("Brutality")], |_| {})]
    })?;
    assert_eq!(filters(&build)?.main_skill, None);
    Ok(())
}

#[test]
fn clamps_out_of_range_main_socket_group_and_main_active_skill() -> TestResult {
    let groups = herald_and_movement_groups;
    let high = build_with_groups(6, |template| groups(template, 5))?;
    assert_eq!(filters(&high)?.main_skill.as_deref(), Some("Cyclone"));
    let low = build_with_groups(0, |template| groups(template, 5))?;
    assert_eq!(filters(&low)?.main_skill.as_deref(), Some("Herald of Ash"));
    let low_active = build_with_groups(2, |template| groups(template, 0))?;
    assert_eq!(
        filters(&low_active)?.main_skill.as_deref(),
        Some("Flame Dash")
    );
    let empty = build_with_groups(1, |_| Vec::new())?;
    assert_eq!(filters(&empty)?.main_skill, None);
    Ok(())
}

#[test]
fn skips_gems_with_a_blank_name() -> TestResult {
    let build = build_with_groups(1, |template| {
        let gems = vec![active("Cyclone"), active(""), active("   "), support("")];
        vec![group(template, gems, |_| {})]
    })?;
    let found = filters(&build)?;
    assert_eq!(found.main_skill.as_deref(), Some("Cyclone"));
    assert_eq!(found.skills, Vec::<String>::new());
    assert_eq!(found.supports, Vec::<String>::new());

    let blank_main = build_with_groups(1, |template| {
        vec![group(template, vec![active("  ")], |_| {})]
    })?;
    assert_eq!(filters(&blank_main)?.main_skill, None);
    Ok(())
}

#[test]
fn skips_the_groups_of_enemy_explosions() -> TestResult {
    let explode = |template: &SkillGroupView| {
        let granted = GemView {
            is_granted: true,
            ..active("On Kill Monster Explosion")
        };
        group(
            template,
            vec![granted, support("Concentrated Effect")],
            |group| group.source = Some("Explode".to_owned()),
        )
    };
    let build = build_with_groups(1, |template| {
        vec![
            group(template, vec![active("Cyclone")], |_| {}),
            explode(template),
        ]
    })?;
    let found = filters(&build)?;
    assert_eq!(found.skills, Vec::<String>::new());
    assert_eq!(found.supports, Vec::<String>::new());

    let main_explode = build_with_groups(2, |template| {
        vec![
            group(template, vec![active("Cyclone")], |_| {}),
            explode(template),
        ]
    })?;
    assert_eq!(filters(&main_explode)?.main_skill, None);
    Ok(())
}

#[test]
fn lists_the_other_enabled_skills_and_supports_of_enabled_groups_once_in_build_order() -> TestResult
{
    let build = build_with_groups(1, |template| {
        let granted = GemView {
            is_granted: true,
            ..active("Herald of Thunder")
        };
        vec![
            group(
                template,
                vec![
                    active("Cyclone"),
                    support("Brutality"),
                    support("Melee Splash"),
                ],
                |_| {},
            ),
            group(
                template,
                vec![
                    active("Blood Rage"),
                    active("Cyclone"),
                    support("Brutality"),
                ],
                |_| {},
            ),
            group(
                template,
                vec![granted, disabled(active("Vitality"))],
                |_| {},
            ),
            group(
                template,
                vec![active("Leap Slam"), support("Faster Attacks")],
                |group| group.enabled = false,
            ),
            group(template, vec![disabled(support("Fortify"))], |_| {}),
        ]
    })?;
    let found = filters(&build)?;
    assert_eq!(found.skills, names(&["Blood Rage", "Herald of Thunder"]));
    assert_eq!(
        found.supports,
        names(&["Brutality Support", "Melee Splash Support"])
    );
    Ok(())
}

#[test]
fn keeps_the_poe2_support_gem_names() -> TestResult {
    let state = test_state();
    state.import_build(
        "<PathOfBuilding2><Build level=\"12\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
         <Gem nameSpec=\"Spark\" enabled=\"true\" count=\"1\"/></Skill></SkillSet></Skills>\
         </PathOfBuilding2>",
    )?;
    let mut build = state.build_view()?.ok_or("no build view")?;
    let template = build.skills.first().ok_or("no skill group")?.clone();
    build.skills = vec![group(
        &template,
        vec![active("Spark"), support("Brutality")],
        |_| {},
    )];
    let tree = pob_fixtures::desktop_tree(Game::Poe2)?;
    assert_eq!(
        SimilarBuildFilters::of(&build, Some(&tree)).supports,
        names(&["Brutality"])
    );
    Ok(())
}

/// The test tree with `nodes` (`id`, kind, name) added to it.
fn tree_with(nodes: &[(u32, &str, &str)]) -> Result<PassiveTreeData, Box<dyn std::error::Error>> {
    let mut raw = serde_json::to_value(tree()?)?;
    let list = raw["nodes"].as_array_mut().ok_or("tree without nodes")?;
    let template = list.last().ok_or("tree without nodes")?.clone();
    for &(id, kind, name) in nodes {
        let mut node = template.clone();
        node["id"] = json!(id);
        node["kind"] = json!(kind);
        node["name"] = json!(name);
        node["out_edges"] = Value::Array(Vec::new());
        node["in_edges"] = Value::Array(Vec::new());
        list.push(node);
    }
    Ok(serde_json::from_value(raw)?)
}

#[test]
fn lists_the_allocated_keystones_of_the_tree() -> TestResult {
    let tree = tree_with(&[
        (20, "keystone", "Resolute Technique"),
        (21, "keystone", "Elemental Overload"),
        (22, "notable", "Heart of Oak"),
    ])?;
    let build = build_with(|build| build.allocated_nodes = vec![1, 21, 22])?;
    assert_eq!(
        SimilarBuildFilters::of(&build, Some(&tree)).keystones,
        names(&["Elemental Overload"])
    );
    Ok(())
}

#[test]
fn uses_timeless_jewel_keystone_names_and_includes_allocated_cluster_keystones() -> TestResult {
    let tree = tree_with(&[
        (30, "keystone", "Pain Attunement"),
        (31, "keystone", "Zealot's Oath"),
    ])?;
    let cluster_tree = tree_with(&[
        (65_536, "keystone", "Hollow Palm Technique"),
        (65_537, "keystone", "Lone Messenger"),
        (65_538, "notable", "Fettle"),
    ])?;
    let cluster_nodes = [65_536, 65_537, 65_538]
        .into_iter()
        .map(|id| {
            let node = cluster_tree.node(id).ok_or("missing cluster node")?;
            Ok(tree_node_view(&cluster_tree, node, (0.0, 0.0)))
        })
        .collect::<Result<Vec<_>, &str>>()?;
    let build = build_with(|build| {
        build.allocated_nodes = vec![30, 31, 65_536, 65_538];
        build.cluster_graph.nodes = cluster_nodes;
        build.tree_annotations.timeless_nodes = vec![TimelessNodeAnnotation {
            node_id: 30,
            original_name: "Pain Attunement".to_owned(),
            display_name: "Divine Flesh".to_owned(),
            stats: vec!["50% of Elemental Damage taken as Chaos Damage".to_owned()],
            replaced: true,
            jewel_name: "Glorious Vanity".to_owned(),
        }];
    })?;
    assert_eq!(
        SimilarBuildFilters::of(&build, Some(&tree)).keystones,
        names(&["Divine Flesh", "Zealot's Oath", "Hollow Palm Technique"])
    );
    // Without game data there is no tree, so only the cluster jewels give keystones.
    assert_eq!(
        SimilarBuildFilters::of(&build, None).keystones,
        names(&["Hollow Palm Technique"])
    );
    Ok(())
}

#[test]
fn lists_the_equipped_uniques_once_and_the_socketed_unique_jewels() -> TestResult {
    let build = build_with(|build| {
        let template = build.items[0].clone();
        let equipped = |id, slot: &str, raw: &str| crate::views::items::ItemView {
            id,
            slot: slot.to_owned(),
            raw: raw.to_owned(),
            ..template.clone()
        };
        build.items = vec![
            equipped(1, "Ring 1", "Rarity: UNIQUE\nVentor's Gamble\nGold Ring"),
            equipped(2, "Ring 2", "Rarity: UNIQUE\nVentor's Gamble\nGold Ring"),
            equipped(4, "Body Armour", "Rarity: RARE\nDoom Shell\nAstral Plate"),
            equipped(5, "Flask 1", "Rarity: UNIQUE\nBottled Faith\nSulphur Flask"),
        ];
        let jewel = |id, raw: &str| JewelItemView {
            id,
            title: String::new(),
            raw: raw.to_owned(),
        };
        build.jewel_items = vec![
            jewel(7, "Rarity: UNIQUE\nWatcher's Eye\nPrismatic Jewel"),
            jewel(8, "Rarity: UNIQUE\nForbidden Flame\nCrimson Jewel"),
        ];
        build.jewel_sockets = vec![TreeJewelSocketView {
            node_id: 8,
            node_name: "Jewel Socket".to_owned(),
            item_id: Some(7),
            item_title: Some("Watcher's Eye".to_owned()),
        }];
    })?;
    assert_eq!(
        filters(&build)?.uniques,
        names(&["Ventor's Gamble", "Bottled Faith", "Watcher's Eye"])
    );
    Ok(())
}

fn selected() -> SimilarBuildFilters {
    SimilarBuildFilters {
        classes: names(&["Juggernaut"]),
        main_skill: Some("Cyclone".to_owned()),
        skills: names(&["Blood Rage"]),
        supports: names(&["Brutality Support"]),
        keystones: names(&["Resolute Technique"]),
        uniques: names(&["Ventor's Gamble"]),
    }
}

#[test]
fn default_selection_selects_only_the_class_and_the_main_skill() {
    assert_eq!(
        selected().default_selection(),
        SimilarBuildFilters {
            classes: names(&["Juggernaut"]),
            main_skill: Some("Cyclone".to_owned()),
            ..SimilarBuildFilters::default()
        }
    );
}

#[test]
fn search_puts_the_main_skill_skills_and_supports_in_the_skills_parameter() {
    assert_eq!(
        selected().search(Game::Poe1, "settlers"),
        PoeNinjaSearch {
            game: Game::Poe1,
            league: "settlers".to_owned(),
            classes: names(&["Juggernaut"]),
            skills: names(&["Cyclone", "Blood Rage", "Brutality Support"]),
            keystones: names(&["Resolute Technique"]),
            items: names(&["Ventor's Gamble"]),
        }
    );
}

#[test]
fn search_has_no_skill_when_no_main_skill_is_selected() {
    let selection = SimilarBuildFilters {
        main_skill: None,
        ..selected().default_selection()
    };
    assert_eq!(
        selection.search(Game::Poe2, "vaal").skills,
        Vec::<String>::new()
    );
}
