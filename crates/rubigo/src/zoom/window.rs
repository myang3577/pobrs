//! A window with a zoom. The app lays out in zoomed pixels, and the window of the system keeps its
//! own pixels.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use futures::channel::oneshot;
use gpui::{
    A11yCallbacks, Bounds, Capslock, Corners, Decorations, DispatchEventResult,
    ExternalDragPayload, GpuSpecs, KeybindingKeystroke, Modifiers, Pixels, PlatformAtlas,
    PlatformDisplay, PlatformInput, PlatformInputHandler, PlatformWindow, Point, PromptButton,
    PromptLevel, RequestFrameOptions, ResizeEdge, Scene, Size, SystemWindowTab,
    TextInputConfiguration, TextInputStateChange, WindowAppearance, WindowBackgroundAppearance,
    WindowBounds, WindowControlArea, WindowControls, WindowDecorations, WindowVisibility,
};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

use super::platform::forward;
use super::{ZoomFactor, input};

/// Forwards methods that change the window.
macro_rules! forward_mut {
    ($(fn $name:ident(&mut self $(, $argument:ident: $type:ty)*) $(-> $result:ty)?;)*) => {
        $(fn $name(&mut self $(, $argument: $type)*) $(-> $result)? {
            self.inner.$name($($argument),*)
        })*
    };
}

/// A window of the system with the zoom of the app. A length of the app is `zoom` times as long in
/// the window. The bounds of the window on the screen keep the pixels of the system.
///
/// A method that is not here has the default of GPUI, which does nothing. These are the methods
/// for phones, embedded views of the system, and desktop panels.
pub(super) struct ZoomedWindow {
    pub(super) inner: Box<dyn PlatformWindow>,
    pub(super) zoom: ZoomFactor,
}

impl HasWindowHandle for ZoomedWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.inner.window_handle()
    }
}

impl HasDisplayHandle for ZoomedWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.inner.display_handle()
    }
}

impl PlatformWindow for ZoomedWindow {
    fn scale_factor(&self) -> f32 {
        self.inner.scale_factor() * self.zoom.get()
    }

    fn content_size(&self) -> Size<Pixels> {
        let zoom = self.zoom.get();
        self.inner.content_size().map(|length| length / zoom)
    }

    fn visual_viewport_bounds(&self) -> Bounds<Pixels> {
        let zoom = self.zoom.get();
        self.inner
            .visual_viewport_bounds()
            .map(|length| length / zoom)
    }

    fn resize(&mut self, size: Size<Pixels>) {
        let zoom = self.zoom.get();
        self.inner.resize(size.map(|length| length * zoom));
    }

    fn mouse_position(&self) -> Point<Pixels> {
        let zoom = self.zoom.get();
        self.inner.mouse_position().map(|length| length / zoom)
    }

    fn on_input(&self, mut callback: Box<dyn FnMut(PlatformInput) -> DispatchEventResult>) {
        let zoom = self.zoom.clone();
        self.inner.on_input(Box::new(move |mut event| {
            input::to_app(&mut event, zoom.get());
            callback(event)
        }));
    }

    fn on_resize(&self, mut callback: Box<dyn FnMut(Size<Pixels>, f32)>) {
        let zoom = self.zoom.clone();
        self.inner.on_resize(Box::new(move |size, scale_factor| {
            let zoom = zoom.get();
            callback(size.map(|length| length / zoom), scale_factor * zoom);
        }));
    }

    #[cfg(target_os = "macos")]
    fn set_traffic_light_position(&self, position: Point<Pixels>) {
        let zoom = self.zoom.get();
        self.inner
            .set_traffic_light_position(position.map(|length| length * zoom));
    }

    fn show_window_menu(&self, position: Point<Pixels>) {
        let zoom = self.zoom.get();
        self.inner
            .show_window_menu(position.map(|length| length * zoom));
    }

    fn set_client_inset(&self, inset: Pixels) {
        self.inner.set_client_inset(inset * self.zoom.get());
    }

    fn set_client_corner_radii(&self, radii: Corners<Pixels>) {
        let zoom = self.zoom.get();
        self.inner
            .set_client_corner_radii(radii.map(|radius| *radius * zoom));
    }

    fn set_input_region(&self, region: Option<&[Bounds<Pixels>]>) {
        let zoom = self.zoom.get();
        let region: Option<Vec<_>> = region.map(|parts| {
            parts
                .iter()
                .map(|part| part.map(|length| length * zoom))
                .collect()
        });
        self.inner.set_input_region(region.as_deref());
    }

    forward_mut! {
        fn set_input_handler(&mut self, input_handler: PlatformInputHandler);
        fn take_input_handler(&mut self) -> Option<PlatformInputHandler>;
        fn set_text_input_configuration(&mut self, configuration: TextInputConfiguration);
        fn set_title(&mut self, title: &str);
        fn set_edited(&mut self, edited: bool);
        fn set_app_id(&mut self, app_id: &str);
        fn map_window(&mut self) -> gpui::Result<()>;
    }

    forward! {
        fn bounds(&self) -> Bounds<Pixels>;
        fn is_maximized(&self) -> bool;
        fn window_bounds(&self) -> WindowBounds;
        fn on_visual_viewport_changed(&self, callback: Box<dyn FnMut()>);
        fn prepare_frame(&self) -> bool;
        fn appearance(&self) -> WindowAppearance;
        fn display(&self) -> Option<Rc<dyn PlatformDisplay>>;
        fn modifiers(&self) -> Modifiers;
        fn capslock(&self) -> Capslock;
        fn prompt(&self, level: PromptLevel, msg: &str, detail: Option<&str>, answers: &[PromptButton]) -> Option<oneshot::Receiver<usize>>;
        fn activate(&self);
        fn request_attention(&self);
        fn is_active(&self) -> bool;
        fn visibility(&self) -> WindowVisibility;
        fn is_hovered(&self) -> bool;
        fn background_appearance(&self) -> WindowBackgroundAppearance;
        fn set_background_appearance(&self, background_appearance: WindowBackgroundAppearance);
        fn minimize(&self);
        fn zoom(&self);
        fn toggle_fullscreen(&self);
        fn is_fullscreen(&self) -> bool;
        fn debug_state(&self) -> serde_json::Value;
        fn frame_waker(&self) -> Option<Rc<dyn Fn()>>;
        fn on_request_frame(&self, callback: Box<dyn FnMut(RequestFrameOptions)>);
        fn on_active_status_change(&self, callback: Box<dyn FnMut(bool)>);
        fn on_visibility_change(&self, callback: Box<dyn FnMut(WindowVisibility)>);
        fn on_hover_status_change(&self, callback: Box<dyn FnMut(bool)>);
        fn on_moved(&self, callback: Box<dyn FnMut()>);
        fn on_display_changed(&self, callback: Box<dyn FnMut()>);
        fn on_should_close(&self, callback: Box<dyn FnMut() -> bool>);
        fn on_hit_test_window_control(&self, callback: Box<dyn FnMut() -> Option<WindowControlArea>>);
        fn on_close(&self, callback: Box<dyn FnOnce()>);
        fn on_appearance_changed(&self, callback: Box<dyn FnMut()>);
        fn on_button_layout_changed(&self, callback: Box<dyn FnMut()>);
        fn draw(&self, scene: &Scene);
        fn schedule_frame(&self);
        fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas>;
        fn is_subpixel_rendering_supported(&self) -> bool;
        fn get_title(&self) -> String;
        fn tabbed_windows(&self) -> Option<Vec<SystemWindowTab>>;
        fn tab_bar_visible(&self) -> bool;
        fn set_document_path(&self, path: Option<&Path>);
        fn can_preview_files(&self) -> bool;
        fn preview_file(&self, path: &Path, dismiss_keystrokes: Vec<KeybindingKeystroke>);
        fn toggle_simple_fullscreen(&self);
        fn is_simple_fullscreen(&self) -> bool;
        #[cfg(target_os = "macos")]
        fn set_native_titlebar_visibility(&self, visible: bool);
        fn show_character_palette(&self);
        fn titlebar_double_click(&self, is_resizable: bool, is_minimizable: bool);
        fn on_move_tab_to_new_window(&self, callback: Box<dyn FnMut()>);
        fn on_merge_all_windows(&self, callback: Box<dyn FnMut()>);
        fn on_select_previous_tab(&self, callback: Box<dyn FnMut()>);
        fn on_select_next_tab(&self, callback: Box<dyn FnMut()>);
        fn on_toggle_tab_bar(&self, callback: Box<dyn FnMut()>);
        fn merge_all_windows(&self);
        fn move_tab_to_new_window(&self);
        fn toggle_window_tab_overview(&self);
        fn set_tabbing_identifier(&self, identifier: Option<String>);
        fn native_window_state(&self) -> Option<Vec<u8>>;
        fn restore_native_window_state(&self, state: &[u8]);
        #[cfg(target_os = "windows")]
        fn get_raw_handle(&self) -> windows::Win32::Foundation::HWND;
        fn inner_window_bounds(&self) -> WindowBounds;
        fn request_decorations(&self, decorations: WindowDecorations);
        fn start_window_move(&self);
        fn can_start_external_drag(&self) -> bool;
        fn start_external_drag(&self, payload: &ExternalDragPayload) -> bool;
        fn start_window_resize(&self, edge: ResizeEdge);
        fn window_decorations(&self) -> Decorations;
        fn window_controls(&self) -> WindowControls;
        fn gpu_specs(&self) -> Option<GpuSpecs>;
        fn update_ime_position(&self, bounds: Bounds<Pixels>);
        fn text_input_state_changed(&self, change: TextInputStateChange);
        fn play_system_bell(&self);
        fn a11y_init(&self, callbacks: A11yCallbacks);
        fn a11y_tree_update(&self, tree_update: accesskit::TreeUpdate);
        fn a11y_update_window_bounds(&self);
    }
}
