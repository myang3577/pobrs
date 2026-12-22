//! The classes and ascendancies of the tree of the active spec (upstream
//! `buildMode:UpdateClassDropdowns`).

use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::{PassiveTreeData, TreeClass};

use super::spec_class;
use crate::evaluate::active_spec;
use crate::{BuildError, BuildState, GameData};

/// A class and ascendancy of a passive tree, by ID. Two ascendancies can have the same name, as
/// the two `Scavenger` ascendancies of the Scion on tree `3_28_alternate` do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassPick {
    /// Class ID of the tree.
    pub class_id: u32,
    /// 1-based position of the ascendancy in the class. `0` for none.
    pub ascend_class_id: u32,
}

/// An ascendancy that the user can select.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AscendancyOption {
    /// 1-based position of the ascendancy in the class.
    pub id: u32,
    /// Display name.
    pub name: String,
}

/// A class that the user can select, with its ascendancies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassOption {
    /// Class ID of the tree.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// Ascendancies in tree order, without the `None` entry.
    pub ascendancies: Vec<AscendancyOption>,
}

fn class_option(class: &TreeClass) -> ClassOption {
    ClassOption {
        id: class.id,
        name: class.name.clone(),
        ascendancies: (1..)
            .zip(&class.ascendancies)
            .map(|(id, asc)| AscendancyOption {
                id,
                name: asc.name.clone(),
            })
            .collect(),
    }
}

/// The tree of the active spec. `None` when the game data does not have it.
fn active_tree<'a>(doc: &BuildDocument, game_data: &'a GameData) -> Option<&'a PassiveTreeData> {
    let version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    game_data.tree_for_version(version).ok()
}

/// The classes of the tree of the active spec, sorted by name, each with its ascendancies in tree
/// order. Empty when the game data does not have the tree.
#[must_use]
pub fn class_options(doc: &BuildDocument, game_data: &GameData) -> Vec<ClassOption> {
    let Some(tree) = active_tree(doc, game_data) else {
        return Vec::new();
    };
    let mut options: Vec<ClassOption> = tree.classes.iter().map(class_option).collect();
    options.sort_by(|a, b| a.name.cmp(&b.name));
    options
}

/// The class and ascendancy of the active spec. `None` when the tree does not know the class. An
/// ascendancy that the class does not have is none.
#[must_use]
pub fn selected_class(doc: &BuildDocument, game_data: &GameData) -> Option<ClassPick> {
    let spec = active_spec(doc)?;
    let class = spec_class(active_tree(doc, game_data)?, spec)?;
    let ascend_class_id = spec
        .ascend_class_id
        .filter(|&id| usize::try_from(id).is_ok_and(|id| id <= class.ascendancies.len()))
        .unwrap_or(0);
    Some(ClassPick {
        class_id: class.id,
        ascend_class_id,
    })
}

/// The class named `class_name` and its ascendancy named `ascendancy_name`, ignoring case. The
/// first ascendancy with the name wins. `None` or `"None"` is no ascendancy.
///
/// # Errors
///
/// Returns an error if the class or the ascendancy is unknown in `options`.
pub fn find_class(
    options: &[ClassOption],
    class_name: &str,
    ascendancy_name: Option<&str>,
) -> Result<ClassPick, BuildError> {
    let class_name = class_name.trim();
    let class = options
        .iter()
        .find(|class| class.name.eq_ignore_ascii_case(class_name))
        .ok_or_else(|| BuildError::InvalidInput(format!("unknown class '{class_name}'")))?;
    let ascendancy_name = ascendancy_name
        .map(str::trim)
        .filter(|name| !name.is_empty() && *name != "None");
    let ascend_class_id = match ascendancy_name {
        Some(name) => {
            class
                .ascendancies
                .iter()
                .find(|asc| asc.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| {
                    BuildError::InvalidInput(format!(
                        "unknown ascendancy '{name}' for class '{}'",
                        class.name
                    ))
                })?
                .id
        }
        None => 0,
    };
    Ok(ClassPick {
        class_id: class.id,
        ascend_class_id,
    })
}

impl BuildState {
    /// The class and ascendancy with these names in the tree of the active spec, as
    /// [`find_class`] finds them.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the class or the
    /// ascendancy is unknown in the tree.
    pub fn class_named(
        &self,
        class_name: &str,
        ascendancy_name: Option<&str>,
    ) -> Result<ClassPick, BuildError> {
        let game_data = self.active_game_data()?;
        let options = class_options(self.active_build_ref()?, &game_data);
        find_class(&options, class_name, ascendancy_name)
    }
}
