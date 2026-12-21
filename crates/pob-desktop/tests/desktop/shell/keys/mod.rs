//! The keys of the shell: the one shortcut scheme of the app, and the quick switcher.

mod quick_switcher;
mod shortcuts;
mod switcher_objects;
mod switcher_places;

use gpui::VisualTestContext;

use super::{bound_action, open_shell, write_both_games};

/// Opens the quick switcher with Mod+K, types `text`, and presses `submit`.
fn run_switcher(text: &str, submit: &str, visual: &mut VisualTestContext) {
    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    visual.simulate_input(text);
    visual.run_until_parked();
    visual.simulate_keystrokes(submit);
    visual.run_until_parked();
}
