//! The socket groups that the items, the passives, and the custom modifiers of a build grant.
//! Upstream adds and removes them in the build when it calculates it, so the Skills tab, the main
//! skill selectors, the saved file, and the calculation have the same groups.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstants;

use super::resolve_eval_tree;
use crate::{AppError, GameBundle};

/// Gives `doc` the socket groups that the engine of its game calculates with. Returns whether
/// `doc` changed.
///
/// # Errors
///
/// Returns an error if the bundle is of another game, or the engine cannot set up the build.
pub(crate) fn sync_granted_groups(
    doc: &mut BuildDocument,
    bundle: &GameBundle,
) -> Result<bool, AppError> {
    let tree = resolve_eval_tree(doc, bundle)?;
    let data = &bundle.data;
    let synced = match &bundle.constants {
        GameConstants::Poe1(constants) => {
            let game = pob_poe1::calc::Poe1GameData {
                tree,
                data,
                constants,
            };
            pob_poe1::calc::with_granted_groups(doc, &game)
                .map_err(|err| AppError::Calc(err.to_string()))?
        }
        GameConstants::Poe2(constants) => {
            let game = pob_poe2::calc::Poe2GameData {
                tree,
                data,
                constants,
                conquest_source: None,
            };
            pob_poe2::calc::with_granted_groups(doc, &game)
        }
    };
    let Some(synced) = synced else {
        return Ok(false);
    };
    *doc = synced;
    Ok(true)
}
