//! The list "Compare with": the pinned build, "Add a build", and the choice and the removal of a
//! build.

use gpui::{Entity, TestAppContext, px, size};
use rubigo::{Select, SelectEvent};

use super::{CompareTest, OTHER_XML};
use crate::TabId;
use crate::sidebar::SidebarPanel;
use crate::tabs::compare::CompareSubView;
use crate::tabs::compare::builds::{AddComparedBuild, CompareWithPinnedBuild};

impl CompareTest<'_> {
    fn labels(&mut self) -> Vec<String> {
        let model = self.model();
        model.read_with(self.cx, |model, _| {
            model
                .rows()
                .iter()
                .filter(|row| !row.is_pinned)
                .map(|row| row.label.clone())
                .collect()
        })
    }

    /// The name of the build that shows beside the active build.
    fn shown_label(&mut self) -> Option<String> {
        let model = self.model();
        model.read_with(self.cx, |model, _| model.active_label().map(str::to_owned))
    }

    /// The position of the build `label` in the list.
    fn position(&mut self, label: &str) -> usize {
        let model = self.model();
        let position = model.read_with(self.cx, |model, _| {
            model.rows().iter().position(|row| row.label == label)
        });
        assert!(position.is_some(), "{label} is in the list");
        position.unwrap_or_default()
    }

    fn choose(&mut self, label: &str) {
        let position = self.position(label);
        self.click(&format!("compare-build-{position}"));
    }

    fn remove(&mut self, label: &str) {
        let position = self.position(label);
        self.click(&format!("compare-remove-{position}"));
    }

    /// The level of the build that shows beside the active build.
    fn shown_level(&mut self) -> Option<u32> {
        let model = self.model();
        model.read_with(self.cx, |model, _| Some(model.active_row()?.summary.level))
    }

    /// Changes the level of the active build.
    fn set_level(&mut self, level: u32) {
        self.session.update(self.cx, |session, cx| {
            session.run_edit(
                move |session| session.set_build_header(Some(level), None),
                cx,
            );
        });
        self.cx.run_until_parked();
    }

    fn import_open(&mut self) -> bool {
        self.tab.read_with(self.cx, |tab, _| tab.is_import_open())
    }

    /// Imports `code` through "Add a build" with the name `name`.
    fn import_code(&mut self, code: &str, name: &str) {
        self.click("compare-import");
        assert!(self.import_open());
        self.click("compare-import-code");
        self.type_text(code);
        if !name.is_empty() {
            self.click("compare-import-name");
            self.type_text(name);
        }
        self.click("compare-import-submit");
    }

    /// Opens the saved builds of the dialog.
    fn open_folder_list(&mut self) {
        self.click("compare-import");
        self.click("compare-import-folder");
        assert!(self.shows("compare-folder-search"));
    }
}

#[gpui::test]
fn imports_builds_from_a_code_shows_the_chosen_one_and_removes_them(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_import", None, cx) else {
        return;
    };
    assert_eq!(test.shown_label().as_deref(), Some("Before your changes"));

    test.import_code(OTHER_XML, "Rival");
    assert!(!test.import_open());
    assert_eq!(test.labels(), ["Rival"]);
    assert_eq!(test.shown_label().as_deref(), Some("Rival"));
    assert!(
        test.shows("compare-tree-set"),
        "the sets of the compared build show"
    );

    test.import_code(OTHER_XML, "");
    assert_eq!(test.labels(), ["Rival", "Imported build"]);
    assert_eq!(test.shown_label().as_deref(), Some("Imported build"));

    test.choose("Rival");
    assert_eq!(test.shown_label().as_deref(), Some("Rival"));

    test.remove("Rival");
    assert_eq!(test.labels(), ["Imported build"]);
    test.remove("Imported build");
    assert_eq!(test.labels(), [] as [String; 0]);
    assert_eq!(
        test.shown_label().as_deref(),
        Some("Before your changes"),
        "the pinned build shows after the last build"
    );
}

#[gpui::test]
fn the_pinned_build_is_this_build_before_the_changes(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_pin", Some(OTHER_XML), cx) else {
        return;
    };
    assert!(test.shows("compare-build-pinned"));
    assert_eq!(test.shown_level(), Some(42));
    test.set_level(60);
    assert_eq!(test.shown_level(), Some(42), "the pinned build stays");
    assert!(test.shows("compare-stat-Life"), "the change of life shows");
    assert!(test.shows("compare-largest-gains"));
    assert!(!test.shows("compare-largest-losses"));

    let sidebar = test.app.read_with(test.cx, |app, _| app.sidebar().clone());
    sidebar.update(test.cx, SidebarPanel::pin_stats);
    test.cx.run_until_parked();
    assert_eq!(
        test.shown_level(),
        Some(60),
        "a new pin replaces the old one"
    );
    assert!(!test.shows("compare-stat-Life"), "no stat differs");

    // An added build stays while the active build changes, and the pin comes back on a click.
    test.import_code(OTHER_XML, "Rival");
    test.set_level(70);
    assert_eq!(test.shown_label().as_deref(), Some("Rival"));
    test.click("compare-build-pinned");
    assert_eq!(test.shown_label().as_deref(), Some("Before your changes"));
    assert_eq!(test.shown_level(), Some(60));

    // A new pin while an added build shows is the pin that shows after the removal of that build.
    test.choose("Rival");
    assert_eq!(test.shown_label().as_deref(), Some("Rival"));
    sidebar.update(test.cx, SidebarPanel::pin_stats);
    test.cx.run_until_parked();
    test.remove("Rival");
    assert_eq!(test.shown_label().as_deref(), Some("Before your changes"));
    assert_eq!(test.shown_level(), Some(70));
}

#[gpui::test]
fn the_commands_of_the_page_add_a_build_and_show_the_pinned_build(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_commands", None, cx) else {
        return;
    };
    test.compare(OTHER_XML, "Rival");
    test.cx.dispatch_action(CompareWithPinnedBuild);
    test.cx.run_until_parked();
    assert_eq!(test.shown_label().as_deref(), Some("Before your changes"));
    test.cx.dispatch_action(AddComparedBuild);
    test.cx.run_until_parked();
    assert!(test.import_open());
}

#[gpui::test]
fn adds_the_build_of_a_file_with_its_name(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_file", None, cx) else {
        return;
    };
    let path = test.fixture.root().join("Tornado archer.xml");
    assert!(std::fs::write(&path, OTHER_XML).is_ok());
    test.click("compare-import");
    test.click("compare-import-file");
    test.cx
        .simulate_path_prompt_response(move |_| Some(vec![path.clone()]));
    test.cx.run_until_parked();
    assert!(!test.import_open());
    assert_eq!(test.labels(), ["Tornado archer"]);
}

#[gpui::test]
fn the_builds_stand_above_the_view_in_a_narrow_window(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_narrow", None, cx) else {
        return;
    };
    test.compare(OTHER_XML, "Rival");
    let (side, main) = (test.bounds("compare-side"), test.bounds("compare-main"));
    assert!(
        side.zip(main)
            .is_some_and(|(side, main)| side.right() <= main.left() && side.top() == main.top()),
        "the builds stand beside the view: {side:?}, {main:?}"
    );
    test.cx.simulate_resize(size(px(1000.), px(800.)));
    test.cx.run_until_parked();
    let (side, main) = (test.bounds("compare-side"), test.bounds("compare-main"));
    assert!(
        side.zip(main)
            .is_some_and(|(side, main)| side.bottom() <= main.top() && side.left() == main.left()),
        "the builds stand above the view: {side:?}, {main:?}"
    );
    for view in CompareSubView::ALL {
        test.show(view);
        let main = test.bounds("compare-main");
        assert!(
            main.is_some_and(|main| main.right() <= px(1000.)),
            "{view:?} fits the window"
        );
    }
}

#[gpui::test]
fn shows_the_error_of_an_invalid_build_code_in_the_popup(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_invalid", None, cx) else {
        return;
    };
    test.import_code("not a build", "");
    assert!(test.import_open(), "the popup stays open");
    assert!(test.shows("compare-import-state"));
    assert_eq!(test.labels(), [] as [String; 0]);
}

#[gpui::test]
fn imports_a_saved_build_from_the_folder_list_with_its_file_name(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_folder", None, cx) else {
        return;
    };
    let saved = test.session.read_with(test.cx, |session, _| {
        session.build_session().save_build("Main build")
    });
    assert!(saved.is_ok());
    test.open_folder_list();
    test.click("compare-folder-search");
    test.type_text("Main");
    test.click("builds-row-0");
    test.cx.simulate_keystrokes("enter");
    test.cx.run_until_parked();
    assert!(!test.import_open());
    assert_eq!(test.labels(), ["Main build"]);
}

#[gpui::test]
fn opens_a_folder_of_the_folder_list_and_closes_it(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_folders", None, cx) else {
        return;
    };
    let saved = test.session.read_with(test.cx, |session, _| {
        session
            .build_session()
            .library()
            .create_saved_folder("Leagues")?;
        session.build_session().save_build("Leagues/Starter")
    });
    assert!(saved.is_ok());
    test.open_folder_list();
    test.click("builds-row-0");
    test.cx.simulate_keystrokes("enter");
    test.cx.run_until_parked();
    assert!(test.import_open(), "a folder opens in the list");
    test.click("builds-row-0");
    test.click("compare-folder-open");
    assert_eq!(test.labels(), ["Starter"]);

    test.open_folder_list();
    test.click("compare-folder-close");
    assert!(!test.import_open());
    assert_eq!(test.labels(), ["Starter"]);
}

/// `OTHER_XML` with a second tree spec and a socket group.
const SETS_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="42" className="Marauder" mainSocketGroup="1"/><Tree activeSpec="2"><Spec treeVersion="3_30" title="Leveling" classId="1" nodes=""/><Spec treeVersion="3_30" title="Endgame" classId="1" nodes=""/></Tree><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" label="Main"><Gem nameSpec="Cleave" level="20" quality="0" enabled="true"/></Skill></SkillSet></Skills></PathOfBuilding>"#;

#[gpui::test]
fn shows_the_sets_and_the_main_skill_of_the_compared_build(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_sets", None, cx) else {
        return;
    };
    test.compare(SETS_XML, "Rival");
    test.show(CompareSubView::Summary);
    assert_eq!(
        test.app.read_with(test.cx, |app, _| app.active_tab()),
        Some(TabId::Compare)
    );
    let (tree_set, skill) = test.tab.read_with(test.cx, |tab, cx| {
        let label = |select: &Entity<Select>| select.read(cx).selected_label().map(str::to_owned);
        (
            label(tab.bars.sets.select(0)),
            label(&tab.bars.skill.group_select),
        )
    });
    assert_eq!(tree_set.as_deref(), Some("Endgame"));
    assert_eq!(skill.as_deref(), Some("Main"));
    assert!(test.shows("compare-skill-bar-group"));

    let tree_sets = test
        .tab
        .read_with(test.cx, |tab, _| tab.bars.sets.select(0).clone());
    tree_sets.update(test.cx, |_, cx| cx.emit(SelectEvent::Change(0)));
    test.cx.run_until_parked();
    let model = test.model();
    let spec = model.read_with(test.cx, |model, _| {
        model.compared().map(|b| b.sets.active_spec)
    });
    assert_eq!(spec, Some(1), "the set list edits the compared build");
    let own = test.session.read_with(test.cx, |session, _| {
        session.build().map(|b| b.sets.active_spec)
    });
    assert_eq!(own, Some(1), "the active build keeps its tree");
    assert!(test.fixture.root().exists());
}

#[gpui::test]
fn each_view_keeps_its_state_while_another_view_shows(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_view_state", None, cx) else {
        return;
    };
    test.compare(OTHER_XML, "Rival");
    test.click("compare-stats-all");
    test.show(CompareSubView::Power);
    let power = test.tab.read_with(test.cx, |tab, _| tab.power.clone());
    let (metric, life) = power.read_with(test.cx, |power, _| {
        (power.metric.clone(), power.metric_index("Life"))
    });
    assert!(life.is_some(), "the metric list has Life");
    if let Some(life) = life {
        metric.update(test.cx, |_, cx| cx.emit(SelectEvent::Change(life)));
    }
    test.click("compare-power-tree");
    test.show(CompareSubView::Tree);
    test.click("compare-tree-overlay");
    test.show(CompareSubView::Items);
    test.click("compare-items-expanded");
    test.show(CompareSubView::Calcs);
    test.click("compare-calcs-only-differences");
    test.show(CompareSubView::Config);
    test.cx.simulate_keystrokes("secondary-f");
    test.type_text("boss");
    test.click("compare-config-show-all");

    for view in CompareSubView::ALL {
        test.show(view);
    }
    let state = test.tab.read_with(test.cx, |tab, cx| {
        let power = tab.power.read(cx);
        let config = tab.config.read(cx);
        (
            tab.summary.read(cx).show_all,
            power.stat().to_owned(),
            power.categories().tree,
            tab.tree.read(cx).overlay,
            tab.items.read(cx).expanded,
            tab.calcs.read(cx).only_differences,
            config.search.read(cx).text().to_string(),
            config.show_all,
        )
    });
    assert_eq!(
        state,
        (
            true,
            "Life".to_owned(),
            false,
            false,
            true,
            false,
            "boss".to_owned(),
            true
        )
    );
}
