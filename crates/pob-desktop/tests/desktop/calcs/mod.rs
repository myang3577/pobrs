//! GPUI interaction tests for the Calcs tab: skill group and mode selection, subjects, search,
//! collapse, cell breakdowns, and pop-out overlays.

mod a11y;
mod keyboard;
mod library;
mod subjects;
mod switcher;

use std::path::PathBuf;

use gpui::{
    AppContext, Bounds, Entity, Focusable, Keystroke, Modifiers, Pixels, TestAppContext,
    VisualTestContext, point, px,
};
use pob_core::{CalcMode, Game};
use pob_data_gen::game_data::GameDataBundle;
use pob_desktop::actions::bind_keys;
use pob_desktop::tabs::TabId;
use pob_desktop::tabs::calcs::{CalcsOverlays, CalcsTab};
use pob_desktop::{DesktopApp, Documents, SessionController};
use pob_fixtures::{DesktopFixture, complete_game_data, desktop_tree, level_one_spell_skill};
use pob_session::views::calcs_tab::CalcSubject;
use pob_session::{BuildSession, SessionKind, Sessions};
use serde_json::{Value, json};

use crate::support::app::free_after_test;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Selector of the collapse button of the `Life` sub-section on the page.
const LIFE_TOGGLE: &str = "grid-Life-Life-toggle";
const LIFE_POP_OUT: &str = "grid-Life-Life-pop-out";
/// The `Total` cell of `Life`, which has a breakdown.
const LIFE_TOTAL: &str = "grid-Life-Life-1-0";
const LIFE_OVERLAY_TOGGLE: &str = "overlay-Life-Life-Life-toggle";
const LIFE_OVERLAY_TOTAL: &str = "overlay-Life-Life-Life-1-0";
const LIFE_OVERLAY_CLOSE: &str = "overlay-Life-close";
const HIT_DAMAGE_POP_OUT: &str = "grid-HitDamage-SkillHitDamage-pop-out";

fn gem(name: &str) -> Value {
    json!({
        "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
        "id": format!("Gems/{name}"), "game_id": format!("Gems/{name}"), "name": name,
        "granted_effect_id": name, "tags": [], "req_str": 0, "req_dex": 0, "req_int": 100,
        "natural_max_level": 5, "tag_string": "", "is_lineage": false, "is_support": false,
    })
}

/// A spell that deals `damage` fire damage.
fn spell(id: &str, damage: f64) -> Value {
    let base = |key: &str| {
        json!({"groups": [], "mods": [{"name": "SkillData", "mod_type": "LIST",
                "value": {"key": key}, "flags": 0, "keyword_flags": 0, "tags": []}]})
    };
    level_one_spell_skill(
        id,
        false,
        &json!([
            "spell_minimum_base_fire_damage",
            "spell_maximum_base_fire_damage"
        ]),
        &json!([damage, damage]),
        &json!({
            "spell_minimum_base_fire_damage": base("FireMin"),
            "spell_maximum_base_fire_damage": base("FireMax"),
        }),
    )
}

/// `PoE` 1 data with the `Firebolt` and `Blaze` spells.
fn write_spell_data(fixture: &DesktopFixture) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let data: GameDataBundle = serde_json::from_value(complete_game_data(json!({
        "timeless_index": {"size": 0, "size_notable": 0, "local_to_global": [],
                           "nodes": [{"id": 1, "index": 0, "size": 0}]},
        "game": "poe1", "upstream_commit": "test", "bases": [],
        "gems": [gem("Firebolt"), gem("Blaze")],
        "skills": [spell("Firebolt", 100.0), spell("Blaze", 300.0)],
    })))?;
    let dir = fixture.write_game_data_with_tree("data", &desktop_tree(Game::Poe1)?, &data)?;
    fixture.write_game_data(Game::Poe2, "data")?;
    // The hit of each skill, so that each group shows its own `HitDamage` card.
    let display_file = dir.join("display-poe1.json");
    let mut display: Value = serde_json::from_slice(&std::fs::read(&display_file)?)?;
    let hit_rows = display
        .pointer_mut("/calc_sections/0/sub_sections/0/rows")
        .and_then(Value::as_array_mut)
        .ok_or("no HitDamage rows")?;
    hit_rows.push(json!({"label": "Average Hit",
                         "cells": [{"format": "{0:output:AverageHit}", "entries": []}]}));
    std::fs::write(&display_file, serde_json::to_vec(&display)?)?;
    Ok(dir)
}

/// A build with a `Firebolt` group (the main group) and a `Blaze` group.
const TWO_GROUP_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="30" className="Marauder" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true" includeInFullDPS="true"><Gem nameSpec="Firebolt" skillId="Firebolt" level="1" quality="0" enabled="true" count="1"/></Skill>
<Skill enabled="true" includeInFullDPS="true"><Gem nameSpec="Blaze" skillId="Blaze" level="1" quality="0" enabled="true" count="1"/></Skill>
</SkillSet></Skills>
<Config><Input name="enemyFireResist" number="0"/></Config></PathOfBuilding>"#;

/// Fails the test with the error of `result`. `gpui::test` functions return nothing.
fn check(result: &TestResult) {
    assert!(result.is_ok(), "{result:?}");
}

struct Shell<'a> {
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    visual: &'a mut VisualTestContext,
}

impl Shell<'_> {
    fn calcs(&self) -> Entity<CalcsTab> {
        self.app
            .read_with(self.visual, |app, _| app.calcs().clone())
    }

    fn settle(&mut self) {
        self.visual.run_until_parked();
        self.visual.update(|window, _| window.refresh());
        self.visual.run_until_parked();
    }

    fn bounds(&mut self, selector: &'static str) -> Option<Bounds<Pixels>> {
        self.visual.debug_bounds(selector)
    }

    fn click(&mut self, selector: &'static str) -> TestResult {
        let bounds = self.bounds(selector).ok_or(selector)?;
        self.visual
            .simulate_click(bounds.center(), Modifiers::default());
        self.settle();
        Ok(())
    }

    fn hover(&mut self, bounds: Bounds<Pixels>) {
        self.visual
            .simulate_mouse_move(bounds.center(), None, Modifiers::default());
        self.settle();
    }

    /// Shows `subject`, which holds the cards of a test.
    fn show_subject(&mut self, subject: CalcSubject) {
        self.calcs()
            .update(self.visual, |calcs, cx| calcs.show_subject(subject, cx));
        self.settle();
    }

    /// Pops the `Life` card out and returns the overlays, which hold it alone.
    fn pop_out_life(&mut self) -> Result<Entity<CalcsOverlays>, Box<dyn std::error::Error>> {
        self.show_subject(CalcSubject::LifeAndMana);
        self.click(LIFE_POP_OUT)?;
        let overlays = self
            .calcs()
            .read_with(self.visual, |tab, _| tab.overlays().clone());
        assert_eq!(overlays.read_with(self.visual, |o, _| o.len()), 1);
        Ok(overlays)
    }

    /// Picks the entry at `index` of `select` with the keyboard.
    fn pick(&mut self, select: &Entity<rubigo::Select>, steps: usize) {
        select.update_in(self.visual, rubigo::Select::open);
        self.settle();
        for _ in 0..steps {
            self.visual.simulate_keystrokes("down");
        }
        self.visual.simulate_keystrokes("enter");
        self.settle();
    }
}

fn open_calcs<'a>(
    fixture: &DesktopFixture,
    cx: &'a mut TestAppContext,
) -> Result<Shell<'a>, Box<dyn std::error::Error>> {
    open_calcs_build(fixture, TWO_GROUP_XML, cx)
}

/// The Calcs tab with the build of `xml`, which is saved.
fn open_calcs_build<'a>(
    fixture: &DesktopFixture,
    xml: &str,
    cx: &'a mut TestAppContext,
) -> Result<Shell<'a>, Box<dyn std::error::Error>> {
    let data = write_spell_data(fixture)?;
    let sessions = Sessions::new(fixture.root(), pob_session::assets::AssetStore::default());
    sessions.load_game_data(&Ok(data));
    let (_, session) = sessions.open(SessionKind::Window, Game::Poe1);
    let loaded_games = session.status()?.session_status.loaded_games;
    assert_eq!(loaded_games, [Game::Poe1, Game::Poe2]);
    session.import_build(xml)?;
    session.save_build("Calcs")?;
    open_calcs_shell(session, cx)
}

fn open_calcs_shell(
    session: BuildSession,
    cx: &mut TestAppContext,
) -> Result<Shell<'_>, Box<dyn std::error::Error>> {
    cx.update(rubigo::init)?;
    cx.update(bind_keys);
    let session = cx.new(|_| SessionController::from_session(session));
    let documents = cx.update(|cx| Documents::new(session.clone(), cx));
    let (app, visual) =
        cx.add_window_view(move |window, cx| DesktopApp::new(documents, window, cx));
    visual.update(|window, _| window.activate_window());
    free_after_test(visual);
    app.update(visual, |app, cx| app.select_tab(TabId::Calcs, cx));
    let mut shell = Shell {
        app,
        session,
        visual,
    };
    shell.settle();
    Ok(shell)
}

#[gpui::test]
fn ctrl_4_opens_calcs_at_group_1_with_its_active_skill(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_open")?;
        let mut shell = open_calcs(&fixture, cx)?;
        let active = shell.app.read_with(shell.visual, |app, _| app.active_tab());
        assert_eq!(active, Some(TabId::Calcs));
        let calcs = shell.calcs();
        let (group, skill) = calcs.read_with(shell.visual, |tab, cx| {
            let group = tab.socket_group().read(cx);
            let skill = tab.active_skill().read(cx);
            (
                (
                    group.selected_index(),
                    group.selected_label().map(str::to_owned),
                ),
                skill.selected_label().map(str::to_owned),
            )
        });
        assert_eq!(group, (Some(0), Some("Firebolt".to_owned())));
        assert_eq!(skill.as_deref(), Some("Firebolt"));
        shell.show_subject(CalcSubject::LifeAndMana);
        assert!(shell.bounds(LIFE_TOGGLE).is_some(), "sections show");
        assert!(shell.bounds(LIFE_TOTAL).is_some(), "the table has cells");
        Ok(())
    })());
}

#[gpui::test]
fn another_group_calculates_without_changing_the_build(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_group")?;
        let mut shell = open_calcs(&fixture, cx)?;
        let before = shell.session.read_with(shell.visual, |session, _| {
            session
                .build()
                .map(|build| (build.main_socket_group, build.stats.clone()))
        });
        let select = shell
            .calcs()
            .read_with(shell.visual, |tab, _| tab.socket_group().clone());
        shell.pick(&select, 1);

        let label = select.read_with(shell.visual, |select, _| {
            select.selected_label().map(str::to_owned)
        });
        assert_eq!(label.as_deref(), Some("Blaze"));
        let after = shell.session.read_with(shell.visual, |session, _| {
            session.build().map(|build| {
                (
                    (build.main_socket_group, build.stats.clone()),
                    build.view_state.calcs.skill_number,
                )
            })
        });
        let (after, skill_number) = after.ok_or("no build")?;
        assert_eq!(Some(after), before, "the main skill and its stats stay");
        assert_eq!(
            skill_number, 2,
            "the build keeps the picked group for a save"
        );
        Ok(())
    })());
}

#[gpui::test]
fn a_new_mode_is_kept_in_the_build(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_mode")?;
        let mut shell = open_calcs(&fixture, cx)?;
        let calcs = shell.calcs();
        let mode = calcs.read_with(shell.visual, |tab, _| tab.calc_mode().clone());
        let shown = mode.read_with(shell.visual, |mode, _| {
            mode.selected_label().map(str::to_owned)
        });
        assert_eq!(shown.as_deref(), Some("Effective DPS"));

        mode.update_in(shell.visual, rubigo::Select::open);
        shell.settle();
        shell.visual.simulate_keystrokes("home enter");
        shell.settle();
        let saved = shell.session.read_with(shell.visual, |session, _| {
            session
                .build()
                .map(|build| build.view_state.calcs.buff_mode)
        });
        assert_eq!(saved, Some(CalcMode::Unbuffed));
        assert_eq!(
            calcs.read_with(shell.visual, |tab, _| tab.options().mode),
            CalcMode::Unbuffed
        );
        Ok(())
    })());
}

#[gpui::test]
fn collapse_hides_the_rows_and_survives_a_pop_out(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_collapse")?;
        let mut shell = open_calcs(&fixture, cx)?;
        shell.show_subject(CalcSubject::LifeAndMana);
        shell.click(LIFE_TOGGLE)?;
        assert!(
            shell.bounds(LIFE_TOTAL).is_none(),
            "collapse hides the rows"
        );

        let overlays = shell.pop_out_life()?;
        assert!(
            shell.bounds(LIFE_TOGGLE).is_none(),
            "the page hides the card"
        );
        assert!(
            shell.bounds(LIFE_OVERLAY_TOTAL).is_none()
                && shell.bounds(LIFE_OVERLAY_TOGGLE).is_some(),
            "the overlay shows the card collapsed"
        );

        shell.click(LIFE_OVERLAY_TOGGLE)?;
        assert!(
            shell.bounds(LIFE_OVERLAY_TOTAL).is_some(),
            "the overlay expands"
        );
        shell.click(LIFE_OVERLAY_CLOSE)?;
        assert!(overlays.read_with(shell.visual, |o, _| o.is_empty()));
        assert!(
            shell.bounds(LIFE_TOTAL).is_some(),
            "the card of the page shows the expanded rows"
        );
        Ok(())
    })());
}

#[gpui::test]
fn a_build_load_closes_the_overlays(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_load")?;
        let mut shell = open_calcs(&fixture, cx)?;
        let overlays = shell.pop_out_life()?;
        shell.session.update(shell.visual, |session, cx| {
            session.new_build(Game::Poe1, cx);
        });
        shell.settle();
        assert!(overlays.read_with(shell.visual, |o, _| o.is_empty()));
        Ok(())
    })());
}

// A calculation is slower than a view state change, so a refresh of the overlay for the old group
// can end last. Each seed orders the tasks differently, and some seeds give that order.
#[gpui::test(iterations = 32)]
fn an_overlay_keeps_the_new_group_after_a_refresh_of_the_old_group(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_overlay_race")?;
        let mut shell = open_calcs(&fixture, cx)?;
        shell.click(HIT_DAMAGE_POP_OUT)?;
        let calcs = shell.calcs();
        let overlays = calcs.read_with(shell.visual, |tab, _| tab.overlays().clone());
        let select = calcs.read_with(shell.visual, |tab, _| tab.socket_group().clone());
        select.update_in(shell.visual, rubigo::Select::open);
        shell.settle();

        // A refresh of the overlay for group 1 starts, and group 2 is picked before it ends.
        let revision = shell
            .session
            .read_with(shell.visual, |session, _| session.build_revision());
        shell
            .session
            .update(shell.visual, SessionController::refresh);
        while shell
            .session
            .read_with(shell.visual, |session, _| session.build_revision())
            == revision
        {
            assert!(shell.visual.executor().tick(), "the refresh ends");
        }
        let keys = [Keystroke::parse("down")?, Keystroke::parse("enter")?];
        shell.visual.update(|window, cx| {
            for key in keys {
                window.dispatch_keystroke(key, cx);
            }
        });
        let saved = |shell: &Shell<'_>| {
            shell.session.read_with(shell.visual, |session, _| {
                session
                    .build()
                    .map(|build| build.view_state.calcs.skill_number)
            })
        };
        while saved(&shell) != Some(2) {
            assert!(shell.visual.executor().tick(), "the build keeps group 2");
        }
        shell.settle();

        let target = calcs.read_with(shell.visual, |tab, _| tab.options().target(Some(1)));
        let expected = shell.session.read_with(shell.visual, |session, _| {
            session.build_session().inspect_calcs(&target, None)
        })?;
        let expected = expected
            .sections
            .into_iter()
            .find(|section| section.id == "HitDamage");
        let shown = overlays.read_with(shell.visual, |o, cx| o.section("HitDamage", cx));
        assert!(expected.is_some(), "group 2 has hit damage");
        assert_eq!(shown, expected, "the overlay shows group 2");
        Ok(())
    })());
}

#[gpui::test]
fn mod_f_focuses_the_search_and_x_clears_it(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_search")?;
        let mut shell = open_calcs(&fixture, cx)?;
        let search = shell
            .calcs()
            .read_with(shell.visual, |tab, _| tab.search().clone());
        shell.visual.simulate_keystrokes("secondary-f");
        shell.settle();
        let focused = shell
            .visual
            .update(|window, cx| search.read(cx).focus_handle(cx).is_focused(window));
        assert!(focused, "Ctrl+F focuses the search");

        shell.visual.simulate_input("life");
        shell.settle();
        assert!(
            shell.bounds("calcs-search-clear").is_none(),
            "x shows only on hover"
        );
        let field = shell.bounds("calcs-search").ok_or("no search")?;
        shell.hover(field);
        shell.click("calcs-search-clear")?;
        let text = search.read_with(shell.visual, |input, _| input.text().to_string());
        assert_eq!(text, "");
        Ok(())
    })());
}

#[gpui::test]
fn hover_previews_click_pins_and_escape_closes_a_breakdown(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_breakdown")?;
        let mut shell = open_calcs(&fixture, cx)?;
        let calcs = shell.calcs();
        shell.show_subject(CalcSubject::LifeAndMana);
        let cell = shell.bounds(LIFE_TOTAL).ok_or("no cell")?;
        shell.hover(cell);
        assert!(calcs.read_with(shell.visual, CalcsTab::shows_breakdown));
        assert_eq!(
            calcs.read_with(shell.visual, |tab, cx| tab
                .pinned_cell(cx)
                .map(str::to_owned)),
            None
        );

        shell.click(LIFE_TOTAL)?;
        assert!(calcs.read_with(shell.visual, |tab, cx| tab.pinned_cell(cx).is_some()));
        shell
            .visual
            .simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::default());
        shell.settle();
        assert!(
            calcs.read_with(shell.visual, CalcsTab::shows_breakdown),
            "a pinned breakdown stays when the pointer leaves"
        );

        shell.visual.simulate_keystrokes("escape");
        shell.settle();
        assert_eq!(
            calcs.read_with(shell.visual, |tab, cx| tab
                .pinned_cell(cx)
                .map(str::to_owned)),
            None
        );
        assert!(!calcs.read_with(shell.visual, CalcsTab::shows_breakdown));
        Ok(())
    })());
}
