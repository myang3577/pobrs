//! The context menus of a socket group and of a gem, and the "..." menu of the selected group.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_desktop::tabs::skills::SkillsTab;
use pob_desktop::{DesktopApp, SessionController};
use rubigo::MenuItem;

use super::fixture::click_selector;
use super::{open_skills_tab, show_poe2, skills_menu};
use crate::support::menu::{choose, labels};

/// Adds a socket group with Arc.
fn add_arc_group(visual: &mut VisualTestContext) {
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    visual.simulate_keystrokes("a r c enter");
    visual.run_until_parked();
}

#[gpui::test]
fn the_more_menu_has_the_commands_of_the_game(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_more_menu", cx) else {
        return;
    };
    add_arc_group(visual);
    let menu = skills_menu(&app, visual, SkillsTab::more_menu);
    let common = [
        "|",
        "Gem options...",
        "New skill set",
        "Manage skill sets...",
        "|",
        "Delete",
    ];
    // The group has no item, so the menu has no "Optimize sockets".
    assert_eq!(
        labels(&menu),
        [["Rename...", "Imbued support..."].as_slice(), &common].concat()
    );

    show_poe2(&app, &session, visual);
    add_arc_group(visual);
    let menu = skills_menu(&app, visual, SkillsTab::more_menu);
    assert_eq!(
        labels(&menu),
        [["Rename...", "Weapon sets..."].as_slice(), &common].concat()
    );
}

/// `(enabled, include in Full DPS, gem count)` of each group, and the main group.
fn groups(
    session: &Entity<SessionController>,
    visual: &VisualTestContext,
) -> (Vec<(bool, bool, usize)>, u32) {
    session.read_with(visual, |s, _| {
        s.build().map_or_default(|b| {
            let groups = b.skills.iter();
            let groups = groups.map(|g| (g.enabled, g.include_in_full_dps, g.gems.len()));
            (groups.collect(), b.main_socket_group)
        })
    })
}

#[gpui::test]
fn the_group_menu_toggles_copies_duplicates_and_deletes(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_group_menu", cx) else {
        return;
    };
    add_arc_group(visual);
    add_arc_group(visual);
    let menu = skills_menu(&app, visual, |tab, cx| tab.group_menu(0, cx));
    assert_eq!(
        labels(&menu),
        [
            "Set as main skill",
            "|",
            "Enabled",
            "Include in Full DPS",
            "|",
            "Copy",
            "Duplicate",
            "|",
            "Delete"
        ]
    );
    let (before, main) = groups(&session, visual);
    let checks: Vec<_> = menu.iter().map(MenuItem::check_state).collect();
    assert_eq!(checks[0], Some(main == 1));
    assert_eq!(checks[2], Some(before[0].0));
    assert!(menu[8].is_danger());

    assert!(choose(&menu, "Set as main skill", visual));
    assert_eq!(groups(&session, visual).1, 1);
    assert!(choose(&menu, "Enabled", visual));
    assert!(choose(&menu, "Include in Full DPS", visual));
    let (after, _) = groups(&session, visual);
    assert_eq!(after[0].0, !before[0].0);
    assert_eq!(after[0].1, !before[0].1);

    assert!(choose(&menu, "Copy", visual));
    let copied = visual.read_from_clipboard().and_then(|item| item.text());
    assert!(copied.is_some_and(|text| text.contains("Arc")));

    assert!(choose(&menu, "Duplicate", visual));
    let (duplicated, _) = groups(&session, visual);
    assert_eq!(duplicated.len(), 3);
    assert_eq!(duplicated[2].2, 1);

    // A group with gems asks before it is deleted.
    assert!(choose(&menu, "Delete", visual));
    assert!(app.read_with(visual, DesktopApp::has_open_modal));
}

#[gpui::test]
fn the_gem_menu_toggles_copies_opens_the_wiki_and_removes(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_gem_menu", cx) else {
        return;
    };
    add_arc_group(visual);
    let menu = skills_menu(&app, visual, |tab, cx| tab.gem_menu(0, cx));
    assert_eq!(
        labels(&menu),
        [
            "Enabled",
            "|",
            "Choose gem...",
            "Set count...",
            "|",
            "Copy",
            "|",
            "Open wiki page",
            "|",
            "Remove"
        ]
    );
    assert_eq!(menu[0].check_state(), Some(true));
    assert_eq!(
        labels(&skills_menu(&app, visual, |tab, cx| tab.gem_menu(1, cx))),
        ["Choose gem..."]
    );

    assert!(choose(&menu, "Enabled", visual));
    let gem_enabled = |visual: &VisualTestContext| {
        session.read_with(visual, |s, _| {
            s.build()
                .and_then(|b| b.skills.first()?.gems.first().map(|g| g.enabled))
        })
    };
    assert_eq!(gem_enabled(visual), Some(false));

    assert!(choose(&menu, "Copy", visual));
    let copied = visual.read_from_clipboard().and_then(|item| item.text());
    assert!(copied.is_some_and(|text| text.starts_with("Arc ")));

    assert!(choose(&menu, "Open wiki page", visual));
    assert_eq!(
        visual.opened_url().as_deref(),
        Some("https://www.poewiki.net/wiki/Arc")
    );

    assert!(choose(&menu, "Remove", visual));
    assert_eq!(groups(&session, visual).0[0].2, 0);
}
