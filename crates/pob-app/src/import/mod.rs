//! Build import from XML, share codes, and links to build sites.

mod build_link;
mod build_sites;
mod import_link;
mod legacy_config;
mod legacy_formats;
mod legacy_items;
#[cfg(test)]
mod legacy_items_tests;
mod protocol_link;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_core::codec::decode_share_code;
use pob_poe2::calc::tree_anchors;
use serde::{Deserialize, Serialize};

use crate::evaluate::{evaluate_with_auto_level, sync_granted_groups};
use crate::state::drop_unconnected_nodes;
use crate::{AppError, GameBundle, UnifiedCalcOutput};

pub use build_link::{BuildLink, find_build_link, is_build_site_url};
pub use import_link::ImportTarget;
pub(crate) use import_link::set_import_link;
pub use legacy_formats::convert_legacy_formats;
pub(crate) use legacy_formats::is_url_only;
pub(crate) use legacy_items::current_item_text;

/// Identifying metadata of an imported build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildSummary {
    /// Game of the build.
    pub game: Game,
    /// Class name.
    pub class_name: Option<String>,
    /// Ascendancy name.
    pub ascend_class_name: Option<String>,
    /// Character level.
    pub level: u32,
    /// Upstream target version, for example `3_0`.
    pub target_version: Option<String>,
}

impl BuildSummary {
    /// Reads the summary from a parsed build.
    #[must_use]
    pub fn from_document(doc: &BuildDocument) -> Self {
        Self {
            game: doc.game,
            class_name: doc.meta.class_name.clone(),
            ascend_class_name: doc.meta.ascend_class_name.clone(),
            level: doc.meta.level,
            target_version: doc.meta.target_version.clone(),
        }
    }
}

/// Parses build XML, or a `PoB` share code when the text does not start with `<`.
///
/// # Errors
///
/// Returns [`AppError::ShareCode`] if a share code cannot be decoded, and
/// [`AppError::BuildXml`] if the XML is not a valid build.
pub fn import_build_input(input: &str) -> Result<BuildDocument, AppError> {
    let trimmed = input.trim();
    if trimmed.starts_with('<') {
        return Ok(BuildDocument::parse(trimmed)?);
    }
    let xml = decode_share_code(trimmed).map_err(AppError::ShareCode)?;
    Ok(BuildDocument::parse(&xml)?)
}

/// Gives an imported build the changes that upstream makes when it loads and calculates it: specs
/// in the current format, no passive nodes without a path to a start, the socket
/// groups of its granted skills, and the level that its passive points need. Returns the
/// calculation of the build.
///
/// # Errors
///
/// Returns an error if the bundle is of another game or the calculation fails.
pub fn settle_imported_build(
    doc: &mut BuildDocument,
    bundle: &GameBundle,
) -> Result<UnifiedCalcOutput, AppError> {
    convert_legacy_formats(doc, bundle);
    drop_unconnected_passives(doc, bundle);
    sync_granted_groups(doc, bundle)?;
    evaluate_with_auto_level(doc, bundle)
}

/// Unallocates the nodes of each `PoE` 2 spec that have no path to a start and that no radius
/// effect holds, as upstream does when it loads a build. A spec of a tree that the bundle does not
/// have stays as it is. A `PoE` 1 build stays as it is.
pub fn drop_unconnected_passives(doc: &mut BuildDocument, bundle: &GameBundle) {
    if doc.game != Game::Poe2 {
        return;
    }
    let anchors: Vec<_> = doc
        .specs
        .iter()
        .map(|spec| {
            let tree = bundle.tree_for_version(spec.tree_version.as_deref()).ok()?;
            Some((tree, tree_anchors(doc, spec, tree, &bundle.data)))
        })
        .collect();
    for (spec, anchors) in doc.specs.iter_mut().zip(anchors) {
        if let Some((tree, anchors)) = anchors {
            drop_unconnected_nodes(spec, tree, &anchors);
        }
    }
}
