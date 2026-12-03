//! State that survives restarts: saved builds and settings.

pub(crate) mod saved_builds;
pub(crate) mod settings;

#[cfg(test)]
mod settings_tests;
