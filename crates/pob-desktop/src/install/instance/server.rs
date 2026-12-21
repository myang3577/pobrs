//! The listener of the first process. Each connection has its own short-lived thread, so a peer
//! that does not finish its request never blocks the next launch.

use std::io::{self, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::handoff::{HandoffError, accepted_line, read_request};

/// The most connections that the first process reads at the same time.
const MAX_READERS: usize = 4;

/// How long the first process waits for the complete request and the answer of one connection.
const REQUEST_DEADLINE: Duration = Duration::from_secs(2);

/// Accepts connections on `listener` for the life of the process. `on_launch` gets the links of
/// each request whose token matches and returns whether the app took them.
pub(super) fn accept(
    listener: &TcpListener,
    token: &Arc<str>,
    on_launch: &Arc<dyn Fn(Vec<String>) -> bool + Send + Sync>,
) {
    let readers = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        // A failed connection affects only the launch that made it.
        let Ok(stream) = stream else {
            continue;
        };
        let Some(reader) = ReaderSlot::take(&readers) else {
            refuse(&stream, &HandoffError::Busy);
            continue;
        };
        let token = Arc::clone(token);
        let on_launch = Arc::clone(on_launch);
        thread::spawn(move || {
            let _reader = reader;
            let _ = answer(&stream, &token, on_launch.as_ref());
        });
    }
}

/// One of the [`MAX_READERS`] connections that the first process reads. Dropping it frees the
/// slot.
struct ReaderSlot(Arc<AtomicUsize>);

impl ReaderSlot {
    fn take(readers: &Arc<AtomicUsize>) -> Option<Self> {
        readers
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |count| {
                (count < MAX_READERS).then_some(count + 1)
            })
            .ok()
            .map(|_| Self(Arc::clone(readers)))
    }
}

impl Drop for ReaderSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Reads the request of one launch, gives its links to `on_launch`, and answers it.
fn answer(
    stream: &TcpStream,
    token: &str,
    on_launch: &(dyn Fn(Vec<String>) -> bool + Send + Sync),
) -> io::Result<()> {
    let deadline = Instant::now() + REQUEST_DEADLINE;
    stream.set_write_timeout(Some(REQUEST_DEADLINE))?;
    let result = read_request(BufReader::new(DeadlineReader { stream, deadline }), token).and_then(
        |links| {
            if on_launch(links) {
                Ok(())
            } else {
                Err(HandoffError::Quitting)
            }
        },
    );
    let mut writer = stream;
    match result {
        Ok(()) => writer.write_all(accepted_line().as_bytes()),
        Err(error) => writeln!(writer, "{error}"),
    }
}

/// Answers `error` without reading the request.
fn refuse(stream: &TcpStream, error: &HandoffError) {
    let _ = stream.set_write_timeout(Some(REQUEST_DEADLINE));
    let mut writer = stream;
    let _ = writeln!(writer, "{error}");
}

/// Reads `stream` until `deadline`, which bounds the time of the whole request and not only of
/// one read.
struct DeadlineReader<'a> {
    stream: &'a TcpStream,
    deadline: Instant,
}

impl Read for DeadlineReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        let mut stream = self.stream;
        stream.read(buf)
    }
}
