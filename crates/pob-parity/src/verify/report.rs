//! Report types and aggregation for [`verify_corpus`](super::verify_corpus).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::build_export::BuildExportReport;
use crate::ledger::{self, Entries, Failures, KeyCounts, LedgerReport, OutputKeyReport};
use crate::matrix::MatrixReport;

/// Stats listed in the per-key accuracy table.
pub(super) const CORE_KEYS: [&str; 22] = [
    "Str",
    "Dex",
    "Int",
    "Life",
    "Mana",
    "Spirit",
    "EnergyShield",
    "Armour",
    "Evasion",
    "FireResist",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "BlockChance",
    "MovementSpeedMod",
    "Speed",
    "CritChance",
    "CritMultiplier",
    "HitChance",
    "AccuracyHitChance",
    "AverageDamage",
    "TotalDPS",
];

/// Number of keys in [`GameVerifyReport::top_mismatches`].
const TOP_MISMATCH_COUNT: usize = 20;

/// Step of the pipeline that stopped a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureStage {
    /// The golden snapshot is missing or invalid.
    Golden,
    /// The build XML cannot be read or parsed.
    Parse,
    /// The calculation engine rejected the build.
    Calc,
    /// The build lost or changed data when it was loaded and saved.
    RoundTrip,
    /// The calculation of the shown build, which records the breakdowns, gives other values.
    ShownBuild,
}

/// A build that could not be compared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildFailure {
    /// Build identifier.
    pub build_id: String,
    /// Step that failed.
    pub stage: FailureStage,
    /// Error message.
    pub message: String,
}

/// Outcome of one golden key for one build.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct KeyTally {
    /// The engine produced the key.
    pub(super) emitted: bool,
    /// The produced value matches within tolerance.
    pub(super) matched: bool,
    /// The key differs, and a client data entry excuses it in every comparison.
    pub(super) client_data: bool,
}

/// Comparison counts of one build.
#[derive(Debug)]
pub(super) struct BuildTally {
    pub(super) golden_keys: usize,
    pub(super) exact: usize,
    pub(super) within_tolerance: usize,
    pub(super) mismatched: usize,
    pub(super) unimplemented: usize,
    pub(super) client_data: usize,
    pub(super) extra: usize,
    pub(super) warnings: usize,
    pub(super) keys: BTreeMap<String, KeyTally>,
}

/// Outcomes of all checks on one evaluated build.
#[derive(Debug)]
pub(super) struct BuildOutcome {
    pub(super) tally: BuildTally,
    /// Hard failures from self load-and-save or upstream save checks
    /// (`Parse`, `Calc`, `RoundTrip`).
    pub(super) hard_failures: Vec<super::Failure>,
    /// Genuine XML-comparison difference against the upstream save, if any.
    pub(super) upstream_save_diff: Option<String>,
}

/// Comparison counts of one evaluated build.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildVerify {
    /// Build identifier.
    pub build_id: String,
    /// Keys in the golden snapshot.
    pub golden_keys: usize,
    /// Emitted golden keys with an identical value.
    pub exact_keys: usize,
    /// Emitted golden keys that differ but stay within tolerance.
    pub within_tolerance_keys: usize,
    /// Emitted golden keys that differ beyond tolerance.
    pub mismatched_keys: usize,
    /// Golden keys the engine does not emit.
    pub unimplemented_keys: usize,
    /// Golden keys that differ or are missing, and that a client data entry excuses in every
    /// comparison. The other counts do not have them.
    #[serde(default)]
    pub client_data_keys: usize,
    /// Emitted keys that the golden snapshot does not have.
    pub extra_keys: usize,
    /// Number of calculation warnings.
    pub warnings: usize,
    /// Emitted matching golden keys divided by golden keys.
    pub coverage: f64,
}

/// Accuracy of one core stat across the builds of a game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyAccuracy {
    /// Stat name.
    pub key: String,
    /// Builds whose golden snapshot has the stat.
    pub golden_builds: usize,
    /// Of these, builds where the engine emits the stat.
    pub emitted_builds: usize,
    /// Of these, builds where the value matches.
    pub matched_builds: usize,
}

/// Number of builds in which an emitted key has a wrong value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyMismatchCount {
    /// Stat name.
    pub key: String,
    /// Builds with a wrong value.
    pub builds: usize,
}

/// Part of the parity corpus that a report covers.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorpusKind {
    /// Real builds, in `<corpus>/<game>`.
    #[default]
    Real,
    /// Generated builds, in `<corpus>/synthetic/<game>`.
    Synthetic,
}

/// Verification result of one game and one part of the corpus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameVerifyReport {
    /// Game.
    pub game: Game,
    /// Part of the corpus.
    #[serde(default)]
    pub corpus: CorpusKind,
    /// Builds found in the corpus.
    pub build_count: usize,
    /// Builds that were calculated and compared.
    pub evaluated_builds: usize,
    /// Builds with an unreadable golden snapshot.
    pub golden_failures: usize,
    /// Builds that failed to parse.
    pub parse_failures: usize,
    /// Builds that failed to calculate.
    pub calc_failures: usize,
    /// Builds that lost or changed data when they were loaded and saved.
    pub round_trip_failures: usize,
    /// Builds whose shown calculation gives other values.
    #[serde(default)]
    pub shown_build_failures: usize,
    /// Sum of golden keys of the evaluated builds.
    pub golden_keys: usize,
    /// Sum of identical emitted golden keys.
    pub exact_keys: usize,
    /// Sum of emitted golden keys within tolerance but not identical.
    pub within_tolerance_keys: usize,
    /// Sum of emitted golden keys beyond tolerance.
    pub mismatched_keys: usize,
    /// Sum of golden keys the engine does not emit.
    pub unimplemented_keys: usize,
    /// Builds that differ on each output key that a client data entry excuses in every comparison.
    /// The other counts do not have these keys.
    #[serde(default)]
    pub client_data: BTreeMap<String, usize>,
    /// Sum of emitted keys that the golden snapshots do not have.
    pub extra_keys: usize,
    /// Mean per-build share of golden keys that are emitted and match. Failed builds count as 0.
    pub mean_coverage: f64,
    /// Accuracy of the core stats.
    pub key_accuracy: Vec<KeyAccuracy>,
    /// Emitted keys with wrong values, most frequent first.
    pub top_mismatches: Vec<KeyMismatchCount>,
    /// Failed builds.
    pub failures: Vec<BuildFailure>,
    /// Evaluated builds in name order.
    pub builds: Vec<BuildVerify>,
    /// Builds whose save differs from the upstream save, keyed by build ID.
    #[serde(default)]
    pub saved_mismatches: BTreeMap<String, String>,
    /// Difference to the build and saved ledgers of this section.
    #[serde(default)]
    pub ledger: LedgerReport,
    #[serde(skip)]
    key_tally: BTreeMap<String, KeyAccuracy>,
    #[serde(skip)]
    mismatch_tally: BTreeMap<String, usize>,
    /// Golden keys that differ or are missing, by build ID, without the keys in `client_data`.
    #[serde(skip)]
    differing_keys: BTreeMap<String, BTreeSet<String>>,
}

impl GameVerifyReport {
    pub(super) fn new(game: Game, corpus: CorpusKind) -> Self {
        Self {
            game,
            corpus,
            build_count: 0,
            evaluated_builds: 0,
            golden_failures: 0,
            parse_failures: 0,
            calc_failures: 0,
            round_trip_failures: 0,
            shown_build_failures: 0,
            golden_keys: 0,
            exact_keys: 0,
            within_tolerance_keys: 0,
            mismatched_keys: 0,
            unimplemented_keys: 0,
            client_data: KeyCounts::new(),
            extra_keys: 0,
            mean_coverage: 0.0,
            key_accuracy: Vec::new(),
            top_mismatches: Vec::new(),
            failures: Vec::new(),
            builds: Vec::new(),
            saved_mismatches: BTreeMap::new(),
            ledger: LedgerReport::default(),
            key_tally: BTreeMap::new(),
            mismatch_tally: BTreeMap::new(),
            differing_keys: BTreeMap::new(),
        }
    }

    fn record_failure(&mut self, build_id: String, (stage, message): (FailureStage, String)) {
        match stage {
            FailureStage::Golden => self.golden_failures += 1,
            FailureStage::Parse => self.parse_failures += 1,
            FailureStage::Calc => self.calc_failures += 1,
            FailureStage::RoundTrip => self.round_trip_failures += 1,
            FailureStage::ShownBuild => self.shown_build_failures += 1,
        }
        self.failures.push(BuildFailure {
            build_id,
            stage,
            message,
        });
    }

    pub(super) fn add_failure(&mut self, build_id: String, failure: (FailureStage, String)) {
        self.build_count += 1;
        self.record_failure(build_id, failure);
    }

    pub(super) fn add_build(&mut self, build_id: String, outcome: &BuildOutcome) {
        let tally = &outcome.tally;
        self.build_count += 1;
        self.evaluated_builds += 1;
        self.golden_keys += tally.golden_keys;
        self.exact_keys += tally.exact;
        self.within_tolerance_keys += tally.within_tolerance;
        self.mismatched_keys += tally.mismatched;
        self.unimplemented_keys += tally.unimplemented;
        self.extra_keys += tally.extra;
        for (key, key_outcome) in &tally.keys {
            let entry = self
                .key_tally
                .entry(key.clone())
                .or_insert_with(|| KeyAccuracy {
                    key: key.clone(),
                    golden_builds: 0,
                    emitted_builds: 0,
                    matched_builds: 0,
                });
            entry.golden_builds += 1;
            entry.emitted_builds += usize::from(key_outcome.emitted);
            entry.matched_builds += usize::from(key_outcome.matched);
            if key_outcome.client_data {
                *self.client_data.entry(key.clone()).or_insert(0) += 1;
            } else if key_outcome.emitted && !key_outcome.matched {
                *self.mismatch_tally.entry(key.clone()).or_insert(0) += 1;
            }
        }
        let differing: BTreeSet<String> = tally
            .keys
            .iter()
            .filter(|(_, key)| !key.matched && !key.client_data)
            .map(|(key, _)| key.clone())
            .collect();
        if !differing.is_empty() {
            self.differing_keys.insert(build_id.clone(), differing);
        }
        let matched = tally.exact + tally.within_tolerance;
        self.builds.push(BuildVerify {
            build_id: build_id.clone(),
            golden_keys: tally.golden_keys,
            exact_keys: tally.exact,
            within_tolerance_keys: tally.within_tolerance,
            mismatched_keys: tally.mismatched,
            unimplemented_keys: tally.unimplemented,
            client_data_keys: tally.client_data,
            extra_keys: tally.extra,
            warnings: tally.warnings,
            coverage: ratio(matched, tally.golden_keys),
        });
        for failure in &outcome.hard_failures {
            self.record_failure(build_id.clone(), failure.clone());
        }
        if let Some(detail) = &outcome.upstream_save_diff {
            self.saved_mismatches.insert(build_id, detail.clone());
        }
    }

    /// Computes the derived tables after all builds are added.
    pub(super) fn finish(&mut self, ledger_entries: &Entries) {
        let sum: f64 = self.builds.iter().map(|b| b.coverage).sum();
        self.mean_coverage = ratio_f(sum, self.build_count - self.golden_failures);
        self.key_accuracy = CORE_KEYS
            .iter()
            .filter_map(|key| self.key_tally.get(*key).cloned())
            .collect();
        let mut top: Vec<KeyMismatchCount> = self
            .mismatch_tally
            .iter()
            .map(|(key, &builds)| KeyMismatchCount {
                key: key.clone(),
                builds,
            })
            .collect();
        top.sort_by(|a, b| b.builds.cmp(&a.builds).then_with(|| a.key.cmp(&b.key)));
        top.truncate(TOP_MISMATCH_COUNT);
        self.top_mismatches = top;
        self.ledger = ledger::compare(&self.failures(), ledger_entries);
    }

    /// Ledger IDs of builds that failed their golden comparison, with the keys that differ, and of
    /// builds that differed from the upstream save.
    #[must_use]
    pub(crate) fn failures(&self) -> Failures {
        let golden = self.differing_keys.iter().map(|(build_id, keys)| {
            let id = ledger::build_entry_id(self.game, self.corpus, build_id);
            (id, keys.clone())
        });
        // The save comparison has no output keys.
        let saved = self.saved_mismatches.keys().map(|id| {
            (
                ledger::saved_entry_id(self.game, self.corpus, id),
                BTreeSet::new(),
            )
        });
        golden.chain(saved).collect()
    }

    /// Number of builds that passed their golden comparison, self load-and-save check, and
    /// upstream save check.
    #[must_use]
    pub fn passed_builds(&self) -> usize {
        let failed: BTreeSet<&str> = self.failures.iter().map(|f| f.build_id.as_str()).collect();
        self.builds
            .iter()
            .filter(|b| {
                b.mismatched_keys == 0
                    && b.unimplemented_keys == 0
                    && !self.saved_mismatches.contains_key(&b.build_id)
                    && !failed.contains(b.build_id.as_str())
            })
            .count()
    }

    /// Failure message or mismatch summary for a ledger build or saved ID in this section.
    #[must_use]
    pub(crate) fn failure_detail(&self, ledger_id: &str) -> Option<String> {
        for (build_id, detail) in &self.saved_mismatches {
            if ledger::saved_entry_id(self.game, self.corpus, build_id) == ledger_id {
                return Some(detail.clone());
            }
        }
        for build in &self.builds {
            if ledger::build_entry_id(self.game, self.corpus, &build.build_id) == ledger_id {
                let (differ, missing) = (build.mismatched_keys, build.unimplemented_keys);
                if differ + missing > 0 {
                    return Some(format!("{differ} values differ, {missing} missing"));
                }
            }
        }
        None
    }

    /// Returns `true` when any build failed to load its golden, parse, calculate, round-trip, or
    /// give the same values in its shown calculation.
    #[must_use]
    pub const fn has_hard_failures(&self) -> bool {
        self.golden_failures > 0
            || self.parse_failures > 0
            || self.calc_failures > 0
            || self.round_trip_failures > 0
            || self.shown_build_failures > 0
    }

    /// Section name: the game, with `-synthetic` for generated builds.
    #[must_use]
    pub fn label(&self) -> String {
        match self.corpus {
            CorpusKind::Real => self.game.to_string(),
            CorpusKind::Synthetic => format!("{}-synthetic", self.game),
        }
    }

    /// Returns `true` when no build had a hard failure and the ledger has exactly the builds whose
    /// golden output or upstream save differs.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        !self.has_hard_failures() && self.ledger.is_clean()
    }
}

/// Verification result of all selected games.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerifyReport {
    /// One report per game and corpus part: real builds first, then synthetic builds.
    pub games: Vec<GameVerifyReport>,
    /// One effect matrix report per game.
    pub matrix: Vec<MatrixReport>,
    /// The build planner files of the `PoE` 2 builds.
    pub build_export: BuildExportReport,
    /// The output keys that follow the game client in every comparison of a game.
    #[serde(default)]
    pub output_keys: OutputKeyReport,
}

impl VerifyReport {
    pub(super) const fn new(
        games: Vec<GameVerifyReport>,
        matrix: Vec<MatrixReport>,
        build_export: BuildExportReport,
        output_keys: OutputKeyReport,
    ) -> Self {
        Self {
            games,
            matrix,
            build_export,
            output_keys,
        }
    }

    /// Returns `true` when every build has a matching golden snapshot, the ledger has exactly the
    /// matrix cases that fail and the output keys that follow the client, and every build planner
    /// file is that of upstream.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.games.iter().all(GameVerifyReport::is_clean)
            && self.matrix.iter().all(MatrixReport::is_clean)
            && self.build_export.is_clean()
            && self.output_keys.ledger.is_clean()
    }

    /// Returns the mean coverage in percent over all builds of all games.
    #[must_use]
    pub fn mean_coverage_percent(&self) -> f64 {
        let sum: f64 = self
            .games
            .iter()
            .flat_map(|game| &game.builds)
            .map(|build| build.coverage)
            .sum();
        let scored: usize = self
            .games
            .iter()
            .map(|game| game.build_count - game.golden_failures)
            .sum();
        100.0 * ratio_f(sum, scored)
    }
}

/// Converts a count to `f64`. Counts here stay far below `u32::MAX`.
pub(super) fn count_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// Returns `part / whole`, or `0.0` when `whole` is zero.
pub(super) fn ratio(part: usize, whole: usize) -> f64 {
    ratio_f(count_f64(part), whole)
}

fn ratio_f(part: f64, whole: usize) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part / count_f64(whole)
    }
}
