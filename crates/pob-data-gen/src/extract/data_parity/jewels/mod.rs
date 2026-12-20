//! Data parity of the enchantment and jewel tables.

mod cluster_jewels;
mod crucible;
mod enchantments;
mod legion;
mod tattoos;

pub(in crate::extract) use cluster_jewels::check_cluster_jewels_parity;
pub(in crate::extract) use crucible::check_crucible_parity;
pub(in crate::extract) use enchantments::check_enchantments_parity;
pub(in crate::extract) use legion::check_legion_parity;
pub(in crate::extract) use tattoos::check_tattoos_parity;
