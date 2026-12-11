//! Matrix files of one game in `<corpus>/matrix/<game>`, and the variations of
//! `<corpus>/variations/<game>`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufReader, Read as _};
use std::path::Path;

use pob_core::Game;
use ruzstd::decoding::StreamingDecoder;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::base::{BaseGolden, render};
use super::variations;
use crate::snapshot::StatValue;

/// Case kinds. Each kind has its own files.
pub(super) const KINDS: [&str; 6] = ["bases", "config", "mods", "skills", "tree", "uniques"];

/// Second part of the ID of a variation: `<game>/variations/<kind>/<name>`.
pub(super) const VARIATIONS: &str = "variations";

/// Replacement of the only occurrence of a text.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    pub(super) find: String,
    pub(super) replace: String,
}

/// What a case changes in its base build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Change {
    /// Text of the replaced regions by region name. The base is a matrix base build.
    Regions(BTreeMap<String, String>),
    /// Edits in order. The base is a variation base.
    Edits(Vec<Edit>),
}

/// One change to a base build.
#[derive(Debug, Clone)]
pub(super) struct MatrixCase {
    /// `<game>/<kind>/<name>`, or `<game>/variations/<kind>/<name>`.
    pub(super) id: String,
    /// Name of the base build.
    pub(super) base: String,
    /// Tested modifier line. Only a `mods` case has one.
    pub(super) line: Option<String>,
    pub(super) change: Change,
    /// Upstream values that differ from the base. `None` is a value that upstream does not have.
    pub(super) output: BTreeMap<String, Option<StatValue>>,
}

/// A line of a `cases/<kind>.jsonl` file of the matrix.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionCase {
    id: String,
    base: String,
    #[serde(default)]
    line: Option<String>,
    set: BTreeMap<String, String>,
}

/// A line of a `cases/<kind>.jsonl` file of the variations.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EditCase {
    pub(super) id: String,
    pub(super) base: String,
    pub(super) edits: Vec<Edit>,
}

impl From<RegionCase> for MatrixCase {
    fn from(case: RegionCase) -> Self {
        Self {
            id: case.id,
            base: case.base,
            line: case.line,
            change: Change::Regions(case.set),
            output: BTreeMap::new(),
        }
    }
}

impl From<EditCase> for MatrixCase {
    fn from(case: EditCase) -> Self {
        Self {
            id: case.id,
            base: case.base,
            line: None,
            change: Change::Edits(case.edits),
            output: BTreeMap::new(),
        }
    }
}

impl MatrixCase {
    /// Returns the length of the kind in the ID: `<kind>`, or `variations/<kind>`.
    fn kind_parts(&self) -> usize {
        if self.id.split('/').nth(1) == Some(VARIATIONS) {
            2
        } else {
            1
        }
    }

    /// Returns the kind in the ID, for example `mods` or `variations/items`.
    pub(super) fn kind(&self) -> &str {
        let rest = self.id.split_once('/').map_or("", |(_, rest)| rest);
        match rest.match_indices('/').nth(self.kind_parts() - 1) {
            Some((end, _)) => &rest[..end],
            None => rest,
        }
    }

    /// Returns the ID without the game and the kind.
    pub(super) fn name(&self) -> &str {
        self.id
            .splitn(2 + self.kind_parts(), '/')
            .nth(1 + self.kind_parts())
            .unwrap_or_default()
    }

    /// Returns the replaced regions. A variation has none.
    pub(super) fn regions(&self) -> impl Iterator<Item = (&str, &str)> {
        let regions = match &self.change {
            Change::Regions(set) => Some(set),
            Change::Edits(_) => None,
        };
        regions
            .into_iter()
            .flatten()
            .map(|(region, text)| (region.as_str(), text.as_str()))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseGolden {
    id: String,
    output: BTreeMap<String, Option<StatValue>>,
}

/// A base build and its upstream output.
#[derive(Debug, Clone)]
pub(super) struct BaseBuild {
    pub(super) text: String,
    pub(super) output: BTreeMap<String, StatValue>,
}

/// All cases of one game.
#[derive(Debug, Clone)]
pub(crate) struct Matrix {
    pub(super) game: Game,
    pub(super) bases: BTreeMap<String, BaseBuild>,
    /// Bases of the variations: real builds and matrix cases.
    pub(super) variation_bases: BTreeMap<String, BaseBuild>,
    /// Cases in ID order.
    pub(super) cases: Vec<MatrixCase>,
    /// Number of changes that change no upstream output, by kind.
    pub(super) no_effect: BTreeMap<String, usize>,
}

pub(super) fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("failed to read {}: {err}", path.display()))
}

pub(super) fn read_zst(path: &Path) -> Result<String, String> {
    let error = |message: String| format!("failed to read {}: {message}", path.display());
    let file = fs::File::open(path).map_err(|err| error(err.to_string()))?;
    let mut text = String::new();
    StreamingDecoder::new(BufReader::new(file))
        .map_err(|err| error(err.to_string()))?
        .read_to_string(&mut text)
        .map_err(|err| error(err.to_string()))?;
    Ok(text)
}

pub(super) fn parse_lines<T: DeserializeOwned>(text: &str, path: &Path) -> Result<Vec<T>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.is_empty())
        .map(|(index, line)| {
            serde_json::from_str(line)
                .map_err(|err| format!("{}:{}: {err}", path.display(), index + 1))
        })
        .collect()
}

impl Matrix {
    /// Loads the matrix of a game.
    ///
    /// # Errors
    ///
    /// Returns a message for a missing or invalid file, and for a case without output or base.
    pub(crate) fn load(corpus: &Path, game: Game) -> Result<Self, String> {
        let dir = corpus.join("matrix").join(game.as_str());
        let mut bases = BTreeMap::new();
        for path in crate::verify::list_builds(&dir.join("builds"))? {
            let name = path
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let golden_path = dir.join("base-golden").join(format!("{name}.json"));
            let golden: BaseGolden = serde_json::from_str(&read(&golden_path)?)
                .map_err(|err| format!("failed to parse {}: {err}", golden_path.display()))?;
            let text = read(&path)?;
            bases.insert(
                name,
                BaseBuild {
                    text,
                    output: golden.output,
                },
            );
        }
        let mut cases = Vec::new();
        let mut no_effect = BTreeMap::new();
        for kind in KINDS {
            cases.extend(load_kind::<RegionCase>(&dir, kind)?);
            let skipped = read(&dir.join("no-effect").join(format!("{kind}.txt")))?;
            let count = skipped.lines().filter(|line| !line.is_empty()).count();
            no_effect.insert(kind.to_owned(), count);
        }
        if let Some(case) = cases.iter().find(|case| !bases.contains_key(&case.base)) {
            return Err(format!(
                "case {} has an unknown base {}",
                case.id, case.base
            ));
        }
        let (variation_bases, variations) = variations::load(corpus, game, &bases, &cases)?;
        cases.extend(variations);
        cases.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Self {
            game,
            bases,
            variation_bases,
            cases,
            no_effect,
        })
    }
}

impl Matrix {
    /// Returns the build file of a case.
    ///
    /// # Errors
    ///
    /// Returns a message if the base does not have a region or the text of an edit.
    pub(super) fn render(&self, case: &MatrixCase) -> Result<String, String> {
        match &case.change {
            Change::Regions(set) => render(&self.bases[&case.base].text, set),
            Change::Edits(edits) => {
                variations::apply(&self.variation_bases[&case.base].text, edits)
            }
        }
    }

    /// Returns the upstream values of the base of a case.
    pub(super) fn base_output(&self, case: &MatrixCase) -> &BTreeMap<String, StatValue> {
        let bases = match &case.change {
            Change::Regions(_) => &self.bases,
            Change::Edits(_) => &self.variation_bases,
        };
        &bases[&case.base].output
    }
}

/// Loads the cases of a kind with their upstream values.
pub(super) fn load_kind<T: DeserializeOwned + Into<MatrixCase>>(
    dir: &Path,
    kind: &str,
) -> Result<Vec<MatrixCase>, String> {
    let cases_path = dir.join("cases").join(format!("{kind}.jsonl"));
    let golden_path = dir.join("golden").join(format!("{kind}.jsonl.zst"));
    let lines: Vec<T> = parse_lines(&read(&cases_path)?, &cases_path)?;
    let mut cases: Vec<MatrixCase> = lines.into_iter().map(Into::into).collect();
    let golden: Vec<CaseGolden> = parse_lines(&read_zst(&golden_path)?, &golden_path)?;
    let mut outputs: HashMap<String, _> = golden.into_iter().map(|g| (g.id, g.output)).collect();
    for case in &mut cases {
        case.output = outputs
            .remove(&case.id)
            .ok_or_else(|| format!("{} has no case {}", golden_path.display(), case.id))?;
    }
    match outputs.keys().min() {
        Some(id) => Err(format!("{} has no case {id}", cases_path.display())),
        None => Ok(cases),
    }
}
