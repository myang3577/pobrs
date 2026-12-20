//! The stat changes in the tooltips of a compared build: of its passive nodes and of its items,
//! which upstream `CompareEntry` calculates on the compared build.

use pob_build::{ComparedItem, ItemComparison, NodeDiffPreview};

use crate::{BuildSession, SessionError};

impl BuildSession {
    /// The stat changes of the compared build at `index` when it allocates the nodes of `path`,
    /// or toggles `node_id` without a path, in allocation mode `weapon_set`. With `alone`, also
    /// the change of `node_id` alone, as the node tooltip of the Tree tab shows it.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no compared build at `index` or the calculation fails.
    pub fn preview_compared_nodes(
        &self,
        index: usize,
        node_id: u32,
        path: Option<&[u32]>,
        alone: bool,
        weapon_set: u32,
    ) -> Result<(NodeDiffPreview, Option<NodeDiffPreview>), SessionError> {
        let state = self.lock()?;
        let compared = state.compared_build(index)?;
        let main = match path {
            Some(nodes) => compared.preview_nodes_allocation(nodes, weapon_set)?,
            None => compared.preview_node_toggle(node_id, weapon_set)?,
        };
        let alone = alone
            .then(|| compared.preview_node_alone(node_id, weapon_set).ok())
            .flatten();
        Ok((main, alone))
    }

    /// Stat changes of `item` of the compared build at `index` in each place of that build that
    /// it fits, or only in `slot`, outside the session lock.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no compared build at `index`, the item is missing, or the
    /// calculation fails.
    pub fn compare_compared_build_item(
        &self,
        index: usize,
        item: &ComparedItem,
        slot: Option<&str>,
    ) -> Result<Vec<ItemComparison>, SessionError> {
        let snapshot = self
            .lock()?
            .compared_build(index)?
            .item_comparison_snapshot(item, slot)?;
        snapshot.compute().map_err(SessionError::from)
    }
}
