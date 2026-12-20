//! The claim of the link schemes: when a packaged app claims them, the record of the version, and
//! the platform behavior on macOS, Linux, and Windows.

use std::cell::RefCell;
use std::path::Path;

use pob_fixtures::DesktopFixture;

use super::registry::{RegistryValue, scheme_values};
use super::{SCHEMES, SchemeHandlers, VERSION_FILE, claim_for_version, macos, needs_claim, xdg};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Records each claim and gives `answer`.
struct FakeSystem {
    claims: RefCell<Vec<Vec<String>>>,
    answer: Result<(), String>,
}

impl FakeSystem {
    fn answering(answer: Result<(), String>) -> Self {
        Self {
            claims: RefCell::default(),
            answer,
        }
    }

    fn claim_count(&self) -> usize {
        self.claims.borrow().len()
    }
}

impl SchemeHandlers for FakeSystem {
    fn claim(&self, schemes: &[&str]) -> Result<(), String> {
        self.claims
            .borrow_mut()
            .push(schemes.iter().map(|scheme| (*scheme).to_owned()).collect());
        self.answer.clone()
    }
}

#[test]
fn a_packaged_app_claims_at_the_first_launch_and_after_an_update() {
    assert!(needs_claim(true, None, "1.0.0"), "first launch");
    assert!(needs_claim(true, Some("0.9.0"), "1.0.0"), "update");
    assert!(needs_claim(true, Some("1.1.0"), "1.0.0"), "another version");
    assert!(!needs_claim(true, Some("1.0.0"), "1.0.0"), "same version");
    assert!(!needs_claim(true, Some("1.0.0\n"), "1.0.0"), "a line end");
    assert!(!needs_claim(false, None, "1.0.0"), "development build");
    assert!(
        !needs_claim(false, Some("0.9.0"), "1.0.0"),
        "development build"
    );
}

#[test]
fn a_claim_takes_both_schemes_once_for_each_version() -> TestResult {
    let dir = DesktopFixture::new("link_handler_versions")?;
    let system = FakeSystem::answering(Ok(()));

    claim_for_version(dir.root(), true, "1.0.0", &system)?;
    assert_eq!(*system.claims.borrow(), [["pob", "pob2"]]);
    assert_eq!(
        std::fs::read_to_string(dir.root().join(VERSION_FILE))?,
        "1.0.0"
    );

    claim_for_version(dir.root(), true, "1.0.0", &system)?;
    assert_eq!(
        system.claim_count(),
        1,
        "the same version does not claim again"
    );

    claim_for_version(dir.root(), true, "1.1.0", &system)?;
    assert_eq!(system.claim_count(), 2, "an update claims again");
    assert_eq!(
        std::fs::read_to_string(dir.root().join(VERSION_FILE))?,
        "1.1.0"
    );
    Ok(())
}

#[test]
fn a_development_build_does_not_claim() -> TestResult {
    let dir = DesktopFixture::new("link_handler_development")?;
    let system = FakeSystem::answering(Ok(()));

    claim_for_version(dir.root(), false, "1.0.0", &system)?;
    assert_eq!(system.claim_count(), 0);
    assert!(!dir.root().join(VERSION_FILE).exists(), "no record");
    Ok(())
}

#[test]
fn a_failed_claim_reports_the_error_and_does_not_ask_again() -> TestResult {
    let dir = DesktopFixture::new("link_handler_failure")?;
    let system = FakeSystem::answering(Err("the user refused".to_owned()));

    assert_eq!(
        claim_for_version(dir.root(), true, "1.0.0", &system),
        Err("the user refused".to_owned())
    );
    claim_for_version(dir.root(), true, "1.0.0", &system)?;
    assert_eq!(
        system.claim_count(),
        1,
        "the system asks once for each version"
    );
    Ok(())
}

#[test]
fn a_record_that_cannot_be_written_is_an_error() -> TestResult {
    let dir = DesktopFixture::new("link_handler_record")?;
    let missing = dir.root().join("missing");
    let system = FakeSystem::answering(Ok(()));

    let error = claim_for_version(&missing, true, "1.0.0", &system)
        .err()
        .ok_or("the record has no folder")?;
    assert!(error.contains(VERSION_FILE), "{error}");
    assert_eq!(system.claim_count(), 1, "the claim comes first");
    Ok(())
}

#[test]
fn macos_claims_every_scheme_and_reports_all_failures() {
    let mut tried = Vec::new();
    let first_failed = macos::claim_all(&SCHEMES, |scheme| {
        tried.push(scheme.to_owned());
        scheme != "pob"
    });
    assert_eq!(tried, ["pob", "pob2"]);
    assert_eq!(
        first_failed,
        Err("macOS did not make pobrs the app of pob:// links".to_owned())
    );

    let mut tried = Vec::new();
    let both_failed = macos::claim_all(&SCHEMES, |scheme| {
        tried.push(scheme.to_owned());
        false
    });
    assert_eq!(tried, ["pob", "pob2"]);
    assert_eq!(
        both_failed,
        Err("macOS did not make pobrs the app of pob:// and pob2:// links".to_owned())
    );

    let mut tried = Vec::new();
    let succeeded = macos::claim_all(&SCHEMES, |scheme| {
        tried.push(scheme.to_owned());
        true
    });
    assert_eq!(tried, ["pob", "pob2"]);
    assert_eq!(succeeded, Ok(()));
}

#[test]
fn linux_makes_the_desktop_file_the_default_of_both_schemes() {
    let command = xdg::default_command(&SCHEMES);
    assert_eq!(command.get_program(), "xdg-mime");
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(
        args,
        [
            "default",
            "pobrs.desktop",
            "x-scheme-handler/pob",
            "x-scheme-handler/pob2"
        ]
    );
}

#[test]
fn windows_registers_the_scheme_for_the_current_user() {
    let exe = Path::new(r"C:\Users\exile\AppData\Local\pobrs\pobrs.exe");
    let value = |key: &str, name: &'static str, data: &str| RegistryValue {
        key: key.to_owned(),
        name,
        data: data.to_owned(),
    };
    assert_eq!(
        scheme_values(exe, "pob2"),
        [
            value(
                r"Software\Classes\pob2",
                "",
                "URL:com.myang3577.pobrs protocol"
            ),
            value(r"Software\Classes\pob2", "URL Protocol", ""),
            value(
                r"Software\Classes\pob2\DefaultIcon",
                "",
                r#""C:\Users\exile\AppData\Local\pobrs\pobrs.exe",0"#
            ),
            value(
                r"Software\Classes\pob2\shell\open\command",
                "",
                r#""C:\Users\exile\AppData\Local\pobrs\pobrs.exe" "%1""#
            ),
        ]
    );
}
