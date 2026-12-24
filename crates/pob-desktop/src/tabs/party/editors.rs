//! Draft text for the advanced Party boxes.

use std::collections::BTreeMap;

use gpui::{
    App, AppContext, Context, Entity, Focusable, Pixels, SharedString, Subscription, Window, px,
};
use pob_core::build_xml::PartyBox;
use pob_session::edit::party::PartyEdit;
use rubigo::TextArea;

use super::PartyTab;

/// The number of text rows that an editor shows: it grows with its text between these limits.
const ROWS: (usize, usize) = (4, 16);
/// Height of a text row.
const ROW_HEIGHT: f32 = 22.5;
/// Height of the space above and below the text.
const PADDING: f32 = 16.;

#[derive(Default)]
pub(super) struct PartyEditors(BTreeMap<PartyBox, Editor>);

impl PartyEditors {
    pub(super) fn area(&self, name: PartyBox) -> Option<&Entity<TextArea>> {
        self.0.get(&name).map(|editor| &editor.area)
    }

    /// The height that fits the text of an editor.
    pub(super) fn height(area: &Entity<TextArea>, cx: &App) -> Pixels {
        let rows = area.read(cx).text().split('\n').count();
        #[expect(
            clippy::cast_precision_loss,
            reason = "The row count is at most the upper limit."
        )]
        let rows = rows.clamp(ROWS.0, ROWS.1) as f32;
        px(rows * ROW_HEIGHT + PADDING)
    }
}

struct Editor {
    area: Entity<TextArea>,
    saved: SharedString,
    submitted: Option<SharedString>,
    _subscriptions: [Subscription; 3],
}

impl Editor {
    fn new(
        name: PartyBox,
        label: String,
        saved: SharedString,
        window: &mut Window,
        cx: &mut Context<PartyTab>,
    ) -> Self {
        let area = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label(label)
                .mono()
                .like_input()
                .text_size(px(15.))
                .text_content(saved.clone())
        });
        let handle = area.read(cx).focus_handle(cx);
        let subscriptions = [
            // The height of the editor follows its text.
            cx.observe(&area, |_, _, cx| cx.notify()),
            cx.on_focus(&handle, window, move |tab, _, cx| {
                tab.focused = Some(name);
                cx.notify();
            }),
            cx.on_blur(&handle, window, move |tab, _, cx| tab.blur_editor(name, cx)),
        ];
        Self {
            area,
            saved,
            submitted: None,
            _subscriptions: subscriptions,
        }
    }

    fn sync(&mut self, text: SharedString, pending: bool, cx: &mut Context<PartyTab>) {
        if pending && self.submitted.is_some() {
            return;
        }
        let expected = self.submitted.take().unwrap_or_else(|| self.saved.clone());
        if text != expected {
            self.area
                .update(cx, |area, cx| area.set_text(text.clone(), cx));
        }
        self.saved = text;
    }

    fn commit(&mut self, cx: &Context<PartyTab>) -> Option<String> {
        let text = self.area.read(cx).text();
        if text == self.submitted.as_ref().unwrap_or(&self.saved) {
            return None;
        }
        self.submitted = Some(text.clone());
        Some(text.to_string())
    }
}

impl PartyTab {
    pub(crate) fn commit_draft(&mut self, cx: &mut Context<Self>) {
        if let Some(name) = self.focused {
            self.commit_editor(name, cx);
        }
    }

    pub(super) fn sync_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let pending = session.has_pending_edits();
        let Some(build) = session
            .build()
            .filter(|build| build.party.show_advanced_tools)
        else {
            self.focused = None;
            self.editors.0.clear();
            return;
        };
        let boxes = build.party.boxes.clone();
        for view in boxes {
            if let Some(name) = PartyBox::from_xml_name(&view.name) {
                let text = SharedString::from(view.text);
                self.editors
                    .0
                    .entry(name)
                    .and_modify(|editor| editor.sync(text.clone(), pending, cx))
                    .or_insert_with(|| Editor::new(name, view.label, text, window, cx));
            }
        }
    }

    fn blur_editor(&mut self, name: PartyBox, cx: &mut Context<Self>) {
        if self.focused == Some(name) {
            self.focused = None;
        }
        self.commit_editor(name, cx);
        cx.notify();
    }

    fn commit_editor(&mut self, name: PartyBox, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if self.generation == session.build_generation()
            && let Some(text) = self
                .editors
                .0
                .get_mut(&name)
                .and_then(|editor| editor.commit(cx))
        {
            self.edit(
                PartyEdit::Text {
                    name: name.xml_name().to_owned(),
                    text,
                },
                cx,
            );
        }
    }
}
