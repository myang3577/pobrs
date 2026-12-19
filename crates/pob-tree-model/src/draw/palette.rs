//! The colors of the plain tree and of the marks of the pointer.

use crate::color::Rgba;
use crate::layout::NodeStyle;

/// The view background.
pub(crate) const BACKGROUND: Rgba = Rgba::rgb(0x10, 0x12, 0x16);
/// An unallocated edge without art.
pub(crate) const EDGE: Rgba = Rgba::rgb(0x3a, 0x3f, 0x4b);
/// An allocated edge without art, and the frame of an allocated plain node.
pub(crate) const ALLOCATED_EDGE: Rgba = Rgba::rgb(0xe8, 0xb8, 0x4a);
/// An allocated plain node.
pub(crate) const ALLOCATED_NODE: Rgba = Rgba::rgb(0xff, 0xd8, 0x70);
/// The ring of the hovered node.
pub(crate) const HOVER: Rgba = Rgba::rgb(0xff, 0xff, 0xff);
/// The ring of a search match.
pub(crate) const MATCH: Rgba = Rgba::rgb(0xff, 0xb0, 0x00);
/// The second ring of the search match that the user stepped to.
pub(crate) const MATCH_CURRENT: Rgba = Rgba::rgb(0xff, 0x5a, 0x36);
/// The path between a Split Personality socket and the class start (upstream
/// `SPLITPERSONALITY`).
pub(crate) const CLASS_START_PATH: Rgba = Rgba::rgb(0xff, 0xd6, 0x2a);
/// The previewed path.
pub(crate) const PATH: Rgba = Rgba::rgb(0x4f, 0xd8, 0xeb);

/// The disc color of a plain node of `kind`.
pub(crate) const fn kind_color(kind: NodeStyle) -> Rgba {
    match kind {
        NodeStyle::Keystone => Rgba::rgb(0xd9, 0x53, 0x4f),
        NodeStyle::Mastery => Rgba::rgb(0x9b, 0x6b, 0xd1),
        NodeStyle::Normal => Rgba::rgb(0x7a, 0x81, 0x90),
        NodeStyle::Notable => Rgba::rgb(0x4a, 0x90, 0xd9),
        NodeStyle::Socket => Rgba::rgb(0x4c, 0xae, 0x6a),
        NodeStyle::Start => Rgba::rgb(0xc8, 0xcd, 0xd6),
    }
}

/// The frame color of a plain node of `kind`.
pub(crate) const fn frame_color(kind: NodeStyle) -> Rgba {
    match kind {
        NodeStyle::Keystone => Rgba::rgb(0xf0, 0xa0, 0x9c),
        NodeStyle::Mastery => Rgba::rgb(0xcd, 0xb4, 0xee),
        NodeStyle::Normal => Rgba::rgb(0x7a, 0x81, 0x90),
        NodeStyle::Notable => Rgba::rgb(0x9c, 0xc7, 0xf2),
        NodeStyle::Socket => Rgba::rgb(0x8f, 0xdc, 0xa8),
        NodeStyle::Start => Rgba::rgb(0xff, 0xff, 0xff),
    }
}
