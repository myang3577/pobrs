//! The view state of the build: `<Calcs>`, `<TreeView>`, and `<Items showStatDifferences>`.

use pob_core::build_xml::{BuildDocument, CalcsSectionState, ConfigInput, TreeViewState};
use pob_core::{CalcMode, Game};

use crate::tests::bundle;
use crate::{AppState, export_xml};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const VIEW_XML: &str = r#"<PathOfBuilding><Build level="1" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" ascendClassId="0" nodes="1"/></Tree>
<Skills><SkillSet id="1"><Skill enabled="true"><Gem nameSpec="Arc" level="1"/></Skill>
<Skill enabled="true"><Gem nameSpec="Spark" level="1"/></Skill></SkillSet></Skills>
<Items showStatDifferences="false"/>
<Calcs><Input name="misc_buffMode" string="COMBAT"/><Input name="other" number="5"/>
<Input name="showMinion" boolean="true"/><Input name="skill_number" number="2"/>
<Section id="HitDamage" subsection="SkillHitDamage" collapsed="true"/></Calcs>
<TreeView zoomLevel="5" zoomX="10.5" zoomY="-3" searchStr="life" showStatDifferences="false"/>
</PathOfBuilding>"#;

#[test]
fn the_view_state_loads_as_upstream_reads_it() -> TestResult {
    let doc = BuildDocument::parse(VIEW_XML)?;
    assert!(!doc.show_item_stat_differences);
    let calcs = &doc.calcs;
    assert_eq!(calcs.skill_number, 2);
    assert_eq!(calcs.buff_mode, CalcMode::Combat);
    assert_eq!(calcs.show_minion, Some(true));
    assert_eq!(
        calcs.other_inputs,
        [ConfigInput::Number {
            name: "other".to_owned(),
            value: 5.0
        }]
    );
    assert_eq!(
        calcs.sections,
        [CalcsSectionState {
            id: "HitDamage".to_owned(),
            subsection: "SkillHitDamage".to_owned(),
            collapsed: true
        }]
    );
    let view = &doc.tree_view;
    assert_eq!(
        (view.zoom_level, view.zoom_x, view.zoom_y),
        (5.0, 10.5, -3.0)
    );
    assert_eq!(view.search, "life");
    assert!(!view.show_stat_differences);
    Ok(())
}

#[test]
fn a_save_writes_the_view_state_that_it_loads() -> TestResult {
    let doc = BuildDocument::parse(VIEW_XML)?;
    let saved = BuildDocument::parse(&export_xml(&doc, None, Ok(None)))?;
    assert_eq!(saved.calcs, doc.calcs);
    assert_eq!(saved.tree_view, doc.tree_view);
    assert_eq!(
        saved.show_item_stat_differences,
        doc.show_item_stat_differences
    );
    Ok(())
}

/// Without a `<TreeView>` or `<Calcs>`, a build has the state of a new build of upstream, and a
/// save writes every sub-section of the Calcs tab with its default.
#[test]
fn a_build_without_view_state_has_the_defaults_of_upstream() -> TestResult {
    let bundle = bundle(Game::Poe1)?;
    let doc = BuildDocument::parse("<PathOfBuilding><Build level=\"1\"/></PathOfBuilding>")?;
    assert_eq!(doc.tree_view, TreeViewState::default());
    assert_eq!(doc.calcs.skill_number, 1);
    assert!(doc.show_item_stat_differences);
    let xml = export_xml(&doc, Some(&bundle), Ok(None));
    assert!(xml.contains(
        "<TreeView zoomLevel=\"3\" zoomX=\"0\" zoomY=\"0\" searchStr=\"\" \
         showStatDifferences=\"true\"/>"
    ));
    assert!(xml.contains("<Input name=\"misc_buffMode\" string=\"EFFECTIVE\"/>"));
    assert!(xml.contains("<Input name=\"skill_number\" number=\"1\"/>"));
    assert!(xml.contains(
        "<Section id=\"SkillSelect\" subsection=\"ViewSkillDetails\" collapsed=\"false\"/>"
    ));
    let sections = xml.matches("<Section ").count();
    let listed: usize = bundle
        .display
        .calc_sections
        .iter()
        .map(|section| section.sub_sections.len())
        .sum();
    assert_eq!(sections, listed + 1);
    Ok(())
}

#[test]
fn view_changes_do_not_make_the_build_unsaved() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(bundle(Game::Poe1)?);
    state.import_build(VIEW_XML)?;
    state.mark_saved("View");
    state.set_tree_view(&TreeViewState {
        zoom_level: 2.0,
        search: "mana".to_owned(),
        ..TreeViewState::default()
    })?;
    state.set_item_stat_differences(true)?;
    state.set_calcs_section_collapsed("HitDamage", "SkillHitDamage", false)?;
    state.set_calcs_skill(1, CalcMode::Buffed, false)?;
    assert!(!state.is_dirty());
    assert!(!state.can_undo());
    let doc = BuildDocument::parse(&state.export_build_xml()?)?;
    assert_eq!(doc.tree_view.search, "mana");
    assert!(doc.show_item_stat_differences);
    assert_eq!(
        doc.calcs.collapsed("HitDamage", "SkillHitDamage"),
        Some(false)
    );
    assert_eq!(
        (
            doc.calcs.skill_number,
            doc.calcs.buff_mode,
            doc.calcs.show_minion
        ),
        (1, CalcMode::Buffed, Some(false))
    );
    Ok(())
}

/// `SkillListControl:OnOrderChange` and `OnSelDelete` keep the group of the Calcs tab.
#[test]
fn the_calcs_group_follows_moves_and_deletes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(bundle(Game::Poe1)?);
    state.import_build(
        r#"<PathOfBuilding><Build level="1"/>
        <Tree activeSpec="1"><Spec classId="1" ascendClassId="0" nodes="1"/></Tree>
        <Skills><SkillSet id="1">
        <Skill enabled="true"><Gem nameSpec="Arc" level="1"/></Skill>
        <Skill enabled="true"><Gem nameSpec="Spark" level="1"/></Skill>
        <Skill enabled="true"><Gem nameSpec="Fireball" level="1"/></Skill>
        </SkillSet></Skills><Calcs><Input name="skill_number" number="3"/></Calcs>
        </PathOfBuilding>"#,
    )?;
    let skill_number = |state: &AppState| state.active_build().map(|doc| doc.calcs.skill_number);
    state.move_skill_group(2, 0)?;
    assert_eq!(skill_number(&state), Some(1));
    state.move_skill_group(1, 2)?;
    assert_eq!(skill_number(&state), Some(1));
    state.move_skill_group(0, 2)?;
    assert_eq!(skill_number(&state), Some(3));
    state.remove_skill_group(0)?;
    assert_eq!(skill_number(&state), Some(2));
    state.undo()?;
    assert_eq!(skill_number(&state), Some(3));
    Ok(())
}

/// A calculation of upstream in `CALCS` mode keeps the group of the Calcs tab at most the number
/// of groups, so a save writes that number.
#[test]
fn a_save_writes_a_calcs_group_of_the_build() -> TestResult {
    let doc = BuildDocument::parse(
        r#"<PathOfBuilding><Build level="1"/><Skills><SkillSet id="1">
        <Skill enabled="true"><Gem nameSpec="Arc" level="1"/></Skill>
        <Skill enabled="true"><Gem nameSpec="Spark" level="1"/></Skill>
        </SkillSet></Skills><Calcs><Input name="skill_number" number="5"/></Calcs>
        </PathOfBuilding>"#,
    )?;
    let xml = export_xml(&doc, None, Ok(None));
    assert!(
        xml.contains("<Input name=\"skill_number\" number=\"2\"/>"),
        "{xml}"
    );
    Ok(())
}
