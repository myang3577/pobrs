//! The requirements of an item card, colored by what the build has
//! (`buildMode:AddRequirementsToTooltip`).

use pob_format::localize_number;

use crate::mod_db::{EvalConfig, ModStore, ModType};

/// How a value of a card compares with the build or with the base (`main:StatColor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatState {
    /// Same as the base.
    Plain,
    /// The modifiers of the item change the value of the base.
    Modified,
    /// The build does not meet the requirement.
    Unmet,
    /// The build meets the requirement.
    Met,
}

/// A part of the requirements line, for example `Level 60` or `120 Str`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequirementPart {
    /// The name of the requirement, for example `Level` or `Str`. Empty for a part that only has a
    /// text.
    pub label: String,
    /// The value.
    pub value: String,
    /// Whether the label comes before the value, as in `Level 60`.
    pub label_first: bool,
    /// The color of the value.
    pub state: StatState,
}

impl RequirementPart {
    /// A part of only a text, without a color.
    #[must_use]
    pub fn plain(text: &str) -> Self {
        Self {
            label: String::new(),
            value: text.to_owned(),
            label_first: false,
            state: StatState::Plain,
        }
    }

    /// The text of the part, for example `Level 60` or `120 Str`.
    #[must_use]
    pub fn shown(&self) -> String {
        match (self.label.is_empty(), self.label_first) {
            (true, _) => self.value.clone(),
            (false, true) => format!("{} {}", self.label, self.value),
            (false, false) => format!("{} {}", self.value, self.label),
        }
    }
}

/// What a character needs to use an item.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CardRequirements {
    /// Level. Zero for none.
    pub level: u32,
    /// `[str, dex, int]` with the modifiers of the item.
    pub attributes: [f64; 3],
    /// `[str, dex, int]` of the base.
    pub base_attributes: [f64; 3],
    /// Attributes that each class starts with. The card leaves out lower requirements that the
    /// build meets.
    pub class_attribute: f64,
}

/// What the build has that the requirements of a card compare with.
#[derive(Debug, Clone, PartialEq)]
pub struct CardBuild {
    /// Character level.
    pub level: u32,
    /// Class name.
    pub class_name: Option<String>,
    /// `[Str, Dex, Int]` of the build.
    pub attributes: [f64; 3],
    /// With `OmniscienceRequirements`: the `Omni` of the build and the `INC` of
    /// `OmniAttributeRequirements`.
    pub omni: Option<(f64, f64)>,
}

impl CardBuild {
    /// What a calculated build of `level` and `class_name` has: `db` holds the modifiers of the
    /// player and `stat` reads the outputs.
    #[must_use]
    pub fn of<S: ModStore + ?Sized>(
        (level, class_name): (u32, Option<String>),
        db: &S,
        stat: impl Fn(&str) -> f64,
    ) -> Self {
        let cfg = EvalConfig::default();
        let omni = db.flag(&["OmniscienceRequirements"], &cfg).then(|| {
            let satisfy = db.sum(ModType::Inc, &["OmniAttributeRequirements"], &cfg);
            (stat("Omni"), satisfy)
        });
        Self {
            level,
            class_name,
            attributes: ["Str", "Dex", "Int"].map(&stat),
            omni,
        }
    }
}

/// `main:StatColor`: unmet over `limit`, modified when it differs from `base`.
fn stat_state(value: f64, base: Option<f64>, limit: Option<f64>) -> StatState {
    if limit.is_some_and(|limit| value > limit) {
        StatState::Unmet
    } else if base.is_some_and(|base| (value - base).abs() > f64::EPSILON) {
        StatState::Modified
    } else {
        StatState::Plain
    }
}

fn whole(value: f64) -> String {
    localize_number(&format!("{value:.0}"))
}

impl CardRequirements {
    /// The parts of the requirements line. `build` colors the values that the build does not meet.
    #[must_use]
    pub fn parts(&self, build: Option<&CardBuild>) -> Vec<RequirementPart> {
        let mut parts = Vec::new();
        if self.level > 0 {
            parts.push(RequirementPart {
                label: "Level".to_owned(),
                value: self.level.to_string(),
                label_first: true,
                state: stat_state(
                    f64::from(self.level),
                    None,
                    build.map(|build| f64::from(build.level)),
                ),
            });
        }
        if let Some((omni, satisfy)) = build.and_then(|build| build.omni) {
            let highest = self.attributes.into_iter().fold(0.0, f64::max);
            let required = (highest * (100.0 / satisfy)).floor();
            if required.is_finite() && (required > 0.0 || required > omni) {
                parts.push(RequirementPart {
                    label: "Omni".to_owned(),
                    value: whole(required),
                    label_first: false,
                    state: stat_state(required, Some(0.0), Some(omni)),
                });
            }
            return parts;
        }
        let names = ["Str", "Dex", "Int"];
        for (index, name) in names.into_iter().enumerate() {
            let value = self.attributes[index];
            let has = build.map(|build| build.attributes[index]);
            if value > self.class_attribute || has.is_some_and(|has| value > has) {
                parts.push(RequirementPart {
                    label: name.to_owned(),
                    value: whole(value),
                    label_first: false,
                    state: stat_state(value, Some(self.base_attributes[index]), has),
                });
            }
        }
        parts
    }
}

/// How the class of the build meets a `Requires Class` line: met or unmet with a build, plain
/// without one.
#[must_use]
pub fn class_state(class: &str, build: Option<&CardBuild>) -> StatState {
    match build {
        None => StatState::Plain,
        Some(build) if build.class_name.as_deref() == Some(class) => StatState::Met,
        Some(_) => StatState::Unmet,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requirements() -> CardRequirements {
        CardRequirements {
            level: 60,
            attributes: [120.0, 7.0, 50.0],
            base_attributes: [100.0, 7.0, 50.0],
            class_attribute: 14.0,
        }
    }

    fn shown(parts: &[RequirementPart]) -> Vec<String> {
        parts
            .iter()
            .map(|part| format!("{} {:?}", part.shown(), part.state))
            .collect()
    }

    #[test]
    fn requirements_leave_out_what_each_character_has() {
        assert_eq!(
            shown(&requirements().parts(None)),
            ["Level 60 Plain", "120 Str Modified", "50 Int Plain"]
        );
        assert_eq!(CardRequirements::default().parts(None), []);
    }

    #[test]
    fn requirements_that_the_build_does_not_meet_are_unmet() {
        let build = CardBuild {
            level: 50,
            class_name: None,
            attributes: [150.0, 5.0, 40.0],
            omni: None,
        };
        assert_eq!(
            shown(&requirements().parts(Some(&build))),
            [
                "Level 60 Unmet",
                "120 Str Modified",
                "7 Dex Unmet",
                "50 Int Unmet"
            ]
        );
    }

    #[test]
    fn omniscience_shows_one_omni_requirement() {
        let build = CardBuild {
            level: 90,
            class_name: None,
            attributes: [0.0; 3],
            omni: Some((100.0, 200.0)),
        };
        assert_eq!(
            shown(&requirements().parts(Some(&build))),
            ["Level 60 Plain", "60 Omni Modified"]
        );
    }

    #[test]
    fn a_class_requirement_is_met_by_the_class_of_the_build() {
        let build = CardBuild {
            level: 1,
            class_name: Some("Witch".to_owned()),
            attributes: [0.0; 3],
            omni: None,
        };
        assert_eq!(class_state("Witch", Some(&build)), StatState::Met);
        assert_eq!(class_state("Duelist", Some(&build)), StatState::Unmet);
        assert_eq!(class_state("Witch", None), StatState::Plain);
    }
}
