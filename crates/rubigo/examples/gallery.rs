//! Interactive gallery for the Rubigo theme and controls.

#[path = "gallery/view.rs"]
mod view;

use std::io::{self, Write};

use gpui::{App, AppContext, Bounds, KeyBinding, TaskExt, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use view::{Gallery, NextControl, PreviousControl};

fn main() {
    application().run(|cx: &mut App| {
        if let Err(error) = rubigo::init(cx) {
            let _ = writeln!(io::stderr(), "{error}");
            std::process::exit(1);
        }
        cx.bind_keys([
            KeyBinding::new("tab", NextControl, None),
            KeyBinding::new("shift-tab", PreviousControl, None),
        ]);
        let bounds = Bounds::centered(None, size(px(720.), px(600.)), cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Rubigo Gallery".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Gallery::default()),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
