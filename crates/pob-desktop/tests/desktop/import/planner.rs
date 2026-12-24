//! The part of the share popover that sends a `PoE` 2 build to the game.

use std::path::{Path, PathBuf};

use gpui::{Entity, EntityInputHandler, TestAppContext, VisualTestContext};
use pob_build::build_planner_default_dir;
use pob_desktop::SessionController;
use pob_desktop::header::share::planner::{BuildPlannerDir, PlannerSection};
use pob_fixtures::DesktopFixture;

use super::build_sharing::open_share;
use super::{POE1_XML, POE2_XML, enter_code, open_import, press_enter};
use crate::support::app::new_fixture;

const SENT: &str = "Sent. Now open the Build Planner in the game.";

struct Planner<'a> {
    section: Entity<PlannerSection>,
    session: Entity<SessionController>,
    /// The folder of the game.
    folder: PathBuf,
    cx: &'a mut VisualTestContext,
}

/// The share popover of the build `xml`, for a game whose folder does not exist yet.
fn open_planner<'a>(
    fixture: &DesktopFixture,
    xml: &str,
    cx: &'a mut TestAppContext,
) -> Planner<'a> {
    let (app, session, panel, cx) = open_import(fixture, cx);
    let dir = build_planner_default_dir(&fixture.root().to_string_lossy());
    let folder = PathBuf::from(&dir);
    cx.update(|_, cx| cx.set_global(BuildPlannerDir(dir)));
    enter_code(&panel, xml, cx);
    press_enter(&panel, cx);
    let share = open_share(&app, cx);
    let section = share.read_with(cx, |share, _| share.planner().clone());
    Planner {
        section,
        session,
        folder,
        cx,
    }
}

impl Planner<'_> {
    fn create_folder(&self) {
        assert!(std::fs::create_dir_all(&self.folder).is_ok());
    }

    fn name(&mut self) -> String {
        self.section.read_with(self.cx, |section, cx| {
            section.name_input().read(cx).text().to_string()
        })
    }

    fn enter_name(&mut self, name: &str) {
        let field = self
            .section
            .read_with(self.cx, |section, _| section.name_input().clone());
        field.update_in(self.cx, |field, window, cx| {
            let len = field.text().len();
            field.replace_text_in_range(Some(0..len), name, window, cx);
        });
        self.cx.run_until_parked();
    }

    fn run(
        &mut self,
        action: impl FnOnce(&mut PlannerSection, &mut gpui::Context<PlannerSection>),
    ) -> String {
        self.section.update(self.cx, action);
        self.cx.run_until_parked();
        self.section
            .read_with(self.cx, |section, _| section.status_text())
            .unwrap_or_default()
    }

    /// Picks `folder` in the folder picker. Returns the status after it.
    fn choose_folder(&mut self, folder: &Path) -> Option<String> {
        let _ = self.run(PlannerSection::choose_folder);
        let picked = folder.to_owned();
        self.cx
            .simulate_path_prompt_response(move |_| Some(vec![picked.clone()]));
        self.cx.run_until_parked();
        self.section
            .read_with(self.cx, |section, _| section.status_text())
    }

    fn remembered_folder(&mut self) -> Option<PathBuf> {
        self.session.read_with(self.cx, |session, _| {
            session.build_session().planner_folder()
        })
    }

    /// Whether the link "Change folder…" shows.
    fn offers_change(&mut self) -> bool {
        self.cx.debug_bounds("planner-change-folder").is_some()
    }
}

/// The names of the files in `folder`, sorted.
fn files(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<_> = entries
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[gpui::test]
fn sends_the_build_and_asks_before_it_replaces_a_file(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("planner_send") else {
        return;
    };
    let mut planner = open_planner(&fixture, POE2_XML, cx);
    planner.create_folder();
    planner.enter_name("Spark/Witch");
    assert_eq!(planner.run(PlannerSection::send), SENT);
    assert_eq!(files(&planner.folder), ["Spark-Witch [1.0].build"]);
    let file = planner.folder.join("Spark-Witch [1.0].build");
    assert!(std::fs::read_to_string(&file).is_ok_and(|text| text.contains("Spark/Witch")));

    assert!(std::fs::write(&file, "of the game").is_ok());
    assert_eq!(
        planner.run(PlannerSection::send),
        "The game already has \u{201c}Spark-Witch [1.0].build\u{201d}. Replace it?"
    );
    assert_eq!(
        std::fs::read_to_string(&file).ok().as_deref(),
        Some("of the game")
    );

    // The answer is about the file of the question, also when the name changed since.
    planner.enter_name("Other");
    assert_eq!(planner.run(PlannerSection::replace), SENT);
    assert_eq!(files(&planner.folder), ["Spark-Witch [1.0].build"]);
    assert!(std::fs::read_to_string(&file).is_ok_and(|text| text.contains("Spark/Witch")));
}

#[gpui::test]
fn a_missing_folder_asks_for_another_one_and_remembers_it(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("planner_folder") else {
        return;
    };
    let chosen = fixture.root().join("chosen");
    assert!(std::fs::create_dir_all(&chosen).is_ok());
    let mut planner = open_planner(&fixture, POE2_XML, cx);
    let missing = planner.run(PlannerSection::send);
    assert!(
        missing.starts_with("Couldn\u{2019}t find the planner folder of the game:\n"),
        "{missing}"
    );
    assert!(!planner.folder.exists());

    assert_eq!(
        planner.choose_folder(&chosen).as_deref(),
        Some("Sent to \u{201c}chosen\u{201d}. Now open the Build Planner in the game.")
    );
    assert_eq!(files(&chosen).len(), 1);
    assert_eq!(planner.remembered_folder(), Some(chosen));
}

#[gpui::test]
fn a_chosen_folder_can_change_after_a_send(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("planner_change_folder") else {
        return;
    };
    let wrong = fixture.root().join("Elsewhere");
    assert!(std::fs::create_dir_all(&wrong).is_ok());
    let mut planner = open_planner(&fixture, POE2_XML, cx);
    let _ = planner.run(PlannerSection::send);
    assert!(!planner.offers_change(), "the status has the button");
    let sent = planner.choose_folder(&wrong).unwrap_or_default();
    assert!(
        sent.starts_with("Sent to \u{201c}Elsewhere\u{201d}."),
        "{sent}"
    );
    assert!(planner.offers_change());
    let right = |selector, cx: &mut VisualTestContext| {
        let bounds = cx.debug_bounds(selector);
        bounds.map(|bounds| bounds.right())
    };
    let links = right("planner-folder-links", planner.cx);
    assert!(links.is_some() && links <= right("planner-section", planner.cx));

    planner.create_folder();
    let default = planner.folder.clone();
    assert_eq!(planner.choose_folder(&default), None);
    assert_eq!(planner.remembered_folder().as_ref(), Some(&default));
    assert!(!planner.offers_change(), "the default folder needs no link");
    assert_eq!(planner.run(PlannerSection::send), SENT);
    assert_eq!(files(&default).len(), 1);
    assert_eq!(files(&wrong).len(), 1);
}

#[gpui::test]
fn the_name_follows_the_build_until_the_user_changes_it(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("planner_name") else {
        return;
    };
    let mut planner = open_planner(&fixture, POE2_XML, cx);
    assert_eq!(planner.name(), "Sorceress");
    let save = |planner: &mut Planner<'_>, name: &str| {
        planner.session.update(planner.cx, |session, cx| {
            session.save_build(name.to_owned(), |_, _| {}, cx);
        });
        planner.cx.run_until_parked();
    };
    save(&mut planner, "Main");
    assert_eq!(planner.name(), "Main");
    planner.enter_name("Mine");
    save(&mut planner, "Bosses");
    assert_eq!(planner.name(), "Mine");
}

#[gpui::test]
fn only_a_choice_of_sets_shows_lists_and_loadouts(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("planner_sets") else {
        return;
    };
    let planner = open_planner(&fixture, POE2_XML, cx);
    for selector in [
        "planner-set-Tree",
        "planner-set-Skills",
        "planner-set-Gear",
        "planner-send-loadouts",
    ] {
        assert!(planner.cx.debug_bounds(selector).is_none(), "{selector}");
    }
}

#[gpui::test]
fn exports_the_chosen_tree_and_every_loadout(cx: &mut TestAppContext) {
    const LOADOUTS_XML: &str = r#"<PathOfBuilding2><Build targetVersion="0_1" level="90" className="Sorceress"/><Tree activeSpec="2"><Spec title="Early" treeVersion="1_0" classId="1" nodes=""/><Spec title="Late" treeVersion="1_0" classId="1" nodes=""/></Tree><Skills activeSkillSet="1"><SkillSet id="1" title="Early"/><SkillSet id="2" title="Late"/></Skills><Items activeItemSet="1"><ItemSet id="1"/></Items><Config activeConfigSet="1"><ConfigSet id="1"/></Config></PathOfBuilding2>"#;
    let Some(fixture) = new_fixture("planner_loadouts") else {
        return;
    };
    let mut planner = open_planner(&fixture, LOADOUTS_XML, cx);
    planner.create_folder();
    for (selector, shows) in [
        ("planner-set-Tree", true),
        ("planner-set-Skills", true),
        ("planner-set-Gear", false),
        ("planner-send-loadouts", true),
    ] {
        let is_shown = planner.cx.debug_bounds(selector).is_some();
        assert_eq!(is_shown, shows, "{selector}");
    }
    let tree = planner.section.read_with(planner.cx, |section, cx| {
        section.set_selects()[0].read(cx).selected_index()
    });
    assert_eq!(tree, Some(1), "the active tree is the default");

    assert_eq!(
        planner.run(PlannerSection::send_loadouts),
        "Sent 2 builds. Now open the Build Planner in the game."
    );
    assert_eq!(
        files(&planner.folder),
        [
            "Sorceress - Early [1.0].build",
            "Sorceress - Late [1.0].build"
        ]
    );
}

#[gpui::test]
fn a_poe1_build_has_no_planner(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("planner_poe1") else {
        return;
    };
    let planner = open_planner(&fixture, POE1_XML, cx);
    assert!(planner.cx.debug_bounds("share-panel").is_some());
    assert!(planner.cx.debug_bounds("planner-section").is_none());
}
