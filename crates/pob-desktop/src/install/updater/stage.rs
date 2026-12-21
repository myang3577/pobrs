//! Selects which release assets to download and stages them into `<app_data>/updates/staging/`.
//!
//! On macOS, when the manifest lists split `parts` and the installed bundle carries a readable
//! `Contents/Resources/data/.content-id`, the updater downloads only the program part and either
//! clones the installed `data/` folder (when the content IDs match) or downloads the data part.
//! Every staged macOS bundle passes [`BundleVerifier`] (`codesign --verify --deep --strict`); a
//! verification failure on an assembled parts bundle discards staging and falls back to the full
//! payload once. Windows keeps the full installer path.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::error::IoContext;
use super::manifest::{Asset, Release};
use super::staging::{
    DATA_PART_FILE, PART_FILE, PROGRAM_PART_FILE, STAGED_BUNDLE, UpdatePaths, remove_path,
};
use super::{
    BundleVerifier, DownloadChoice, Platform, UpdateError, UpdateTransport, archive, download,
    macos,
};

/// Which release payloads will be downloaded and staged.
pub(super) enum DownloadPlan<'a> {
    /// Download the full payload (no `parts`, Windows, or missing/unreadable `.content-id`).
    Full(&'a Asset),
    /// macOS: download only the program part and reuse the installed `data/` folder.
    MacosProgramOnly {
        program: &'a Asset,
        installed_data: PathBuf,
        reused_data_bytes: u64,
    },
    /// macOS: download both the program part and the data part.
    MacosProgramAndData { program: &'a Asset, data: &'a Asset },
}

impl DownloadPlan<'_> {
    /// Total bytes to download for this plan.
    pub(super) const fn download_bytes(&self) -> u64 {
        match self {
            Self::Full(asset) => asset.size,
            Self::MacosProgramOnly { program, .. } => program.size,
            Self::MacosProgramAndData { program, data } => program.size.saturating_add(data.size),
        }
    }

    /// The observable summary of this plan.
    pub(super) const fn choice(&self) -> DownloadChoice {
        match self {
            Self::Full(asset) => DownloadChoice::Full { bytes: asset.size },
            Self::MacosProgramOnly {
                program,
                reused_data_bytes,
                ..
            } => DownloadChoice::ProgramOnly {
                program_bytes: program.size,
                reused_data_bytes: *reused_data_bytes,
            },
            Self::MacosProgramAndData { program, data } => DownloadChoice::ProgramAndData {
                program_bytes: program.size,
                data_bytes: data.size,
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

enum DataSource<'a> {
    Clone(PathBuf),
    Download(&'a Asset),
}

/// Chooses the full payload or split parts for `release` on `platform`.
pub(super) fn plan_download<'a>(
    platform: Platform,
    exe: &Path,
    release: &'a Release,
) -> DownloadPlan<'a> {
    if platform != Platform::MacosAarch64 {
        return DownloadPlan::Full(&release.full);
    }
    let Some(parts) = &release.parts else {
        return DownloadPlan::Full(&release.full);
    };
    let Some(bundle) = macos::app_bundle(exe) else {
        return DownloadPlan::Full(&release.full);
    };
    let installed_data = macos::bundle_data_dir(bundle);
    let Some(installed_id) = macos::read_content_id(&installed_data) else {
        return DownloadPlan::Full(&release.full);
    };
    if installed_id == parts.data.content_id {
        DownloadPlan::MacosProgramOnly {
            program: &parts.program,
            installed_data,
            reused_data_bytes: parts.data.asset.size,
        }
    } else {
        DownloadPlan::MacosProgramAndData {
            program: &parts.program,
            data: &parts.data.asset,
        }
    }
}

/// Downloads, unpacks, verifies, and marks `release` staged inside `dir`.
pub(super) fn stage(
    ctx: &mut StageContext<'_>,
    release: &Release,
    dir: &Path,
) -> Result<(), UpdateError> {
    let plan = plan_download(ctx.platform, ctx.exe, release);
    let choice = plan.choice();
    (ctx.on_choice)(choice);
    log_line(&format!("pobrs updater: v{}: {choice}", release.version));
    match plan {
        DownloadPlan::Full(asset) => stage_full(ctx, release, asset, dir),
        DownloadPlan::MacosProgramOnly {
            program,
            installed_data,
            ..
        } => stage_macos_parts_with_fallback(
            ctx,
            release,
            dir,
            program,
            DataSource::Clone(installed_data),
        ),
        DownloadPlan::MacosProgramAndData { program, data } => {
            stage_macos_parts_with_fallback(ctx, release, dir, program, DataSource::Download(data))
        }
    }
}

fn stage_macos_parts_with_fallback(
    ctx: &mut StageContext<'_>,
    release: &Release,
    dir: &Path,
    program: &Asset,
    data_source: DataSource<'_>,
) -> Result<(), UpdateError> {
    match stage_macos_parts(ctx, dir, program, data_source) {
        Ok(()) => ctx.paths.mark_staged(release),
        Err(UpdateError::Verification(reason)) => {
            let fallback = DownloadChoice::FallbackToFull {
                bytes: release.full.size,
            };
            log_line(&format!(
                "pobrs updater: v{}: staged bundle verification failed ({reason}); {fallback}",
                release.version
            ));
            remove_path(dir).context("cannot clear the staging folder")?;
            fs::create_dir_all(dir).context("cannot create the staging folder")?;
            (ctx.on_choice)(fallback);
            stage_full(ctx, release, &release.full, dir)
        }
        Err(err) => Err(err),
    }
}

fn stage_macos_parts(
    ctx: &mut StageContext<'_>,
    dir: &Path,
    program: &Asset,
    data_source: DataSource<'_>,
) -> Result<(), UpdateError> {
    let data_bytes = match &data_source {
        DataSource::Clone(_) => 0,
        DataSource::Download(data) => data.size,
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
        DataSource::Clone(installed_data) => {
            macos::clone_or_copy_dir(&installed_data, &resources.join("data"))
                .context("cannot copy the installed game data")?;
        }
        DataSource::Download(data) => {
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

fn stage_full(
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
