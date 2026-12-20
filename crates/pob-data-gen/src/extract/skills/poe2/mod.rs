//! The `PoE` 2 skill export: upstream `Export/Scripts/skills.lua` of `PathOfBuilding-PoE2`.

mod flag_rules;
mod flags;
mod gems;
mod levels;
mod set_rows;
mod skill;
mod stat_set;

use std::collections::BTreeMap;
use std::fmt::Write as _;

pub(super) use self::gems::GEM_LIST;
use self::skill::Skill;
use self::stat_set::Set;
use super::dat::{Dat, Row};
use super::gem_list::ExportedGems;
use super::level::LevelPart;
use super::lua::letter_runs;
use super::shared::{write_base_mods, write_stats};
use super::template::Directives;

/// The templates of `data-src/<game>/skills/` (upstream `Export/Skills`), in the order of the
/// export.
pub(super) const TEMPLATES: [&str; 9] = [
    "act_str", "act_dex", "act_int", "other", "minion", "spectre", "sup_str", "sup_dex", "sup_int",
];

/// The tables that the export reads.
pub(super) const TABLES: [&str; 26] = [
    "ActiveSkills",
    "ActiveSkillType",
    "ActiveSkillWeaponRequirement",
    "BaseItemTypes",
    "ClientStrings",
    "CostTypes",
    "EffectivenessCostConstants",
    "FlavourText",
    "GemEffects",
    "GemTags",
    "GrantedEffectLabels",
    "GrantedEffectQualityStats",
    "GrantedEffects",
    "GrantedEffectsPerLevel",
    "GrantedEffectStatSets",
    "GrantedEffectStatSetsPerLevel",
    "ItemClassCategories",
    "ItemClasses",
    "ItemExperiencePerLevel",
    "ItemExperienceTypes",
    "SkillGems",
    "Stats",
    "SupportGemFamily",
    "SupportGems",
    "VirtualStatContextFlags",
    "WieldableClasses",
];

/// Item classes and the weapon type names of `weaponClassMap`.
const WEAPON_CLASSES: [(&str, &str); 17] = [
    ("Claw", "Claw"),
    ("Dagger", "Dagger"),
    ("One Hand Sword", "One Hand Sword"),
    ("Thrusting One Hand Sword", "Thrusting One Hand Sword"),
    ("One Hand Axe", "One Hand Axe"),
    ("One Hand Mace", "One Hand Mace"),
    ("Bow", "Bow"),
    ("Crossbow", "Crossbow"),
    ("Fishing Rod", "Fishing Rod"),
    ("Warstaff", "Staff"),
    ("Two Hand Sword", "Two Hand Sword"),
    ("Two Hand Axe", "Two Hand Axe"),
    ("Two Hand Mace", "Two Hand Mace"),
    ("Unarmed", "None"),
    ("Flail", "Flail"),
    ("Spear", "Spear"),
    ("Talisman", "Talisman"),
];

/// The weapon type name of an item class id.
fn weapon_type(class: &str) -> Option<&'static str> {
    WEAPON_CLASSES
        .iter()
        .find(|(id, _)| *id == class)
        .map(|(_, name)| *name)
}

/// The state of the `PoE` 2 directives across all templates.
pub(super) struct Poe2Skills<'a> {
    dat: &'a Dat,
    gems: ExportedGems,
    /// The template that the export reads (`currentTemplate`), for errors.
    template: &'static str,
    no_gem: bool,
    add_skill_types: Option<Vec<String>>,
    from: Option<String>,
    minion_list: Option<Vec<String>>,
    skill: Option<Skill<'a>>,
    set: Option<Set>,
}

impl<'a> Poe2Skills<'a> {
    pub(super) fn new(dat: &'a Dat) -> Self {
        Self {
            dat,
            gems: ExportedGems::default(),
            template: "",
            no_gem: false,
            add_skill_types: None,
            from: None,
            minion_list: None,
            skill: None,
            set: None,
        }
    }

    fn skill_mut(&mut self, directive: &str) -> Result<&mut Skill<'a>, String> {
        self.skill
            .as_mut()
            .ok_or_else(|| format!("Skills/{}.txt: #{directive} without #skill", self.template))
    }

    fn set_mut(&mut self, directive: &str) -> Result<&mut Set, String> {
        self.set
            .as_mut()
            .ok_or_else(|| format!("Skills/{}.txt: #{directive} without #set", self.template))
    }

    fn skill_end(&mut self, out: &mut String) -> Result<(), String> {
        let skill = self.skill.take().ok_or("#skillEnd without #skill")?;
        if skill.set_index > 1 {
            out.push_str("\t}\n");
        }
        out.push('}');
        self.from = None;
        self.minion_list = None;
        Ok(())
    }

    /// `#mods`: writes the stat set. Upstream skips a `#mods` without a `#set`.
    fn mods(&mut self, args: &str, out: &mut String) {
        let Some(set) = self.set.take() else {
            return;
        };
        if !args.contains("noBaseFlags") {
            out.push_str("\t\t\tbaseFlags = {\n");
            for (flag, value) in &set.flags {
                let rules = set
                    .rules
                    .get(flag)
                    .map_or_else(String::new, |rules| format!(" -- {}", rules.join(", ")));
                let _ = writeln!(out, "\t\t\t\t{flag} = {value},{rules}");
            }
            out.push_str("\t\t\t},\n");
        }
        if !args.contains("noBaseMods") {
            write_base_mods(out, "\t\t\t", &set.mods);
        }
        if !args.contains("noStats") {
            write_stats(
                out,
                "\t\t\t",
                &set.constant_stats,
                &set.stats,
                &set.not_minion_stats,
            );
        }
        if !args.contains("noLevels") {
            out.push_str("\t\t\tlevels = {\n");
            let order = [
                LevelPart::Values,
                LevelPart::Extra,
                LevelPart::Interpolation,
                LevelPart::ActorLevel,
            ];
            for level in &set.levels {
                level.write(out, "\t\t\t\t", &order);
            }
            out.push_str("\t\t\t},\n");
        }
        out.push_str("\t\t},\n");
    }
}

impl Directives for Poe2Skills<'_> {
    fn run(&mut self, name: &str, args: &str, out: &mut String) -> Result<bool, String> {
        match name {
            "noGem" => self.no_gem = true,
            "hideFromSideBar" => out.push_str("\thideFromSideBar = true,\n"),
            "addSkillTypes" => self.add_skill_types = Some(words(args)),
            "skill" => {
                let state = skill::SkillState {
                    no_gem: self.no_gem,
                    add_skill_types: self.add_skill_types.take(),
                    from: self.from.as_deref(),
                    minion_list: self.minion_list.as_deref(),
                };
                self.no_gem = false;
                let skill =
                    Skill::start(self.dat, &mut self.gems, self.template, args, state, out)?;
                self.skill = Some(skill);
            }
            "skillEnd" => self.skill_end(out)?,
            "set" => {
                let dat = self.dat;
                let template = self.template;
                let skill = self.skill_mut(name)?;
                self.set = Some(Set::start(dat, template, skill, args, out)?);
            }
            "from" => self.from = Some(args.to_owned()),
            "minionList" => self.minion_list = Some(words(args)),
            "flags" => {
                let minion_list = self.minion_list.as_ref().map(Vec::len);
                let template = self.template;
                let skill = self.skill.as_ref().ok_or("#flags without #skill")?;
                let set = self.set.as_mut().ok_or("#flags without #set")?;
                flags::apply(template, skill, set, minion_list, args)?;
            }
            "baseMod" => self.set_mut(name)?.mods.push(args.to_owned()),
            "mods" => self.mods(args, out),
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn start_template(&mut self, name: &'static str) {
        self.template = name;
    }

    fn gems(&self) -> &ExportedGems {
        &self.gems
    }
}

fn words(args: &str) -> Vec<String> {
    letter_runs(args).into_iter().map(str::to_owned).collect()
}

/// The `Id` texts of rows, for the type sets of the flag inference.
fn ids(rows: &[Row<'_>]) -> Result<Vec<String>, String> {
    rows.iter().map(|row| row.str("Id")).collect()
}

/// A stat of a level row: its id and whether a minion cannot have it.
#[derive(Clone)]
struct Stat {
    id: String,
    not_minion: bool,
}

impl Stat {
    fn read(row: Row<'_>) -> Result<Self, String> {
        Ok(Self {
            id: row.str("Id")?,
            not_minion: row.flag("CannotGrantToMinion")?,
        })
    }

    fn list(row: Row<'_>, column: &str) -> Result<Vec<Self>, String> {
        row.links(column, "Stats")?
            .into_iter()
            .map(Self::read)
            .collect()
    }
}

/// Stat sums for the flag inference, by stat id.
type StatTotals = BTreeMap<String, f64>;
