//! The messages of a handoff: the address file, the request line of a later launch, and the
//! answer line of the first process.

use std::fmt;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The longest request line that the first process reads. Links are short.
const MAX_REQUEST_BYTES: u64 = 64 * 1024;

/// The answer to an accepted request.
const ACCEPTED: &str = "ok";

/// The contents of the address file of the first process.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct InstanceAddress {
    pub(super) port: u16,
    pub(super) token: String,
}

/// The request line of a later launch.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct HandoffRequest {
    pub(super) token: String,
    pub(super) links: Vec<String>,
}

/// Why a later launch could not hand off to the running process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandoffError {
    /// The address file is missing or invalid.
    Address {
        /// The address file.
        path: PathBuf,
        /// Why it could not be read.
        message: String,
    },
    /// No process answered at the port of the address file, which is stale.
    Unreachable {
        /// The port of the address file.
        port: u16,
        /// Why the connection failed.
        message: String,
    },
    /// The request is not valid.
    InvalidRequest(String),
    /// The token of the request does not match.
    WrongToken,
    /// The running process reads as many requests as it can at the same time.
    Busy,
    /// The running process started to quit, so it opens no window.
    Quitting,
    /// The running process refused the request with this answer.
    Refused(String),
}

impl fmt::Display for HandoffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address { path, message } => write!(
                f,
                "pobrs is already running, but its address file {} couldn't be read: {message}",
                path.display()
            ),
            Self::Unreachable { port, message } => write!(
                f,
                "pobrs is already running, but didn't respond on port {port}: {message}"
            ),
            Self::InvalidRequest(message) => write!(f, "invalid request: {message}"),
            Self::WrongToken => f.write_str("wrong token"),
            Self::Busy => f.write_str("pobrs is busy handling other launch requests"),
            Self::Quitting => f.write_str("pobrs is currently quitting"),
            Self::Refused(answer) => {
                write!(
                    f,
                    "the running pobrs instance rejected the request: {answer}"
                )
            }
        }
    }
}

impl std::error::Error for HandoffError {}

/// Writes `request` as one JSON line.
pub(super) fn write_request(mut writer: impl Write, request: &HandoffRequest) -> io::Result<()> {
    let mut line = serde_json::to_vec(request)?;
    line.push(b'\n');
    writer.write_all(&line)?;
    writer.flush()
}

/// Reads one request line and checks its token against `token`. Returns its links.
pub(super) fn read_request(reader: impl BufRead, token: &str) -> Result<Vec<String>, HandoffError> {
    let mut line = String::new();
    reader
        .take(MAX_REQUEST_BYTES)
        .read_line(&mut line)
        .map_err(|error| HandoffError::InvalidRequest(error.to_string()))?;
    let request: HandoffRequest = serde_json::from_str(&line)
        .map_err(|error| HandoffError::InvalidRequest(error.to_string()))?;
    if request.token != token {
        return Err(HandoffError::WrongToken);
    }
    Ok(request.links)
}

/// Reads the answer line of the first process.
pub(super) fn read_answer(mut reader: impl BufRead) -> Result<(), HandoffError> {
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .map_err(|error| HandoffError::Refused(error.to_string()))?;
    match line.trim_end() {
        ACCEPTED => Ok(()),
        answer => Err(HandoffError::Refused(answer.to_owned())),
    }
}

/// The answer line to an accepted request.
pub(super) fn accepted_line() -> String {
    format!("{ACCEPTED}\n")
}
