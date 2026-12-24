//! Build import from XML, share codes, and links to build sites.

mod build_link;
mod build_sites;
mod game_version;
mod import_link;
mod input_check;
mod input_game;
mod legacy_config;
mod legacy_formats;
mod legacy_items;
#[cfg(test)]
mod legacy_items_tests;
mod mobalytics;
mod protocol_link;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_core::codec::decode_share_code;

use crate::build_state::drop_disconnected_nodes;
use crate::evaluate::{evaluate_with_auto_level, sync_granted_groups};
use crate::{BuildError, GameData, SetKind, UnifiedCalcOutput};

pub use build_link::{BuildLink, BuildLinkSource, find_build_link, is_build_site_url};
pub use game_version::OldVersion;
pub(crate) use game_version::{live_target_version, settle_target_version};
pub(crate) use import_link::set_import_link;
pub use input_check::{BuildInputKind, check_build_input};
pub use input_game::build_input_game;
pub use legacy_formats::convert_legacy_formats;
pub(crate) use legacy_formats::is_url_only;
pub(crate) use legacy_items::current_item_text;
pub use mobalytics::MobalyticsPage;

/// Identifying metadata of an imported build.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// A build that import text holds.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildInput {
    /// The build.
    pub doc: BuildDocument,
    /// What the import could not take from the text.
    pub warnings: Vec<ImportWarning>,
}

/// Something that an import could not take from the text of a build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportWarning {
    /// The part of the build that misses it.
    pub part: SetKind,
    /// The text for the user.
    pub text: String,
}

/// Parses build XML, or a `PoB` share code when the text does not start with `<`.
///
/// # Errors
///
/// Returns [`BuildError::ShareCode`] if a share code cannot be decoded, and
/// [`BuildError::BuildXml`] if the XML is not a valid build.
pub fn import_build_input(input: &str) -> Result<BuildDocument, BuildError> {
    let trimmed = input.trim();
    if trimmed.starts_with('<') {
        return Ok(BuildDocument::parse(trimmed)?);
    }
    let xml = decode_share_code(trimmed).map_err(BuildError::ShareCode)?;
    Ok(BuildDocument::parse(&xml)?)
}

/// Gives an imported build the changes that upstream makes when it loads and calculates it: specs
/// in the current format, no passive nodes without a path to a start node, the socket groups of its
/// granted skills, and the level that its passive points need. Returns the
/// calculation of the build.
///
/// # Errors
///
/// Returns an error if the data belongs to another game or the calculation fails.
pub fn settle_imported_build(
    doc: &mut BuildDocument,
    game_data: &GameData,
) -> Result<UnifiedCalcOutput, BuildError> {
    convert_legacy_formats(doc, game_data);
    drop_disconnected_nodes(doc, game_data);
    sync_granted_groups(doc, game_data)?;
    evaluate_with_auto_level(doc, game_data)
}
