use std::{borrow::Cow, error::Error, fmt};

use gpui::App;

use super::Theme;

/// Failure to register the bundled Geist fonts.
#[derive(Debug)]
pub struct FontRegistrationError(Box<dyn Error + Send + Sync>);

impl fmt::Display for FontRegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "could not register the Geist fonts: {}", self.0)
    }
}

impl Error for FontRegistrationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.0.as_ref())
    }
}

/// Geist Semi Bold, for text that an app draws itself, such as into an image.
pub const GEIST_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Geist-SemiBold.ttf");

/// Register the bundled fonts, install the default theme and the toasts, and bind the keys of the
/// controls.
/// Call once before opening a window.
///
/// # Errors
///
/// Returns an error if GPUI cannot register the fonts.
pub fn init(cx: &mut App) -> Result<(), FontRegistrationError> {
    let fonts: [&[u8]; 5] = [
        include_bytes!("../../assets/fonts/Geist-Regular.ttf"),
        include_bytes!("../../assets/fonts/Geist-Medium.ttf"),
        GEIST_SEMIBOLD,
        include_bytes!("../../assets/fonts/GeistMono-Regular.ttf"),
        include_bytes!("../../assets/fonts/GeistMono-Medium.ttf"),
    ];
    cx.text_system()
        .add_fonts(fonts.into_iter().map(Cow::Borrowed).collect())
        .map_err(|error| FontRegistrationError(error.into_boxed_dyn_error()))?;
    cx.set_global(Theme::hairline());
    cx.set_global(crate::Toasts::default());
    cx.on_window_closed(|cx, window| crate::Toasts::remove_window(window, cx))
        .detach();
    crate::controls::bind_keys(cx);
    Ok(())
}
