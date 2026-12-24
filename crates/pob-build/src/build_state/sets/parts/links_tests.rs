//! The loadouts of the open build after an import of parts.

use pob_core::build_xml::BuildDocument;

use crate::{BuildState, SetKind, named_loadouts};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ALL: [SetKind; 4] = [
    SetKind::TreeSpec,
    SetKind::ItemSet,
    SetKind::SkillSet,
    SetKind::ConfigSet,
];

/// A build with the titles of its trees and its item, skill, and config sets, which have the IDs
/// 1, 2, and so on. `-` has no title.
fn build(titles: [&[&str]; 4]) -> String {
    let elements = |tag: &str, titles: &[&str]| -> String {
        let element = |(title, id): (&&str, u32)| {
            let title = match *title {
                "-" => String::new(),
                title => format!("title=\"{title}\""),
            };
            format!("<{tag} id=\"{id}\" treeVersion=\"1_0\" classId=\"1\" {title}/>")
        };
        let elements: Vec<_> = titles.iter().zip(1..).map(element).collect();
        elements.concat()
    };
    let [trees, items, skills, configs] = titles;
    format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\">{}</Tree><Items activeItemSet=\"1\">{}</Items>\
         <Skills activeSkillSet=\"1\">{}</Skills><Config activeConfigSet=\"1\">{}</Config>\
         </PathOfBuilding2>",
        elements("Spec", trees),
        elements("ItemSet", items),
        elements("SkillSet", skills),
        elements("ConfigSet", configs),
    )
}

/// The open build after an import, and what the import tells the user.
struct Imported {
    state: BuildState,
    warnings: Vec<String>,
}

fn import(
    open: [&[&str]; 4],
    source: [&[&str]; 4],
    parts: &[SetKind],
) -> Result<Imported, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.import_build(&build(open))?;
    let warnings = state.import_build_parts(&build(source), parts)?;
    Ok(Imported { state, warnings })
}

fn doc(state: &BuildState) -> Result<&BuildDocument, Box<dyn std::error::Error>> {
    state.active_build().ok_or_else(|| "no build".into())
}

impl Imported {
    /// The loadouts, as `name | tree item skill config`.
    fn loadouts(&self) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let loadouts = named_loadouts(doc(&self.state)?);
        Ok(loadouts
            .into_iter()
            .map(|l| {
                format!(
                    "{} | {} {} {} {}",
                    l.name, l.tree_spec, l.item_set, l.skill_set, l.config_set
                )
            })
            .collect())
    }

    fn config_titles(&self) -> Result<Vec<&str>, Box<dyn std::error::Error>> {
        let sets = &doc(&self.state)?.config_sets;
        Ok(sets.iter().filter_map(|s| s.title.as_deref()).collect())
    }
}

#[test]
fn a_set_that_tagged_loadouts_share_gets_their_tags() -> TestResult {
    let open: [&[&str]; 4] = [
        &["Map {1}", "Boss {2}"],
        &["Map {1}", "Boss {2}"],
        &["All {1}"],
        &["-"],
    ];
    let mut config = import(open, [&["-"]; 4], &[SetKind::ConfigSet])?;
    assert_eq!(config.warnings, [""; 0]);
    let loadouts = ["Map {1} | 1 1 1 1", "Boss {2} | 2 2 1 1"];
    assert_eq!(config.loadouts()?, loadouts);
    assert_eq!(config.config_titles()?, ["Default {1,2}", "Imported"]);

    let all = import(open, [&["-"]; 4], &ALL)?;
    assert_eq!(all.warnings, [""; 0]);
    assert_eq!(
        all.loadouts()?,
        ["Imported | 3 3 2 2", loadouts[0], loadouts[1]]
    );
    assert_eq!(
        doc(&all.state)?.skill_sets[0].title.as_deref(),
        Some("All {1,2}")
    );

    config.state.undo()?;
    assert_eq!(doc(&config.state)?.config_sets[0].title, None);
    Ok(())
}

#[test]
fn a_set_of_the_only_titled_loadout_gets_its_title() -> TestResult {
    let open: [&[&str]; 4] = [&["Map"], &["-"], &["Map"], &["-"]];
    let imported = import(open, [&["-"]; 4], &ALL)?;
    assert_eq!(imported.warnings, [""; 0]);
    assert_eq!(
        imported.loadouts()?,
        ["Map | 1 1 1 1", "Imported | 2 2 2 2"]
    );
    assert_eq!(imported.config_titles()?, ["Map", "Imported"]);
    Ok(())
}

#[test]
fn the_import_names_the_titled_loadouts_that_one_set_cannot_serve() -> TestResult {
    let sets: &[&str] = &["Map", "Boss"];
    let imported = import(
        [sets, sets, sets, &["-"]],
        [&["Map"]; 4],
        &[SetKind::ConfigSet],
    )?;
    assert_eq!(imported.loadouts()?, [""; 0]);
    assert_eq!(
        imported.warnings,
        [
            "Lost loadouts: Map, Boss. Loadouts with different names can share a set only while it \
             is the only one. Undo brings them back."
        ]
    );
    assert_eq!(doc(&imported.state)?.config_sets[0].title, None);

    // Sets that each loadout has stay linked.
    let gear = import(
        [sets, sets, sets, &["-"]],
        [&["Map"]; 4],
        &[SetKind::ItemSet],
    )?;
    assert_eq!(gear.warnings, [""; 0]);
    assert_eq!(gear.loadouts()?, ["Map | 1 1 1 1", "Boss | 2 2 2 1"]);
    Ok(())
}

#[test]
fn an_imported_set_does_not_take_over_a_loadout() -> TestResult {
    let tagged: &[&str] = &["Map {1}", "Boss {2}"];
    let source: [&[&str]; 4] = [&["Rares {1}"]; 4];
    let gear = import([tagged; 4], source, &[SetKind::ItemSet])?;
    let loadouts = ["Map {1} | 1 1 1 1", "Boss {2} | 2 2 2 2"];
    assert_eq!(gear.loadouts()?, loadouts);
    let title = doc(&gear.state)?.item_sets[2].title.as_deref();
    assert_eq!(title, Some("Rares"));
    let all = import([tagged; 4], source, &ALL)?;
    assert_eq!(
        all.loadouts()?,
        ["Rares | 3 3 3 3", loadouts[0], loadouts[1]]
    );

    // The parts of a build with a title of the open build are a loadout of their own.
    let same = import([&["Map"]; 4], [&["Map {1}"]; 4], &ALL)?;
    assert_eq!(same.loadouts()?, ["Map | 1 1 1 1", "Map (2) | 2 2 2 2"]);
    Ok(())
}
