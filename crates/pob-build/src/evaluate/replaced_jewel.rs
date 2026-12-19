//! A calculation with another jewel in one tree socket, as upstream's
//! `calcFunc({ repSlotName, repItem })` does for a jewel slot.

use pob_core::CalcRequest;
use pob_core::build_xml::BuildDocument;
use pob_poe1::calc::ReplacedJewel;

use super::{UnifiedCalcOutput, active_spec, active_spec_index, evaluate_request};
use crate::{BuildError, GameData};

/// Calculates `doc` with `jewel` in place of the jewel of its socket. Only the items change: the
/// passive tree keeps the jewels of the spec for its cluster subgraphs and conquered passives.
///
/// # Errors
///
/// Returns the errors of [`super::evaluate_build`].
pub(crate) fn evaluate_with_replaced_jewel(
    doc: &BuildDocument,
    game_data: &GameData,
    jewel: ReplacedJewel<'_>,
) -> Result<UnifiedCalcOutput, BuildError> {
    evaluate_request(doc, game_data, &CalcRequest::default(), Some(jewel)).map(|(output, _)| output)
}

/// Adds a temporary allocation for the item calculation when the socket is unallocated.
pub(super) fn with_allocated_socket(doc: &BuildDocument, socket: u32) -> Option<BuildDocument> {
    let spec = active_spec(doc)?;
    if spec.nodes.contains(&socket) {
        return None;
    }
    let mut allocated = doc.clone();
    let index = active_spec_index(doc)?;
    allocated.specs.get_mut(index)?.nodes.push(socket);
    Some(allocated)
}

/// `doc` with the jewel in its allocated socket, for the item modifiers of `PoE` 2.
pub(super) fn with_jewel_in_socket(doc: &BuildDocument, jewel: ReplacedJewel<'_>) -> BuildDocument {
    let mut socketed = with_allocated_socket(doc, jewel.socket).unwrap_or_else(|| doc.clone());
    socketed.items.push(jewel.item.clone());
    if let Some(spec) = active_spec_index(&socketed).and_then(|index| socketed.specs.get_mut(index))
    {
        spec.sockets.insert(jewel.socket, jewel.item.id);
    }
    socketed
}
