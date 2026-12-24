//! Background tooltip and candidate preview loading for [`super::GemSelect`].

use gpui::Context;
use pob_build::GemOption;
use pob_session::gems::GemSocket;

use super::super::previews::{query_choice_preview, query_socketed_tooltip};
use super::GemSelect;

impl GemSelect {
    pub(super) fn active_choice_gem(&self) -> Option<&GemOption> {
        self.option_at(self.hovered_option.or(self.selected_idx)?)
    }

    pub(super) fn clear_choice_preview(&mut self) {
        self.choice_preview_id = None;
        self.choice_preview = None;
        self.choice_preview_task = None;
    }

    pub(super) fn refresh_choice_preview(&mut self, cx: &mut Context<Self>) {
        let Some(opt) = self.active_choice_gem().cloned() else {
            self.clear_choice_preview();
            return;
        };
        if self.choice_preview_id.as_deref() == Some(opt.gem_id.as_str()) {
            return;
        }
        self.choice_preview_id = Some(opt.gem_id.clone());
        self.choice_preview = None;

        let revision = self.session.read(cx).build_revision();
        let expected_id = opt.gem_id.clone();
        let socket = GemSocket {
            group_index: self.group_index,
            gem_index: self.gem_index,
        };
        let task = query_choice_preview(self.session.read(cx), socket, opt, cx);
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
        let revision = self.session.read(cx).build_revision();
        if self.closed_tooltip.is_some() && self.closed_tooltip_rev == revision {
            return;
        }
        self.closed_tooltip_rev = revision;
        let task = query_socketed_tooltip(
            self.session.read(cx),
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
                    select.closed_lock.update_locked(|locked| {
                        locked.loaded.get_or_insert_with(|| loaded.clone());
                    });
                    select.closed_tooltip = Some(loaded);
                    cx.notify();
                }
            });
        }));
    }
}
