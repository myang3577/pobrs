//! The compared builds: "Import..." with a code or a saved build, "Compare with:", and "Remove".

use gpui::{Entity, TestAppContext};
use rubigo::{Select, SelectEvent};

use super::{CompareTest, OTHER_XML};
use crate::TabId;
use crate::tabs::compare::CompareSubView;

impl CompareTest<'_> {
    fn labels(&mut self) -> Vec<String> {
        let model = self.model();
        model.read_with(self.cx, |model, _| model.labels().to_vec())
    }

    fn active(&mut self) -> Option<usize> {
        let model = self.model();
        model.read_with(self.cx, |model, _| model.active())
    }

    fn import_open(&mut self) -> bool {
        self.tab.read_with(self.cx, |tab, _| tab.is_import_open())
    }

    /// Imports `code` through "Import..." with the name `name`.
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

    /// Opens "Import from Folder" of the import popup.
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
    assert!(!test.shows("compare-tree-set"), "no compared build shows");

    test.import_code(OTHER_XML, "Rival");
    assert!(!test.import_open());
    assert_eq!(test.labels(), ["Rival"]);
    assert!(
        test.shows("compare-tree-set"),
        "the sets of the compared build show"
    );

    test.import_code(OTHER_XML, "");
    assert_eq!(test.labels(), ["Rival", "Imported build"]);
    assert_eq!(test.active(), Some(1));

    let compare_with = test
        .tab
        .read_with(test.cx, |tab, _| tab.bars.compare_with.clone());
    compare_with.update(test.cx, |_, cx| cx.emit(SelectEvent::Change(0)));
    test.cx.run_until_parked();
    assert_eq!(test.active(), Some(0));
    let shown = compare_with.read_with(test.cx, |select, _| {
        select.selected_label().map(str::to_owned)
    });
    assert_eq!(shown.as_deref(), Some("Rival"));

    test.click("compare-remove");
    assert_eq!(test.labels(), ["Imported build"]);
    test.click("compare-remove");
    assert_eq!(test.labels(), [] as [String; 0]);
    assert!(!test.shows("compare-tree-set"));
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
fn the_main_skill_list_of_the_compared_build_fits_its_widest_option(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_skill_width", None, cx) else {
        return;
    };
    test.compare(SETS_XML, "One group");
    test.show(CompareSubView::Summary);
    let one = test.bounds("compare-skill-bar-group");
    // A second group with a longer label, after the selected group "Main".
    let two = SETS_XML.replace(
        "</Skill></SkillSet>",
        "</Skill><Skill enabled=\"true\" label=\"A long label of the second socket group\">\
         <Gem nameSpec=\"Cleave\" level=\"1\" quality=\"0\" enabled=\"true\"/></Skill></SkillSet>",
    );
    test.compare(&two, "Two groups");
    let label = test.tab.read_with(test.cx, |tab, cx| {
        let select = tab.bars.skill.group_select.read(cx);
        select.selected_label().map(str::to_owned)
    });
    assert_eq!(label.as_deref(), Some("Main"));
    let two = test.bounds("compare-skill-bar-group");
    assert!(
        one.zip(two)
            .is_some_and(|(one, two)| two.size.width > one.size.width),
        "the list is as wide as its widest option: {one:?}, {two:?}"
    );
}

#[gpui::test]
fn each_view_keeps_its_state_while_another_view_shows(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_builds_view_state", None, cx) else {
        return;
    };
    test.compare(OTHER_XML, "Rival");
    test.show(CompareSubView::Summary);
    let summary = test.tab.read_with(test.cx, |tab, _| tab.summary.clone());
    let (metric, life) = summary.read_with(test.cx, |summary, _| {
        (summary.metric.clone(), summary.metric_index("Life"))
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
        let summary = tab.summary.read(cx);
        let config = tab.config.read(cx);
        (
            summary.stat().to_owned(),
            summary.categories().tree,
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
