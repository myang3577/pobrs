//! Tints of art, as upstream `SetDrawColor` before an image draw.

use crate::color::Rgba;

/// A tint of the color channels of the art. The alpha of the art stays. All tints but
/// [`Self::Recolor`] multiply each channel, as upstream `SetDrawColor` (`PassiveTreeView.lua`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tint {
    /// `^xBFBFBF`: the connectors of the ascendancies that are not the build's own.
    InactiveGray,
    /// `^x00FF00`: the connectors and frames of the nodes that the hovered Unseen Path unlocks.
    BrightGreen,
    /// Another color, such as the color of a jewel radius.
    Color(Rgba),
    /// The color of the power heatmap, in place of the hue of the art: the tint multiplies a
    /// light gray copy of the art. A blue multiplied with red or gold art is almost black, and
    /// dark art hides the color on a zoomed-out tree.
    Recolor(Rgba),
}

impl Tint {
    /// The color that multiplies the art.
    #[must_use]
    pub const fn multiplier(self) -> Rgba {
        match self {
            Self::InactiveGray => Rgba::rgb(0xbf, 0xbf, 0xbf),
            Self::BrightGreen => Rgba::rgb(0x00, 0xff, 0x00),
            Self::Color(color) | Self::Recolor(color) => color,
        }
    }
}
