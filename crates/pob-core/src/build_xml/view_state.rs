//! The saved state of the Calcs tab (`<Calcs>`, `CalcsTab:Load` and `CalcsTab:Save`) and of the
//! passive tree view (`<TreeView>`, `PassiveTreeView:Load` and `PassiveTreeView:Save`).

use serde::{Deserialize, Serialize};

use super::reader::Reader;
use super::{BuildXmlError, ConfigInput, Unmodelled};
use crate::CalcMode;

/// The state of the Calcs tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalcsTabState {
    /// 1-based skill group that the tab calculates (`skill_number`).
    pub skill_number: u32,
    /// Effects that the tab includes (`misc_buffMode`).
    pub buff_mode: CalcMode,
    /// Whether the tab shows the minion of the skill (`showMinion`). `None` until it is set, as
    /// upstream saves it only then.
    pub show_minion: Option<bool>,
    /// Other `<Input>` values, which upstream keeps.
    pub other_inputs: Vec<ConfigInput>,
    /// Collapsed state of the sub-sections, in file order (`<Section>`).
    pub sections: Vec<CalcsSectionState>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

impl Default for CalcsTabState {
    fn default() -> Self {
        Self {
            skill_number: 1,
            buff_mode: CalcMode::Effective,
            show_minion: None,
            other_inputs: Vec::new(),
            sections: Vec::new(),
            unmodelled: Unmodelled::default(),
        }
    }
}

/// A `<Section>`: whether a sub-section of the Calcs tab is collapsed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcsSectionState {
    /// Section ID (`id`).
    pub id: String,
    /// Sub-section ID: its label without the characters that are not letters or digits
    /// (`subsection`).
    pub subsection: String,
    /// Whether it is collapsed (`collapsed`).
    pub collapsed: bool,
}

impl CalcsTabState {
    /// The collapsed state of a sub-section, if the build has one.
    #[must_use]
    pub fn collapsed(&self, id: &str, subsection: &str) -> Option<bool> {
        self.sections
            .iter()
            .find(|section| section.id == id && section.subsection == subsection)
            .map(|section| section.collapsed)
    }

    /// Sets the collapsed state of a sub-section.
    pub fn set_collapsed(&mut self, id: &str, subsection: &str, collapsed: bool) {
        let found = self
            .sections
            .iter_mut()
            .find(|section| section.id == id && section.subsection == subsection);
        match found {
            Some(section) => section.collapsed = collapsed,
            None => self.sections.push(CalcsSectionState {
                id: id.to_owned(),
                subsection: subsection.to_owned(),
                collapsed,
            }),
        }
    }

    /// Reads `<Calcs>`. An `<Input>` without a value is left out.
    pub(super) fn read(mut node: Reader<'_, '_>) -> Result<Self, BuildXmlError> {
        let mut state = Self::default();
        for mut input in node.children("Input") {
            let Some(name) = input.text("name") else {
                continue;
            };
            if name == "skill_number"
                && let Some(number) = input.text("number")
                && let Ok(number @ 1..) = number.trim().parse::<u32>()
            {
                state.skill_number = number;
                continue;
            }
            let value = if let Some(number) = input.text("number") {
                number.trim().parse().ok().map(|value| ConfigInput::Number {
                    name: name.clone(),
                    value,
                })
            } else if let Some(value) = input.text("string") {
                Some(ConfigInput::Text {
                    name: name.clone(),
                    value,
                })
            } else {
                input.text("boolean").map(|value| ConfigInput::Bool {
                    name: name.clone(),
                    value: value == "true",
                })
            };
            match (name.as_str(), value) {
                ("misc_buffMode", Some(ConfigInput::Text { value, .. })) => {
                    state.buff_mode = buff_mode(&value).unwrap_or_default();
                }
                ("showMinion", Some(ConfigInput::Bool { value, .. })) => {
                    state.show_minion = Some(value);
                }
                (_, Some(value)) => state.other_inputs.push(value),
                (_, None) => {}
            }
        }
        for mut section in node.children("Section") {
            if let (Some(id), Some(subsection)) = (section.text("id"), section.text("subsection")) {
                let collapsed = section.flag("collapsed", false);
                state.set_collapsed(&id, &subsection, collapsed);
            }
        }
        state.unmodelled = node.unmodelled()?;
        Ok(state)
    }
}

/// The ID of a sub-section of the Calcs tab: its label without the characters that are not
/// letters or digits (`CalcSectionControl` `label:gsub("%W", "")`).
#[must_use]
pub fn calcs_subsection_id(label: &str) -> String {
    label.chars().filter(char::is_ascii_alphanumeric).collect()
}

/// The `misc_buffMode` value of a mode.
#[must_use]
pub const fn buff_mode_name(mode: CalcMode) -> &'static str {
    match mode {
        CalcMode::Unbuffed => "UNBUFFED",
        CalcMode::Buffed => "BUFFED",
        CalcMode::Combat => "COMBAT",
        CalcMode::Effective => "EFFECTIVE",
    }
}

fn buff_mode(name: &str) -> Option<CalcMode> {
    [
        CalcMode::Unbuffed,
        CalcMode::Buffed,
        CalcMode::Combat,
        CalcMode::Effective,
    ]
    .into_iter()
    .find(|&mode| buff_mode_name(mode) == name)
}

/// The view of the passive tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeViewState {
    /// Zoom step: the zoom is `1.2 ^ zoom_level` (`zoomLevel`).
    pub zoom_level: f64,
    /// Horizontal offset of the tree center from the view center, in screen pixels (`zoomX`).
    pub zoom_x: f64,
    /// Vertical offset of the tree center from the view center, in screen pixels (`zoomY`).
    pub zoom_y: f64,
    /// Text of the search box (`searchStr`).
    pub search: String,
    /// Whether node tooltips show the stat differences (`showStatDifferences`). Ctrl+D toggles it.
    pub show_stat_differences: bool,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

impl Default for TreeViewState {
    /// The view of a new build (`PassiveTreeView:PassiveTreeView`).
    fn default() -> Self {
        Self {
            zoom_level: 3.0,
            zoom_x: 0.0,
            zoom_y: 0.0,
            search: String::new(),
            show_stat_differences: true,
            unmodelled: Unmodelled::default(),
        }
    }
}

impl TreeViewState {
    /// Reads `<TreeView>`. An absent or invalid attribute keeps its default.
    pub(super) fn read(mut node: Reader<'_, '_>) -> Result<Self, BuildXmlError> {
        let mut state = Self::default();
        let number = |node: &mut Reader<'_, '_>, name| {
            node.text(name)
                .and_then(|text| text.trim().parse::<f64>().ok())
                .filter(|value| value.is_finite())
        };
        if let Some(level) = number(&mut node, "zoomLevel") {
            state.zoom_level = level;
        }
        // Upstream reads the offsets only together.
        if let (Some(x), Some(y)) = (number(&mut node, "zoomX"), number(&mut node, "zoomY")) {
            (state.zoom_x, state.zoom_y) = (x, y);
        }
        if let Some(search) = node.text("searchStr") {
            state.search = search;
        }
        state.show_stat_differences = node.flag("showStatDifferences", true);
        state.unmodelled = node.unmodelled()?;
        Ok(state)
    }
}
