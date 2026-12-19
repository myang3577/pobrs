//! Single instance: one pobrs process runs for each app data directory. A later launch hands its
//! protocol links to that process and exits. The running process opens a new window for a launch
//! without links.
//!
//! The first process holds an exclusive lock on `instance.lock` and listens on a loopback port. It
//! writes the port and a random token to `instance.json`. A later launch sends the token and its
//! links as one JSON line, and the first process answers `ok` when the token matches and the app
//! took the links.

mod handoff;
mod server;
#[cfg(test)]
mod tests;

use std::collections::hash_map::RandomState;
use std::fs::{self, File, TryLockError};
use std::hash::BuildHasher;
use std::io::{self, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

pub use handoff::HandoffError;
use handoff::{HandoffRequest, InstanceAddress, read_answer, write_request};

const LOCK_FILE: &str = "instance.lock";
const ADDRESS_FILE: &str = "instance.json";

/// How long a later launch waits for the first process to connect and answer.
const HANDOFF_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a later launch waits for a first process that starts and has not yet written its
/// address file or does not yet listen.
const STARTUP_WAIT: Duration = Duration::from_secs(2);

/// How often a later launch tries again while it waits for the first process to start.
const STARTUP_RETRY: Duration = Duration::from_millis(100);

/// The result of [`claim`].
#[derive(Debug)]
pub enum Claim {
    /// This process is the first. It serves later launches while the [`Instance`] lives.
    First(Instance),
    /// Another process holds the lock, so this launch must hand off to it.
    Running,
}

/// The lock and the listener of the first process.
#[derive(Debug)]
pub struct Instance {
    lock: File,
    listener: TcpListener,
    token: Arc<str>,
}

/// Takes the instance lock in `dir`. When this process is the first, it listens for later
/// launches and writes the address file.
///
/// # Errors
///
/// Returns an error if the directory, the lock, the listener, or the address file fails.
pub fn claim(dir: &Path) -> io::Result<Claim> {
    fs::create_dir_all(dir)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK_FILE))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(Claim::Running),
        Err(TryLockError::Error(error)) => return Err(error),
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let token = random_token();
    let address = InstanceAddress {
        port: listener.local_addr()?.port(),
        token: token.clone(),
    };
    write_address(dir, &address)?;
    Ok(Claim::First(Instance {
        lock,
        listener,
        token: token.into(),
    }))
}

impl Instance {
    /// Serves later launches on a thread for the life of the process. `on_launch` gets the links
    /// of each launch whose token matches; an empty list asks for a new window. It returns whether
    /// the app took the links, which it does not once the app quits.
    pub fn serve(self, on_launch: impl Fn(Vec<String>) -> bool + Send + Sync + 'static) {
        let on_launch: Arc<dyn Fn(Vec<String>) -> bool + Send + Sync> = Arc::new(on_launch);
        thread::spawn(move || {
            // The lock lives as long as the thread, which is the life of the process.
            let _lock = self.lock;
            server::accept(&self.listener, &self.token, &on_launch);
        });
    }
}

/// Sends `links` to the process that holds the instance lock in `dir`. An empty list asks for a
/// new window. While the address file is missing or nothing listens at its port, it tries again
/// for [`STARTUP_WAIT`], because the first process may still start.
///
/// # Errors
///
/// Returns an error if the address file is missing or invalid, the process does not answer (a
/// stale address file), or the process refuses the request.
pub fn hand_off(dir: &Path, links: Vec<String>) -> Result<(), HandoffError> {
    let give_up = Instant::now() + STARTUP_WAIT;
    let (address, stream) = loop {
        match connect(dir) {
            Ok(connection) => break connection,
            Err(failure) if failure.starting && Instant::now() < give_up => {
                thread::sleep(STARTUP_RETRY);
            }
            Err(failure) => return Err(failure.error),
        }
    };
    let unreachable = |error: io::Error| HandoffError::Unreachable {
        port: address.port,
        message: error.to_string(),
    };
    stream
        .set_read_timeout(Some(HANDOFF_TIMEOUT))
        .map_err(unreachable)?;
    let request = HandoffRequest {
        token: address.token,
        links,
    };
    write_request(&stream, &request).map_err(unreachable)?;
    read_answer(BufReader::new(&stream))
}

/// Why a later launch could not connect to the first process.
struct ConnectFailure {
    error: HandoffError,
    /// Whether the first process may still be starting: the address file is missing, or nothing
    /// listens at its port.
    starting: bool,
}

/// Reads the address file in `dir` and connects to its port.
fn connect(dir: &Path) -> Result<(InstanceAddress, TcpStream), ConnectFailure> {
    let path = dir.join(ADDRESS_FILE);
    let text = fs::read_to_string(&path).map_err(|error| ConnectFailure {
        starting: error.kind() == io::ErrorKind::NotFound,
        error: HandoffError::Address {
            path: path.clone(),
            message: error.to_string(),
        },
    })?;
    let address: InstanceAddress = serde_json::from_str(&text).map_err(|error| ConnectFailure {
        starting: false,
        error: HandoffError::Address {
            path,
            message: error.to_string(),
        },
    })?;
    match TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, address.port).into(), HANDOFF_TIMEOUT) {
        Ok(stream) => Ok((address, stream)),
        Err(error) => Err(ConnectFailure {
            starting: error.kind() == io::ErrorKind::ConnectionRefused,
            error: HandoffError::Unreachable {
                port: address.port,
                message: error.to_string(),
            },
        }),
    }
}

/// Writes the address file whole, so a later launch never reads half of it. On Unix only the
/// owner can read it, because its token lets a process open windows and import prompts.
fn write_address(dir: &Path, address: &InstanceAddress) -> io::Result<()> {
    let partial: PathBuf = dir.join(format!("{ADDRESS_FILE}.partial"));
    // A partial file of an earlier process can have other permissions, which `mode` does not
    // change.
    match fs::remove_file(&partial) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&partial)?;
    file.write_all(&serde_json::to_vec(address)?)?;
    drop(file);
    fs::rename(&partial, dir.join(ADDRESS_FILE))
}

/// A token that other users cannot guess. `RandomState` keys come from the operating system's
/// random source.
fn random_token() -> String {
    let state = RandomState::new();
    format!("{:016x}{:016x}", state.hash_one(1_u8), state.hash_one(2_u8))
}
