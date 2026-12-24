//! The name that a build has in the game unless the user changes it.

use pob_session::BuildView;

use crate::sidebar::main_skill::main_skill_name;
use crate::widgets::document_list::rules::name_of;

/// The saved name of the build, or else its main skill and its ascendancy or class, for example
/// `Ice Shot Deadeye`.
pub(super) fn default_name(build: &BuildView) -> String {
    if let Some(path) = &build.session.active_build_name {
        return name_of(path).to_owned();
    }
    let class = build
        .ascend_class_name
        .as_deref()
        .or(build.class_name.as_deref());
    let parts: Vec<_> = main_skill_name(build).into_iter().chain(class).collect();
    if parts.is_empty() {
        "Build".to_owned()
    } else {
        parts.join(" ")
    }
}
