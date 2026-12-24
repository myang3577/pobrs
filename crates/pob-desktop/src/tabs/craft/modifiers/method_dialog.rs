//! The dialog that asks for the method whose modifiers the list shows.

use gpui::{
    Context, Entity, Focusable, IntoElement, ParentElement, Render, Styled, WeakEntity, Window,
    div, px,
};
use rubigo::Modal;

use crate::tabs::craft::methods::MethodList;
use crate::tabs::craft::shared::pick_list::closes;
use crate::tabs::craft::state::CraftState;

/// Width of the dialog.
const DIALOG_WIDTH: f32 = 860.;
/// Height of the list of methods.
const LIST_HEIGHT: f32 = 540.;

/// The dialog around the method list. A pick is an event of the list.
pub(super) struct MethodDialog {
    pub(super) methods: Entity<MethodList>,
    pub(super) state: WeakEntity<CraftState>,
}

impl Render for MethodDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Modal::new("craft-pool-methods", "Choose a method")
            .w(px(DIALOG_WIDTH))
            .initial_focus(self.methods.focus_handle(cx))
            .on_close(closes(&self.state))
            .child(div().h(px(LIST_HEIGHT)).child(self.methods.clone()))
    }
}
