//! Temporary corpora.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use pob_build::{GameData, evaluate_build, import_build_input};
use pob_core::Game;
use ruzstd::decoding::StreamingDecoder;
use ruzstd::encoding::{CompressionLevel, compress_to_vec};
use serde_json::{Value, json};

use crate::TestResult;
use crate::build_export::{remove_removed_builds, write_build_export};
use crate::common::TempDir;

pub(crate) fn write_json(path: &Path, value: &Value) -> TestResult {
    fs::create_dir_all(path.parent().ok_or("no parent")?)?;
    fs::write(path, serde_json::to_string(value)?)?;
    Ok(())
}

pub(crate) fn build_xml(game: Game) -> String {
    let (root, class) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress"),
    };
    let tree = pob_data_gen::default_tree_version(game);
    format!(
        "<{root}><Build level=\"20\" className=\"{class}\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"{tree}\" classId=\"1\" nodes=\"\"/></Tree>\
         </{root}>"
    )
}

/// Writes the minimal game data files of a game.
pub(crate) fn write_data(dir: &Path, game: Game) -> TestResult {
    let version = pob_data_gen::default_tree_version(game);
    let class = json!({"id": 1, "name": if game == Game::Poe1 { "Marauder" } else { "Sorceress" },
        "base_str": 20, "base_dex": 10, "base_int": 10, "start_node": 1, "ascendancies": []});
    let node = json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "Start", "kind": "normal", "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0});
    let tree = json!({"mastery_effects": {}, "game": game, "tree_version": version, "upstream_commit": "test",
        "classes": [class], "groups": [], "nodes": [node]});
    write_json(&dir.join(format!("tree-{game}-{version}.json")), &tree)?;
    let data = pob_fixtures::complete_game_data(json!({"game": game, "upstream_commit": "test",
        "timeless_index": {"size": 0, "size_notable": 0, "local_to_global": [], "nodes": [{"id": 1, "index": 0, "size": 0}]},
        "bases": [], "gems": [], "skills": []}));
    write_json(&dir.join(format!("game-data-{game}.json")), &data)?;
    pob_fixtures::write_data_files(game, dir)?;
    Ok(())
}

/// Writes a corpus with one good build, one broken build, and one build without golden file.
fn write_corpus(corpus: &Path, data: &Path, game: Game) -> TestResult {
    write_corpus_at(&corpus.join(game.as_str()), data, game)
}

fn write_corpus_at(root: &Path, data: &Path, game: Game) -> TestResult {
    let xml = build_xml(game);
    let game_data = GameData::load_from_dir(game, data)?;
    let engine = evaluate_build(&import_build_input(&xml)?, &game_data)?;
    let life = engine.stat("Life").ok_or("engine has no Life")?;

    fs::create_dir_all(root.join("builds"))?;
    fs::write(root.join("builds/a_good.xml"), &xml)?;
    fs::write(root.join("builds/b_broken.xml"), "<PathOfBuilding>")?;
    fs::write(root.join("builds/c_no_golden.xml"), &xml)?;
    let snapshot = |id: &str| {
        json!({"build_id": id, "game": game, "upstream_commit": "test", "tree_version": null,
            "class_name": null, "ascendancy_name": null, "level": 20,
            "output": {"Life": life, "Mana": engine.stat("Mana").unwrap_or(0.0) + 5.0,
                       "NotCalculatedYet": 1.0}})
    };
    write_json(&root.join("golden/a_good.json"), &snapshot("a_good"))?;
    write_json(&root.join("golden/b_broken.json"), &snapshot("b_broken"))
}

/// A temporary directory with real builds, synthetic builds, and a matrix of both games in
/// `corpus`, game data in `data`, and an empty matrix ledger in `ledger`.
pub(crate) fn both_games_fixture(
    name: &str,
) -> Result<(TempDir, PathBuf, PathBuf), Box<dyn Error>> {
    let dir = TempDir::new(name)?;
    let (corpus, data) = (dir.0.join("corpus"), dir.0.join("data"));
    for game in [Game::Poe1, Game::Poe2] {
        write_data(&data, game)?;
        write_corpus(&corpus, &data, game)?;
        // Keep only the good build, so the synthetic section has no failures.
        let synthetic = corpus.join("synthetic").join(game.as_str());
        write_corpus_at(&synthetic, &data, game)?;
        fs::remove_file(synthetic.join("builds/b_broken.xml"))?;
        fs::remove_file(synthetic.join("builds/c_no_golden.xml"))?;
        fs::remove_file(synthetic.join("golden/b_broken.json"))?;
        write_matrix(&corpus, &data, game)?;
        write_variations(&corpus, &data, game)?;
        fs::create_dir_all(dir.0.join("ledger").join(game.as_str()))?;
    }
    write_build_export(&corpus, &data)?;
    Ok((dir, corpus, data))
}

/// Keeps the good builds, with golden files that match.
pub(crate) fn make_clean(corpus: &Path) -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let real = corpus.join(game.as_str());
        fs::remove_file(real.join("builds/b_broken.xml"))?;
        fs::remove_file(real.join("builds/c_no_golden.xml"))?;
        fs::remove_file(real.join("golden/b_broken.json"))?;
        for root in [real, corpus.join("synthetic").join(game.as_str())] {
            let path = root.join("golden/a_good.json");
            let mut snapshot: Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
            let output = snapshot["output"].as_object_mut().ok_or("missing output")?;
            output.remove("Mana");
            output.remove("NotCalculatedYet");
            write_json(&path, &snapshot)?;
        }
    }
    remove_removed_builds(corpus)
}

/// A base build of the matrix.
fn base_xml(game: Game, modifiers: &str) -> String {
    let config = format!(
        "<Config activeConfigSet=\"1\"><ConfigSet id=\"1\"><CustomModifierBlock title=\"A\" \
         enabled=\"true\">{modifiers}</CustomModifierBlock></ConfigSet></Config>"
    );
    build_xml(game).replacen("</PathOfBuilding", &format!("{config}</PathOfBuilding"), 1)
}

fn output(xml: &str, game_data: &GameData) -> Result<BTreeMap<String, Value>, Box<dyn Error>> {
    let engine = evaluate_build(&import_build_input(xml)?, game_data)?;
    Ok(engine.to_parity_output())
}

/// ID of the case that every game of the fixture matrix has.
pub(crate) fn case_id(game: Game) -> String {
    format!("{game}/mods/+# to Strength")
}

pub(crate) fn matrix_dir(corpus: &Path, game: Game) -> PathBuf {
    corpus.join("matrix").join(game.as_str())
}

pub(crate) fn write_zst(path: &Path, text: &str) -> TestResult {
    let bytes = compress_to_vec(text.as_bytes(), CompressionLevel::Uncompressed);
    fs::write(path, bytes)?;
    Ok(())
}

fn write_golden(corpus: &Path, game: Game, kind: &str, text: &str) -> TestResult {
    write_zst(
        &matrix_dir(corpus, game).join(format!("golden/{kind}.jsonl.zst")),
        text,
    )
}

/// Writes the golden file of the `mods` cases.
pub(crate) fn write_case_golden(corpus: &Path, game: Game, output: &Value) -> TestResult {
    let line = json!({"id": case_id(game), "output": output}).to_string();
    write_golden(corpus, game, "mods", &line)
}

fn set_output(text: &str, key: &str, value: f64) -> Result<String, Box<dyn Error>> {
    let mut golden: Value = serde_json::from_str(text)?;
    let output = golden["output"].as_object_mut().ok_or("missing output")?;
    output.insert(key.to_owned(), json!(value));
    Ok(golden.to_string())
}

/// Sets the upstream value of `key` in the real and synthetic builds, the base build, the matrix
/// case, and the variation of a clean corpus.
pub(crate) fn change_every_golden(corpus: &Path, game: Game, key: &str, value: f64) -> TestResult {
    let matrix = matrix_dir(corpus, game);
    let builds = [corpus.to_path_buf(), corpus.join("synthetic")];
    let builds = builds.map(|root| root.join(game.as_str()).join("golden/a_good.json"));
    for path in builds
        .iter()
        .chain([&matrix.join("base-golden/plain.json")])
    {
        fs::write(path, set_output(&fs::read_to_string(path)?, key, value)?)?;
    }
    for path in [
        matrix.join("golden/mods.jsonl.zst"),
        variations_dir(corpus, game).join("golden/items.jsonl.zst"),
    ] {
        let mut text = String::new();
        StreamingDecoder::new(fs::File::open(&path)?)?.read_to_string(&mut text)?;
        write_zst(&path, &set_output(&text, key, value)?)?;
    }
    Ok(())
}

/// Returns the values of a base with `+10 to Strength` that differ from `base`.
fn strength_delta(
    game: Game,
    base: &BTreeMap<String, Value>,
    game_data: &GameData,
) -> Result<BTreeMap<String, Value>, Box<dyn Error>> {
    let changed = output(&base_xml(game, "+10 to Strength"), game_data)?;
    Ok(changed
        .into_iter()
        .filter(|(key, value)| base.get(key) != Some(value))
        .collect())
}

/// Writes a matrix with one base build and one case that passes.
fn write_matrix(corpus: &Path, data: &Path, game: Game) -> TestResult {
    let dir = matrix_dir(corpus, game);
    for name in ["builds", "cases", "golden", "no-effect"] {
        fs::create_dir_all(dir.join(name))?;
    }
    for kind in ["bases", "config", "mods", "skills", "tree", "uniques"] {
        fs::write(dir.join(format!("cases/{kind}.jsonl")), "")?;
        fs::write(dir.join(format!("no-effect/{kind}.txt")), "")?;
        write_golden(corpus, game, kind, "")?;
    }
    let game_data = GameData::load_from_dir(game, data)?;
    let region = base_xml(game, "<!--region Modifiers--><!--end-->");
    fs::write(dir.join("builds/plain.xml"), region)?;
    let base = output(&base_xml(game, ""), &game_data)?;
    let golden = json!({"upstream_commit": "test", "output": base});
    write_json(&dir.join("base-golden/plain.json"), &golden)?;
    let delta = strength_delta(game, &base, &game_data)?;
    let case = json!({"id": case_id(game), "base": "plain", "line": "+10 to Strength",
        "set": {"Modifiers": "+10 to Strength"}});
    fs::write(dir.join("cases/mods.jsonl"), case.to_string())?;
    write_case_golden(corpus, game, &json!(delta))
}

/// ID of the variation that every game of the fixture has.
pub(crate) fn variation_id(game: Game) -> String {
    format!("{game}/variations/items/a_good/strength")
}

pub(crate) fn variations_dir(corpus: &Path, game: Game) -> PathBuf {
    corpus.join("variations").join(game.as_str())
}

/// Writes the golden file of the `items` variations.
pub(crate) fn write_variation_golden(corpus: &Path, game: Game, output: &Value) -> TestResult {
    let line = json!({"id": variation_id(game), "output": output}).to_string();
    write_zst(
        &variations_dir(corpus, game).join("golden/items.jsonl.zst"),
        &line,
    )
}

/// Writes variations with one case that passes: the real build `a_good` with a modifier.
fn write_variations(corpus: &Path, data: &Path, game: Game) -> TestResult {
    let dir = variations_dir(corpus, game);
    for name in ["cases", "golden"] {
        fs::create_dir_all(dir.join(name))?;
    }
    let game_data = GameData::load_from_dir(game, data)?;
    let base = output(&build_xml(game), &game_data)?;
    let line = json!({"base": "a_good", "upstream_commit": "test", "output": base});
    write_zst(&dir.join("base-golden.jsonl.zst"), &line.to_string())?;
    let delta = strength_delta(game, &base, &game_data)?;
    let config = base_xml(game, "+10 to Strength");
    let start = config.find("<Config").ok_or("no config")?;
    let end = config.rfind("</").ok_or("no end")?;
    let edit = json!({"find": "</Tree>", "replace": format!("</Tree>{}", &config[start..end])});
    let case = json!({"id": variation_id(game), "base": "a_good", "edits": [edit]});
    fs::write(dir.join("cases/items.jsonl"), case.to_string())?;
    write_variation_golden(corpus, game, &json!(delta))
}

/// Removes the cases and the bases of the variations of a game.
pub(crate) fn clear_variations(corpus: &Path, game: Game) -> TestResult {
    let dir = variations_dir(corpus, game);
    write_zst(&dir.join("base-golden.jsonl.zst"), "")?;
    write_zst(&dir.join("golden/items.jsonl.zst"), "")?;
    fs::write(dir.join("cases/items.jsonl"), "")?;
    Ok(())
}
