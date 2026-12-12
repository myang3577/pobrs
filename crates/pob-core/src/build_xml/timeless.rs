//! The state of the timeless jewel seed finder (`<Build><TimelessData>`, `buildMode:Load` and
//! `buildMode:Save` in `Build.lua`).

use std::str::FromStr;

use serde::{Deserialize, Serialize};

use super::BuildXmlError;
use super::reader::Reader;
use super::unmodelled::Unmodelled;

/// The options and the search lists of the timeless jewel seed finder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelessFinderState {
    /// Jewel type, 1 to 11, in the order of `timelessJewelTypes` (`jewelTypeId`). `None` until
    /// the finder opens.
    pub jewel_type: Option<u32>,
    /// Conqueror in the list of the jewel type, from 1 (`conquerorTypeId`). For jewel types 1
    /// to 6, 1 is `Any` and 2 to 4 are the conquerors.
    pub conqueror: Option<u32>,
    /// The two Devotion modifiers of Militant Faith (`devotionVariant1`, `devotionVariant2`).
    pub devotion_variants: [u32; 2],
    /// Jewel socket node (`jewelSocketId`). -1 is all sockets.
    pub socket: Option<i64>,
    /// Power stat of the fallback weights, from 1 (`fallbackWeightModeIdx`).
    pub fallback_weight_mode: Option<u32>,
    /// Whether only allocated passives count (`socketFilter`, `Filter Nodes`).
    pub socket_filter: bool,
    /// Whether a double click on a result sockets the jewel (`socketAllocate`). `PoE` 1 only.
    pub socket_allocate: bool,
    /// With `socket_filter`, unallocated passives within this many points count too
    /// (`socketFilterDistance`). `None` for a build without the element.
    pub socket_filter_distance: Option<u32>,
    /// Desired Legion passives, one per line: `id, weight, second weight, minimum weight`
    /// (`searchList`). `None` when the element has no such attribute.
    pub search_list: Option<String>,
    /// Fallback Legion passives in the format of `search_list` (`searchListFallback`).
    pub search_list_fallback: Option<String>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

impl Default for TimelessFinderState {
    /// The state of a new build (`buildMode:Init`).
    fn default() -> Self {
        Self {
            jewel_type: None,
            conqueror: None,
            devotion_variants: [1, 1],
            socket: None,
            fallback_weight_mode: None,
            socket_filter: false,
            socket_allocate: false,
            socket_filter_distance: None,
            search_list: Some(String::new()),
            search_list_fallback: Some(String::new()),
            unmodelled: Unmodelled::default(),
        }
    }
}

impl TimelessFinderState {
    /// Reads `<TimelessData>`. A number that does not parse is absent, as Lua `tonumber` gives
    /// `nil`.
    pub(super) fn read(mut node: Reader<'_, '_>) -> Result<Self, BuildXmlError> {
        let devotion = |node: &mut Reader<'_, '_>, name| number(node, name).unwrap_or(1);
        Ok(Self {
            jewel_type: number(&mut node, "jewelTypeId"),
            conqueror: number(&mut node, "conquerorTypeId"),
            devotion_variants: [
                devotion(&mut node, "devotionVariant1"),
                devotion(&mut node, "devotionVariant2"),
            ],
            socket: number(&mut node, "jewelSocketId"),
            fallback_weight_mode: number(&mut node, "fallbackWeightModeIdx"),
            socket_filter: node.flag("socketFilter", false),
            socket_allocate: node.flag("socketAllocate", false),
            socket_filter_distance: Some(number(&mut node, "socketFilterDistance").unwrap_or(0)),
            search_list: node.raw_text("searchList"),
            search_list_fallback: node.raw_text("searchListFallback"),
            unmodelled: node.unmodelled()?,
        })
    }
}

fn number<T: FromStr>(node: &mut Reader<'_, '_>, name: &'static str) -> Option<T> {
    node.attribute(name)?.trim().parse().ok()
}
