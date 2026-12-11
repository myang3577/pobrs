//! `PoE` 1 item text parser and item helper tools.
//!
//! Ports `Item:ParseRaw` from `Classes/Item.lua` and the range helpers from
//! `Modules/ItemTools.lua`.

mod base;
mod bases;
mod controls;
mod finish;
mod magnitude;
mod modline;
mod parse;
mod scan;
mod spec;
mod store;
mod text;
mod tools;
mod types;
mod variant;

pub use bases::{ItemBase, ItemBases};
pub use controls::{CraftModSource, ItemControlMeta, RollableModLine};
pub use pob_core::item::variant::{VariantOption, VariantSelection};
pub use tools::{
    DEFAULT_ITEM_AFFIX_QUALITY, apply_range, apply_value_scalar, is_mod_line_scalable,
    is_zero_value_line,
};
pub(crate) use types::default_socket_color;
pub use types::{
    ItemAffix, ItemInfluence, ItemModLine, ItemModTags, ItemRarity, ItemSocketGroup, ParsedItem,
    SocketColor,
};
