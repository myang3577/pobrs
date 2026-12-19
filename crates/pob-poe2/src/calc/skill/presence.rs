//! Minions in the presence of the player, and the effects that count them (`CalcPerform.lua:1351`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use crate::calc::setup::Env;

/// What the enabled skills that summon minions give the player.
#[derive(Debug, Default)]
pub(in crate::calc) struct SummonedMinions {
    limits: MinionLimits,
    /// Ids of the skills that summon persistent minions.
    persistent: BTreeSet<String>,
    /// Ids of the persistent minion skills that create undead minions.
    undead: BTreeSet<String>,
    has_companion: bool,
}

impl SummonedMinions {
    /// Records a skill with the skill types `types` (`CalcPerform.lua:1462-1480`).
    pub(in crate::calc) fn add(&mut self, skill_id: &str, types: &BTreeSet<String>) {
        if types.contains("Minion") && types.contains("Persistent") {
            self.persistent.insert(skill_id.to_owned());
            if types.contains("CreatesUndeadMinion") {
                self.undead.insert(skill_id.to_owned());
            }
        }
        self.has_companion |= types.contains("CreatesCompanion");
    }

    /// Minion limits of the skills.
    pub(in crate::calc) fn limits(&mut self) -> &mut MinionLimits {
        &mut self.limits
    }

    /// Applies the counts of the minions to the player.
    pub(in crate::calc) fn apply(self, env: &mut Env) {
        let types = u32::try_from(self.persistent.len()).map_or(f64::MAX, f64::from);
        let state = &mut env.db.state;
        state.set_multiplier("PersistentMinionTypes", types);
        let undead = u32::try_from(self.undead.len()).map_or(f64::MAX, f64::from);
        state.set_multiplier("PersistentUndeadMinionTypes", undead);
        if self.has_companion {
            state.set_condition("HaveCompanion", true);
        }
        if self.limits.counted.len() == 1 {
            state.set_condition("OnlyMinion", true);
        }
        apply_minion_limits(env, self.limits);
    }
}

/// Limits of the minion types that enabled skills summon.
#[derive(Debug, Default)]
pub(in crate::calc) struct MinionLimits {
    /// Limit of the first skill of each type, which the minion counts use.
    counted: BTreeMap<String, f64>,
    /// Highest limit of each type, which the player output shows (`CalcPerform.lua:1349`).
    output: BTreeMap<String, f64>,
}

/// Records the minion limit of a skill whose minion has the limit stat `name`
/// (`CalcPerform.lua:1351-1353`). The first skill of each limit type counts for the minion
/// multipliers, as upstream counts each type once.
pub(in crate::calc) fn collect_minion_limits(
    player_db: &ModDB<'_>,
    name: &str,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    limits: &mut MinionLimits,
) {
    let base = skill_db.sum(ModType::Base, &[name], cfg);
    let limit = if let Some(ModValue::Number(value)) = player_db.override_val(&[name], cfg) {
        value
    } else {
        let scaled = base
            * (1.0 + skill_db.sum(ModType::Inc, &[name], cfg) / 100.0)
            * skill_db.more(&[name], cfg);
        scaled * skill_db.more(&["ActiveMinionLimit"], cfg)
    };
    // `CalcPerform.lua:1347-1359`: the unscoped base sum is published before the limit, and
    // the first skill of the type counts the published value, which is never negative.
    let unscoped_base = skill_db.sum(ModType::Base, &[name], &EvalConfig::default());
    let first = limit.floor().max(unscoped_base);
    let shown = limits.output.entry(name.to_owned()).or_insert(0.0);
    *shown = shown.max(first);
    limits.counted.entry(name.to_owned()).or_insert(*shown);
}

fn combat_mod(name: &str, mod_type: ModType, value: f64) -> Mod {
    Mod::number(name, mod_type, value).with_tag(ModTag::condition("Combat"))
}

/// Counts each minion type once for the minions in the presence of the player. The
/// `multiplierSummonedMinion` and `multiplierMinionsInPresence` options override the counts
/// (`ConfigOptions.lua:1041-1045`).
fn apply_minion_limits(env: &mut Env, limits: MinionLimits) {
    env.minion_limits = limits.output;
    for limit in limits.counted.into_values() {
        env.db.add_list(&[
            combat_mod("Multiplier:SummonedMinion", ModType::Base, limit),
            combat_mod("Multiplier:MinionPresenceCount", ModType::Base, limit),
        ]);
    }
    for (option, name) in [
        ("multiplierSummonedMinion", "Multiplier:SummonedMinion"),
        (
            "multiplierMinionsInPresence",
            "Multiplier:MinionPresenceCount",
        ),
    ] {
        if let Some(count) = env.config.number(option) {
            env.db
                .add_list(&[combat_mod(name, ModType::Override, count)]);
        }
    }
}

/// Replaces `Multiplier` tags that read the player (`actor = "player"`) with their value. The
/// enemy store has no player actor, so the tag cannot resolve later. `limitVar` reads from the
/// modifiers of the same effect, as upstream reads it from the enemy store.
pub(in crate::calc) fn resolve_player_multipliers(env: &Env, mods: &mut [Mod]) {
    let cfg = EvalConfig::default();
    let limits: BTreeMap<String, f64> = mods
        .iter()
        .filter_map(|m| {
            let name = m.name.strip_prefix("Multiplier:")?;
            Some((name.to_owned(), m.value.as_number()?))
        })
        .collect();
    for m in mods.iter_mut() {
        let Some(pos) = m.tags.iter().position(|tag| {
            matches!(tag, ModTag::Multiplier(t) if t.actor.as_deref() == Some("player")
                && t.var_list.is_empty() && t.div.is_none() && t.div_var.is_none()
                && !t.invert && t.base == 0.0)
        }) else {
            continue;
        };
        let (ModTag::Multiplier(tag), ModValue::Number(value)) =
            (m.tags.remove(pos), m.value.clone())
        else {
            continue;
        };
        let count = env.db.get_multiplier(&tag.var, &cfg).floor();
        let mut scaled = value * count;
        let limit = tag.limit.or_else(|| {
            let var = tag.limit_var.as_deref()?;
            limits.get(var).copied()
        });
        if let Some(limit) = limit {
            scaled = if tag.limit_total {
                scaled.min(limit)
            } else {
                value * count.min(limit)
            };
        }
        m.value = ModValue::Number(scaled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits_of(name: &str, player: &[Mod], skill: &[Mod]) -> MinionLimits {
        let mut player_db = ModDB::new();
        player_db.add_list(player);
        let mut skill_db = ModDB::with_parent(&player_db);
        skill_db.add_list(skill);
        let mut limits = MinionLimits::default();
        collect_minion_limits(
            &player_db,
            name,
            &skill_db,
            &EvalConfig::default(),
            &mut limits,
        );
        limits
    }

    #[test]
    fn an_override_below_the_base_counts_the_base() {
        let base = [Mod::number("ActiveRagingSpiritLimit", ModType::Base, 10.0)];
        let low = [Mod::number(
            "ActiveRagingSpiritLimit",
            ModType::Override,
            3.0,
        )];
        let limits = limits_of("ActiveRagingSpiritLimit", &low, &base);
        assert_eq!(limits.counted.get("ActiveRagingSpiritLimit"), Some(&10.0));
        assert_eq!(limits.output.get("ActiveRagingSpiritLimit"), Some(&10.0));
        let high = [Mod::number(
            "ActiveRagingSpiritLimit",
            ModType::Override,
            14.0,
        )];
        let limits = limits_of("ActiveRagingSpiritLimit", &high, &base);
        assert_eq!(limits.counted.get("ActiveRagingSpiritLimit"), Some(&14.0));
    }

    #[test]
    fn a_negative_limit_counts_as_zero() {
        let negative = [Mod::number("ActiveZombieLimit", ModType::Base, -2.0)];
        let limits = limits_of("ActiveZombieLimit", &[], &negative);
        assert_eq!(limits.counted.get("ActiveZombieLimit"), Some(&0.0));
        assert_eq!(limits.output.get("ActiveZombieLimit"), Some(&0.0));
    }

    #[test]
    fn a_skill_without_a_limit_modifier_has_a_zero_limit() {
        let limits = limits_of("ActiveSkeletonLimit", &[], &[]);
        assert_eq!(limits.output.get("ActiveSkeletonLimit"), Some(&0.0));
    }
}
