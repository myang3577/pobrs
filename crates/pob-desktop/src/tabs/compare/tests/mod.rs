//! Interaction tests of the Compare tab through the shell, and the setup that the tests of each
//! view share.

mod builds;
mod calcs;
mod config;
mod items;
mod skills;
mod summary;
mod tree;

use gpui::{Bounds, ClipboardItem, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext};
use pob_fixtures::DesktopFixture;

use super::{CompareSubView, CompareTab, ComparedBuilds};
use crate::sidebar::SidebarEvent;
use crate::tabs::test_shell::{TestShell, open_test_shell};
use crate::{DesktopApp, TabId, WorkbenchStore};

/// A level 42 `PoE` 1 Marauder with the class start only.
pub(super) const OTHER_XML: &str = r#"<PathOfBuilding><Build level="42" className="Marauder"/><Tree activeSpec="1"><Spec classId="1" nodes=""/></Tree></PathOfBuilding>"#;

/// The shell with game data, a build, and the Compare tab open.
pub(super) struct CompareTest<'a> {
    pub(super) app: Entity<DesktopApp>,
    pub(super) tab: Entity<CompareTab>,
    pub(super) store: Entity<WorkbenchStore>,
    pub(super) cx: &'a mut VisualTestContext,
    pub(super) fixture: DesktopFixture,
}

impl<'a> CompareTest<'a> {
    /// Opens the shell on the Compare tab, with `xml` imported as a new build when given.
    pub(super) fn open(name: &str, xml: Option<&str>, cx: &'a mut TestAppContext) -> Option<Self> {
        let TestShell {
            fixture,
            app,
            store,
            cx,
        } = open_test_shell(name, (1500., 950.), cx)?;
        if let Some(xml) = xml {
            store.update(cx, |store, cx| {
                store.import_build(xml.to_owned(), pob_app::ImportTarget::New, None, cx);
            });
            cx.run_until_parked();
        }
        let sidebar = app.read_with(cx, |app, _| app.sidebar().clone());
        sidebar.update(cx, |_, cx| cx.emit(SidebarEvent::SelectTab(TabId::Compare)));
        cx.run_until_parked();
        assert_eq!(
            app.read_with(cx, |app, _| app.active_tab()),
            Some(TabId::Compare)
        );
        let tab = app.read_with(cx, |app, _| app.compare_tab().clone());
        Some(Self {
            app,
            tab,
            store,
            cx,
            fixture,
        })
    }

    /// The compared builds of the tab.
    pub(super) fn model(&mut self) -> Entity<ComparedBuilds> {
        self.tab.read_with(self.cx, |tab, _| tab.model().clone())
    }

    /// Adds `xml` to the compared builds with the name `label`, and shows it.
    pub(super) fn compare(&mut self, xml: &str, label: &str) {
        let (xml, label) = (xml.to_owned(), label.to_owned());
        let model = self.model();
        model.update(self.cx, |model, cx| {
            model.run(move |wb| wb.add_compared_build(&xml, &label), cx);
        });
        self.cx.run_until_parked();
    }

    /// Shows a view of the tab, as its button does.
    pub(super) fn show(&mut self, view: CompareSubView) {
        self.tab.update(self.cx, |tab, cx| tab.show(view, cx));
        self.cx.run_until_parked();
    }

    /// The bounds of the element with the debug selector `selector`.
    pub(super) fn bounds(&mut self, selector: &str) -> Option<Bounds<Pixels>> {
        let selector: &'static str = Box::leak(selector.to_owned().into_boxed_str());
        let bounds = self.cx.debug_bounds(selector);
        assert!(bounds.is_some(), "{selector} is visible");
        bounds
    }

    /// Whether the element with the debug selector `selector` shows.
    pub(super) fn shows(&mut self, selector: &str) -> bool {
        let selector: &'static str = Box::leak(selector.to_owned().into_boxed_str());
        self.cx.debug_bounds(selector).is_some()
    }

    /// Clicks the element with the debug selector `selector`.
    pub(super) fn click(&mut self, selector: &str) {
        if let Some(bounds) = self.bounds(selector) {
            self.cx
                .simulate_click(bounds.center(), Modifiers::default());
            self.cx.run_until_parked();
        }
    }

    /// Replaces the text of the focused field with `text`.
    pub(super) fn type_text(&mut self, text: &str) {
        self.cx.simulate_keystrokes("secondary-a");
        self.cx
            .write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        self.cx.simulate_keystrokes("secondary-v");
        self.cx.run_until_parked();
    }
}
