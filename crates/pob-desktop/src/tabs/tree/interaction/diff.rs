//! Debounced hover stat-diff previews, alone previews, and granted-skill gem tooltip caching.

use std::time::Duration;

use gpui::{Context, Entity, Task};
use pob_build::NodeDiffPreview;
use pob_core::Game;
use pob_core::tree_annotations::NodeGrantedSkill;
use pob_tree_model::layout::NodeStyle;
use pob_tree_model::path::{PreviewRequest, needs_alone_preview, preview_request};
use rustc_hash::FxHashMap;

use crate::session::SessionController;
use crate::widgets::gem_tooltip::{GemTooltipState, load_skill_tooltip};

/// Debounce before sending hover preview calculations to the session.
const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(80);

/// The build whose stat changes a hover preview calculates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewBuild {
    /// The active build.
    Active,
    /// The compared build at this 0-based position, which the Compare tab shows.
    Compared(usize),
}

/// Key identifying one hover diff request.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DiffKey {
    build: PreviewBuild,
    revision: u64,
    alloc_mode: u32,
    node_id: u32,
    granted: bool,
    path: Vec<u32>,
}

/// Manages hover stat-diff previews and granted-skill gem tooltips.
#[derive(Default)]
pub(crate) struct DiffState {
    key: Option<DiffKey>,
    preview: Option<NodeDiffPreview>,
    alone: Option<NodeDiffPreview>,
    task: Option<Task<()>>,
    gem_tooltips: FxHashMap<(Game, String, u32), GemTooltipState>,
}

impl DiffState {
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

    /// Requests debounced preview of `build` at `revision` and delivers `(preview, alone)` into
    /// `access` on `V`.
    #[expect(
        clippy::too_many_arguments,
        reason = "Hover preview needs build revision, mode, node identity, and path."
    )]
    pub(crate) fn request_into<V: 'static>(
        &mut self,
        session: Entity<SessionController>,
        (build, revision): (PreviewBuild, u64),
        alloc_mode: u32,
        node_id: u32,
        kind: NodeStyle,
        path: Option<&[u32]>,
        granted: bool,
        access: fn(&mut V) -> &mut Self,
        on_updated: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) {
        if session.read(cx).build().is_none() {
            self.clear_preview();
            return;
        }
        let Some(req) = preview_request(node_id, kind, path, granted) else {
            self.clear_preview();
            return;
        };
        let next_key = DiffKey {
            build,
            revision,
            alloc_mode,
            node_id,
            granted,
            path: if granted {
                Vec::new()
            } else {
                path.map_or_default(<[u32]>::to_vec)
            },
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
        let want_alone = needs_alone_preview(kind, path, granted);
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
            let task = load_skill_tooltip(session, game, skill.skill_id.clone(), skill.level, cx);
            cx.spawn(async move |this, cx| {
                let state = task.await;
                let _ = this.update(cx, |view, cx| {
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
    let build = next_key.build;
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(PREVIEW_DEBOUNCE).await;
        let query = session.read_with(cx, |session, cx| {
            (session.build_generation() == generation).then(|| {
                let path_clone = req_path.clone();
                session.query(
                    move |session| {
                        if let PreviewBuild::Compared(index) = build {
                            return session.preview_compared_nodes(
                                index,
                                node_id,
                                path_clone.as_deref(),
                                want_alone,
                                alloc_mode,
                            );
                        }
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
