//! The class of a build in the passive tree and its row of the client `Characters` table.

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::constants::{CharacterClass, Poe1Constants};
use pob_data_gen::tree::{PassiveTreeData, TreeClass};

use crate::calc::error::CalcError;

/// Resolves the class of `spec` in the passive tree, then its `Characters` row.
pub(super) fn resolve<'a>(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &'a PassiveTreeData,
    constants: &'a Poe1Constants,
) -> Result<(&'a TreeClass, &'a CharacterClass), CalcError> {
    let class = find_class(tree, spec, doc)?;
    let character = constants
        .characters
        .get(class.id)
        .ok_or_else(|| CalcError::UnknownClass(class.name.clone()))?;
    Ok((class, character))
}

/// Finds the class by the class ID of `spec`, then by the class name of `doc`.
pub(super) fn find_class<'a>(
    tree: &'a PassiveTreeData,
    spec: &TreeSpec,
    doc: &BuildDocument,
) -> Result<&'a TreeClass, CalcError> {
    let by_id = spec
        .class_id
        .and_then(|id| tree.classes.iter().find(|class| class.id == id));
    let name = doc.meta.class_name.as_deref();
    let by_name = name.and_then(|n| tree.classes.iter().find(|class| class.name == n));
    by_id
        .or(by_name)
        .ok_or_else(|| CalcError::UnknownClass(name.unwrap_or_default().to_owned()))
}
