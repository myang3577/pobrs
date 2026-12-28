//! Tests for the settings page with the recording input of the overlay.

mod chat_rows;
mod leagues;

use std::sync::Arc;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use pob_core::Game;
use pob_session::settings::overlay::{OverlayAction, OverlaySettings};
use pob_trade::TradeTransport;

use super::{OverlayPage, SETTINGS_INTERVAL};
use crate::dialogs::trade::site::TradeSite;
use crate::windows::overlay::tests::{TestOverlay, overlay_key, wait};
use leagues::LeagueSite;

/// The page in a window, with an overlay that runs.
struct TestPage<'a> {
    overlay: TestOverlay,
    page: Entity<OverlayPage>,
    cx: &'a mut VisualTestContext,
}

impl<'a> TestPage<'a> {
    fn open(label: &str, cx: &'a mut TestAppContext) -> Self {
        Self::open_with(label, Arc::new(LeagueSite { is_up: true }), |_| {}, cx)
    }

    /// Opens the page after `prepare` changed the overlay.
    fn open_with(
        label: &str,
        site: Arc<dyn TradeTransport>,
        prepare: impl FnOnce(&TestOverlay),
        cx: &'a mut TestAppContext,
    ) -> Self {
        let overlay = TestOverlay::start(label, cx);
        cx.update(|cx| TradeSite::install(site, cx));
        prepare(&overlay);
        let sessions = overlay.sessions.clone();
        let (page, cx) = cx.add_window_view(|window, cx| OverlayPage::new(sessions, window, cx));
        cx.simulate_resize(size(px(1000.), px(1000.)));
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        Self { overlay, page, cx }
    }

    fn click(&mut self, selector: &'static str) {
        let bounds = self.cx.debug_bounds(selector);
        let bounds = bounds.unwrap_or_else(|| unreachable!("{selector} shows"));
        self.cx
            .simulate_click(bounds.center(), Modifiers::default());
        self.cx.run_until_parked();
    }

    /// Clicks the key button `selector` and presses `keys`.
    fn record(&mut self, selector: &'static str, keys: &str) {
        self.click(selector);
        self.cx.simulate_keystrokes(keys);
    }

    fn shows(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    fn settings(&self) -> OverlaySettings {
        self.overlay.sessions.overlay()
    }

    fn key(&self, action: OverlayAction) -> String {
        self.settings().key(action).to_string()
    }

    /// The keys and the texts of the settings.
    fn chat_keys(&self) -> Vec<(String, String)> {
        let keys = self.settings().chat_keys().into_iter();
        keys.map(|chat| (chat.key.to_string(), chat.text.as_str().to_owned()))
            .collect()
    }

    /// Changes the settings as another page does, and waits until the page sees it.
    fn change_elsewhere(&mut self, change: impl FnOnce(&mut OverlaySettings)) {
        let mut settings = self.settings();
        change(&mut settings);
        assert!(self.overlay.sessions.set_overlay(settings).is_ok());
        wait(SETTINGS_INTERVAL, self.cx);
    }

    /// Makes each save fail until the file is a file again.
    fn block_settings_file(&self) {
        let file = self.overlay.dir.root().join("settings.json");
        let _ = std::fs::remove_file(&file);
        assert!(std::fs::create_dir(&file).is_ok());
    }

    fn unblock_settings_file(&self) {
        let file = self.overlay.dir.root().join("settings.json");
        assert!(std::fs::remove_dir(&file).is_ok());
    }
}

#[gpui::test]
fn a_recorded_key_applies_at_once(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_page_key", cx);
    page.record("overlay-key-wiki", "alt-q");
    assert_eq!(page.key(OverlayAction::OpenWiki), "Alt+Q");
    // The button does not record any more.
    page.cx.simulate_keystrokes("alt-e");
    assert_eq!(page.key(OverlayAction::OpenWiki), "Alt+Q");
}

#[gpui::test]
fn a_key_that_the_overlay_cannot_use_shows_why_and_changes_nothing(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_page_key_errors", cx);
    let refused = overlay_key("F21");
    page.overlay.input.refused_keys.borrow_mut().push(refused);
    let platform_error = if cfg!(target_os = "macos") {
        "pobrs can't use Cmd+Q. Pick another key."
    } else {
        "pobrs can't use Win+Q. Pick another key."
    };
    let before = page.settings();
    for (key, error) in [
        ("ctrl-c", "Ctrl+C is used by the game. Pick another key."),
        ("w", "Add Ctrl or Alt, so you can still type W in chat."),
        ("ctrl-d", "Ctrl+D is the price check key. Pick another key."),
        ("f5", "F5 already sends /hideout. Pick another key."),
        (
            "f21",
            "Your system or another app uses F21. Pick another key.",
        ),
        ("cmd-q", platform_error),
    ] {
        page.record("overlay-key-wiki", key);
        assert!(page.shows(error), "{key}");
        assert_eq!(page.settings(), before);
    }
    page.record("overlay-key-wiki", "alt-q");
    assert!(!page.shows(platform_error));
    assert_eq!(page.key(OverlayAction::OpenWiki), "Alt+Q");
}

#[gpui::test]
fn a_saved_key_that_the_system_refuses_shows_why(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_page_refused", cx);
    let wiki = "Your system or another app uses Ctrl+Alt+W. Pick another key.";
    let chat = "Your system or another app uses F5. Pick another key.";
    let refused = ["Ctrl+Alt+W", "F5"].map(overlay_key);
    page.overlay.input.refused_keys.borrow_mut().extend(refused);
    wait(SETTINGS_INTERVAL, page.cx);
    assert!(!page.shows(wiki), "the overlay did not try the key yet");

    page.overlay.focus(Some(Game::Poe1), page.cx);
    page.overlay.focus(None, page.cx);
    wait(SETTINGS_INTERVAL, page.cx);
    assert!(page.shows(wiki));
    assert!(page.shows(chat));
    assert!(!page.shows("Your system or another app uses F4. Pick another key."));
    page.record("overlay-key-wiki", "alt-q");
    assert!(!page.shows(wiki));

    page.overlay.input.refused_keys.borrow_mut().clear();
    page.overlay.focus(Some(Game::Poe1), page.cx);
    wait(SETTINGS_INTERVAL, page.cx);
    assert!(!page.shows(chat), "the overlay has the key now");
}

#[gpui::test]
fn an_error_of_a_key_does_not_move_the_fields(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_page_error_place", cx);
    let fields = ["overlay-key-wiki", "PoE 1 league"];
    let places = |page: &mut TestPage<'_>| fields.map(|field| page.cx.debug_bounds(field));
    let before = places(&mut page);
    assert!(before.iter().all(Option::is_some));
    page.record("overlay-key-price", "ctrl-c");
    page.record("overlay-key-wiki", "ctrl-c");
    assert!(page.shows("Ctrl+C is used by the game. Pick another key."));
    assert_eq!(places(&mut page), before);
}

#[gpui::test]
fn the_check_of_a_key_gives_it_back_to_the_system(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_page_key_check", cx);
    page.record("overlay-key-wiki", "alt-q");
    assert_eq!(page.overlay.keys(), [""; 0], "no game has the keyboard");
}

#[gpui::test]
fn escape_and_another_control_end_the_recording(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_page_cancel", cx);
    let before = page.settings();
    page.record("overlay-key-wiki", "escape");
    page.cx.simulate_keystrokes("alt-q");
    page.click("overlay-key-wiki");
    page.click("overlay-text-0");
    page.cx.simulate_keystrokes("alt-q");
    assert_eq!(page.settings(), before);
}

#[gpui::test]
fn a_modifier_alone_does_not_end_the_recording(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_page_modifier", cx);
    page.click("overlay-key-wiki");
    page.cx.simulate_modifiers_change(Modifiers::alt());
    page.cx.simulate_modifiers_change(Modifiers::default());
    page.cx.simulate_keystrokes("space alt-q");
    assert_eq!(
        page.key(OverlayAction::OpenWiki),
        "Ctrl+Alt+W",
        "Space ended it"
    );
    page.click("overlay-key-wiki");
    page.cx.simulate_modifiers_change(Modifiers::alt());
    page.cx.simulate_keystrokes("alt-q");
    assert_eq!(page.key(OverlayAction::OpenWiki), "Alt+Q");
}

#[gpui::test]
fn the_switch_turns_the_overlay_off_and_follows_the_tray(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_page_switch", cx);
    page.click("overlay-enabled");
    assert!(!page.settings().enabled());
    page.change_elsewhere(|settings| settings.set_enabled(true));
    page.click("overlay-enabled");
    assert!(!page.settings().enabled(), "the page saw the change");
}

#[gpui::test]
fn a_failed_save_shows_the_error_and_a_later_save_works(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_page_save_fails", cx);
    page.block_settings_file();
    page.record("overlay-key-wiki", "alt-q");
    assert_eq!(page.key(OverlayAction::OpenWiki), "Ctrl+Alt+W");
    let error = |page: &TestPage<'_>| {
        page.page
            .read_with(page.cx, |page, _| page.save_error.clone())
    };
    let message = error(&page).unwrap_or_default();
    assert!(
        message.starts_with("Couldn't save your overlay settings."),
        "{message}"
    );

    page.unblock_settings_file();
    page.record("overlay-key-wiki", "alt-q");
    assert_eq!(page.key(OverlayAction::OpenWiki), "Alt+Q");
    assert_eq!(error(&page), None);
}

#[gpui::test]
fn the_page_asks_for_the_permission_until_the_user_gives_it(cx: &mut TestAppContext) {
    let site = Arc::new(LeagueSite { is_up: true });
    let deny = |overlay: &TestOverlay| overlay.input.permitted.set(false);
    let mut page = TestPage::open_with("overlay_page_permission", site, deny, cx);
    assert!(page.shows("overlay-permission"));
    assert_eq!(page.overlay.input.asked.get(), 0);
    page.click("overlay-page-permission");
    assert_eq!(page.overlay.input.asked.get(), 1);
    assert!(page.cx.opened_url().is_some());

    page.overlay.input.permitted.set(true);
    wait(SETTINGS_INTERVAL, page.cx);
    assert!(!page.shows("overlay-permission"));
}
