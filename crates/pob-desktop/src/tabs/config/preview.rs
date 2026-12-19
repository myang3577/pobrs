//! The stat change of a hovered option or custom modifier group, calculated after a short pause.

use std::time::Duration;

use gpui::{App, Context, Div, Entity, Styled, Task, px};
use pob_build::{BuildError, CancelToken, PreviewStatDelta};
use pob_data_gen::game_data::ConfigOptionValue;
use pob_session::{SessionError, Workbench};
use rubigo::Theme;

use crate::SessionController;
use crate::widgets::stat_deltas::render_stat_diff_section;

/// The pause before the calculation, so that a pointer that passes over rows calculates nothing.
const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(80);

/// A change to preview.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum PreviewTarget {
    /// Sets the option with this id to the value.
    Option(String, ConfigOptionValue),
    /// Enables or disables the custom modifier group at this index.
    Group(usize, bool),
}

impl PreviewTarget {
    fn calculate(
        self,
        workbench: &Workbench,
        cancel: &CancelToken,
    ) -> Result<Vec<PreviewStatDelta>, SessionError> {
        if cancel.is_canceled() {
            return Err(BuildError::Canceled.into());
        }
        match self {
            Self::Option(id, value) => workbench.preview_config_value(&id, value),
            Self::Group(index, enabled) => workbench.preview_custom_mod_block(index, enabled),
        }
    }
}

/// The stat change of the current target in the current build.
#[derive(Default)]
pub(super) struct Preview {
    key: Option<(PreviewTarget, u64)>,
    deltas: Vec<PreviewStatDelta>,
    request: Option<Request>,
}

struct Request {
    cancel: CancelToken,
    _task: Task<()>,
}

impl Drop for Request {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl Preview {
    /// Calculates the stat change of `target` in the build of `session`, or clears it for `None`.
    /// The same target in the same build keeps the change.
    pub(super) fn update(
        &mut self,
        target: Option<PreviewTarget>,
        session: &Entity<SessionController>,
        cx: &mut Context<Self>,
    ) {
        let revision = session.read(cx).build_revision();
        let key = target.map(|target| (target, revision));
        if key == self.key {
            return;
        }
        self.key.clone_from(&key);
        self.request = None;
        self.deltas.clear();
        if let Some((target, _)) = key {
            let cancel = CancelToken::new();
            let token = cancel.clone();
            let session = session.clone();
            let task = cx.spawn(async move |preview, cx| {
                cx.background_executor().timer(PREVIEW_DEBOUNCE).await;
                let query = session.read_with(cx, |session, cx| {
                    session.query(move |workbench| target.calculate(workbench, &token), cx)
                });
                let deltas = query.await.unwrap_or_default();
                let _ = preview.update(cx, |preview, cx| {
                    if preview.key.as_ref().is_some_and(|(_, at)| *at == revision) {
                        preview.deltas = deltas;
                        cx.notify();
                    }
                });
            });
            self.request = Some(Request {
                cancel,
                _task: task,
            });
        }
        cx.notify();
    }

    /// The stat change under `heading`, or `None` without a change.
    pub(super) fn diff(&self, heading: &str, cx: &App) -> Option<Div> {
        // The section takes the text size of the tooltip.
        render_stat_diff_section(heading, &self.deltas, Theme::get(cx)).map(|section| {
            section
                .mt(px(4.8))
                .pt(px(4.8))
                .text_size(px(super::render::TOOLTIP_TEXT_SIZE))
        })
    }
}
