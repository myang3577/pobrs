//! Build script for `pob-desktop`.
//!
//! Marks binaries built through `cargo-packager` with `cfg(packaged_bundle)` so runtime game data
//! resolution selects the packaged resource directory deterministically.

use std::io::{self, Write};

fn emit(directive: &str) -> io::Result<()> {
    writeln!(io::stdout(), "{directive}")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    emit("cargo::rerun-if-env-changed=CARGO_PACKAGER_FORMATS")?;
    emit("cargo::rustc-check-cfg=cfg(packaged_bundle)")?;

    if std::env::var_os("CARGO_PACKAGER_FORMATS").is_some_and(|value| !value.is_empty()) {
        emit("cargo::rustc-cfg=packaged_bundle")?;
    }

    Ok(())
}
