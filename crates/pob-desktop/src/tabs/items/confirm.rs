//! The confirmation of destructive item list actions (upstream `main:OpenConfirmPopup`).

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use rubigo::{Button, Modal};

use super::ItemsTab;
use super::hover::tagged;

/// What a confirmation does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ConfirmAction {
    /// Deletes these items of the build.
    DeleteItems(Vec<u32>),
    /// Removes a shared item.
    RemoveShared(u32),
}

/// An open confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ConfirmState {
    pub(super) title: String,
    pub(super) message: String,
    pub(super) action: ConfirmAction,
}

impl ItemsTab {
    /// Opens a confirmation.
    pub(super) fn ask(
        &mut self,
        title: &str,
        message: String,
        action: ConfirmAction,
        cx: &mut Context<Self>,
    ) {
        self.confirm = Some(ConfirmState {
            title: title.to_owned(),
            message,
            action,
        });
        cx.notify();
    }

    fn close_confirm(&mut self, cx: &mut Context<Self>) {
        self.confirm = None;
        cx.notify();
    }

    fn run_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };
        match confirm.action {
            ConfirmAction::DeleteItems(ids) => self.delete_items(ids, cx),
            ConfirmAction::RemoveShared(id) => self.remove_shared(id, cx),
        }
        cx.notify();
    }

    pub(super) fn render_confirm(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let confirm = self.confirm.as_ref()?;
        let close = cx.entity().downgrade();
        let cancel = cx.entity().downgrade();
        let ok = cx.entity().downgrade();
        let lines = confirm
            .message
            .lines()
            .map(|line| div().child(line.to_owned()));
        Some(
            Modal::new("item-confirm", confirm.title.clone())
                .close_button(false)
                .w(px(420.))
                .on_close(move |_, cx| {
                    let _ = close.update(cx, Self::close_confirm);
                })
                .child(div().flex().flex_col().children(lines))
                .footer(tagged(
                    "item-confirm-ok".to_owned(),
                    Button::new("item-confirm-ok", "Delete")
                        .danger()
                        .on_click(move |_, _, cx| {
                            let _ = ok.update(cx, Self::run_confirmed);
                        }),
                ))
                .footer(tagged(
                    "item-confirm-cancel".to_owned(),
                    Button::new("item-confirm-cancel", "Cancel").on_click(move |_, _, cx| {
                        let _ = cancel.update(cx, Self::close_confirm);
                    }),
                ))
                .into_any_element(),
        )
    }
}
