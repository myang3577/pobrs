//! The jewel radii of a tree version and the nodes that each radius reaches.

mod geometry;
mod radii;

pub use geometry::TreeGeometry;
pub use radii::jewel_radii;
pub(super) use radii::jewel_ring;
