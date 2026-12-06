//! State that survives restarts: saved builds, settings, and build files.

pub(crate) mod build_files;
pub(crate) mod close_guard;
pub(crate) mod saved_builds;
pub(crate) mod settings;

#[cfg(test)]
mod saved_builds_tests;
#[cfg(test)]
mod settings_tests;
