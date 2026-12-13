//! Decay skill data, which can come from an unselected stat set.

use std::collections::{BTreeMap, BTreeSet};

use pob_data_gen::game_data::{SkillDef, StatSetDef};

use super::super::{EntryMergeCtx, SkillSetup};
use super::instance_stats;
use crate::calc::stat_map::{self, Sink};

const RATE_STATS: [&str; 2] = [
    "base_decay_to_inflict_per_minute",
    "base_decay_to_consume_per_minute",
];

#[derive(Debug, Default, Clone, Copy)]
pub(in crate::calc) struct Rates {
    pub inflicted: f64,
    pub removed: f64,
}

impl Rates {
    fn from_data(data: &BTreeMap<String, f64>) -> Option<Self> {
        let inflicted = data.get("decayPerSecond");
        let removed = data.get("decayRemovedPerSecond");
        (inflicted.is_some() || removed.is_some()).then(|| Self {
            inflicted: inflicted.copied().unwrap_or(0.0),
            removed: removed.copied().unwrap_or(0.0),
        })
    }

    pub(in crate::calc) fn of(setup: &SkillSetup) -> Self {
        Self::from_data(&setup.data).unwrap_or(setup.alternate_decay)
    }
}

fn has_rate_stats(set: &StatSetDef) -> bool {
    set.stat_keys
        .iter()
        .chain(set.constant_stats.iter().map(|stat| &stat.key))
        .any(|key| RATE_STATS.contains(&key.as_str()))
}

pub(in crate::calc) fn has_rates(skill: &SkillDef) -> bool {
    skill.stat_sets.iter().any(has_rate_stats)
}

pub(in crate::calc::skill) fn alternate_rates(
    skill: &SkillDef,
    (level, quality): (u32, u32),
    ctx: &EntryMergeCtx<'_>,
    setup: &SkillSetup,
) -> Rates {
    if skill.stat_sets.len() <= 1 || Rates::from_data(&setup.data).is_some() {
        return Rates::default();
    }
    let Some(set) = skill.stat_sets.iter().find(|set| has_rate_stats(set)) else {
        return Rates::default();
    };
    let actor_level = ctx.options.minion.map(|minion| f64::from(minion.level));
    let mut stats = instance_stats(
        skill,
        set,
        level,
        quality,
        ctx.options.include_alt_quality,
        ctx.base,
        actor_level,
    );
    stats.retain(|key, _| RATE_STATS.contains(&key.as_str()));
    let mut alternate = SkillSetup::default();
    let mut sink = Sink {
        owner_name: ctx.owner_name,
        source: &skill.id,
        types: ctx.types,
        collect_globals: false,
        only_globals: false,
        is_active_skill: true,
        selected_globals: BTreeSet::new(),
        setup: &mut alternate,
    };
    stat_map::merge_stats(set, &stats, ctx.constants, &mut sink);
    Rates::from_data(&alternate.data).unwrap_or_default()
}
