//! Build script for `pob-desktop`.
//!
//! Marks binaries built through `cargo-packager` with `cfg(packaged_bundle)` so runtime game data
//! resolution selects the packaged resource directory deterministically, and embeds the Windows
//! application icon into the `pobrs` executable. The application manifest (per-monitor DPI
//! awareness, common controls) comes from `gpui`, whose `windows-manifest` feature
//! `gpui_platform_windows` turns on; a second manifest would make the link fail.

use std::ffi::OsStr;
use std::io::{self, Write};

fn emit(directive: &str) -> io::Result<()> {
    writeln!(io::stdout(), "{directive}")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    emit("cargo::rerun-if-env-changed=CARGO_PACKAGER_FORMATS")?;
    emit("cargo::rustc-check-cfg=cfg(packaged_bundle)")?;

    let packaged =
        std::env::var_os("CARGO_PACKAGER_FORMATS").is_some_and(|value| !value.is_empty());
    if packaged {
        emit("cargo::rustc-cfg=packaged_bundle")?;
    }

    if std::env::var_os("CARGO_CFG_TARGET_OS").as_deref() == Some(OsStr::new("windows")) {
        emit("cargo::rerun-if-changed=packaging/pobrs.rc")?;
        emit("cargo::rerun-if-changed=icons/icon.ico")?;
        let result = embed_resource::compile_for(
            "packaging/pobrs.rc",
            ["pobrs"],
            embed_resource::ParamsIncludeDirs(&["icons"]),
        );
        if packaged {
            result.manifest_required()?;
        } else {
            result.manifest_optional()?;
        }
    }

    Ok(())
}
