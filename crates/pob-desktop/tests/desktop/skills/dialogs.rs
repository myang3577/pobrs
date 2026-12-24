//! The dialogs that the menus of the page open, and the fields that a group or a gem shows only
//! when it needs them.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_build::{PatchField, SkillGroupUpdate};
use pob_desktop::{DesktopApp, SessionController};
use pob_session::views::skill_views::SkillGroupView;

use super::fixture::click_selector;
use super::{choose_more, open_skills_tab, show_poe2, shows, skills_menu};
use crate::support::menu::choose;

/// Adds a group and picks its first gem with the keys of `search`.
fn add_group(search: &str, visual: &mut VisualTestContext) {
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    visual.simulate_keystrokes(search);
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    let _ = visual.refresh();
}

fn first_group<T>(
    session: &Entity<SessionController>,
    visual: &VisualTestContext,
    read: impl FnOnce(&SkillGroupView) -> T,
) -> Option<T> {
    session.read_with(visual, |session, _| {
        session.build()?.skills.first().map(read)
    })
}

fn set_slot(
    session: &Entity<SessionController>,
    group: usize,
    slot: &str,
    visual: &mut VisualTestContext,
) {
    let patch = SkillGroupUpdate {
        slot: PatchField::Set(slot.to_owned()),
        ..SkillGroupUpdate::default()
    };
    session.update(visual, |session, cx| {
        session.update_skill_group(group, patch, cx);
    });
    visual.run_until_parked();
}

fn has_modal(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> bool {
    app.read_with(visual, DesktopApp::has_open_modal)
}

#[gpui::test]
fn the_rename_dialog_sets_and_clears_the_name(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_rename", cx) else {
        return;
    };
    add_group("a r c", visual);
    let name = |visual: &VisualTestContext| {
        first_group(&session, visual, |group| group.label.clone()).flatten()
    };

    choose_more(&app, "Rename...", visual);
    visual.simulate_keystrokes("B o s s escape");
    visual.run_until_parked();
    assert!(!has_modal(&app, visual));
    assert_eq!(name(visual), None, "Escape changes nothing");

    choose_more(&app, "Rename...", visual);
    visual.simulate_keystrokes("B o s s enter");
    visual.run_until_parked();
    assert!(!has_modal(&app, visual));
    assert_eq!(name(visual).as_deref(), Some("Boss"));

    choose_more(&app, "Rename...", visual);
    visual.simulate_keystrokes("secondary-a backspace enter");
    visual.run_until_parked();
    assert_eq!(name(visual), None);
}

#[gpui::test]
fn the_count_shows_only_when_it_is_not_one(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_count", cx) else {
        return;
    };
    add_group("a r c", visual);
    assert!(!shows("skills-gem-count-0", visual));

    let set_count = |keys: &str, visual: &mut VisualTestContext| {
        let menu = skills_menu(&app, visual, |tab, cx| tab.gem_menu(0, cx));
        assert!(choose(&menu, "Set count...", visual));
        let _ = visual.refresh();
        visual.run_until_parked();
        visual.simulate_keystrokes("secondary-a");
        visual.simulate_keystrokes(keys);
        visual.run_until_parked();
    };
    let count = |visual: &VisualTestContext| {
        first_group(&session, visual, |group| group.gems[0].count.get())
    };
    set_count("3 enter", visual);
    assert!(!has_modal(&app, visual));
    assert_eq!(count(visual), Some(3.0));
    assert!(shows("skills-gem-count-0", visual));

    set_count("1 enter", visual);
    assert_eq!(count(visual), Some(1.0));
    assert!(!shows("skills-gem-count-0", visual));
}

#[gpui::test]
fn the_imbued_dialog_picks_replaces_and_removes_the_support(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_imbued", cx) else {
        return;
    };
    let imbued = |visual: &VisualTestContext| {
        first_group(&session, visual, |group| group.imbued_support.clone()).flatten()
    };
    let open = |visual: &mut VisualTestContext| choose_more(&app, "Imbued support...", visual);
    add_group("a r c", visual);
    open(visual);
    assert!(
        shows("skills-imbued-blocked", visual),
        "a group without an item cannot have an imbued support"
    );
    visual.simulate_keystrokes("escape");
    set_slot(&session, 0, "Body Armour", visual);

    open(visual);
    click_selector("imbued-option-row-0", visual);
    assert!(!has_modal(&app, visual));
    assert_eq!(
        imbued(visual).as_deref(),
        Some("Controlled Destruction Support")
    );

    // Up and Down move in the list, and Enter picks the highlighted row.
    open(visual);
    visual.simulate_keystrokes("down down down up enter");
    visual.run_until_parked();
    assert_eq!(imbued(visual).as_deref(), Some("Spell Echo Support"));

    open(visual);
    visual.simulate_keystrokes("w i l d enter");
    visual.run_until_parked();
    assert_eq!(imbued(visual).as_deref(), Some("Wildfire Support"));

    // An item can have one imbued support.
    add_group("f i r e b", visual);
    set_slot(&session, 1, "Body Armour", visual);
    open(visual);
    assert!(shows("skills-imbued-blocked", visual));
    visual.simulate_keystrokes("escape");

    click_selector("socket-group-row-0", visual);
    open(visual);
    click_selector("skills-imbued-remove", visual);
    assert_eq!(imbued(visual), None);
}

#[gpui::test]
fn a_poe2_support_has_no_numbers_and_the_menu_sets_the_weapon_sets(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_poe2_fields", cx) else {
        return;
    };
    add_group("a r c", visual);
    click_selector("gem-select-slot-1", visual);
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(shows("skills-gem-level-1", visual) && shows("skills-gem-quality-1", visual));

    show_poe2(&app, &session, visual);
    add_group("a r c", visual);
    click_selector("gem-select-slot-1", visual);
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(shows("skills-gem-level-0", visual) && shows("skills-gem-quality-0", visual));
    assert!(shows("skills-gem-remove-1", visual), "the support shows");
    assert!(!shows("skills-gem-level-1", visual) && !shows("skills-gem-quality-1", visual));

    let sets = |visual: &VisualTestContext| {
        first_group(&session, visual, |group| {
            group
                .weapon_sets
                .map(|sets| (sets.sets.set1, sets.sets.set2))
        })
        .flatten()
    };
    assert_eq!(sets(visual), Some((true, true)));
    choose_more(&app, "Weapon sets...", visual);
    click_selector("skills-weapon-set-2", visual);
    assert_eq!(sets(visual), Some((true, false)));
}

#[gpui::test]
fn the_list_of_skill_sets_shows_from_two_sets(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_sets_list", cx) else {
        return;
    };
    add_group("a r c", visual);
    assert!(!shows("skills-skill-set", visual));
    choose_more(&app, "New skill set", visual);
    let sets = session.read_with(visual, |session, _| {
        session.build().map(|build| {
            let sets = &build.sets;
            (sets.skill_sets.len(), build.skills.len())
        })
    });
    assert_eq!(sets, Some((2, 0)), "the new set shows, and it is empty");
    assert!(shows("skills-skill-set", visual));
}

#[gpui::test]
fn the_menu_opens_the_skill_set_manager(cx: &mut TestAppContext) {
    let Some((_fixture, app, _session, visual)) = open_skills_tab("skills_sets_manager", cx) else {
        return;
    };
    add_group("a r c", visual);
    choose_more(&app, "Manage skill sets...", visual);
    let selector = app.read_with(visual, |app, cx| {
        app.skills_tab().read(cx).skill_set_selector().clone()
    });
    assert!(selector.read_with(visual, |selector, _| selector.is_manager_open()));
}
