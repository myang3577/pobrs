//! The socket groups that the build keeps for the skills that passives and items grant.

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;

use super::{with_item_groups, with_tree_groups};
use crate::calc::Poe2GameData;
use crate::calc::setup::{passives_have_flag, weapon_sets};
use crate::calc::skill::active_skill_set;

/// Returns `doc` with the socket groups that the calculation uses: one group for each skill that
/// a passive, an item, or the default attack of a weapon grants, in this order, without the groups
/// whose skill nothing grants any more. Upstream keeps these changes in the build
/// (`CalcSetup.lua:1890-2152`). `None` when no group changes.
#[must_use]
pub fn with_granted_groups(doc: &BuildDocument, game: &Poe2GameData<'_>) -> Option<BuildDocument> {
    let granted = with_calculated_groups(doc, game);
    with_main_group_in_list(granted.as_ref().unwrap_or(doc)).or(granted)
}

/// [`with_granted_groups`] before the number of a removed main group goes back into the list.
/// Upstream does that after it adds the Thorns group (`CalcSetup.lua:2159`), which the
/// calculation adds later (`with_thorns`).
pub(in crate::calc) fn with_calculated_groups(
    doc: &BuildDocument,
    game: &Poe2GameData<'_>,
) -> Option<BuildDocument> {
    let clamped = with_main_group_in_list(doc);
    let doc = clamped.as_ref().unwrap_or(doc);
    let start = doc;
    let (_, env) = weapon_sets::resolve(doc, *game, CalcMode::Effective);
    let with_tree = with_tree_groups(doc, &env, game.tree, game.data);
    let doc = with_tree.as_ref().unwrap_or(doc);
    let has_flag = |name: &str| passives_have_flag(doc, *game, name);
    // Upstream adds the groups of the tree and of the items in one pass, and calculates again
    // when the main group of the build changes in that pass (`CalcSetup.lua:2155-2167`).
    let with_items = with_item_groups(doc, start, game.data, has_flag).map(|granted| granted.doc);
    with_items.or(with_tree).or(clamped)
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
