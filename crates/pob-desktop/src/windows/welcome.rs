//! The welcome window of the first launch. pobrs has no default user folder: the user picks the
//! folder for all user data, can import the builds of upstream Path of Building into it, and then
//! starts the app.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, FontWeight, IntoElement, ParentElement, Render,
    Styled, Task, TitlebarOptions, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use pob_session::assets::AssetStore;
use pob_session::settings::{LocationFile, UserFolder};
use pob_session::{SessionError, Sessions};
use rubigo::{Button, Theme};

use crate::actions::Quit;
use crate::widgets::colors;
use crate::windows::prompts::{prompt_for_folder, upstream_sources};

const WINDOW_WIDTH: f32 = 720.0;
const WINDOW_HEIGHT: f32 = 520.0;

/// Starts the app with the sessions of the picked user folder.
pub type StartApp = Box<dyn FnOnce(Sessions, &mut App)>;

/// A message of the welcome window.
struct Message {
    is_error: bool,
    text: String,
}

/// The welcome window.
pub struct Welcome {
    location: LocationFile,
    assets: AssetStore,
    start: Option<StartApp>,
    started: Rc<Cell<bool>>,
    /// The picked user folder and its sessions.
    picked: Option<(UserFolder, Sessions)>,
    message: Option<Message>,
    busy: bool,
    focus: FocusHandle,
    task: Option<Task<()>>,
}

/// Opens the welcome window. `problem` tells why the user folder of the last launch cannot be
/// used. Start writes the picked folder to `location` and calls `start`. Closing the window
/// before Start quits the app.
pub fn open(
    problem: Option<SessionError>,
    location: LocationFile,
    assets: AssetStore,
    start: StartApp,
    cx: &mut App,
) {
    let started = Rc::new(Cell::new(false));
    let closed_started = Rc::clone(&started);
    let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Welcome to pobrs".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let opening = cx.open_window(options, move |window, cx| {
        let welcome_window = window.window_handle().window_id();
        cx.on_window_closed(move |cx, closed| {
            if closed == welcome_window && !closed_started.get() {
                cx.quit();
            }
        })
        .detach();
        cx.new(|cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Welcome {
                location,
                assets,
                start: Some(start),
                started,
                picked: None,
                message: problem.map(|problem| Message {
                    is_error: true,
                    text: format!(
                        "{problem}. Please select this folder again or choose a different one."
                    ),
                }),
                busy: false,
                focus,
                task: None,
            }
        })
    });
    opening.detach();
}

impl Welcome {
    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let prompt = prompt_for_folder("Choose a folder for your builds and settings", cx);
        let assets = self.assets.clone();
        self.busy = true;
        self.task = Some(cx.spawn(async move |this, cx| {
            let picked = match prompt.await {
                Ok(Some(dir)) => Some(UserFolder::open(&dir).map_err(|err| err.to_string())),
                Ok(None) => None,
                Err(message) => Some(Err(format!("Couldn't open the folder picker: {message}"))),
            };
            let _ = this.update(cx, |welcome, cx| {
                welcome.busy = false;
                match picked {
                    Some(Ok(folder)) => {
                        let sessions = Sessions::new(folder.root(), assets);
                        welcome.picked = Some((folder, sessions));
                        welcome.message = None;
                    }
                    Some(Err(text)) => {
                        welcome.message = Some(Message {
                            is_error: true,
                            text,
                        });
                    }
                    None => {}
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn import_upstream(&mut self, cx: &mut Context<Self>) {
        let Some((_, sessions)) = &self.picked else {
            return;
        };
        let library = sessions.library().clone();
        let sources = upstream_sources(cx);
        self.busy = true;
        self.task = Some(cx.spawn(async move |this, cx| {
            let message = match sources.await {
                Ok(Some(sources)) => {
                    let report = cx
                        .background_executor()
                        .spawn(async move { library.import_upstream(&sources) })
                        .await;
                    Some(Message {
                        is_error: !report.errors.is_empty(),
                        text: report.summary(),
                    })
                }
                Ok(None) => None,
                Err(message) => Some(Message {
                    is_error: true,
                    text: format!("Couldn't open the folder picker: {message}"),
                }),
            };
            let _ = this.update(cx, |welcome, cx| {
                welcome.busy = false;
                if message.is_some() {
                    welcome.message = message;
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Records the picked folder, closes the welcome window, and starts the app.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((folder, sessions)) = &self.picked else {
            return;
        };
        if let Err(err) = self.location.write(folder) {
            self.message = Some(Message {
                is_error: true,
                text: err.to_string(),
            });
            cx.notify();
            return;
        }
        let Some(start) = self.start.take() else {
            return;
        };
        let sessions = sessions.clone();
        self.started.set(true);
        window.remove_window();
        cx.defer(move |cx| start(sessions, cx));
    }
}

fn paragraph(text: &'static str, cx: &App) -> impl IntoElement {
    div()
        .text_color(Theme::get(cx).colors.text_muted)
        .child(text)
}

impl Render for Welcome {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let picked = self.picked.is_some();
        let folder_text = self.picked.as_ref().map_or_else(
            || "No folder selected".to_owned(),
            |(folder, _)| folder.root().display().to_string(),
        );
        let message = self.message.as_ref().map(|message| {
            let color = if message.is_error {
                colors::danger()
            } else {
                colors::ok()
            };
            div()
                .px(px(10.))
                .py(px(6.))
                .border_1()
                .border_color(color)
                .text_color(color)
                .child(message.text.clone())
        });
        div()
            .id("welcome")
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .size_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(24.))
            .bg(theme.colors.background)
            .font_family(theme.text.family.clone())
            .font_features(theme.text.features.clone())
            .text_size(theme.text.size)
            .text_color(theme.colors.text)
            .child(
                div()
                    .text_size(px(21.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Welcome to pobrs"),
            )
            .child(paragraph(
                "Choose where to store your builds, shared items, and settings. If you pick an \
                 existing pobrs folder, your saved builds will stay intact.",
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(folder_text))
                    .child(
                        Button::new("welcome-choose-folder", "Choose folder\u{2026}")
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx))),
                    ),
            )
            .child(paragraph(
                "Already use Path of Building? Copy your builds and shared items over. The \
                 originals won't be changed.",
                cx,
            ))
            .child(
                div().child(
                    Button::new(
                        "welcome-import-upstream",
                        "Copy from Path of Building\u{2026}",
                    )
                    .disabled(self.busy || !picked)
                    .on_click(cx.listener(|this, _, _, cx| this.import_upstream(cx))),
                ),
            )
            .children(message)
            .child(div().flex_1())
            .child(
                div().flex().justify_end().child(
                    Button::new("welcome-start", "Start")
                        .disabled(self.busy || !picked)
                        .on_click(cx.listener(|this, _, window, cx| this.start(window, cx))),
                ),
            )
    }
}
