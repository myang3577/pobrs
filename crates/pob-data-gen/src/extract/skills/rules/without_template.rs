//! The client gems that have no skill template on purpose
//! (`data-src/<game>/skills/without_template.toml`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;

use super::read_rule_file;

const FILE: &str = "skills/without_template.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::extract::skills) struct WithoutTemplate {
    /// The names of the gems by the ID of their gem effect.
    gems: BTreeMap<String, String>,
    /// The names of the gems by the ID of their additional granted skill.
    additional_skills: BTreeMap<String, String>,
}

impl WithoutTemplate {
    pub(in crate::extract::skills) fn read(data_src: &Path, game: Game) -> Result<Self, String> {
        read_rule_file(data_src, game, FILE, Self::parse)
    }

    pub(in crate::extract::skills) fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|err| err.to_string())
    }

    /// Checks the lists against the client gems and the additional skills of the exported gems
    /// that no template exports. A new gem or skill of a client patch would otherwise be missing
    /// from the data without an error.
    ///
    /// # Errors
    ///
    /// Returns an error that lists the entries that the lists do not have, and the listed entries
    /// that have a template or that the client does not have.
    pub(in crate::extract::skills) fn check(
        &self,
        gems: &BTreeMap<String, String>,
        additional_skills: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let differences = [
            differences("gems", &self.gems, gems),
            differences(
                "additional_skills",
                &self.additional_skills,
                additional_skills,
            ),
        ]
        .concat();
        if differences.is_empty() {
            return Ok(());
        }
        Err(format!("{FILE} does not match the client:{differences}"))
    }
}

fn differences(
    table: &str,
    listed: &BTreeMap<String, String>,
    client: &BTreeMap<String, String>,
) -> String {
    let lines = |title: &str, from: &BTreeMap<String, String>, not_in: &BTreeMap<_, _>| {
        let mut out = String::new();
        for (id, name) in from.iter().filter(|(id, _)| !not_in.contains_key(*id)) {
            let _ = write!(out, "\n  {id} = {name:?}");
        }
        if !out.is_empty() {
            out.insert_str(0, &format!("\n[{table}] {title}:"));
        }
        out
    };
    let new = lines(
        "entries without a skill template (add a #skill, or list them)",
        client,
        listed,
    );
    let stale = lines(
        "listed entries that have a template or are not in the client (remove them)",
        listed,
        client,
    );
    new + &stale
}
