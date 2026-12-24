//! The crafting tool without its pages: the loaded engine, the item on the bench, modifier pools,
//! the odds calculator, plan simulations, prices, and what the settings keep.
//!
//! Each page has its own module, and its text comes from there. [`BuildSession::crafting`] loads
//! the engine of a game, which every page reads. Work that takes long takes a
//! [`pob_build::CancelToken`]: run it on a background thread, and take the token from the
//! [`LatestQuery`] of the page, so that a new query stops the old one.
//!
//! [`BuildSession::crafting`]: crate::BuildSession::crafting

pub mod bench;
pub mod calculator;
mod estimate;
mod game;
mod latest;
mod names;
pub mod pool;
pub mod prices;
pub mod saved;
pub mod simulator;
mod steps;
#[cfg(test)]
mod tests;
pub mod text;

pub use estimate::EstimateReason;
pub use game::CraftingGame;
pub use latest::LatestQuery;
