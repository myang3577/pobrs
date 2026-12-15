//! The label that lists show for a socket group (upstream `group.displayLabel`).

use crate::build_xml::SkillGroup;

impl SkillGroup {
    /// The label that lists show (upstream `group.displayLabel`): the user label when it is not
    /// blank, else the names of the enabled active gems, else `<No active skills>`. Each game
    /// names its gems.
    #[must_use]
    pub fn display_label<'a>(&self, active_gem_names: impl IntoIterator<Item = &'a str>) -> String {
        if let Some(label) = self
            .label
            .as_deref()
            .filter(|label| !label.trim().is_empty())
        {
            return label.to_owned();
        }
        let names: Vec<&str> = active_gem_names.into_iter().collect();
        if names.is_empty() {
            "<No active skills>".to_owned()
        } else {
            names.join(", ")
        }
    }
}
