//! The damage that each support of the selected socket group adds. It runs in the background for
//! this group only, while the tab shows, and a newer build cancels it.

use gpui::{Context, SharedString};
use pob_build::{CancelToken, GroupGemStates, SupportGain};
use pob_core::skills::gem_state::InactiveGem;
use pob_session::views::skill_views::{GemView, SkillGroupView};

use super::{GroupIdentity, SkillGroupDetail};
use crate::session::CancelableTask;

/// The gains of the supports of one group.
#[derive(Default)]
pub(super) struct GainState {
    /// The group and the build revision of the request.
    key: Option<(GroupIdentity, u64)>,
    /// The gems of the shown gains, so that an edit keeps them until the new ones arrive.
    gems: Vec<String>,
    gains: Vec<SupportGain>,
    /// Whether the shown gains are of the current revision.
    current: bool,
    task: Option<CancelableTask>,
}

/// What the damage column of a gem row shows.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum GainCell {
    /// Nothing: an active skill, an empty row, or a gem without a calculation.
    Blank,
    /// The calculation runs for the first time.
    Pending,
    /// Why the support has no gain.
    Note(&'static str),
    /// The gain in percent.
    Gain {
        /// The gain in percent of the damage without the support.
        percent: f64,
        /// The part of the largest gain of the group, from 0 to 1.
        share: f32,
        /// Whether a newer calculation runs.
        stale: bool,
        /// The damage without and with the support.
        tooltip: SharedString,
    },
}

fn whole_number(value: f64) -> String {
    pob_format::localize_number(&format!("{value:.0}"))
}

const fn inactive_note(reason: InactiveGem) -> Option<&'static str> {
    match reason {
        InactiveGem::CannotApply => Some("Cannot support"),
        InactiveGem::Superseded => Some("Replaced"),
        InactiveGem::Unusable => Some("Cannot be used"),
        InactiveGem::Unsupported => Some("Unknown gem"),
        InactiveGem::Disabled | InactiveGem::GroupDisabled | InactiveGem::WeaponSet => None,
    }
}

impl GainState {
    /// The cell of gem `index` of the group.
    pub(super) fn cell(
        &self,
        index: usize,
        gem: Option<&GemView>,
        states: Option<&GroupGemStates>,
    ) -> GainCell {
        if !gem.is_some_and(|gem| gem.is_support) {
            return GainCell::Blank;
        }
        let state = states.and_then(|states| states.gems.get(index));
        let note = state
            .and_then(|state| state.inactive)
            .and_then(inactive_note);
        if let Some(note) = note {
            return GainCell::Note(note);
        }
        let Some(gain) = self.gains.iter().find(|gain| gain.gem_index == index) else {
            return if self.current || self.key.is_none() {
                GainCell::Blank
            } else {
                GainCell::Pending
            };
        };
        let Some(percent) = gain.percent() else {
            return GainCell::Note(if gain.with > 0.0 {
                "All damage"
            } else {
                "No damage"
            });
        };
        let top = self.gains.iter().filter_map(SupportGain::percent);
        let top = top.fold(1.0_f64, |top, percent| top.max(percent.abs()));
        #[expect(clippy::cast_possible_truncation, reason = "The share is from 0 to 1.")]
        let share = (percent.abs() / top).clamp(0.0, 1.0) as f32;
        GainCell::Gain {
            percent,
            share,
            stale: !self.current,
            tooltip: format!(
                "Combined DPS with this group as the main skill:\n\
                 {} without this gem\n{} with this gem",
                whole_number(gain.without),
                whole_number(gain.with)
            )
            .into(),
        }
    }
}

impl SkillGroupDetail {
    /// Requests the gains of `group` when the build or the group changed.
    pub(super) fn sync_gains(&mut self, group: &SkillGroupView, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let identity = self
            .selected_index
            .and_then(|index| GroupIdentity::from_session(session, index));
        let evaluated = session.build().is_some_and(|build| build.evaluated);
        let Some(identity) = identity.filter(|_| evaluated) else {
            self.gains = GainState::default();
            return;
        };
        let key = (identity, session.build_revision());
        if self.gains.key == Some(key) {
            return;
        }
        let gems: Vec<String> = group.gems.iter().map(|gem| gem.name_spec.clone()).collect();
        let same_gems =
            self.gains.key.is_some_and(|(old, _)| old == identity) && self.gains.gems == gems;
        if !same_gems {
            self.gains.gains.clear();
        }
        self.gains.key = Some(key);
        self.gains.gems = gems;
        self.gains.current = false;
        self.gains.task = None;
        if !group.gems.iter().any(|gem| gem.is_support) {
            self.gains.current = true;
            return;
        }
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let index = identity.group_index;
        let query = session.query(move |session| session.support_gains(index, &token), cx);
        let task = cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |detail, cx| {
                if detail.gains.key == Some(key) {
                    detail.gains.gains = result.unwrap_or_default();
                    detail.gains.current = true;
                    cx.notify();
                }
            });
        });
        self.gains.task = Some(CancelableTask::new(cancel, task));
    }
}
