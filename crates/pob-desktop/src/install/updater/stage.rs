//! Selects which release assets to download and stages them before restart.
//!
//! When the manifest lists split `parts` and the installed `data/.content-id` is readable, both
//! macOS and Windows download the program part. When the installed content ID is not the one of the
//! release, they also download the patch for that ID, or the data part when there is no patch.
//! Staging failures fall back to the full platform payload once.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::error::IoContext;
use super::manifest::{Asset, DataPatch, Parts, Release};
use super::staging::{
    DATA_PART_FILE, PART_FILE, PROGRAM_PART_FILE, STAGED_BUNDLE, UpdatePaths, read_content_id,
    remove_path,
};
use super::{
    BundleVerifier, DownloadChoice, Platform, UpdateError, UpdateTransport, archive, data_patch,
    download, macos, windows,
};

/// Which release payloads will be downloaded and staged.
pub(super) enum DownloadPlan<'a> {
    /// Download the full payload (no `parts`, or missing/unreadable `.content-id`).
    Full(&'a Asset),
    /// Download the program part, and get `data/` from `data`.
    Parts {
        parts: &'a Parts,
        data: DataSource<'a>,
    },
}

/// Where the `data/` folder of a split update comes from.
pub(super) enum DataSource<'a> {
    /// The installed folder, which is the one of the release.
    Installed(PathBuf),
    /// The installed folder with the changes of a patch.
    Patch {
        installed: PathBuf,
        patch: &'a DataPatch,
    },
    /// The data part.
    Download,
}

impl DataSource<'_> {
    const fn download_bytes(&self, parts: &Parts) -> u64 {
        match self {
            Self::Installed(_) => 0,
            Self::Patch { patch, .. } => patch.asset.size,
            Self::Download => parts.data.asset.size,
        }
    }
}

impl DownloadPlan<'_> {
    /// Total bytes to download for this plan.
    pub(super) const fn download_bytes(&self) -> u64 {
        match self {
            Self::Full(asset) => asset.size,
            Self::Parts { parts, data } => parts
                .program
                .size
                .saturating_add(data.download_bytes(parts)),
        }
    }

    /// The observable summary of this plan.
    pub(super) const fn choice(&self) -> DownloadChoice {
        let (parts, data) = match self {
            Self::Full(asset) => return DownloadChoice::Full { bytes: asset.size },
            Self::Parts { parts, data } => (parts, data),
        };
        let program_bytes = parts.program.size;
        match data {
            DataSource::Installed(_) => DownloadChoice::ProgramOnly {
                program_bytes,
                reused_data_bytes: parts.data.asset.size,
            },
            DataSource::Patch { patch, .. } => DownloadChoice::ProgramAndPatch {
                program_bytes,
                patch_bytes: patch.asset.size,
            },
            DataSource::Download => DownloadChoice::ProgramAndData {
                program_bytes,
                data_bytes: parts.data.asset.size,
            },
        }
    }
}

/// Dependencies and callbacks for staging one release.
pub(super) struct StageContext<'a> {
    pub(super) platform: Platform,
    pub(super) exe: &'a Path,
    pub(super) paths: &'a UpdatePaths,
    pub(super) transport: &'a dyn UpdateTransport,
    pub(super) verifier: &'a dyn BundleVerifier,
    pub(super) on_choice: &'a mut dyn FnMut(DownloadChoice),
    pub(super) on_progress: &'a mut dyn FnMut(u64, u64),
}

/// Chooses the full payload or split parts for `release` on `platform`.
pub(super) fn plan_download<'a>(
    platform: Platform,
    exe: &Path,
    release: &'a Release,
) -> DownloadPlan<'a> {
    let Some(parts) = &release.parts else {
        return DownloadPlan::Full(&release.full);
    };
    let installed_data = match platform {
        Platform::MacosAarch64 => macos::app_bundle(exe).map(macos::bundle_data_dir),
        Platform::WindowsX86_64 => windows::installed_data_dir(exe),
    };
    let Some(installed_data) = installed_data else {
        return DownloadPlan::Full(&release.full);
    };
    let Some(installed_id) = read_content_id(&installed_data) else {
        return DownloadPlan::Full(&release.full);
    };
    let data = if installed_id == parts.data.content_id {
        DataSource::Installed(installed_data)
    } else if let Some(patch) = parts
        .data
        .patches
        .iter()
        .find(|patch| patch.from_content_id == installed_id)
    {
        DataSource::Patch {
            installed: installed_data,
            patch,
        }
    } else {
        DataSource::Download
    };
    DownloadPlan::Parts { parts, data }
}

/// Downloads, unpacks, verifies, and marks `release` staged for `ctx.platform`.
pub(super) fn stage(ctx: &mut StageContext<'_>, release: &Release) -> Result<(), UpdateError> {
    let plan = plan_download(ctx.platform, ctx.exe, release);
    let choice = plan.choice();
    (ctx.on_choice)(choice);
    log_line(&format!("pobrs updater: v{}: {choice}", release.version));
    match (ctx.platform, plan) {
        (Platform::WindowsX86_64, DownloadPlan::Full(asset)) => {
            if let Some(win_dir) = windows::version_dir(ctx.exe, &release.version) {
                let _ = remove_path(&win_dir);
            }
            stage_full(ctx, release, asset)
        }
        (Platform::MacosAarch64, DownloadPlan::Full(asset)) => stage_full(ctx, release, asset),
        (Platform::MacosAarch64, DownloadPlan::Parts { parts, data }) => {
            stage_macos_parts_with_fallback(ctx, release, parts, &data)
        }
        (Platform::WindowsX86_64, DownloadPlan::Parts { parts, data }) => {
            stage_windows_parts_with_fallback(ctx, release, parts, &data)
        }
    }
}

fn prepare_app_data_dir(paths: &UpdatePaths, release: &Release) -> Result<PathBuf, UpdateError> {
    let dir = paths.version_dir(&release.version);
    remove_path(&dir).context("cannot clear the staging folder")?;
    fs::create_dir_all(&dir).context("cannot create the staging folder")?;
    Ok(dir)
}

fn stage_macos_parts_with_fallback(
    ctx: &mut StageContext<'_>,
    release: &Release,
    parts: &Parts,
    data: &DataSource<'_>,
) -> Result<(), UpdateError> {
    let dir = prepare_app_data_dir(ctx.paths, release)?;
    match stage_macos_parts(ctx, &dir, parts, data) {
        Ok(()) => ctx.paths.mark_staged(release),
        Err(UpdateError::Verification(reason)) => {
            let fallback = DownloadChoice::FallbackToFull {
                bytes: release.full.size,
            };
            log_line(&format!(
                "pobrs updater: v{}: staged bundle verification failed ({reason}); {fallback}",
                release.version
            ));
            (ctx.on_choice)(fallback);
            stage_full(ctx, release, &release.full)
        }
        Err(err) => {
            let _ = remove_path(&dir);
            Err(err)
        }
    }
}

fn stage_macos_parts(
    ctx: &mut StageContext<'_>,
    dir: &Path,
    parts: &Parts,
    data: &DataSource<'_>,
) -> Result<(), UpdateError> {
    let program_part = fetch_program(ctx, dir, parts, data)?;

    let unpack = dir.join("unpack");
    let staged_bundle = archive::unpack_program(&program_part, &unpack)?;
    remove_path(&program_part).context("cannot remove the program update archive")?;

    let resources = staged_bundle.join("Contents/Resources");
    if let DataSource::Installed(installed) = data {
        macos::clone_or_copy_dir(installed, &resources.join(archive::DATA_DIR))
            .context("cannot copy the installed game data")?;
    } else {
        fetch_data(ctx, dir, &resources, parts, data)?;
    }

    archive::validate_bundle(&staged_bundle)?;
    ctx.verifier
        .verify(&staged_bundle)
        .map_err(UpdateError::Verification)?;
    fs::rename(&staged_bundle, dir.join(STAGED_BUNDLE)).context("cannot stage the app bundle")?;
    let _ = remove_path(&unpack);
    Ok(())
}

fn stage_windows_parts_with_fallback(
    ctx: &mut StageContext<'_>,
    release: &Release,
    parts: &Parts,
    data: &DataSource<'_>,
) -> Result<(), UpdateError> {
    // Clear any stale full-installer staging for this version before staging parts.
    let _ = remove_path(&ctx.paths.version_dir(&release.version));
    let Some(win_dir) = windows::version_dir(ctx.exe, &release.version) else {
        return fallback_windows_to_full(ctx, release, "install directory is unknown");
    };
    match stage_windows_parts(ctx, release, &win_dir, parts, data) {
        Ok(()) => Ok(()),
        Err(
            err @ (UpdateError::Io { .. } | UpdateError::Archive(_) | UpdateError::Verification(_)),
        ) => {
            let _ = remove_path(&win_dir);
            fallback_windows_to_full(ctx, release, &err.to_string())
        }
        Err(err) => {
            let _ = remove_path(&win_dir);
            Err(err)
        }
    }
}

fn fallback_windows_to_full(
    ctx: &mut StageContext<'_>,
    release: &Release,
    reason: &str,
) -> Result<(), UpdateError> {
    let fallback = DownloadChoice::FallbackToFull {
        bytes: release.full.size,
    };
    log_line(&format!(
        "pobrs updater: v{}: Windows parts staging failed ({reason}); {fallback}",
        release.version
    ));
    (ctx.on_choice)(fallback);
    stage_full(ctx, release, &release.full)
}

fn stage_windows_parts(
    ctx: &mut StageContext<'_>,
    release: &Release,
    win_dir: &Path,
    parts: &Parts,
    data: &DataSource<'_>,
) -> Result<(), UpdateError> {
    // Create the staging folder inside the install directory first so a read-only install falls
    // back to the full installer before downloading any part.
    remove_path(win_dir).context("cannot clear the Windows update staging folder")?;
    fs::create_dir_all(win_dir).context("cannot create the Windows update staging folder")?;

    let program_part = fetch_program(ctx, win_dir, parts, data)?;
    archive::unpack_windows_program(&program_part, win_dir)?;
    remove_path(&program_part).context("cannot remove the program update archive")?;

    let has_data = !matches!(data, DataSource::Installed(_));
    if has_data {
        fetch_data(ctx, win_dir, win_dir, parts, data)?;
        if read_content_id(&win_dir.join(windows::DATA_DIR)) != Some(parts.data.content_id) {
            return Err(UpdateError::Verification(
                "staged data content ID does not match the manifest".to_owned(),
            ));
        }
    }

    windows::write_staged_marker(win_dir, release, has_data)
}

/// Downloads the program part to `dir` and returns its path.
fn fetch_program(
    ctx: &mut StageContext<'_>,
    dir: &Path,
    parts: &Parts,
    data: &DataSource<'_>,
) -> Result<PathBuf, UpdateError> {
    let total = parts
        .program
        .size
        .saturating_add(data.download_bytes(parts));
    (ctx.on_progress)(0, total);
    let path = dir.join(PROGRAM_PART_FILE);
    download::fetch(ctx.transport, &parts.program, &path, &mut |done| {
        (ctx.on_progress)(done, total);
    })?;
    Ok(path)
}

/// Downloads the data part or the patch to `dir`, and writes the data folder of the release to
/// `<parent>/data`. A source that is the installed folder downloads nothing.
fn fetch_data(
    ctx: &mut StageContext<'_>,
    dir: &Path,
    parent: &Path,
    parts: &Parts,
    data: &DataSource<'_>,
) -> Result<(), UpdateError> {
    let asset = match data {
        DataSource::Installed(_) => return Ok(()),
        DataSource::Patch { patch, .. } => &patch.asset,
        DataSource::Download => &parts.data.asset,
    };
    let base = parts.program.size;
    let total = base.saturating_add(asset.size);
    let path = dir.join(DATA_PART_FILE);
    download::fetch(ctx.transport, asset, &path, &mut |done| {
        (ctx.on_progress)(base.saturating_add(done), total);
    })?;
    if let DataSource::Patch { installed, .. } = data {
        data_patch::apply(&path, installed, parent, dir, &parts.data.content_id)?;
    } else {
        archive::unpack_data(&path, parent)?;
    }
    remove_path(&path).context("cannot remove the data update archive")
}

fn stage_full(
    ctx: &mut StageContext<'_>,
    release: &Release,
    asset: &Asset,
) -> Result<(), UpdateError> {
    let dir = prepare_app_data_dir(ctx.paths, release)?;
    let result = stage_full_into(ctx, release, asset, &dir);
    if result.is_err() {
        let _ = remove_path(&dir);
    }
    result
}

fn stage_full_into(
    ctx: &mut StageContext<'_>,
    release: &Release,
    asset: &Asset,
    dir: &Path,
) -> Result<(), UpdateError> {
    (ctx.on_progress)(0, asset.size);
    let part = dir.join(PART_FILE);
    download::fetch(ctx.transport, asset, &part, &mut |done| {
        (ctx.on_progress)(done, asset.size);
    })?;
    match ctx.platform {
        Platform::MacosAarch64 => {
            let bundle = archive::unpack_bundle(&part, dir)?;
            remove_path(&part).context("cannot remove the update archive")?;
            ctx.verifier
                .verify(&bundle)
                .map_err(UpdateError::Verification)?;
        }
        Platform::WindowsX86_64 => {
            fs::rename(&part, dir.join(&asset.name)).context("cannot stage the installer")?;
        }
    }
    ctx.paths.mark_staged(release)
}

fn log_line(message: &str) {
    let _ = writeln!(io::stderr(), "{message}");
}
