//! Unified application facade for switching seamlessly between `PoE` 1 and `PoE` 2.

mod bundle;
mod element;
mod error;
mod evaluate;
mod export;
mod import;
mod state;

pub use bundle::GameBundle;
pub use error::AppError;
pub use evaluate::{NodeDiffPreview, StatDelta, UnifiedCalcOutput, evaluate_build};
pub use import::{BuildSummary, import_build_input};
pub use state::{AppState, AppStatus, BuildImport};

#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workbench_edit_tests;
