//! Differential parity verification against golden Lua `PoB` 1 and `PoB` 2 snapshots.

pub mod bench;
pub mod build_export;
pub mod check;
pub mod cli;
pub mod diff;
pub mod ledger;
pub mod matrix;
mod parallel;
pub mod patch_report;
pub mod snapshot;
pub mod synthetic;
pub mod verify;

pub use diff::{
    BuildParityReport, MismatchKind, ParityScorecard, StatMismatch, build_scorecard,
    compare_snapshot, numbers_match,
};
pub use snapshot::{GoldenSnapshot, StatValue};
