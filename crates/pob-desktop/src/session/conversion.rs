//! Build opens that ask to convert a build for another game version first, as upstream
//! `buildMode:OpenConversionPopup` does.

use gpui::{App, Context};
use pob_build::{BuildError, OldVersion};
use pob_session::{BuildSession, SessionError};

use super::{ActionOutcome, SessionController};

/// What `on_done` of an open gets when the user does not convert the build.
pub(crate) const NOT_CONVERTED: &str =
    "Couldn't open the build because it targets another game version and wasn't converted.";

type Answer = Box<dyn FnOnce(bool, &mut SessionController, &mut Context<SessionController>)>;

/// An open of a build for another game version that waits for the user to convert it.
pub(crate) struct ConversionPrompt {
    /// Display name of the tree version that the convert button names, such as `3.30`.
    convert_to: String,
    answer: Answer,
}

/// The first try of an open.
enum Opened<T> {
    Done(T),
    /// The build is for another game version. The value is the tree version to convert to.
    Ask(String),
}

impl SessionController {
    /// The tree version that the open conversion prompt names, while it waits for the user.
    #[must_use]
    pub fn conversion_prompt(&self) -> Option<&str> {
        self.conversion
            .as_ref()
            .map(|prompt| prompt.convert_to.as_str())
    }

    /// Answers the conversion prompt: `convert` opens the build converted to the live game
    /// version; otherwise the build does not open and the active build stays.
    pub fn answer_conversion(&mut self, convert: bool, cx: &mut Context<Self>) {
        if let Some(prompt) = self.conversion.take() {
            (prompt.answer)(convert, self, cx);
            cx.notify();
        }
    }

    /// Queues the open `open` like [`Self::run_serialized`]. A build for another game version
    /// shows the conversion prompt first. Its Convert opens the build converted, and its Cancel
    /// gives `on_done` [`NOT_CONVERTED`].
    pub(super) fn run_open<T: Send + 'static>(
        &mut self,
        error_banner: bool,
        open: impl Fn(&BuildSession, OldVersion) -> Result<(T, ActionOutcome), SessionError>
        + Send
        + Sync
        + 'static,
        on_done: impl FnOnce(Result<T, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let open = std::sync::Arc::new(open);
        let first = std::sync::Arc::clone(&open);
        let controller = cx.entity().downgrade();
        self.run_serialized(
            error_banner,
            None,
            move |session| match first(session, OldVersion::Ask) {
                Ok((value, outcome)) => Ok((Opened::Done(value), Some(outcome))),
                Err(SessionError::Build(BuildError::OldGameVersion { convert_to })) => {
                    Ok((Opened::Ask(convert_to), None))
                }
                Err(err) => Err(err),
            },
            move |result, cx| match result {
                Ok(Opened::Done(value)) => on_done(Ok(value), cx),
                Err(message) => on_done(Err(message), cx),
                Ok(Opened::Ask(convert_to)) => {
                    let answer: Answer = Box::new(move |convert, this, cx| {
                        if convert {
                            this.run_serialized(
                                error_banner,
                                None,
                                move |session| {
                                    let (value, outcome) = open(session, OldVersion::Convert)?;
                                    Ok((value, Some(outcome)))
                                },
                                on_done,
                                cx,
                            );
                        } else {
                            cx.defer(move |cx| on_done(Err(NOT_CONVERTED.to_owned()), cx));
                        }
                    });
                    let _ = controller.update(cx, |this, cx| {
                        // A newer open replaces a prompt that still waits, as a cancel.
                        this.answer_conversion(false, cx);
                        this.conversion = Some(ConversionPrompt { convert_to, answer });
                        cx.notify();
                    });
                }
            },
            cx,
        );
    }
}
