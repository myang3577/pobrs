//! Asks before an item from the build drops the item of the page and its history.

use gpui::{
    AppContext, Context, IntoElement, ParentElement, Render, Styled, WeakEntity, Window, div, px,
};
use pob_session::crafting::bench::CraftingBench;
use rubigo::{Button, Modal};

use super::CraftState;

/// The question of [`CraftState::offer`]. It holds the new item until the user answers.
pub(super) struct ConfirmDrop {
    state: WeakEntity<CraftState>,
    bench: CraftingBench,
}

impl CraftState {
    /// Puts `bench` on the page. When the item of the page has a history, it asks first.
    pub(super) fn offer(&mut self, bench: Result<CraftingBench, String>, cx: &mut Context<Self>) {
        match bench {
            Ok(bench)
                if self
                    .bench()
                    .is_some_and(|own| own.can_undo() || own.can_redo()) =>
            {
                let state = cx.weak_entity();
                let dialog = cx.new(|_| ConfirmDrop { state, bench });
                self.open_dialog(dialog, cx);
            }
            bench => self.put(bench, cx),
        }
    }
}

impl Render for ConfirmDrop {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (close, cancel) = (self.state.clone(), self.state.clone());
        Modal::new("craft-drop", "Replace the item on this page")
            .close_button(false)
            .w(px(420.))
            .on_close(move |_, cx| {
                let _ = close.update(cx, CraftState::close_dialog);
            })
            .child(div().child(
                "The new item removes the current item and its history from the Crafting page. \
                 You cannot undo this.",
            ))
            .footer(
                Button::new("craft-drop-ok", "Replace")
                    .danger()
                    .on_click(cx.listener(|dialog, _, _, cx| {
                        let bench = dialog.bench.clone();
                        let _ = dialog.state.update(cx, |state, cx| {
                            state.close_dialog(cx);
                            state.put(Ok(bench), cx);
                        });
                    })),
            )
            .footer(
                Button::new("craft-drop-cancel", "Cancel").on_click(move |_, _, cx| {
                    let _ = cancel.update(cx, CraftState::close_dialog);
                }),
            )
    }
}
