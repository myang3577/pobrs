//! The update state machine: check, download, install, and the removal of old files.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use minisign_verify::PublicKey;
use semver::Version;

use super::error::IoContext;
use super::manifest::{self, Release};
use super::staging::{PART_FILE, STAGED_BUNDLE, UpdatePaths, remove_path};
use super::transport::get_small;
use super::{
    CheckTrigger, Launcher, MANIFEST_URL, MAX_MANIFEST_BYTES, MAX_SIGNATURE_BYTES,
    RELEASE_PUBLIC_KEY, SIGNATURE_URL, SystemLauncher, UpdateError, UpdateStatus, UpdateTransport,
    UreqTransport, archive, download, macos, windows,
};
use super::{ManualInstallReason, Platform};

/// What an [`Updater`] needs. [`Updater::for_this_app`] gives the values of the running app;
/// tests give a test key, an in-memory transport, and a recording launcher.
pub struct UpdaterSetup {
    /// The base64 minisign public key that signs `latest.json`.
    pub public_key: String,
    /// The version of the running app. Only a newer release installs.
    pub current_version: Version,
    /// The platform whose payload installs.
    pub platform: Platform,
    /// The machine-local app data folder, which holds the lock and the staging folders.
    pub app_data_dir: PathBuf,
    /// The running executable. On macOS, its app bundle is the one that the update replaces.
    pub current_exe: PathBuf,
    /// Sends the HTTPS requests.
    pub transport: Box<dyn UpdateTransport>,
    /// Starts the relaunch or the installer.
    pub launcher: Box<dyn Launcher>,
}

/// Checks for, downloads, and installs updates. Clones share one state, so the app can read the
/// download progress while a background task downloads.
#[derive(Clone)]
pub struct Updater {
    inner: Arc<Inner>,
}

struct Inner {
    key: PublicKey,
    current: Version,
    platform: Platform,
    paths: UpdatePaths,
    exe: PathBuf,
    transport: Box<dyn UpdateTransport>,
    launcher: Box<dyn Launcher>,
    state: Mutex<State>,
}

struct State {
    status: UpdateStatus,
    /// The newer release that the last check found.
    release: Option<Release>,
}

impl std::fmt::Debug for Updater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Updater")
            .field("current", &self.inner.current)
            .field("platform", &self.inner.platform)
            .field("status", &self.status())
            .finish_non_exhaustive()
    }
}

impl Updater {
    /// The updater of the running app, which keeps its files in `app_data_dir`.
    ///
    /// # Errors
    ///
    /// Returns an error in a development build, on a platform without a payload, or when the
    /// executable path is unknown.
    pub fn for_this_app(app_data_dir: PathBuf) -> Result<Self, UpdateError> {
        if !cfg!(packaged_bundle) {
            return Err(UpdateError::NotPackaged);
        }
        let platform = Platform::current().ok_or(UpdateError::UnsupportedPlatform)?;
        let current_version = Version::parse(env!("CARGO_PKG_VERSION"))
            .map_err(|err| UpdateError::Manifest(err.to_string()))?;
        let current_exe = std::env::current_exe().context("cannot find the pobrs executable")?;
        Self::new(UpdaterSetup {
            public_key: RELEASE_PUBLIC_KEY.to_owned(),
            current_version,
            platform,
            app_data_dir,
            current_exe,
            transport: Box::new(UreqTransport::default()),
            launcher: Box::new(SystemLauncher),
        })
    }

    /// An updater with the values of `setup`.
    ///
    /// # Errors
    ///
    /// Returns an error if the public key is not a valid minisign public key.
    pub fn new(setup: UpdaterSetup) -> Result<Self, UpdateError> {
        Ok(Self {
            inner: Arc::new(Inner {
                key: manifest::public_key(&setup.public_key)?,
                current: setup.current_version,
                platform: setup.platform,
                paths: UpdatePaths::new(setup.app_data_dir),
                exe: setup.current_exe,
                transport: setup.transport,
                launcher: setup.launcher,
                state: Mutex::new(State {
                    status: UpdateStatus::Idle,
                    release: None,
                }),
            }),
        })
    }

    /// The version of the running app.
    #[must_use]
    pub fn current_version(&self) -> &Version {
        &self.inner.current
    }

    /// The current state.
    #[must_use]
    pub fn status(&self) -> UpdateStatus {
        self.state().status.clone()
    }

    /// Checks for a newer release, and downloads it when `should_download` returns `true` after
    /// the release metadata arrives. While a check or a download runs, or an update is ready, it
    /// returns the current state and does nothing.
    #[must_use]
    pub fn check(
        &self,
        trigger: CheckTrigger,
        should_download: impl FnOnce() -> bool,
    ) -> UpdateStatus {
        {
            let mut state = self.state();
            if matches!(
                state.status,
                UpdateStatus::Checking
                    | UpdateStatus::Downloading { .. }
                    | UpdateStatus::ReadyToRestart { .. }
            ) {
                return state.status.clone();
            }
            state.status = UpdateStatus::Checking;
        }
        let user_initiated = trigger == CheckTrigger::User;
        let result = self.find_update(should_download);
        self.finish(result, user_initiated)
    }

    /// Downloads the release of [`UpdateStatus::Available`]. In another state it returns the state
    /// and does nothing.
    #[must_use]
    pub fn download(&self) -> UpdateStatus {
        let release = {
            let mut state = self.state();
            let release = match (&state.status, &state.release) {
                (UpdateStatus::Available { .. }, Some(release)) => release.clone(),
                _ => return state.status.clone(),
            };
            // A second call while this one runs sees the download and returns.
            state.status = downloading(&release, 0);
            release
        };
        let result = self.download_release(&release);
        self.finish(result, true)
    }

    /// Installs the release of [`UpdateStatus::ReadyToRestart`]. On macOS it replaces the app
    /// bundle and starts a process that opens it after this process exits; on Windows it starts
    /// the installer. After `Ok` the app must quit at once.
    ///
    /// # Errors
    ///
    /// Returns an error if no update is ready or the install cannot start. The app then stays
    /// as it was, except after [`UpdateError::Relaunch`], when the new bundle is in place.
    pub fn install(&self) -> Result<(), UpdateError> {
        let release = {
            let state = self.state();
            match (&state.status, &state.release) {
                (UpdateStatus::ReadyToRestart { .. }, Some(release)) => release.clone(),
                _ => return Err(UpdateError::NothingStaged),
            }
        };
        let result = self.install_release(&release);
        if let Err(err) = &result {
            self.state().status = match err {
                UpdateError::ManualInstall(reason) => manual_install(&release, reason.clone()),
                err => UpdateStatus::Error {
                    message: err.to_string(),
                    user_initiated: true,
                },
            };
        }
        result
    }

    /// Removes the staging folders of installed or older versions and, on macOS, the previous
    /// app bundle. The app calls it at startup.
    ///
    /// # Errors
    ///
    /// Returns an error if another update runs or a file cannot be removed.
    pub fn remove_old_files(&self) -> Result<(), UpdateError> {
        let inner = &self.inner;
        let _lock = inner.paths.lock()?;
        inner
            .paths
            .remove_old(&inner.current)
            .context("cannot remove old updates")?;
        if inner.platform == Platform::MacosAarch64 {
            macos::remove_old_bundles(&inner.exe).context("cannot remove the old pobrs.app")?;
        }
        Ok(())
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // Each change of the state is complete before the lock is released.
        self.inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn set_status(&self, status: UpdateStatus) {
        self.state().status = status;
    }

    fn finish(
        &self,
        result: Result<UpdateStatus, UpdateError>,
        user_initiated: bool,
    ) -> UpdateStatus {
        let status = result.unwrap_or_else(|err| UpdateStatus::Error {
            message: err.to_string(),
            user_initiated,
        });
        self.set_status(status.clone());
        status
    }

    fn find_update(
        &self,
        should_download: impl FnOnce() -> bool,
    ) -> Result<UpdateStatus, UpdateError> {
        let inner = &self.inner;
        let manifest = get_small(inner.transport.as_ref(), MANIFEST_URL, MAX_MANIFEST_BYTES)?;
        let signature = get_small(inner.transport.as_ref(), SIGNATURE_URL, MAX_SIGNATURE_BYTES)?;
        let signature = String::from_utf8(signature)
            .map_err(|_| UpdateError::Signature("the signature is not text".to_owned()))?;
        let release = manifest::verified_release(
            &inner.key,
            &manifest,
            &signature,
            inner.platform,
            &inner.current,
        )?;
        self.state().release.clone_from(&release);
        let Some(release) = release else {
            return Ok(UpdateStatus::Idle);
        };
        if let Err(reason) = self.check_location() {
            return Ok(manual_install(&release, reason));
        }
        if inner.paths.is_staged(&release, inner.platform) {
            return Ok(ready(&release));
        }
        if should_download() {
            self.download_release(&release)
        } else {
            Ok(UpdateStatus::Available {
                version: release.version,
                notes_url: release.notes_url,
            })
        }
    }

    /// Whether this app can replace itself where it is.
    fn check_location(&self) -> Result<(), ManualInstallReason> {
        match self.inner.platform {
            Platform::MacosAarch64 => macos::installable_bundle(&self.inner.exe).map(drop),
            Platform::WindowsX86_64 => Ok(()),
        }
    }

    fn download_release(&self, release: &Release) -> Result<UpdateStatus, UpdateError> {
        let _lock = self.inner.paths.lock()?;
        self.set_status(downloading(release, 0));
        let dir = self.inner.paths.version_dir(&release.version);
        remove_path(&dir).context("cannot clear the staging folder")?;
        fs::create_dir_all(&dir).context("cannot create the staging folder")?;
        let result = self.stage(release, &dir);
        if result.is_err() {
            // The stage error is the one to report. Nothing of a failed download stays.
            let _ = remove_path(&dir);
        }
        result.map(|()| ready(release))
    }

    fn stage(&self, release: &Release, dir: &Path) -> Result<(), UpdateError> {
        let inner = &self.inner;
        let response =
            inner
                .transport
                .get(&release.url)
                .map_err(|source| UpdateError::Network {
                    url: release.url.clone(),
                    source,
                })?;
        if let Some(length) = response.content_length
            && length != release.size
        {
            return Err(UpdateError::SizeMismatch {
                expected: release.size,
                actual: length,
            });
        }
        let part = dir.join(PART_FILE);
        let mut body = response.body;
        download::save(&mut body, &part, release, &mut |downloaded| {
            self.set_status(downloading(release, downloaded));
        })?;
        match inner.platform {
            Platform::MacosAarch64 => {
                archive::unpack_bundle(&part, dir)?;
                remove_path(&part).context("cannot remove the update archive")?;
            }
            Platform::WindowsX86_64 => fs::rename(&part, dir.join(&release.asset_name))
                .context("cannot stage the installer")?,
        }
        inner.paths.mark_staged(release)
    }

    fn install_release(&self, release: &Release) -> Result<(), UpdateError> {
        let inner = &self.inner;
        let _lock = inner.paths.lock()?;
        if !inner.paths.is_staged(release, inner.platform) {
            return Err(UpdateError::NothingStaged);
        }
        let dir = inner.paths.version_dir(&release.version);
        match inner.platform {
            Platform::MacosAarch64 => {
                let bundle =
                    macos::installable_bundle(&inner.exe).map_err(UpdateError::ManualInstall)?;
                macos::swap_bundle(&dir.join(STAGED_BUNDLE), bundle)
                    .context("cannot replace pobrs.app")?;
                inner
                    .launcher
                    .spawn(macos::relaunch_command(std::process::id(), bundle))
                    .map_err(UpdateError::Relaunch)
            }
            Platform::WindowsX86_64 => inner
                .launcher
                .spawn(windows::installer_command(&dir.join(&release.asset_name)))
                .context("cannot start the installer"),
        }
    }
}

fn downloading(release: &Release, downloaded: u64) -> UpdateStatus {
    UpdateStatus::Downloading {
        version: release.version.clone(),
        downloaded,
        total: release.size,
    }
}

fn ready(release: &Release) -> UpdateStatus {
    UpdateStatus::ReadyToRestart {
        version: release.version.clone(),
        notes_url: release.notes_url.clone(),
    }
}

fn manual_install(release: &Release, reason: ManualInstallReason) -> UpdateStatus {
    UpdateStatus::ManualInstallRequired {
        version: release.version.clone(),
        notes_url: release.notes_url.clone(),
        reason,
    }
}
