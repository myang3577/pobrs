# Updates

A packaged pobrs updates itself from the GitHub Releases of `myang3577/pobrs`. A development build
(`task dev:desktop`) never checks or installs. The code is in
`crates/pob-desktop/src/install/updater/` (the engine) and
`crates/pob-desktop/src/windows/updates/` (the launch check, the toasts, the menu items, and
Restart to Update).

## Feed and signing

- Each release has `latest.json` and its minisign signature `latest.json.minisig`. The app reads
  them from `https://github.com/myang3577/pobrs/releases/latest/download/`.
- `latest.json` has `version`, `pub_date`, `notes_url`, and, for `darwin-aarch64` and
  `windows-x86_64`, the `asset_name`, `url`, `sha256`, and `size` of the payload. The macOS payload
  is `pobrs_<version>_aarch64.app.tar.gz`, next to the `.dmg`. The Windows payload is the NSIS
  `*-setup.exe`.
- The release workflow signs `latest.json` with the secret `UPDATE_SIGNING_KEY` in its upload job
  only, and uploads `latest.json` and its signature after the payloads. See
  [Update signing key setup](update-signing.md).
- The app verifies the signature with `RELEASE_PUBLIC_KEY` before it reads a field. It accepts only
  a newer version, HTTPS addresses under `https://github.com/myang3577/pobrs/releases/download/`,
  and a payload with the size and SHA-256 digest of the manifest.

## macOS code signing

- The macOS release job (`build-macos` in `.github/workflows/release.yml`) signs `pobrs.app` and the
  `.dmg` with a self-signed code signing certificate named `pobrs Release`. It reads the
  certificate from two repository secrets, passed only to that job and only to its secret-check and
  packaging steps:
  - `APPLE_CERTIFICATE`: base64-encoded `.p12` containing the `pobrs Release` certificate and
    private key.
  - `APPLE_CERTIFICATE_PASSWORD`: password used to export the `.p12`.
- `release-please.yml` forwards both secrets to `release.yml`. If either secret is missing,
  `build-macos` fails before building.
- `cargo-packager` imports the `.p12` into a temporary keychain, signs with `--options runtime` and
  `--timestamp`, and removes the keychain. The workflow then runs `tools/package/verify_macos.sh` to
  check `codesign --verify --deep --strict`, `Authority=pobrs Release`, and
  `Identifier=com.myang3577.pobrs` on both `pobrs.app` and the copy inside the `.dmg` before
  archiving the signed `.app` into `.app.tar.gz`.
- Local `task package` runs do not require the certificate. `crates/pob-desktop/Cargo.toml` sets
  `signing-identity = "-"`, so local packages receive a valid, sealed ad-hoc bundle signature.
- **What it fixes**:
  - A valid, sealed bundle signature (`Info.plist` and `Resources/` sealed), so browser-downloaded
    `.dmg` assets no longer report "pobrs is damaged".
  - A stable designated requirement tied to `pobrs Release` instead of a per-build cdhash, so macOS
    preserves app permissions (such as the Documents folder) across updates.
- **What it does not fix**:
  - Gatekeeper's first-open prompt ("unidentified developer", opened once via System Settings →
    Privacy & Security → Open Anyway). Removing that prompt requires an Apple Developer ID
    certificate and notarization.

## States

```mermaid
flowchart TD
    I[Idle] --> C[Checking]
    C --> I
    C --> A[Available]
    C --> D[Downloading]
    A --> D
    D --> R[ReadyToRestart]
    C --> M[ManualInstallRequired]
    C --> E[Error]
    D --> E
    R --> Q[Quit prompts]
    Q -- Cancel --> R
    Q -- all agree --> N[Install and quit]
    N -- fails --> E
```

- **Automatic mode** (`"auto_update": true` in `settings.json`, the default): one check runs in
  the background at launch, right after startup cleanup. A newer release downloads in the
  background. Turning Automatic Updates on starts an automatic check at once (downloading an
  available release); turning it off stops a pending check from starting a download, without
  canceling a running download.
- **Manual mode** (`"auto_update": false`): no network use until the user checks. A newer release
  stops at `Available` until the user downloads it.
- **Install**: only Restart to Update installs; a normal quit does not. Restart to Update asks
  every window with unsaved changes, as Quit does. Cancel keeps the app running and the update
  ready. Pressing Quit while the Restart to Update prompt is open keeps the pending restart. When
  every window agrees, macOS swaps the app bundle and opens it again after this process exits;
  Windows starts the installer with `/P /R /NS` (progress bar, relaunch, no new shortcuts). A
  failed install shows a toast with Open Releases, offers Open Releases in the About dialog, and
  keeps the app running.
- **Manual install**: when macOS runs pobrs from a translocated copy, or the folder of `pobrs.app`
  is read-only, the update is `ManualInstallRequired`, and the app offers the releases page.

## Controls

- **macOS app menu**, below About pobrs: one item that follows the state (Check for Updates…,
  Checking for Updates…, Download Update vX…, Downloading Update vX (N%)…, Restart to Update to vX),
  and the Automatic Updates check mark, which writes `auto_update`.
- **Sidebar footer**: Restart to update when an update is ready, and Update vX when a check in
  manual mode found one.
- **About dialog** (the only control on Windows, which has no menu bar): the state, a button for
  the next step, and the Download updates automatically check box.
- **Toasts**: Update ready (with Restart) and the manual-install notice show once for each version
  in a launch. A check by the user always shows its result: Update available (with Download), Up
  to date, or the error. A failed automatic check shows nothing; the About dialog shows its error.

## Files

- `<app data>/updates/staging/<version>/`: the verified payload (on macOS the unpacked `pobrs.app`,
  on Windows the installer) and `staged.json`. A staged update survives a restart, so the next check
  does not download it again.
- `<app data>/update.lock`: one check, download, or install at a time.
- `pobrs.app.new` and `pobrs.app.old` next to `pobrs.app` on macOS, during and after a swap.

The app data folder is `~/Library/Application Support/com.myang3577.pobrs` on macOS and
`%APPDATA%\com.myang3577.pobrs` on Windows. It is never the user folder, so a synced user folder
does not upload a payload. At each launch the app removes the staging folders of installed or older
versions, and on macOS `pobrs.app.old` and `pobrs.app.new`.
