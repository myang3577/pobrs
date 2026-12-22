//! End-to-end verification of the calculation engines against the parity corpus.

mod build_diff;
mod markdown;
mod report;
mod round_trip;
mod shown_build;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use pob_build::{
    GameData, UnifiedCalcOutput, convert_legacy_formats, drop_disconnected_nodes, evaluate_build,
};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use crate::build_export::verify_build_export;
use crate::diff::{MismatchKind, compare_snapshot};
use crate::ledger::{self, Entries, EntryKind, OutputKeyReport};
use crate::matrix::{self, Matrix};
use crate::parallel::parallel;
use crate::snapshot::{GoldenSnapshot, StatValue};

pub use build_diff::{DiffOptions, diff_build, format_diff};
pub use markdown::render_markdown;
pub(crate) use markdown::{bullet_list, code, id_list};
pub use report::{
    BuildFailure, BuildVerify, CorpusKind, FailureStage, GameVerifyReport, KeyAccuracy,
    KeyMismatchCount, VerifyReport,
};

use report::{BuildOutcome, BuildTally, KeyTally};

/// Inputs of [`verify_corpus`].
#[derive(Debug, Clone)]
pub struct VerifyOptions {
    /// Root of the `pobrs-parity` checkout.
    pub corpus: PathBuf,
    /// Directory with the exported game data files.
    pub data: PathBuf,
    /// Directory of the effect matrix ledger.
    pub ledger: PathBuf,
}

/// The game data and the effect matrix of a game.
pub(crate) struct GameInputs {
    pub(crate) game_data: GameData,
    pub(crate) matrix: Matrix,
}

impl GameInputs {
    /// Loads the inputs of both games.
    ///
    /// # Errors
    ///
    /// Returns a message if game data or a matrix file is missing or invalid.
    pub(crate) fn load_all(options: &VerifyOptions) -> Result<Vec<Self>, String> {
        thread::scope(|scope| {
            let loading = [Game::Poe1, Game::Poe2].map(|game| {
                (
                    scope.spawn(move || GameData::load_from_dir(game, &options.data)),
                    scope.spawn(move || Matrix::load(&options.corpus, game)),
                )
            });
            loading
                .into_iter()
                .map(|(game_data, matrix)| {
                    Ok(Self {
                        game_data: game_data
                            .join()
                            .map_err(|_| "the game data loader panicked".to_owned())?
                            .map_err(|err| format!("{err}. Run `task export:data`"))?,
                        matrix: matrix
                            .join()
                            .map_err(|_| "the matrix loader panicked".to_owned())??,
                    })
                })
                .collect()
        })
    }
}

/// Verifies the real and synthetic corpus builds and the effect matrix of both games, and the build
/// planner files of the `PoE` 2 builds.
///
/// Builds that fail to parse, calculate, load their golden file, or keep their data on a save are
/// recorded in the report.
///
/// # Errors
///
/// Returns a message if game data, a corpus directory, or the ledger cannot be read.
pub fn verify_corpus(options: &VerifyOptions) -> Result<VerifyReport, String> {
    verify_loaded(&GameInputs::load_all(options)?, options)
}

fn game_index(game: Game) -> usize {
    match game {
        Game::Poe1 => 0,
        Game::Poe2 => 1,
    }
}

/// Verifies the corpus with loaded inputs.
pub(crate) fn verify_loaded(
    inputs: &[GameInputs],
    options: &VerifyOptions,
) -> Result<VerifyReport, String> {
    let entries_by_game = [
        ledger::load(&options.ledger, Game::Poe1)?,
        ledger::load(&options.ledger, Game::Poe2)?,
    ];
    let entries_of = |kind| -> Entries {
        let games = entries_by_game.iter();
        games
            .flat_map(|entries| ledger::filter_kind(entries, kind))
            .collect()
    };
    let export_entries = entries_of(EntryKind::BuildExport);
    let output_entries = entries_of(EntryKind::OutputKey);
    let games = verify_build_sections(inputs, &options.corpus, &entries_by_game)?;
    let matrix: Vec<_> = inputs
        .iter()
        .map(|game| {
            let entries = &entries_by_game[game_index(game.game_data.game)];
            matrix::verify_loaded_with_entries(&game.matrix, entries, &game.game_data)
        })
        .collect();
    let counts = games.iter().map(|game| (game.game, &game.client_data));
    let counts = counts.chain(
        matrix
            .iter()
            .map(|matrix| (matrix.game, &matrix.client_data)),
    );
    let output_keys = OutputKeyReport::new(counts, &output_entries);
    let poe2 = inputs
        .iter()
        .find(|game| game.game_data.game == Game::Poe2)
        .ok_or("no PoE 2 game data")?;
    let build_export = verify_build_export(&options.corpus, &poe2.game_data, &export_entries)?;
    Ok(VerifyReport::new(games, matrix, build_export, output_keys))
}

/// Evaluates all real and synthetic corpus build sections and compares each against its ledger.
fn verify_build_sections(
    inputs: &[GameInputs],
    corpus: &Path,
    entries_by_game: &[Entries; 2],
) -> Result<Vec<GameVerifyReport>, String> {
    let sections = [CorpusKind::Real, CorpusKind::Synthetic]
        .iter()
        .flat_map(|&kind| inputs.iter().map(move |game| (kind, &game.game_data)))
        .map(|(kind, game_data)| {
            let entries = &entries_by_game[game_index(game_data.game)];
            Section::open(kind, game_data, corpus, entries)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let builds: Vec<_> = sections
        .iter()
        .flat_map(|section| section.builds.iter().map(move |path| (section, path)))
        .collect();
    let mut results = parallel(&builds, |(section, path)| section.verify(path)).into_iter();
    Ok(sections
        .iter()
        .map(|section| {
            let entries = ledger::filter_section(
                &entries_by_game[game_index(section.game_data.game)],
                section.kind,
            );
            section.report(results.by_ref(), &entries)
        })
        .collect())
}

/// Writes the full ledger of both games (corpus builds, build planner files, effect matrix, and
/// variations), keeping existing `# ` reasons. The entry of an output key that follows the client
/// stays while a comparison differs on it. Returns the number of written entries per game.
///
/// # Errors
///
/// Returns a message if any build fails to load/parse/calculate, a matrix base build differs, a
/// build planner case fails to export, or a ledger file cannot be read or written.
pub fn write_ledger(options: &VerifyOptions) -> Result<Vec<(Game, usize)>, String> {
    let inputs = GameInputs::load_all(options)?;
    // Only the output keys excuse a difference here: every other difference needs an entry.
    let output_entries = [
        ledger::filter_kind(
            &ledger::load(&options.ledger, Game::Poe1)?,
            EntryKind::OutputKey,
        ),
        ledger::filter_kind(
            &ledger::load(&options.ledger, Game::Poe2)?,
            EntryKind::OutputKey,
        ),
    ];
    let games = verify_build_sections(&inputs, &options.corpus, &output_entries)?;
    let mut files_by_game = [BTreeMap::new(), BTreeMap::new()];
    for section in &games {
        if let Some(hard) = section.failures.first() {
            return Err(format!(
                "{} build {} failed ({:?}): {}",
                section.label(),
                hard.build_id,
                hard.stage,
                hard.message
            ));
        }
        let target = &mut files_by_game[game_index(section.game)];
        for id in section.failures().into_keys() {
            let file = match ledger::entry_kind(&id) {
                EntryKind::RealSaved | EntryKind::SyntheticSaved => {
                    format!("{}/saved", section.game)
                }
                _ => format!("{}/builds", section.game),
            };
            target.insert(id, file);
        }
        target.extend(ledger::output_ledger_files(
            section.game,
            &section.client_data,
        ));
    }
    for game in &inputs {
        let index = game_index(game.game_data.game);
        let client_keys = ledger::client_output_keys(&output_entries[index], game.game_data.game);
        let files = matrix::failing_ledger_files(&game.matrix, &game.game_data, &client_keys)?;
        files_by_game[index].extend(files);
    }
    let poe2 = inputs
        .iter()
        .find(|game| game.game_data.game == Game::Poe2)
        .ok_or("no PoE 2 game data")?;
    let export = verify_build_export(&options.corpus, &poe2.game_data, &Entries::new())?;
    if let Some(failure) = export.case_failures.first() {
        return Err(format!("build planner export failed: {failure}"));
    }
    let poe2_files = &mut files_by_game[game_index(Game::Poe2)];
    for id in export.mismatch_details.into_keys() {
        poe2_files.insert(id, "poe2/build-export".to_owned());
    }
    let mut counts = Vec::new();
    for game in [Game::Poe1, Game::Poe2] {
        let files = &files_by_game[game_index(game)];
        ledger::write_game(&options.ledger, game, files)?;
        counts.push((game, files.len()));
    }
    Ok(counts)
}

/// The builds of one game in one part of the corpus.
struct Section<'a> {
    kind: CorpusKind,
    game_data: &'a GameData,
    builds: Vec<PathBuf>,
    golden_dir: PathBuf,
    /// Upstream saves of the builds, which `tools/parity/save.sh` writes. A build may have none.
    saved_dir: PathBuf,
    /// Output keys that a client data entry excuses in every comparison.
    client_keys: BTreeSet<String>,
}

impl<'a> Section<'a> {
    /// Lists the builds. A golden file without a build is an error: the build was lost or renamed.
    fn open(
        kind: CorpusKind,
        game_data: &'a GameData,
        corpus: &Path,
        entries: &Entries,
    ) -> Result<Self, String> {
        let dir = match kind {
            CorpusKind::Real => corpus.join(game_data.game.as_str()),
            CorpusKind::Synthetic => corpus.join("synthetic").join(game_data.game.as_str()),
        };
        let builds = list_builds(&dir.join("builds"))?;
        let golden_dir = dir.join("golden");
        let build_ids: BTreeSet<String> = builds.iter().map(|path| file_stem(path)).collect();
        let orphans: Vec<String> = list_files(&golden_dir, "json")?
            .iter()
            .filter(|path| !build_ids.contains(&file_stem(path)))
            .map(|path| path.display().to_string())
            .collect();
        if !orphans.is_empty() {
            return Err(format!(
                "golden files without a build in {}: {}",
                dir.join("builds").display(),
                orphans.join(", ")
            ));
        }
        Ok(Self {
            kind,
            game_data,
            builds,
            golden_dir,
            saved_dir: dir.join("saved"),
            client_keys: ledger::client_output_keys(entries, game_data.game),
        })
    }

    /// Verifies one build. A build without a golden file fails.
    fn verify(&self, path: &Path) -> Result<BuildOutcome, Failure> {
        let golden_path = self.golden_dir.join(format!("{}.json", file_stem(path)));
        let saved_path = self.saved_dir.join(format!("{}.xml", file_stem(path)));
        let saved = saved_path.exists().then_some(saved_path.as_path());
        verify_build(
            path,
            (&golden_path, saved),
            self.game_data,
            &self.client_keys,
        )
    }

    /// Takes the results of the builds of the section.
    fn report(
        &self,
        results: impl Iterator<Item = Result<BuildOutcome, Failure>>,
        ledger_entries: &Entries,
    ) -> GameVerifyReport {
        let mut report = GameVerifyReport::new(self.game_data.game, self.kind);
        for (path, result) in self.builds.iter().zip(results) {
            match result {
                Ok(outcome) => report.add_build(file_stem(path), &outcome),
                Err(failure) => report.add_failure(file_stem(path), failure),
            }
        }
        report.finish(ledger_entries);
        report
    }
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// Lists the `.xml` files of a directory in name order. A directory without builds is an error.
pub(crate) fn list_builds(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let paths = list_files(dir, "xml")?;
    if paths.is_empty() {
        return Err(format!("no .xml builds in {}", dir.display()));
    }
    Ok(paths)
}

/// Lists the files of a directory with an extension in name order.
fn list_files(dir: &Path, extension: &str) -> Result<Vec<PathBuf>, String> {
    let read_error = |err: std::io::Error| format!("failed to read {}: {err}", dir.display());
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(read_error)? {
        let path = entry.map_err(read_error)?.path();
        if path.extension().is_some_and(|ext| ext == extension) {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Stage and message of a build that could not be compared.
pub(crate) type Failure = (FailureStage, String);

/// Verifies a build with its golden file, its self load-and-save check, and when the corpus has
/// one, the upstream save of it.
fn verify_build(
    build_path: &Path,
    (golden_path, saved_path): (&Path, Option<&Path>),
    game_data: &GameData,
    client_keys: &BTreeSet<String>,
) -> Result<BuildOutcome, Failure> {
    let golden = GoldenSnapshot::from_path(golden_path).map_err(|e| (FailureStage::Golden, e))?;
    let doc = read_build(build_path, game_data)?;
    let output = evaluate_doc(&doc, game_data)?;
    let actual = actual_values(&output);
    let tally = compare_output(&golden, &actual, output.warnings.len(), client_keys);
    let mut hard_failures = Vec::new();
    if let Err(failure) = shown_build::check_shown_build(&doc, game_data, &output) {
        hard_failures.push(failure);
    }
    if let Err(failure) = round_trip::check_build(build_path, game_data) {
        hard_failures.push(failure);
    }
    let upstream_save_diff = match saved_path {
        Some(saved_path) => {
            match round_trip::check_upstream_save(build_path, saved_path, game_data) {
                Ok(diff) => diff,
                Err(failure) => {
                    hard_failures.push(failure);
                    None
                }
            }
        }
        None => None,
    };
    Ok(BuildOutcome {
        tally,
        hard_failures,
        upstream_save_diff,
    })
}

/// Calculates a build. It returns the stat values and the calculation warnings.
pub(super) fn evaluate_output(
    build_path: &Path,
    game_data: &GameData,
) -> Result<(BTreeMap<String, StatValue>, Vec<String>), Failure> {
    let output = evaluate_doc(&read_build(build_path, game_data)?, game_data)?;
    Ok((actual_values(&output), output.warnings))
}

/// Reads a build file without the passive nodes that a load of the file unallocates.
fn read_build(build_path: &Path, game_data: &GameData) -> Result<BuildDocument, Failure> {
    let xml = fs::read_to_string(build_path).map_err(|e| {
        (
            FailureStage::Parse,
            format!("{}: {e}", build_path.display()),
        )
    })?;
    parse_xml(&xml, game_data)
}

/// Parses a build without the passive nodes that a load of it unallocates.
fn parse_xml(xml: &str, game_data: &GameData) -> Result<BuildDocument, Failure> {
    let mut doc = BuildDocument::parse(xml).map_err(|e| (FailureStage::Parse, e.to_string()))?;
    convert_legacy_formats(&mut doc, game_data);
    drop_disconnected_nodes(&mut doc, game_data);
    Ok(doc)
}

fn evaluate_doc(doc: &BuildDocument, game_data: &GameData) -> Result<UnifiedCalcOutput, Failure> {
    evaluate_build(doc, game_data).map_err(|e| (FailureStage::Calc, e.to_string()))
}

/// Calculates a build file without the passive nodes that a load of the file unallocates.
pub(crate) fn evaluate_xml(xml: &str, game_data: &GameData) -> Result<UnifiedCalcOutput, Failure> {
    evaluate_doc(&parse_xml(xml, game_data)?, game_data)
}

/// Returns the golden stat value of one key.
pub(crate) fn stat_value(output: &UnifiedCalcOutput, key: &str) -> Option<StatValue> {
    let text = output.strings.get(key).cloned().map(StatValue::Text);
    text.or_else(|| output.flags.get(key).copied().map(StatValue::Bool))
        .or_else(|| output.stats.get(key).copied().map(StatValue::Number))
}

/// Converts calculated stats to golden stat values. It keeps non-finite numbers.
fn actual_values(output: &UnifiedCalcOutput) -> BTreeMap<String, StatValue> {
    let numbers = output
        .stats
        .iter()
        .map(|(k, v)| (k.clone(), StatValue::Number(*v)));
    let flags = output
        .flags
        .iter()
        .map(|(k, v)| (k.clone(), StatValue::Bool(*v)));
    let strings = output
        .strings
        .iter()
        .map(|(k, v)| (k.clone(), StatValue::Text(v.clone())));
    numbers.chain(flags).chain(strings).collect()
}

/// Returns `true` when both values are identical, not only within tolerance.
fn is_exact(expected: &StatValue, actual: &StatValue) -> bool {
    match (expected, actual) {
        (StatValue::Number(e), StatValue::Number(a)) => (e - a).abs() <= 0.0,
        _ => expected == actual,
    }
}

fn compare_output(
    golden: &GoldenSnapshot,
    actual: &BTreeMap<String, StatValue>,
    warnings: usize,
    client_keys: &BTreeSet<String>,
) -> BuildTally {
    let report = compare_snapshot(golden, actual);
    let mismatched_keys: BTreeSet<&str> =
        report.mismatches.iter().map(|m| m.key.as_str()).collect();
    let mut keys = BTreeMap::new();
    let mut exact = 0;
    for (key, expected) in &golden.output {
        let tally = keys.entry(key.clone()).or_insert_with(KeyTally::default);
        let mismatched = mismatched_keys.contains(key.as_str());
        tally.client_data = mismatched && client_keys.contains(key);
        let Some(value) = actual.get(key) else {
            continue;
        };
        tally.emitted = true;
        tally.matched = !mismatched;
        exact += usize::from(!mismatched && is_exact(expected, value));
    }
    let (client_data, mismatches): (Vec<_>, Vec<_>) = report
        .mismatches
        .iter()
        .partition(|m| client_keys.contains(&m.key));
    let unimplemented = mismatches
        .iter()
        .filter(|m| m.kind == MismatchKind::Missing)
        .count();
    BuildTally {
        golden_keys: report.total_keys,
        exact,
        within_tolerance: report.matched_keys - exact,
        mismatched: mismatches.len() - unimplemented,
        unimplemented,
        client_data: client_data.len(),
        extra: actual
            .keys()
            .filter(|k| !golden.output.contains_key(*k))
            .count(),
        warnings,
        keys,
    }
}
