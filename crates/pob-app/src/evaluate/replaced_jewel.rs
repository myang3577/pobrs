//! A calculation with another jewel in one tree socket, as upstream's
//! `calcFunc({ repSlotName, repItem })` does for a jewel slot.

use pob_core::CalcRequest;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_poe1::calc::ReplacedJewel;

use super::{UnifiedCalcOutput, active_spec_index, evaluate_request};
use crate::{AppError, GameBundle};

/// Calculates `doc` with `jewel` in place of the jewel of its socket. Only the items change: the
/// passive tree keeps the jewels of the spec for its cluster subgraphs and conquered passives.
///
/// # Errors
///
/// Returns the errors of [`super::evaluate_build`].
pub(crate) fn evaluate_with_replaced_jewel(
    doc: &BuildDocument,
    bundle: &GameBundle,
    jewel: ReplacedJewel<'_>,
) -> Result<UnifiedCalcOutput, AppError> {
    evaluate_request(doc, bundle, &CalcRequest::default(), Some(jewel)).map(|(output, _)| output)
}

/// `doc` with the jewel in its socket. `PoE` 2 has no cluster subgraphs.
pub(super) fn with_jewel_in_socket(doc: &BuildDocument, jewel: ReplacedJewel<'_>) -> BuildDocument {
    let mut doc = doc.clone();
    let item: &RawItem = jewel.item;
    doc.items.push(item.clone());
    if let Some(spec) = active_spec_index(&doc).and_then(|index| doc.specs.get_mut(index)) {
        spec.sockets.insert(jewel.socket, item.id);
    }
    doc
}
