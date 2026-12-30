//! The parts of the entry of a unique item: its variants, its Foulborn modifiers, and what a
//! Timeless Jewel does to passives.

mod conquered;
mod foulborn;
mod variants;

pub(super) use conquered::{MAX_OPEN_ROWS, render_conquered};
pub(super) use foulborn::render_foulborn;
