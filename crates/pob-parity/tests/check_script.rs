//! `tools/parity/check.sh` in temporary checkouts, with a `cargo` that prints its arguments.
// The script under test is a bash script, and the fake `cargo` needs Unix file modes.
#![cfg(unix)]

use std::env;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;
#[path = "common/git.rs"]
mod git;

use common::TempDir;
use git::{commit, git, init};

type TestResult = Result<(), Box<dyn Error>>;

const DATA: &str = "data";

/// A main checkout with a worktree, next to a parity corpus at the pin.
struct Checkouts {
    _dir: TempDir,
    root: PathBuf,
    main: PathBuf,
    worktree: PathBuf,
}

impl Checkouts {
    fn new(name: &str) -> Result<Self, Box<dyn Error>> {
        let dir = TempDir::new(name)?;
        let root = dir.0.canonicalize()?;
        let [main, worktree] = ["code/pobrs", "worktrees/branch"].map(|path| root.join(path));
        let corpus = root.join("code/pobrs-parity");
        fs::create_dir_all(&corpus)?;
        let pin = init(&corpus)?;

        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for file in [
            "tools/parity/check.sh",
            "tools/parity/upstream.sh",
            "tools/data-gen/pins.sh",
        ] {
            let path = main.join(file);
            fs::create_dir_all(path.parent().ok_or("no parent")?)?;
            fs::copy(source.join(file), path)?;
        }
        fs::create_dir_all(main.join("docs"))?;
        let pins = format!("[parity]\ncommit = \"{pin}\"\n");
        fs::write(main.join("docs/upstream-pins.toml"), pins)?;
        fs::write(main.join(".gitignore"), DATA)?;
        init(&main)?;
        let path = worktree.to_string_lossy();
        git(&main, &["worktree", "add", "--quiet", "--detach", &path])?;

        let cargo = root.join("bin/cargo");
        fs::create_dir_all(root.join("bin"))?;
        fs::write(&cargo, "#!/bin/sh\necho \"$@\"\n")?;
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755))?;
        Ok(Self {
            _dir: dir,
            root,
            main,
            worktree,
        })
    }

    fn corpus(&self) -> PathBuf {
        self.root.join("code/pobrs-parity")
    }

    /// Runs the script of the worktree. Returns whether it passes, and its text.
    fn run(&self, mode: &str) -> Result<(bool, String), Box<dyn Error>> {
        let mut path = self.root.join("bin").into_os_string();
        path.push(":");
        path.push(env::var_os("PATH").ok_or("no PATH")?);
        let Output {
            status,
            stdout,
            stderr,
        } = Command::new(self.worktree.join("tools/parity/check.sh"))
            .arg(mode)
            .env("PATH", path)
            .current_dir(&self.root)
            .output()?;
        let text = String::from_utf8([stdout, stderr].concat())?;
        Ok((status.success(), text))
    }

    /// Runs the script and checks the data directory that it uses.
    fn assert_data(&self, data: &Path) -> TestResult {
        for mode in ["required", "optional"] {
            let (success, text) = self.run(mode)?;
            let expected = format!(
                "check --repository {} --corpus {} --data {}\n",
                self.worktree.display(),
                self.corpus().display(),
                data.display()
            );
            assert!(success && text.ends_with(&expected), "{text}");
        }
        Ok(())
    }

    /// Runs the script with a missing input.
    fn assert_missing(&self, message: &str) -> TestResult {
        let (success, text) = self.run("required")?;
        assert!(!success && text.contains(message), "{text}");
        let (success, text) = self.run("optional")?;
        assert!(success && text.contains(message), "{text}");
        assert!(text.starts_with("Parity check skipped: "), "{text}");
        assert_eq!(text.lines().count(), 1, "{text}");
        Ok(())
    }
}

#[test]
fn uses_the_data_of_the_checkout_before_that_of_the_main_checkout() -> TestResult {
    let checkouts = Checkouts::new("script-data")?;
    checkouts.assert_missing("no exported game data")?;
    for root in [&checkouts.main, &checkouts.worktree] {
        let data = root.join(DATA);
        fs::create_dir_all(&data)?;
        checkouts.assert_data(&data)?;
    }
    Ok(())
}

#[test]
fn needs_the_parity_corpus() -> TestResult {
    let checkouts = Checkouts::new("script-corpus")?;
    fs::create_dir_all(checkouts.main.join(DATA))?;
    fs::remove_dir_all(checkouts.corpus())?;
    checkouts.assert_missing("no parity corpus")
}

#[test]
fn fails_when_the_corpus_is_not_at_the_pin() -> TestResult {
    let checkouts = Checkouts::new("script-pin")?;
    fs::create_dir_all(checkouts.main.join(DATA))?;
    commit(&checkouts.corpus())?;
    for mode in ["required", "optional"] {
        let (success, text) = checkouts.run(mode)?;
        assert!(!success && text.contains("does not match pin"), "{text}");
    }
    Ok(())
}
