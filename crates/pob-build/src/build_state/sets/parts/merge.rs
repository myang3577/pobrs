//! Copies of the active sets of a build, with their items, at the end of the sets of the active
//! build.

use std::collections::BTreeMap;

use pob_core::build_xml::{BuildDocument, RawItem, SkillGroup};

use super::super::{NamedSet, SetKind, next_set_id, push_tree_spec};
use super::active_config_set;
use crate::build_state::edit::active_skill_set_ref;
use crate::build_state::items::{active_item_set_ref, next_item_id};
use crate::evaluate::active_spec;
use crate::{BuildError, BuildState};

/// The title of a set from a build whose set has none.
const UNTITLED: &str = "Imported";

/// The start of the source of a socket group that an item grants: `Item:<item ID>:<name>`.
const ITEM_SOURCE: &str = "Item:";

/// The title of the copy of a set with `title`. Path of Building calls a set without a name
/// "Default", which would be the name of two sets.
fn imported_title(title: Option<&str>) -> String {
    title
        .map(str::trim)
        .filter(|title| !title.is_empty() && *title != "Default")
        .unwrap_or(UNTITLED)
        .to_owned()
}

/// Adds a copy of `set` to `sets` and selects it.
fn push_set<T: NamedSet>(
    sets: &mut Vec<T>,
    active: &mut u32,
    mut set: T,
) -> Result<(), BuildError> {
    let id = next_set_id(sets)?;
    let title = imported_title(set.title());
    set.set_id(id);
    set.set_title(Some(title));
    sets.push(set);
    *active = id;
    Ok(())
}

/// The items of the source build that the active build got a copy of.
struct ItemCopies<'a> {
    source: &'a BuildDocument,
    /// The ID in the active build by the ID in the source build.
    ids: BTreeMap<u32, u32>,
}

impl ItemCopies<'_> {
    /// Copies item `id` of the source build to `doc`, once. Returns the ID of the copy, or 0 for
    /// an empty slot or an item that the source build does not have.
    fn copy(&mut self, doc: &mut BuildDocument, id: u32) -> u32 {
        if let Some(&copy) = self.ids.get(&id) {
            return copy;
        }
        let Some(item) = self.source.items.iter().find(|item| item.id == id) else {
            return 0;
        };
        let copy = next_item_id(doc);
        doc.items.push(RawItem {
            id: copy,
            ..item.clone()
        });
        self.ids.insert(id, copy);
        copy
    }

    /// Gives `group` the ID of the copy of the item that grants it. Returns whether the group
    /// stays: a group of an item without a copy goes.
    fn keep_group(&self, group: &mut SkillGroup) -> bool {
        let Some(granted) = (group.source.as_deref()).and_then(|it| it.strip_prefix(ITEM_SOURCE))
        else {
            return true;
        };
        let copy = granted.split_once(':').and_then(|(id, name)| {
            let copy = self.ids.get(&id.parse().ok()?)?;
            Some(format!("{ITEM_SOURCE}{copy}:{name}"))
        });
        let is_kept = copy.is_some();
        group.source = copy;
        is_kept
    }
}

/// Copies the active skill set of `source` to `doc`. `minion_items` is the active item set of the
/// source build and its copy, for the skills whose minions wear an item set.
fn merge_skills(
    doc: &mut BuildDocument,
    source: &BuildDocument,
    items: &ItemCopies<'_>,
    minion_items: Option<(u32, u32)>,
) -> Result<(), BuildError> {
    let Some(set) = active_skill_set_ref(source) else {
        return Ok(());
    };
    let mut set = set.clone();
    let main = usize::try_from(source.meta.main_socket_group.max(1) - 1).unwrap_or(0);
    let mut main_copy = 0;
    let mut groups = Vec::with_capacity(set.groups.len());
    for (index, mut group) in set.groups.into_iter().enumerate() {
        if !items.keep_group(&mut group) {
            continue;
        }
        if index == main {
            main_copy = groups.len();
        }
        let copied_set = |id: &mut Option<u32>| {
            *id = minion_items.and_then(|(from, to)| (*id == Some(from)).then_some(to));
        };
        for gem in &mut group.gems {
            copied_set(&mut gem.skill_minion_item_set);
            copied_set(&mut gem.calcs.skill_minion_item_set);
        }
        groups.push(group);
    }
    set.groups = groups;
    push_set(&mut doc.skill_sets, &mut doc.active_skill_set, set)?;
    doc.meta.main_socket_group = u32::try_from(main_copy).unwrap_or(0).saturating_add(1);
    for (library, monsters) in [
        (&mut doc.meta.specters, &source.meta.specters),
        (
            &mut doc.meta.beast_companions,
            &source.meta.beast_companions,
        ),
    ] {
        for monster in monsters {
            if !library.contains(monster) {
                library.push(monster.clone());
            }
        }
    }
    Ok(())
}

/// Copies the active set of each kind in `parts` of `source` to the active build of `state`.
pub(super) fn merge_parts(
    state: &mut BuildState,
    source: &BuildDocument,
    parts: &[SetKind],
) -> Result<(), BuildError> {
    let mut items = ItemCopies {
        source,
        ids: BTreeMap::new(),
    };
    let doc = state.active_build_mut()?;
    let mut spec = None;
    if parts.contains(&SetKind::TreeSpec)
        && let Some(found) = active_spec(source)
    {
        let mut copy = found.clone();
        copy.title = Some(imported_title(copy.title.as_deref()));
        for item in copy.sockets.values_mut() {
            *item = items.copy(doc, *item);
        }
        spec = Some(copy);
    }
    let mut minion_items = None;
    if parts.contains(&SetKind::ItemSet)
        && let Some(found) = active_item_set_ref(source)
    {
        let mut set = found.clone();
        for slot in &mut set.slots {
            slot.item_id = items.copy(doc, slot.item_id);
        }
        push_set(&mut doc.item_sets, &mut doc.active_item_set, set)?;
        minion_items = Some((found.id, doc.active_item_set));
    }
    if parts.contains(&SetKind::SkillSet) {
        merge_skills(doc, source, &items, minion_items)?;
    }
    if parts.contains(&SetKind::ConfigSet)
        && let Some(found) = active_config_set(source)
    {
        push_set(
            &mut doc.config_sets,
            &mut doc.active_config_set,
            found.clone(),
        )?;
    }
    match spec {
        Some(spec) => push_tree_spec(state, spec, true).map(|_| ()),
        None => Ok(()),
    }
}
