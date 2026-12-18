//! The text model of the Notes tab: upstream colour codes, edits of the text without its codes,
//! and the undo history of the notes editor (`NotesTab.lua`, `EditControl.lua`).

mod color_codes;
mod history;
mod visible;

pub use color_codes::{
    COLOR_BUTTONS, ColorButton, ColoredPart, DEFAULT_COLOR, color_selection, colored_parts,
};
pub use history::NotesHistory;
pub use visible::{
    NotesText, TextEdit, apply_visible_edit, colored_text, find_edit, replace_range, text_range,
    visible_index, visible_text,
};
