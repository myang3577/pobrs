mod drafts;
mod imports;
mod layout;
#[path = "../../../../tests/support/mod.rs"]
mod support;

use gpui::{
    Bounds, ClipboardItem, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, px, size,
};
use pob_core::{Game, build_xml::PartyBox};
use pob_fixtures::DesktopFixture;
use pob_workbench::views::party_view::PartyView;

use super::PartyTab;
use crate::{DesktopApp, TabId, WorkbenchStore};
use support::{open_shell, write_both_games};

struct PartyTest<'a> {
    app: Entity<DesktopApp>,
    tab: Entity<PartyTab>,
    store: Entity<WorkbenchStore>,
    cx: &'a mut VisualTestContext,
    fixture: DesktopFixture,
}

impl<'a> PartyTest<'a> {
    fn open(name: &str, cx: &'a mut TestAppContext) -> Option<Self> {
        let fixture = DesktopFixture::new(name);
        assert!(fixture.is_ok(), "create the {name} build fixture");
        let fixture = fixture.ok()?;
        let (app, store, cx) = open_shell(&fixture, write_both_games(&fixture), cx);
        cx.simulate_resize(size(px(1300.), px(900.)));
        store.update(cx, |store, cx| store.new_build(Game::Poe1, cx));
        cx.run_until_parked();
        let shortcut = if cfg!(target_os = "macos") {
            "cmd-7"
        } else {
            "ctrl-7"
        };
        cx.simulate_keystrokes(shortcut);
        cx.run_until_parked();
        assert_eq!(
            app.read_with(cx, |app, _| app.active_tab()),
            Some(TabId::Party)
        );
        let tab = app.read_with(cx, |app, _| app.party_tab().clone());
        Some(Self {
            app,
            tab,
            store,
            cx,
            fixture,
        })
    }

    fn bounds(&mut self, selector: &'static str) -> Option<Bounds<Pixels>> {
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} is visible");
        bounds
    }

    fn click(&mut self, selector: &'static str) {
        if let Some(bounds) = self.bounds(selector) {
            self.cx
                .simulate_click(bounds.center(), Modifiers::default());
            self.cx.run_until_parked();
        }
    }

    fn paste(&mut self, text: &str) {
        self.cx
            .write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        self.cx.simulate_keystrokes("secondary-v");
        self.cx.run_until_parked();
    }

    fn view(&mut self) -> Option<PartyView> {
        let party = self.store.read_with(self.cx, |store, _| {
            store.build().map(|build| build.party.clone())
        });
        assert!(party.is_some(), "the fixture has a Party view");
        party
    }

    fn text(&mut self, name: PartyBox) -> String {
        self.view()
            .and_then(|party| {
                party
                    .boxes
                    .into_iter()
                    .find(|view| view.name == name.xml_name())
            })
            .map_or_else(String::new, |view| view.text)
    }
}
