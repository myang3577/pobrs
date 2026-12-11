//! Variations in `<corpus>/variations/<game>`: real builds and matrix cases with several edits.
//!
//! - `cases/<kind>.jsonl`: the base and the edits of each case.
//! - `golden/<kind>.jsonl.zst`: the upstream values of each case that differ from its base.
//! - `base-golden.jsonl.zst`: the upstream values of each base.
//!
//! A base is a real build (`<corpus>/<game>/builds/<base>.xml`) or a matrix case (its ID).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;

use super::base::render;
use super::case::{
    BaseBuild, Change, Edit, EditCase, MatrixCase, VARIATIONS, load_kind, parse_lines, read,
    read_zst,
};
use crate::snapshot::StatValue;

/// A line of `base-golden.jsonl.zst`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BaseLine {
    base: String,
    #[serde(rename = "upstream_commit")]
    _upstream_commit: String,
    output: BTreeMap<String, StatValue>,
}

/// Applies edits in order. The text of each edit must occur once in the text before it.
///
/// # Errors
///
/// Returns a message for an edit whose text does not occur once.
pub(super) fn apply(text: &str, edits: &[Edit]) -> Result<String, String> {
    let mut out = text.to_owned();
    for (index, edit) in edits.iter().enumerate() {
        let mut found = out.match_indices(&edit.find).map(|(start, _)| start);
        let (Some(start), None) = (found.next(), found.next()) else {
            return Err(format!(
                "the text of edit {} does not occur once",
                index + 1
            ));
        };
        out.replace_range(start..start + edit.find.len(), &edit.replace);
    }
    Ok(out)
}

/// Returns the text of a base.
fn base_text(
    corpus: &Path,
    game: Game,
    name: &str,
    bases: &BTreeMap<String, BaseBuild>,
    matrix_cases: &BTreeMap<&str, &MatrixCase>,
) -> Result<String, String> {
    if !name.contains('/') {
        return read(
            &corpus
                .join(game.as_str())
                .join("builds")
                .join(format!("{name}.xml")),
        );
    }
    let case = matrix_cases
        .get(name)
        .ok_or_else(|| format!("no matrix case {name}"))?;
    let Change::Regions(set) = &case.change else {
        return Err(format!("{name} is not a matrix case"));
    };
    render(&bases[&case.base].text, set)
}

/// Loads the bases and the cases of the variations of a game.
///
/// # Errors
///
/// Returns a message for a missing or invalid file, for a case without output or base, and for a
/// case ID that does not start with `<game>/variations/<kind>/`.
pub(super) fn load(
    corpus: &Path,
    game: Game,
    bases: &BTreeMap<String, BaseBuild>,
    matrix: &[MatrixCase],
) -> Result<(BTreeMap<String, BaseBuild>, Vec<MatrixCase>), String> {
    let dir = corpus.join(VARIATIONS).join(game.as_str());
    let golden_path = dir.join("base-golden.jsonl.zst");
    let lines: Vec<BaseLine> = parse_lines(&read_zst(&golden_path)?, &golden_path)?;
    let matrix_cases: BTreeMap<&str, &MatrixCase> =
        matrix.iter().map(|case| (case.id.as_str(), case)).collect();
    let mut variation_bases = BTreeMap::new();
    for line in lines {
        let text = base_text(corpus, game, &line.base, bases, &matrix_cases)?;
        let output = line.output;
        variation_bases.insert(line.base, BaseBuild { text, output });
    }
    let mut cases = Vec::new();
    for kind in kinds(&dir.join("cases"))? {
        let loaded = load_kind::<EditCase>(&dir, &kind)?;
        let prefix = format!("{game}/{VARIATIONS}/{kind}/");
        if let Some(case) = loaded.iter().find(|case| !case.id.starts_with(&prefix)) {
            return Err(format!("case {} is not in {prefix}", case.id));
        }
        cases.extend(loaded);
    }
    if let Some(case) = cases
        .iter()
        .find(|case| !variation_bases.contains_key(&case.base))
    {
        return Err(format!(
            "case {} has an unknown base {}",
            case.id, case.base
        ));
    }
    Ok((variation_bases, cases))
}

/// Returns the kinds: the names of the `.jsonl` files of a directory.
fn kinds(dir: &Path) -> Result<BTreeSet<String>, String> {
    let error = |err: std::io::Error| format!("failed to read {}: {err}", dir.display());
    let mut kinds = BTreeSet::new();
    for entry in std::fs::read_dir(dir).map_err(error)? {
        let path = entry.map_err(error)?.path();
        if path.extension().is_some_and(|ext| ext == "jsonl")
            && let Some(stem) = path.file_stem()
        {
            kinds.insert(stem.to_string_lossy().into_owned());
        }
    }
    Ok(kinds)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(find: &str, replace: &str) -> Edit {
        Edit {
            find: find.to_owned(),
            replace: replace.to_owned(),
        }
    }

    #[test]
    fn edits_apply_in_order_to_text_that_occurs_once() {
        let edits = [edit("<b/>", "<b/><c/>"), edit("<c/>", "<d/>")];
        assert_eq!(
            apply("<a><b/></a>", &edits).as_deref(),
            Ok("<a><b/><d/></a>")
        );
        assert!(apply("<b/><b/>", &[edit("<b/>", "")]).is_err());
        assert!(apply("<a/>", &[edit("<b/>", "")]).is_err());
    }
}
