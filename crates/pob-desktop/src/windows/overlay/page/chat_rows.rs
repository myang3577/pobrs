//! The rows of the chat keys. A row can show a change that the overlay does not accept yet, such as
//! an empty text. The settings then keep the last good chat key of the row.

use gpui::{AppContext, Context, Entity, FocusHandle, Subscription, Window};
use pob_session::settings::overlay::{
    ChatGames, ChatKey, ChatText, ChatTextError, OverlayKey, OverlaySettings,
};
use rubigo::{TextInput, TextInputEvent};

use super::OverlayPage;
use super::record::KeyTarget;

/// A row of the chat keys.
pub(super) struct ChatRow {
    /// The number of the row on this page.
    pub(super) id: usize,
    /// The chat key of the settings that the row changes. A row that the user added has none until
    /// it has a key and a text.
    saved: Option<ChatKey>,
    pub(super) key: Option<OverlayKey>,
    pub(super) games: ChatGames,
    pub(super) text: Entity<TextInput>,
    /// Why the overlay does not accept what the row shows.
    pub(super) error: Option<String>,
    /// The focus of the key button.
    pub(super) focus: FocusHandle,
    _text_changes: Subscription,
}

impl ChatRow {
    /// The chat key that the row shows. `None` while a row that the user added is not complete.
    fn chat_key(&self, cx: &gpui::App) -> Option<Result<ChatKey, ChatTextError>> {
        let key = self.key?;
        let text = ChatText::new(self.text.read(cx).text());
        if self.saved.is_none() && text == Err(ChatTextError::Empty) {
            return None;
        }
        Some(text.map(|text| ChatKey {
            key,
            text,
            games: self.games,
        }))
    }

    /// Shows `chat`, which is in the settings.
    fn show(&mut self, chat: ChatKey, cx: &mut Context<OverlayPage>) {
        self.key = Some(chat.key);
        self.games = chat.games;
        self.error = None;
        if self.text.read(cx).text() != chat.text.as_str() {
            let text = chat.text.as_str().to_owned();
            self.text.update(cx, |input, cx| input.set_text(text, cx));
        }
        self.saved = Some(chat);
    }

    /// Names the text field after the key.
    pub(super) fn name_text(&self, cx: &mut Context<OverlayPage>) {
        let label = self.key.map_or_else(
            || "Command for the unset key".to_owned(),
            |key| format!("Command for {key}"),
        );
        self.text
            .update(cx, |input, cx| input.set_aria_label(label, cx));
    }
}

impl OverlayPage {
    fn new_row(&mut self, window: &mut Window, cx: &mut Context<Self>) -> ChatRow {
        let id = self.rows_made;
        self.rows_made += 1;
        let text = cx.new(|cx| TextInput::new(window, cx).placeholder("/command or message"));
        let changes = cx.subscribe_in(&text, window, move |page, _, event, window, cx| {
            if *event == TextInputEvent::Change {
                page.change_row(id, |_| {}, window, cx);
            }
        });
        ChatRow {
            id,
            saved: None,
            key: None,
            games: ChatGames::Both,
            text,
            error: None,
            focus: cx.focus_handle(),
            _text_changes: changes,
        }
    }

    pub(super) fn row(&self, id: usize) -> Option<&ChatRow> {
        self.rows.iter().find(|row| row.id == id)
    }

    /// Shows the chat keys of the settings. A row keeps its place in the page, and what the user
    /// types in it, as long as its chat key stays the same. The rows that are not complete are not
    /// in the settings, and they stay at the end.
    pub(super) fn show_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut old = std::mem::take(&mut self.rows);
        for chat in self.settings.chat_keys() {
            let shown = old.iter().position(|row| {
                let saved = row.saved.as_ref();
                saved.is_some_and(|saved| saved.key == chat.key && saved.games == chat.games)
            });
            let mut row = match shown {
                Some(index) => old.remove(index),
                None => self.new_row(window, cx),
            };
            if row.saved.as_ref() != Some(&chat) {
                row.show(chat, cx);
                row.name_text(cx);
            }
            self.rows.push(row);
        }
        self.rows
            .extend(old.into_iter().filter(|row| row.saved.is_none()));
        if let Some(KeyTarget::Chat(id)) = self.recording_target()
            && self.row(id).is_none()
        {
            self.recording = None;
        }
        cx.notify();
    }

    /// Adds a row, which starts with its key.
    pub(super) fn add_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.new_row(window, cx);
        row.name_text(cx);
        let id = row.id;
        self.rows.push(row);
        self.start_recording(KeyTarget::Chat(id), window, cx);
    }

    pub(super) fn remove_row(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.follow(window, cx);
        let Some(index) = self.rows.iter().position(|row| row.id == id) else {
            return;
        };
        let row = self.rows.remove(index);
        if self.recording_target() == Some(KeyTarget::Chat(id)) {
            self.recording = None;
        }
        if row.saved.is_some() {
            let mut settings = self.settings.clone();
            let kept = self.rows.iter().filter_map(|row| row.saved.clone());
            // A part of the keys has no conflict that all of them do not have.
            if settings.set_chat_keys(kept.collect()).is_err() || !self.save(settings, cx) {
                self.rows.insert(index, row);
                return;
            }
        }
        // Another row can now have the key.
        self.save_rows(cx);
    }

    /// Changes the row `id`, and saves it when the overlay accepts what it shows.
    pub(super) fn change_row(
        &mut self,
        id: usize,
        change: impl FnOnce(&mut ChatRow),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.follow(window, cx);
        if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
            change(row);
            row.error = None;
            row.name_text(cx);
            self.save_rows(cx);
        }
    }

    /// The position in the settings of the chat key that the row `id` changes.
    pub(super) fn saved_position(&self, id: usize) -> Option<usize> {
        let mut saved = self.rows.iter().filter(|row| row.saved.is_some());
        saved.position(|row| row.id == id)
    }

    /// Saves the rows that show a change which the overlay accepts, and tells in the others why it
    /// does not.
    pub(super) fn save_rows(&mut self, cx: &mut Context<Self>) {
        let mut settings = self.settings.clone();
        let mut saved: Vec<_> = self.rows.iter().map(|row| row.saved.clone()).collect();
        // A saved row can free a key for a row before it.
        while self.accept_rows(&mut settings, &mut saved, cx) {}
        if settings != self.settings && self.save(settings, cx) {
            for (row, saved) in self.rows.iter_mut().zip(saved) {
                row.saved = saved;
            }
        }
        cx.notify();
    }

    /// Puts the rows with a change that the overlay accepts in `settings` and in `saved`, which has
    /// the chat key of each row. Returns whether there was one.
    fn accept_rows(
        &mut self,
        settings: &mut OverlaySettings,
        saved: &mut [Option<ChatKey>],
        cx: &gpui::App,
    ) -> bool {
        let mut accepted = false;
        for (index, row) in self.rows.iter_mut().enumerate() {
            let shown = match row.chat_key(cx) {
                Some(Ok(chat)) => chat,
                Some(Err(error)) => {
                    row.error = Some(error.to_string());
                    continue;
                }
                None => continue,
            };
            if saved[index].as_ref() == Some(&shown) {
                continue;
            }
            let position = saved[..index].iter().flatten().count();
            let except = saved[index].is_some().then_some(position);
            let is_free = settings.check_chat_key(shown.key, shown.games, except);
            let before = saved[index].replace(shown);
            let result = is_free
                .and_then(|()| settings.set_chat_keys(saved.iter().flatten().cloned().collect()));
            if let Err(error) = result {
                row.error = Some(error.to_string());
                saved[index] = before;
            } else {
                row.error = None;
                accepted = true;
            }
        }
        accepted
    }

    /// Removes the errors of keys that the user tried before, and shows the errors that remain.
    pub(super) fn refresh_errors(&mut self, cx: &mut Context<Self>) {
        self.key_errors.clear();
        for row in &mut self.rows {
            row.error = None;
        }
        self.save_rows(cx);
    }

    pub(super) fn set_row_error(&mut self, id: usize, error: String) {
        if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
            row.error = Some(error);
        }
    }
}
