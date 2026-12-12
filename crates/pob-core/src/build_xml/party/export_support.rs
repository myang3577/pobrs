//! "Export Support" of the Import/Export tab: the `exportParty` attribute of the `<Import>`
//! element (upstream `ImportTab:Load` and `ImportTab:Save`). The model keeps `<Import>` as XML
//! data that it does not read.

use super::super::{BuildDocument, XmlElement};

const IMPORT_ELEMENT: &str = "Import";
const EXPORT_PARTY: &str = "exportParty";

impl BuildDocument {
    /// The value of the attribute `name` of the `<Import>` element.
    #[must_use]
    pub fn import_attribute(&self, name: &str) -> Option<&str> {
        self.unmodelled
            .children
            .iter()
            .find(|child| child.name == IMPORT_ELEMENT)?
            .attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// Sets the attribute `name` of the `<Import>` element, or removes it with `None`. Adds the
    /// element when the build has none.
    pub fn set_import_attribute(&mut self, name: &str, value: Option<&str>) {
        let children = &mut self.unmodelled.children;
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
        match (attributes.iter_mut().find(|(key, _)| key == name), value) {
            (Some(attribute), Some(value)) => value.clone_into(&mut attribute.1),
            (None, Some(value)) => attributes.push((name.to_owned(), value.to_owned())),
            (_, None) => attributes.retain(|(key, _)| key != name),
        }
    }

    /// Whether the build exports its buffs for party members ("Export Support").
    #[must_use]
    pub fn export_party(&self) -> bool {
        self.import_attribute(EXPORT_PARTY) == Some("true")
    }

    /// Sets "Export Support". Upstream writes `true` or `false`.
    pub fn set_export_party(&mut self, export: bool) {
        let value = if export { "true" } else { "false" };
        self.set_import_attribute(EXPORT_PARTY, Some(value));
    }
}
