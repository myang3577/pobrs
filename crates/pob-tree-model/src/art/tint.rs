//! Tints of art, as upstream `SetDrawColor` before an image draw.

use crate::color::Rgba;

/// An upstream `SetDrawColor` tint, which multiplies each color channel of the art by the tint
/// (`PassiveTreeView.lua`). The alpha of the art stays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tint {
    /// `^xBFBFBF`: the connectors of the ascendancies that are not the build's own.
    InactiveGray,
    /// `^x00FF00`: the connectors and frames of the nodes that the hovered Unseen Path unlocks.
    BrightGreen,
    /// Another color, such as the color of a jewel radius.
    Color(Rgba),
}

impl Tint {
    /// The color that multiplies the art.
    #[must_use]
    pub const fn multiplier(self) -> Rgba {
        match self {
            Self::InactiveGray => Rgba::rgb(0xbf, 0xbf, 0xbf),
            Self::BrightGreen => Rgba::rgb(0x00, 0xff, 0x00),
            Self::Color(color) => color,
        }
    }
}
