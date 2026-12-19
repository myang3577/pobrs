//! The reduce motion setting of the system, which stops decorative animations such as the turning
//! jewel rings of the tree.

use gpui::App;

/// Applies the reduce motion setting of the system to the app. Call it at startup and when a window
/// activates: a change in System Settings activates another app first.
#[cfg(target_os = "macos")]
pub(crate) fn sync_reduce_motion(cx: &mut App) {
    let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
    cx.set_reduce_motion(workspace.accessibilityDisplayShouldReduceMotion());
}

/// Keeps the GPUI default, because GPUI does not read the setting of the other platforms.
#[cfg(not(target_os = "macos"))]
pub(crate) fn sync_reduce_motion(_: &mut App) {}
