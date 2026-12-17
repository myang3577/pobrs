//! Interactive gallery for the Rubigo theme and controls.

#[path = "gallery/inputs.rs"]
mod inputs;
#[path = "gallery/overlays.rs"]
mod overlays;
#[path = "gallery/text_areas.rs"]
mod text_areas;
#[path = "gallery/view.rs"]
mod view;

use std::io::{self, Write};

use gpui::{App, AppContext, Bounds, TaskExt, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use view::Gallery;

fn main() {
    application().run(|cx: &mut App| {
        if let Err(error) = rubigo::init(cx) {
            let _ = writeln!(io::stderr(), "{error}");
            std::process::exit(1);
        }
        let bounds = Bounds::centered(None, size(px(720.), px(840.)), cx);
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
            |window, cx| cx.new(|cx| Gallery::new(window, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
