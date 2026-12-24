//! The commands of the Skills tab. The shell handles them while the tab shows, so they work
//! wherever the focus is.

use gpui::{Context, Window, actions};

use super::SkillsTab;
use super::dialogs::SkillsDialog;

actions!(
    skills,
    [
        /// Add an empty socket group.
        NewSocketGroup,
        /// Make the selected socket group the main skill.
        SetMainSkill,
        /// Open the options of the gem lists.
        OpenGemOptions,
    ]
);

impl SkillsTab {
    pub(crate) fn new_socket_group(
        &mut self,
        _: &NewSocketGroup,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_new_group(cx);
    }

    pub(crate) fn set_main_skill(
        &mut self,
        _: &SetMainSkill,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.detail
            .update(cx, |detail, cx| detail.set_as_main_skill(cx));
    }

    pub(crate) fn open_gem_options(
        &mut self,
        _: &OpenGemOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_dialog(SkillsDialog::GemOptions, window, cx);
    }
}
