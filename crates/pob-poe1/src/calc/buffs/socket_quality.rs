//! Quality of gems in sockets of a matching colour (`getMatchingSocketQuality`,
//! `CalcSetup.lua:19-31`).

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, ModStore};
use pob_data_gen::game_data::{GameDataBundle, GemDef};

/// `data.misc.MatchingSocketQualityBonus`.
const MATCHING_SOCKET_QUALITY: u32 = 10;

/// Socket letters of the item in `slot` of the active item set, in socket order.
fn item_sockets(doc: &BuildDocument, slot: &str) -> Vec<char> {
    let set = doc
        .item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first());
    let item = set
        .and_then(|set| set.slots.iter().find(|s| s.name == slot))
        .and_then(|s| doc.items.iter().find(|item| item.id == s.item_id));
    item.and_then(|item| {
        item.text
            .lines()
            .find_map(|line| line.trim().strip_prefix("Sockets:"))
    })
    .map_or_default(|value| value.chars().filter(|c| "RGBWAD".contains(*c)).collect())
}

/// Socket letter that matches the gem. White gems match no socket.
fn gem_color(gem: &GemDef) -> Option<char> {
    ["strength", "dexterity", "intelligence"]
        .iter()
        .zip(['R', 'G', 'B'])
        .find(|(tag, _)| gem.tags.iter().any(|t| t == *tag))
        .map(|(_, color)| color)
}

/// Number of gems in earlier groups of the same slot. Disabled gems and groups count too.
fn socket_offset(doc: &BuildDocument, group: &SkillGroup) -> usize {
    let set = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first());
    set.into_iter()
        .flat_map(|set| &set.groups)
        .take_while(|other| !std::ptr::eq(*other, group))
        .filter(|other| other.slot.is_some() && other.slot == group.slot)
        .map(|other| other.gems.len())
        .sum()
}

/// Bonus quality of the gem at `gem_index` of `group`.
pub(in crate::calc) fn bonus(
    doc: &BuildDocument,
    data: &GameDataBundle,
    db: &dyn ModStore,
    group: &SkillGroup,
    gem_index: usize,
) -> u32 {
    let Some(slot) = group.slot.as_deref() else {
        return 0;
    };
    let Some(spec) = group.gems.get(gem_index) else {
        return 0;
    };
    let sockets = item_sockets(doc, slot);
    let cfg = EvalConfig {
        slot_name: Some(super::gems::effective_slot(slot)),
        ..EvalConfig::default()
    };
    if !sockets.is_empty() && db.flag(&["SocketAlwaysMatches"], &cfg) {
        return MATCHING_SOCKET_QUALITY;
    }
    let Some(color) = gem_for(data, spec).and_then(gem_color) else {
        return 0;
    };
    let socket = sockets.get(socket_offset(doc, group) + gem_index);
    if socket == Some(&color) {
        MATCHING_SOCKET_QUALITY
    } else {
        0
    }
}

/// Gem definition of a gem spec.
fn gem_for<'a>(data: &'a GameDataBundle, spec: &GemSpec) -> Option<&'a GemDef> {
    spec.gem_id
        .as_deref()
        .and_then(|id| data.gem_by_id(id))
        .or_else(|| data.gem_by_name(&spec.name_spec))
}
