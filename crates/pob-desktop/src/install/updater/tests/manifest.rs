//! The signature and the fields of `latest.json`.

use minisign_verify::Signature;
use serde_json::{Value, json};

use super::super::manifest::{self, ASSET_URL_PREFIX, Release};
use super::super::{Platform, RELEASE_PUBLIC_KEY, UpdateError};
use super::{MANIFEST, SIGNATURE, SLH_SIGNATURE, SLH_TEST_KEY, TEST_KEY, TestResult, version};

fn verified(key: &str, manifest: &[u8], signature: &str) -> Result<Option<Release>, UpdateError> {
    manifest::verified_release(
        &manifest::public_key(key)?,
        manifest,
        signature,
        Platform::MacosAarch64,
        &version("0.2.0"),
    )
}

/// The release of the unsigned `manifest` for macOS against version 0.2.0.
fn parsed(manifest: &Value) -> Result<Option<Release>, UpdateError> {
    manifest::release(
        manifest.to_string().as_bytes(),
        Platform::MacosAarch64,
        &version("0.2.0"),
    )
}

/// The fixture manifest with `change` applied to its macOS payload.
fn with_payload(change: impl FnOnce(&mut Value)) -> Result<Value, serde_json::Error> {
    let mut manifest: Value = serde_json::from_slice(MANIFEST)?;
    change(&mut manifest["platforms"]["darwin-aarch64"]);
    Ok(manifest)
}

#[test]
fn a_valid_signature_gives_the_release_of_the_platform() -> TestResult {
    let release = verified(TEST_KEY, MANIFEST, SIGNATURE)?.ok_or("no release")?;
    assert_eq!(release.version, version("0.3.0"));
    assert_eq!(release.asset_name, "pobrs_0.3.0_aarch64.app.tar.gz");
    assert_eq!(release.url, super::MACOS_URL);
    assert_eq!(release.size, super::MACOS_PAYLOAD.len() as u64);
    assert_eq!(
        release.notes_url,
        "https://github.com/myang3577/pobrs/releases/tag/v0.3.0"
    );

    let windows = manifest::release(MANIFEST, Platform::WindowsX86_64, &version("0.2.0"))?
        .ok_or("no Windows release")?;
    assert_eq!(windows.asset_name, super::WINDOWS_ASSET);
    Ok(())
}

#[test]
fn a_post_quantum_signature_verifies_too() -> TestResult {
    assert!(verified(SLH_TEST_KEY, MANIFEST, SLH_SIGNATURE)?.is_some());
    Ok(())
}

#[test]
fn a_changed_manifest_or_another_key_fails_the_signature() {
    let mut tampered = MANIFEST.to_vec();
    let at = tampered
        .iter()
        .position(|&byte| byte == b'3')
        .unwrap_or_default();
    tampered[at] = b'9';
    let cases = [
        (TEST_KEY, tampered.as_slice(), SIGNATURE, "changed manifest"),
        (
            SLH_TEST_KEY,
            MANIFEST,
            SIGNATURE,
            "Ed25519 signature, SLH-DSA key",
        ),
        (
            TEST_KEY,
            MANIFEST,
            SLH_SIGNATURE,
            "SLH-DSA signature, Ed25519 key",
        ),
        (TEST_KEY, MANIFEST, "", "no signature"),
        (
            TEST_KEY,
            MANIFEST,
            "untrusted comment: x\nnot base64\n",
            "bad signature",
        ),
    ];
    for (key, manifest, signature, case) in cases {
        let result = verified(key, manifest, signature);
        assert!(
            matches!(result, Err(UpdateError::Signature(_))),
            "{case}: {result:?}"
        );
    }
}

#[test]
fn the_release_key_is_a_valid_slh_dsa_key() -> TestResult {
    let key = manifest::public_key(RELEASE_PUBLIC_KEY)?;
    // `minisign-verify` checks the algorithm before the key ID, so an SLH-DSA signature of another
    // key fails on the key ID and an Ed25519 signature fails on the algorithm.
    let slh_dsa = Signature::decode(SLH_SIGNATURE)?;
    let result = key.verify(MANIFEST, &slh_dsa, false);
    assert!(
        matches!(result, Err(minisign_verify::Error::UnexpectedKeyId)),
        "{result:?}"
    );
    let ed25519 = Signature::decode(SIGNATURE)?;
    let result = key.verify(MANIFEST, &ed25519, false);
    assert!(
        matches!(result, Err(minisign_verify::Error::UnexpectedAlgorithm)),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn a_key_that_is_not_a_minisign_key_is_refused() {
    assert!(matches!(
        manifest::public_key("not a key"),
        Err(UpdateError::InvalidKey(_))
    ));
}

#[test]
fn the_same_or_an_older_version_is_not_an_update() -> TestResult {
    let key = manifest::public_key(TEST_KEY)?;
    for current in ["0.3.0", "0.3.1", "1.0.0", "0.3.0+build.7"] {
        let release = manifest::verified_release(
            &key,
            MANIFEST,
            SIGNATURE,
            Platform::MacosAarch64,
            &version(current),
        )?;
        assert_eq!(release, None, "current {current}");
    }
    assert!(
        manifest::release(MANIFEST, Platform::MacosAarch64, &version("0.3.0-rc.1"))?.is_some(),
        "a release is newer than its pre-release"
    );
    Ok(())
}

#[test]
fn a_payload_address_outside_the_releases_of_pobrs_is_refused() -> TestResult {
    let name = "pobrs_0.3.0_aarch64.app.tar.gz";
    let urls = [
        format!("http://github.com/myang3577/pobrs/releases/download/v0.3.0/{name}"),
        format!("https://example.com/myang3577/pobrs/releases/download/v0.3.0/{name}"),
        format!("https://github.com/other/pobrs/releases/download/v0.3.0/{name}"),
        format!("https://github.com.example.com/myang3577/pobrs/releases/download/v0.3.0/{name}"),
        format!("{ASSET_URL_PREFIX}v0.3.0/other.tar.gz"),
        format!("{ASSET_URL_PREFIX}../v0.3.0/{name}"),
        format!("{ASSET_URL_PREFIX}v0.3.0/x/{name}"),
        format!("{ASSET_URL_PREFIX}{name}"),
    ];
    for url in urls {
        let manifest = with_payload(|payload| payload["url"] = json!(url))?;
        assert!(
            matches!(parsed(&manifest), Err(UpdateError::Manifest(_))),
            "{url}"
        );
    }
    Ok(())
}

#[test]
fn unsafe_names_digests_and_sizes_are_refused() -> TestResult {
    let changes: [(&str, Value); 7] = [
        ("asset_name", json!("../pobrs.app.tar.gz")),
        ("asset_name", json!("")),
        ("sha256", json!("abc")),
        ("sha256", json!("zz".repeat(32))),
        ("size", json!(0)),
        ("size", json!(3_u64 * 1024 * 1024 * 1024)),
        ("size", json!(-1)),
    ];
    for (field, value) in changes {
        let manifest = with_payload(|payload| payload[field] = value.clone())?;
        assert!(
            matches!(parsed(&manifest), Err(UpdateError::Manifest(_))),
            "{field} = {value}"
        );
    }
    Ok(())
}

#[test]
fn a_manifest_without_the_platform_or_with_bad_fields_is_refused() -> TestResult {
    let mut manifest: Value = serde_json::from_slice(MANIFEST)?;
    let platforms = manifest["platforms"].as_object_mut().ok_or("platforms")?;
    platforms.remove("darwin-aarch64");
    assert!(matches!(parsed(&manifest), Err(UpdateError::Manifest(_))));
    assert!(
        manifest::release(MANIFEST, Platform::WindowsX86_64, &version("0.2.0"))?.is_some(),
        "the other platform is unchanged"
    );

    let mut notes: Value = serde_json::from_slice(MANIFEST)?;
    notes["notes_url"] = json!("https://example.com/notes");
    assert!(matches!(parsed(&notes), Err(UpdateError::Manifest(_))));

    let mut bad_version: Value = serde_json::from_slice(MANIFEST)?;
    bad_version["version"] = json!("next");
    assert!(matches!(
        parsed(&bad_version),
        Err(UpdateError::Manifest(_))
    ));
    assert!(matches!(
        parsed(&json!({"version": "0.3.0"})),
        Err(UpdateError::Manifest(_))
    ));
    Ok(())
}
