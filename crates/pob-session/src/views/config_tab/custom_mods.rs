//! Custom modifier group defaults and save values.

use pob_build::CustomModifierInput;

use crate::views::config_views::CustomModBlockView;

/// The default group displayed for a config set with no saved groups.
#[must_use]
pub fn default_group() -> CustomModBlockView {
    new_group("Default".to_owned())
}

/// Creates an enabled group with no modifier lines.
#[must_use]
pub const fn new_group(title: String) -> CustomModBlockView {
    CustomModBlockView {
        title,
        enabled: true,
        text: String::new(),
    }
}

/// Appends a modifier on its own line, reusing a trailing line break.
pub fn append_line(text: &mut String, modifier: &str) {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(modifier);
}

/// Converts the displayed groups to their save values. An untouched default group is implicit.
#[must_use]
pub fn save_groups(groups: &[CustomModBlockView]) -> Vec<CustomModifierInput> {
    if groups == [default_group()] {
        return Vec::new();
    }
    groups
        .iter()
        .map(|group| CustomModifierInput {
            title: group.title.clone(),
            enabled: group.enabled,
            text: group.text.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_empty_named_and_disabled_groups_and_appends_lines_in_place() {
        let default = default_group();
        assert_eq!(save_groups(std::slice::from_ref(&default)), []);
        let mut named = new_group("Group 2".to_owned());
        named.enabled = false;
        append_line(&mut named.text, "+10 to Dexterity");
        named.text.push('\n');
        append_line(&mut named.text, "+10 to Strength");
        append_line(&mut named.text, "+10 to Intelligence");
        let saved = save_groups(&[default, named]);
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[1].title, "Group 2");
        assert!(!saved[1].enabled);
        assert_eq!(
            saved[1].text,
            "+10 to Dexterity\n+10 to Strength\n+10 to Intelligence"
        );
    }
}
