//! What the user has to fix. Each problem is a fact of the build or a warning of the calculation,
//! with the way to the page that fixes it.

pub(super) mod list;
#[cfg(test)]
mod tests;

use pob_build::AllocationCounts;
use pob_format::localize_number;
use pob_session::BuildView;
use pob_session::views::items::pool::{socketed_ids, unused_item_ids};
use rubigo::IconName;

use crate::header::point_summary::is_over;
use crate::rail::Page;
use crate::tabs::TabId;

/// The output names and the names of the attributes.
const ATTRIBUTES: [(&str, &str); 4] = [
    ("Str", "Strength"),
    ("Dex", "Dexterity"),
    ("Int", "Intelligence"),
    ("Omni", "Omniscience"),
];
/// The damage types whose resistances have a cap.
const RESISTANCES: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];
const GEAR_PAGE: Page = Page::Tab(TabId::Items);
const TREE_PAGE: Page = Page::Tab(TabId::Tree);
const SKILLS_PAGE: Page = Page::Tab(TabId::Skills);

/// The start of the warning of an attribute that the character lacks.
const REQUIREMENT_WARNING: &str = "You do not meet the ";
const SPIRIT_WARNING: &str = "Your unreserved Spirit";
const PASSIVE_POINTS_WARNING: &str = "You have too many passive points";

/// Text in the warnings that another page than Calcs fixes.
const WARNING_PAGES: [(&str, Page); 15] = [
    ("passive points", TREE_PAGE),
    ("ascendancy points", TREE_PAGE),
    ("eapon set", TREE_PAGE),
    ("requirement of", GEAR_PAGE),
    ("jewel limit", GEAR_PAGE),
    ("augment limit", GEAR_PAGE),
    ("missing an anoint", GEAR_PAGE),
    ("charms", GEAR_PAGE),
    ("Vixen's", GEAR_PAGE),
    ("too many", SKILLS_PAGE),
    ("Aspect skill", SKILLS_PAGE),
    ("unreserved", SKILLS_PAGE),
    ("to use:", SKILLS_PAGE),
    ("Precise Technique", TREE_PAGE),
    ("Eternal Life", TREE_PAGE),
];

/// How the user fixes a problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemFix {
    /// Go to the page that has the subject of the problem.
    Open(Page),
    /// Copy the passive tree to the current tree version.
    UpdateTree,
}

impl ProblemFix {
    /// The icon of the button.
    const fn icon(self) -> IconName {
        match self {
            Self::Open(page) => page.icon(),
            Self::UpdateTree => TREE_PAGE.icon(),
        }
    }
}

/// One problem of the build.
#[derive(Debug, Clone)]
pub(super) struct Problem {
    icon: IconName,
    text: String,
    /// The label of the button.
    action: String,
    fix: ProblemFix,
}

impl Problem {
    /// A problem that the user fixes on `page`.
    fn on(page: Page, icon: IconName, text: String) -> Self {
        Self {
            icon,
            text,
            action: format!("Open {}", page.label()),
            fix: ProblemFix::Open(page),
        }
    }
}

/// The problems of `build`, with the limits that it breaks first.
pub(super) fn problems(build: &BuildView) -> Vec<Problem> {
    let attributes = attribute_problems(build);
    let spirit = spirit_problem(build);
    let too_many_points = build.allocation_counts.as_ref().and_then(too_many_points);
    // A warning without its numbers does not show again next to the row that has them.
    let is_covered = |warning: &str| {
        (!attributes.is_empty() && warning.starts_with(REQUIREMENT_WARNING))
            || (spirit.is_some() && warning.starts_with(SPIRIT_WARNING))
            || (too_many_points.is_some() && warning.starts_with(PASSIVE_POINTS_WARNING))
    };
    let warnings: Vec<Problem> = build
        .sidebar
        .warnings
        .iter()
        .filter(|warning| !is_covered(warning))
        .map(|warning| warning_problem(warning))
        .collect();
    let level = too_many_points.is_none().then(|| level_problem(build));
    too_many_points
        .into_iter()
        .chain(attributes)
        .chain(spirit)
        .chain(warnings)
        .chain(resistance_problem(build))
        .chain(level.flatten())
        .chain(unused_ascendancy(build))
        .chain(old_tree(build))
        .chain(unused_items(build))
        .collect()
}

fn warning_problem(warning: &str) -> Problem {
    let page = WARNING_PAGES
        .iter()
        .find(|(text, _)| warning.contains(text))
        .map_or(Page::Tab(TabId::Calcs), |(_, page)| *page);
    Problem::on(page, IconName::TriangleAlert, warning.to_owned())
}

/// `value` without decimals, in the number format of the user.
fn whole(value: f64) -> String {
    localize_number(&format!("{value:.0}"))
}

/// `count` of `one`, or of `one` with an `s`.
fn counted(count: usize, one: &str) -> String {
    if count == 1 {
        format!("1 {one} is")
    } else {
        format!("{count} {one}s are")
    }
}

fn stat(build: &BuildView, key: &str) -> f64 {
    build.stats.get(key).copied().unwrap_or(0.)
}

/// The attributes that are lower than the gear and the gems need.
fn attribute_problems(build: &BuildView) -> Vec<Problem> {
    ATTRIBUTES
        .iter()
        .filter_map(|(key, name)| {
            let (has, needs) = (stat(build, key), stat(build, &format!("Req{key}")));
            (needs > has).then(|| {
                let start = format!("{REQUIREMENT_WARNING}{name} requirement of ");
                let of = build
                    .sidebar
                    .warnings
                    .iter()
                    .find_map(|warning| warning.strip_prefix(&start))
                    .map_or_else(String::new, |names| format!(" for {names}"));
                let text = format!(
                    "{name} is {}, and you need {}{of}",
                    whole(has),
                    whole(needs)
                );
                Problem::on(GEAR_PAGE, IconName::Activity, text)
            })
        })
        .collect()
}

fn spirit_problem(build: &BuildView) -> Option<Problem> {
    let (spirit, unreserved) = (stat(build, "Spirit"), stat(build, "SpiritUnreserved"));
    (unreserved < 0.).then(|| {
        let text = format!(
            "Spirit is {} over the limit: {} used, {} available",
            whole(-unreserved),
            whole(spirit - unreserved),
            whole(spirit)
        );
        Problem::on(SKILLS_PAGE, IconName::Sparkles, text)
    })
}

/// The resistances below their caps, in one row. Chaos does not count for an immune character.
fn resistance_problem(build: &BuildView) -> Option<Problem> {
    let is_immune = build
        .sidebar
        .player
        .iter()
        .flatten()
        .any(|row| row.key == "ChaosResist:Immune");
    let low: Vec<(&str, String, String)> = RESISTANCES
        .into_iter()
        .filter(|name| !(*name == "Chaos" && is_immune))
        .filter_map(|name| {
            let key = format!("{name}Resist");
            let (value, cap) = (
                build.stats.get(&key)?,
                build.stats.get(&format!("{key}Max"))?,
            );
            (value < cap).then(|| (name, whole(*value), whole(*cap)))
        })
        .collect();
    let text = match low.as_slice() {
        [] => return None,
        [(name, value, cap)] => {
            format!("{name} resistance is {value}%, and the cap is {cap}%")
        }
        many => {
            let list: Vec<String> = many
                .iter()
                .map(|(name, value, cap)| format!("{} {value}% of {cap}%", name.to_lowercase()))
                .collect();
            format!(
                "{} resistances are below the cap: {}",
                many.len(),
                list.join(", ")
            )
        }
    };
    Some(Problem::on(GEAR_PAGE, IconName::Shield, text))
}

fn too_many_points(counts: &AllocationCounts) -> Option<Problem> {
    let max = counts.max_points as usize;
    is_over(counts.budget_points, max).then(|| {
        let text = format!(
            "{} too many: {} used, {} available",
            counted(counts.budget_points - max, "passive point"),
            counts.budget_points,
            max
        );
        Problem::on(TREE_PAGE, TREE_PAGE.icon(), text)
    })
}

/// The passive points that the level of the character gives, against the points of the tree.
/// Each level gives one point. The quest points of a character in the campaign are not known, so
/// the count of its unused points is a lower limit.
fn level_problem(build: &BuildView) -> Option<Problem> {
    let progress = &build.allocation_counts.as_ref()?.progress;
    let needed = progress.required_level;
    let text = if needed > build.level {
        format!(
            "The passive points need level {needed}, and the character is level {}",
            build.level
        )
    } else {
        let unused = usize::try_from(build.level - needed).ok()?;
        let text = format!("{} not used", counted(unused, "passive point"));
        match (unused, progress.act) {
            (0, _) => return None,
            (_, None) => text,
            (_, Some(_)) => format!("At least {text}"),
        }
    };
    Some(Problem::on(TREE_PAGE, TREE_PAGE.icon(), text))
}

/// The ascendancy points that a character of the endgame does not use.
fn unused_ascendancy(build: &BuildView) -> Option<Problem> {
    let counts = build.allocation_counts.as_ref()?;
    let unused = (counts.max_ascendancy as usize).saturating_sub(counts.ascendancy);
    (counts.progress.act.is_none() && unused > 0).then(|| {
        let text = format!("{} not used", counted(unused, "ascendancy point"));
        Problem::on(TREE_PAGE, TREE_PAGE.icon(), text)
    })
}

fn old_tree(build: &BuildView) -> Option<Problem> {
    let versions = build
        .sets
        .tree_versions
        .as_ref()
        .filter(|versions| versions.is_older())?;
    let label = |version: &str| {
        versions
            .options
            .iter()
            .find(|option| option.version == version)
            .map_or_else(|| version.to_owned(), |option| option.label.clone())
    };
    let target = label(&versions.target);
    Some(Problem {
        icon: IconName::RotateCcw,
        text: format!(
            "The tree is version {}, and the game is at {target}",
            label(&versions.active)
        ),
        action: format!("Update to {target}"),
        fix: ProblemFix::UpdateTree,
    })
}

fn unused_items(build: &BuildView) -> Option<Problem> {
    let unused = unused_item_ids(&build.all_items, &socketed_ids(&build.jewel_sockets)).len();
    (unused > 0).then(|| {
        let text = format!("{} in the build but in no slot", counted(unused, "item"));
        Problem::on(GEAR_PAGE, GEAR_PAGE.icon(), text)
    })
}
