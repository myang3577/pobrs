//! The game version of a build (upstream `targetVersion`) and its conversion when a build of
//! another version opens, as upstream `buildMode:Init` does.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::default_tree_version;

use crate::BuildError;
use crate::game_data::tree_versions::tree_version_label;

/// The game version of new builds and of converted builds (upstream `liveTargetVersion`).
#[must_use]
pub(crate) const fn live_target_version(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "3_0",
        Game::Poe2 => "0_1",
    }
}

/// The game version of a build without `targetVersion` (upstream `legacyTargetVersion`).
const fn legacy_target_version(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "2_6",
        Game::Poe2 => "0_0",
    }
}

/// What opening a build for another game version than the live one does (upstream
/// `buildMode:Init` `convertBuild`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldVersion {
    /// The open fails with [`BuildError::OldGameVersion`], so that the caller can ask the user.
    Ask,
    /// The build opens with the live game version.
    Convert,
}

/// Gives `doc` the live game version. With [`OldVersion::Ask`], a build of another version fails
/// and stays unchanged.
pub(crate) fn settle_target_version(
    doc: &mut BuildDocument,
    old: OldVersion,
) -> Result<(), BuildError> {
    let live = live_target_version(doc.game);
    let version = doc
        .meta
        .target_version
        .as_deref()
        .unwrap_or_else(|| legacy_target_version(doc.game));
    if version == live {
        return Ok(());
    }
    match old {
        OldVersion::Ask => Err(BuildError::OldGameVersion {
            convert_to: tree_version_label(default_tree_version(doc.game)),
        }),
        OldVersion::Convert => {
            doc.meta.target_version = Some(live.to_owned());
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_core::build_xml::BuildDocument;

    use super::{OldVersion, settle_target_version};
    use crate::{BuildError, BuildState, ImportTarget};

    fn build(root: &str, target_version: &str) -> Result<BuildDocument, BuildError> {
        Ok(BuildDocument::parse(&format!(
            "<{root}><Build level=\"1\" {target_version} className=\"Witch\"/></{root}>"
        ))?)
    }

    #[test]
    fn a_build_of_the_live_version_opens_as_it_is() -> Result<(), BuildError> {
        for (root, live) in [("PathOfBuilding", "3_0"), ("PathOfBuilding2", "0_1")] {
            let mut doc = build(root, &format!("targetVersion=\"{live}\""))?;
            settle_target_version(&mut doc, OldVersion::Ask)?;
            assert_eq!(doc.meta.target_version.as_deref(), Some(live));
        }
        Ok(())
    }

    #[test]
    fn a_build_before_the_live_version_asks_to_convert_to_the_target_tree() -> Result<(), BuildError>
    {
        for (root, version, game, convert_to) in [
            (
                "PathOfBuilding",
                "targetVersion=\"2_6\"",
                Game::Poe1,
                "3.30",
            ),
            ("PathOfBuilding", "", Game::Poe1, "3.30"),
            ("PathOfBuilding2", "", Game::Poe2, "1.0"),
        ] {
            let mut doc = build(root, version)?;
            assert_eq!(doc.game, game);
            let before = doc.meta.target_version.clone();
            assert!(matches!(
                settle_target_version(&mut doc, OldVersion::Ask),
                Err(BuildError::OldGameVersion { convert_to: label }) if label == convert_to
            ));
            assert_eq!(doc.meta.target_version, before);
        }
        Ok(())
    }

    #[test]
    fn a_conversion_gives_the_live_version() -> Result<(), BuildError> {
        for (root, version, live) in [
            ("PathOfBuilding", "targetVersion=\"2_6\"", "3_0"),
            ("PathOfBuilding", "", "3_0"),
            ("PathOfBuilding2", "", "0_1"),
        ] {
            let mut doc = build(root, version)?;
            settle_target_version(&mut doc, OldVersion::Convert)?;
            assert_eq!(doc.meta.target_version.as_deref(), Some(live));
        }
        Ok(())
    }

    #[test]
    fn an_old_build_replaces_the_active_build_only_when_converted() -> Result<(), BuildError> {
        const OLD: &str = r#"<PathOfBuilding><Build level="7" targetVersion="2_6" className="Witch"/></PathOfBuilding>"#;
        let mut state = BuildState::new();
        state.import_build(
            "<PathOfBuilding><Build level=\"3\" className=\"Ranger\"/></PathOfBuilding>",
        )?;
        assert!(matches!(
            state.import_build_to(OLD, ImportTarget::New, None, OldVersion::Ask),
            Err(BuildError::OldGameVersion { .. })
        ));
        let active = state.active_build().ok_or(BuildError::NoActiveBuild)?;
        assert_eq!(active.meta.level, 3);

        state.import_build_to(OLD, ImportTarget::New, None, OldVersion::Convert)?;
        let active = state.active_build().ok_or(BuildError::NoActiveBuild)?;
        assert_eq!(active.meta.level, 7);
        assert_eq!(active.meta.target_version.as_deref(), Some("3_0"));
        // Upstream converts on load, so the converted build has no unsaved changes.
        assert!(!state.is_dirty());
        Ok(())
    }
}
