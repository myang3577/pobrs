//! Offline tests of the updater. An in-memory transport serves the fixtures, and a recording
//! launcher keeps the commands of an install. No test uses the network or starts a process. The
//! tests of the updates in the windows use the same transport, launcher, and [`TestApp`].
//!
//! `fixtures/latest.json` lists the two payload fixtures with their sizes and digests. Its
//! signatures are from two test-only key pairs: Ed25519 (`minisign -G -E -W`) for
//! `latest.json.minisig` and SLH-DSA (`minisign -G -W`) for `latest.json.slh.minisig`. The secret
//! keys are not kept. After a change of a fixture, make new key pairs, sign `latest.json` again
//! with `minisign -S`, and replace the public keys below. `macos-payload.tar.gz` comes from
//! `COPYFILE_DISABLE=1 tar -czf`, as the release pipeline makes it.

mod archive;
mod download;
mod flow;
mod install;
#[cfg(unix)]
mod launcher;
mod manifest;
mod parts;

use std::collections::HashMap;
use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use pob_fixtures::DesktopFixture;
use semver::Version;

use super::{
    BundleVerifier, Launcher, MANIFEST_URL, Platform, Response, SIGNATURE_URL, UpdateError,
    UpdateTransport, Updater, UpdaterSetup,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const MANIFEST: &[u8] = include_bytes!("fixtures/latest.json");
const SIGNATURE: &str = include_str!("fixtures/latest.json.minisig");
const SLH_SIGNATURE: &str = include_str!("fixtures/latest.json.slh.minisig");
const PARTS_MANIFEST: &[u8] = include_bytes!("fixtures/latest-parts.json");
const PARTS_SIGNATURE: &str = include_str!("fixtures/latest-parts.json.minisig");
const MACOS_PAYLOAD: &[u8] = include_bytes!("fixtures/macos-payload.tar.gz");
const MACOS_PROGRAM_PAYLOAD: &[u8] = include_bytes!("fixtures/macos-program.tar.gz");
const DATA_PAYLOAD: &[u8] = include_bytes!("fixtures/data.tar.gz");
const WINDOWS_PAYLOAD: &[u8] = include_bytes!("fixtures/windows-payload.bin");
/// The public key of the test-only Ed25519 key pair that signed `latest.json.minisig`.
const TEST_KEY: &str = "RWQMfQbgiDmb9jws8yfAdqnWkP8wWLrBB+vvi9OVfF/UNWwvqlBaGdeI";
/// The public key of the test-only SLH-DSA key pair that signed `latest.json.slh.minisig`.
const SLH_TEST_KEY: &str = "U0zsYGGxVJCsbNpFhNqsSo9z6GjC37XpU94KRIeuCMdbRLUBuymntc9P";
/// The public key of the test-only Ed25519 key pair that signed `latest-parts.json.minisig`.
const PARTS_TEST_KEY: &str = "RWQIn7V9Yzk5m9nATnSDrc+5OHwjPYmmBchorprQIKt7HpJ/B5JskrXl";
const MACOS_URL: &str =
    "https://github.com/myang3577/pobrs/releases/download/v0.3.0/pobrs_0.3.0_aarch64.app.tar.gz";
const MACOS_PROGRAM_URL: &str = "https://github.com/myang3577/pobrs/releases/download/v0.3.0/pobrs_0.3.0_aarch64.program.tar.gz";
const DATA_URL: &str =
    "https://github.com/myang3577/pobrs/releases/download/v0.3.0/pobrs_0.3.0_data.tar.gz";
const DATA_CONTENT_ID: &str = "8c92d5ddd04c0223317fa09a1859199cde7976ca08e6248bfb5c8894b5eb7624";
const WINDOWS_URL: &str =
    "https://github.com/myang3577/pobrs/releases/download/v0.3.0/pobrs_0.3.0_x64-setup.exe";
const WINDOWS_ASSET: &str = "pobrs_0.3.0_x64-setup.exe";

fn version(text: &str) -> Version {
    Version::parse(text).unwrap_or_else(|_| Version::new(0, 0, 0))
}

/// What the in-memory transport answers for one address.
#[derive(Clone)]
enum Served {
    /// The body, with its length as `Content-Length`.
    Body(Vec<u8>),
    /// The body without a `Content-Length`.
    Chunked(Vec<u8>),
    /// The body, then a connection error.
    Broken(Vec<u8>),
    /// A request error, such as no network.
    Offline,
}

type RequestHook = Arc<dyn Fn() + Send + Sync>;

/// Blocks a mocked HTTP request until the test releases it.
pub(crate) struct DelayedRequest {
    gate: Arc<(Mutex<(bool, bool)>, Condvar)>,
}

impl DelayedRequest {
    fn new() -> Self {
        Self {
            gate: Arc::new((Mutex::new((false, false)), Condvar::new())),
        }
    }

    /// Waits until the updater requests the delayed URL.
    pub(crate) fn wait_until_requested(&self) {
        let (lock, condvar) = &*self.gate;
        let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        while !state.0 {
            state = condvar.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Lets the delayed request return its response.
    pub(crate) fn release(&self) {
        let (lock, condvar) = &*self.gate;
        let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        state.1 = true;
        condvar.notify_all();
    }

    fn hook(&self) -> RequestHook {
        let gate = Arc::clone(&self.gate);
        Arc::new(move || {
            let (lock, condvar) = &*gate;
            let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
            state.0 = true;
            condvar.notify_all();
            while !state.1 {
                state = condvar.wait(state).unwrap_or_else(PoisonError::into_inner);
            }
        })
    }
}

/// Serves fixed bodies and records each requested address.
#[derive(Clone, Default)]
pub(crate) struct MockTransport {
    served: Arc<Mutex<HashMap<String, Served>>>,
    requests: Arc<Mutex<Vec<String>>>,
    hooks: Arc<Mutex<HashMap<String, RequestHook>>>,
}

impl MockTransport {
    /// Serves the signed manifest and both payloads.
    fn release() -> Self {
        let transport = Self::default();
        transport.serve(MANIFEST_URL, Served::Body(MANIFEST.to_vec()));
        transport.serve(SIGNATURE_URL, Served::Body(SIGNATURE.as_bytes().to_vec()));
        transport.serve(MACOS_URL, Served::Body(MACOS_PAYLOAD.to_vec()));
        transport.serve(WINDOWS_URL, Served::Body(WINDOWS_PAYLOAD.to_vec()));
        transport
    }

    /// Serves the signed manifest with `parts`, both full payloads, and the program/data parts.
    fn release_with_parts() -> Self {
        let transport = Self::default();
        transport.serve(MANIFEST_URL, Served::Body(PARTS_MANIFEST.to_vec()));
        transport.serve(
            SIGNATURE_URL,
            Served::Body(PARTS_SIGNATURE.as_bytes().to_vec()),
        );
        transport.serve(MACOS_URL, Served::Body(MACOS_PAYLOAD.to_vec()));
        transport.serve(
            MACOS_PROGRAM_URL,
            Served::Body(MACOS_PROGRAM_PAYLOAD.to_vec()),
        );
        transport.serve(DATA_URL, Served::Body(DATA_PAYLOAD.to_vec()));
        transport.serve(WINDOWS_URL, Served::Body(WINDOWS_PAYLOAD.to_vec()));
        transport
    }

    /// Answers every request of the manifest with a network error.
    pub(crate) fn go_offline(&self) {
        self.serve(MANIFEST_URL, Served::Offline);
    }

    /// Runs `hook` when `url` is requested, before answering.
    pub(crate) fn on_request(&self, url: &str, hook: impl Fn() + Send + Sync + 'static) {
        self.hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(url.to_owned(), Arc::new(hook));
    }

    /// Holds requests to `url` until [`DelayedRequest::release`] is called.
    pub(crate) fn delay(&self, url: &str) -> DelayedRequest {
        let delayed = DelayedRequest::new();
        self.hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(url.to_owned(), delayed.hook());
        delayed
    }

    fn serve(&self, url: &str, served: Served) {
        self.served
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(url.to_owned(), served);
    }

    pub(crate) fn requests(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Fails the read after the body.
struct BrokenBody(Cursor<Vec<u8>>);

impl Read for BrokenBody {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.0.read(buf)? {
            0 => Err(io::Error::new(io::ErrorKind::ConnectionReset, "reset")),
            read => Ok(read),
        }
    }
}

impl UpdateTransport for MockTransport {
    fn get(&self, url: &str) -> io::Result<Response> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url.to_owned());
        let hook = self
            .hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(url)
            .cloned();
        if let Some(hook) = hook {
            hook();
        }
        let served = self
            .served
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(url)
            .cloned();
        let (content_length, body): (_, Box<dyn Read + Send>) = match served {
            Some(Served::Body(body)) => (Some(body.len() as u64), Box::new(Cursor::new(body))),
            Some(Served::Chunked(body)) => (None, Box::new(Cursor::new(body))),
            Some(Served::Broken(body)) => (None, Box::new(BrokenBody(Cursor::new(body)))),
            Some(Served::Offline) | None => {
                return Err(io::Error::new(io::ErrorKind::NotConnected, "offline"));
            }
        };
        Ok(Response {
            content_length,
            body,
        })
    }
}

/// Records the program and the arguments of each command instead of starting it.
#[derive(Clone, Default)]
pub(crate) struct RecordingLauncher {
    commands: Arc<Mutex<Vec<Vec<String>>>>,
    pub(crate) fail: bool,
}

impl RecordingLauncher {
    pub(crate) fn commands(&self) -> Vec<Vec<String>> {
        self.commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Launcher for RecordingLauncher {
    fn spawn(&self, command: Command) -> io::Result<()> {
        if self.fail {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no shell"));
        }
        let mut line = vec![command.get_program().to_string_lossy().into_owned()];
        line.extend(
            command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned()),
        );
        self.commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(line);
        Ok(())
    }
}

/// Records calls to [`BundleVerifier::verify`] and simulates passing or failing code signing.
#[derive(Clone, Default)]
pub(crate) struct RecordingVerifier {
    state: Arc<Mutex<VerifierState>>,
}

#[derive(Default)]
struct VerifierState {
    calls: usize,
    behavior: VerifyBehavior,
}

#[derive(Default)]
enum VerifyBehavior {
    #[default]
    Pass,
    FailRemaining(usize),
    AlwaysFail,
}

impl RecordingVerifier {
    /// Fails the next `count` verification calls, then passes subsequent calls.
    pub(crate) fn fail_first(&self, count: usize) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .behavior = VerifyBehavior::FailRemaining(count);
    }

    /// Fails every verification call.
    pub(crate) fn always_fail(&self) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .behavior = VerifyBehavior::AlwaysFail;
    }

    /// Number of bundles checked so far.
    pub(crate) fn calls(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .calls
    }
}

impl BundleVerifier for RecordingVerifier {
    fn verify(&self, _bundle: &Path) -> Result<(), String> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.calls += 1;
        match &mut state.behavior {
            VerifyBehavior::FailRemaining(remaining) if *remaining > 0 => {
                *remaining -= 1;
                Err("a sealed resource is missing or invalid".to_owned())
            }
            VerifyBehavior::Pass | VerifyBehavior::FailRemaining(_) => Ok(()),
            VerifyBehavior::AlwaysFail => Err("a sealed resource is missing or invalid".to_owned()),
        }
    }
}

/// An app data folder and an installed app in a test folder.
pub(crate) struct TestApp {
    fixture: DesktopFixture,
    platform: Platform,
    public_key: String,
    pub(crate) transport: MockTransport,
    pub(crate) launcher: RecordingLauncher,
    pub(crate) verifier: RecordingVerifier,
}

impl TestApp {
    pub(crate) fn new(label: &str, platform: Platform) -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_feed(label, platform, TEST_KEY, MockTransport::release())
    }

    pub(crate) fn with_parts(
        label: &str,
        platform: Platform,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_feed(
            label,
            platform,
            PARTS_TEST_KEY,
            MockTransport::release_with_parts(),
        )
    }

    fn with_feed(
        label: &str,
        platform: Platform,
        public_key: &str,
        transport: MockTransport,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let app = Self {
            fixture: DesktopFixture::new(label)?,
            platform,
            public_key: public_key.to_owned(),
            transport,
            launcher: RecordingLauncher::default(),
            verifier: RecordingVerifier::default(),
        };
        write_bundle(&app.bundle(), b"0.2.0")?;
        Ok(app)
    }

    fn app_data_dir(&self) -> PathBuf {
        self.fixture.root().join("app-data")
    }

    fn bundle(&self) -> PathBuf {
        self.fixture.root().join("Applications").join("pobrs.app")
    }

    fn installed_data_dir(&self) -> PathBuf {
        self.bundle().join("Contents/Resources/data")
    }

    fn write_installed_data_id(&self, content_id: &str) -> io::Result<()> {
        fs::write(
            self.installed_data_dir().join(".content-id"),
            format!("{content_id}\n"),
        )
    }

    fn exe(&self) -> PathBuf {
        match self.platform {
            Platform::MacosAarch64 => self.bundle().join("Contents/MacOS/pobrs"),
            Platform::WindowsX86_64 => self.fixture.root().join("pobrs/pobrs.exe"),
        }
    }

    pub(crate) fn staging_dir(&self) -> PathBuf {
        self.app_data_dir().join("updates/staging")
    }

    /// The setup of version 0.2.0, the version before the fixture release.
    fn setup(&self) -> UpdaterSetup {
        UpdaterSetup {
            public_key: self.public_key.clone(),
            current_version: version("0.2.0"),
            platform: self.platform,
            app_data_dir: self.app_data_dir(),
            current_exe: self.exe(),
            transport: Box::new(self.transport.clone()),
            launcher: Box::new(self.launcher.clone()),
            bundle_verifier: Box::new(self.verifier.clone()),
        }
    }

    pub(crate) fn updater(&self) -> Result<Updater, UpdateError> {
        Updater::new(self.setup())
    }

    pub(crate) fn updater_of(&self, current: &str) -> Result<Updater, UpdateError> {
        Updater::new(UpdaterSetup {
            current_version: version(current),
            ..self.setup()
        })
    }
}

/// Writes a minimal app bundle at `bundle` whose executable holds `marker`.
fn write_bundle(bundle: &Path, marker: &[u8]) -> io::Result<()> {
    let contents = bundle.join("Contents");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::create_dir_all(contents.join("Resources/data"))?;
    fs::write(contents.join("Info.plist"), b"<plist/>")?;
    let exe = contents.join("MacOS/pobrs");
    fs::write(&exe, marker)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// The names in `dir`, sorted. A missing folder has none.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).map_or_default(|entries| {
        entries
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    });
    names.sort();
    names
}
