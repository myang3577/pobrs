//! Makes the active Swift toolchain's compatibility libraries available to the macOS transport.

use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return Ok(());
    }
    let mut output = io::stdout().lock();
    writeln!(output, "cargo::rerun-if-env-changed=DEVELOPER_DIR")?;
    let swift = Command::new("xcrun").args(["--find", "swiftc"]).output()?;
    if !swift.status.success() {
        return Err("xcrun could not find swiftc".into());
    }
    let swift = Path::new(std::str::from_utf8(&swift.stdout)?.trim());
    // Command Line Tools and Xcode put the toolchain in different places.
    let toolchain = swift
        .parent()
        .and_then(Path::parent)
        .ok_or("swiftc has no toolchain directory")?;
    let libraries = toolchain.join("lib/swift/macosx");
    writeln!(
        output,
        "cargo::rustc-link-search=native={}",
        libraries.display()
    )?;
    Ok(())
}
