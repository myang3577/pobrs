//! The Enchant Item dialog (upstream `ItemsTab.lua` `EnchantDisplayItem`): Skill and All skills
//! for a helmet, Source, Sort by, and Enchantment.

use pob_build::{EnchantmentSkillGroup, EnchantmentSourceEntry, ItemEnchantmentCatalog};

/// What the user chose. An empty or unknown value chooses the first entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnchantChoice {
    /// Whether the skill list shows all skills, not only the skills of the build.
    pub all_skills: bool,
    /// The chosen skill of a helmet.
    pub skill: String,
    /// The `source_id` of the chosen source.
    pub source: String,
    /// The chosen enchantment line.
    pub line: String,
}

/// The entries that the dialog shows for a [`EnchantChoice`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnchantSelection<'a> {
    /// Whether the item is a helmet, whose enchantments belong to skills.
    pub has_skills: bool,
    /// Whether the build uses one of the skills. Else the list shows all skills.
    pub has_used_skills: bool,
    /// Whether the skill list shows all skills.
    pub all_skills: bool,
    /// The listed skills.
    pub skills: Vec<&'a EnchantmentSkillGroup>,
    /// The chosen skill.
    pub skill: Option<&'a EnchantmentSkillGroup>,
    /// The sources of the chosen skill, or of the item.
    pub sources: &'a [EnchantmentSourceEntry],
    /// The chosen source.
    pub source: Option<&'a EnchantmentSourceEntry>,
}

impl<'a> EnchantSelection<'a> {
    /// The entries of `catalog` for `choice`.
    #[must_use]
    pub fn new(catalog: &'a ItemEnchantmentCatalog, choice: &EnchantChoice) -> Self {
        let has_used_skills = catalog.skills.iter().any(|entry| entry.used_in_build);
        let all_skills = !has_used_skills || choice.all_skills;
        let skills: Vec<&EnchantmentSkillGroup> = catalog
            .skills
            .iter()
            .filter(|entry| all_skills || entry.used_in_build)
            .collect();
        let skill = skills
            .iter()
            .find(|entry| entry.skill == choice.skill)
            .or_else(|| skills.first())
            .copied();
        let sources: &[EnchantmentSourceEntry] = if catalog.skills.is_empty() {
            &catalog.sources
        } else {
            skill.map_or(&[], |entry| entry.sources.as_slice())
        };
        let source = sources
            .iter()
            .find(|entry| entry.source_id == choice.source)
            .or_else(|| sources.first());
        Self {
            has_skills: !catalog.skills.is_empty(),
            has_used_skills,
            all_skills,
            skills,
            skill,
            sources,
            source,
        }
    }

    /// The enchantment lines of the chosen source, in upstream order.
    #[must_use]
    pub fn lines(&self) -> &'a [String] {
        self.source.map_or(&[], |entry| entry.lines.as_slice())
    }
}

/// `chosen` when `lines` has it, else the first line.
#[must_use]
pub fn pick_line<'a>(lines: &'a [String], chosen: &str) -> Option<&'a String> {
    lines
        .iter()
        .find(|line| *line == chosen)
        .or_else(|| lines.first())
}

/// The lines whose item text the dialog asks for: all lines to sort them, else the picked line
/// for its card.
#[must_use]
pub fn preview_lines(lines: &[String], chosen: &str, sorting: bool) -> Vec<String> {
    if sorting {
        return lines.to_vec();
    }
    pick_line(lines, chosen).cloned().into_iter().collect()
}
