//! The Gem Options of the Skills tab, which upstream saves as attributes of `<Skills>`
//! (`SkillsTab:Load` and `SkillsTab:Save`).

use serde::{Deserialize, Serialize};

use super::reader::Reader;
use crate::Game;

/// Highest default gem quality that upstream accepts.
pub const MAX_DEFAULT_GEM_QUALITY: u32 = 23;

/// The level that a new gem starts with (`defaultGemLevel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DefaultGemLevel {
    /// The highest level that the gem reaches without corruption.
    #[default]
    NormalMaximum,
    /// The highest level with corruption. An awakened gem stays at its normal maximum.
    CorruptedMaximum,
    /// One more than the normal maximum for every gem (`PoE` 1 only).
    AwakenedMaximum,
    /// The highest level that the character level allows. It also hides the gems that the
    /// character level does not allow.
    CharacterLevel,
    /// Level 1 (`PoE` 1 only).
    LevelOne,
}

/// The stat that sorts the gem list (`sortGemsByDPSField`), with the output names of upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GemSortField {
    /// Full DPS.
    #[serde(rename = "FullDPS")]
    FullDps,
    /// Combined DPS.
    #[default]
    #[serde(rename = "CombinedDPS")]
    CombinedDps,
    /// Hit DPS.
    #[serde(rename = "TotalDPS")]
    TotalDps,
    /// Average hit.
    AverageDamage,
    /// Damage over time DPS.
    TotalDot,
    /// Bleed DPS.
    #[serde(rename = "BleedDPS")]
    BleedDps,
    /// Ignite DPS.
    #[serde(rename = "IgniteDPS")]
    IgniteDps,
    /// Poison DPS.
    #[serde(rename = "TotalPoisonDPS")]
    TotalPoisonDps,
    /// Effective hit pool.
    #[serde(rename = "TotalEHP")]
    TotalEhp,
}

/// Which support gems the gem list shows (`showSupportGemTypes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SupportGemTypes {
    /// All support gems.
    #[default]
    All,
    /// Only the supports that are not exceptional (`PoE` 1) or not lineage (`PoE` 2).
    Normal,
    /// Only the exceptional supports (`PoE` 1).
    Exceptional,
    /// Only the lineage supports (`PoE` 2).
    Lineage,
}

/// The Gem Options of a build. The default is the state of a new Skills tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemOptions {
    /// The level of a new gem.
    pub default_gem_level: DefaultGemLevel,
    /// The quality of a new gem, `0..=23`.
    pub default_gem_quality: u32,
    /// Whether the gem list sorts by the stat change of each gem.
    pub sort_gems_by_dps: bool,
    /// The stat that sorts the gem list.
    pub sort_gems_by_dps_field: GemSortField,
    /// Which support gems the gem list shows.
    pub show_support_gem_types: SupportGemTypes,
    /// Whether the gem list shows the gems that the game does not drop any more.
    pub show_legacy_gems: bool,
}

impl Default for GemOptions {
    fn default() -> Self {
        Self {
            default_gem_level: DefaultGemLevel::NormalMaximum,
            default_gem_quality: 0,
            sort_gems_by_dps: true,
            sort_gems_by_dps_field: GemSortField::CombinedDps,
            show_support_gem_types: SupportGemTypes::All,
            show_legacy_gems: false,
        }
    }
}

impl DefaultGemLevel {
    /// The choices of `game`, in the order of upstream's list.
    #[must_use]
    pub const fn choices(game: Game) -> &'static [Self] {
        match game {
            Game::Poe1 => &[
                Self::NormalMaximum,
                Self::CorruptedMaximum,
                Self::AwakenedMaximum,
                Self::CharacterLevel,
                Self::LevelOne,
            ],
            Game::Poe2 => &[
                Self::NormalMaximum,
                Self::CorruptedMaximum,
                Self::CharacterLevel,
            ],
        }
    }

    /// The saved name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NormalMaximum => "normalMaximum",
            Self::CorruptedMaximum => "corruptedMaximum",
            Self::AwakenedMaximum => "awakenedMaximum",
            Self::CharacterLevel => "characterLevel",
            Self::LevelOne => "levelOne",
        }
    }
}

impl GemSortField {
    /// The choices, in the order of upstream's list. Both games have the same list.
    pub const ALL: [Self; 9] = [
        Self::FullDps,
        Self::CombinedDps,
        Self::TotalDps,
        Self::AverageDamage,
        Self::TotalDot,
        Self::BleedDps,
        Self::IgniteDps,
        Self::TotalPoisonDps,
        Self::TotalEhp,
    ];

    /// The saved name: the name of the output stat.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FullDps => "FullDPS",
            Self::CombinedDps => "CombinedDPS",
            Self::TotalDps => "TotalDPS",
            Self::AverageDamage => "AverageDamage",
            Self::TotalDot => "TotalDot",
            Self::BleedDps => "BleedDPS",
            Self::IgniteDps => "IgniteDPS",
            Self::TotalPoisonDps => "TotalPoisonDPS",
            Self::TotalEhp => "TotalEHP",
        }
    }
}

impl SupportGemTypes {
    /// The choices of `game`, in the order of upstream's list.
    #[must_use]
    pub const fn choices(game: Game) -> &'static [Self] {
        match game {
            Game::Poe1 => &[Self::All, Self::Normal, Self::Exceptional],
            Game::Poe2 => &[Self::All, Self::Lineage, Self::Normal],
        }
    }

    /// The saved name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Normal => "NORMAL",
            Self::Exceptional => "EXCEPTIONAL",
            Self::Lineage => "LINEAGE",
        }
    }
}

impl GemOptions {
    /// Whether each option is a choice of `game`.
    #[must_use]
    pub fn is_valid(&self, game: Game) -> bool {
        DefaultGemLevel::choices(game).contains(&self.default_gem_level)
            && SupportGemTypes::choices(game).contains(&self.show_support_gem_types)
            && self.default_gem_quality <= MAX_DEFAULT_GEM_QUALITY
    }
}

/// The choice of `choices` named `name`. Upstream selects the name in a drop-down list, which
/// keeps its first entry when no entry has the name (`DropDownControl:SelByValue`).
fn select<T: Copy>(choices: &[T], name: Option<&str>, as_str: impl Fn(T) -> &'static str) -> T {
    let first = choices[0];
    name.and_then(|name| choices.iter().copied().find(|&each| as_str(each) == name))
        .unwrap_or(first)
}

/// Reads the Gem Options of `<Skills>`, as `SkillsTab:Load` does.
pub(super) fn read_gem_options(skills: &mut Reader<'_, '_>, game: Game) -> GemOptions {
    // Older builds saved `matchGemLevelToCharacterLevel`, or a number as `defaultGemLevel`.
    let legacy_match = skills.attribute("matchGemLevelToCharacterLevel") == Some("true");
    let level_name = skills
        .attribute("defaultGemLevel")
        .filter(|name| name.trim().parse::<f64>().is_err());
    let default_gem_level = if legacy_match {
        DefaultGemLevel::CharacterLevel
    } else {
        select(
            DefaultGemLevel::choices(game),
            level_name,
            DefaultGemLevel::as_str,
        )
    };
    let quality = skills
        .attribute("defaultGemQuality")
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, f64::from(MAX_DEFAULT_GEM_QUALITY));
    let sort_field = skills
        .attribute("sortGemsByDPSField")
        .unwrap_or("CombinedDPS");
    let support_types = skills.attribute("showSupportGemTypes").unwrap_or("ALL");
    GemOptions {
        default_gem_level,
        // Upstream keeps a fraction; the quality edit box shows only whole numbers.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the value is finite and in 0..=23"
        )]
        default_gem_quality: quality as u32,
        sort_gems_by_dps: skills.flag("sortGemsByDPS", true),
        sort_gems_by_dps_field: select(&GemSortField::ALL, Some(sort_field), GemSortField::as_str),
        show_support_gem_types: select(
            SupportGemTypes::choices(game),
            Some(support_types),
            SupportGemTypes::as_str,
        ),
        show_legacy_gems: skills.flag("showLegacyGems", false),
    }
}

#[cfg(test)]
mod tests {
    use super::{DefaultGemLevel, GemOptions, GemSortField, SupportGemTypes};
    use crate::build_xml::BuildDocument;

    fn options(root: &str, attributes: &str) -> Result<GemOptions, Box<dyn std::error::Error>> {
        let xml = format!(r#"<{root}><Build level="1"/><Skills {attributes}/></{root}>"#);
        Ok(BuildDocument::parse(&xml)?.gem_options)
    }

    #[test]
    fn reads_the_saved_options() -> Result<(), Box<dyn std::error::Error>> {
        let read = options(
            "PathOfBuilding",
            r#"defaultGemLevel="awakenedMaximum" defaultGemQuality="20" sortGemsByDPS="false"
               sortGemsByDPSField="TotalEHP" showSupportGemTypes="EXCEPTIONAL" showLegacyGems="true""#,
        )?;
        assert_eq!(
            read,
            GemOptions {
                default_gem_level: DefaultGemLevel::AwakenedMaximum,
                default_gem_quality: 20,
                sort_gems_by_dps: false,
                sort_gems_by_dps_field: GemSortField::TotalEhp,
                show_support_gem_types: SupportGemTypes::Exceptional,
                show_legacy_gems: true,
            }
        );
        Ok(())
    }

    #[test]
    fn absent_skills_and_absent_attributes_keep_the_new_tab_state()
    -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(r#"<PathOfBuilding><Build level="1"/></PathOfBuilding>"#)?;
        assert_eq!(doc.gem_options, GemOptions::default());
        assert_eq!(options("PathOfBuilding", "")?, GemOptions::default());
        Ok(())
    }

    #[test]
    fn unknown_names_select_the_first_choice_as_upstream_drop_downs_do()
    -> Result<(), Box<dyn std::error::Error>> {
        // `PoB` 2 has no Awakened Maximum, Level 1, or Exceptional choice.
        let read = options(
            "PathOfBuilding2",
            r#"defaultGemLevel="levelOne" sortGemsByDPSField="MaxHit" showSupportGemTypes="EXCEPTIONAL""#,
        )?;
        assert_eq!(read.default_gem_level, DefaultGemLevel::NormalMaximum);
        assert_eq!(read.sort_gems_by_dps_field, GemSortField::FullDps);
        assert_eq!(read.show_support_gem_types, SupportGemTypes::All);
        let lineage = options("PathOfBuilding2", r#"showSupportGemTypes="LINEAGE""#)?;
        assert_eq!(lineage.show_support_gem_types, SupportGemTypes::Lineage);
        Ok(())
    }

    #[test]
    fn reads_legacy_level_settings_and_clamps_the_quality() -> Result<(), Box<dyn std::error::Error>>
    {
        let legacy = options(
            "PathOfBuilding",
            r#"matchGemLevelToCharacterLevel="true" defaultGemLevel="levelOne" defaultGemQuality="99""#,
        )?;
        assert_eq!(legacy.default_gem_level, DefaultGemLevel::CharacterLevel);
        assert_eq!(legacy.default_gem_quality, 23);
        let numeric = options(
            "PathOfBuilding",
            r#"defaultGemLevel="20" defaultGemQuality="x""#,
        )?;
        assert_eq!(numeric.default_gem_level, DefaultGemLevel::NormalMaximum);
        assert_eq!(numeric.default_gem_quality, 0);
        Ok(())
    }
}
