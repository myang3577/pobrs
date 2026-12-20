//! The tab bar that a window of a native tab group draws: one tab for each window of the group,
//! which activates or closes that window.

use gpui::{
    AnyWindowHandle, App, Entity, Modifiers, SystemWindowTab, SystemWindowTabController,
    TestAppContext, VisualTestContext, px, size,
};
use pob_core::Game;
use pob_desktop::{DesktopApp, SessionController, StartupBuild};
use pob_fixtures::DesktopFixture;
use pob_session::Sessions;

use crate::agents::notify_agent_change;
use crate::support::{init_app, new_fixture, offline, open_app_window, write_both_games};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const LONG_NAME: &str = "Righteous Fire Chieftain with the Pyre of the Ascended and Every Flask \
    of the League Start, for Mapping and for Pinnacle Bosses";

struct TabWindow {
    handle: AnyWindowHandle,
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    cx: &'static mut VisualTestContext,
}

impl TabWindow {
    fn open(cx: &mut TestAppContext) -> Self {
        let (app, session, visual) = open_app_window(Game::Poe1, StartupBuild::New, cx);
        let handle = visual.update(|window, _| window.window_handle());
        Self {
            handle,
            app,
            session,
            cx: VisualTestContext::from_window(handle, cx).into_mut(),
        }
    }

    fn title(&mut self) -> String {
        self.cx.window_title().unwrap_or_default()
    }

    /// The windows of `windows` whose tabs the tab bar of `self` shows.
    fn shown_tabs(&mut self, windows: &[AnyWindowHandle]) -> Result<Vec<AnyWindowHandle>, String> {
        self.cx.refresh().map_err(|error| error.to_string())?;
        Ok(windows
            .iter()
            .filter(|window| self.cx.debug_bounds(tab_selector(**window)).is_some())
            .copied()
            .collect())
    }

    fn click(&mut self, selector: &'static str) -> TestResult {
        self.cx.refresh()?;
        let bounds = self.cx.debug_bounds(selector).ok_or(selector)?;
        self.cx
            .simulate_click(bounds.center(), Modifiers::default());
        self.cx.run_until_parked();
        Ok(())
    }

    /// Whether the tab labeled `title` is selected, or `None` without such a tab.
    fn tab_selected(&mut self, title: &str) -> Result<Option<bool>, String> {
        self.cx.refresh().map_err(|error| error.to_string())?;
        let tree = self.cx.update(|window, _| window.debug_a11y_tree_json());
        let label = format!("\"label\": \"{title}\"");
        Ok(tree
            .unwrap_or_default()
            .split("\"aria\": {")
            .map(|node| node.split('}').next().unwrap_or_default())
            .find(|node| node.contains("\"role\": \"Tab\"") && node.contains(&label))
            .map(|node| node.contains("\"selected\": true")))
    }
}

/// The debug selector of the tab of `window`, or of its close button with `part` `-close`.
fn tab_selector_part(window: AnyWindowHandle, part: &str) -> &'static str {
    format!("window-tab-{}{part}", window.window_id().as_u64()).leak()
}

fn tab_selector(window: AnyWindowHandle) -> &'static str {
    tab_selector_part(window, "")
}

/// The app with three windows, and the fixture that holds its data.
fn open_three(
    label: &str,
    cx: &mut TestAppContext,
) -> Option<(DesktopFixture, Sessions, [TabWindow; 3])> {
    let fixture = new_fixture(label)?;
    let sessions = init_app(&fixture, write_both_games(&fixture), offline(), cx);
    let windows = std::array::from_fn(|_| TabWindow::open(cx));
    Some((fixture, sessions, windows))
}

/// Records `windows` as one tab group, as GPUI does for a native tab group of macOS. The GPUI
/// test platform has no native tab groups.
fn group(windows: &mut [&mut TabWindow], cx: &mut TestAppContext) {
    let tabs: Vec<_> = windows
        .iter_mut()
        .map(|window| SystemWindowTab::new(window.title().into(), window.handle))
        .collect();
    cx.update(|cx| SystemWindowTabController::sync_tab_group(cx, tabs));
    cx.run_until_parked();
}

#[gpui::test]
fn the_tab_bar_shows_one_tab_per_window_of_the_group(cx: &mut TestAppContext) {
    let Some((_fixture, _, [mut first, mut second, mut third])) = open_three("tab_bar_group", cx)
    else {
        return;
    };
    let all = [first.handle, second.handle, third.handle];
    for window in [&mut first, &mut second, &mut third] {
        assert_eq!(window.shown_tabs(&all), Ok(Vec::new()), "a lone window");
    }

    group(&mut [&mut first, &mut second], cx);
    let grouped = vec![first.handle, second.handle];
    assert_eq!(first.shown_tabs(&all), Ok(grouped.clone()));
    assert_eq!(second.shown_tabs(&all), Ok(grouped));
    assert_eq!(third.shown_tabs(&all), Ok(Vec::new()));

    // Each window selects its own tab.
    for window in [&mut first, &mut second] {
        window.cx.simulate_accessibility_activation();
    }
    assert_eq!(
        first.tab_selected("New Marauder build · w1"),
        Ok(Some(true))
    );
    assert_eq!(
        first.tab_selected("New Marauder build · w2"),
        Ok(Some(false))
    );
    assert_eq!(
        second.tab_selected("New Marauder build · w1"),
        Ok(Some(false))
    );
    assert_eq!(
        second.tab_selected("New Marauder build · w2"),
        Ok(Some(true))
    );
}

#[gpui::test]
fn clicking_a_tab_activates_its_window(cx: &mut TestAppContext) {
    let Some((_fixture, _, [mut first, mut second, mut third])) = open_three("tab_bar_click", cx)
    else {
        return;
    };
    group(&mut [&mut first, &mut second, &mut third], cx);
    first.cx.update(|window, _| window.activate_window());
    for target in [&second, &third] {
        let result = first.click(tab_selector(target.handle));
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(cx.read(App::active_window), Some(target.handle));
    }
}

#[gpui::test]
fn the_close_button_closes_only_its_window_and_asks_when_unsaved(cx: &mut TestAppContext) {
    let Some((_fixture, sessions, [mut first, mut second, mut third])) =
        open_three("tab_bar_close", cx)
    else {
        return;
    };
    group(&mut [&mut first, &mut second, &mut third], cx);

    let result = first.click(tab_selector_part(second.handle, "-close"));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(cx.windows(), [first.handle, third.handle]);
    let ids: Vec<_> = sessions.list().iter().map(|e| e.id.to_string()).collect();
    assert_eq!(ids, ["w1", "w3"]);

    third.session.update(third.cx, |session, cx| {
        session.run_edit(|session| session.update_notes("Unsaved".to_owned()), cx);
    });
    third.cx.run_until_parked();
    first.cx.update(|window, _| window.activate_window());
    let result = first.click(tab_selector_part(third.handle, "-close"));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        cx.windows(),
        [first.handle, third.handle],
        "an unsaved window stays"
    );
    assert_eq!(cx.read(App::active_window), Some(third.handle));
    let asks = third
        .app
        .read_with(third.cx, |app, _| app.is_unsaved_prompt_open());
    assert!(asks, "the unsaved window asks");
}

#[gpui::test]
fn tab_labels_follow_the_window_titles(cx: &mut TestAppContext) {
    let Some((_fixture, sessions, [mut first, mut second, _])) = open_three("tab_bar_titles", cx)
    else {
        return;
    };
    group(&mut [&mut first, &mut second], cx);
    first.cx.simulate_accessibility_activation();
    assert_eq!(
        first.tab_selected("New Marauder build · w2"),
        Ok(Some(false))
    );

    let renamed = (|| -> TestResult {
        let session = sessions.get(&"w2".parse()?).ok_or("no session w2")?;
        session.save_build("Second Build")?;
        notify_agent_change(&session, "save_build");
        Ok(())
    })();
    assert!(renamed.is_ok(), "{renamed:?}");
    cx.run_until_parked();
    assert_eq!(second.title(), "Second Build · w2");
    assert_eq!(first.tab_selected("Second Build · w2"), Ok(Some(false)));
    assert_eq!(first.tab_selected("New Marauder build · w2"), Ok(None));
}

#[gpui::test]
fn a_long_tab_label_keeps_its_close_button_in_the_tab(cx: &mut TestAppContext) {
    let Some((_fixture, sessions, [mut first, mut second, _])) = open_three("tab_bar_long", cx)
    else {
        return;
    };
    let renamed = (|| -> TestResult {
        let session = sessions.get(&"w2".parse()?).ok_or("no session w2")?;
        session.save_build(LONG_NAME)?;
        notify_agent_change(&session, "save_build");
        Ok(())
    })();
    assert!(renamed.is_ok(), "{renamed:?}");
    cx.run_until_parked();
    assert_eq!(
        second.title(),
        format!("{LONG_NAME} · w2"),
        "the full title"
    );
    group(&mut [&mut first, &mut second], cx);
    first.cx.simulate_resize(size(px(480.), px(600.)));

    let fits = (|| -> TestResult {
        first.cx.refresh()?;
        let selector = tab_selector(second.handle);
        let tab = first.cx.debug_bounds(selector).ok_or(selector)?;
        let selector = tab_selector_part(second.handle, "-close");
        let close = first.cx.debug_bounds(selector).ok_or(selector)?;
        assert!(
            tab.right() <= px(480.),
            "the tab {tab:?} ends in the window"
        );
        assert!(
            close.left() >= tab.left() && close.right() <= tab.right(),
            "the close button {close:?} is in the tab {tab:?}"
        );
        Ok(())
    })();
    assert!(fits.is_ok(), "{fits:?}");
}
