//! View models of the Configuration tab (upstream `ConfigTab.lua`): the values of the options in
//! the build, the options that show with their short names and effects, the column layout of the
//! sections, the tooltips, the Mod Browser search, and the custom modifier blocks.

pub mod custom_mods;
pub mod effect;
pub mod label;
pub mod layout;
pub mod maximum;
pub mod mod_search;
mod options;
pub mod tooltip;
pub mod visible;

#[cfg(test)]
mod tests;

pub use options::{
    CharacterChoice, ConfigEdit, ListChoice, NOT_SET, OptionRow, OptionValue, config_edit,
    default_text, list_choices, option_rows, selected_boss_preset, value_text,
};
