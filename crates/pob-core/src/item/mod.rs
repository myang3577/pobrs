//! Game-neutral item data.

pub mod card;
pub mod card_note;
pub mod consumable;
pub mod flask_stats;
mod markup;
pub mod mod_magnitude;
pub mod requirements;
pub mod stat_hash;
mod timeless;
pub mod usage;
pub mod variant;

pub use markup::escape_ggg_string;
pub use timeless::{conqueror_display_name, timeless_seed, timeless_seed_lines};
