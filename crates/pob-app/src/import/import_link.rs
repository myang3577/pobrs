//! The `importLink` of the `<Import>` element, as upstream `ImportTab:Save` writes it.

use pob_core::build_xml::{BuildDocument, XmlElement};
use serde::Deserialize;

/// Length from which upstream drops an import link. It drops a whole build code stored as a link.
const MAX_IMPORT_LINK_LENGTH: usize = 100;

const IMPORT_ELEMENT: &str = "Import";
const IMPORT_LINK: &str = "importLink";

/// Where an import goes: the "Import to this build" and "Import to a new build" choices of
/// upstream `ImportTab.lua`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportTarget {
    /// Replaces the data of the active build. The build keeps its saved file.
    Active,
    /// Makes a new build without a saved file.
    New,
}

/// Sets the `importLink` attribute of the `<Import>` element to the build site link that the
/// build came from. As in upstream, a link of 100 characters or more removes the attribute.
pub(crate) fn set_import_link(doc: &mut BuildDocument, link: &str) {
    let children = &mut doc.unmodelled.children;
    let index = children
        .iter()
        .position(|child| child.name == IMPORT_ELEMENT)
        .unwrap_or_else(|| {
            children.push(XmlElement {
                name: IMPORT_ELEMENT.to_owned(),
                attributes: Vec::new(),
                content: Vec::new(),
            });
            children.len() - 1
        });
    let attributes = &mut children[index].attributes;
    attributes.retain(|(name, _)| name != IMPORT_LINK);
    if link.len() < MAX_IMPORT_LINK_LENGTH {
        attributes.push((IMPORT_LINK.to_owned(), link.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import_build_input;

    fn import_link(doc: &BuildDocument) -> Option<&str> {
        doc.unmodelled
            .children
            .iter()
            .find(|child| child.name == IMPORT_ELEMENT)?
            .attributes
            .iter()
            .find(|(name, _)| name == IMPORT_LINK)
            .map(|(_, value)| value.as_str())
    }

    const BUILD: &str = r#"<PathOfBuilding><Build level="1" targetVersion="3_0" className="Witch"/><Import lastRealm="PC" importLink="https://pobb.in/old"/></PathOfBuilding>"#;

    #[test]
    fn a_link_replaces_the_link_of_the_import_element_and_keeps_its_other_attributes()
    -> Result<(), crate::AppError> {
        let mut doc = import_build_input(BUILD)?;
        set_import_link(&mut doc, "https://pobb.in/new");
        assert_eq!(import_link(&doc), Some("https://pobb.in/new"));
        let xml = crate::export_xml(&doc, None, Ok(None));
        assert!(xml.contains(r#"lastRealm="PC""#), "{xml}");
        assert!(!xml.contains("pobb.in/old"), "{xml}");
        Ok(())
    }

    #[test]
    fn a_build_without_an_import_element_gets_one() -> Result<(), crate::AppError> {
        let mut doc = import_build_input(r#"<PathOfBuilding><Build level="1"/></PathOfBuilding>"#)?;
        set_import_link(&mut doc, "https://pobb.in/abc");
        let xml = crate::export_xml(&doc, None, Ok(None));
        assert!(
            xml.contains(r#"<Import importLink="https://pobb.in/abc""#),
            "{xml}"
        );
        Ok(())
    }

    #[test]
    fn a_link_of_100_characters_removes_the_import_link() -> Result<(), crate::AppError> {
        let mut doc = import_build_input(BUILD)?;
        set_import_link(&mut doc, &"x".repeat(MAX_IMPORT_LINK_LENGTH));
        assert_eq!(import_link(&doc), None);
        set_import_link(&mut doc, &"x".repeat(MAX_IMPORT_LINK_LENGTH - 1));
        assert!(import_link(&doc).is_some());
        Ok(())
    }

    #[test]
    fn an_import_to_the_active_build_keeps_its_saved_file_and_is_unsaved()
    -> Result<(), crate::AppError> {
        let mut state = crate::AppState::new();
        assert!(
            state
                .import_build_to(BUILD, ImportTarget::Active, None)
                .is_err()
        );
        state.import_build(BUILD)?;
        state.mark_saved("folder/Saved");
        state.import_build_to(BUILD, ImportTarget::Active, Some("https://pobb.in/new"))?;
        assert_eq!(state.active_build_name(), Some("folder/Saved"));
        assert!(state.is_dirty());
        let doc = state.active_build().ok_or(crate::AppError::NoActiveBuild)?;
        assert_eq!(import_link(doc), Some("https://pobb.in/new"));

        state.import_build_to(BUILD, ImportTarget::New, None)?;
        assert_eq!(state.active_build_name(), None);
        assert!(!state.is_dirty());
        Ok(())
    }
}
