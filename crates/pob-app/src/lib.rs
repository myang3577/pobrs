//! Unified application facade for switching seamlessly between `PoE` 1 and `PoE` 2.

mod bundle;
mod error;
mod evaluate;
mod import;
mod state;

pub use bundle::GameBundle;
pub use error::AppError;
pub use evaluate::{UnifiedCalcOutput, evaluate_build};
pub use import::{BuildSummary, import_build_input};
pub use state::{AppState, AppStatus, BuildImport};

#[cfg(test)]
mod tests;
