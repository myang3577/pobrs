//! The marks of the build on the tree: annotations, jewel radii, the power heatmap, refunds, the
//! spec comparison, weapon sets, and ascendancy labels.

mod annotations;
mod ascendancy_labels;
mod jewel_radius;
mod jewel_rings;
mod power;
mod spec_compare;
#[cfg(test)]
pub(crate) mod test_radii;
mod weapon_sets;

pub use self::annotations::AnnotationIndex;
pub(crate) use self::ascendancy_labels::ascendancy_labels;
pub use self::jewel_radius::{
    CLUSTER_NODE_ID_MIN, FixedJewelRadii, SocketRadius, is_cluster_child_socket, is_variable_jewel,
    jewel_radius_of, socket_radii,
};
pub(crate) use self::jewel_rings::{JewelRing, jewel_rings};
pub use self::power::{
    dual_power_color, dual_power_colors, heatmap_colors, power_color, power_colors,
};
pub use self::spec_compare::SpecCompare;
pub use self::weapon_sets::{WeaponSet, WeaponSetNodes};
