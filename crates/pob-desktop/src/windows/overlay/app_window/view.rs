//! The view of the window: the shell of the app, and the keys that close it.

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, Focusable, IntoElement, KeyContext, KeyDownEvent,
    ParentElement, Render, Styled, WeakEntity, Window, WindowHandle, div, prelude::*,
};
use pob_build::PreviewStatDelta;
use pob_core::Game;
use pob_session::Sessions;
use pob_session::database::EntryId;
use pob_session::settings::overlay::OverlayAction;
use rubigo::Theme;

use super::bar::AppBar;
use crate::app::DesktopApp;
use crate::rail::Page;
use crate::windows::overlay::documents::ShownDocuments;
use crate::windows::overlay::page::overlay_key;
use crate::windows::overlay::{Overlay, on_system_close};

pub(in crate::windows) struct AppView {
    number: u64,
    sessions: Sessions,
    pub(super) app: Entity<DesktopApp>,
    overlay: WeakEntity<Overlay>,
}

impl AppView {
    /// Shows `shown` on `page`.
    pub(super) fn new(
        number: u64,
        shown: ShownDocuments,
        page: Page,
        sessions: Sessions,
        overlay: WeakEntity<Overlay>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let bar = cx.new(|_| AppBar::new(sessions.clone(), overlay.clone()));
        let app = cx.new(|cx| {
            let mut app = DesktopApp::over_game(shown.documents, bar.into(), window, cx);
            app.open_page(page, window, cx);
            app
        });
        cx.observe_window_activation(window, |view, window, cx| {
            let active = window.is_window_active();
            let number = view.number;
            let overlay = view.overlay.clone();
            cx.defer(move |cx| {
                let _ = overlay.update(cx, |overlay, cx| {
                    overlay.app_activated(number, active, cx);
                });
            });
        })
        .detach();
        on_system_close(window, |view, cx| view.close(cx), cx);
        Self {
            number,
            sessions,
            app,
            overlay,
        }
    }

    /// Shows the documents of `game`, which the user plays, and `entry` of its Database.
    pub(super) fn enter(
        &self,
        game: Game,
        entry: Option<EntryId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.app
            .update(cx, |app, cx| app.enter(game, entry, window, cx));
    }

    /// Shows a change that an agent made to the build.
    pub(in crate::windows) fn show_agent_change(
        &self,
        label: String,
        changes: Vec<PreviewStatDelta>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.app.update(cx, |app, cx| {
            app.on_agent_change(label, changes, window, cx);
        });
    }

    /// Closes the window after the current event, which the window still handles.
    fn close(&self, cx: &mut Context<Self>) {
        let overlay = self.overlay.clone();
        cx.defer(move |cx| {
            let _ = overlay.update(cx, Overlay::close_app);
        });
    }

    /// Closes the window for the key that opened it, and for an `Esc` that the app does not use.
    /// The user can still hold that key when the window opens. In a text field, `Esc` only leaves
    /// the field, because it can also empty the field or restore its value.
    fn press(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.sessions.overlay().key(OverlayAction::OpenApp);
        let is_escape = event.keystroke.key == "escape" && !event.keystroke.modifiers.modified();
        if !is_escape && overlay_key(&event.keystroke) != Ok(key) {
            return;
        }
        cx.stop_propagation();
        if event.is_held {
            return;
        }
        let in_field = |context: &KeyContext| context.contains("TextControl");
        if is_escape && window.context_stack().iter().any(in_field) {
            self.app.read(cx).focus_handle(cx).focus(window, cx);
            return;
        }
        let overlay = self.overlay.clone();
        cx.defer(move |cx| {
            let _ = overlay.update(cx, |overlay, cx| {
                if !is_escape {
                    if overlay.is_held(key, cx) {
                        return;
                    }
                    // The game gets the keyboard while the user still has the key down.
                    overlay.input.release(key);
                }
                overlay.close_app(cx);
            });
        });
    }
}

/// Makes the field that has the focus keep what the user typed, before the window hides. A field
/// does this when it loses the focus, and it gets that event only when the window draws.
pub(super) fn leave(window: WindowHandle<AppView>, cx: &mut impl AppContext) {
    let _ = AnyWindowHandle::from(window).update(cx, |view, window, cx| {
        let Ok(view) = view.downcast::<AppView>() else {
            return;
        };
        let focused = window.focused(cx);
        let root = view.read(cx).app.read(cx).focus_handle(cx);
        root.focus(window, cx);
        window.draw(cx).clear(cx);
        if let Some(focused) = focused {
            focused.focus(window, cx);
        }
    });
}

impl Render for AppView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let root = div()
            .id("overlay-app")
            .debug_selector(|| "overlay-app".to_owned())
            .relative()
            .size_full()
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                view.press(event, window, cx);
            }));
        #[cfg(target_os = "macos")]
        let root = root
            .on_action(cx.listener(|view, _: &crate::actions::CloseWindow, _, cx| view.close(cx)))
            .on_action(cx.listener(|view, _: &crate::actions::Hide, _, cx| view.close(cx)));
        root.child(self.app.clone()).child(
            // The edge is over the app, so that the app starts at the corner of the window.
            div()
                .absolute()
                .inset_0()
                .border(theme.border.width)
                .border_color(theme.colors.border_strong),
        )
    }
}
