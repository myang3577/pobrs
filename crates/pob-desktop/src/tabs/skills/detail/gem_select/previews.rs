//! Background tooltip and candidate preview loading for [`super::GemSelect`].

use gpui::Context;
use pob_build::GemOption;
use pob_session::gems::GemSocket;

use super::super::previews::{query_choice_preview, query_socketed_tooltip};
use super::GemSelect;

impl GemSelect {
    pub(super) fn active_choice_gem(&self) -> Option<&GemOption> {
        let pos = self.hovered_option.or(self.selected_idx)?;
        let &cat_idx = self.filtered_indices.get(pos)?;
        self.catalog.get(cat_idx)
    }

    pub(super) fn refresh_choice_preview(&mut self, cx: &mut Context<Self>) {
        let Some(opt) = self.active_choice_gem().cloned() else {
            self.choice_preview_id = None;
            self.choice_preview = None;
            self.choice_preview_task = None;
            return;
        };
        if self.choice_preview_id.as_deref() == Some(opt.gem_id.as_str()) {
            return;
        }
        self.choice_preview_id = Some(opt.gem_id.clone());
        self.choice_preview = None;

        let (game, revision, default_quality, show_diffs) = {
            let session = self.session.read(cx);
            let (qual, diffs) = session.build().map_or((0, true), |b| {
                (
                    b.gem_options.default_gem_quality,
                    b.view_state.show_item_stat_differences,
                )
            });
            (session.active_game(), session.build_revision(), qual, diffs)
        };
        let expected_id = opt.gem_id.clone();
        let task = query_choice_preview(
            self.session.read(cx),
            game,
            self.group_index,
            self.gem_index,
            opt.name,
            opt.gem_id,
            opt.skill_id,
            opt.default_level,
            default_quality,
            show_diffs,
            cx,
        );
        self.choice_preview_task = Some(cx.spawn(async move |this, cx| {
            let loaded = task.await;
            let _ = this.update(cx, |select, cx| {
                if select.choice_preview_id.as_deref() == Some(expected_id.as_str())
                    && select.session.read(cx).build_revision() == revision
                {
                    select.choice_preview = Some(loaded);
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn ensure_closed_tooltip(&mut self, cx: &mut Context<Self>) {
        let Some(gem) = self.current_gem.clone() else {
            return;
        };
        let (game, revision) = {
            let session = self.session.read(cx);
            (session.active_game(), session.build_revision())
        };
        if self.closed_tooltip.is_some() && self.closed_tooltip_rev == revision {
            return;
        }
        self.closed_tooltip_rev = revision;
        let task = query_socketed_tooltip(
            self.session.read(cx),
            game,
            GemSocket {
                group_index: self.group_index,
                gem_index: self.gem_index,
            },
            gem.name_spec,
            gem.skill_id,
            cx,
        );
        self.closed_tooltip_task = Some(cx.spawn(async move |this, cx| {
            let loaded = task.await;
            let _ = this.update(cx, |select, cx| {
                if select.session.read(cx).build_revision() == revision {
                    select.closed_tooltip = Some(loaded);
                    cx.notify();
                }
            });
        }));
    }
}
