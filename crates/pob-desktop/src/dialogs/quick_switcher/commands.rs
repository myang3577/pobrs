//! The Commands group: the actions that have a handler where the focus is, from the action
//! registry. A new action with a doc comment and a handler is a command without a change here.

use gpui::{App, Window};
use pob_core::Game;

use super::rows::{SwitcherGroup, SwitcherRow, SwitcherTarget};
use crate::header::game_metadata::game_label;

/// Whether the switcher lists an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionListing {
    /// A command row shows the action where it has a handler.
    Shown,
    /// No row shows the action.
    Hidden,
}

/// The namespaces of the user commands. Their actions show unless [`HIDDEN_ACTIONS`] names them.
const SHOWN_NAMESPACES: &[&str] = &[
    "pob_desktop",
    "atlas",
    "compare",
    "tree",
    "notes",
    "items",
    "skills",
    "config",
    "party",
];

/// The namespaces of keys that move inside one control or dialog, and of GPUI itself.
const HIDDEN_NAMESPACES: &[&str] = &[
    "calcs_breakdown",
    "database",
    "keywords",
    "list",
    "menu",
    "modal",
    "mod_browser",
    "number_field",
    "quick_switcher",
    "rubigo",
    "select",
    "text_control",
    "zed",
];

/// The actions of the shown namespaces that need the pointer, a key held down, or an update that
/// a check found, or that the switcher itself runs.
pub const HIDDEN_ACTIONS: &[&str] = &[
    "pob_desktop::DismissPopover",
    "pob_desktop::DownloadUpdate",
    "pob_desktop::RestartToUpdate",
    "pob_desktop::SelectPage",
    "pob_desktop::ToggleQuickSwitcher",
    "items::OpenHoveredItem",
    "tree::ClearPointer",
    "tree::PanLeft",
    "tree::PanRight",
    "tree::SearchPrev",
    "tree::ZoomInFast",
    "tree::ZoomOutFast",
];

/// Whether the switcher lists the action `name`. `None` for an action of a namespace that is in
/// neither list: a test makes each new namespace choose.
#[must_use]
pub fn action_listing(name: &str) -> Option<ActionListing> {
    let namespace = name
        .split_once("::")
        .map_or(name, |(namespace, _)| namespace);
    if HIDDEN_NAMESPACES.contains(&namespace) || HIDDEN_ACTIONS.contains(&name) {
        Some(ActionListing::Hidden)
    } else if SHOWN_NAMESPACES.contains(&namespace) {
        Some(ActionListing::Shown)
    } else {
        None
    }
}

/// The command rows of the actions that have a handler at the focus of `window`. Call it before
/// the switcher takes the focus.
pub(super) fn command_rows(window: &Window, cx: &App) -> Vec<SwitcherRow> {
    let os = cx.platform_info().os;
    let docs = cx.action_documentation();
    let focus = window.focused(cx);
    window
        .available_actions(cx)
        .into_iter()
        .filter(|action| action_listing(action.name()) == Some(ActionListing::Shown))
        .map(|action| {
            let name = action.name();
            // The key of the focus path: a key of another view does not run the action here.
            let binding = focus.as_ref().map_or_else(
                || window.highest_precedence_binding_for_action(action.as_ref()),
                |focus| window.highest_precedence_binding_for_action_in(action.as_ref(), focus),
            );
            let keys = binding.map(|binding| {
                binding
                    .keystrokes()
                    .iter()
                    .map(|keystroke| keystroke.display(os).to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .into()
            });
            SwitcherRow {
                key: name.into(),
                title: title(name).into(),
                detail: docs.get(name).map(|doc| (*doc).into()),
                keys,
                art: None,
                group: SwitcherGroup::Command,
                target: SwitcherTarget::Action(action),
            }
        })
        .collect()
}

/// The command row that switches from `active` to the other game. As the game
/// rail, it starts a new build of that game.
#[must_use]
pub fn game_row(active: Game) -> SwitcherRow {
    let other = match active {
        Game::Poe1 => Game::Poe2,
        Game::Poe2 => Game::Poe1,
    };
    let label = game_label(other);
    SwitcherRow {
        key: format!("game:{label}").into(),
        title: format!("Switch to {label}").into(),
        detail: Some(format!("Start a new {label} build").into()),
        keys: None,
        art: None,
        group: SwitcherGroup::Command,
        target: SwitcherTarget::Game(other),
    }
}

/// The words of the type name of the action `name`: `pob_desktop::SaveAs` is "Save As", and a
/// digit starts a word.
fn title(name: &str) -> String {
    let type_name = name
        .rsplit_once("::")
        .map_or(name, |(_, type_name)| type_name);
    let mut title = String::with_capacity(type_name.len() + 4);
    let mut previous: Option<char> = None;
    for c in type_name.chars() {
        let starts_word = previous.is_some_and(|p| {
            (c.is_uppercase() && (p.is_lowercase() || p.is_ascii_digit()))
                || (c.is_ascii_digit() && p.is_alphabetic())
        });
        if starts_word {
            title.push(' ');
        }
        title.push(c);
        previous = Some(c);
    }
    title
}

#[cfg(test)]
mod tests {
    use super::{ActionListing, action_listing, title};

    #[test]
    fn the_title_has_the_words_of_the_type_name() {
        assert_eq!(title("pob_desktop::SaveAs"), "Save As");
        assert_eq!(title("pob_desktop::Undo"), "Undo");
        assert_eq!(title("example::SelectTab1"), "Select Tab 1");
        assert_eq!(title("tree::ZoomIn"), "Zoom In");
    }

    #[test]
    fn hidden_actions_of_shown_namespaces_stay_hidden() {
        assert_eq!(
            action_listing("pob_desktop::Save"),
            Some(ActionListing::Shown)
        );
        assert_eq!(
            action_listing("pob_desktop::DismissPopover"),
            Some(ActionListing::Hidden)
        );
        assert_eq!(
            action_listing("text_control::Left"),
            Some(ActionListing::Hidden)
        );
        assert_eq!(action_listing("new_namespace::Action"), None);
    }
}
