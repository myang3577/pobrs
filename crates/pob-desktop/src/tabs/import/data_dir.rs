//! The game data part of the Import/Export tab: a directory field, Browse, and Load for each game.

use gpui::{
    AppContext, Context, Entity, IntoElement, PathPromptOptions, SharedString, Window, div,
    prelude::*, px,
};
use pob_core::Game;
use pob_workbench::settings::DesktopStatus;
use rubigo::{Button, TextInput, TextInputEvent};

use super::ImportTab;
use crate::header::game_metadata::game_label;
use crate::widgets::colors;
use crate::widgets::form::{error_banner, labeled};

/// The directory field of one game.
pub(super) struct DataDirForm {
    pub(super) game: Game,
    pub(super) input: Entity<TextInput>,
    /// Whether the user typed or picked a directory. Until then the field shows the remembered one.
    typed: bool,
}

impl DataDirForm {
    pub(super) fn new(game: Game, window: &mut Window, cx: &mut Context<ImportTab>) -> Self {
        let input = cx.new(|cx| TextInput::new(window, cx).placeholder("/path/to/exported/data"));
        Self {
            game,
            input,
            typed: false,
        }
    }

    /// Shows the remembered directory until the user types.
    pub(super) fn sync(&self, status: Option<&DesktopStatus>, cx: &mut Context<ImportTab>) {
        if self.typed {
            return;
        }
        let remembered = status
            .and_then(|status| match self.game {
                Game::Poe1 => status.poe1_data_dir.clone(),
                Game::Poe2 => status.poe2_data_dir.clone(),
            })
            .unwrap_or_default();
        if self.input.read(cx).text().as_ref() != remembered {
            self.input
                .update(cx, |input, cx| input.set_text(remembered, cx));
        }
    }
}

impl ImportTab {
    pub(super) fn on_data_dir_input(
        &mut self,
        input: &Entity<TextInput>,
        event: TextInputEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = self.data_dirs.iter_mut().find(|f| f.input == *input) else {
            return;
        };
        match event {
            TextInputEvent::Change => form.typed = true,
            TextInputEvent::Submit => {
                let game = form.game;
                self.load_data(game, cx);
            }
            TextInputEvent::Cancel => {}
        }
    }

    /// Loads the game data of `game` from its directory field.
    pub fn load_data(&mut self, game: Game, cx: &mut Context<Self>) {
        let Some(form) = self.data_dirs.iter().find(|f| f.game == game) else {
            return;
        };
        let dir = form.input.read(cx).text().trim().to_owned();
        self.pick_error = None;
        self.store
            .update(cx, |store, cx| store.load_game_data(game, dir, cx));
    }

    /// Opens the native directory dialog. The picked directory fills the field without a load.
    pub fn browse_data_dir(&mut self, game: Game, cx: &mut Context<Self>) {
        self.pick_error = None;
        let prompt: SharedString = format!("Select {} data directory", game_label(game)).into();
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(prompt),
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = picked.await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            this.fill_data_dir(game, &path.to_string_lossy(), cx);
                        }
                    }
                    Ok(Ok(None)) | Err(_) => {}
                    Ok(Err(err)) => {
                        this.pick_error = Some(format!("The file dialog failed: {err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn fill_data_dir(&mut self, game: Game, dir: &str, cx: &mut Context<Self>) {
        if let Some(form) = self.data_dirs.iter_mut().find(|f| f.game == game) {
            form.typed = true;
            form.input
                .update(cx, |input, cx| input.set_text(dir.to_owned(), cx));
        }
    }

    pub(super) fn render_data_dirs(&self, cx: &Context<Self>) -> impl IntoElement {
        let status = self.store.read(cx).status();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(self.data_dirs.iter().map(|form| {
                let game = form.game;
                let label = game_label(game);
                let loaded = status.is_some_and(|s| s.status.loaded_games.contains(&game));
                let restore_error = status
                    .and_then(|s| s.restore_errors.iter().find(|e| e.game == game))
                    .filter(|_| !loaded)
                    .map(|e| format!("The {label} game data did not load: {}", e.message));
                let (badge, badge_color) = if loaded {
                    ("Loaded", colors::ok())
                } else {
                    ("Not Loaded", colors::warn())
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(12.))
                            .child(
                                labeled(format!("{label} data directory"), form.input.clone(), cx)
                                    .flex_1(),
                            )
                            .child(
                                Button::new(("browse-data", game as usize), "Browse…").on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.browse_data_dir(game, cx);
                                    }),
                                ),
                            )
                            .child(
                                Button::new(
                                    ("load-data", game as usize),
                                    format!("Load {label} data"),
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.load_data(game, cx);
                                    },
                                )),
                            )
                            .child(
                                div()
                                    .px(px(9.6))
                                    .py(px(2.4))
                                    .border_1()
                                    .border_color(badge_color)
                                    .text_color(badge_color)
                                    .text_size(px(11.9))
                                    .child(badge),
                            ),
                    )
                    .when_some(restore_error, |el, message| el.child(error_banner(message)))
            }))
    }
}
