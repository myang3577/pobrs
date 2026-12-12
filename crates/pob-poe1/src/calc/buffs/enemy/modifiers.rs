//! Modifiers that the player gives to the enemy (`applyEnemyModifiers`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType};

use super::super::{decode_aura_entry, player_store};
use crate::calc::setup::Env;

/// The name of the player in the tags of a modifier of the enemy.
fn is_player(actor: Option<&String>) -> bool {
    actor.is_some_and(|name| matches!(name.as_str(), "player" | "enemy"))
}

/// A copy of a tag that reads the player, for a query of the player itself.
fn as_player_tag(tag: &ModTag) -> Option<ModTag> {
    let mut own = tag.clone();
    let actor = match &mut own {
        ModTag::ActorCondition { actor, .. } => actor,
        ModTag::Multiplier(tag) => &mut tag.actor,
        ModTag::MultiplierThreshold(tag) => &mut tag.actor,
        ModTag::PerStat(tag) => &mut tag.actor,
        ModTag::PercentStat(tag) => &mut tag.actor,
        _ => return None,
    };
    if !is_player(actor.as_ref()) {
        return None;
    }
    *actor = None;
    Some(own)
}

/// Whether a tag of a modifier of the enemy reads the player.
pub(in crate::calc) fn reads_player(tag: &ModTag) -> bool {
    as_player_tag(tag).is_some()
}

/// A modifier of the enemy with the values of the player that its tags read. `None` when the
/// player does not meet its conditions, or does not have what the modifier scales with.
pub(in crate::calc) fn resolve_player_tags(mut m: Mod, player: &ModDB<'_>) -> Option<Mod> {
    let mut own_tags = Vec::new();
    m.tags.retain(|tag| match as_player_tag(tag) {
        Some(own) => {
            own_tags.push(own);
            false
        }
        None => true,
    });
    if !own_tags.is_empty() {
        let mut query = Mod::new(&m.name, m.mod_type, m.value);
        query.tags = own_tags;
        let scaled = player.eval_mod(&query, &EvalConfig::default())?;
        let vanished = scaled.as_number() == Some(0.0) && query.value.as_number() != Some(0.0);
        if vanished {
            return None;
        }
        m.value = scaled;
    }
    Some(m)
}

/// Adds the `EnemyModifier` modifiers of the player to the enemy. A second call adds only the
/// modifiers whose conditions were not met before.
pub(in crate::calc) fn apply(env: &mut Env<'_>) {
    let names = ["EnemyModifier"];
    let found = player_store(env).tabulate(Some(ModType::List), &names, &EvalConfig::default());
    let mut applied = env.applied_enemy_modifiers.clone();
    for entry in found {
        if let Some(at) = applied.iter().position(|m| *m == entry.source_mod) {
            applied.swap_remove(at);
        } else if let Some((mut m, _, _)) = decode_aura_entry(&entry.value) {
            // The modifier keeps the source of its list entry, as upstream.
            m.source = m
                .source
                .filter(|s| !s.is_empty())
                .or_else(|| entry.source_mod.source.clone());
            let Some(m) = resolve_player_tags(m, &env.db) else {
                continue;
            };
            env.enemy_db.add_mod(m);
            env.applied_enemy_modifiers.push(entry.source_mod);
        }
    }
}
