//! The commands of the Skills tab. The shell handles them while the tab shows, so they work
//! wherever the focus is.

use gpui::{Context, Window, actions};

use super::SkillsTab;

actions!(
    skills,
    [
        /// Add an empty socket group.
        NewSocketGroup,
        /// Make the selected socket group the main skill.
        SetMainSkill,
        /// List the supports for the selected socket group, the largest gain first.
        FindBestSupport,
        /// Show or hide the options of the gem lists.
        ToggleGemOptions,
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

    pub(crate) fn find_best_support(
        &mut self,
        _: &FindBestSupport,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.detail
            .update(cx, |detail, cx| detail.find_best_support(window, cx));
    }

    pub(crate) fn toggle_gem_options(
        &mut self,
        _: &ToggleGemOptions,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.gem_options_open = !self.gem_options_open;
        cx.notify();
    }
}
