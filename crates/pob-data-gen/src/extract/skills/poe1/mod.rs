//! The `PoE` 1 skill export: upstream `Export/Scripts/skills.lua` of `PathOfBuilding`.

mod gems;
mod levels;

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

pub(super) use self::gems::GEM_LIST;
use self::levels::SkillStats;
use super::dat::{Dat, Row};
use super::gem_list::{ExportedGems, base_item, support_name};
use super::level::LevelPart;
use super::lua::{clean_and_split, differs, letter_runs, num, skill_args};
use super::shared::{
    write_base_mods, write_cast_time, write_description, write_flavour_text, write_skill_types,
    write_stats, write_support_flags, write_support_types, write_weapon_types,
};
use super::template::Directives;

/// The templates of `data-src/<game>/skills/` (upstream `Export/Skills`), in the order of the
/// export.
pub(super) const TEMPLATES: [&str; 10] = [
    "act_str", "act_dex", "act_int", "other", "glove", "minion", "spectre", "sup_str", "sup_dex",
    "sup_int",
];

/// The tables that the export reads.
pub(super) const TABLES: [&str; 18] = [
    "ActiveSkills",
    "ActiveSkillType",
    "BaseItemTypes",
    "CostTypes",
    "EffectivenessCostConstants",
    "FlavourText",
    "GemEffects",
    "GemTags",
    "GrantedEffectQualityStats",
    "GrantedEffects",
    "GrantedEffectsPerLevel",
    "GrantedEffectStatSets",
    "GrantedEffectStatSetsPerLevel",
    "ItemClasses",
    "ItemExperiencePerLevel",
    "ItemExperienceTypes",
    "SkillGems",
    "Stats",
];

/// Item classes and the weapon type names of `weaponClassMap`.
const WEAPON_CLASSES: [(&str, &str); 15] = [
    ("Claw", "Claw"),
    ("Dagger", "Dagger"),
    ("Wand", "Wand"),
    ("One Hand Sword", "One Handed Sword"),
    ("Thrusting One Hand Sword", "Thrusting One Handed Sword"),
    ("One Hand Axe", "One Handed Axe"),
    ("One Hand Mace", "One Handed Mace"),
    ("Bow", "Bow"),
    ("FishingRod", "Fishing Rod"),
    ("Staff", "Staff"),
    ("Two Hand Sword", "Two Handed Sword"),
    ("Two Hand Axe", "Two Handed Axe"),
    ("Two Hand Mace", "Two Handed Mace"),
    ("Sceptre", "Sceptre"),
    ("Unarmed", "None"),
];

/// The state of the `PoE` 1 directives across all templates.
pub(super) struct Poe1Skills<'a> {
    dat: &'a Dat,
    /// Active skill id to stat description scope (`skillpopup_stat_filters.txt`).
    stat_scopes: HashMap<String, String>,
    gems: ExportedGems,
    /// `StatInterpolations` lists of `GrantedEffectStatSetsPerLevel` rows that a skill changed.
    /// Upstream changes the list of its row cache, so a later skill of the same row reads it.
    interpolations: HashMap<usize, Vec<f64>>,
    no_gem: bool,
    add_skill_types: Option<Vec<String>>,
    skill: Option<Skill>,
}

/// The state of a skill between `#skill` and `#mods`.
struct Skill {
    is_support: bool,
    base_flags: Vec<String>,
    mods: Vec<String>,
    stats: SkillStats,
    quality_stats: Vec<(String, f64)>,
}

impl<'a> Poe1Skills<'a> {
    pub(super) fn new(dat: &'a Dat, stat_filters: &str) -> Self {
        Self {
            dat,
            stat_scopes: stat_scopes(stat_filters),
            gems: ExportedGems::default(),
            interpolations: HashMap::new(),
            no_gem: false,
            add_skill_types: None,
            skill: None,
        }
    }

    fn skill(&mut self, args: &str, out: &mut String) -> Result<(), String> {
        let dat = self.dat;
        let (granted_id, _) = skill_args(args);
        let _ = writeln!(out, "skills[\"{granted_id}\"] = {{");
        let granted = dat
            .row_by_str("GrantedEffects", "Id", granted_id)?
            .ok_or_else(|| format!("Unknown GE: \"{granted_id}\""))?;
        let is_support = granted.flag("IsSupport")?;
        let gem = GemMatch::find(dat, &mut self.gems, granted)?;
        gem.write_name(&mut self.gems, granted, args, self.no_gem, out)?;
        if let Some(skill_gem) = gem.skill_gem
            && let Some(flavour) = base_item(skill_gem)?.link("FlavourTextKey", "FlavourText")?
        {
            write_flavour_text(out, &clean_and_split(&flavour.str("Text")?));
        }
        self.no_gem = false;
        let add_skill_types = self.add_skill_types.take();
        let _ = writeln!(out, "\tcolor = {},", granted.int("Attribute")?);
        let stat_set = granted
            .link("GrantedEffectStatSets", "GrantedEffectStatSets")?
            .ok_or_else(|| format!("{granted_id} has no GrantedEffectStatSets"))?;
        write_effectiveness(out, stat_set)?;
        if is_support {
            write_support(out, granted)?;
        } else {
            self.write_active(out, granted, add_skill_types.as_deref())?;
        }
        let stats = SkillStats::read(dat, granted, stat_set, &mut self.interpolations)?;
        self.skill = Some(Skill {
            is_support,
            base_flags: Vec::new(),
            mods: Vec::new(),
            stats,
            quality_stats: quality_stats(dat, granted)?,
        });
        Ok(())
    }

    fn write_active(
        &self,
        out: &mut String,
        granted: Row<'_>,
        add_skill_types: Option<&[String]>,
    ) -> Result<(), String> {
        let active = active_skill(granted)?;
        write_description(out, &active.str("Description")?);
        write_skill_types(out, active, add_skill_types)?;
        write_weapon_types(out, &weapon_types(active)?);
        let scope = self
            .stat_scopes
            .get(&active.str("Id")?)
            .map_or("skill_stat_descriptions", String::as_str);
        let _ = writeln!(out, "\tstatDescriptionScope = \"{scope}\",");
        let totem = active.int("SkillTotem")?;
        if totem <= 21 {
            let _ = writeln!(out, "\tskillTotemId = {totem},");
        }
        write_cast_time(out, granted)
    }

    fn mods(&mut self, args: &str, out: &mut String) -> Result<(), String> {
        let skill = self.skill.take().ok_or("#mods without #skill")?;
        if !args.contains("noBaseFlags") && !skill.is_support {
            out.push_str("\tbaseFlags = {\n");
            for flag in &skill.base_flags {
                let _ = writeln!(out, "\t\t{flag} = true,");
            }
            out.push_str("\t},\n");
        }
        if !args.contains("noBaseMods") {
            write_base_mods(out, "\t", &skill.mods);
        }
        if !args.contains("noQualityStats") && !skill.quality_stats.is_empty() {
            out.push_str("\tqualityStats = {\n");
            for (stat, value) in &skill.quality_stats {
                let _ = writeln!(out, "\t\t{{ \"{stat}\", {} }},", num(*value));
            }
            out.push_str("\t},\n");
        }
        let stats = &skill.stats;
        if !args.contains("noStats") {
            write_stats(
                out,
                "\t",
                &stats.constant_stats,
                &stats.stats,
                &stats.not_minion_stats,
            );
        }
        if !args.contains("noLevels") {
            out.push_str("\tlevels = {\n");
            let order = [
                LevelPart::Values,
                LevelPart::Extra,
                LevelPart::Interpolation,
                LevelPart::Cost,
            ];
            for level in &stats.levels {
                level.write(out, "\t\t", &order);
            }
            out.push_str("\t},\n");
        }
        out.push('}');
        Ok(())
    }

    fn current(&mut self, directive: &str) -> Result<&mut Skill, String> {
        self.skill
            .as_mut()
            .ok_or_else(|| format!("#{directive} without #skill"))
    }
}

impl Directives for Poe1Skills<'_> {
    fn run(&mut self, name: &str, args: &str, out: &mut String) -> Result<bool, String> {
        match name {
            "noGem" => self.no_gem = true,
            "addSkillTypes" => {
                self.add_skill_types =
                    Some(letter_runs(args).into_iter().map(str::to_owned).collect());
            }
            "skill" => self.skill(args, out)?,
            "flags" => {
                let skill = self.current(name)?;
                skill
                    .base_flags
                    .extend(letter_runs(args).into_iter().map(str::to_owned));
            }
            "baseMod" => self.current(name)?.mods.push(args.to_owned()),
            "mods" => self.mods(args, out)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn start_template(&mut self, _name: &'static str) {}

    fn gems(&self) -> &ExportedGems {
        &self.gems
    }
}

/// The gem effect and the skill gem of a granted effect. A secondary effect of a gem is found
/// by `GrantedEffect2`.
struct GemMatch<'a> {
    gem_effect: Option<Row<'a>>,
    skill_gem: Option<Row<'a>>,
    secondary: bool,
}

impl<'a> GemMatch<'a> {
    fn find(dat: &'a Dat, gems: &mut ExportedGems, granted: Row<'_>) -> Result<Self, String> {
        let mut secondary = false;
        let mut gem_effect = dat.row_by_key("GemEffects", "GrantedEffect", granted)?;
        if gem_effect.is_none() {
            gem_effect = dat.row_by_key("GemEffects", "GrantedEffect2", granted)?;
            secondary = gem_effect.is_some();
        }
        let skill_gem = match gem_effect {
            Some(effect) => gems.find_skill_gem(dat, effect, "GemVariants")?,
            None => None,
        };
        Ok(Self {
            gem_effect,
            skill_gem,
            secondary,
        })
    }

    /// Writes the name of a skill. A skill of a gem is exported with the gem, unless `#noGem`
    /// came before it.
    fn write_name(
        &self,
        gems: &mut ExportedGems,
        granted: Row<'_>,
        args: &str,
        no_gem: bool,
        out: &mut String,
    ) -> Result<(), String> {
        let true_name = gems.true_name(self.gem_effect)?;
        let is_support = granted.flag("IsSupport")?;
        match (self.skill_gem, self.gem_effect) {
            (Some(gem), Some(effect)) if !no_gem => {
                gems.effects.insert(effect.str("Id")?);
                if is_support {
                    let _ = writeln!(out, "\tname = \"{}\",", support_name(base_item(gem)?)?);
                    write_description(out, &effect.str("Description")?);
                    return Ok(());
                }
                let display = active_skill(granted)?.str("DisplayName")?;
                let name = match true_name {
                    Some(name) if !self.secondary => name,
                    _ => display.clone(),
                };
                let _ = writeln!(out, "\tname = \"{name}\",");
                let _ = writeln!(out, "\tbaseTypeName = \"{display}\",");
            }
            _ => {
                let (_, display_name) = skill_args(args);
                let name = match true_name {
                    _ if display_name != args || is_support => display_name.to_owned(),
                    Some(name) => name,
                    None => active_skill(granted)?.str("DisplayName")?,
                };
                let _ = writeln!(out, "\tname = \"{name}\",");
                out.push_str("\thidden = true,\n");
            }
        }
        Ok(())
    }
}

fn active_skill(granted: Row<'_>) -> Result<Row<'_>, String> {
    granted
        .link("ActiveSkill", "ActiveSkills")?
        .ok_or_else(|| "an active skill has no ActiveSkill".to_owned())
}

fn write_effectiveness(out: &mut String, stat_set: Row<'_>) -> Result<(), String> {
    let base = stat_set.float("BaseEffectiveness")?;
    if differs(base, 1.0) {
        let _ = writeln!(out, "\tbaseEffectiveness = {},", num(base));
    }
    let incremental = stat_set.float("IncrementalEffectiveness")?;
    if incremental != 0.0 {
        let _ = writeln!(out, "\tincrementalEffectiveness = {},", num(incremental));
    }
    Ok(())
}

fn write_support(out: &mut String, granted: Row<'_>) -> Result<(), String> {
    out.push_str("\tsupport = true,\n");
    let is_trigger = write_support_types(out, granted)?;
    write_support_flags(out, granted, is_trigger)?;
    if let Some(plus) = granted.link("PlusVersionOf", "GrantedEffects")? {
        let _ = writeln!(out, "\tplusVersionOf = \"{}\",", plus.str("Id")?);
    }
    let classes = granted.link_ids("WeaponRestrictions", "ItemClasses")?;
    write_weapon_types(out, &weapon_names(&classes));
    out.push_str("\tstatDescriptionScope = \"gem_stat_descriptions\",\n");
    Ok(())
}

fn weapon_types(active: Row<'_>) -> Result<BTreeSet<&'static str>, String> {
    Ok(weapon_names(
        &active.link_ids("WeaponRestrictions", "ItemClasses")?,
    ))
}

fn weapon_names(classes: &[String]) -> BTreeSet<&'static str> {
    classes
        .iter()
        .filter_map(|class| {
            WEAPON_CLASSES
                .iter()
                .find(|(id, _)| id == class)
                .map(|(_, name)| *name)
        })
        .collect()
}

/// `qualityStats` from `GrantedEffectQualityStats`, without the stat that displays nothing.
fn quality_stats(dat: &Dat, granted: Row<'_>) -> Result<Vec<(String, f64)>, String> {
    let mut stats = Vec::new();
    for row in dat.row_list("GrantedEffectQualityStats", "GrantedEffect", granted)? {
        let values = row.ints("StatValues")?;
        for (index, stat) in row.links("GrantedStats", "Stats")?.iter().enumerate() {
            let id = stat.str("Id")?;
            if id != "dummy_stat_display_nothing" {
                let value = values
                    .get(index)
                    .ok_or_else(|| format!("{id} has no quality value"))?;
                stats.push((id, value / 1000.0));
            }
        }
    }
    Ok(stats)
}

/// The scopes of `Metadata/StatDescriptions/skillpopup_stat_filters.txt`:
/// `<skill> "Metadata/StatDescriptions/<scope>.csd"` lines, then `copy <skill> <from>` lines.
fn stat_scopes(text: &str) -> HashMap<String, String> {
    let mut scopes = HashMap::new();
    for (skill, rest) in word_pairs(text, " \"Metadata/StatDescriptions/") {
        let scope_len = rest
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        if scope_len > 0 && rest[scope_len..].starts_with(".csd\"") {
            scopes.insert(skill.to_owned(), rest[..scope_len].to_owned());
        }
    }
    for (skill, rest) in copy_pairs(text) {
        if let Some(scope) = scopes.get(rest).cloned() {
            scopes.insert(skill.to_owned(), scope);
        } else {
            scopes.remove(skill);
        }
    }
    scopes
}

const fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Each `([%w_]+)<separator>` match of `text` and the text after the separator.
fn word_pairs<'t>(text: &'t str, separator: &str) -> Vec<(&'t str, &'t str)> {
    let mut pairs = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find(separator) {
        let at = from + found;
        let start = text[..at].bytes().rev().take_while(|b| is_word(*b)).count();
        if start > 0 {
            pairs.push((&text[at - start..at], &text[at + separator.len()..]));
        }
        from = at + separator.len();
    }
    pairs
}

/// The `copy ([%w_]+) ([%w_]+)` matches of `text`.
fn copy_pairs(text: &str) -> Vec<(&str, &str)> {
    let mut pairs = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find("copy ") {
        let at = from + found + "copy ".len();
        let word = |start: usize| text[start..].bytes().take_while(|b| is_word(*b)).count();
        let first = word(at);
        let second_start = at + first + 1;
        if first > 0 && text[at + first..].starts_with(' ') && word(second_start) > 0 {
            let second = word(second_start);
            pairs.push((
                &text[at..at + first],
                &text[second_start..second_start + second],
            ));
            from = second_start + second;
        } else {
            from = at;
        }
    }
    pairs
}
