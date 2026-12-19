//! The items of a draw list. Every position and size is in view pixels.

use crate::art::{ImageId, PixelRect, Sprite, Tint};
use crate::color::Rgba;
use crate::geometry::{Point, Rect, Size};

/// One thing to paint. A draw list paints its items in order, each over the ones before.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawItem {
    /// Fills the whole view with a color.
    Clear(Rgba),
    /// Repeats a whole image over the view.
    Tile(TileFill),
    /// Draws a part of an image into a rectangle.
    Sprite(SpriteDraw),
    /// Draws straight connector art along an edge.
    StraightConnector(StraightConnector),
    /// Draws a part of orbit connector art along an orbit arc.
    OrbitConnector(OrbitConnector),
    /// Strokes lines, arcs, and circles.
    Stroke(Stroke),
    /// Fills a shape.
    Fill(Fill),
    /// Draws a line of text.
    Text(TextLabel),
}

/// A whole image repeated over the view, as a pattern that pans with the tree.
#[derive(Debug, Clone, PartialEq)]
pub struct TileFill {
    /// The image. The whole image is one tile.
    pub image: ImageId,
    /// The position of the top-left corner of one tile.
    pub origin: Point,
    /// The size of one tile.
    pub tile: Size,
}

/// A part of an image drawn into a rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteDraw {
    /// The image.
    pub image: ImageId,
    /// The part of the image.
    pub source: PixelRect,
    /// Where the part draws, before the rotation.
    pub dest: Rect,
    /// A clockwise rotation in radians about the center of `dest`.
    pub rotation: f64,
    /// Whether the part draws upside down, mirrored about the horizontal middle of `dest`.
    pub flip_y: bool,
    /// Clips the art to the circle inscribed in `dest`, as a round skill icon.
    pub clip_circle: bool,
    /// Multiplies the color channels of the art.
    pub tint: Option<Tint>,
    /// The opacity of the art.
    pub alpha: f32,
}

impl SpriteDraw {
    /// The part `source` of `image` drawn into `dest`, unrotated and opaque.
    #[must_use]
    pub fn new(image: ImageId, source: PixelRect, dest: Rect) -> Self {
        Self {
            image,
            source,
            dest,
            rotation: 0.0,
            flip_y: false,
            clip_circle: false,
            tint: None,
            alpha: 1.0,
        }
    }

    /// The whole `sprite` drawn at `size`, centered on `center`.
    #[must_use]
    pub fn centered(sprite: &Sprite, center: Point, size: Size) -> Self {
        Self::new(sprite.image, sprite.rect, Rect::centered(center, size))
    }
}

/// Straight connector art: tiles of the art from `from` to `to`, the last tile cut to fit.
#[derive(Debug, Clone, PartialEq)]
pub struct StraightConnector {
    /// The image.
    pub image: ImageId,
    /// The part of the image with one tile. Its width runs along the edge.
    pub source: PixelRect,
    /// The start of the edge.
    pub from: Point,
    /// The end of the edge.
    pub to: Point,
    /// The length of one tile along the edge.
    pub tile_length: f64,
    /// The thickness of the connector across the edge.
    pub thickness: f64,
    /// Multiplies the color channels of the art.
    pub tint: Option<Tint>,
}

/// A quarter of orbit connector art, clipped to the part of the ring between two angles.
///
/// The art is a square of side `outer_radius` whose bottom-right corner is at `center`, turned
/// clockwise by `rotation` about `center`. Only the part between `inner_radius` and
/// `outer_radius` from `center`, and between `start_angle` and `end_angle`, shows.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitConnector {
    /// The image.
    pub image: ImageId,
    /// The part of the image with the quarter ring.
    pub source: PixelRect,
    /// The orbit center.
    pub center: Point,
    /// The side of the art square, which is the outer radius of the ring.
    pub outer_radius: f64,
    /// The inner radius of the shown part of the ring.
    pub inner_radius: f64,
    /// The clockwise turn of the art about `center`, in radians.
    pub rotation: f64,
    /// The start of the shown part, in radians clockwise from the positive X axis.
    pub start_angle: f64,
    /// The end of the shown part, at most a quarter turn after `start_angle`.
    pub end_angle: f64,
    /// Multiplies the color channels of the art.
    pub tint: Option<Tint>,
}

/// A part of a stroked path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    /// A straight line.
    Line {
        /// The start.
        from: Point,
        /// The end.
        to: Point,
    },
    /// A circular arc.
    Arc {
        /// The circle center.
        center: Point,
        /// The circle radius.
        radius: f64,
        /// The start angle, in radians clockwise from the positive X axis.
        start: f64,
        /// The end angle.
        end: f64,
        /// Whether the arc runs counterclockwise from `start` to `end`.
        counterclockwise: bool,
    },
    /// A whole circle.
    Circle {
        /// The center.
        center: Point,
        /// The radius.
        radius: f64,
    },
}

/// A soft glow around a stroke: a blurred copy of the stroke under it, without offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glow {
    /// The color of the glow.
    pub color: Rgba,
    /// The blur radius.
    pub blur: f64,
}

/// Segments stroked with one style.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// The segments, each its own subpath.
    pub segments: Vec<Segment>,
    /// The line color.
    pub color: Rgba,
    /// The line width.
    pub width: f64,
    /// The lengths of the dashes and the gaps between them. A solid line when empty.
    pub dash: Vec<f64>,
    /// A glow around the line.
    pub glow: Option<Glow>,
}

impl Stroke {
    /// A solid stroke of `segments`.
    #[must_use]
    pub fn solid(segments: Vec<Segment>, color: Rgba, width: f64) -> Self {
        Self {
            segments,
            color,
            width,
            dash: Vec::new(),
            glow: None,
        }
    }
}

/// A shape to fill.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A disc.
    Circle {
        /// The center.
        center: Point,
        /// The radius.
        radius: f64,
    },
    /// The ring between two circles.
    Annulus {
        /// The center.
        center: Point,
        /// The radius of the hole.
        inner: f64,
        /// The outer radius.
        outer: f64,
    },
    /// A closed polygon.
    Polygon(Vec<Point>),
}

/// A filled shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    /// The shape.
    pub shape: Shape,
    /// The fill color.
    pub color: Rgba,
}

/// A line of text centered on a point.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLabel {
    /// The text.
    pub text: String,
    /// The center of the text box.
    pub center: Point,
    /// The font size.
    pub size: f64,
    /// The font weight, as CSS `font-weight`.
    pub weight: u16,
    /// The text color.
    pub color: Rgba,
}
