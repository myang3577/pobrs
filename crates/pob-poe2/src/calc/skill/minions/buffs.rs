//! Modifiers and buffs that the player and its skills give to a minion (`addMinionModifiers` and
//! the buffs of `calcs.perform` in `CalcPerform.lua`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use super::super::{GlobalMod, SkillSetup, skill_type_id};
use crate::calc::buffs::{merge_mod, scale_in};
use crate::calc::items::WEAPON_DAMAGE;
use crate::calc::setup::Env;

/// Minions that get a buff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Receiver {
    Every,
    /// Minions other than hidden monsters.
    Visible,
    /// Minions that can take Remnants.
    RemnantTaker,
}

/// Buffs and auras cast by minion skills that apply to the main minion
/// (`CalcPerform.lua:2704-2773`, `2869-2871`).
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct MinionCastBuffs {
    /// Pre-scaled modifiers by buff name (`minionBuffs`).
    pub by_name: BTreeMap<String, Vec<Mod>>,
    /// Conditions to set on the main minion (`AffectedBy<name>`, `AffectedByAura`).
    pub conditions: BTreeSet<String>,
}

/// A modifier of a buff or an aura that a skill of the player gives to a minion.
#[derive(Debug, Clone)]
pub(in crate::calc) struct MinionBuff {
    name: String,
    is_aura: bool,
    receiver: Receiver,
    modifier: Mod,
    /// Increased effect in percent, without the effect on the minion.
    inc: f64,
    /// More multiplier of the effect, without the effect on the minion.
    more: f64,
}

impl MinionBuff {
    /// The buff of a minion from the global modifier `global` of a skill. `None` when minions do
    /// not get it (`CalcPerform.lua:2219-2231` and `2386-2400`).
    pub(in crate::calc) fn new(
        env: &Env,
        skill_db: &ModDB<'_>,
        cfg: &EvalConfig,
        setup: &SkillSetup,
        global: &GlobalMod,
    ) -> Option<Self> {
        let is_aura = global.effect_type == "Aura";
        let receiver = if is_aura {
            aura_receiver(env)
        } else {
            buff_receiver(skill_db, cfg, setup, global)
        }?;
        // A buff that a support gives scales with the effect of all buffs of the player.
        let no_cfg = EvalConfig::default();
        let (store, cfg) = if is_aura || global.from_active_skill {
            (skill_db, cfg)
        } else {
            (&env.db, &no_cfg)
        };
        let names: &[&str] = if is_aura {
            &["AuraEffect", "BuffEffect"]
        } else {
            &["BuffEffect"]
        };
        let magnitude = (1.0 + store.sum(ModType::Inc, &["Magnitude"], cfg) / 100.0)
            * store.more(&["Magnitude"], cfg);
        Some(Self {
            name: global.effect_name.clone(),
            is_aura,
            receiver,
            modifier: global.modifier.clone(),
            inc: store.sum(ModType::Inc, names, cfg),
            more: store.more(names, cfg) * magnitude,
        })
    }
}

fn aura_receiver(env: &Env) -> Option<Receiver> {
    let kept = [
        "SelfAurasCannotAffectAllies",
        "SelfAurasOnlyAffectYou",
        "SelfAuraSkillsCannotAffectAllies",
    ];
    (!env.db.flag(&kept, &EvalConfig::default())).then_some(Receiver::Visible)
}

fn buff_receiver(
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    global: &GlobalMod,
) -> Option<Receiver> {
    let data = |key: &str| setup.data.get(key).is_some_and(|value| *value != 0.0);
    let skill_buffs_minions = || data("buffMinions") || data("buffAllies");
    if global.scope.minions || global.from_active_skill && skill_buffs_minions() {
        Some(Receiver::Every)
    } else if global.remnant && skill_db.flag(&["RemnantsAffectAllies"], cfg) {
        Some(Receiver::RemnantTaker)
    } else if skill_db.flag(&["BuffAppliesToAllies"], &EvalConfig::default()) {
        Some(Receiver::Visible)
    } else {
        None
    }
}

/// The effect of buffs on a minion: increased effect in percent and the more multiplier.
fn effect_on_self(db: &ModDB<'_>, names: &[&str]) -> (f64, f64) {
    let cfg = EvalConfig::default();
    (db.sum(ModType::Inc, names, &cfg), db.more(names, &cfg))
}

/// Gives the buffs of the skills of `player` to the minion with the modifiers `db`. Returns the
/// buffs with their modifiers (`env.minionBuffs`).
pub(super) fn apply_buffs(player: &Env, db: &mut ModDB<'_>) -> BTreeMap<String, Vec<Mod>> {
    let cfg = EvalConfig::default();
    let visible = !db.flag(&["HiddenMonster"], &cfg);
    let takes_remnants = visible || db.flag(&["CanReceiveRemnantBuffs"], &cfg);
    let buff_effect = effect_on_self(db, &["BuffEffectOnSelf"]);
    let aura_effect = effect_on_self(db, &["BuffEffectOnSelf", "AuraEffectOnSelf"]);
    let mut merged: BTreeMap<&str, Vec<Mod>> = BTreeMap::new();
    for buff in &player.minion_buffs {
        let takes = match buff.receiver {
            Receiver::Every => true,
            Receiver::Visible => visible,
            Receiver::RemnantTaker => takes_remnants,
        };
        if !takes {
            continue;
        }
        db.state
            .set_condition(&format!("AffectedBy{}", buff.name.replace(' ', "")), true);
        let (inc, more) = if buff.is_aura {
            db.state.set_condition("AffectedByAura", true);
            aura_effect
        } else {
            buff_effect
        };
        let mult = (1.0 + (buff.inc + inc) / 100.0) * buff.more * more;
        let scaled = scale_in(db, buff.modifier.clone(), mult.max(0.0));
        merge_mod(merged.entry(&buff.name).or_default(), scaled);
    }
    for (name, mods) in &player.minion_cast_buffs.by_name {
        let entry = merged.entry(name.as_str()).or_default();
        for m in mods {
            merge_mod(entry, m.clone());
        }
    }
    for condition in &player.minion_cast_buffs.conditions {
        db.state.set_condition(condition, true);
    }
    player.party_minion_buffs.merge_into(db, &mut merged);
    for mods in merged.values() {
        db.add_list(mods);
    }
    merged
        .into_iter()
        .map(|(name, mods)| (name.to_owned(), mods))
        .collect()
}

/// Gives the auras of the modifiers of `player` to the minion `minion_id` with the modifiers `db`
/// (`CalcPerform.lua:3258-3276`).
pub(super) fn apply_extra_auras(player: &Env, minion_id: &str, db: &mut ModDB<'_>) {
    let cfg = EvalConfig::default();
    if player.db.flag(&["SelfAurasCannotAffectAllies"], &cfg) || db.flag(&["HiddenMonster"], &cfg) {
        return;
    }
    let (inc, more) = effect_on_self(db, &["BuffEffectOnSelf", "AuraEffectOnSelf"]);
    let aura_db = player.with_enemy();
    let auras: Vec<Mod> = aura_db
        .tabulate(Some(ModType::List), &["ExtraAura"], &cfg)
        .into_iter()
        .filter_map(|entry| list_entry_mod(&aura_db, entry.source_mod, &cfg, minion_id))
        .collect();
    db.scale_add_list(&auras, (1.0 + inc / 100.0) * more);
}

/// Adds the share of the main hand weapon damage of `player` that its minions gain
/// (`CalcOffence.lua:963-977`).
pub(super) fn apply_main_hand_damage(player: &Env, db: &mut ModDB<'_>) {
    let cfg = EvalConfig::default();
    if !db.flag(&["GainMainHandDmgFromParent"], &cfg) {
        return;
    }
    let Some(weapon) = &player.gear.weapon else {
        return;
    };
    let name = "Multiplier:MainHandDamageToAllies";
    let share = player.db.sum(ModType::Base, &[name], &cfg) / 100.0;
    for (kind, (min, max)) in WEAPON_DAMAGE.iter().zip(&weapon.damage) {
        for (bound, damage) in [("Min", min), ("Max", max)] {
            let value = (damage * share).ceil();
            db.add_mod(
                Mod::number(&format!("{kind}{bound}"), ModType::Base, value)
                    .with_source("Main Hand Damage To Allies")
                    .with_tag(ModTag::SkillType {
                        skill_type: skill_type_id("Attack"),
                        neg: false,
                    }),
            );
        }
    }
}

/// Extracts the modifier a player list entry gives to the minion and applies outer tags
/// to its value (`ModStore.lua:490-707`).
pub(in crate::calc) fn list_entry_mod(
    db: &dyn ModStore,
    mut entry: Mod,
    cfg: &EvalConfig,
    minion_id: &str,
) -> Option<Mod> {
    let ModValue::ListEntry(outer) = &entry.value else {
        return None;
    };
    if let Some(ModValue::Text(wanted)) = outer.get("type")
        && wanted != minion_id
    {
        return None;
    }
    let mut inner = decode_list_mod(outer.get("mod")?)?;
    inner.source = inner.source.or_else(|| entry.source.clone());
    if !entry.tags.is_empty() {
        entry.value = inner.value;
        inner.value = db.eval_mod(&entry, cfg)?;
    }
    Some(inner)
}

/// The modifiers in the list entries `name` of the player, such as `EnemyModifier`. Entries that
/// only affect allies are left out.
pub(in crate::calc) fn listed_mods(env: &Env, name: &str) -> Vec<Mod> {
    inner_mods(env, name, |entry| !only_affects_allies(entry))
}

/// Returns the modifiers inside the list modifiers of the player that `keeps` accepts.
pub(in crate::calc) fn inner_mods(env: &Env, name: &str, keeps: impl Fn(&Mod) -> bool) -> Vec<Mod> {
    let cfg = EvalConfig::default();
    let db = env.with_enemy();
    db.tabulate(Some(ModType::List), &[name], &cfg)
        .into_iter()
        .filter(|entry| keeps(&entry.source_mod))
        .filter_map(|entry| list_entry_mod(&db, entry.source_mod, &cfg, ""))
        .collect()
}

fn only_affects_allies(entry: &Mod) -> bool {
    matches!(&entry.value, ModValue::ListEntry(fields)
        if fields.get("onlyAllies") == Some(&ModValue::Bool(true)))
}

fn decode_list_mod(value: &ModValue) -> Option<Mod> {
    let inner = match value {
        ModValue::Text(json) => return serde_json::from_str(json).ok(),
        ModValue::ListEntry(inner) => inner,
        _ => return None,
    };
    let text = |key: &str| match inner.get(key) {
        Some(ModValue::Text(t)) => Some(t.as_str()),
        _ => None,
    };
    let kind = ModType::from_pob_name(text("type")?)?;
    let value = inner.get("value")?.clone();
    let mut m = Mod::new(text("name")?, kind, value);
    if let Some(source) = text("source") {
        m = m.with_source(source);
    }
    Some(m)
}

/// Modifiers that the player and the skill with `setup` give to the minion `minion_id`
/// (`addMinionModifiers`). `cfg` is the configuration of the skill.
pub(in crate::calc) fn minion_modifiers(
    env: &Env,
    minion_id: &str,
    setup: &SkillSetup,
    cfg: &EvalConfig,
) -> Vec<Mod> {
    let mut db = env.with_enemy();
    db.add_list(&setup.mods);
    db.add_list(&setup.minion_mods);
    db.tabulate(Some(ModType::List), &["MinionModifier"], cfg)
        .into_iter()
        .filter_map(|entry| list_entry_mod(&db, entry.source_mod, cfg, minion_id))
        .collect()
}
