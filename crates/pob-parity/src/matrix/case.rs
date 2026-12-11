//! Matrix files of one game in `<corpus>/matrix/<game>`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufReader, Read as _};
use std::path::Path;

use pob_core::Game;
use ruzstd::decoding::StreamingDecoder;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::base::BaseGolden;
use crate::snapshot::StatValue;

/// Case kinds. Each kind has its own files.
pub(super) const KINDS: [&str; 6] = ["bases", "config", "mods", "skills", "tree", "uniques"];

/// One change to a base build.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MatrixCase {
    /// `<game>/<kind>/<name>`.
    pub(super) id: String,
    /// Name of the base build.
    pub(super) base: String,
    /// Tested modifier line. Only a `mods` case has one.
    #[serde(default)]
    pub(super) line: Option<String>,
    /// Text of the replaced regions by region name.
    pub(super) set: BTreeMap<String, String>,
    /// Upstream values that differ from the base. `None` is a value that upstream does not have.
    #[serde(skip)]
    pub(super) output: BTreeMap<String, Option<StatValue>>,
}

impl MatrixCase {
    /// Returns the kind in the ID.
    pub(super) fn kind(&self) -> &str {
        self.id.split('/').nth(1).unwrap_or_default()
    }

    /// Returns the ID without the game and the kind.
    pub(super) fn name(&self) -> &str {
        self.id.splitn(3, '/').nth(2).unwrap_or_default()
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
pub(super) struct Matrix {
    pub(super) game: Game,
    pub(super) bases: BTreeMap<String, BaseBuild>,
    /// Cases in ID order.
    pub(super) cases: Vec<MatrixCase>,
    /// Number of changes that change no upstream output, by kind.
    pub(super) no_effect: BTreeMap<String, usize>,
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("failed to read {}: {err}", path.display()))
}

fn read_zst(path: &Path) -> Result<String, String> {
    let error = |message: String| format!("failed to read {}: {message}", path.display());
    let file = fs::File::open(path).map_err(|err| error(err.to_string()))?;
    let mut text = String::new();
    StreamingDecoder::new(BufReader::new(file))
        .map_err(|err| error(err.to_string()))?
        .read_to_string(&mut text)
        .map_err(|err| error(err.to_string()))?;
    Ok(text)
}

fn parse_lines<T: DeserializeOwned>(text: &str, path: &Path) -> Result<Vec<T>, String> {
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
    pub(super) fn load(corpus: &Path, game: Game) -> Result<Self, String> {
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
            cases.extend(load_kind(&dir, kind)?);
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
        cases.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Self {
            game,
            bases,
            cases,
            no_effect,
        })
    }
}

fn load_kind(dir: &Path, kind: &str) -> Result<Vec<MatrixCase>, String> {
    let cases_path = dir.join("cases").join(format!("{kind}.jsonl"));
    let golden_path = dir.join("golden").join(format!("{kind}.jsonl.zst"));
    let mut cases: Vec<MatrixCase> = parse_lines(&read(&cases_path)?, &cases_path)?;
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
