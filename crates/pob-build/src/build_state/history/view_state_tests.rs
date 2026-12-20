//! The view state of the build: `<Calcs>` and `<TreeView>`. Stat differences always show.

use pob_core::build_xml::{
    BuildDocument, CalcsSectionState, ConfigInput, TimelessFinderState, TreeViewState,
};
use pob_core::{CalcMode, Game};

use crate::tests::game_data;
use crate::{BuildState, export_xml};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const VIEW_XML: &str = r#"<PathOfBuilding><Build level="1" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" ascendClassId="0" nodes="1"/></Tree>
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
    Ok(())
}

/// pobrs always shows stat differences, so a save of a build that hid them writes them shown.
#[test]
fn a_save_never_writes_hidden_stat_differences() -> TestResult {
    let doc = BuildDocument::parse(VIEW_XML)?;
    let xml = export_xml(&doc, None, Ok(None));
    assert!(!xml.contains("showStatDifferences=\"false\""), "{xml}");
    assert_eq!(
        xml.matches("showStatDifferences=\"true\"").count(),
        2,
        "{xml}"
    );
    Ok(())
}

#[test]
fn a_save_writes_the_view_state_that_it_loads() -> TestResult {
    let doc = BuildDocument::parse(VIEW_XML)?;
    let saved = BuildDocument::parse(&export_xml(&doc, None, Ok(None)))?;
    assert_eq!(saved.calcs, doc.calcs);
    assert_eq!(saved.tree_view, doc.tree_view);
    Ok(())
}

/// Without a `<TreeView>` or `<Calcs>`, a build has the state of a new build of upstream, and a
/// save writes every sub-section of the Calcs tab with its default.
#[test]
fn a_build_without_view_state_has_the_defaults_of_upstream() -> TestResult {
    let game_data = game_data(Game::Poe1)?;
    let doc = BuildDocument::parse("<PathOfBuilding><Build level=\"1\"/></PathOfBuilding>")?;
    assert_eq!(doc.tree_view, TreeViewState::default());
    assert_eq!(doc.calcs.skill_number, 1);
    let xml = export_xml(&doc, Some(&game_data), Ok(None));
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
    let listed: usize = game_data
        .display
        .calc_sections
        .iter()
        .map(|section| section.sub_sections.len())
        .sum();
    assert_eq!(sections, listed + 1);
    Ok(())
}

fn saved_view_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.import_build(VIEW_XML)?;
    state.mark_saved("View");
    Ok(state)
}

/// Upstream does not mark the build unsaved when the zoom, the position, or the collapsed sections
/// change.
#[test]
fn view_changes_do_not_make_the_build_unsaved() -> TestResult {
    let mut state = saved_view_state()?;
    state.set_tree_view(&TreeViewState {
        zoom_level: 2.0,
        search: "life".to_owned(),
        ..TreeViewState::default()
    })?;
    state.set_calcs_section_collapsed("HitDamage", "SkillHitDamage", false)?;
    assert!(!state.is_dirty());
    assert!(!state.can_undo());
    let doc = BuildDocument::parse(&state.export_build_xml()?)?;
    assert_eq!(doc.tree_view.zoom_level, 2.0);
    assert_eq!(
        doc.calcs.collapsed("HitDamage", "SkillHitDamage"),
        Some(false)
    );
    Ok(())
}

/// The build is unsaved while the search of the tree (`TreeTab.searchFlag`) or the skill of the
/// Calcs tab (`CalcsTab.modFlag`) differs from the saved build. Undo does not revert them.
#[test]
fn the_search_and_the_calcs_skill_make_the_build_unsaved() -> TestResult {
    let mut state = saved_view_state()?;
    let search = |search: &str| TreeViewState {
        zoom_level: 2.0,
        search: search.to_owned(),
        ..TreeViewState::default()
    };
    state.set_tree_view(&search("mana"))?;
    assert!(state.is_dirty());
    assert!(!state.can_undo());
    state.set_tree_view(&search("life"))?;
    assert!(!state.is_dirty());

    state.set_calcs_skill(1, CalcMode::Buffed, false)?;
    assert!(state.is_dirty());
    assert!(!state.can_undo());
    state.set_calcs_skill(2, CalcMode::Combat, true)?;
    assert!(!state.is_dirty());

    state.set_tree_view(&search("mana"))?;
    state.set_calcs_skill(1, CalcMode::Buffed, false)?;
    state.update_notes("edit".to_owned())?;
    state.undo()?;
    assert!(state.is_dirty());
    let doc = BuildDocument::parse(&state.export_build_xml()?)?;
    assert_eq!(doc.tree_view.search, "mana");
    assert_eq!(
        (
            doc.calcs.skill_number,
            doc.calcs.buff_mode,
            doc.calcs.show_minion
        ),
        (1, CalcMode::Buffed, Some(false))
    );
    state.mark_saved("View");
    assert!(!state.is_dirty());
    Ok(())
}

/// `SkillListControl:OnOrderChange` and `OnSelDelete` keep the group of the Calcs tab.
#[test]
fn the_calcs_group_follows_moves_and_deletes() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.import_build(
        r#"<PathOfBuilding><Build level="1"/>
        <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" ascendClassId="0" nodes="1"/></Tree>
        <Skills><SkillSet id="1">
        <Skill enabled="true"><Gem nameSpec="Arc" level="1"/></Skill>
        <Skill enabled="true"><Gem nameSpec="Spark" level="1"/></Skill>
        <Skill enabled="true"><Gem nameSpec="Fireball" level="1"/></Skill>
        </SkillSet></Skills><Calcs><Input name="skill_number" number="3"/></Calcs>
        </PathOfBuilding>"#,
    )?;
    let skill_number = |state: &BuildState| state.active_build().map(|doc| doc.calcs.skill_number);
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

const TIMELESS_XML: &str = "<PathOfBuilding><Build level=\"1\"><TimelessData jewelTypeId=\"4\" \
    conquerorTypeId=\"2\" devotionVariant1=\"3\" devotionVariant2=\"5\" jewelSocketId=\"-1\" \
    fallbackWeightModeIdx=\"2\" socketFilter=\"true\" socketAllocate=\"true\" \
    socketFilterDistance=\"4\" searchList=\"templar_notable_devotion, 1, 0, 0\n\
    templar_small_devotion, 2, 0, required\" searchListFallback=\"\"/></Build>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" ascendClassId=\"0\" nodes=\"1\"/></Tree>\
    </PathOfBuilding>";

/// `buildMode:Load` reads `<TimelessData>`, and `buildMode:Save` writes it again.
#[test]
fn the_timeless_finder_state_loads_and_saves_as_upstream() -> TestResult {
    let doc = BuildDocument::parse(TIMELESS_XML)?;
    let state = &doc.meta.timeless;
    assert_eq!(
        (state.jewel_type, state.conqueror, state.socket),
        (Some(4), Some(2), Some(-1))
    );
    assert_eq!(state.devotion_variants, [3, 5]);
    assert_eq!(state.fallback_weight_mode, Some(2));
    assert!(state.socket_filter && state.socket_allocate);
    assert_eq!(state.socket_filter_distance, 4);
    assert_eq!(
        state.search_list.as_deref(),
        Some("templar_notable_devotion, 1, 0, 0\ntemplar_small_devotion, 2, 0, required")
    );
    let xml = export_xml(&doc, None, Ok(None));
    assert!(xml.contains("searchList=\"templar_notable_devotion, 1, 0, 0\ntemplar_small"));
    assert_eq!(BuildDocument::parse(&xml)?.meta.timeless, *state);
    // A build without the element saves the state of a new build, with the distance 0 that
    // upstream reads for an absent one.
    let new = BuildDocument::parse("<PathOfBuilding><Build level=\"1\"/></PathOfBuilding>")?;
    assert!(export_xml(&new, None, Ok(None)).contains(
        "<TimelessData devotionVariant1=\"1\" devotionVariant2=\"1\" \
         socketFilterDistance=\"0\" searchList=\"\" searchListFallback=\"\"/>"
    ));
    Ok(())
}

/// Upstream sets `modFlag` when the jewel, the conqueror, the socket, a check box, or a search
/// list changes, but not for the Node Distance, the Devotion modifiers, or the fallback weight
/// mode.
#[test]
fn a_timeless_finder_change_makes_the_build_unsaved_unless_upstream_keeps_it_saved() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.import_build(TIMELESS_XML)?;
    state.mark_saved("Timeless");
    let saved = state
        .active_build()
        .ok_or("no build")?
        .meta
        .timeless
        .clone();
    state.set_timeless_finder(&TimelessFinderState {
        devotion_variants: [1, 1],
        fallback_weight_mode: Some(1),
        socket_filter_distance: 0,
        ..saved.clone()
    })?;
    assert!(!state.is_dirty());
    assert!(!state.can_undo());
    state.set_timeless_finder(&TimelessFinderState {
        conqueror: Some(3),
        ..saved.clone()
    })?;
    assert!(state.is_dirty());
    assert!(!state.can_undo());
    state.set_timeless_finder(&saved)?;
    assert!(!state.is_dirty());
    Ok(())
}
