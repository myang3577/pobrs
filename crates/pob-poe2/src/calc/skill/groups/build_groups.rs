//! The socket groups that the build keeps for the skills that passives and items grant.

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;

use super::{with_item_groups, with_tree_groups};
use crate::calc::Poe2GameData;
use crate::calc::setup::{passives_have_flag, weapon_sets};
use crate::calc::skill::{active_skill_set, with_valid_gem_levels};

/// Most passes that [`with_granted_groups`] makes. A pass can clear the slot of a group, so the
/// next pass replaces the group; then the groups stay as they are.
const MAX_PASSES: usize = 4;

/// Returns `doc` with the socket groups that the calculation uses: one group for each skill that
/// a passive, an item, or the default attack of a weapon grants, in this order, without the groups
/// whose skill nothing grants any more. Upstream keeps these changes in the build
/// (`CalcSetup.lua:1890-2152`), and calculates a build more than once after each change, so the
/// groups are those that one more pass keeps. Each gem first gets a level that its skill has, as
/// upstream sets it when it reads a group. `None` when no group or level changes.
#[must_use]
pub fn with_granted_groups(doc: &BuildDocument, game: &Poe2GameData<'_>) -> Option<BuildDocument> {
    let mut result = with_valid_gem_levels(doc, game.data);
    for _ in 0..MAX_PASSES {
        match granted_groups_pass(result.as_ref().unwrap_or(doc), game) {
            Some(next) => result = Some(next),
            None => break,
        }
    }
    result
}

fn granted_groups_pass(doc: &BuildDocument, game: &Poe2GameData<'_>) -> Option<BuildDocument> {
    let clamped = with_main_group_in_list(doc);
    let doc = clamped.as_ref().unwrap_or(doc);
    let (_, env) = weapon_sets::resolve(doc, *game, CalcMode::Effective);
    let with_tree = with_tree_groups(doc, &env, game.tree, game.data);
    let doc = with_tree.as_ref().unwrap_or(doc);
    let with_items = with_item_groups(doc, game.data, |name| passives_have_flag(doc, *game, name))
        .map(|granted| granted.doc);
    let doc = with_items.as_ref().unwrap_or(doc);
    with_main_group_in_list(doc)
        .or(with_items)
        .or(with_tree)
        .or(clamped)
}

/// `doc` with a main group number that is at most the number of groups, as upstream keeps it
/// (`CalcSetup.lua:1083-1086`). `None` when the number is in the list.
fn with_main_group_in_list(doc: &BuildDocument) -> Option<BuildDocument> {
    let count = active_skill_set(doc).map_or(0, |set| set.groups.len());
    let last = u32::try_from(count.max(1)).unwrap_or(u32::MAX);
    (doc.meta.main_socket_group > last).then(|| {
        let mut doc = doc.clone();
        doc.meta.main_socket_group = last;
        doc
    })
}
