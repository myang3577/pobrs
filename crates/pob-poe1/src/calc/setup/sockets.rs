//! Modifiers of socketed gems that apply to the character, and counts of gems and sockets.

use std::collections::BTreeMap;

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue, SocketInfo};
use pob_data_gen::game_data::{GameDataBundle, GemDef};

use crate::calc::buffs::decode_aura_entry;
use crate::calc::buffs::gems::{
    active_skill_set, count_gem_colors, effective_slot, gem_tags, resolve_gem, slot_in_active_set,
    use_second_weapon_set,
};
use crate::calc::config::Config;
use crate::calc::gear::{SlotItem, holds_gem};
use crate::item::SocketColor;

/// Names of the socket colors, with the tag of a gem of the color.
const COLORS: [(SocketColor, &str, &str); 4] = [
    (SocketColor::R, "Red", "strength"),
    (SocketColor::G, "Green", "dexterity"),
    (SocketColor::B, "Blue", "intelligence"),
    (SocketColor::W, "White", ""),
];

fn to_number(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// `Multiplier:<Color>SocketIn<slot>` modifiers of the sockets of an item (`Item.lua:2287-2300`).
pub(in crate::calc) fn socket_color_mods(item: &SlotItem) -> Vec<Mod> {
    COLORS
        .into_iter()
        .filter_map(|(color, name, _)| {
            let count = item.sockets.iter().filter(|c| **c == color).count();
            let name = format!("Multiplier:{name}SocketIn{}", item.slot);
            (count > 0).then(|| {
                Mod::number(&name, ModType::Base, to_number(count)).with_source("Item Sockets")
            })
        })
        .collect()
}

/// Enabled gems in the groups of the slot `slot`, without granted skills.
fn socketed_gems<'a>(doc: &BuildDocument, data: &'a GameDataBundle, slot: &str) -> Vec<&'a GemDef> {
    let groups = active_skill_set(doc).map_or(&[][..], |set| &set.groups);
    groups
        .iter()
        .filter(|group| {
            group.enabled && group.source.is_none() && group.slot.as_deref() == Some(slot)
        })
        .flat_map(|group| &group.gems)
        .filter(|spec| spec.enabled)
        .filter_map(|spec| resolve_gem(data, spec))
        .collect()
}

/// Applies the sockets of the items and the gems in them. Returns the slots that have more gems
/// than sockets.
pub(super) fn apply(
    db: &mut ModDB<'_>,
    doc: &BuildDocument,
    data: &GameDataBundle,
    config: &Config,
    items: &[SlotItem],
) -> Vec<String> {
    let over_limit = record_counts(db, doc, data, config, items);
    add_properties(db, doc, data);
    over_limit
}

/// Records the gems and the sockets of the items as multipliers (`CalcSetup.lua:1347-1411`).
/// Returns the slots that have more gems than sockets (`socketLimitWarning`).
fn record_counts(
    db: &mut ModDB<'_>,
    doc: &BuildDocument,
    data: &GameDataBundle,
    config: &Config,
    items: &[SlotItem],
) -> Vec<String> {
    let use_second = use_second_weapon_set(doc);
    let mut empty: BTreeMap<&str, usize> = BTreeMap::new();
    let mut over_limit = Vec::new();
    for item in items {
        let slot = item.slot.as_str();
        // The swap weapons took the main slot names, but their groups keep the swap slot.
        let group_slot = if use_second && slot.starts_with("Weapon ") {
            format!("{slot} Swap")
        } else {
            slot.to_owned()
        };
        let sockets: Vec<SocketColor> = item
            .sockets
            .iter()
            .copied()
            .filter(|c| holds_gem(*c))
            .collect();
        // Upstream adds these as item modifiers (`Item.lua:2287`), so queries that filter by
        // source, such as the passive tree sums, do not see them.
        for m in socket_color_mods(item) {
            db.add_mod(m);
        }
        let gems = socketed_gems(doc, data, &group_slot);
        if gems.len() > sockets.len() {
            over_limit.push(slot.to_owned());
        }
        let fitting = &gems[..gems.len().min(sockets.len())];
        let mut set = |name: &str, count: usize| {
            db.state
                .set_multiplier(&format!("{name}In{slot}"), to_number(count));
        };
        set("SocketedGems", fitting.len());
        set(
            "SocketedSkillGems",
            fitting.iter().filter(|gem| !gem.is_support).count(),
        );
        for (_, name, tag) in COLORS.iter().filter(|(_, _, tag)| !tag.is_empty()) {
            let of_color = fitting
                .iter()
                .filter(|gem| gem.tags.iter().any(|t| t == tag));
            set(&format!("Socketed{name}Gems"), of_color.count());
        }
        let free = sockets.get(gems.len()..).unwrap_or_default();
        set("EmptySocket", free.len());
        for (color, name, _) in COLORS {
            *empty.entry(name).or_default() += free.iter().filter(|c| **c == color).count();
        }
    }
    for (name, count) in empty {
        let count = config
            .input_number(&format!("overrideEmpty{name}Sockets"))
            .unwrap_or(to_number(count));
        db.state
            .set_multiplier(&format!("Empty{name}SocketsInAnySlot"), count);
    }
    over_limit
}

/// Adds the modifiers that items have because of their gems (`SocketProperty` and
/// `GroupProperty`).
fn add_properties(db: &mut ModDB<'_>, doc: &BuildDocument, data: &GameDataBundle) {
    let Some(set) = active_skill_set(doc) else {
        return;
    };
    let use_second = use_second_weapon_set(doc);
    let main = usize::try_from(doc.meta.main_socket_group)
        .unwrap_or(1)
        .clamp(1, set.groups.len().max(1))
        - 1;
    let mut added = Vec::new();
    for (index, group) in set.groups.iter().enumerate() {
        let is_used = group.enabled && slot_in_active_set(group.slot.as_deref(), use_second);
        if group.source.is_none() && (is_used || index == main) {
            added.extend(group_properties(db, data, group));
        }
    }
    for m in added {
        db.add_mod(m);
    }
}

fn group_properties(db: &ModDB<'_>, data: &GameDataBundle, group: &SkillGroup) -> Vec<Mod> {
    let mut cfg = EvalConfig {
        slot_name: group.slot.as_deref().map(effective_slot),
        ..EvalConfig::default()
    };
    let mut colors = SocketInfo::default();
    let mut mods = Vec::new();
    for (index, spec) in group.gems.iter().enumerate() {
        if !spec.enabled || resolve_gem(data, spec).is_none() {
            continue;
        }
        cfg.socket.number = u32::try_from(index + 1).ok();
        cfg.gem_keywords = gem_tags(data, spec).iter().cloned().collect();
        mods.extend(inner_mods(db, "SocketProperty", &cfg));
        count_gem_colors(data, spec, &mut colors);
    }
    cfg.socket = colors;
    cfg.gem_keywords.clear();
    mods.extend(inner_mods(db, "GroupProperty", &cfg));
    mods
}

/// The modifiers in the entries of the list `name`, with the source of the entry.
fn inner_mods(db: &ModDB<'_>, name: &str, cfg: &EvalConfig) -> Vec<Mod> {
    db.tabulate(Some(ModType::List), &[name], cfg)
        .into_iter()
        .filter_map(|entry| {
            let ModValue::ListEntry(_) = entry.value else {
                return None;
            };
            let (m, _, _) = decode_aura_entry(&entry.value)?;
            Some(m.with_source(entry.source_mod.source.as_deref().unwrap_or_default()))
        })
        .collect()
}
