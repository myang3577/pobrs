//! GPUI interaction tests of the Configuration tab: the options, the search and Show All, the
//! custom modifiers, and the Mod Browser.

mod a11y;
mod catalog;
mod custom_mods;
#[path = "../support/keys.rs"]
mod keys;
mod mod_browser;
#[path = "../support/mod.rs"]
mod support;
#[path = "../support/text.rs"]
mod text;

use gpui::{Bounds, Entity, Focusable, Modifiers, Pixels, TestAppContext, VisualTestContext};
use pob_build::ImportTarget;
use pob_desktop::tabs::config::ConfigTab;
use pob_desktop::{DesktopApp, SessionController, TabId};
use pob_fixtures::DesktopFixture;

use support::{open_shell, write_both_games};

const CONFIG_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;

/// The shell on the Configuration tab of a calculated build.
struct Config<'a> {
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    cx: &'a mut VisualTestContext,
}

impl Config<'_> {
    fn bounds(&mut self, selector: &str) -> Option<Bounds<Pixels>> {
        let selector: &'static str = Box::leak(selector.to_owned().into_boxed_str());
        self.cx.debug_bounds(selector)
    }

    fn click(&mut self, selector: &str) {
        let bounds = self.bounds(selector);
        assert!(bounds.is_some(), "{selector} should be painted");
        if let Some(bounds) = bounds {
            self.cx
                .simulate_click(bounds.center(), Modifiers::default());
            self.cx.run_until_parked();
        }
    }

    fn hover(&mut self, selector: &str) {
        let bounds = self.bounds(selector);
        assert!(bounds.is_some(), "{selector} should be painted");
        if let Some(bounds) = bounds {
            self.cx
                .simulate_mouse_move(bounds.center(), None, Modifiers::default());
            self.cx.run_until_parked();
        }
    }

    /// Lets the debounced stat change calculate.
    fn settle(&mut self) {
        self.cx
            .executor()
            .advance_clock(std::time::Duration::from_millis(100));
        self.cx.run_until_parked();
    }

    /// Replaces the text of the focused field.
    fn type_text(&mut self, text: &str) {
        text::replace_text(self.cx, text);
    }

    /// Shows `tab` of the shell.
    fn show(&mut self, tab: TabId) {
        self.app.update(self.cx, |app, cx| app.select_tab(tab, cx));
        self.cx.run_until_parked();
    }

    fn tab(&mut self) -> Entity<ConfigTab> {
        self.app
            .read_with(self.cx, |app, _| app.config_tab().clone())
    }

    fn search(&mut self, text: &str) {
        let search = self.tab().read_with(self.cx, |tab, _| tab.search().clone());
        let handle = search.read_with(self.cx, Focusable::focus_handle);
        self.cx.update(|window, cx| window.focus(&handle, cx));
        self.type_text(text);
    }

    /// The saved value of the config input `name`.
    fn saved(&mut self, name: &str) -> Option<String> {
        self.session.read_with(self.cx, |session, _| {
            session.build().and_then(|build| {
                build
                    .config
                    .iter()
                    .find(|input| input.name == name)
                    .map(|input| input.value.clone())
            })
        })
    }

    fn shows(&mut self, selector: &str) -> bool {
        self.bounds(selector).is_some()
    }
}

/// A shell with a calculated build, on the Configuration tab.
fn open_config<'a>(fixture: &DesktopFixture, cx: &'a mut TestAppContext) -> Config<'a> {
    let data_dir = write_both_games(fixture);
    let (app, session, visual) = open_shell(fixture, data_dir, cx);
    session.update(visual, |session, cx| {
        session.import_build(CONFIG_XML.to_owned(), ImportTarget::New, None, cx);
    });
    visual.run_until_parked();
    app.update(visual, |app, cx| app.select_tab(TabId::Configuration, cx));
    visual.run_until_parked();
    Config {
        app,
        session,
        cx: visual,
    }
}
