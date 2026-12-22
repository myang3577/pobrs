//! The check before a pull request: the parity corpus, and a ledger that only shrinks.

mod branch;
mod summary;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

use pob_core::Game;
use pob_data_gen::extract::pins::game_pin;

use crate::cli::CliOutcome;
use crate::ledger::{self, Entries, EntryKind};
use crate::matrix::list_entries;
use crate::verify::{GameInputs, VerifyOptions, verify_loaded};
use branch::{Branch, Pins};

/// Directory of the ledger in the repository.
const LEDGER: &str = "crates/pob-parity/ledger";

/// Inputs of [`check`].
#[derive(Debug, Clone)]
pub struct CheckOptions {
    /// Root of the `pobrs` checkout.
    pub repository: PathBuf,
    /// Root of the `pobrs-parity` checkout.
    pub corpus: PathBuf,
    /// Directory with the exported game data files.
    pub data: PathBuf,
}

/// Verifies the corpus, and compares the ledger with `origin/main`.
///
/// # Errors
///
/// Returns a message if an input is missing or invalid, or if the game data is not from the pinned
/// upstream commit.
pub fn check(options: &CheckOptions) -> Result<CliOutcome, String> {
    let start = Instant::now();
    let branch = Branch::read(&options.repository)?;
    let verify = VerifyOptions {
        corpus: options.corpus.clone(),
        data: options.data.clone(),
        ledger: options.repository.join(LEDGER),
    };
    let mut entries = Entries::new();
    for game in [Game::Poe1, Game::Poe2] {
        entries.extend(ledger::load(&verify.ledger, game)?);
    }
    let additions = branch.additions(&entries);
    let inputs = GameInputs::load_all(&verify)?;
    for game in &inputs {
        check_data(game, &branch.pins, options)?;
    }
    let report = verify_loaded(&inputs, &verify)?;
    if !report.is_clean() || !additions.disallowed.is_empty() {
        return Ok(CliOutcome {
            text: summary::failure(&report, &additions.disallowed, options),
            success: false,
        });
    }
    let mut text = summary::success(&report, start.elapsed());
    let added = &additions.added;
    if !added.is_empty() {
        text.push_str(&summary::new_entries(added.len()));
        text.push_str(&summary::client_data(&additions.client_data));
        text.push_str(&summary::added_non_matrix(&report, added));
        for game in &inputs {
            let prefix = format!("{}/", game.game_data.game);
            let ids: BTreeSet<String> = added
                .iter()
                .filter(|id| id.starts_with(&prefix) && ledger::entry_kind(id) == EntryKind::Matrix)
                .cloned()
                .collect();
            if !ids.is_empty() {
                let client_keys = ledger::client_output_keys(&entries, game.game_data.game);
                text.push_str(&list_entries(
                    &game.matrix,
                    &ids,
                    &game.game_data,
                    &client_keys,
                ));
            }
        }
    }
    Ok(CliOutcome {
        text,
        success: true,
    })
}

/// Rejects data of another upstream commit. All its differences would look like engine errors.
fn check_data(inputs: &GameInputs, pins: &Pins, options: &CheckOptions) -> Result<(), String> {
    let game = inputs.game_data.game;
    let pin = &game_pin(pins, game)?.commit;
    let commit = &inputs.game_data.data.upstream_commit;
    if commit == pin {
        return Ok(());
    }
    Err(format!(
        "the {game} data in {} is from upstream commit {commit}, but the pin is {pin}: run \
         `task export:data`",
        options.data.display()
    ))
}
