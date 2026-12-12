//! The build planner files (`.build`) of `PoE` 2 corpus builds are those of upstream.
//!
//! Each directory of `build_planner/fixtures` has a corpus build as the app holds it after the
//! import (`build.xml`), the part of the exported data that its files read (`data.json`), and the
//! files of upstream (`upstream/`). Each directory of its `variations/` has an edited copy of the
//! build and the files of upstream, and uses the data of the build.
//! `tools/parity/build-export/capture.sh` writes the files of upstream, and
//! `pob-parity build-planner-fixture` writes the others. Upstream lists the passives and the item
//! slots in hash order, so the tests compare them in any order.

#[path = "build_planner/corpus.rs"]
mod corpus;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use pob_app::{
    BuildPlannerSets, BuildPlannerText, GameBundle, build_planner_file,
    build_planner_loadout_files, build_planner_loadouts,
};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::default_tree_version;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/build_planner/fixtures")
}

fn fixture_dir(build: &str) -> PathBuf {
    fixtures_dir().join(build)
}

fn load(build: &str) -> Result<(BuildDocument, GameBundle), Box<dyn std::error::Error>> {
    let dir = fixture_dir(build);
    load_case(&dir, &dir)
}

/// The build of `case_dir` with the data of `build_dir`.
fn load_case(
    case_dir: &Path,
    build_dir: &Path,
) -> Result<(BuildDocument, GameBundle), Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse(&fs::read_to_string(case_dir.join("build.xml"))?)?;
    let fixture: Value = serde_json::from_str(&fs::read_to_string(build_dir.join("data.json"))?)?;
    let trees: BTreeMap<String, PassiveTreeData> =
        serde_json::from_value(fixture["trees"].clone())?;
    let mut tables = fixture["data"].clone();
    tables["game"] = json!("poe2");
    tables["upstream_commit"] = json!("test");
    let data = serde_json::from_value(pob_fixtures::complete_game_data(tables))?;
    let tree = (trees.get(default_tree_version(Game::Poe2)))
        .or_else(|| trees.values().next())
        .ok_or("no tree")?
        .clone();
    let bundle = GameBundle {
        game: Game::Poe2,
        tree,
        trees,
        data,
        constants: pob_fixtures::constants(Game::Poe2)?,
        display: pob_fixtures::display(Game::Poe2)?,
    };
    Ok((doc, bundle))
}

/// A build, or an edited copy of one, with the files of upstream.
struct Case {
    /// Name of the case in the messages of the tests.
    name: String,
    /// Directory of `build.xml` and `upstream/`.
    dir: PathBuf,
    /// Directory of the corpus build, with `data.json`.
    build_dir: PathBuf,
    /// Keys of the files that differ from upstream for a reason outside the export.
    skipped_keys: &'static [&'static str],
}

impl Case {
    fn build(build: &str) -> Self {
        Self {
            name: build.to_owned(),
            dir: fixture_dir(build),
            build_dir: fixture_dir(build),
            skipped_keys: &[],
        }
    }

    fn load(&self) -> Result<(BuildDocument, GameBundle), Box<dyn std::error::Error>> {
        load_case(&self.dir, &self.build_dir)
    }

    fn upstream(&self, file: &str) -> Result<String, std::io::Error> {
        fs::read_to_string(self.dir.join("upstream").join(file))
    }

    /// Asserts that `ours` has the content and the text format of the file of upstream.
    fn assert_same_file(&self, ours: &str, file: &str) -> TestResult {
        let theirs = self.upstream(file)?;
        let case = format!("{} {file}", self.name);
        let (mut ours_value, mut theirs_value) = (normalized(ours)?, normalized(&theirs)?);
        for key in self.skipped_keys {
            for value in [&mut ours_value, &mut theirs_value] {
                value.as_object_mut().map(|object| object.remove(*key));
            }
        }
        assert_eq!(ours_value, theirs_value, "{case}");
        if self.skipped_keys.is_empty() {
            // A file with other orders has the same lines in another order.
            assert_eq!(sorted_lines(ours), sorted_lines(&theirs), "{case}");
        }
        Ok(())
    }
}

/// The JSON of a file with its passives and item slots sorted.
fn normalized(text: &str) -> Result<Value, serde_json::Error> {
    let mut value: Value = serde_json::from_str(text)?;
    for key in ["passives", "inventory_slots"] {
        if let Some(entries) = value[key].as_array_mut() {
            entries.sort_by_key(ToString::to_string);
        }
    }
    Ok(value)
}

fn sorted_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    lines.sort();
    lines
}

/// The texts of the tab after a load: the placeholders.
fn tab_text() -> BuildPlannerText {
    BuildPlannerText {
        name: "Unnamed Build".to_owned(),
        author: "Author".to_owned(),
        description: String::new(),
        generated_item_text: true,
    }
}

/// The sets that the tab selects after a load: the first of each kind.
fn first_sets(doc: &BuildDocument) -> Result<BuildPlannerSets, &'static str> {
    Ok(BuildPlannerSets {
        tree_spec: 1,
        skill_set: doc.skill_sets.first().ok_or("no skill set")?.id,
        item_set: doc.item_sets.first().ok_or("no item set")?.id,
    })
}

fn check_selected(case: &Case) -> TestResult {
    let (doc, bundle) = case.load()?;
    let ours = build_planner_file(&doc, &bundle, &tab_text(), first_sets(&doc)?)?;
    case.assert_same_file(&ours, "selected.build")
}

fn check_active(case: &Case) -> TestResult {
    let (doc, bundle) = case.load()?;
    let text = BuildPlannerText {
        name: "Active Sets".to_owned(),
        author: "Exile".to_owned(),
        description: "First line\n{Second} line".to_owned(),
        generated_item_text: true,
    };
    let sets = BuildPlannerSets {
        tree_spec: doc.active_spec,
        skill_set: doc.active_skill_set,
        item_set: doc.active_item_set,
    };
    let ours = build_planner_file(&doc, &bundle, &text, sets)?;
    case.assert_same_file(&ours, "active.build")
}

/// The file of each loadout next to the path that the tab shows after a load. Upstream writes
/// none for a build without loadouts.
fn check_loadouts(case: &Case) -> TestResult {
    let (doc, bundle) = case.load()?;
    let version = doc.specs[0]
        .tree_version
        .as_deref()
        .unwrap_or("0_5")
        .replace('_', ".");
    let base = format!("/x/Unnamed Build [{version}].build");
    // Git keeps no empty directory of upstream loadouts.
    let entries = fs::read_dir(case.dir.join("upstream/loadouts"))
        .into_iter()
        .flatten();
    let mut upstream_names: Vec<_> = entries
        .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, _>>()?;
    upstream_names.sort();
    let files = match build_planner_loadout_files(&doc, &bundle, &tab_text(), &base) {
        Err(err) if upstream_names.is_empty() => {
            assert!(
                build_planner_loadouts(&doc).is_empty(),
                "{}: {err}",
                case.name
            );
            return Ok(());
        }
        files => files?,
    };
    let mut names: Vec<_> = files
        .iter()
        .map(|f| f.path.trim_start_matches("/x/").to_owned())
        .collect();
    names.sort();
    assert_eq!(names, upstream_names, "{}", case.name);
    for file in &files {
        let name = file.path.trim_start_matches("/x/");
        case.assert_same_file(&file.text, &format!("loadouts/{name}"))?;
    }
    Ok(())
}

fn check_all(case: &Case) -> TestResult {
    check_selected(case)?;
    check_active(case)?;
    check_loadouts(case)
}

#[test]
fn a_build_of_the_current_tree_with_the_default_attack_of_its_bow() -> TestResult {
    check_all(&Case::build("zR53CdqLtKa4"))
}

#[test]
fn a_build_of_an_old_tree_has_its_version_in_the_loadout_file() -> TestResult {
    check_all(&Case::build("Gzc3q_zSVl34"))
}

#[test]
fn a_tree_without_stable_node_ids_has_no_passives() -> TestResult {
    check_selected(&Case::build("1EHML89Yvo0j"))?;
    check_active(&Case::build("1EHML89Yvo0j"))
}

#[test]
fn a_build_whose_sets_are_not_loadouts_has_no_loadout_files() -> TestResult {
    let (doc, bundle) = load("1EHML89Yvo0j")?;
    let err = build_planner_loadout_files(&doc, &bundle, &tab_text(), "/x/a.build")
        .err()
        .ok_or("files")?;
    assert_eq!(
        err.to_string(),
        "invalid input: This build has no passive trees to export."
    );
    Ok(())
}

#[test]
fn a_build_with_supports_runes_and_flasks() -> TestResult {
    check_all(&Case::build("FxGea2RhOoqd"))
}

/// An advanced copy of a unique belt lists its modifiers in the stat order of upstream
/// (`Item:ParseRaw`, `uniqueModStatOrder`).
#[test]
fn a_unique_item_has_the_modifier_order_of_upstream() -> TestResult {
    check_selected(&Case::build("qc817HhnYp_D"))?;
    check_active(&Case::build("qc817HhnYp_D"))
}

/// The plain Consecrate group in the slot of the staff that grants Consecrate is replaced by a
/// group with only the skill, at the end (`CalcSetup.lua:2020-2029`).
#[test]
fn a_plain_group_in_the_slot_of_an_item_skill_is_replaced() -> TestResult {
    check_all(&Case::build("xaCkR1jc6SCN"))
}

/// Notes of the author replace the generated texts, and nodes keep their weapon set
/// (`BuildExportPoE2.lua`, `buildPassives`, `gemAdditionalText`, and `buildItems`).
#[test]
fn notes_and_weapon_sets_are_in_the_file() -> TestResult {
    let (mut doc, bundle) = load("zR53CdqLtKa4")?;
    let xml = fs::read_to_string(fixture_dir("zR53CdqLtKa4").join("build.xml"))?
        .replacen("<Gem nameSpec=\"Bow Shot\"", "<Gem note=\"Use it\" nameSpec=\"Bow Shot\"", 1)
        .replacen("<Slot name=\"Helmet\"", "<Slot note=\"Find a {helmet}\" name=\"Helmet\"", 1)
        .replacen(
            "</Spec>",
            "<WeaponSet2 nodes=\"10909\"/><Notes><Note nodeId=\"10909\">First</Note></Notes></Spec>",
            1,
        );
    let noted = BuildDocument::parse(&xml)?;
    doc.specs = noted.specs;
    doc.skill_sets = noted.skill_sets;
    doc.item_sets = noted.item_sets;
    let text = BuildPlannerText {
        generated_item_text: false,
        ..tab_text()
    };
    let file: Value = serde_json::from_str(&build_planner_file(
        &doc,
        &bundle,
        &text,
        first_sets(&doc)?,
    )?)?;

    let passive = file["passives"]
        .as_array()
        .ok_or("passives")?
        .iter()
        .find(|p| p["id"] == "dexterity31");
    assert_eq!(
        passive,
        Some(&json!({"id": "dexterity31", "weapon_set": 2, "additional_text": "First"}))
    );
    assert_eq!(
        file["skills"],
        json!([{"id": "Metadata/Items/Gem/SkillGemPlayerDefaultBow", "additional_text": "Use it"}])
    );
    // Without generated item text, only the slot with a note is in the file.
    assert_eq!(
        file["inventory_slots"],
        json!([{"inventory_id": "Helm1", "slot_x": 0, "additional_text": "Find a {helmet}"}])
    );
    Ok(())
}
