//! Animate Guardian: the items of the Guardian grant auras and enemy modifiers to the player
//! (`CalcPerform.lua:1318-1351`, `3563-3566`, `CalcActiveSkill.lua:760-826`).
//!
//! Known gap: the `ScorchBase` modifiers of Guardian items are not converted to `ScorchOverride`
//! on the player (`CalcPerform.lua:1388-1391`). The mod parser produces `ScorchBase`, but the
//! calculation does not read `ScorchOverride`, so the conversion has no effect today.

use pob_core::build_xml::{BuildDocument, GemSpec, ItemSet, RawItem};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore};
use pob_data_gen::game_data::GameDataBundle;

use super::{active_skill_set, resolve_gem_skills, slot_in_active_set, use_second_weapon_set};
use crate::calc::buffs::{buff_effect_scale, decode_aura_entry};
use crate::calc::gear;
use crate::calc::modlib::scale_mod_in_place;
use crate::calc::setup::{Env, socket_color_mods};
use crate::item::ParseOptions;

/// Granted effects that animate the equipment of an item set (`minionList = AnimatedArmour`).
const GUARDIAN_SKILLS: [&str; 2] = ["AnimateGuardian", "AnimateGuardianAltX"];

/// Slots the Guardian copies from its item set (`minionUses`).
const GUARDIAN_SLOTS: [&str; 6] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
];

/// The modifiers of the items that the active Animate Guardian wears.
pub(in crate::calc) struct Guardian {
    db: ModDB<'static>,
}

fn is_guardian(data: &GameDataBundle, spec: &GemSpec) -> bool {
    resolve_gem_skills(data, spec)
        .iter()
        .any(|(skill, _)| !skill.is_support && GUARDIAN_SKILLS.contains(&skill.id.as_str()))
}

/// Finds the first enabled Guardian, or the main skill when it is a Guardian
/// (`not guardian or activeSkill == env.player.mainSkill`).
fn find_gem<'a>(env: &Env<'a>) -> Option<&'a GemSpec> {
    let doc = env.doc;
    let set = active_skill_set(doc)?;
    let use_second = use_second_weapon_set(doc);
    let guardians = |index: usize| {
        set.groups[index]
            .gems
            .iter()
            .filter(|spec| spec.enabled && is_guardian(env.data, spec))
    };
    let enabled = |index: usize| {
        let group = &set.groups[index];
        group.enabled && slot_in_active_set(group.slot.as_deref(), use_second)
    };
    let main = usize::try_from(doc.meta.main_socket_group)
        .unwrap_or(1)
        .clamp(1, set.groups.len().max(1))
        - 1;
    if !set.groups.is_empty() && enabled(main) && main_skill_is_guardian(env, main) {
        return guardians(main).next();
    }
    (0..set.groups.len())
        .filter(|&index| enabled(index))
        .find_map(|index| guardians(index).next())
}

/// Returns true when the selected active skill of the main socket group is a Guardian.
fn main_skill_is_guardian(env: &Env<'_>, main: usize) -> bool {
    let Some(group) = active_skill_set(env.doc).and_then(|set| set.groups.get(main)) else {
        return false;
    };
    let actives: Vec<&GemSpec> = group
        .gems
        .iter()
        .filter(|spec| spec.enabled)
        .flat_map(|spec| {
            resolve_gem_skills(env.data, spec)
                .into_iter()
                .filter(|(skill, _)| !skill.is_support)
                .map(move |_| spec)
        })
        .collect();
    let pick = usize::try_from(group.main_active_skill)
        .unwrap_or(1)
        .clamp(1, actives.len().max(1))
        - 1;
    actives
        .get(pick)
        .is_some_and(|spec| is_guardian(env.data, spec))
}

/// The item set of the Guardian, or the first item set when none is selected.
fn item_set(doc: &BuildDocument, id: Option<u32>) -> Option<&ItemSet> {
    id.and_then(|id| doc.item_sets.iter().find(|set| set.id == id))
        .or_else(|| doc.item_sets.first())
}

fn slot_item<'a>(doc: &'a BuildDocument, set: &ItemSet, slot: &str) -> Option<&'a RawItem> {
    let name = if set.use_second_weapon_set && slot.starts_with("Weapon") {
        format!("{slot} Swap")
    } else {
        slot.to_owned()
    };
    let assigned = set.slots.iter().find(|assigned| assigned.name == name)?;
    doc.items.iter().find(|item| item.id == assigned.item_id)
}

/// Collects the item modifiers of the Guardian item set `set_id` (falling back to the first
/// item set, matching `CalcActiveSkill.lua:779-782`).
pub(in crate::calc) fn item_set_mods(env: &Env<'_>, set_id: Option<u32>) -> Vec<Mod> {
    let Some(set) = item_set(env.doc, set_id) else {
        return Vec::new();
    };
    let options = ParseOptions {
        bases: gear::item_bases(env.data),
        ..ParseOptions::default()
    };
    let mut out = Vec::new();
    for slot in GUARDIAN_SLOTS {
        if let Some(raw) = slot_item(env.doc, set, slot) {
            let (_, parsed, mods) = gear::process(slot, raw, env.data, &options);
            out.extend(mods);
            out.extend(socket_color_mods(slot, &parsed));
        }
    }
    out
}

impl Guardian {
    /// Collects the item modifiers of the first enabled Animate Guardian, if the build has one.
    pub(in crate::calc) fn find(env: &Env<'_>) -> Option<Self> {
        let gem = find_gem(env)?;
        let mut db = ModDB::new();
        db.add_list(&item_set_mods(env, gem.skill_minion_item_set));
        Some(Self { db })
    }

    /// Adds the `EnemyModifier` modifiers of the Guardian items to the enemy.
    pub(in crate::calc) fn apply_enemy_modifiers(&self, env: &mut Env<'_>) {
        for val in self.db.list(&["EnemyModifier"], &EvalConfig::default()) {
            if let Some((inner, _, _)) = decode_aura_entry(&val) {
                env.enemy_db.add_mod(inner);
            }
        }
    }

    /// Adds the `ExtraAura` modifiers of the Guardian items to the player. Auras for allies
    /// only still affect the player, and they do not count as a buff on the player.
    pub(in crate::calc) fn apply_extra_auras(&self, env: &mut Env<'_>) {
        let cfg = EvalConfig::default();
        let affects_allies = !self.db.flag(&["SelfAurasCannotAffectAllies"], &cfg);
        if !affects_allies || env.db.flag(&["AlliesAurasCannotAffectSelf"], &cfg) {
            return;
        }
        for val in self.db.list(&["ExtraAura"], &cfg) {
            if let Some((mut inner, _, _)) = decode_aura_entry(&val) {
                scale_mod_in_place(&mut inner, buff_effect_scale(env));
                env.db.add_mod(inner);
            }
        }
    }
}
