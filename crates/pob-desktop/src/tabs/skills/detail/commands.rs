//! The commands of the selected socket group that its panel and the quick switcher run.

use gpui::Context;
use pob_session::BuildView;

use super::SkillGroupDetail;

/// Whether group `index` is the main socket group.
pub(in crate::tabs::skills) fn is_main_group(build: &BuildView, index: usize) -> bool {
    usize::try_from(build.main_socket_group).ok() == Some(index + 1)
}

impl SkillGroupDetail {
    /// Makes the selected group the main skill.
    pub(crate) fn set_as_main_skill(&self, cx: &mut Context<Self>) {
        let Some(index) = self.selected_index else {
            return;
        };
        let build = self.session.read(cx).build();
        if build.is_none_or(|build| is_main_group(build, index)) {
            return;
        }
        let Ok(number) = u32::try_from(index + 1) else {
            return;
        };
        self.session.update(cx, |session, cx| {
            session.set_main_socket_group(number, cx);
        });
    }
}
