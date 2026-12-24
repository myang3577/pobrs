//! The item text dialog of upstream `ItemsTab`: "Create Custom Item from Text" for a new item, or
//! "Edit Item Text" for the display item. A rarity drop-down gives the `Rarity:` line of text that
//! has none.

use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled,
    Subscription, Window, div, px,
};
use pob_session::views::items::item_text::{RARITIES, dialog_item_text, edited_text, rarity_of};
use rubigo::{TextArea, TextAreaEvent};

use super::{
    EditingDialog, ItemDialogEvent, apply_edit, cancel_button, dialog_body, footer_button,
    item_modal,
};
use crate::session::SessionController;
use crate::tabs::items::select::choice::{self, Choice};

/// Width of the rarity drop-down: its longest rarity.
const RARITY_WIDTH: f32 = 80.;
/// Rows of the item text.
const TEXT_ROWS: usize = 24;

/// The item text dialog.
pub struct ItemTextDialog {
    session: Entity<SessionController>,
    /// Whether the dialog creates a new item, else it edits the display item.
    creating: bool,
    rarity: Choice<&'static str>,
    chosen_rarity: &'static str,
    text: Entity<TextArea>,
    saving: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ItemDialogEvent> for ItemTextDialog {}

impl EditingDialog for ItemTextDialog {
    fn saving(&mut self) -> &mut bool {
        &mut self.saving
    }

    fn saving_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_controls(cx);
    }
}

impl ItemTextDialog {
    /// The dialog of the display item text `raw`, or of a new item when `raw` is `None`.
    pub fn new(
        session: Entity<SessionController>,
        raw: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let raw_text = raw.unwrap_or_default();
        let (rarity, rarity_sub) = Choice::new(
            choice::select("item-text-rarity", "Rarity", cx),
            |dialog: &Self| Some(&dialog.rarity),
            |dialog: &mut Self, value, cx| {
                dialog.chosen_rarity = value;
                cx.notify();
            },
            cx,
        );
        let text = cx.new(|cx| {
            let mut area = TextArea::new(window, cx)
                .aria_label("Item text")
                .like_input()
                .mono()
                .rows(TEXT_ROWS);
            area.set_text(edited_text(raw_text), cx);
            area
        });
        let text_sub = cx.subscribe(&text, |_, _, event: &TextAreaEvent, cx| {
            if *event == TextAreaEvent::Change {
                cx.notify();
            }
        });
        let mut dialog = Self {
            session,
            creating: raw.is_none(),
            rarity,
            chosen_rarity: rarity_of(raw_text),
            text,
            saving: false,
            _subscriptions: vec![rarity_sub, text_sub],
        };
        dialog.sync_controls(cx);
        dialog
    }

    /// The text area of the item text.
    #[must_use]
    pub const fn text(&self) -> &Entity<TextArea> {
        &self.text
    }

    fn sync_controls(&mut self, cx: &mut Context<Self>) {
        let options = RARITIES
            .iter()
            .map(|&(value, label)| (label.to_owned(), value))
            .collect();
        self.rarity
            .set(options, Some(&self.chosen_rarity), self.saving, cx);
        let saving = self.saving;
        self.text
            .update(cx, |area, cx| area.set_disabled(saving, cx));
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let raw = dialog_item_text(self.text.read(cx).text().as_ref(), self.chosen_rarity);
        let session = self.session.clone();
        if self.creating {
            apply_edit(
                self,
                &session,
                move |session| {
                    let text = session.updated_item_text(&raw).unwrap_or(raw);
                    session.open_item_text(&text)
                },
                ItemDialogEvent::Opened,
                cx,
            );
        } else {
            apply_edit(
                self,
                &session,
                move |session| session.set_display_item_text(&raw),
                ItemDialogEvent::Closed,
                cx,
            );
        }
    }
}

impl Render for ItemTextDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, submit) = if self.creating {
            ("Create Custom Item from Text", "Create")
        } else {
            ("Edit Item Text", "Save")
        };
        let empty = self.text.read(cx).text().trim().is_empty();
        let dialog = cx.entity().downgrade();
        item_modal("item-text-dialog", title, cx)
            .close_button(false)
            .child(
                dialog_body()
                    .child(div().w(px(RARITY_WIDTH)).child(self.rarity.tagged(cx)))
                    .child(self.text.clone()),
            )
            .footer(footer_button(
                "item-text-submit",
                submit,
                self.saving || empty,
                move |_, cx| {
                    let _ = dialog.update(cx, Self::submit);
                },
            ))
            .footer(cancel_button("item-text-cancel", cx))
    }
}
