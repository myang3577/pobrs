//! macOS: the default app of each URL scheme in Launch Services. macOS asks the user to confirm
//! the change.

/// Makes the running app bundle the default app of each scheme.
#[cfg(target_os = "macos")]
pub(super) struct LaunchServices;

#[cfg(target_os = "macos")]
impl super::SchemeHandlers for LaunchServices {
    fn claim(&self, schemes: &[&str]) -> Result<(), String> {
        use std::sync::mpsc;

        use block2::RcBlock;
        use objc2_app_kit::NSWorkspace;
        use objc2_foundation::{NSBundle, NSError, NSString};

        if !objc2::available!(macos = 12.0) {
            return Err("requires macOS 12 or later".to_owned());
        }
        let app = NSBundle::mainBundle().bundleURL();
        let workspace = NSWorkspace::sharedWorkspace();
        claim_all(schemes, |scheme| {
            let (sender, answer) = mpsc::sync_channel(1);
            let handler = RcBlock::new(move |error: *mut NSError| {
                let _ = sender.send(error.is_null());
            });
            workspace.setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
                &app,
                &NSString::from_str(scheme),
                Some(&handler),
            );
            answer.recv() == Ok(true)
        })
    }
}

/// Claims every scheme in `schemes` with `claim_one`, and returns one error naming every scheme
/// that failed.
pub(super) fn claim_all(
    schemes: &[&str],
    mut claim_one: impl FnMut(&str) -> bool,
) -> Result<(), String> {
    let mut failed = Vec::new();
    for scheme in schemes {
        if !claim_one(scheme) {
            failed.push(format!("{scheme}://"));
        }
    }
    match failed.as_slice() {
        [] => Ok(()),
        [one] => Err(format!(
            "macOS didn't set pobrs as the default handler for {one} links"
        )),
        [rest @ .., last] => Err(format!(
            "macOS didn't set pobrs as the default handler for {} and {last} links",
            rest.join(", ")
        )),
    }
}
