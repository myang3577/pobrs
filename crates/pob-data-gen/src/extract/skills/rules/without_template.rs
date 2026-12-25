//! The client gems that have no skill template on purpose
//! (`data-src/<game>/skills/without_template.toml`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;

use super::read_rule_file;

const FILE: &str = "skills/without_template.toml";

/// The names of the gems by the ID of their gem effect.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::extract::skills) struct WithoutTemplate {
    gems: BTreeMap<String, String>,
}

impl WithoutTemplate {
    pub(in crate::extract::skills) fn read(data_src: &Path, game: Game) -> Result<Self, String> {
        read_rule_file(data_src, game, FILE, Self::parse)
    }

    pub(in crate::extract::skills) fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|err| err.to_string())
    }

    /// Checks the list against the client gems that no template exports. A new gem of a client
    /// patch would otherwise be missing from the data without an error.
    ///
    /// # Errors
    ///
    /// Returns an error that lists the gems that the list does not have, and the listed gems that
    /// have a template or that the client does not have.
    pub(in crate::extract::skills) fn check(
        &self,
        client: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let lines = |title: &str, from: &BTreeMap<String, String>, not_in: &BTreeMap<_, _>| {
            let mut out = String::new();
            for (id, name) in from.iter().filter(|(id, _)| !not_in.contains_key(*id)) {
                let _ = write!(out, "\n  {id} = {name:?}");
            }
            if !out.is_empty() {
                out.insert_str(0, title);
            }
            out
        };
        let new = lines(
            "\ngems without a skill template (add a #skill, or list them):",
            client,
            &self.gems,
        );
        let stale = lines(
            "\nlisted gems that have a template or are not in the client (remove them):",
            &self.gems,
            client,
        );
        if new.is_empty() && stale.is_empty() {
            return Ok(());
        }
        Err(format!("{FILE} does not match the client:{new}{stale}"))
    }
}
