//! Interaction tests of the Compare tab through the shell, and the setup that the tests of each
//! view share.

mod builds;
mod calcs;
mod config;
mod items;
mod power;
mod skills;
mod summary;
mod tree;

use gpui::{
    Bounds, ClipboardItem, Entity, FocusHandle, Focusable, Modifiers, Pixels, TestAppContext,
    VisualTestContext,
};
use pob_fixtures::DesktopFixture;

use super::{CompareSubView, CompareTab, ComparedBuilds};
use crate::tabs::test_shell::{TestShell, open_test_shell};
use crate::{DesktopApp, SessionController, TabId};

/// A level 42 `PoE` 1 Marauder with the class start only.
pub(super) const OTHER_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="42" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;

/// The shell with game data, a build, and the Compare tab open.
pub(super) struct CompareTest<'a> {
    pub(super) app: Entity<DesktopApp>,
    pub(super) tab: Entity<CompareTab>,
    pub(super) session: Entity<SessionController>,
    pub(super) cx: &'a mut VisualTestContext,
    pub(super) fixture: DesktopFixture,
}

impl<'a> CompareTest<'a> {
    /// Opens the shell on the Compare tab, with `xml` imported as a new build when given.
    pub(super) fn open(name: &str, xml: Option<&str>, cx: &'a mut TestAppContext) -> Option<Self> {
        let TestShell {
            fixture,
            app,
            session,
            cx,
        } = open_test_shell(name, (1500., 950.), cx)?;
        if let Some(xml) = xml {
            session.update(cx, |session, cx| {
                session.import_build(xml.to_owned(), pob_build::ImportTarget::New, None, cx);
            });
            cx.run_until_parked();
        }
        app.update(cx, |app, cx| app.select_tab(TabId::Compare, cx));
        cx.run_until_parked();
        assert_eq!(
            app.read_with(cx, |app, _| app.active_tab()),
            Some(TabId::Compare)
        );
        let tab = app.read_with(cx, |app, _| app.compare_tab().clone());
        Some(Self {
            app,
            tab,
            session,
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
            model.run(move |session| session.add_compared_build(&xml, &label), cx);
        });
        self.cx.run_until_parked();
    }

    /// The position of the shown build in the compared builds.
    pub(super) fn shown_index(&mut self) -> usize {
        let model = self.model();
        let index = model.read_with(self.cx, |model, _| model.active());
        assert!(index.is_some(), "a compared build shows");
        index.unwrap_or_default()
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

    /// Right-clicks the start of the element with the debug selector `selector`, then presses
    /// `keys` in its menu.
    pub(super) fn choose_in_menu(&mut self, selector: &str, keys: &str) {
        let bounds = self.bounds(selector);
        assert!(bounds.is_some(), "{selector} shows");
        if let Some(bounds) = bounds {
            let at = gpui::point(bounds.left() + gpui::px(8.), bounds.center().y);
            self.cx
                .simulate_mouse_down(at, gpui::MouseButton::Right, Modifiers::none());
        }
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    /// Moves the focus to `handle`, an element that the keyboard reaches.
    pub(super) fn focus(&mut self, handle: Option<FocusHandle>) {
        assert!(handle.is_some(), "the element takes the focus");
        if let Some(handle) = handle {
            self.cx.update(|window, cx| window.focus(&handle, cx));
            self.settle();
        }
    }

    /// Moves the focus to the next element that the keyboard reaches, as Tab does.
    pub(super) fn tab(&mut self) {
        self.cx.simulate_keystrokes("tab");
        self.settle();
    }

    /// Moves the focus from the focused element to the shell.
    pub(super) fn blur(&mut self) {
        let shell = self.app.read_with(self.cx, Focusable::focus_handle);
        self.cx.update(|window, cx| window.focus(&shell, cx));
        self.settle();
    }

    /// Whether `handle` has the focus.
    pub(super) fn is_focused(&mut self, handle: Option<&FocusHandle>) -> bool {
        self.cx
            .update(|window, _| handle.is_some_and(|handle| handle.is_focused(window)))
    }

    /// Draws the window again after the focus changed, so that the focus listeners run.
    fn settle(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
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
