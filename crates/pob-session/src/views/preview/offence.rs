//! The Offence row of the Preview tab: DPS, speed, crit, and hit chance of the player or of the
//! minion of the main skill.

use super::{PreviewStat, Stats, format_percent, read_finite, read_first_finite};
use crate::views::BuildView;
use crate::views::compare::grouped_number;
use pob_build::SidebarBlocks;

/// Lower speeds are float noise of a skill that does not attack or cast.
const SPEED_MIN: f64 = 0.001;
const CRIT_CHANCE_MIN: f64 = 20.;
const CRIT_MULTI_MIN: f64 = 1.;
const DPS_DIGITS: usize = 1;
const SPEED_DIGITS: usize = 2;

fn is_positive(stats: &Stats, key: &str) -> bool {
    read_finite(stats, key).is_some_and(|value| value > 0.)
}

/// Whether the offence of the main skill is the offence of its minion.
fn has_minion_offence(build: &BuildView) -> bool {
    build
        .sidebar
        .minion
        .as_ref()
        .is_some_and(|blocks| !blocks.is_empty())
        || is_positive(&build.stats, "Minion.CombinedDPS")
        || is_positive(&build.stats, "Minion.TotalDPS")
}

fn actor_stat(stats: &Stats, key: &str, minion: bool) -> Option<f64> {
    if minion {
        read_finite(stats, &format!("Minion.{key}"))
    } else {
        read_finite(stats, key)
    }
}

fn dps_stat(stats: &Stats, keys: &[&'static str], label: &'static str) -> Option<PreviewStat> {
    let value = read_first_finite(stats, keys).filter(|value| *value > 0.)?;
    let key = keys.first().copied().unwrap_or(label);
    Some(PreviewStat::single(
        key,
        label,
        grouped_number(value, DPS_DIGITS),
    ))
}

fn dps(stats: &Stats, minion: bool) -> Option<PreviewStat> {
    dps_stat(stats, &["FullDPS"], "Full DPS")
        .or_else(|| {
            minion
                .then(|| {
                    dps_stat(
                        stats,
                        &["Minion.CombinedDPS", "Minion.TotalDPS"],
                        "Minion DPS",
                    )
                })
                .flatten()
        })
        .or_else(|| dps_stat(stats, &["CombinedDPS", "TotalDPS"], "Combined DPS"))
}

fn sidebar_label(blocks: Option<&SidebarBlocks>, key: &str) -> Option<String> {
    blocks?
        .iter()
        .flatten()
        .find(|row| row.key == key)
        .map(|row| row.label.clone())
}

/// The sidebar label of the speed of the actor, such as `Effective Trigger Rate`.
fn speed_label(build: &BuildView, minion: bool) -> Option<String> {
    if minion {
        sidebar_label(build.sidebar.minion.as_ref(), "Minion.Speed")
    } else {
        sidebar_label(Some(&build.sidebar.player), "Speed")
    }
}

fn speed(build: &BuildView, minion: bool) -> Option<PreviewStat> {
    let value = actor_stat(&build.stats, "Speed", minion).filter(|value| *value > SPEED_MIN)?;
    Some(
        PreviewStat::single("Speed", "Speed", grouped_number(value, SPEED_DIGITS))
            .titled(speed_label(build, minion)),
    )
}

fn crit(stats: &Stats, minion: bool) -> Vec<PreviewStat> {
    let Some(chance) = actor_stat(stats, "CritChance", minion).filter(|c| *c >= CRIT_CHANCE_MIN)
    else {
        return Vec::new();
    };
    let mut items = vec![PreviewStat::single(
        "CritChance",
        "Crit Chance",
        format_percent(chance),
    )];
    if let Some(multi) =
        actor_stat(stats, "CritMultiplier", minion).filter(|multi| *multi >= CRIT_MULTI_MIN)
    {
        items.push(PreviewStat::single(
            "CritMultiplier",
            "Crit Multiplier",
            format_percent(multi * 100.),
        ));
    }
    items
}

fn hit_chance(stats: &Stats, minion: bool) -> Option<PreviewStat> {
    let value = actor_stat(stats, "HitChance", minion).filter(|value| *value > 0.)?;
    Some(PreviewStat::single(
        "HitChance",
        "Hit Chance",
        format_percent(value),
    ))
}

/// The offence stats of the main skill.
pub(super) fn offence_stats(build: &BuildView) -> Vec<PreviewStat> {
    let minion = has_minion_offence(build);
    let stats = &build.stats;
    let mut items: Vec<PreviewStat> = dps(stats, minion)
        .into_iter()
        .chain(speed(build, minion))
        .collect();
    items.extend(crit(stats, minion));
    items.extend(hit_chance(stats, minion));
    items
}
