//! The buffs, debuffs, and curses of a calculation with their modifiers, which the Calcs tab lists
//! (`Calcs.lua` in `CALCS` mode).

use std::collections::BTreeMap;

use crate::MINION_STAT_PREFIX;
use crate::breakdown::{BreakdownEntry, Breakdowns, CalcBreakdown, ModMetadata};
use crate::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};

/// The buffs on an actor, and the debuffs and curses on the enemy, each with its modifiers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActorEffects {
    /// Buffs on the actor, by name (`env.buffs`).
    pub buffs: BTreeMap<String, Vec<Mod>>,
    /// Debuffs on the enemy, by name (`env.debuffs`).
    pub debuffs: BTreeMap<String, Vec<Mod>>,
    /// Curses on the enemy, in slot order (`env.curseSlots`).
    pub curses: Vec<(String, Vec<Mod>)>,
}

impl ActorEffects {
    /// The buffs in name order (`BuffList`).
    #[must_use]
    pub fn buff_list(&self) -> String {
        let names: Vec<&str> = self.buffs.keys().map(String::as_str).collect();
        names.join(", ")
    }

    /// The debuffs in name order with their stacks, then the curses (`CurseList`).
    #[must_use]
    pub fn curse_list(&self) -> String {
        let debuffs = self.debuffs.iter().map(|(name, mods)| {
            let stacks = stack_total(name, mods);
            if stacks > 0.0 {
                let plural = if stacks > 1.0 { "s" } else { "" };
                format!("{name} ({stacks} stack{plural})")
            } else {
                name.clone()
            }
        });
        let curses = self.curses.iter().map(|(name, _)| name.clone());
        debuffs.chain(curses).collect::<Vec<_>>().join(", ")
    }

    /// `breakdown.SkillBuffs`: the modifiers of the buffs with their values on the actor `db`,
    /// whose outputs are `stats`.
    #[must_use]
    pub fn skill_buffs(&self, db: &dyn ModStore, stats: &BTreeMap<String, f64>) -> CalcBreakdown {
        let cfg = EvalConfig {
            stats: stats
                .iter()
                .map(|(name, value)| (name.clone(), *value))
                .collect(),
            ..EvalConfig::default()
        };
        mod_list(db, &cfg, self.buffs.values().flatten())
    }

    /// `breakdown.SkillDebuffs`: the modifiers of the debuffs and the curses with their values on
    /// the enemy `enemy`.
    #[must_use]
    pub fn skill_debuffs(&self, enemy: &dyn ModStore) -> CalcBreakdown {
        let curses = self.curses.iter().flat_map(|(_, mods)| mods);
        let cfg = EvalConfig::default();
        mod_list(enemy, &cfg, self.debuffs.values().flatten().chain(curses))
    }

    /// Records `breakdown.SkillBuffs` and `SkillDebuffs` of the player with the modifiers `db`
    /// and the outputs `stats`, and `Minion.SkillDebuffs`, which are those of the player, when
    /// `has_minion` (`Calcs.lua:781-879`).
    pub fn record_player(
        &self,
        b: &mut Breakdowns,
        (db, enemy): (&dyn ModStore, &dyn ModStore),
        stats: &BTreeMap<String, f64>,
        has_minion: bool,
    ) {
        let debuffs = self.skill_debuffs(enemy);
        if has_minion {
            b.set_breakdown(format!("{MINION_STAT_PREFIX}SkillDebuffs"), debuffs.clone());
        }
        b.set_breakdown("SkillBuffs", self.skill_buffs(db, stats));
        b.set_breakdown("SkillDebuffs", debuffs);
    }
}

/// The modifiers `mods` with a value other than 0 on `db`, which reads the stats that it lacks
/// from `cfg` (`Calcs.lua:781-825`).
fn mod_list<'m>(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    mods: impl Iterator<Item = &'m Mod>,
) -> CalcBreakdown {
    let values = mods.filter_map(|m| Some((m, db.eval_mod(m, cfg)?)));
    CalcBreakdown {
        mods: entries(values),
        ..CalcBreakdown::default()
    }
}

/// The modifiers of `names` of the type `mod_type`, or of each type, on `db` with their values
/// (`ModStore:Tabulate`), for the `modList` of a breakdown.
#[must_use]
pub fn tabulated_mods(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    mod_type: Option<ModType>,
    names: &[&str],
) -> Vec<BreakdownEntry> {
    let rows = db.tabulate(mod_type, names, cfg);
    entries(rows.iter().map(|row| (&row.source_mod, row.value.clone())))
}

/// The rows of a `modList` with a value other than 0, in the order of the Calcs tab: by name,
/// then by value, each from the highest (`AddModSection`).
fn entries<'m>(values: impl Iterator<Item = (&'m Mod, ModValue)>) -> Vec<BreakdownEntry> {
    let mut entries: Vec<BreakdownEntry> = values
        .filter_map(|(m, value)| {
            let value = match value {
                ModValue::Number(value) if value != 0.0 => value,
                ModValue::Number(_) | ModValue::Bool(false) => return None,
                ModValue::Bool(true) => 1.0,
                ModValue::Text(_) | ModValue::ListEntry(_) => 0.0,
            };
            Some(BreakdownEntry {
                mod_name: m.name.clone(),
                mod_type: m.mod_type,
                value,
                source: m.source.clone().unwrap_or_default(),
                primary: false,
                meta: ModMetadata::from_mod(m),
            })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.mod_name
            .cmp(&a.mod_name)
            .then_with(|| b.value.total_cmp(&a.value))
    });
    entries
}

/// The stacks of the debuff `name`: the sum of its `Multiplier:<name>Stack` modifiers.
#[must_use]
pub fn stack_total(name: &str, mods: &[Mod]) -> f64 {
    let stack = format!("Multiplier:{name}Stack");
    mods.iter()
        .filter(|m| m.name == stack && m.mod_type == ModType::Base)
        .filter_map(|m| m.value.as_number())
        .sum()
}
