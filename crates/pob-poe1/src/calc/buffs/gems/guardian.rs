//! Animate Guardian: the items of the Guardian grant auras and enemy modifiers to the player
//! (`CalcPerform.lua:1318-1351`, `3563-3566`, `CalcActiveSkill.lua:760-826`).
//!
//! Known gap: the `ScorchBase` modifiers of Guardian items are not converted to `ScorchOverride`
//! on the player (`CalcPerform.lua:1388-1391`). The mod parser produces `ScorchBase`, but the
//! calculation does not read `ScorchOverride`, so the conversion has no effect today.

use pob_core::build_xml::{BuildDocument, GemSpec, ItemSet, RawItem, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::game_data::SkillDef;

use super::buff_effect::skill_type_cfg;
use super::{
    active_skill_set, effective_slot, gem_skill_part, group_supports, link_supports,
    slot_in_active_set, use_second_weapon_set,
};
use crate::calc::buffs::auras::skill_disabled;
use crate::calc::buffs::{buff_effect_scale, decode_aura_entry};
use crate::calc::gear::{self, SlotItem};
use crate::calc::modlib::scale_mod_in_place;
use crate::calc::offence::skill::group_active_skills;
use crate::calc::setup::{Env, socket_color_mods};
use crate::item::ParsedItem;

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

/// The effects of the items of the Guardian.
pub(in crate::calc) struct GuardianEffects {
    pub(in crate::calc) auras: Vec<Mod>,
    /// Auras that affect the Guardian itself.
    pub(in crate::calc) own_auras: Vec<Mod>,
    /// Whether the auras affect the allies of the Guardian.
    pub(in crate::calc) shares_auras: bool,
    /// The modifiers that the enemy already has.
    pub(in crate::calc) enemy_modifiers: Vec<Mod>,
}

/// True when `skill` is a Guardian that `DisableSkill` does not disable
/// (`activeSkill.skillFlags.disable`).
fn usable(env: &Env<'_>, group: &SkillGroup, spec: &GemSpec, skill: &SkillDef) -> bool {
    if !GUARDIAN_SKILLS.contains(&skill.id.as_str()) {
        return false;
    }
    let supports = group_supports(env.doc, env.data, &env.db, group);
    let types = link_supports(&supports, skill, &env.gear).1;
    let slot = group.slot.as_deref().map(effective_slot);
    let cfg = skill_type_cfg(skill, gem_skill_part(skill, spec), &types, slot.as_deref());
    !skill_disabled(&env.db, &cfg, group.source.is_some(), &types)
}

/// Finds the main skill when it is a usable Guardian, else the first usable Guardian
/// (`not guardian or activeSkill == env.player.mainSkill`).
fn find_gem<'a>(env: &Env<'a>) -> Option<&'a GemSpec> {
    let doc = env.doc;
    let set = active_skill_set(doc)?;
    let use_second = use_second_weapon_set(doc);
    let main = usize::try_from(doc.meta.main_socket_group)
        .unwrap_or(1)
        .clamp(1, set.groups.len().max(1))
        - 1;
    if let Some(group) = set.groups.get(main)
        && let Some(spec) = main_guardian(env, group)
    {
        return Some(spec);
    }
    // The main group is processed even when it is disabled or in the inactive weapon set
    // (`CalcSetup.lua:1826,1963`).
    set.groups
        .iter()
        .enumerate()
        .filter(|&(index, group)| {
            index == main
                || (group.enabled && slot_in_active_set(group.slot.as_deref(), use_second))
        })
        .find_map(|(_, group)| {
            group_active_skills(env.data, group)
                .into_iter()
                .find(|&(spec, skill)| usable(env, group, spec, skill))
                .map(|(spec, _)| spec)
        })
}

/// Returns the selected active skill's gem when that skill is a usable Guardian.
fn main_guardian<'a>(env: &Env<'a>, group: &'a SkillGroup) -> Option<&'a GemSpec> {
    let actives = group_active_skills(env.data, group);
    let pick = usize::try_from(group.main_active_skill)
        .unwrap_or(1)
        .clamp(1, actives.len().max(1))
        - 1;
    let &(spec, skill) = actives.get(pick)?;
    usable(env, group, spec, skill).then_some(spec)
}

/// The item set `id`, or the first item set when there is no such set.
pub(in crate::calc) fn item_set(doc: &BuildDocument, id: Option<u32>) -> Option<&ItemSet> {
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

/// The active item set, or the first one.
pub(in crate::calc) fn active_item_set(doc: &BuildDocument) -> Option<&ItemSet> {
    item_set(doc, Some(doc.active_item_set))
}

/// The items of `set` in `slots`, with their modifiers.
pub(in crate::calc) fn set_items<'s>(
    env: &Env<'_>,
    set: &ItemSet,
    slots: impl IntoIterator<Item = &'s str>,
) -> Vec<(SlotItem, Vec<Mod>)> {
    slots
        .into_iter()
        .filter_map(|slot| {
            let raw = slot_item(env.doc, set, slot)?;
            let (item, parsed, mut mods) = gear::process(slot, raw, env.data, &env.parse_options);
            mods.extend(socket_color_mods(slot, &parsed));
            Some((item, mods))
        })
        .collect()
}

/// Full name of the item of `set` in `slot`.
pub(in crate::calc) fn item_name(env: &Env<'_>, set: &ItemSet, slot: &str) -> Option<String> {
    let raw = slot_item(env.doc, set, slot)?;
    Some(ParsedItem::from_raw_item(raw, &env.parse_options).name)
}

impl Guardian {
    /// Collects the item modifiers of the first enabled Animate Guardian, if the build has one.
    pub(in crate::calc) fn find(env: &Env<'_>) -> Option<Self> {
        let gem = find_gem(env)?;
        let mut db = ModDB::new();
        if let Some(set) = item_set(env.doc, gem.skill_minion_item_set) {
            for (_, mods) in set_items(env, set, GUARDIAN_SLOTS) {
                db.add_list(&mods);
            }
        }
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

    /// Adds the `ExtraAura` modifiers of the Guardian items to the player, and keeps them for its
    /// minions. Auras for allies only still affect the player, and they do not count as a buff on
    /// the player.
    pub(in crate::calc) fn apply_extra_auras(&self, env: &mut Env<'_>) {
        let cfg = EvalConfig::default();
        let entries = self.db.list(&["ExtraAura"], &cfg);
        let auras: Vec<(Mod, bool)> = entries
            .iter()
            .filter_map(|entry| {
                decode_aura_entry(entry).map(|(m, only_allies, _)| (m, only_allies))
            })
            .collect();
        let shared = !self.db.flag(&["SelfAurasCannotAffectAllies"], &cfg);
        if shared && !env.db.flag(&["AlliesAurasCannotAffectSelf"], &cfg) {
            let scale = buff_effect_scale(env);
            for (m, _) in &auras {
                let mut m = m.clone();
                scale_mod_in_place(&mut m, scale);
                env.db.add_mod(m);
            }
        }
        let own = auras.iter().filter(|(_, only_allies)| !only_allies);
        let enemy_modifiers = self
            .db
            .tabulate(Some(ModType::List), &["EnemyModifier"], &cfg)
            .into_iter()
            .map(|entry| entry.source_mod)
            .collect();
        env.guardian = Some(GuardianEffects {
            own_auras: own.map(|(m, _)| m.clone()).collect(),
            auras: auras.into_iter().map(|(m, _)| m).collect(),
            shares_auras: shared,
            enemy_modifiers,
        });
    }
}
