//! macOS: the default app of each URL scheme in Launch Services. macOS asks the user to confirm
//! the change.

use std::sync::mpsc;

use block2::RcBlock;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSBundle, NSError, NSString};

/// Makes the running app bundle the default app of each scheme.
pub(super) struct LaunchServices;

impl super::SchemeHandlers for LaunchServices {
    fn claim(&self, schemes: &[&str]) -> Result<(), String> {
        if !objc2::available!(macos = 12.0) {
            return Err("macOS 12 or later is necessary".to_owned());
        }
        let app = NSBundle::mainBundle().bundleURL();
        let workspace = NSWorkspace::sharedWorkspace();
        for scheme in schemes {
            let (sender, answer) = mpsc::sync_channel(1);
            let handler = RcBlock::new(move |error: *mut NSError| {
                let _ = sender.send(error.is_null());
            });
            workspace.setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
                &app,
                &NSString::from_str(scheme),
                Some(&handler),
            );
            if answer.recv() != Ok(true) {
                return Err(format!(
                    "macOS did not make pobrs the app of {scheme}:// links"
                ));
            }
        }
        Ok(())
    }
}
