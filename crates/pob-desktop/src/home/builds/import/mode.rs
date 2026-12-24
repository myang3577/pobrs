//! What an import does with the build, and the parts that the open build can take.

use pob_build::SetKind;

/// What an import does with the build.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImportMode {
    /// Opens it as a new build.
    #[default]
    New,
    /// Adds the chosen parts to the open build as new sets.
    Into,
    /// Adds it to the Compare page.
    Compare,
}

impl ImportMode {
    /// The modes in the order of their buttons.
    pub const ALL: [Self; 3] = [Self::New, Self::Into, Self::Compare];

    /// The label of the button.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::New => "As a new build",
            Self::Into => "Into the open build",
            Self::Compare => "To compare",
        }
    }

    /// The explanation of the button.
    #[must_use]
    pub const fn tooltip(self) -> &'static str {
        match self {
            Self::New => "Opens the build in place of the open one",
            Self::Into => "Adds its tree, skills, gear, or config to the open build as new sets",
            Self::Compare => "Adds the build to the Compare page",
        }
    }
}

/// The label of a part of a build.
pub(super) const fn part_label(part: SetKind) -> &'static str {
    match part {
        SetKind::TreeSpec => "Tree",
        SetKind::SkillSet => "Skills",
        SetKind::ItemSet => "Gear",
        SetKind::ConfigSet => "Config",
    }
}

/// The notice after an import of `parts`, with what the import could not take.
pub(super) fn added_notice(parts: &[SetKind], warnings: &[String]) -> String {
    let labels: Vec<_> = parts
        .iter()
        .map(|&part| part_label(part).to_lowercase())
        .collect();
    let list = match labels.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    };
    std::iter::once(format!("Added the {list} to the open build."))
        .chain(warnings.iter().cloned())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use pob_build::SetKind;

    use super::added_notice;

    #[test]
    fn the_notice_names_the_parts_and_what_is_missing() {
        let all = [
            SetKind::TreeSpec,
            SetKind::SkillSet,
            SetKind::ItemSet,
            SetKind::ConfigSet,
        ];
        assert_eq!(
            added_notice(&all[..1], &["1 unknown gem was skipped.".to_owned()]),
            "Added the tree to the open build.\n1 unknown gem was skipped."
        );
        assert_eq!(
            added_notice(&all[..2], &[]),
            "Added the tree and skills to the open build."
        );
        assert_eq!(
            added_notice(&all, &[]),
            "Added the tree, skills, gear, and config to the open build."
        );
    }
}
