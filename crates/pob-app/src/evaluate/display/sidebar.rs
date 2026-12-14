//! Rows of the stat sidebar (`Build.lua` `RefreshStatList` and `AddDisplayStatList`).

use pob_core::{FullDpsPart, Game};
use pob_data_gen::display::{
    DisplayData, DisplayLine, DisplayNote, DisplayStat, NumberFormat, StatSuffix, group_thousands,
};
use serde::Serialize;

use super::actor::Actor;
use super::breakdowns::supported_breakdown;
use super::warnings;
use crate::evaluate::{AllocationCounts, UnifiedCalcOutput};

/// The stat that starts a section of the sidebar, and the title of the section. Upstream has gaps
/// and no titles. A gap without a title here stays a gap.
const SECTION_STARTS: &[(&str, &str)] = &[
    ("Str", "Attributes"),
    ("TotalEHP", "Survivability"),
    ("Nightguard", "Pools"),
    ("Spirit", "Pools"),
    ("Life", "Pools"),
    ("Evasion", "Defences"),
    ("FireResist", "Resistances"),
    ("EffectiveMovementSpeedMod", "Movement"),
    ("FullDPS", "Full DPS"),
];
const FIRST_SECTION: &str = "Offence";

/// Pools that a skill cost can exceed: the name in the warning, and the output with the skills.
const COST_WARNINGS: &[(&str, &str)] = &[
    ("Life", "LifeCostWarningList"),
    ("Mana", "ManaCostWarningList"),
    ("Runic Ward", "WardCostWarningList"),
    ("Rage", "RageCostWarningList"),
    ("Energy Shield", "ESCostWarningList"),
    ("Unreserved life%", "LifePercentCostPercentCostWarningList"),
    ("Unreserved Mana%", "ManaPercentCostPercentCostWarningList"),
];

/// Outputs that are true when a warning applies.
const FLAG_WARNINGS: &[(&str, &str)] = &[
    (
        "EternalLifeWarning",
        "You cannot pay Life costs of skills while You have Energy Shield and have Eternal Life \
         allocated",
    ),
    (
        "VixensTooMuchCastSpeedWarn",
        "You may have too much cast speed or too little cooldown reduction to effectively use \
         Vixen's Curse replacement",
    ),
    (
        "VixenModeNoVixenGlovesWarn",
        "Vixen's calculation mode for Doom Blast is selected but you do not have Vixen's \
         Entrapment Embroidered Gloves equipped",
    ),
];

/// The sidebar of a build.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SidebarView {
    /// Sections of the minion of the main skill. Empty without a minion.
    pub minion: Vec<SidebarSection>,
    /// Sections of the player.
    pub player: Vec<SidebarSection>,
    /// Whether the main skill cannot be used.
    pub skill_disabled: bool,
    /// Problems of the build.
    pub warnings: Vec<String>,
}

/// A section of the sidebar with at least one row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SidebarSection {
    /// Title.
    pub title: String,
    /// Rows in blocks, with a gap between two blocks.
    pub blocks: Vec<Vec<SidebarRow>>,
}

/// A row of the sidebar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SidebarRow {
    /// Output name, such as `Life` or `Minion.Life`.
    pub key: String,
    /// Label.
    pub label: String,
    /// Upstream color name of the label.
    pub color: Option<String>,
    /// Formatted value.
    pub text: String,
    /// Text in parentheses after the value.
    pub note: Option<String>,
    /// Line under a Full DPS skill row: the part of the skill, or the minion and its skill
    /// (`skillPart`). `None` for other rows.
    pub skill_part: Option<String>,
    /// The skill that has the best effect of a Full DPS row, on a line after the `skill_part`
    /// line (`skillData.source`, shown as "from X"). `None` for other rows.
    pub source: Option<String>,
    /// Whether the value is bad, such as a negative resistance or a cost that is too high.
    pub negative: bool,
    /// Output name of the breakdown of the value.
    pub breakdown: Option<String>,
    /// Factor from a difference of the output to the difference that shows.
    pub scale: f64,
    /// Whether a decrease is an improvement.
    pub lower_is_better: bool,
}

/// Returns the sidebar of a calculation of a build with the point counts `points`.
#[must_use]
pub fn sidebar_view(
    data: &DisplayData,
    output: &UnifiedCalcOutput,
    points: &AllocationCounts,
) -> SidebarView {
    let mut view = SidebarView {
        skill_disabled: output.skill.has_flag("disable"),
        ..SidebarView::default()
    };
    if let Some(minion) = Actor::minion(output) {
        view.minion = ActorSidebar::new(data.game, minion).sections(&data.minion_sidebar);
        add_warnings(&mut view.warnings, &data.minion_sidebar, &minion);
    }
    let player = Actor::player(output);
    view.player = ActorSidebar::new(data.game, player).sections(&data.sidebar);
    add_warnings(&mut view.warnings, &data.sidebar, &player);
    let calc_warnings = &output.calc_warnings;
    let later = warnings::aspect_warning(calc_warnings)
        .into_iter()
        .chain(warnings::item_warnings(data.game, calc_warnings))
        .chain(points.warnings());
    add_new(&mut view.warnings, later);
    view
}

fn add_warnings(warnings: &mut Vec<String>, lines: &[DisplayLine], actor: &Actor<'_>) {
    let stats = lines.iter().filter_map(|line| match line {
        DisplayLine::Stat(stat) | DisplayLine::Comparison(stat) => Some(stat),
        _ => None,
    });
    let found = stats
        .filter_map(|stat| stat_warning(stat, actor))
        .chain(cost_warnings(actor))
        .chain(flag_warnings(actor));
    add_new(warnings, found);
}

/// Adds the warnings that are not in the list yet (`InsertIfNew`).
fn add_new(warnings: &mut Vec<String>, found: impl IntoIterator<Item = String>) {
    for warning in found {
        if !warnings.contains(&warning) {
            warnings.push(warning);
        }
    }
}

fn cost_warnings(actor: &Actor<'_>) -> impl Iterator<Item = String> {
    COST_WARNINGS.iter().filter_map(|&(pool, list)| {
        let skills = actor.text(list)?;
        let pool = if pool == "Mana" && actor.flag("EnergyShieldProtectsMana") {
            "Energy Shield and Mana"
        } else {
            pool
        };
        Some(format!("You do not have enough {pool} to use: {skills}"))
    })
}

fn flag_warnings(actor: &Actor<'_>) -> impl Iterator<Item = String> {
    FLAG_WARNINGS
        .iter()
        .filter(|(name, _)| actor.flag(name))
        .map(|&(_, warning)| warning.to_owned())
}

/// The output name of a stat.
fn stat_name(stat: &DisplayStat) -> String {
    match &stat.child_stat {
        Some(child) => format!("{}.{child}", stat.stat),
        None => stat.stat.clone(),
    }
}

/// Whether the skill has the flags that the stat needs.
pub(super) fn has_flags(stat: &DisplayStat, actor: &Actor<'_>) -> bool {
    let set = |name: &String| actor.skill.has_flag(name);
    stat.flag.as_ref().is_none_or(set) && !stat.not_flag.as_ref().is_some_and(set)
}

/// The warning of a stat. A stat that is zero can have one too.
fn stat_warning(stat: &DisplayStat, actor: &Actor<'_>) -> Option<String> {
    let warn = stat.warn_func.as_ref()?;
    if !has_flags(stat, actor) {
        return None;
    }
    let value = actor.number(&stat_name(stat))?;
    if let Some(condition) = &stat.cond_func
        && !condition.holds(value, actor)
    {
        return None;
    }
    warn.text(value, actor)
}

/// The value of a stat that shows.
fn shown_value(stat: &DisplayStat, actor: &Actor<'_>) -> Option<f64> {
    if !has_flags(stat, actor) {
        return None;
    }
    let value = actor.number(&stat_name(stat))?;
    let shows = match &stat.cond_func {
        Some(condition) => condition.holds(value, actor),
        None => value != 0.0,
    };
    shows.then_some(value)
}

struct ActorSidebar<'a> {
    game: Game,
    actor: Actor<'a>,
    /// `PoE` 1 removes the zeros at the end of a fraction, and shows one decimal place of the
    /// skills in Full DPS.
    strip_zeros: bool,
}

impl<'a> ActorSidebar<'a> {
    fn new(game: Game, actor: Actor<'a>) -> Self {
        Self {
            game,
            actor,
            strip_zeros: game == Game::Poe1,
        }
    }

    fn sections(&self, lines: &[DisplayLine]) -> Vec<SidebarSection> {
        let mut sections = vec![SidebarSection {
            title: FIRST_SECTION.to_owned(),
            blocks: vec![Vec::new()],
        }];
        for line in lines {
            self.add_line(&mut sections, line);
        }
        for section in &mut sections {
            section.blocks.retain(|block| !block.is_empty());
        }
        sections.retain(|section| !section.blocks.is_empty());
        sections
    }

    fn add_line(&self, sections: &mut Vec<SidebarSection>, line: &DisplayLine) {
        let rows = match line {
            DisplayLine::Stat(stat) if stat.stat == "SkillDPS" => self.skill_rows(),
            DisplayLine::Stat(stat) => {
                start_section(sections, &stat.stat);
                self.stat_row(stat).into_iter().collect()
            }
            DisplayLine::Note(note) => self.note_row(note).into_iter().collect(),
            DisplayLine::Comparison(_) => Vec::new(),
            DisplayLine::Gap => {
                if let Some(section) = sections.last_mut() {
                    section.blocks.push(Vec::new());
                }
                return;
            }
        };
        if let Some(block) = sections
            .last_mut()
            .and_then(|section| section.blocks.last_mut())
        {
            block.extend(rows);
        }
    }

    fn stat_row(&self, stat: &DisplayStat) -> Option<SidebarRow> {
        let value = shown_value(stat, &self.actor)?;
        let name = stat_name(stat);
        let format = stat.fmt.as_ref()?;
        Some(SidebarRow {
            key: self.actor.key(&name),
            label: stat.label.clone(),
            color: stat.color.clone(),
            text: format.format(stat.scale.apply(value), self.strip_zeros),
            note: self.note(stat, value),
            skill_part: None,
            source: None,
            negative: self.is_negative(stat, value),
            breakdown: self.breakdown(stat.breakdown.as_deref().unwrap_or(&name)),
            scale: stat.scale.factor(),
            lower_is_better: stat.lower_is_better,
        })
    }

    /// The output whose breakdown explains the output `name`.
    fn breakdown(&self, name: &str) -> Option<String> {
        supported_breakdown(self.game, &self.actor.key(name)).map(str::to_owned)
    }

    fn note(&self, stat: &DisplayStat, value: f64) -> Option<String> {
        let over_cap = stat
            .over_cap_stat
            .as_ref()
            .and_then(|name| self.actor.number(name))
            .filter(|&over| over > 0.0);
        if let Some(over) = over_cap {
            return Some(format!("+{:.0}%", over.trunc()));
        }
        if let Some(condition) = &stat.suffix_cond_func
            && !condition.holds(value, &self.actor)
        {
            return None;
        }
        match stat.suffix.as_ref()? {
            StatSuffix::Text(text) => Some(text.clone()),
            StatSuffix::Function(function) => function.text(value, &self.actor),
        }
    }

    fn is_negative(&self, stat: &DisplayStat, value: f64) -> bool {
        value < 0.0
            || (stat.label == "Unreserved Life" && value == 0.0)
            || self.actor.flag(&format!("{}Warning", stat.stat))
            || (stat.warn_color && stat_warning(stat, &self.actor).is_some())
    }

    fn note_row(&self, note: &DisplayNote) -> Option<SidebarRow> {
        note.cond_func.holds(&self.actor).then_some(())?;
        let value = self.actor.number(&note.label_stat)?;
        Some(SidebarRow {
            breakdown: self.breakdown(&note.label_stat),
            // The numeric row of the stat has the stat key, so this label-only row has its own.
            key: format!("{}:{}", self.actor.key(&note.label_stat), note.val),
            label: note.label.clone(),
            color: note.color.clone(),
            text: format!("{}%", group_thousands(&value.to_string())),
            note: Some(note.val.clone()),
            skill_part: None,
            source: None,
            negative: false,
            scale: 1.0,
            lower_is_better: false,
        })
    }

    /// The parts of Full DPS, with the strongest first.
    fn skill_rows(&self) -> Vec<SidebarRow> {
        let places = usize::from(self.strip_zeros);
        let Ok(format) = NumberFormat::try_from(format!(".{places}f")) else {
            return Vec::new();
        };
        let mut parts: Vec<_> = self.actor.calculation().full_dps_parts.iter().collect();
        parts.sort_by(|a, b| b.dps.total_cmp(&a.dps));
        parts
            .into_iter()
            .enumerate()
            .map(|(index, part)| SidebarRow {
                key: format!("SkillDPS:{index}"),
                label: skill_label(part),
                color: Some("CUSTOM".to_owned()),
                text: format.format(part.dps, self.strip_zeros),
                note: None,
                skill_part: part.skill_part.clone(),
                source: part.source.clone(),
                negative: false,
                breakdown: self.breakdown("FullDPS"),
                scale: 1.0,
                lower_is_better: false,
            })
            .collect()
    }
}

/// The label of a part of Full DPS: the count of two or more, the name, and the trigger.
fn skill_label(part: &FullDpsPart) -> String {
    let trigger = part
        .trigger
        .as_deref()
        .filter(|trigger| !trigger.is_empty())
        .map_or_else(String::new, |trigger| format!(" ({trigger})"));
    if part.count >= 2.0 {
        format!("{}x {}{trigger}", part.count, part.name)
    } else {
        format!("{}{trigger}", part.name)
    }
}

/// Starts the section that the stat `name` starts.
fn start_section(sections: &mut Vec<SidebarSection>, name: &str) {
    let Some((_, title)) = SECTION_STARTS.iter().find(|(start, _)| *start == name) else {
        return;
    };
    if sections.last().is_some_and(|last| last.title == *title) {
        return;
    }
    sections.push(SidebarSection {
        title: (*title).to_owned(),
        blocks: vec![Vec::new()],
    });
}
