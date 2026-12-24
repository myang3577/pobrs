//! The commands of the selected socket group that its panel and the quick switcher run.

use gpui::{Context, Window};
use pob_build::GemRankStat;
use pob_session::BuildView;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::options::sort_field_rank_stat;

use super::SkillGroupDetail;

/// Whether group `index` is the main socket group.
pub(in crate::tabs::skills) fn is_main_group(build: &BuildView, index: usize) -> bool {
    usize::try_from(build.main_socket_group).ok() == Some(index + 1)
}

/// Whether the gem ranking measures the skills of group `index`. It compares the damage of the
/// main skill, or the Full DPS, which contains the groups that the user included.
pub(super) fn ranks_own_damage(build: &BuildView, index: usize, group: &SkillGroupView) -> bool {
    let stat = sort_field_rank_stat(build.gem_options.sort_gems_by_dps_field);
    is_main_group(build, index)
        || (stat == GemRankStat::FullDps && group.include_in_full_dps && group.enabled)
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

    /// Opens the gem list of the empty row with the supports only, the largest gain first.
    pub(crate) fn find_best_support(&self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let ranks = session
            .build()
            .zip(self.selected_index)
            .and_then(|(build, index)| Some((build, index, build.skills.get(index)?)))
            .is_some_and(|(build, index, group)| ranks_own_damage(build, index, group));
        if let Some((row, _)) = self.rows.last().filter(|_| ranks) {
            let select = row.read(cx).gem_select().clone();
            select.update(cx, |select, cx| select.open_best_supports(window, cx));
        }
    }
}
