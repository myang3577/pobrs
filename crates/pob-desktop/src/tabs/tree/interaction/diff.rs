//! Debounced hover stat-diff previews, alone previews, and granted-skill gem tooltip caching.

use std::time::Duration;

use gpui::{Context, Entity, Task};
use pob_build::{GemPick, NodeDiffPreview};
use pob_core::Game;
use pob_core::tree_annotations::NodeGrantedSkill;
use pob_session::settings::view_state::ViewStateChange;
use pob_tree_model::layout::NodeStyle;
use pob_tree_model::path::{PreviewRequest, needs_alone_preview, preview_request};
use rustc_hash::FxHashMap;

use crate::session::SessionController;
use crate::widgets::gem_tooltip::GemTooltipState;

/// Debounce before sending hover preview calculations to the session.
const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(80);

/// Key identifying one hover diff request.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DiffKey {
    revision: u64,
    alloc_mode: u32,
    node_id: u32,
    path: Vec<u32>,
}

/// Manages hover stat-diff previews (`Ctrl+D` toggle) and granted-skill gem tooltips.
pub(crate) struct DiffState {
    show_diffs: bool,
    key: Option<DiffKey>,
    preview: Option<NodeDiffPreview>,
    alone: Option<NodeDiffPreview>,
    task: Option<Task<()>>,
    gem_tooltips: FxHashMap<(Game, String, u32), GemTooltipState>,
}

impl Default for DiffState {
    fn default() -> Self {
        Self {
            show_diffs: true,
            key: None,
            preview: None,
            alone: None,
            task: None,
            gem_tooltips: FxHashMap::default(),
        }
    }
}

impl DiffState {
    /// Whether stat differences are visible (`Ctrl+D`).
    #[must_use]
    pub(crate) const fn show_diffs(&self) -> bool {
        self.show_diffs
    }

    /// Synchronizes `show_diffs` from the active build view state.
    pub(crate) fn sync_from_build(&mut self, show: bool) {
        self.show_diffs = show;
        if !show {
            self.clear_preview();
        }
    }

    /// Toggles `show_diffs` and persists the setting in the build view state.
    pub(crate) fn toggle_show_diffs(
        &mut self,
        session: &Entity<SessionController>,
        cx: &mut gpui::App,
    ) {
        let next = !self.show_diffs;
        self.show_diffs = next;
        if !next {
            self.clear_preview();
        }
        session.update(cx, |session, cx| {
            if session.build().is_some() {
                session.set_view_state(ViewStateChange::TreeStatDifferences { show: next }, cx);
            }
        });
    }

    /// Latest hover click/path diff preview.
    #[must_use]
    pub(crate) const fn preview(&self) -> Option<&NodeDiffPreview> {
        self.preview.as_ref()
    }

    /// Latest hover single-node alone diff preview.
    #[must_use]
    pub(crate) const fn alone(&self) -> Option<&NodeDiffPreview> {
        self.alone.as_ref()
    }

    /// Clears the current preview and cancels any pending debounce task.
    pub(crate) fn clear_preview(&mut self) {
        self.key = None;
        self.preview = None;
        self.alone = None;
        self.task = None;
    }

    /// Requests debounced preview and delivers `(preview, alone)` into `access` on `V`.
    #[expect(
        clippy::too_many_arguments,
        reason = "Hover preview needs build revision, mode, node identity, and path."
    )]
    pub(crate) fn request_into<V: 'static>(
        &mut self,
        session: Entity<SessionController>,
        revision: u64,
        alloc_mode: u32,
        node_id: u32,
        kind: NodeStyle,
        path: Option<&[u32]>,
        access: fn(&mut V) -> &mut Self,
        on_updated: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) {
        if !self.show_diffs || session.read(cx).build().is_none() {
            self.clear_preview();
            return;
        }
        let Some(req) = preview_request(node_id, kind, path) else {
            self.clear_preview();
            return;
        };
        let next_key = DiffKey {
            revision,
            alloc_mode,
            node_id,
            path: path.map_or_default(<[u32]>::to_vec),
        };
        if self.key.as_ref() == Some(&next_key) {
            return;
        }
        self.key = Some(next_key.clone());
        self.preview = None;
        self.alone = None;

        let req_path = match req {
            PreviewRequest::Node(_) => None,
            PreviewRequest::Path(nodes) => Some(nodes.to_vec()),
        };
        let want_alone = needs_alone_preview(kind, path);
        let generation = session.read(cx).build_generation();

        self.task = Some(spawn_diff_task(
            session, generation, next_key, req_path, want_alone, access, on_updated, cx,
        ));
    }

    /// Returns cached gem tooltip states for `skills` and starts loading any missing entries.
    pub(crate) fn granted_skill_states<V: 'static>(
        &mut self,
        game: Game,
        skills: &[NodeGrantedSkill],
        session: &Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Vec<(String, GemTooltipState)> {
        let mut out = Vec::with_capacity(skills.len());
        for skill in skills {
            let key = (game, skill.skill_id.clone(), skill.level);
            if let Some(state) = self.gem_tooltips.get(&key) {
                out.push((skill.skill_id.clone(), state.clone()));
                continue;
            }
            self.gem_tooltips
                .insert(key.clone(), GemTooltipState::Loading);
            out.push((skill.skill_id.clone(), GemTooltipState::Loading));
            let skill_id = skill.skill_id.clone();
            let level = skill.level;
            let task = session.read(cx).query(
                move |session| {
                    let pick = GemPick {
                        name: &skill_id,
                        gem_id: None,
                        skill_id: Some(&skill_id),
                    };
                    session.gem_tooltip(game, &pick, level, 0)
                },
                cx,
            );
            cx.spawn(async move |this, cx| {
                let res = task.await;
                let _ = this.update(cx, |view, cx| {
                    let state = match res {
                        Ok(tip) => GemTooltipState::Ready(tip),
                        Err(err) => GemTooltipState::Error(err.to_string()),
                    };
                    access(view).gem_tooltips.insert(key, state);
                    cx.notify();
                });
            })
            .detach();
        }
        out
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Async helper mirrors request_into parameters."
)]
fn spawn_diff_task<V: 'static>(
    session: Entity<SessionController>,
    generation: u64,
    next_key: DiffKey,
    req_path: Option<Vec<u32>>,
    want_alone: bool,
    access: fn(&mut V) -> &mut DiffState,
    on_updated: fn(&mut V, &mut Context<V>),
    cx: &mut Context<V>,
) -> Task<()> {
    let node_id = next_key.node_id;
    let alloc_mode = next_key.alloc_mode;
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(PREVIEW_DEBOUNCE).await;
        let query = session.read_with(cx, |session, cx| {
            (session.build_generation() == generation).then(|| {
                let path_clone = req_path.clone();
                session.query(
                    move |session| {
                        let main = match path_clone {
                            Some(nodes) => session.preview_nodes_allocation(&nodes, alloc_mode)?,
                            None => session.preview_node_toggle(node_id, alloc_mode)?,
                        };
                        let alone = want_alone
                            .then(|| session.preview_node_alone(node_id, alloc_mode).ok())
                            .flatten();
                        Ok((main, alone))
                    },
                    cx,
                )
            })
        });
        let Some(query_task) = query else {
            return;
        };
        let Ok((preview, alone)) = query_task.await else {
            return;
        };
        let _ = this.update(cx, |view, cx| {
            let state = access(view);
            if state.key.as_ref() != Some(&next_key) {
                return;
            }
            state.preview = Some(preview);
            state.alone = alone;
            on_updated(view, cx);
        });
    })
}
