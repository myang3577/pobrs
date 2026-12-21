//! Selects which release assets to download and stages them before restart.
//!
//! When the manifest lists split `parts` and the installed `data/.content-id` is readable, both
//! macOS and Windows download only the program part when the content ID matches and both parts
//! otherwise. Staging failures fall back to the full platform payload once.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::error::IoContext;
use super::manifest::{Asset, DataPart, Release};
use super::staging::{
    DATA_PART_FILE, PART_FILE, PROGRAM_PART_FILE, STAGED_BUNDLE, UpdatePaths, read_content_id,
    remove_path,
};
use super::{
    BundleVerifier, DownloadChoice, Platform, UpdateError, UpdateTransport, archive, download,
    macos, windows,
};

/// Which release payloads will be downloaded and staged.
pub(super) enum DownloadPlan<'a> {
    /// Download the full payload (no `parts`, or missing/unreadable `.content-id`).
    Full(&'a Asset),
    /// Download only the program part and reuse the installed `data/` folder.
    ProgramOnly {
        program: &'a Asset,
        installed_data: PathBuf,
        reused_data_bytes: u64,
    },
    /// Download both the program part and the data part.
    ProgramAndData {
        program: &'a Asset,
        data: &'a DataPart,
    },
}

impl DownloadPlan<'_> {
    /// Total bytes to download for this plan.
    pub(super) const fn download_bytes(&self) -> u64 {
        match self {
            Self::Full(asset) => asset.size,
            Self::ProgramOnly { program, .. } => program.size,
            Self::ProgramAndData { program, data } => program.size.saturating_add(data.asset.size),
        }
    }

    /// The observable summary of this plan.
    pub(super) const fn choice(&self) -> DownloadChoice {
        match self {
            Self::Full(asset) => DownloadChoice::Full { bytes: asset.size },
            Self::ProgramOnly {
                program,
                reused_data_bytes,
                ..
            } => DownloadChoice::ProgramOnly {
                program_bytes: program.size,
                reused_data_bytes: *reused_data_bytes,
            },
            Self::ProgramAndData { program, data } => DownloadChoice::ProgramAndData {
                program_bytes: program.size,
                data_bytes: data.asset.size,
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

enum MacosDataSource<'a> {
    Clone(PathBuf),
    Download(&'a Asset),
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
    if installed_id == parts.data.content_id {
        DownloadPlan::ProgramOnly {
            program: &parts.program,
            installed_data,
            reused_data_bytes: parts.data.asset.size,
        }
    } else {
        DownloadPlan::ProgramAndData {
            program: &parts.program,
            data: &parts.data,
        }
    }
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
        (
            Platform::MacosAarch64,
            DownloadPlan::ProgramOnly {
                program,
                installed_data,
                ..
            },
        ) => stage_macos_parts_with_fallback(
            ctx,
            release,
            program,
            MacosDataSource::Clone(installed_data),
        ),
        (Platform::MacosAarch64, DownloadPlan::ProgramAndData { program, data }) => {
            stage_macos_parts_with_fallback(
                ctx,
                release,
                program,
                MacosDataSource::Download(&data.asset),
            )
        }
        (Platform::WindowsX86_64, DownloadPlan::ProgramOnly { program, .. }) => {
            stage_windows_parts_with_fallback(ctx, release, program, None)
        }
        (Platform::WindowsX86_64, DownloadPlan::ProgramAndData { program, data }) => {
            stage_windows_parts_with_fallback(ctx, release, program, Some(data))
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
    program: &Asset,
    data_source: MacosDataSource<'_>,
) -> Result<(), UpdateError> {
    let dir = prepare_app_data_dir(ctx.paths, release)?;
    match stage_macos_parts(ctx, &dir, program, data_source) {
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
    program: &Asset,
    data_source: MacosDataSource<'_>,
) -> Result<(), UpdateError> {
    let data_bytes = match &data_source {
        MacosDataSource::Clone(_) => 0,
        MacosDataSource::Download(data) => data.size,
    };
    let total = program.size.saturating_add(data_bytes);
    (ctx.on_progress)(0, total);

    let program_part = dir.join(PROGRAM_PART_FILE);
    download::fetch(ctx.transport, program, &program_part, &mut |done| {
        (ctx.on_progress)(done, total);
    })?;

    let unpack = dir.join("unpack");
    let staged_bundle = archive::unpack_program(&program_part, &unpack)?;
    remove_path(&program_part).context("cannot remove the program update archive")?;

    let resources = staged_bundle.join("Contents/Resources");
    match data_source {
        MacosDataSource::Clone(installed_data) => {
            macos::clone_or_copy_dir(&installed_data, &resources.join("data"))
                .context("cannot copy the installed game data")?;
        }
        MacosDataSource::Download(data) => {
            let data_part = dir.join(DATA_PART_FILE);
            let base = program.size;
            download::fetch(ctx.transport, data, &data_part, &mut |done| {
                (ctx.on_progress)(base.saturating_add(done), total);
            })?;
            archive::unpack_data(&data_part, &resources)?;
            remove_path(&data_part).context("cannot remove the data update archive")?;
        }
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
    program: &Asset,
    data: Option<&DataPart>,
) -> Result<(), UpdateError> {
    // Clear any stale full-installer staging for this version before staging parts.
    let _ = remove_path(&ctx.paths.version_dir(&release.version));
    let Some(win_dir) = windows::version_dir(ctx.exe, &release.version) else {
        return fallback_windows_to_full(ctx, release, "install directory is unknown");
    };
    match stage_windows_parts(ctx, release, &win_dir, program, data) {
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
    program: &Asset,
    data: Option<&DataPart>,
) -> Result<(), UpdateError> {
    // Create the staging folder inside the install directory first so a read-only install falls
    // back to the full installer before downloading any part.
    remove_path(win_dir).context("cannot clear the Windows update staging folder")?;
    fs::create_dir_all(win_dir).context("cannot create the Windows update staging folder")?;

    let data_bytes = data.map_or(0, |part| part.asset.size);
    let total = program.size.saturating_add(data_bytes);
    (ctx.on_progress)(0, total);

    let program_part = win_dir.join(PROGRAM_PART_FILE);
    download::fetch(ctx.transport, program, &program_part, &mut |done| {
        (ctx.on_progress)(done, total);
    })?;
    archive::unpack_windows_program(&program_part, win_dir)?;
    remove_path(&program_part).context("cannot remove the program update archive")?;

    if let Some(data) = data {
        let data_part = win_dir.join(DATA_PART_FILE);
        let base = program.size;
        download::fetch(ctx.transport, &data.asset, &data_part, &mut |done| {
            (ctx.on_progress)(base.saturating_add(done), total);
        })?;
        archive::unpack_data(&data_part, win_dir)?;
        remove_path(&data_part).context("cannot remove the data update archive")?;
        if read_content_id(&win_dir.join(windows::DATA_DIR)) != Some(data.content_id) {
            return Err(UpdateError::Verification(
                "staged data content ID does not match the manifest".to_owned(),
            ));
        }
    }

    windows::write_staged_marker(win_dir, release, data.is_some())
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
