use std::io;

/// An error of reading the game files.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A read of the pack, a bundle, or a folder failed.
    #[error("{context}: {source}")]
    Io {
        /// The file or record that the read was for.
        context: String,
        /// The read error.
        source: io::Error,
    },
    /// The data does not have the expected layout.
    #[error("{0}")]
    Format(String),
    /// Oodle decompression of a bundle block failed.
    #[error("bundle block decompression failed: {0}")]
    Decompress(String),
    /// The path is not in the pack or in the bundle index.
    #[error("not found: {0}")]
    NotFound(String),
    /// The client allocates a bundle before it downloads it, so the bundle does not have its
    /// `SHA-256` yet, or the bundle, or the end of a block of it, is still zero bytes.
    #[error(
        "{0} is not complete: the game client has not finished its update. Start the game, \
         let the update finish, and try again"
    )]
    UpdateNotFinished(String),
}

impl Error {
    pub(crate) fn io(context: impl Into<String>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }

    pub(crate) fn format(message: impl Into<String>) -> Self {
        Self::Format(message.into())
    }
}
