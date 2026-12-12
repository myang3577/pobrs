//! Modifiers and buffs that the player gives to its minions (`addMinionModifiers` in
//! `CalcPerform.lua:1270-1276`, and the buffs of `CalcPerform.lua:2429-2588` and `3523-3535`).

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use crate::calc::buffs::gems::minion_buffs::{MINION_AURA_EFFECT, MINION_BUFF_EFFECT, MinionBuff};
use crate::calc::buffs::{decode_aura_entry, merge_mods};
use crate::calc::modlib::scale_mod_with;
use crate::calc::setup::Env;

/// Minion type of the Animated Guardian.
pub(super) const GUARDIAN: &str = "AnimatedArmour";

/// Modifiers of the `MinionModifier` lists in `summon_db` for the minion `minion_id`.
pub(super) fn minion_modifiers(
    env: &Env<'_>,
    summon_db: &dyn ModStore,
    cfg: &EvalConfig,
    minion_id: &str,
) -> Vec<Mod> {
    let mut view = ModDB::with_parent(summon_db);
    view.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    listed_mods(&view, cfg, Some(minion_id))
}

/// Copies of the `EnemyModifier` modifiers of the player, which a hostile minion gets
/// (`CalcPerform.lua:2019-2027`).
pub(super) fn enemy_modifiers(env: &Env<'_>) -> Vec<Mod> {
    let cfg = EvalConfig::default();
    env.db
        .tabulate(Some(ModType::List), &["EnemyModifier"], &cfg)
        .into_iter()
        .filter_map(|entry| {
            let (mut m, _, _) = decode_aura_entry(&entry.value)?;
            m.source = m
                .source
                .filter(|source| !source.is_empty())
                .or(entry.source_mod.source);
            Some(m)
        })
        .collect()
}

/// Modifiers of the `MinionModifier` lists in `db` for the minion `minion_id`, or for every minion.
pub(super) fn listed_mods(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    minion_id: Option<&str>,
) -> Vec<Mod> {
    db.tabulate(Some(ModType::List), &["MinionModifier"], cfg)
        .into_iter()
        .filter_map(|entry| unpack(db, entry.source_mod, cfg, minion_id))
        .collect()
}

fn unpack(
    db: &dyn ModStore,
    mut source_mod: Mod,
    cfg: &EvalConfig,
    minion_id: Option<&str>,
) -> Option<Mod> {
    let ModValue::ListEntry(fields) = &source_mod.value else {
        return None;
    };
    if let Some(ModValue::Text(only_type)) = fields.get("type")
        && minion_id.is_some_and(|id| id != only_type)
    {
        return None;
    }
    let ModValue::Text(payload) = fields.get("mod")? else {
        return None;
    };
    let mut inner: Mod = serde_json::from_str(payload).ok()?;
    inner.source = inner.source.or_else(|| source_mod.source.clone());
    // The effect of a jewel scales the value of the entry.
    if let Some(scaled @ ModValue::Number(_)) = fields.get("value")
        && matches!(inner.value, ModValue::Number(_))
    {
        inner.value = scaled.clone();
    }
    if !source_mod.tags.is_empty() {
        source_mod.value = inner.value;
        inner.value = db.eval_mod(&source_mod, cfg)?;
    }
    Some(inner)
}

/// The effect of buffs on the minion: increased effect in percent and the more multiplier.
fn effect_on_self(db: &ModDB<'_>, names: &[&str], cfg: &EvalConfig) -> (f64, f64) {
    (db.sum(ModType::Inc, names, cfg), db.more(names, cfg))
}

/// Gives the buffs and the auras of the skills of `player`, and the buffs `own`, to the minion
/// with the modifiers `db`. Returns the buffs with their modifiers (`env.minionBuffs`).
pub(super) fn apply_buffs(
    player: &Env<'_>,
    own: &[MinionBuff],
    db: &mut ModDB<'_>,
) -> BTreeMap<String, Vec<Mod>> {
    let mut merged: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    for buff in player.minion_buffs.iter().chain(own) {
        let mut m = buff.m.clone();
        if !buff.unscalable {
            let names: &[&str] = if buff.aura {
                &MINION_AURA_EFFECT
            } else {
                &MINION_BUFF_EFFECT
            };
            let (inc, more) = effect_on_self(db, names, &buff.cfg);
            let scale = (1.0 + (buff.inc + inc) / 100.0) * buff.more * more;
            scale_mod_with(&mut m, scale, &player.db.state);
        }
        merge_mods(&mut merged, buff.name.clone(), vec![m]);
        let name = buff.name.replace(' ', "");
        db.state.set_condition(&format!("AffectedBy{name}"), true);
        if buff.aura {
            db.state.set_condition("AffectedByAura", true);
        }
    }
    for mods in merged.values() {
        db.add_list(mods);
    }
    db.add_list(&player.spectre_mods);
    merged
}

/// Gives the auras of the modifiers of `player`, of its party members, and of its Guardian to the
/// minion `minion_id` with the modifiers `db` (`applyAlliedExtraAura`). Each one adds, without a
/// merge.
pub(super) fn apply_extra_auras(player: &Env<'_>, minion_id: &str, db: &mut ModDB<'_>) {
    let global = EvalConfig::default();
    if !player.db.flag(&["SelfAurasCannotAffectAllies"], &global) {
        let auras = player.db.list(&["ExtraAura"], &global);
        let auras = auras.iter().filter_map(decode_aura_entry);
        add_auras(player, auras.map(|(m, _, _)| m), db);
    }
    if let Some(guardian) = &player.guardian {
        let auras = if minion_id == GUARDIAN {
            guardian.own_auras.clone()
        } else if guardian.shares_auras && !db.flag(&["AlliesAurasCannotAffectSelf"], &global) {
            guardian.auras.clone()
        } else {
            Vec::new()
        };
        add_auras(player, auras.into_iter(), db);
    }
    add_auras(player, player.party_extra_auras.iter().cloned(), db);
}

fn add_auras(player: &Env<'_>, auras: impl Iterator<Item = Mod>, db: &mut ModDB<'_>) {
    let (inc, more) = effect_on_self(db, &MINION_AURA_EFFECT, &EvalConfig::default());
    let scale = (1.0 + inc / 100.0) * more;
    for mut m in auras {
        scale_mod_with(&mut m, scale, &player.db.state);
        db.add_mod(m);
    }
}
