//! The `<Calcs>`, `<TreeView>`, and `<TimelessData>` elements (`CalcsTab:Save`,
//! `PassiveTreeView:Save`, and `buildMode:Save`).

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, CalcsTabState, ConfigInput, TimelessFinderState, TreeViewState, buff_mode_name,
    calcs_subsection_id, lua_tostring,
};
use pob_data_gen::display::DisplayData;

use crate::element::Element;
use crate::evaluate::calcs_skill_number;

/// Section of the skill choice of the Calcs tab, before the sections of the display lists.
const SKILL_SELECT: (&str, &str) = ("SkillSelect", "View Skill Details");

/// `<Calcs>`. Upstream writes the inputs by name, and the collapsed state of every sub-section.
/// Without `display`, it writes the sub-sections of the build.
pub(super) fn calcs_element(doc: &BuildDocument, display: Option<&DisplayData>) -> Element {
    let calcs = &doc.calcs;
    let mut inputs: Vec<ConfigInput> = calcs.other_inputs.clone();
    inputs.push(ConfigInput::Text {
        name: "misc_buffMode".to_owned(),
        value: buff_mode_name(calcs.buff_mode).to_owned(),
    });
    if let Some(show) = calcs.show_minion {
        inputs.push(ConfigInput::Bool {
            name: "showMinion".to_owned(),
            value: show,
        });
    }
    inputs.push(ConfigInput::Number {
        name: "skill_number".to_owned(),
        value: f64::from(calcs_skill_number(doc)),
    });
    inputs.sort_by(|a, b| a.name().cmp(b.name()));
    let inputs = inputs.iter().map(|input| {
        let element = Element::new("Input").attr("name", input.name());
        match input {
            ConfigInput::Bool { value, .. } => element.attr("boolean", value),
            ConfigInput::Number { value, .. } => element.attr("number", lua_tostring(*value)),
            ConfigInput::Text { value, .. } => element.attr("string", value),
        }
    });
    let sections = section_states(calcs, display)
        .into_iter()
        .map(|(id, subsection, collapsed)| {
            Element::new("Section")
                .attr("id", id)
                .attr("subsection", subsection)
                .attr("collapsed", collapsed)
        });
    Element::new("Calcs")
        .children(inputs)
        .children(sections)
        .unmodelled(&calcs.unmodelled)
}

fn section_states(
    calcs: &CalcsTabState,
    display: Option<&DisplayData>,
) -> Vec<(String, String, bool)> {
    let Some(display) = display else {
        return calcs
            .sections
            .iter()
            .map(|section| {
                let id = (section.id.clone(), section.subsection.clone());
                (id.0, id.1, section.collapsed)
            })
            .collect();
    };
    let skill_select = std::iter::once((SKILL_SELECT.0, SKILL_SELECT.1, false));
    let listed = display.calc_sections.iter().flat_map(|section| {
        section.sub_sections.iter().map(|sub| {
            (
                section.id.as_str(),
                sub.label.as_str(),
                sub.default_collapsed,
            )
        })
    });
    skill_select
        .chain(listed)
        .map(|(id, label, default)| {
            let subsection = calcs_subsection_id(label);
            let collapsed = calcs.collapsed(id, &subsection).unwrap_or(default);
            (id.to_owned(), subsection, collapsed)
        })
        .collect()
}

/// `<TreeView>`.
pub(super) fn tree_view_element(view: &TreeViewState) -> Element {
    Element::new("TreeView")
        .attr("zoomLevel", lua_tostring(view.zoom_level))
        .attr("zoomX", lua_tostring(view.zoom_x))
        .attr("zoomY", lua_tostring(view.zoom_y))
        .attr("searchStr", &view.search)
        .attr("showStatDifferences", view.show_stat_differences)
        .unmodelled(&view.unmodelled)
}

/// `<TimelessData>`. Upstream writes it for every build, and `socketAllocate` only in `PoE` 1.
pub(super) fn timeless_element(game: Game, state: &TimelessFinderState) -> Element {
    let [first, second] = state.devotion_variants;
    let allocate = (game == Game::Poe1 && state.socket_allocate).then_some(&true);
    let mut element = Element::new("TimelessData")
        .attr_opt("jewelTypeId", state.jewel_type.as_ref())
        .attr_opt("conquerorTypeId", state.conqueror.as_ref())
        .attr("devotionVariant1", first)
        .attr("devotionVariant2", second)
        .attr_opt("jewelSocketId", state.socket.as_ref())
        .attr_opt("fallbackWeightModeIdx", state.fallback_weight_mode.as_ref())
        .attr_opt("socketFilter", state.socket_filter.then_some(&true))
        .attr_opt("socketAllocate", allocate)
        .attr_opt(
            "socketFilterDistance",
            state.socket_filter_distance.as_ref(),
        );
    // Upstream writes the line breaks of the search lists raw.
    for (name, list) in [
        ("searchList", &state.search_list),
        ("searchListFallback", &state.search_list_fallback),
    ] {
        if let Some(list) = list {
            element = element.attr_raw_newlines(name, list);
        }
    }
    element.unmodelled(&state.unmodelled)
}
