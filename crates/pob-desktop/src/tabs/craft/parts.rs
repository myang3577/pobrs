//! The parts of the Craft page. Each part is a view below or beside the item header, and has its
//! own folder. A new part needs one line in [`PARTS`].

use gpui::{AnyView, App, AppContext, Entity, FocusHandle, Render, Window};
use rubigo::IconName;

use super::calculator::Calculator;
use super::modifiers::Modifiers;
use super::simulator::Simulator;
use super::state::CraftState;
use super::steps::StepByStep;

/// A part: a view on the shared state.
pub(super) trait CraftPart: Render + Sized {
    /// Makes the view. The page draws it only while [`CraftState::bench`] has an item, and keeps it
    /// while another part shows.
    fn new(state: Entity<CraftState>, window: &mut Window, cx: &mut gpui::Context<Self>) -> Self;

    /// What takes the focus when the user opens the part, so that the quick switcher lists the
    /// actions of the part. A part without actions has none.
    fn focus(&self) -> Option<FocusHandle> {
        None
    }
}

/// A part that the user opened.
pub(super) struct OpenedPart {
    pub(super) view: AnyView,
    /// [`CraftPart::focus`].
    pub(super) focus: Option<FocusHandle>,
}

/// An entry of the part switch.
pub(super) struct Part {
    /// Names the button of the part: `craft-part-<id>`.
    pub(super) id: &'static str,
    /// The label of the button.
    pub(super) label: &'static str,
    /// The icon of the button.
    pub(super) icon: IconName,
    /// Makes the view of the part.
    pub(super) open: fn(Entity<CraftState>, &mut Window, &mut App) -> OpenedPart,
}

impl Part {
    const fn of<P: CraftPart>(id: &'static str, label: &'static str, icon: IconName) -> Self {
        Self {
            id,
            label,
            icon,
            open: |state, window, cx| {
                let part = cx.new(|cx| P::new(state, window, cx));
                OpenedPart {
                    focus: part.read(cx).focus(),
                    view: part.into(),
                }
            },
        }
    }
}

/// The position of Step by step in [`PARTS`].
pub(super) const STEP_BY_STEP: usize = 0;

/// The position of the Calculator in [`PARTS`].
pub(super) const CALCULATOR: usize = 2;

/// The parts in the order of the switch.
pub(super) const PARTS: &[Part] = &[
    Part::of::<StepByStep>("steps", "Step by step", IconName::Hammer),
    Part::of::<Modifiers>("modifiers", "Modifiers", IconName::ListTree),
    Part::of::<Calculator>("calculator", "Calculator", IconName::Calculator),
    Part::of::<Simulator>("simulator", "Simulator", IconName::FlaskConical),
];
